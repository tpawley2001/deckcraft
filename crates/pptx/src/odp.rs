//! OpenDocument Presentation (`.odp`) import, written from the public OASIS ODF 1.3 standard.
//!
//! A first slice: slides, their size, text frames (paragraphs, lists, spans with font, size,
//! bold, italic, underline, colour, alignment), rectangles, ellipses and the common custom shapes
//! with their fill and outline, lines, pictures, tables, groups (flattened), rotation and speaker
//! notes. Embedded chart objects of the common classes open as editable charts from their local
//! data table (`odp_chart`); other charts open as their replacement picture. Each master page
//! becomes a layout carrying its background and decorative shapes. The main sequence's entrance,
//! exit and motion-path effects become animations. Everything else is skipped.
//! Sizes, counts and depths are bounded as in the PPTX reader.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_geom::{Size, Xfrm};
use deckcraft_model::style::Shadow;
use deckcraft_model::table::{Cell, Row, Table};
use deckcraft_model::text::{Align, Anchor, Bullet, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{ColorRef, Effects, Fill, Geom, LayoutType, Line, Presentation, Shape, ShapeId, ShapeKind, defaults};

use crate::PptxError;
use crate::xml::{El, Node};

const MIME: &str = "application/vnd.oasis.opendocument.presentation";
const MAX_XML: u64 = 64 << 20;
const MAX_MEDIA: u64 = 200 << 20;
const MAX_PAGES: usize = 5_000;
const MAX_SHAPES: usize = 20_000;
const MAX_GROUP_DEPTH: usize = 16;
const MAX_MASTERS: usize = 200;
const MAX_TABLE: usize = 1_000;
/// Animation effects read per page.
const MAX_EFFECTS: usize = 10_000;

/// Is this an OpenDocument presentation? A zip whose `mimetype` entry says so or, failing that,
/// whose `META-INF/manifest.xml` gives that media type for the package root (ODF 1.3 Part 2,
/// §3.3 and §4.3). An Open XML package (with `[Content_Types].xml`) never is.
pub fn sniff(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"PK") {
        return false;
    }
    let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else { return false };
    if z.index_for_name("[Content_Types].xml").is_some() {
        return false;
    }
    if let Ok(f) = z.by_name("mimetype") {
        let mut s = String::new();
        if f.take(200).read_to_string(&mut s).is_ok() && s.trim() == MIME {
            return true;
        }
    }
    let Some(manifest) = entry(&mut z, "META-INF/manifest.xml", MAX_XML) else { return false };
    let Ok(doc) = crate::xml::parse(&manifest) else { return false };
    doc.root.children_named("file-entry").any(|e| e.attr("full-path") == Some("/") && e.attr("media-type").map(str::trim) == Some(MIME))
}

/// The picture a `draw:frame` shows: its `draw:image` alternatives are in order of preference (ODF 1.3
/// Part 3 §10.4.2), so the first readable one whose bytes are a raster or metafile type we draw wins;
/// failing that, the first readable one (an SVG-only frame still opens as a picture). Returns the file
/// name and its bytes.
fn frame_image(cx: &mut Ctx, el: &El) -> Option<(String, Vec<u8>)> {
    let mut fallback = None;
    for img in el.children_named("image") {
        let Some(href) = img.attr("href") else { continue };
        if href.contains("://") {
            continue;
        }
        let Some(data) = entry(&mut cx.zip, href.trim_start_matches("./"), MAX_MEDIA) else { continue };
        let file = href.rsplit('/').next().unwrap_or(href).to_string();
        if drawable_type(&data).is_some() {
            return Some((file, data));
        }
        if fallback.is_none() {
            fallback = Some((file, data));
        }
    }
    fallback
}

/// The content type of raster or metafile bytes we can draw, from their signature (not the file name).
fn drawable_type(b: &[u8]) -> Option<&'static str> {
    let le32 = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let le16 = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]));
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.starts_with(b"BM") {
        Some("image/bmp")
    } else if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
        Some("image/tiff")
    } else if le32(0) == Some(1) && le32(40) == Some(0x464D_4520) {
        Some("image/x-emf")
    } else if b.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) || (matches!(le16(0), Some(1 | 2)) && le16(2) == Some(9)) {
        Some("image/x-wmf")
    } else {
        None
    }
}

fn entry(z: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str, max: u64) -> Option<Vec<u8>> {
    let f = z.by_name(name).ok()?;
    if f.size() > max {
        log::warn!("odp: {name} is too large ({} bytes)", f.size());
        return None;
    }
    let mut v = Vec::new();
    f.take(max).read_to_end(&mut v).ok()?;
    Some(v)
}

/// A length (`2.5cm`, `10mm`, `1in`, `12pt`, `1pc`, `16px`) in points.
fn length(v: &str) -> Option<f64> {
    let v = v.trim();
    let split = v.find(|c: char| c.is_ascii_alphabetic() || c == '%').unwrap_or(v.len());
    let (n, unit) = v.split_at(split);
    let n: f64 = n.trim().parse().ok().filter(|x: &f64| x.is_finite())?;
    let k = match unit {
        "cm" => 72.0 / 2.54,
        "mm" => 72.0 / 25.4,
        "in" | "inch" => 72.0,
        "pt" | "" => 1.0,
        "pc" => 12.0,
        "px" => 0.75,
        _ => return None,
    };
    Some((n * k).clamp(-1.0e6, 1.0e6))
}

fn color(v: &str) -> Option<ColorRef> {
    Rgba::from_hex(v.trim().trim_start_matches('#')).map(ColorRef::rgb)
}

/// One style: family, parent and the properties of its `*-properties` children (local names).
#[derive(Clone, Debug, Default)]
struct Style {
    parent: Option<String>,
    props: HashMap<String, String>,
}

#[derive(Default)]
struct Styles {
    named: HashMap<(String, String), Style>,
    defaults: HashMap<String, Style>,
    /// `draw:gradient` definitions by name.
    gradients: HashMap<String, El>,
    /// `draw:hatch` definitions by name.
    hatches: HashMap<String, El>,
    /// `draw:fill-image` picture paths by name.
    images: HashMap<String, String>,
}

impl Styles {
    fn add_from(&mut self, container: &El) {
        for st in container.elements() {
            if let Some(n) = st.attr("name") {
                if st.is("gradient") {
                    self.gradients.insert(n.to_string(), st.clone());
                    continue;
                }
                if st.is("hatch") {
                    self.hatches.insert(n.to_string(), st.clone());
                    continue;
                }
                if st.is("fill-image") {
                    if let Some(h) = st.attr("href") {
                        self.images.insert(n.to_string(), h.trim_start_matches("./").to_string());
                    }
                    continue;
                }
            }
            let family = st.attr("family").unwrap_or("").to_string();
            let mut s = Style { parent: st.attr("parent-style-name").map(str::to_string), props: HashMap::new() };
            for p in st.elements().filter(|e| e.local().ends_with("-properties")) {
                for (k, v) in &p.attrs {
                    let local = k.rsplit_once(':').map_or(k.as_str(), |x| x.1);
                    s.props.insert(local.to_string(), v.clone());
                }
            }
            if st.is("default-style") {
                self.defaults.insert(family, s);
            } else if st.is("style")
                && let Some(n) = st.attr("name")
            {
                self.named.insert((family, n.to_string()), s);
            }
        }
    }

    /// Property `key` of style `name` (family `family`), following parents, then the default.
    fn get(&self, family: &str, name: Option<&str>, key: &str) -> Option<String> {
        let mut cur = name.map(str::to_string);
        for _ in 0..32 {
            let Some(n) = cur else { break };
            let Some(s) = self.named.get(&(family.to_string(), n)) else { break };
            if let Some(v) = s.props.get(key) {
                return Some(v.clone());
            }
            cur = s.parent.clone();
        }
        self.defaults.get(family).and_then(|s| s.props.get(key).cloned())
    }
}

struct Ctx<'a> {
    styles: Styles,
    zip: zip::ZipArchive<std::io::Cursor<&'a [u8]>>,
    shapes: usize,
    /// Fill images by name, added to the presentation's media.
    images: HashMap<String, deckcraft_model::MediaId>,
    /// The current page's shapes by their `draw:id` / `xml:id`, for animation targets.
    ids: HashMap<String, ShapeId>,
}

