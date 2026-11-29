//! Insert ▸ Zoom: Summary Zoom, Section Zoom and Slide Zoom.
//!
//! A zoom is a picture of the target slide that jumps to it in the slide show. With Return to
//! Zoom (on for summary and section zooms, as in PowerPoint) the show comes back to the zoom
//! slide after the target slide, or the target section's last slide. In .pptx a zoom is saved as
//! PowerPoint's zoom object, with the linked picture as the fallback for older versions.

use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::style::PictureFill;
use deckcraft_model::text::{Action, Hyperlink, TextBody};
use deckcraft_model::{LayoutType, Shape, ShapeId, ShapeKind, SlideId, Zoom, ZoomKind, defaults};
use serde_json::{Value, json};

use super::{CommandSpec, NO_ID_SPACE, bad, bool_or, bool_param, cmd, f64_param, has_slide, str_param};
use crate::{Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "insert.zoom",
            "Zoom",
            ["Insert", "Links"],
            None,
            "{kind?: slide|section|summary (default slide); slides?: [index] (slide and summary zooms); sections?: [index] (section zoom); returnToZoom?: bool (default: on for section and summary, off for slide)}",
            has_slide,
            zoom
        ),
        cmd!(
            "zoom.options",
            "Zoom Options",
            ["Zoom"],
            None,
            "{background?: bool (Zoom Background: leave the target's background out); image?: path (Change Image; or path / data (base64) + name, as insert.picture); resetImage?: bool (show the target slide again); returnToZoom?: bool; durationMs?: 0-59000} - acts on the selected zooms",
            has_slide,
            options
        ),
    ]
}

/// The longest Duration a zoom takes, in milliseconds (59.00 s).
const MAX_DURATION_MS: u32 = 59_000;

/// The slide after which the show returns to zoom `z` sitting among `siblings`: the target for a
/// slide zoom, the last slide of the target's section for a section zoom, and for a summary zoom
/// the slide before the next part's first slide on the same slide (or the deck's last slide).
fn return_slide(doc: &deckcraft_model::Presentation, siblings: &[Shape], z: &Zoom) -> SlideId {
    match z.kind {
        ZoomKind::Slide => z.target,
        ZoomKind::Section => {
            doc.sections.iter().find(|sec| sec.slides.first() == Some(&z.target)).and_then(|sec| sec.slides.last().copied()).unwrap_or(z.target)
        }
        ZoomKind::Summary => {
            let Some(at) = doc.slide_index(z.target) else { return z.target };
            let next = siblings
                .iter()
                .filter_map(|x| x.zoom.as_ref().filter(|o| o.kind == ZoomKind::Summary))
                .filter_map(|o| doc.slide_index(o.target))
                .filter(|i| *i > at)
                .min();
            let end = next.map(|i| i.saturating_sub(1)).unwrap_or(doc.slides.len().saturating_sub(1)).max(at);
            doc.slides.get(end).map(|sl| sl.id).unwrap_or(z.target)
        }
    }
}

