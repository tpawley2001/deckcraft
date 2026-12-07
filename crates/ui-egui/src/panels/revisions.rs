use super::{SlideApp, Ui, Value, json, run};
use craft::i18n::Word;
use craft::review::ui::RevisionsPanel;
use craft::review::{Revision, RevisionAction, RevisionKind};
use craft::ui::buttons::Button;
use craft::ui::contract::Show as _;
use craft::ui::contract::ShowContainer as _;
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::Row;
use craft::ui::runtime::env::Env;

craft::ui::words! {
    struct RevisionHeadings {
        inserted: template "deckcraft.slideInserted" = "Slide inserted after {slide}";
        deleted: template "deckcraft.slideDeleted" = "Slide {slide} deleted";
        changed: template "deckcraft.slideChanged" = "Slide {slide} changed";
    }
}

/// Shows compare results and applies the review actions to their original engine indices.
// PLAN: assumed revisions::revisions(app: &mut SlideApp, ui: &mut Ui) in panels.rs dispatch (panels-w5)
pub(super) fn revisions(app: &mut SlideApp, ui: &mut Ui) {
    let Ok(value) = app.session.execute("review.revisions", &json!({})) else {
        Text::new(Word::plain(tl!("Compare this presentation with a revised copy from Review › Compare."))).shade(Shade::Muted).show(ui);
        return;
    };
    let words = Env::of(ui).words::<RevisionHeadings>();
    let changes = value["changes"].as_array().cloned().unwrap_or_default();
    let revisions: Vec<_> = changes
        .iter()
        .map(|change| {
            let slide = change["slide"].as_u64().unwrap_or(0);
            let (kind, heading, number) = match change["kind"].as_str().unwrap_or("") {
                "inserted" => (RevisionKind::Inserted, &words.inserted, slide),
                "deleted" => (RevisionKind::Deleted, &words.deleted, slide.saturating_add(1)),
                _ => (RevisionKind::Changed, &words.changed, slide.saturating_add(1)),
            };
            Revision {
                kind,
                heading: heading.fill(&[("slide", &number.to_string())]),
                details: change["details"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect(),
            }
        })
        .collect();
    let name = value["name"].as_str().unwrap_or("?");
    let out = RevisionsPanel::new(Word::plain("Revisions"), name, &revisions).by_position(value["byPosition"].as_bool() == Some(true)).show(ui);
    if let Some((verb, params)) = text_edits(ui, &changes) {
        run(app, verb, params);
    }
    for action in out.actions {
        match action {
            RevisionAction::AcceptAll => run(app, "review.accept", json!({"all": true})),
            RevisionAction::RejectAll => run(app, "review.reject", json!({"all": true})),
            RevisionAction::Accept(index) => run(app, "review.accept", json!({"index": index})),
            RevisionAction::Reject(index) => run(app, "review.reject", json!({"index": index})),
            RevisionAction::Go(index) => {
                if let Some(slide) = changes.get(index).and_then(|change| change["slide"].as_u64()).and_then(|slide| usize::try_from(slide).ok()) {
                    let last = app.session.active().map(|st| st.doc.slides.len().saturating_sub(1)).unwrap_or(0);
                    run(app, "slide.go", json!({"index": slide.min(last)}));
                }
            }
            RevisionAction::EndReview => {
                run(app, "review.endCompare", json!({}));
                app.ui.pane = None;
            }
            _ => {}
        }
    }
}

/// Each changed text box's word-level revisions under its slide's change, each with its own
/// Accept and Reject; returns the command a click asks for.
fn text_edits(ui: &mut Ui, changes: &[Value]) -> Option<(&'static str, Value)> {
    let mut picked = None;
    for (index, change) in changes.iter().enumerate() {
        for (shape, sc) in change["shapes"].as_array().into_iter().flatten().enumerate() {
            let edits = sc["textEdits"].as_array().cloned().unwrap_or_default();
            if edits.is_empty() {
                continue;
            }
            let label = sc["label"].as_str().unwrap_or("");
            Text::new(label.to_owned()).show(ui);
            for (text, e) in edits.iter().enumerate() {
                let detail = e["detail"].as_str().unwrap_or("");
                Row::new().show(ui, |ui, _| {
                    Text::new(detail.to_owned()).show(ui);
                    let params = json!({"index": index, "shape": shape, "text": text});
                    if Button::new(tl!("Accept")).show(ui).clicked() {
                        picked = Some(("review.accept", params.clone()));
                    }
                    if Button::new(tl!("Reject")).show(ui).clicked() {
                        picked = Some(("review.reject", params));
                    }
                });
            }
        }
    }
    picked
}