/// Read an `.odp` package.
pub fn import(bytes: &[u8]) -> Result<Presentation, PptxError> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| PptxError::NotPptx(e.to_string()))?;
    let content = entry(&mut zip, "content.xml", MAX_XML).ok_or_else(|| PptxError::NotPptx("no content.xml".into()))?;
    let content = crate::xml::parse(&content)?;
    let styles_doc = entry(&mut zip, "styles.xml", MAX_XML).and_then(|b| crate::xml::parse(&b).ok());
    let mut styles = Styles::default();
    let mut size = defaults::WIDE;
    if let Some(sd) = &styles_doc {
        for c in sd.root.elements() {
            if c.is("styles") || c.is("automatic-styles") {
                styles.add_from(c);
            }
        }
        // The first page layout gives the slide size.
        if let Some(pl) = sd.root.find("page-layout-properties")
            && let (Some(w), Some(h)) = (pl.attr("page-width").and_then(length), pl.attr("page-height").and_then(length))
            && w > 1.0
            && h > 1.0
        {
            size = Size::new(w.min(4000.0), h.min(4000.0));
        }
    }
    let mut p = defaults::blank_presentation(size, Default::default(), false);
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).or_else(|| p.masters.first().and_then(|m| m.layouts.first().map(|l| l.id)));
    let Some(layout) = layout else { return Err(PptxError::Unsupported("no layout".into())) };
    let mut cx = Ctx { styles, zip, shapes: 0, images: HashMap::new(), ids: HashMap::new() };
    let named: Vec<(String, String)> = cx.styles.images.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for (name, path) in named.into_iter().take(MAX_MASTERS) {
        if !path.contains("://")
            && let Some(data) = entry(&mut cx.zip, &path, MAX_MEDIA)
        {
            let file = path.rsplit('/').next().unwrap_or(&path).to_string();
            if let Some(media) = p.add_media(&file, crate::mime_for(&file), data) {
                cx.images.insert(name, media);
            }
        }
    }
    // Master pages use styles.xml's automatic styles, whose names content.xml may reuse: read
    // them before content's styles are added.
    let mut master_layouts: HashMap<String, deckcraft_model::LayoutId> = HashMap::new();
    if let Some(ms) = styles_doc.as_ref().and_then(|d| d.root.child("master-styles")) {
        for mp in ms.children_named("master-page").take(MAX_MASTERS) {
            let Some(name) = mp.attr("name") else { continue };
            let Some(base) = p.layout(layout).map(|(_, l)| l.clone()) else { break };
            let mut shapes = Vec::new();
            for el in mp.elements() {
                // Placeholders only describe where slide text goes; slides carry their own.
                if el.attr("class").is_none() && !el.is("notes") {
                    shapes_of(&mut cx, &mut p, el, &mut shapes, 0);
                }
            }
            let Some(id) = p.alloc_id().map(deckcraft_model::LayoutId) else { break };
            let lay = deckcraft_model::Layout {
                id,
                name: mp.attr("display-name").unwrap_or(name).to_string(),
                shapes,
                background: page_background(&cx, mp.attr("style-name")),
                ..base
            };
            if let Some(m) = p.masters.first_mut() {
                Arc::make_mut(m).layouts.push(lay);
                master_layouts.insert(name.to_string(), id);
            }
        }
    }
    if let Some(a) = content.root.child("automatic-styles") {
        cx.styles.add_from(a);
    }
    let pres = content.root.path(&["body", "presentation"]).ok_or_else(|| PptxError::NotPptx("no office:presentation".into()))?;
    for page in pres.children_named("page").take(MAX_PAGES) {
        let lay = page.attr("master-page-name").and_then(|m| master_layouts.get(m)).copied().unwrap_or(layout);
        let Some(mut slide) = defaults::new_slide(&mut p, lay) else { break };
        slide.shapes.clear();
        slide.background = page_background(&cx, page.attr("style-name"));
        slide.transition = page_transition(&cx, page.attr("style-name"));
        slide.name = page.attr("name").unwrap_or("").to_string();
        cx.ids.clear();
        for el in page.elements() {
            if el.is("notes") {
                for f in el.children_named("frame") {
                    if f.attr("class") == Some("notes")
                        && let Some(tb) = f.child("text-box")
                    {
                        slide.notes = text_body(&cx, tb, false);
                    }
                }
            } else {
                shapes_of(&mut cx, &mut p, el, &mut slide.shapes, 0);
            }
        }
        slide.animations = page_animations(page, &cx.ids);
        p.slides.push(Arc::new(slide));
    }
    if p.slides.is_empty()
        && let Some(s) = defaults::new_slide(&mut p, layout)
    {
        p.slides.push(Arc::new(s));
    }
    Ok(p)
}

/// A page's or master page's background from its `drawing-page` style.
fn page_background(cx: &Ctx, style: Option<&str>) -> Option<deckcraft_model::Background> {
    style?;
    let fill = fill_from(cx, &|k| cx.styles.get("drawing-page", style, k), false)?;
    (!fill.is_none()).then_some(deckcraft_model::Background::fill(fill))
}

/// A page's transition from its `drawing-page` style (`smil:type`, `smil:subtype`,
/// `smil:direction`, `presentation:transition-speed`, automatic advance after
/// `presentation:duration`).
fn page_transition(cx: &Ctx, style: Option<&str>) -> Option<deckcraft_model::anim::Transition> {
    style?;
    let g = |k: &str| cx.styles.get("drawing-page", style, k);
    let mut t = deckcraft_model::anim::Transition::default();
    let sub = g("subtype").unwrap_or_default();
    let reverse = g("direction").as_deref() == Some("reverse");
    let dir = |fwd: &str, rev: &str| if reverse { rev.to_string() } else { fwd.to_string() };
    let side = || match sub.as_str() {
        "fromRight" | "rightToLeft" => "r",
        "fromTop" | "topToBottom" => "u",
        "fromBottom" | "bottomToTop" => "d",
        _ => "l",
    };
    let (kind, option) = match g("type").as_deref() {
        Some("fade") => ("fade", if sub == "fadeOverColor" { "throughBlack".into() } else { "smoothly".into() }),
        Some("barWipe") => ("wipe", side().into()),
        Some("pushWipe") => ("push", side().into()),
        Some("slideWipe") => (if reverse { "uncover" } else { "cover" }, side().into()),
        Some("barnDoorWipe") => ("split", if sub == "horizontal" { dir("horzOut", "horzIn") } else { dir("vertOut", "vertIn") }),
        Some("irisWipe") => ("shape", if sub == "diamond" { "diamond".into() } else { dir("out", "in") }),
        Some("ellipseWipe") => ("shape", "circle".into()),
        Some("clockWipe") => ("clock", dir("clockwise", "counterClockwise")),
        Some("fanWipe") | Some("pinWheelWipe") => ("clock", "wedge".into()),
        Some("randomBarWipe") => ("randomBar", if sub == "horizontal" { "horz".into() } else { "vert".into() }),
        Some("checkerBoardWipe") => ("checker", if sub == "down" { "vert".into() } else { "horz".into() }),
        Some("blindsWipe") => ("blinds", if sub == "horizontal" { "horz".into() } else { "vert".into() }),
        Some("dissolve") => ("dissolve", String::new()),
        Some("zoom") => ("zoom", String::new()),
        Some(_) => ("fade", "smoothly".into()),
        None => ("none", String::new()),
    };
    let auto = g("transition-type").as_deref() == Some("automatic");
    let after = g("duration").and_then(|d| iso_ms(&d));
    if kind == "none" && !auto {
        return None;
    }
    t.kind = kind.into();
    t.option = option;
    t.duration_ms = match g("transition-speed").as_deref() {
        Some("slow") => 1000,
        Some("fast") => 500,
        _ => g("dur")
            .and_then(|d| d.trim_end_matches('s').parse::<f64>().ok())
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map_or(750, |v| (v * 1000.0).min(60_000.0) as u32),
    };
    if auto {
        t.advance_after_ms = Some(after.unwrap_or(0));
    }
    Some(t)
}

/// Milliseconds of an ISO 8601 duration such as `PT5S` or `PT00H01M02.5S`.
fn iso_ms(d: &str) -> Option<u32> {
    let t = d.trim().strip_prefix("PT")?;
    let mut total = 0.0;
    let mut num = String::new();
    for ch in t.chars() {
        match ch {
            '0'..='9' | '.' => num.push(ch),
            'H' | 'M' | 'S' => {
                let v: f64 = num.parse().ok()?;
                total += v * match ch {
                    'H' => 3600.0,
                    'M' => 60.0,
                    _ => 1.0,
                };
                num.clear();
            }
            _ => return None,
        }
    }
    (total.is_finite()).then(|| (total * 1000.0).min(86_400_000.0) as u32)
}