fn options(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "zoom.options";
    let st = s.doc()?;
    let doc = &st.doc;
    let sel = &st.selection;
    let siblings: &[Shape] = doc.slides.get(sel.slide).map(|sl| &sl.shapes[..]).unwrap_or(&[]);
    // The selected zooms, with the slide each returns after.
    let zooms: Vec<(ShapeId, SlideId, Zoom)> = siblings
        .iter()
        .filter(|x| sel.shapes.contains(&x.id))
        .filter_map(|x| x.zoom.as_ref().map(|z| (x.id, return_slide(doc, siblings, z), z.clone())))
        .collect();
    if zooms.is_empty() {
        return Err(bad(CMD, "select a zoom first"));
    }
    // Change Image: the chosen picture, read before anything changes.
    let source = match str_param(p, "image") {
        Some(path) => Some(json!({"path": path})),
        None if p.get("data").is_some() || p.get("path").is_some() => Some(p.clone()),
        None => None,
    };
    let image = match source {
        Some(src) => {
            let (name, bytes) = super::insert::media_bytes(&src, CMD)?;
            let ct = super::insert::content_type(&name, &bytes);
            if !matches!(ct, "image/png" | "image/jpeg" | "image/gif" | "image/bmp") || deckcraft_render::decode_image(&bytes).is_none() {
                return Err(bad(CMD, format!("{name}: the picture can't be read")));
            }
            Some((name, ct, bytes))
        }
        None => None,
    };
    // Reset Image: a fresh picture of each target, as Insert ▸ Zoom makes it.
    let reset = bool_param(p, "resetImage") == Some(true) && image.is_none();
    let scale = (480.0 / doc.slide_size.width.max(1.0)).clamp(0.05, 4.0);
    let previews: Vec<(SlideId, Vec<u8>)> = if reset {
        let mut v: Vec<(SlideId, Vec<u8>)> = vec![];
        for (_, _, z) in &zooms {
            if let Some(i) = doc.slide_index(z.target)
                && !v.iter().any(|(t, _)| *t == z.target)
            {
                v.push((z.target, super::file::render_png(doc, i, scale, false).0));
            }
        }
        v
    } else {
        vec![]
    };
    let background = bool_param(p, "background");
    let back = bool_param(p, "returnToZoom");
    let duration = f64_param(p, "durationMs").map(|d| d.clamp(0.0, f64::from(MAX_DURATION_MS)).round() as u32);
    s.edit(|doc, sel| {
        let chosen = match image {
            Some((name, ct, bytes)) => Some(doc.add_media(&name, ct, bytes).ok_or_else(|| bad(CMD, NO_ID_SPACE))?),
            None => None,
        };
        let mut fresh: Vec<(SlideId, deckcraft_model::MediaId)> = vec![];
        for (t, png) in previews {
            let index = doc.slide_index(t).unwrap_or(0);
            fresh.push((t, doc.add_media(&format!("zoom-{}.png", index + 1), "image/png", png).ok_or_else(|| bad(CMD, NO_ID_SPACE))?));
        }
        let list = crate::shapes_mut(doc, sel).ok_or_else(|| bad(CMD, "no slide"))?;
        let mut ids = vec![];
        for sh in list.iter_mut() {
            let Some((_, last, _)) = zooms.iter().find(|(id, _, _)| *id == sh.id) else { continue };
            let Some(z) = sh.zoom.as_mut() else { continue };
            let target = z.target;
            match background {
                Some(true) => z.set_attr("showBg", Some("0")),
                Some(false) => z.set_attr("showBg", None),
                None => {}
            }
            if let Some(ms) = duration {
                z.transition_ms = ms;
            }
            let media = if let Some(m) = chosen {
                z.set_attr("imageType", Some("cover"));
                Some(m)
            } else if reset {
                z.set_attr("imageType", Some("preview"));
                fresh.iter().find(|(t, _)| *t == target).map(|(_, m)| *m)
            } else {
                None
            };
            if let (Some(m), ShapeKind::Picture { fill }) = (media, &mut sh.kind) {
                fill.media = m;
            }
            if let Some(on) = back {
                if on {
                    let link = sh.click.get_or_insert_with(|| Hyperlink {
                        action: Action::Slide { slide: target },
                        tooltip: String::new(),
                        highlight_click: false,
                        zoom_return: None,
                        history: None,
                        target_frame: None,
                        sound: None,
                        stop_sound: false,
                    });
                    link.zoom_return = Some(*last);
                } else if let Some(link) = sh.click.as_mut() {
                    link.zoom_return = None;
                }
            }
            ids.push(sh.id);
        }
        Ok(json!({"ids": ids}))
    })
}

/// One zoom tile: the slide it shows and jumps to, and the slide after which the show returns.
struct Target {
    slide: SlideId,
    index: usize,
    last: SlideId,
}

/// `n` tiles of `aspect` (w / h) laid out in a centred grid inside `area`.
fn grid(n: usize, area: Xfrm, aspect: f64) -> Vec<Xfrm> {
    let cols = (n as f64).sqrt().ceil().max(1.0) as usize;
    let rows = n.div_ceil(cols).max(1);
    let gap = 12.0;
    let cw = (area.w - gap * (cols as f64 - 1.0)) / cols as f64;
    let ch = (area.h - gap * (rows as f64 - 1.0)) / rows as f64;
    let (w, h) = if cw / ch > aspect { (ch * aspect, ch) } else { (cw, cw / aspect) };
    // A single slide zoom is a quarter of the slide wide, as PowerPoint inserts it.
    let (w, h) = if n == 1 { (w.min(area.w / 2.0), h.min(area.w / 2.0 / aspect)) } else { (w, h) };
    let total_w = cols.min(n) as f64 * w + gap * (cols.min(n) as f64 - 1.0);
    let total_h = rows as f64 * h + gap * (rows as f64 - 1.0);
    let (x0, y0) = (area.x + (area.w - total_w) / 2.0, area.y + (area.h - total_h) / 2.0);
    (0..n).map(|k| Xfrm::new(x0 + (k % cols) as f64 * (w + gap), y0 + (k / cols) as f64 * (h + gap), w, h)).collect()
}

