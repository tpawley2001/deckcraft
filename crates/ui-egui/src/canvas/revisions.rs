//! Review › Compare: a marker at the top-left corner of each object a changed slide's revision is
//! about, while comparing. Clicking one (or Enter on it) opens the Revisions pane at that object's
//! entry.

use deckcraft_engine::compare::ChangeKind;
use deckcraft_model::resolve::Ctx;

use super::{Align2, CornerRadius, Sense, SlideApp, Stroke, Target, Tokens, Ui, Xf, pos2, screen_rect, theme, vec2};

/// Marker side in points.
const SIZE: f32 = 14.0;

pub(super) fn revision_markers(app: &mut SlideApp, ui: &mut Ui, xf: Xf, t: &Tokens) {
    let Some(d) = app.session.active() else { return };
    let Some(cmp) = d.compare.as_ref() else { return };
    if d.selection.target != Target::Slides {
        return;
    }
    let slide = d.selection.slide;
    let Some(open) = d.doc.slides.get(slide) else { return };
    let changes = deckcraft_engine::compare::pending(&d.doc, cmp);
    let Some((ci, change)) = changes.iter().enumerate().find(|(_, c)| c.kind == ChangeKind::Changed && c.slide == slide) else { return };
    let file = change.revised.and_then(|r| cmp.revised.slides.get(r));
    let open_ctx = Ctx::for_slide(&d.doc, open);
    let file_ctx = file.and_then(|f| Ctx::for_slide(&cmp.revised, f));
    let focus = app.ui.revision_focus;
    let mut picked = None;
    for (k, sc) in change.shapes.iter().enumerate() {
        // Changed and deleted objects are marked where the open deck has them, inserted ones where
        // the file would put them.
        let at = match sc.id {
            Some(id) => open.shapes.iter().find(|x| x.id.0 == id).zip(open_ctx.as_ref()).map(|(x, c)| deckcraft_model::resolve::xfrm(c, x)),
            None => file
                .and_then(|f| f.shapes.iter().find(|x| Some(x.id.0) == sc.revised_id))
                .zip(file_ctx.as_ref())
                .map(|(x, c)| deckcraft_model::resolve::xfrm(c, x)),
        };
        let Some(x) = at else { continue };
        let corner = screen_rect(xf, &x).min;
        let r = egui::Rect::from_min_size(pos2(corner.x - SIZE * 0.5, corner.y - SIZE * 0.5), vec2(SIZE, SIZE));
        let resp = ui.interact(r, ui.scope_id().with(("revision_marker", k, sc.id, sc.revised_id)), Sense::click_and_drag());
        let what = match sc.kind {
            ChangeKind::Inserted => "inserted",
            ChangeKind::Deleted => "deleted",
            ChangeKind::Changed => "changed",
        };
        let name = format!("Revision: {} {what}", sc.label);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
        let on = focus == Some((ci, k)) || resp.hovered() || resp.has_focus();
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(2), if on { t.accent_hover } else { t.accent });
        p.rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, t.accent_text), egui::StrokeKind::Inside);
        let glyph = match sc.kind {
            ChangeKind::Inserted => "+",
            ChangeKind::Deleted => "−",
            ChangeKind::Changed => "•",
        };
        p.text(r.center(), Align2::CENTER_CENTER, glyph, theme::bold(10.0), t.accent_text);
        if resp.clicked() {
            picked = Some(k);
        }
    }
    if let Some(k) = picked {
        app.ui.revision_focus = Some((ci, k));
        app.ui.revision_focus_request = true;
        app.ui.pane = Some("revisions".into());
    }
}
