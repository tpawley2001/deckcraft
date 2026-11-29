//! Home › New Slide › Reuse Slides: a task pane that lists the slides of a presentation chosen
//! with Browse. Clicking a slide inserts it after the current slide right away and the pane stays
//! open, so several can be inserted one after another.
//!
//! Each listed slide's thumbnail is drawn from the browsed file, so slides can be told apart by
//! what is on them, not only by their titles. Only rows in view render, a few a frame, and only
//! the first [`REUSE_THUMBS`] slides; a slide that can't be drawn keeps its title beside a
//! placeholder.

use deckcraft_model::Presentation;
use serde_json::Value;

use super::{Color32, CornerRadius, Rect, Sense, SlideApp, Stroke, Tokens, Ui, pos2, vec2};
use crate::textures::{Textures, device_pixel_rect};

/// Slides past this many are listed by title only.
pub const REUSE_THUMBS: usize = 200;
const THUMB_W: f32 = 96.0;
/// The width a slide's title wraps at beside its thumbnail.
pub const TITLE_W: f32 = 320.0;

/// The browsed file, read once, and its own thumbnail cache; dropped with the pane.
pub struct ReusePreview {
    doc: Option<Presentation>,
    pub textures: Textures,
}

impl ReusePreview {
    pub fn new(name: &str, bytes: &[u8]) -> Self {
        Self { doc: deckcraft_engine::cmd::file::open_presentation(name, bytes).ok(), textures: Textures::default() }
    }
}

/// Slide `index`'s thumbnail, at the start of its row. `budget` caps the renders this frame;
/// Returns the thumbnail's response (clicking it inserts the slide) and whether a row in view
/// still waits for a render.
fn reuse_thumb(app: &mut SlideApp, ui: &mut Ui, index: usize, budget: &mut u32) -> (egui::Response, bool) {
    let t = Tokens::get(ui.ctx());
    let ppp = ui.ctx().pixels_per_point();
    let doc = app.reuse_preview.as_ref().and_then(|p| p.doc.as_ref());
    let aspect = doc.map(|d| d.slide_size.height / d.slide_size.width.max(1.0)).filter(|a| a.is_finite() && *a > 0.0).unwrap_or(0.5625);
    let th = (THUMB_W * aspect as f32).clamp(8.0, THUMB_W * 2.0);
    let (r, resp) = ui.allocate_exact_size(vec2(THUMB_W, th), Sense::click());
    let r = device_pixel_rect(r, ppp);
    let drawable = index < REUSE_THUMBS && doc.is_some_and(|d| d.slides.get(index).is_some());
    let near = ui.clip_rect().expand2(vec2(0.0, 2.0 * th)).intersects(r);
    // In Grayscale view, as the slide pane's thumbnails are.
    let grayscale = app.ui.grayscale;
    let tex = match app.reuse_preview.as_mut() {
        Some(ReusePreview { doc: Some(doc), textures }) if drawable && near => {
            textures.thumb(ui.ctx(), doc, index, (r.width() * ppp).round().max(1.0) as u32, grayscale, budget)
        }
        _ => None,
    };
    let p = ui.painter();
    match &tex {
        Some(tex) => p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE),
        None => p.rect_filled(r, CornerRadius::ZERO, if drawable { Color32::WHITE } else { t.border }),
    };
    p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, t.border), egui::StrokeKind::Outside);
    if !drawable {
        ui.put(r, egui::Label::new(egui::RichText::new("No preview").size(10.0).color(t.text_dim)));
    }
    (resp, drawable && near && tex.is_none())
}

/// The presentation Browse chose: what the pane lists and what a click inserts. `source` holds
/// the bytes read at Browse, so what is inserted is what was listed even if the file changes.
pub struct ReuseList {
    /// The file's name, shown above the list.
    pub name: String,
    /// The `slide.reuse` source: the file's `name` and `data` (or `path`).
    pub source: Value,
    /// Each slide's index in the file and its title.
    pub slides: Vec<(usize, String)>,
}

impl ReuseList {
    /// The list from a `slide.reuseList` result (`{slides: [{index, title}]}`).
    pub fn new(name: String, source: Value, list: &Value) -> Self {
        let slides = list
            .get("slides")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        Some((usize::try_from(x.get("index")?.as_u64()?).ok()?, x.get("title").and_then(Value::as_str).unwrap_or("").to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self { name, source, slides }
    }
}

/// What a row asked for this frame.
enum RowAction {
    One(usize),
    All,
}

/// The Reuse Slides pane: Browse, the browsed file's slides, and "Use source formatting".
pub(super) fn reuse(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let can_pick = app.services.pick_open.is_some();
    if app.reuse_list.is_none() {
        ui.label(egui::RichText::new("Choose a presentation to reuse slides from").color(t.text_dim));
        ui.add_space(4.0);
    }
    let browse = ui.add_enabled(can_pick, egui::Button::new("Browse…")).on_disabled_hover_text("Reuse Slides needs the desktop app");
    if browse.clicked() {
        app.browse_reuse();
    }
    ui.add_space(6.0);
    let Some(list) = app.reuse_list.as_ref() else {
        keep_checkbox(app, ui);
        return;
    };
    ui.label(egui::RichText::new(&list.name).strong());
    ui.add_space(4.0);
    let slides = list.slides.clone();
    let mut budget = 3u32;
    let mut need_more = false;
    let mut action = None;
    for (i, title) in &slides {
        let label = if title.trim().is_empty() { format!("{}  (no title)", i + 1) } else { format!("{}  {}", i + 1, title.trim()) };
        ui.horizontal_top(|ui| {
            let (thumb, more) = reuse_thumb(app, ui, *i, &mut budget);
            need_more |= more;
            // A long title wraps beside its thumbnail instead of widening the pane.
            let text = ui
                .scope(|ui| {
                    ui.set_max_width(ui.available_width().min(TITLE_W));
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    ui.add(egui::Label::new(label.as_str()).sense(Sense::click()))
                })
                .inner;
            for r in [&thumb, &text] {
                let r = r.clone().on_hover_text("Insert this slide after the current slide");
                if r.clicked() {
                    action = Some(RowAction::One(*i));
                }
                r.context_menu(|ui| {
                    if ui.button("Insert Slide").clicked() {
                        action = Some(RowAction::One(*i));
                        ui.close();
                    }
                    if ui.button("Insert All Slides").clicked() {
                        action = Some(RowAction::All);
                        ui.close();
                    }
                });
            }
        });
        ui.add_space(4.0);
    }
    if need_more {
        ui.ctx().request_repaint();
    }
    ui.add_space(6.0);
    keep_checkbox(app, ui);
    let picked: Vec<usize> = match action {
        Some(RowAction::One(i)) => vec![i],
        Some(RowAction::All) => slides.iter().map(|(i, _)| *i).collect(),
        None => return,
    };
    let source = app.reuse_list.as_ref().map(|l| l.source.clone()).unwrap_or_default();
    let keep = app.reuse_keep;
    // A failed insert leaves the pane and its list as they are; the error is in the status bar.
    app.reuse_slides(&source, keep, &picked);
}

fn keep_checkbox(app: &mut SlideApp, ui: &mut Ui) {
    ui.separator();
    ui.checkbox(&mut app.reuse_keep, "Use source formatting");
}