fn indices(p: &Value, key: &str, n: usize, what: &str) -> Result<Vec<usize>> {
    let Some(Value::Array(a)) = p.get(key) else { return Ok(vec![]) };
    let mut v = vec![];
    for x in a {
        let i = x
            .as_u64()
            .map(|i| i as usize)
            .filter(|i| *i < n)
            .ok_or_else(|| bad("insert.zoom", format!("there is no {what} {x} (indices count from 0)")))?;
        if !v.contains(&i) {
            v.push(i);
        }
    }
    Ok(v)
}

fn zoom(s: &mut Session, p: &Value) -> Result<Value> {
    let kind = str_param(p, "kind").unwrap_or("slide");
    let st = s.doc()?;
    let doc = &st.doc;
    let n = doc.slides.len();
    let targets: Vec<Target> = match kind {
        "slide" => indices(p, "slides", n, "slide")?
            .into_iter()
            .filter_map(|i| doc.slides.get(i).map(|sl| Target { slide: sl.id, index: i, last: sl.id }))
            .collect(),
        "section" => {
            let secs = indices(p, "sections", doc.sections.len(), "section")?;
            secs.into_iter()
                .filter_map(|k| {
                    let sec = doc.sections.get(k)?;
                    let first = *sec.slides.first()?;
                    let last = *sec.slides.last()?;
                    Some(Target { slide: first, index: doc.slide_index(first)?, last })
                })
                .collect()
        }
        "summary" => {
            let mut starts = indices(p, "slides", n, "slide")?;
            if starts.is_empty() {
                // Default: the first slide of every section, or every slide's start when there are none.
                starts = doc.sections.iter().filter_map(|sec| sec.slides.first().and_then(|id| doc.slide_index(*id))).collect();
            }
            starts.sort_unstable();
            starts
                .iter()
                .enumerate()
                .filter_map(|(k, &i)| {
                    // Each part runs to the slide before the next part (or the end).
                    let end = starts.get(k + 1).map(|j| j.saturating_sub(1)).unwrap_or(n.saturating_sub(1)).max(i);
                    Some(Target { slide: doc.slides.get(i)?.id, index: i, last: doc.slides.get(end)?.id })
                })
                .collect()
        }
        other => return Err(bad("insert.zoom", format!("unknown zoom kind `{other}` (slide, section or summary)"))),
    };
    if targets.is_empty() {
        return Err(bad("insert.zoom", "choose the slides (or sections) to zoom to"));
    }
    let back = bool_or(p, "returnToZoom", kind != "slide");
    let size = doc.slide_size;
    // Pictures of the targets, about 480 px wide.
    let scale = (480.0 / size.width.max(1.0)).clamp(0.05, 4.0);
    let pictures: Vec<(Vec<u8>, String)> = targets
        .iter()
        .map(|t| {
            let (png, _, _) = super::file::render_png(doc, t.index, scale, false);
            let title = doc.slides.get(t.index).map(|sl| sl.title()).unwrap_or_default();
            let label =
                if title.trim().is_empty() { format!("Slide {}", t.index + 1) } else { title.lines().next().unwrap_or("").trim().to_string() };
            (png, label)
        })
        .collect();
    let summary = kind == "summary";
    let zoom_kind = match kind {
        "section" => ZoomKind::Section,
        "summary" => ZoomKind::Summary,
        _ => ZoomKind::Slide,
    };
    let first_target = targets.iter().map(|t| t.index).min().unwrap_or(0);
    s.edit(|doc, sel| {
        let aspect = size.width / size.height.max(1.0);
        let area = if summary {
            Xfrm::new(size.width * 0.06, size.height * 0.26, size.width * 0.88, size.height * 0.66)
        } else if targets.len() == 1 {
            Xfrm::new(size.width * 0.5, size.height * 0.5, size.width * 0.45, size.height * 0.45)
        } else {
            Xfrm::new(size.width * 0.08, size.height * 0.12, size.width * 0.84, size.height * 0.8)
        };
        let boxes = grid(targets.len(), area, aspect);
        let mut shapes = vec![];
        for ((t, (png, label)), b) in targets.iter().zip(pictures).zip(boxes) {
            let media = doc.add_media(&format!("zoom-{}.png", t.index + 1), "image/png", png).ok_or_else(|| bad("insert.zoom", NO_ID_SPACE))?;
            let id = ShapeId(doc.alloc_id().ok_or_else(|| bad("insert.zoom", NO_ID_SPACE))?);
            shapes.push(Shape {
                id,
                name: format!(
                    "{} Zoom {}",
                    if summary {
                        "Summary"
                    } else if kind == "section" {
                        "Section"
                    } else {
                        "Slide"
                    },
                    t.index + 1
                ),
                descr: label.clone(),
                xfrm: Some(b),
                kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
                click: Some(Hyperlink {
                    action: Action::Slide { slide: t.slide },
                    tooltip: label,
                    highlight_click: false,
                    zoom_return: back.then_some(t.last),
                    history: None,
                    target_frame: None,
                    sound: None,
                    stop_sound: false,
                }),
                zoom: Some(Zoom { kind: zoom_kind, target: t.slide, transition_ms: 1000, attrs: vec![] }),
                ..Default::default()
            });
        }
        let ids: Vec<ShapeId> = shapes.iter().map(|x| x.id).collect();
        if summary {
            // A new Title Only slide before the first part, as PowerPoint makes it.
            let layout =
                defaults::layout_of_kind(doc, LayoutType::TitleOnly).or_else(|| doc.slides.get(first_target).map(|x| x.layout)).unwrap_or_default();
            let mut slide = defaults::new_slide(doc, layout).ok_or_else(|| bad("insert.zoom", NO_ID_SPACE))?;
            if let Some(sh) = slide.shapes.iter_mut().find(|x| x.ph_type().is_some_and(|k| k.is_title())) {
                sh.text = Some(TextBody::from_text("Summary"));
            }
            slide.shapes.extend(shapes);
            let at = first_target.min(doc.slides.len());
            doc.slides.insert(at, Arc::new(slide));
            sel.slide = at;
            sel.slides.clear();
        } else {
            let list = crate::shapes_mut(doc, sel).ok_or_else(|| bad("insert.zoom", "no slide"))?;
            list.extend(shapes);
        }
        sel.shapes = ids.clone();
        sel.text = None;
        Ok(json!({"kind": kind, "ids": ids, "returnToZoom": back, "slide": sel.slide}))
    })
}