/// A fill from style properties read through `g`: solid, gradient, bitmap, hatch or none. `implicit`: a
/// fill colour with no `draw:fill` counts as solid.
fn fill_from(cx: &Ctx, g: &dyn Fn(&str) -> Option<String>, implicit: bool) -> Option<Fill> {
    match g("fill").as_deref() {
        Some("none") => Some(Fill::None),
        None if !implicit => None,
        Some("gradient") => {
            g("fill-gradient-name").and_then(|n| gradient(cx, &n)).or_else(|| g("fill-color").and_then(|c| color(&c)).map(Fill::solid))
        }
        Some("bitmap") => g("fill-image-name")
            .and_then(|n| cx.images.get(&n).copied())
            .map(|media| {
                let mut pf = deckcraft_model::style::PictureFill { media, ..Default::default() };
                if g("repeat").as_deref() != Some("stretch") {
                    pf.mode =
                        deckcraft_model::style::PictureMode::Tile { tx: 0.0, ty: 0.0, sx: 1.0, sy: 1.0, flip: "none".into(), align: "tl".into() };
                }
                Fill::Picture(pf)
            })
            .or_else(|| g("fill-color").and_then(|c| color(&c)).map(Fill::solid)),
        Some("hatch") => g("fill-hatch-name").and_then(|n| hatch(cx, &n, g)).or_else(|| g("fill-color").and_then(|c| color(&c)).map(Fill::solid)),
        _ => g("fill-color").and_then(|c| color(&c)).map(Fill::solid),
    }
}

/// A `draw:hatch` as the nearest line pattern: its style, angle (snapped to 45 degrees) and line
/// distance pick the preset. The background is `draw:fill-color` when the hatch is drawn over a
/// solid fill, else transparent.
fn hatch(cx: &Ctx, name: &str, g: &dyn Fn(&str) -> Option<String>) -> Option<Fill> {
    use deckcraft_model::ColorTransform;
    use deckcraft_model::style::PatternFill;
    let el = cx.styles.hatches.get(name)?;
    let double = matches!(el.attr("style"), Some("double" | "triple"));
    let tenths: f64 = el.attr("rotation").and_then(|r| r.trim().parse().ok()).filter(|r: &f64| r.is_finite()).unwrap_or(0.0);
    let deg = (tenths / 10.0).rem_euclid(180.0);
    // Nearest of 0, 45, 90, 135 (180 wraps to 0); ties go to the lower angle.
    let angle = [0.0, 45.0, 90.0, 135.0, 180.0]
        .into_iter()
        .fold((0.0_f64, f64::INFINITY), |best, a| if (deg - a).abs() < best.1 { (a, (deg - a).abs()) } else { best })
        .0 as u32
        % 180;
    let dist = el.attr("distance").and_then(length).unwrap_or(6.0);
    let candidates: &[(f64, &str)] = match (double, angle) {
        (false, 0) => &[(3.0, "narHorz"), (4.0, "dkHorz"), (6.0, "horz")],
        (false, 90) => &[(3.0, "narVert"), (4.0, "dkVert"), (6.0, "vert")],
        (false, 45) => &[(3.0, "ltUpDiag"), (5.0, "upDiag")],
        (false, _) => &[(3.0, "ltDnDiag"), (5.0, "dnDiag")],
        (true, 0 | 90) => &[(3.0, "smGrid"), (6.0, "cross")],
        (true, _) => &[(5.0, "diagCross")],
    };
    let preset = candidates
        .iter()
        .fold(None::<(&str, f64)>, |best, &(d, p)| match best {
            Some((_, bd)) if (dist - d).abs() >= bd => best,
            _ => Some((p, (dist - d).abs())),
        })?
        .0;
    let fg = el.attr("color").and_then(color).unwrap_or_else(|| ColorRef::rgb(Rgba::BLACK));
    let bg = if g("fill-hatch-solid").as_deref() == Some("true") {
        g("fill-color").and_then(|c| color(&c)).unwrap_or_else(|| ColorRef::rgb(Rgba::WHITE))
    } else {
        ColorRef::rgb(Rgba::WHITE).with(ColorTransform::Alpha(0))
    };
    Some(Fill::Pattern(PatternFill { preset: preset.into(), fg, bg }))
}

/// A `draw:gradient`: linear and axial become linear stops, the rest path gradients centred on
/// `draw:cx/cy`.
fn gradient(cx: &Ctx, name: &str) -> Option<Fill> {
    use deckcraft_model::style::{Gradient, GradientShape, GradientStop};
    let el = cx.styles.gradients.get(name)?;
    let start = el.attr("start-color").and_then(color)?;
    let end = el.attr("end-color").and_then(color)?;
    let pct = |k: &str| {
        el.attr(k).and_then(|v| v.trim().trim_end_matches('%').parse::<f64>().ok()).filter(|v| v.is_finite()).map(|v| (v / 100.0).clamp(0.0, 1.0))
    };
    let border = pct("border").unwrap_or(0.0).min(0.99);
    // `draw:angle`: tenths of a degree (ODF 1.2) or with a unit, counter-clockwise; 0 runs top to bottom.
    let angle = el
        .attr("angle")
        .and_then(|a| {
            let a = a.trim();
            if let Some(d) = a.strip_suffix("deg") {
                d.parse::<f64>().ok()
            } else if let Some(r) = a.strip_suffix("rad") {
                r.parse::<f64>().ok().map(f64::to_degrees)
            } else {
                a.parse::<f64>().ok().map(|t| t / 10.0)
            }
        })
        .filter(|a| a.is_finite())
        .unwrap_or(0.0);
    let stop = |pos: f64, color: &ColorRef| GradientStop { pos, color: color.clone() };
    let (stops, shape) = match el.attr("style").unwrap_or("linear") {
        "linear" => (
            vec![stop(0.0, &start), stop(border, &start), stop(1.0, &end)],
            GradientShape::Linear { angle: (90.0 - angle).rem_euclid(360.0), scaled: false },
        ),
        // Axial: the start colour at both edges (widened by the border), the end colour in the middle.
        "axial" => (
            vec![stop(0.0, &start), stop(border / 2.0, &start), stop(0.5, &end), stop(1.0 - border / 2.0, &start), stop(1.0, &start)],
            GradientShape::Linear { angle: (90.0 - angle).rem_euclid(360.0), scaled: false },
        ),
        kind => {
            let (fx, fy) = (pct("cx").unwrap_or(0.5), pct("cy").unwrap_or(0.5));
            let path = if matches!(kind, "square" | "rectangular") { "rect" } else { "circle" };
            // ODF puts the end colour at the centre; DrawingML path stops run from the centre out.
            (
                vec![stop(0.0, &end), stop(1.0 - border, &start), stop(1.0, &start)],
                GradientShape::Path { path: path.into(), focus: [fx, fy, 1.0 - fx, 1.0 - fy] },
            )
        }
    };
    Some(Fill::Gradient(Gradient { stops, shape, flip: None, rotate_with_shape: true, tile: [0.0; 4] }))
}

/// The box of a drawing element: `svg:x/y/width/height`, turned by `draw:transform`.
fn xfrm_of(el: &El) -> Option<Xfrm> {
    let w = el.attr("width").and_then(length).unwrap_or(0.0).max(0.0);
    let h = el.attr("height").and_then(length).unwrap_or(0.0).max(0.0);
    let mut x = Xfrm::new(el.attr("x").and_then(length).unwrap_or(0.0), el.attr("y").and_then(length).unwrap_or(0.0), w, h);
    if let Some(t) = el.attr("transform") {
        // `rotate (a) translate (x y)`: turned about the top-left corner, counter-clockwise.
        let mut a = 0.0;
        let mut tr = (x.x, x.y);
        let mut rest = t;
        while let Some(i) = rest.find('(') {
            let name = rest.get(..i).unwrap_or("").trim();
            let Some(j) = rest.find(')') else { break };
            let args: Vec<&str> = rest.get(i + 1..j).unwrap_or("").split([' ', ',']).filter(|s| !s.is_empty()).collect();
            match name {
                "rotate" => a = args.first().and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0),
                "translate" => tr = (args.first().and_then(|v| length(v)).unwrap_or(0.0), args.get(1).and_then(|v| length(v)).unwrap_or(0.0)),
                _ => {}
            }
            rest = rest.get(j + 1..).unwrap_or("");
        }
        let (c, s) = (a.cos(), a.sin());
        let cx = tr.0 + w / 2.0 * c + h / 2.0 * s;
        let cy = tr.1 - w / 2.0 * s + h / 2.0 * c;
        x.x = cx - w / 2.0;
        x.y = cy - h / 2.0;
        x.rot = (-a.to_degrees()).rem_euclid(360.0);
    }
    x.is_finite().then_some(x)
}

/// A drawing's fill from its style. `implicit`: a fill colour with no `draw:fill` counts (shapes
/// default to a solid fill, text frames to none).
fn graphic_fill(cx: &Ctx, style: Option<&str>, implicit: bool) -> Option<Fill> {
    let g = |k: &str| cx.styles.get("graphic", style, k).or_else(|| cx.styles.get("presentation", style, k));
    fill_from(cx, &g, implicit)
}