/// The presentation with every live zoom's picture (see [`Zoom::live`]) replaced by a picture of
/// its target slide as it is now, for formats that save the picture (the .pptx fallback). A zoom
/// with Zoom Background on gets a picture without the target's background. `None` when there is
/// no such zoom.
pub fn refresh_pictures(doc: &deckcraft_model::Presentation) -> Option<deckcraft_model::Presentation> {
    type Key = (SlideId, bool);
    let key = |z: &Zoom| (z.target, z.show_background());
    let mut targets: Vec<Key> = vec![];
    for sl in &doc.slides {
        deckcraft_model::walk(&sl.shapes, &mut |s, _| {
            if let (ShapeKind::Picture { .. }, Some(z)) = (&s.kind, &s.zoom)
                && z.live()
                && doc.slide_index(z.target).is_some()
                && !targets.contains(&key(z))
            {
                targets.push(key(z));
            }
        });
    }
    if targets.is_empty() {
        return None;
    }
    let scale = (480.0 / doc.slide_size.width.max(1.0)).clamp(0.05, 4.0);
    let mut out = doc.clone();
    let mut media: Vec<(Key, deckcraft_model::MediaId)> = vec![];
    for (t, bg) in targets {
        let Some(index) = doc.slide_index(t) else { continue };
        let (png, _, _) = super::file::render_png_with(doc, index, scale, false, !bg);
        if let Some(m) = out.add_media(&format!("zoom-{}.png", index + 1), "image/png", png) {
            media.push(((t, bg), m));
        }
    }
    fn set(shapes: &mut [Shape], media: &[(Key, deckcraft_model::MediaId)], depth: usize) {
        for s in shapes {
            let target = s.zoom.as_ref().filter(|z| z.live()).map(|z| (z.target, z.show_background()));
            match &mut s.kind {
                ShapeKind::Picture { fill } => {
                    if let Some((_, m)) = target.and_then(|t| media.iter().find(|(k, _)| *k == t)) {
                        fill.media = *m;
                    }
                }
                ShapeKind::Group { children, .. } if depth < 64 => set(children, media, depth + 1),
                _ => {}
            }
        }
    }
    for sl in &mut out.slides {
        set(&mut Arc::make_mut(sl).shapes, &media, 0);
    }
    Some(out)
}