fn graphic_line(cx: &Ctx, style: Option<&str>) -> Option<Line> {
    let g = |k: &str| cx.styles.get("graphic", style, k).or_else(|| cx.styles.get("presentation", style, k));
    match g("stroke").as_deref() {
        Some("none") => Some(Line::none()),
        Some(_) => {
            let c = g("stroke-color").and_then(|c| color(&c)).unwrap_or(ColorRef::rgb(Rgba::rgb(0x34, 0x65, 0xa4)));
            let w = g("stroke-width").and_then(|v| length(&v)).unwrap_or(0.0).max(0.0);
            Some(Line::solid(c, if w > 0.0 { w } else { 0.75 }))
        }
        None => None,
    }
}

/// The outer shadow of a drawing's style (`draw:shadow="visible"`), or `None`.
fn graphic_shadow(cx: &Ctx, style: Option<&str>) -> Option<Shadow> {
    let g = |k: &str| cx.styles.get("graphic", style, k).or_else(|| cx.styles.get("presentation", style, k));
    if g("shadow").as_deref().map(str::trim) != Some("visible") {
        return None;
    }
    let off = |k: &str| g(k).and_then(|v| length(&v)).unwrap_or(0.0);
    let (dx, dy) = (off("shadow-offset-x"), off("shadow-offset-y"));
    let rgb = g("shadow-color").and_then(|c| Rgba::from_hex(c.trim().trim_start_matches('#'))).unwrap_or(Rgba::rgb(0x80, 0x80, 0x80));
    let pct = g("shadow-opacity")
        .and_then(|v| v.trim().trim_end_matches('%').trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(100.0)
        .clamp(0.0, 100.0);
    let a = (pct / 100.0 * 255.0).round() as u8;
    let dist = dx.hypot(dy);
    let dir = if dist > 0.0 { dy.atan2(dx).to_degrees().rem_euclid(360.0) } else { 0.0 };
    let blur = g("shadow-blur").and_then(|v| length(&v)).unwrap_or(0.0).max(0.0);
    Some(Shadow {
        color: ColorRef::rgb(Rgba { a, ..rgb }),
        blur,
        dist,
        dir: if dir.is_finite() && dir < 360.0 { dir } else { 0.0 },
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: String::new(),
        rotate_with_shape: true,
    })
}

/// Set a shape's outer shadow from its style, keeping its other effects.
fn apply_shadow(cx: &Ctx, style: Option<&str>, sh: &mut Shape) {
    if let Some(s) = graphic_shadow(cx, style) {
        sh.effects.get_or_insert_with(Effects::default).outer_shadow = Some(s);
    }
}

fn preset_for(kind: &str) -> &'static str {
    match kind {
        "ellipse" | "circle" => "ellipse",
        "round-rectangle" => "roundRect",
        "isosceles-triangle" => "triangle",
        "right-triangle" => "rtTriangle",
        "diamond" => "diamond",
        "pentagon" => "pentagon",
        "hexagon" => "hexagon",
        "octagon" => "octagon",
        "parallelogram" => "parallelogram",
        "trapezoid" => "trapezoid",
        "right-arrow" => "rightArrow",
        "left-arrow" => "leftArrow",
        "up-arrow" => "upArrow",
        "down-arrow" => "downArrow",
        "left-right-arrow" => "leftRightArrow",
        "star4" => "star4",
        "star5" => "star5",
        "star6" => "star6",
        "star8" => "star8",
        "heart" => "heart",
        "smiley" => "smileyFace",
        "cloud" => "cloud",
        "moon" => "moon",
        "sun" => "sun",
        "can" => "can",
        "cube" => "cube",
        "frame" => "frame",
        "ring" => "donut",
        "block-arc" => "blockArc",
        "flowchart-process" => "flowChartProcess",
        "flowchart-decision" => "flowChartDecision",
        "flowchart-terminator" => "flowChartTerminator",
        "flowchart-document" => "flowChartDocument",
        _ => "rect",
    }
}

/// Deepest nesting of formula sub-expressions and equation references before a shape gives up.
const MAX_FORMULA_DEPTH: usize = 64;

/// The values `draw:equation` formulas and enhanced-path parameters may use (ODF 1.3 Part 3
/// §19.145, §19.170, §19.171): the view box, the shape's logical size, the modifiers and the named
/// equations, which are evaluated on first use and remembered.
struct Formulas<'a> {
    view: [f64; 4],
    log: (f64, f64),
    modifiers: Vec<f64>,
    source: HashMap<&'a str, &'a str>,
    done: HashMap<&'a str, f64>,
    busy: Vec<&'a str>,
}

impl<'a> Formulas<'a> {
    fn new(g: &'a El, view: [f64; 4], log: (f64, f64)) -> Self {
        let modifiers = g
            .attr("modifiers")
            .unwrap_or("")
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .map(|t| t.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0))
            .collect();
        let mut source = HashMap::new();
        for e in g.children_named("equation") {
            if let (Some(n), Some(f)) = (e.attr("name"), e.attr("formula")) {
                source.entry(n).or_insert(f);
            }
        }
        Formulas { view, log, modifiers, source, done: HashMap::new(), busy: Vec::new() }
    }

    /// A path parameter: a number, `?name` or `$N`.
    fn param(&mut self, t: &str) -> Option<f64> {
        let v = if let Some(name) = t.strip_prefix('?') {
            self.equation(name, 0)?
        } else if let Some(i) = t.strip_prefix('$') {
            self.modifier(i)?
        } else {
            t.parse::<f64>().ok()?
        };
        v.is_finite().then_some(v)
    }

    fn modifier(&self, index: &str) -> Option<f64> {
        let i: usize = index.parse().ok()?;
        Some(self.modifiers.get(i).copied().unwrap_or(0.0))
    }

    fn equation(&mut self, name: &str, depth: usize) -> Option<f64> {
        if let Some(v) = self.done.get(name) {
            return Some(*v);
        }
        if depth > MAX_FORMULA_DEPTH {
            return None;
        }
        let (&key, &formula) = self.source.get_key_value(name)?;
        if self.busy.contains(&key) {
            return None;
        }
        self.busy.push(key);
        let mut p = Expr { s: formula.as_bytes(), pos: 0 };
        let v = p.sum(self, depth + 1).filter(|_| p.at_end());
        self.busy.retain(|k| *k != key);
        let v = v.filter(|v| v.is_finite())?;
        self.done.insert(key, v);
        Some(v)
    }

    fn identifier(&self, id: &str) -> Option<f64> {
        let [x, y, w, h] = self.view;
        Some(match id {
            "pi" => std::f64::consts::PI,
            "left" => x,
            "top" => y,
            "right" => x + w,
            "bottom" => y + h,
            "width" => w,
            "height" => h,
            "xstretch" | "ystretch" => 0.0,
            "hasstroke" | "hasfill" => 1.0,
            "logwidth" => self.log.0,
            "logheight" => self.log.1,
            _ => return None,
        })
    }
}

/// A recursive-descent reader of one `draw:formula` (ODF 1.3 Part 3 §19.171).
struct Expr<'s> {
    s: &'s [u8],
    pos: usize,
}

impl Expr<'_> {
    fn skip_space(&mut self) {
        while self.s.get(self.pos).is_some_and(|c| c.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.skip_space();
        self.s.get(self.pos).copied()
    }
    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn at_end(&mut self) -> bool {
        self.peek().is_none()
    }
    fn word(&mut self) -> &str {
        let start = self.pos;
        while self.s.get(self.pos).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
            self.pos += 1;
        }
        std::str::from_utf8(self.s.get(start..self.pos).unwrap_or_default()).unwrap_or("")
    }
    fn finite(v: f64) -> Option<f64> {
        v.is_finite().then_some(v)
    }

    fn sum(&mut self, f: &mut Formulas, depth: usize) -> Option<f64> {
        if depth > MAX_FORMULA_DEPTH {
            return None;
        }
        let mut v = self.product(f, depth)?;
        loop {
            if self.eat(b'+') {
                v = Self::finite(v + self.product(f, depth)?)?;
            } else if self.eat(b'-') {
                v = Self::finite(v - self.product(f, depth)?)?;
            } else {
                return Some(v);
            }
        }
    }

    fn product(&mut self, f: &mut Formulas, depth: usize) -> Option<f64> {
        let mut v = self.unary(f, depth)?;
        loop {
            if self.eat(b'*') {
                v = Self::finite(v * self.unary(f, depth)?)?;
            } else if self.eat(b'/') {
                v = Self::finite(v / self.unary(f, depth)?)?;
            } else {
                return Some(v);
            }
        }
    }

    fn unary(&mut self, f: &mut Formulas, depth: usize) -> Option<f64> {
        if depth > MAX_FORMULA_DEPTH {
            return None;
        }
        if self.eat(b'-') {
            return Some(-self.unary(f, depth + 1)?);
        }
        if self.eat(b'+') {
            return self.unary(f, depth + 1);
        }
        self.primary(f, depth)
    }

    fn primary(&mut self, f: &mut Formulas, depth: usize) -> Option<f64> {
        let c = self.peek()?;
        if self.eat(b'(') {
            let v = self.sum(f, depth + 1)?;
            return self.eat(b')').then_some(v);
        }
        if c.is_ascii_digit() || c == b'.' {
            let start = self.pos;
            while self.s.get(self.pos).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
                self.pos += 1;
            }
            let t = std::str::from_utf8(self.s.get(start..self.pos)?).ok()?;
            return Self::finite(t.parse().ok()?);
        }
        if self.eat(b'$') {
            let i = self.word().to_string();
            return f.modifier(&i);
        }
        if self.eat(b'?') {
            let name = self.word().to_string();
            return f.equation(&name, depth + 1);
        }
        let id = self.word().to_string();
        if id.is_empty() {
            return None;
        }
        if !self.eat(b'(') {
            return f.identifier(&id);
        }
        let mut args = Vec::new();
        if !self.eat(b')') {
            loop {
                args.push(self.sum(f, depth + 1)?);
                if self.eat(b')') {
                    break;
                }
                if !self.eat(b',') {
                    return None;
                }
            }
        }
        let v = match (id.as_str(), &args[..]) {
            ("abs", [a]) => a.abs(),
            ("sqrt", [a]) => a.sqrt(),
            ("sin", [a]) => a.sin(),
            ("cos", [a]) => a.cos(),
            ("tan", [a]) => a.tan(),
            ("atan", [a]) => a.atan(),
            ("atan2", [y, x]) => y.atan2(*x),
            ("min", [a, b]) => a.min(*b),
            ("max", [a, b]) => a.max(*b),
            ("if", [c, a, b]) => {
                if *c > 0.0 {
                    *a
                } else {
                    *b
                }
            }
            _ => return None,
        };
        Self::finite(v)
    }
}

/// Appends enhanced-path drawing in view-box coordinates to one `CustomPath::d`, keeping the
/// current point and the sub-path start for arcs and quadrants.
struct PathOut {
    origin: (f64, f64),
    d: String,
    cur: (f64, f64),
    start: (f64, f64),
}

impl PathOut {
    fn push(&mut self, letter: char, pts: &[(f64, f64)]) {
        if !self.d.is_empty() {
            self.d.push(' ');
        }
        self.d.push(letter);
        for &(x, y) in pts {
            // Snap rounding noise from arcs so the path reads cleanly (`-0` becomes `0`).
            let snap = |v: f64| {
                let r = (v * 1e9).round() / 1e9;
                if r.is_finite() { r + 0.0 } else { v }
            };
            self.d.push_str(&format!(" {} {}", snap(x - self.origin.0), snap(y - self.origin.1)));
        }
        if let Some(&last) = pts.last() {
            self.cur = last;
        }
        if letter == 'M' {
            self.start = self.cur;
        }
    }

    /// An elliptical arc about `c` with radii `r`, from parameter angle `a0` swept by `sweep`
    /// radians (positive turns clockwise on the page, y down), as cubic Béziers of at most a
    /// quarter turn each. The start is joined by `join` (`M` or `L`).
    fn arc(&mut self, join: char, c: (f64, f64), r: (f64, f64), a0: f64, sweep: f64) {
        let at = |a: f64| (c.0 + r.0 * a.cos(), c.1 + r.1 * a.sin());
        self.push(join, &[at(a0)]);
        let n = (sweep.abs() / std::f64::consts::FRAC_PI_2).ceil().clamp(1.0, 8.0);
        let step = sweep / n;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let mut a = a0;
        for _ in 0..n as usize {
            let b = a + step;
            let (p0, p3) = (at(a), at(b));
            let p1 = (p0.0 - k * r.0 * a.sin(), p0.1 + k * r.1 * a.cos());
            let p2 = (p3.0 + k * r.0 * b.sin(), p3.1 - k * r.1 * b.cos());
            self.push('C', &[p1, p2, p3]);
            a = b;
        }
    }

    /// A quarter ellipse from the current point to `p`, leaving horizontally (`x_first`) or vertically.
    fn quadrant(&mut self, p: (f64, f64), x_first: bool) {
        const K: f64 = 0.552_284_749_830_793_6;
        let (x0, y0) = self.cur;
        let (p1, p2) =
            if x_first { ((x0 + K * (p.0 - x0), y0), (p.0, p.1 - K * (p.1 - y0))) } else { ((x0, y0 + K * (p.1 - y0)), (p.0 - K * (p.0 - x0), p.1)) };
        self.push('C', &[p1, p2, p]);
    }
}

/// `A`/`B`/`W`/`V`: the ellipse in box `x1 y1 x2 y2` from the ray towards `x3 y3` to the ray
/// towards `x4 y4`; counter-clockwise on the page unless `clockwise`. Equal rays draw the whole ellipse.
fn box_arc(out: &mut PathOut, join: char, v: &[f64], clockwise: bool) -> Option<()> {
    let [x1, y1, x2, y2, x3, y3, x4, y4] = *v else { return None };
    let c = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    let r = ((x2 - x1).abs() / 2.0, (y2 - y1).abs() / 2.0);
    if r.0 <= 0.0 || r.1 <= 0.0 {
        out.push(join, &[(x3, y3)]);
        return Some(());
    }
    let angle = |x: f64, y: f64| ((y - c.1) / r.1).atan2((x - c.0) / r.0);
    let (a0, a1) = (angle(x3, y3), angle(x4, y4));
    let tau = std::f64::consts::TAU;
    let mut sweep = if clockwise { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
    if sweep.abs() < 1e-12 {
        sweep = if clockwise { tau } else { -tau };
    }
    out.arc(join, c, r, a0, sweep);
    Some(())
}

/// `T`/`U`: centre `cx cy`, radii `w h`, start and end angles in degrees, counter-clockwise on the
/// page from the positive x axis. The size is taken as the radii, as files in the wild use it:
/// an ellipse filling a 21600 box is written `U 10800 10800 10800 10800 0 360`.
fn angle_arc(out: &mut PathOut, join: char, v: &[f64]) -> Option<()> {
    let [cx, cy, w, h, t0, t1] = *v else { return None };
    let mut sweep = (t1 - t0).rem_euclid(360.0);
    if sweep < 1e-9 && (t1 - t0).abs() >= 1e-9 {
        sweep = 360.0;
    }
    // Page angles run clockwise (y down), so the page parameter is the negated angle.
    out.arc(join, (cx, cy), (w.abs(), h.abs()), -t0.to_radians(), -sweep.to_radians());
    Some(())
}

/// Custom geometry from `draw:enhanced-path` and `svg:viewBox` (ODF 1.3 Part 3 §19.145, §19.570):
/// `M L C Q Z` drawing commands, the arcs `T U A B W V` and quadrants `X Y` (turned into cubic
/// Béziers), `N` ends a sub-path, `F` turns its fill off and `S` its stroke. Parameters may be
/// numbers, `$N` modifiers or `?name` equations (§19.170, §19.171); `log` is the shape's size in
/// 1/100 mm (`logwidth`, `logheight`). `None` for unknown commands, a bad set count, a formula
/// that does not evaluate, a bad view box or no drawing.
fn enhanced_path_geom(g: &El, log: (f64, f64)) -> Option<Geom> {
    let vb: Vec<f64> = g
        .attr("viewBox")?
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(|t| t.parse::<f64>().ok().filter(|v| v.is_finite()))
        .collect::<Option<_>>()?;
    let [min_x, min_y, w, h] = vb[..] else { return None };
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let mut formulas = Formulas::new(g, [min_x, min_y, w, h], log);
    let fresh = || PathOut { origin: (min_x, min_y), d: String::new(), cur: (min_x, min_y), start: (min_x, min_y) };
    let mut paths = Vec::new();
    let mut out = fresh();
    let mut fill = deckcraft_geom::preset::FillMode::Norm;
    let mut stroke = true;
    let mut cmd: Option<char> = None;
    let mut nums: Vec<f64> = Vec::new();
    let tokens = g.attr("enhanced-path")?.split(|c: char| c.is_whitespace() || c == ',').filter(|t| !t.is_empty());
    for t in tokens.map(Some).chain(std::iter::once(None)) {
        if let Some(t) = t
            && (t.starts_with(['?', '$']) || t.parse::<f64>().is_ok())
        {
            if cmd.is_none() {
                return None;
            }
            nums.push(formulas.param(t)?);
            continue;
        }
        // A command letter (or the end): flush the pending command's number sets.
        if let Some(c) = cmd.take() {
            let per = match c {
                'M' | 'L' | 'X' | 'Y' => 2,
                'C' => 6,
                'Q' => 4,
                'T' | 'U' => 6,
                'A' | 'B' | 'W' | 'V' => 8,
                _ => 0,
            };
            if per == 0 || nums.is_empty() || !nums.len().is_multiple_of(per) {
                return None;
            }
            for (i, set) in nums.chunks(per).enumerate() {
                let line = if out.d.is_empty() { 'M' } else { 'L' };
                let pts: Vec<(f64, f64)> = set.chunks(2).filter_map(|p| if let [x, y] = *p { Some((x, y)) } else { None }).collect();
                match c {
                    'M' if i > 0 => out.push('L', &pts),
                    'M' | 'L' | 'C' | 'Q' => out.push(c, &pts),
                    // Quadrants alternate direction within one command.
                    'X' | 'Y' => {
                        let p = *pts.first()?;
                        out.quadrant(p, (c == 'X') == (i % 2 == 0));
                    }
                    'T' => angle_arc(&mut out, 'M', set)?,
                    'U' => angle_arc(&mut out, line, set)?,
                    'B' => box_arc(&mut out, 'M', set, false)?,
                    'V' => box_arc(&mut out, 'M', set, true)?,
                    'A' => box_arc(&mut out, line, set, false)?,
                    'W' => box_arc(&mut out, line, set, true)?,
                    _ => return None,
                }
            }
            nums.clear();
        }
        let Some(t) = t else { break };
        match t {
            "M" | "L" | "C" | "Q" | "T" | "U" | "A" | "B" | "W" | "V" | "X" | "Y" => cmd = t.chars().next(),
            // A close with nothing drawn before it does not make a sub-path.
            "Z" => {
                if !out.d.is_empty() {
                    out.d.push_str(" Z");
                    out.cur = out.start;
                }
            }
            "F" => fill = deckcraft_geom::preset::FillMode::None,
            "S" => stroke = false,
            "N" => {
                let done = std::mem::replace(&mut out, fresh());
                if !done.d.is_empty() {
                    paths.push(deckcraft_model::CustomPath { w, h, d: done.d, fill, stroke });
                }
                fill = deckcraft_geom::preset::FillMode::Norm;
                stroke = true;
            }
            _ => return None,
        }
    }
    if !out.d.is_empty() {
        paths.push(deckcraft_model::CustomPath { w, h, d: out.d, fill, stroke });
    }
    if paths.is_empty() { None } else { Some(Geom::custom(paths)) }
}

/// A new shape with a fresh id, or `None` when the deck has no ids left.
fn new_shape(p: &mut Presentation, name: &str, x: Xfrm) -> Option<Shape> {
    let id = ShapeId(p.alloc_id()?);
    Some(Shape { id, name: if name.is_empty() { format!("Shape {}", id.0) } else { name.to_string() }, xfrm: Some(x), ..Default::default() })
}

/// Read `el` into `out`, recording its `draw:id` / `xml:id` against the first shape it gave (a
/// flattened group's id names its first member).
fn shapes_of(cx: &mut Ctx, p: &mut Presentation, el: &El, out: &mut Vec<Shape>, depth: usize) {
    let before = out.len();
    shape_of(cx, p, el, out, depth);
    if let Some(sh) = out.get(before) {
        for (_, v) in el.attrs.iter().filter(|(k, _)| k.split_once(':').is_some_and(|(pre, local)| pre != "xmlns" && local == "id")) {
            cx.ids.entry(v.clone()).or_insert(sh.id);
        }
    }
}

fn shape_of(cx: &mut Ctx, p: &mut Presentation, el: &El, out: &mut Vec<Shape>, depth: usize) {
    if cx.shapes >= MAX_SHAPES || depth > MAX_GROUP_DEPTH {
        return;
    }
    let style = el.attr("style-name");
    let name = el.attr("name").unwrap_or("");
    match el.local() {
        "g" => {
            // A grouped drawing (ODF 1.3 Part 3 §10.3.15) stays one group shape. Children keep their
            // slide positions: the group's box and its child space are both the children's bounds.
            let mut kids = Vec::new();
            for c in el.elements() {
                shapes_of(cx, p, c, &mut kids, depth + 1);
            }
            if kids.is_empty() {
                return;
            }
            let bounds = kids.iter().filter_map(|k| k.xfrm.as_ref()).fold(None, |acc: Option<(f64, f64, f64, f64)>, x| {
                let (x0, y0, x1, y1) = (x.x, x.y, x.x + x.w, x.y + x.h);
                Some(match acc {
                    Some((a, b, c, d)) => (a.min(x0), b.min(y0), c.max(x1), d.max(y1)),
                    None => (x0, y0, x1, y1),
                })
            });
            let (x0, y0, x1, y1) = bounds.unwrap_or_default();
            let bbox = Xfrm::new(x0, y0, x1 - x0, y1 - y0);
            if !bbox.is_finite() {
                return;
            }
            let Some(mut sh) = new_shape(p, name, bbox) else { return };
            sh.kind = ShapeKind::Group { children: kids, child: bbox };
            cx.shapes += 1;
            out.push(sh);
        }
        "frame" => {
            let Some(x) = xfrm_of(el) else { return };
            if let Some(sh) = chart_frame(cx, p, el, name, x) {
                cx.shapes += 1;
                out.push(sh);
                return;
            }
            if let Some((file, data)) = frame_image(cx, el) {
                let ct = match crate::mime_for(&file) {
                    "application/octet-stream" => drawable_type(&data).unwrap_or("application/octet-stream"),
                    known => known,
                };
                let Some(media) = p.add_media(&file, ct, data) else { return };
                let Some(mut sh) = new_shape(p, name, x) else { return };
                sh.kind = ShapeKind::Picture { fill: deckcraft_model::style::PictureFill { media, ..Default::default() } };
                sh.descr = el.child("desc").map(|d| d.text()).unwrap_or_default();
                apply_shadow(cx, style, &mut sh);
                cx.shapes += 1;
                out.push(sh);
                return;
            }
            if let Some(t) = el.child("table") {
                let Some(mut sh) = new_shape(p, name, x) else { return };
                sh.kind = ShapeKind::Table(table(cx, t));
                cx.shapes += 1;
                out.push(sh);
                return;
            }
            if let Some(tb) = el.child("text-box") {
                let class = el.attr("class").unwrap_or("");
                let pstyle = el.attr("presentation:style-name").or(style);
                let Some(mut sh) = new_shape(p, name, x) else { return };
                sh.text_box = true;
                sh.fill = graphic_fill(cx, pstyle, false).or(Some(Fill::None));
                sh.line = graphic_line(cx, pstyle).or(Some(Line::none()));
                apply_shadow(cx, pstyle, &mut sh);
                let mut body = text_body(cx, tb, class == "outline");
                body_props(cx, pstyle, &mut body);
                default_sizes(&mut body, class);
                sh.text = Some(body);
                cx.shapes += 1;
                out.push(sh);
            }
        }
        "rect" | "ellipse" | "circle" | "custom-shape" => {
            let Some(x) = xfrm_of(el) else { return };
            let kind = match el.local() {
                "custom-shape" => el.child("enhanced-geometry").and_then(|g| g.attr("type")).unwrap_or("rectangle"),
                k => k,
            };
            let Some(mut sh) = new_shape(p, name, x) else { return };
            sh.geom = Geom::preset(preset_for(kind));
            if el.local() == "custom-shape"
                && let Some(g) = el.child("enhanced-geometry")
                && (g.attr("type").is_none() || (preset_for(kind) == "rect" && kind != "rectangle" && kind != "rect"))
                && let Some(geom) = enhanced_path_geom(g, (x.w * 2540.0 / 72.0, x.h * 2540.0 / 72.0))
            {
                sh.geom = geom;
            }
            sh.fill = graphic_fill(cx, style, true).or(Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0x72, 0x9f, 0xcf)))));
            sh.line = graphic_line(cx, style).or(Some(Line::solid(ColorRef::rgb(Rgba::rgb(0x34, 0x65, 0xa4)), 0.75)));
            apply_shadow(cx, style, &mut sh);
            if el.children_named("p").next().is_some() || el.children_named("list").next().is_some() {
                let mut body = text_body(cx, el, false);
                body.body.anchor = Some(Anchor::Middle);
                body_props(cx, style, &mut body);
                for para in &mut body.paragraphs {
                    para.props.align.get_or_insert(Align::Center);
                }
                sh.text = Some(body);
            }
            cx.shapes += 1;
            out.push(sh);
        }
        "line" => {
            let g = |k: &str| el.attr(k).and_then(length).unwrap_or(0.0);
            let (x1, y1, x2, y2) = (g("x1"), g("y1"), g("x2"), g("y2"));
            let mut x = Xfrm::new(x1.min(x2), y1.min(y2), (x2 - x1).abs(), (y2 - y1).abs());
            x.flip_h = x2 < x1;
            x.flip_v = y2 < y1;
            if !x.is_finite() {
                return;
            }
            let Some(mut sh) = new_shape(p, name, x) else { return };
            sh.geom = Geom::preset("line");
            sh.line = graphic_line(cx, style).or(Some(Line::solid(ColorRef::rgb(Rgba::rgb(0x34, 0x65, 0xa4)), 0.75)));
            apply_shadow(cx, style, &mut sh);
            cx.shapes += 1;
            out.push(sh);
        }
        _ => {}
    }
}

/// A frame's embedded chart object (`draw:object` naming a package directory whose
/// `content.xml` is an `office:chart`) as an editable chart shape; `None` when there is none or it
/// can't be converted, so the frame's replacement picture is used instead.
fn chart_frame(cx: &mut Ctx, p: &mut Presentation, el: &El, name: &str, x: Xfrm) -> Option<Shape> {
    let href = el.child("object")?.attr("href")?;
    if href.contains("://") {
        return None;
    }
    let dir = href.trim_start_matches("./").trim_end_matches('/');
    if dir.is_empty() {
        return None;
    }
    let content = entry(&mut cx.zip, &format!("{dir}/content.xml"), MAX_XML)?;
    let chart = crate::odp_chart::chart_from_object(&content)?;
    let mut sh = new_shape(p, name, x)?;
    sh.kind = ShapeKind::Chart(Box::new(chart));
    Some(sh)
}

/// Seconds of a SMIL clock value (`0.250s`, `0.25`, `250ms`) as milliseconds; 0 when not numeric.
fn smil_ms(v: Option<&str>) -> u32 {
    let v = v.unwrap_or("").trim();
    let (num, scale) = if let Some(n) = v.strip_suffix("ms") {
        (n, 1.0)
    } else if let Some(n) = v.strip_suffix('s') {
        (n, 1000.0)
    } else {
        (v, 1000.0)
    };
    match num.trim().parse::<f64>() {
        Ok(x) if x.is_finite() && x > 0.0 => (x * scale).round().min(86_400_000.0) as u32,
        _ => 0,
    }
}

/// The page's main-sequence entrance, exit and motion-path effects (ODF 1.3 Part 3 §19
/// `presentation:preset-class`, `presentation:node-type`). Other classes are left out.
fn page_animations(page: &El, ids: &HashMap<String, ShapeId>) -> Vec<deckcraft_model::anim::Animation> {
    use deckcraft_model::anim::{self, AnimClass, AnimStart, Animation};
    let mut out = Vec::new();
    let Some(seq) = page
        .children_named("par")
        .filter(|e| e.attr("presentation:node-type") == Some("timing-root"))
        .flat_map(|root| root.children_named("seq"))
        .find(|e| e.attr("presentation:node-type") == Some("main-sequence"))
    else {
        return out;
    };
    // Depth-first in document order, bounded.
    let mut stack: Vec<(&El, usize)> = seq.elements().map(|e| (e, 0)).collect();
    stack.reverse();
    while let Some((el, depth)) = stack.pop() {
        if out.len() >= MAX_EFFECTS {
            break;
        }
        let Some(class) = el.attr("presentation:preset-class") else {
            if depth < crate::xml::MAX_DEPTH && (el.is("par") || el.is("seq")) {
                let at = stack.len();
                stack.extend(el.elements().map(|e| (e, depth + 1)));
                if let Some(added) = stack.get_mut(at..) {
                    added.reverse();
                }
            }
            continue;
        };
        let class = match class {
            "entrance" => AnimClass::Entrance,
            "exit" => AnimClass::Exit,
            "motion-path" => AnimClass::Path,
            _ => continue,
        };
        let Some(shape) = el.elements().find_map(|c| c.attr("smil:targetElement")).and_then(|t| ids.get(t)).copied() else { continue };
        let start = match el.attr("presentation:node-type") {
            Some("with-previous") => AnimStart::WithPrevious,
            Some("after-previous") => AnimStart::AfterPrevious,
            _ => AnimStart::OnClick,
        };
        let mut a = Animation { shape, class, start, delay_ms: smil_ms(el.attr("smil:begin")), ..Default::default() };
        let mut duration = None;
        if class == AnimClass::Path {
            let Some(m) = el.find("animateMotion") else { continue };
            let path = m.attr("svg:path").unwrap_or("").trim();
            a.path = Some(if path.ends_with('E') { path.to_string() } else { format!("{path} E") });
            duration = Some(smil_ms(m.attr("smil:dur")));
            a.effect = "customPath".into();
        } else if let Some(f) = el.find("transitionFilter") {
            duration = Some(smil_ms(f.attr("smil:dur")));
            let entrance = match f.attr("smil:type").unwrap_or("") {
                "barWipe" => "wipe",
                "barnDoorWipe" => "split",
                "pinWheelWipe" => "wheel",
                "ellipseWipe" => "circle",
                "dissolve" => "dissolve",
                "checkerBoardWipe" => "checkerboard",
                "blindsWipe" => "blinds",
                "randomBarWipe" => "randomBars",
                _ => "fade",
            };
            a.effect = if class == AnimClass::Exit {
                anim::animation_info(entrance, AnimClass::Entrance)
                    .and_then(|i| anim::effect_for_preset(AnimClass::Exit, i.3))
                    .unwrap_or(anim::fallback_effect(AnimClass::Exit))
                    .to_string()
            } else {
                entrance.to_string()
            };
            if entrance == "wipe" {
                let rev = f.attr("smil:direction") == Some("reverse");
                a.option = match (f.attr("smil:subtype"), rev) {
                    (Some("topToBottom"), false) => "t",
                    (Some("topToBottom"), true) => "b",
                    (_, true) => "r",
                    _ => "l",
                }
                .into();
            }
        } else {
            a.effect = if class == AnimClass::Exit { "disappear" } else { "appear" }.into();
        }
        let Some(info) = anim::animation_info(&a.effect, class) else { continue };
        if a.option.is_empty() {
            a.option = info.5.first().map(|o| o.to_string()).unwrap_or_default();
        }
        a.duration_ms = duration.unwrap_or(info.4);
        a.preset_id = Some(info.3);
        a.preset_subtype = anim::subtype_from_option(&a.effect, &a.option);
        out.push(a);
    }
    out
}

/// A `table:table`: column widths, row heights, cell text and fill, and merged cells.
fn table(cx: &Ctx, t: &El) -> Table {
    let mut cols = Vec::new();
    for c in t.elements().flat_map(|e| {
        if e.is("table-columns") {
            e.children_named("table-column").collect()
        } else if e.is("table-column") {
            vec![e]
        } else {
            vec![]
        }
    }) {
        let n = c.attr("number-columns-repeated").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, MAX_TABLE);
        let w = cx.styles.get("table-column", c.attr("style-name"), "column-width").and_then(|v| length(&v)).filter(|w| *w > 0.0).unwrap_or(72.0);
        for _ in 0..n {
            if cols.len() < MAX_TABLE {
                cols.push(w.min(4000.0));
            }
        }
    }
    let mut rows: Vec<Row> = Vec::new();
    let row_els = t.elements().flat_map(|e| {
        if e.is("table-rows") {
            e.children_named("table-row").collect()
        } else if e.is("table-row") {
            vec![e]
        } else {
            vec![]
        }
    });
    for r in row_els.take(MAX_TABLE) {
        let height = cx
            .styles
            .get("table-row", r.attr("style-name"), "row-height")
            .or_else(|| cx.styles.get("table-row", r.attr("style-name"), "min-row-height"));
        let mut row = Row { height: height.and_then(|v| length(&v)).unwrap_or(0.0).clamp(0.0, 4000.0), cells: vec![], id: None };
        for c in r.elements().filter(|e| e.is("table-cell") || e.is("covered-table-cell")).take(MAX_TABLE) {
            let mut cell = Cell::new("");
            if c.is("covered-table-cell") {
                cell.h_merge = true;
            } else {
                cell.text = text_body(cx, c, false);
                let st = c.attr("style-name");
                let g = |k: &str| cx.styles.get("table-cell", st, k).or_else(|| cx.styles.get("graphic", st, k));
                cell.fill = match g("fill").as_deref() {
                    Some("none") => Some(Fill::None),
                    _ => g("fill-color").and_then(|v| color(&v)).map(Fill::solid),
                };
                cell.grid_span = c.attr("number-columns-spanned").and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, MAX_TABLE as u32);
                cell.row_span = c.attr("number-rows-spanned").and_then(|v| v.parse().ok()).unwrap_or(1).clamp(1, MAX_TABLE as u32);
                match g("textarea-vertical-align").or_else(|| g("vertical-align")).as_deref() {
                    Some("middle") => cell.anchor = Some(Anchor::Middle),
                    Some("bottom") => cell.anchor = Some(Anchor::Bottom),
                    _ => {}
                }
            }
            row.cells.push(cell);
        }
        rows.push(row);
    }
    // A covered cell under a vertical merge is v_merge, not h_merge.
    for ri in 0..rows.len() {
        let spans: Vec<usize> = rows.get(ri).map(|r| r.cells.iter().map(|c| c.row_span as usize).collect()).unwrap_or_default();
        for (ci, span) in spans.into_iter().enumerate() {
            for below in rows.iter_mut().skip(ri + 1).take(span.saturating_sub(1)) {
                if let Some(c) = below.cells.get_mut(ci) {
                    c.h_merge = false;
                    c.v_merge = true;
                }
            }
        }
    }
    let n = rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
    while cols.len() < n {
        cols.push(72.0);
    }
    let mut table = Table { cols, rows, style: "grid".into(), first_row: false, band_row: false, ..Default::default() };
    table.normalize();
    table
}

/// Insets and vertical alignment from a frame's style.
fn body_props(cx: &Ctx, style: Option<&str>, body: &mut TextBody) {
    let g = |k: &str| cx.styles.get("graphic", style, k).or_else(|| cx.styles.get("presentation", style, k));
    let pad = |k: &str| g(k).or_else(|| g("padding")).and_then(|v| length(&v));
    body.body.inset_l = pad("padding-left").or(body.body.inset_l);
    body.body.inset_r = pad("padding-right").or(body.body.inset_r);
    body.body.inset_t = pad("padding-top").or(body.body.inset_t);
    body.body.inset_b = pad("padding-bottom").or(body.body.inset_b);
    match g("textarea-vertical-align").as_deref() {
        Some("middle") => body.body.anchor = Some(Anchor::Middle),
        Some("bottom") => body.body.anchor = Some(Anchor::Bottom),
        Some("top") => body.body.anchor = Some(Anchor::Top),
        _ => {}
    }
}

/// LibreOffice's sizes for title and outline text that names none.
fn default_sizes(body: &mut TextBody, class: &str) {
    let size = |level: u8| match class {
        "title" => Some(44.0),
        "subtitle" => Some(32.0),
        "outline" => Some([32.0, 28.0, 24.0, 20.0, 20.0][level.min(4) as usize]),
        _ => None,
    };
    for para in &mut body.paragraphs {
        if let Some(s) = size(para.level) {
            for r in &mut para.runs {
                r.props.size.get_or_insert(s);
            }
            para.end_props.size.get_or_insert(s);
        }
    }
}

fn run_props(cx: &Ctx, family: &str, style: Option<&str>, base: &RunProps) -> RunProps {
    let g = |k: &str| style.and_then(|_| cx.styles.get(family, style, k));
    let mut r = base.clone();
    if let Some(s) = g("font-size").and_then(|v| length(&v)).filter(|s| *s > 0.0) {
        r.size = Some(s.min(4000.0));
    }
    if let Some(w) = g("font-weight") {
        r.bold = Some(w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600));
    }
    if let Some(i) = g("font-style") {
        r.italic = Some(i == "italic" || i == "oblique");
    }
    if let Some(u) = g("text-underline-style") {
        r.underline = Some(if u == "none" { "none".into() } else { "sng".into() });
    }
    if let Some(c) = g("color").and_then(|c| color(&c)) {
        r.fill = Some(Fill::solid(c));
    }
    if let Some(f) = g("font-name").or_else(|| g("font-family")) {
        let f = f.trim_matches(['\'', '"']).to_string();
        if !f.is_empty() {
            r.font = Some(f);
        }
    }
    r
}

/// Paragraphs of a text container (`draw:text-box`, or a shape holding `text:p` directly).
fn text_body(cx: &Ctx, el: &El, bullets: bool) -> TextBody {
    let mut paras = Vec::new();
    collect_paras(cx, el, 0, false, bullets, &mut paras, 0);
    if paras.is_empty() {
        paras.push(Paragraph::default());
    }
    TextBody { paragraphs: paras, ..Default::default() }
}

fn collect_paras(cx: &Ctx, el: &El, level: u8, in_list: bool, bullets: bool, out: &mut Vec<Paragraph>, depth: usize) {
    if depth > 24 || out.len() > 100_000 {
        return;
    }
    for c in el.elements() {
        match c.local() {
            "p" | "h" => out.push(paragraph(cx, c, level, in_list && bullets)),
            "list" => {
                let next = if in_list { level.saturating_add(1).min(8) } else { level };
                for item in c.elements().filter(|e| e.is("list-item") || e.is("list-header")) {
                    collect_paras(cx, item, next, true, bullets, out, depth + 1);
                }
            }
            _ => {}
        }
    }
}

fn paragraph(cx: &Ctx, el: &El, level: u8, bullet: bool) -> Paragraph {
    let pstyle = el.attr("style-name");
    let base = run_props(cx, "paragraph", pstyle, &RunProps::default());
    let mut para = Paragraph { level, ..Default::default() };
    match cx.styles.get("paragraph", pstyle, "text-align").as_deref() {
        Some("center") => para.props.align = Some(Align::Center),
        Some("end" | "right") => para.props.align = Some(Align::Right),
        Some("justify") => para.props.align = Some(Align::Justify),
        Some("start" | "left") => para.props.align = Some(Align::Left),
        _ => {}
    }
    if bullet {
        para.props.bullet = Some(Bullet::Char { char: "•".into() });
    }
    spans(cx, el, &base, &mut para.runs, 0);
    para.end_props = base;
    para.runs.retain(|r| !r.text.is_empty());
    para
}

fn spans(cx: &Ctx, el: &El, props: &RunProps, runs: &mut Vec<Run>, depth: usize) {
    if depth > 24 || runs.len() > 100_000 {
        return;
    }
    let push = |runs: &mut Vec<Run>, t: &str, props: &RunProps| {
        if let Some(last) = runs.last_mut()
            && last.props == *props
        {
            last.text.push_str(t);
        } else {
            runs.push(Run { text: t.to_string(), props: props.clone(), ..Run::new("") });
        }
    };
    for n in &el.children {
        match n {
            Node::Text(t) => {
                // ODF collapses white space in text (spaces are `text:s`).
                let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
                let lead = n_text_starts_ws(n);
                let trail = n_text_ends_ws(n);
                let mut s = String::new();
                if lead && !t.is_empty() {
                    s.push(' ');
                }
                s.push_str(&t);
                if trail && !t.is_empty() {
                    s.push(' ');
                }
                if t.is_empty() && (lead || trail) {
                    s.push(' ');
                }
                if !s.is_empty() {
                    push(runs, &s, props);
                }
            }
            Node::El(c) => match c.local() {
                "span" | "a" => {
                    let p2 = run_props(cx, "text", c.attr("style-name"), props);
                    spans(cx, c, &p2, runs, depth + 1);
                }
                "s" => {
                    let n = c.u32("c").unwrap_or(1).clamp(1, 1000) as usize;
                    push(runs, &" ".repeat(n), props);
                }
                "tab" => push(runs, "\t", props),
                "line-break" => push(runs, "\u{b}", props),
                _ => spans(cx, c, props, runs, depth + 1),
            },
        }
    }
}

fn n_text_starts_ws(n: &Node) -> bool {
    matches!(n, Node::Text(t) if t.starts_with(char::is_whitespace))
}
fn n_text_ends_ws(n: &Node) -> bool {
    matches!(n, Node::Text(t) if t.ends_with(char::is_whitespace))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        assert_eq!(length("1in"), Some(72.0));
        assert!((length("2.54cm").unwrap() - 72.0).abs() < 1e-9);
        assert_eq!(length("12pt"), Some(12.0));
        assert_eq!(length("1pc"), Some(12.0));
        assert_eq!(length("96px"), Some(72.0));
        assert!((length("25.4mm").unwrap() - 72.0).abs() < 1e-9);
        assert_eq!(length("x"), None);
        assert_eq!(length("3furlongs"), None);
    }

    fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, data) in entries {
            z.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn sniffs_by_manifest_but_never_an_open_xml_package() {
        let manifest = br#"<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.presentation"/></manifest:manifest>"#;
        assert!(sniff(&zip(&[("META-INF/manifest.xml", manifest)])));
        assert!(!sniff(&zip(&[("META-INF/manifest.xml", b"<a/>")])));
        assert!(!sniff(&zip(&[("[Content_Types].xml", b"<Types/>"), ("mimetype", MIME.as_bytes())])));
    }

    #[test]
    fn malformed_content_is_an_xml_error() {
        let bytes = zip(&[("mimetype", MIME.as_bytes()), ("content.xml", b"<office:document-content><unclosed")]);
        assert!(matches!(import(&bytes), Err(PptxError::Xml(_))));
    }
}
