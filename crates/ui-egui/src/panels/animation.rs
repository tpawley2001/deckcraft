use std::cell::RefCell;

use craft::behavior::{ColumnKey, ColumnWidth, DisplayOrder, ItemSource, Mixed, Selection, SelectionChange};
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, CollectionEvent, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::display::{Divider, Icon as DisplayIcon, Shade, Text};
use craft::ui::list::{List, ListRow};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::env::{Env, Label};
use craft::ui::value_drag::{RangeSlider, RangeSliderForm};
use deckcraft_model::{AnimClass, AnimStart};
use egui::Ui;
use serde_json::json;

use super::{animtimeline, run};
use crate::{SlideApp, icons::Icon};

const CLICK: ColumnKey = ColumnKey::new("click");
const NAME: ColumnKey = ColumnKey::new("name");
const TIMING: ColumnKey = ColumnKey::new("timing");
const REPEAT: ColumnKey = ColumnKey::new("repeat");

/// The effects picked in the pane, scoped to their document and slide: Play From starts at the
/// first, and the ribbon's Timing and Effect Options edit only these.
#[derive(Default)]
pub struct AnimPaneState {
    picked: Option<(u64, usize, Vec<usize>)>,
    /// The row a plain click last picked, where Shift+Click ranges start.
    anchor: Option<usize>,
}

impl AnimPaneState {
    /// The picked effects of slide `slide` in document `uid`, sorted and each once, when the pick
    /// belongs there and names only effects among its `n_anims`; else `None`.
    pub(crate) fn picked_effects(&self, uid: u64, slide: usize, n_anims: usize) -> Option<Vec<usize>> {
        let (doc, at, picked) = self.picked.as_ref()?;
        if *doc != uid || *at != slide || picked.is_empty() || picked.iter().any(|&i| i >= n_anims) {
            return None;
        }
        let mut out = picked.clone();
        out.sort_unstable();
        out.dedup();
        Some(out)
    }

    /// A plain click: picks just row `i`, which becomes the anchor of a later range.
    pub(crate) fn pick(&mut self, uid: u64, slide: usize, i: usize) {
        self.picked = Some((uid, slide, vec![i]));
        self.anchor = Some(i);
    }

    /// Ctrl (Cmd) + Click: adds row `i` to the pick on `base` (the rows shown picked), or removes it.
    pub(crate) fn toggle(&mut self, uid: u64, slide: usize, base: &[usize], i: usize) {
        let mut set: Vec<usize> = base.to_vec();
        if let Some(at) = set.iter().position(|&k| k == i) {
            set.remove(at);
        } else {
            set.push(i);
            self.anchor.get_or_insert(i);
        }
        set.sort_unstable();
        set.dedup();
        self.picked = (!set.is_empty()).then_some((uid, slide, set));
    }

    /// Picks exactly `rows` (a Shift+Click range); one row is a plain click.
    pub(crate) fn pick_rows(&mut self, uid: u64, slide: usize, rows: &[usize]) {
        match rows {
            [] => self.clear(),
            [i] => self.pick(uid, slide, *i),
            _ => {
                let mut set = rows.to_vec();
                set.sort_unstable();
                set.dedup();
                self.picked = Some((uid, slide, set));
            }
        }
    }

    /// Forgets the pick.
    pub(crate) fn clear(&mut self) {
        self.picked = None;
        self.anchor = None;
    }

    /// The anchor row when it belongs to this pick.
    fn anchor_in(&self, picked: &[usize]) -> Option<usize> {
        self.anchor.filter(|a| picked.contains(a))
    }
}

/// The pane's pick when it still matches the canvas: every picked effect belongs to a selected shape.
/// Clicking another shape on the slide drops back to all of that shape's effects.
pub(crate) fn live_pick(app: &SlideApp) -> Option<Vec<usize>> {
    let st = app.session.active()?;
    let slide = st.current_slide()?;
    let picked = app.anim_pane.picked_effects(st.uid, st.selection.slide, slide.animations.len())?;
    picked.iter().all(|&i| slide.animations.get(i).is_some_and(|a| st.selection.shapes.contains(&a.shape))).then_some(picked)
}

struct Rows {
    names: Vec<String>,
    clicks: Vec<String>,
}

impl DisplayOrder<usize> for Rows {
    fn len(&self) -> usize {
        self.names.len() + 1
    }

    fn key(&self, at: usize) -> usize {
        at
    }

    // PLAN: plan error: List has no non-selectable plain row for a ruler
    fn is_section(&self, at: usize) -> bool {
        at == self.names.len()
    }
}

impl ItemSource<usize> for Rows {}

/// Render the animation pane and route its controls through registered commands.
pub(super) fn animation(app: &mut SlideApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let Some(slide) = st.current_slide() else { return };
    let uid = st.uid;
    let slide_index = st.selection.slide;
    let anims = slide.animations.clone();
    let tl = deckcraft_anim::Timeline::new(slide, st.doc.slide_size.width, st.doc.slide_size.height);
    let bars = animtimeline::bars(anims.len(), &tl.effects());
    let selected: Vec<usize> = anims.iter().enumerate().filter(|(_, a)| st.selection.shapes.contains(&a.shape)).map(|(i, _)| i).collect();
    // Triggered effects have no position on the click sequence.
    let eligible = |i| selected.contains(&i) && tl.start_of(i).is_some();
    let picked = live_pick(app);
    // The rows shown picked: the pane's own pick, else every effect of the selected shapes.
    let shown = picked.clone().unwrap_or_else(|| selected.clone());
    let from = picked.as_ref().and_then(|p| p.first().copied()).filter(|&i| eligible(i)).or_else(|| (0..anims.len()).find(|&i| eligible(i)));
    let anchor = picked.as_ref().and_then(|p| app.anim_pane.anchor_in(p));
    let names = anims
        .iter()
        .map(|a| {
            st.shapes()
                .iter()
                .find(|s| s.id == a.shape)
                .map(|s| s.name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| format!("Shape {}", a.shape))
        })
        .collect();
    // Click numbers count only OnClick; timing labels count every effect.
    let mut click = 0;
    let clicks = anims
        .iter()
        .map(|a| {
            if a.start == AnimStart::OnClick {
                click += 1;
                click.to_string()
            } else {
                String::new()
            }
        })
        .collect();
    let source = Rows { names, clicks };
    let playing = app.anim_preview_active();
    let label = match (playing, from) {
        (true, _) => "■ Stop",
        (false, Some(_)) => "▶ Play From",
        (false, None) => "▶ Play All",
    };
    if Button::new(label).show(ui).clicked() {
        let params = match (playing, from) {
            (false, Some(i)) => json!({"on": true, "from": i}),
            _ => json!({"on": !playing}),
        };
        run(app, "animation.preview", params);
    }
    Divider::horizontal().show(ui);
    if anims.is_empty() {
        Text::new(tl!("Select an object on the slide and add an animation from the Animations tab.")).shade(Shade::Muted).show(ui);
        return;
    }
    let seconds = animtimeline::ruler_seconds(&bars);
    let range = 0.0..=f64::from(seconds);
    let every = (seconds / 6).max(1);
    // The name and the timeline share the row, so a long name elides and the timeline keeps its column.
    let columns = vec![
        craft::ui::contract::ColumnSpec::new(CLICK, Label::Empty, ColumnWidth::Content),
        craft::ui::contract::ColumnSpec::new(NAME, Label::Empty, ColumnWidth::fill(2.0)),
        craft::ui::contract::ColumnSpec::new(TIMING, Label::Empty, ColumnWidth::fill(3.0)).at_least(Env::of(ui).tokens.size.length.track),
        craft::ui::contract::ColumnSpec::new(REPEAT, Label::Empty, ColumnWidth::Controls(1.0)),
    ];
    let commits = RefCell::new(Vec::new());
    let out = List::<usize>::new("Animations")
        .id_salt(("animations", uid, slide_index))
        .select(SelectMode::Multi)
        .selection(Bind::given(Selection::new(shown.clone(), from, anchor)))
        .current(from)
        .header(false)
        .natural_height(true)
        .columns(columns)
        .show_items(ui, &source, &mut |&i, icx| {
            let row = ListRow::new(source.names.get(i).cloned().unwrap_or_default())
                .cells(icx.cells())
                .cell(CLICK, source.clicks.get(i).cloned().unwrap_or_default())
                .cell_muted(CLICK)
                .cell(TIMING, Label::Empty)
                .cell(REPEAT, Label::Empty);
            if i == anims.len() {
                let axis = RangeSlider::new(Bind::given((Mixed::Same(0.0), Mixed::Same(f64::from(seconds)))), range.clone())
                    .form(RangeSliderForm::Axis)
                    .marks_labelled((0..=seconds).step_by(every as usize).map(|s| (f64::from(s), format!("{s}s"))))
                    .label("Seconds");
                return row.node(false).cell_field(TIMING, axis, |_| {});
            }
            let a = &anims[i];
            let (icon, series) = match a.class {
                AnimClass::Entrance => (Icon::AnimEntrance, 3),
                AnimClass::Emphasis => (Icon::AnimEmphasis, 1),
                AnimClass::Exit => (Icon::AnimExit, 0),
                _ => (Icon::AnimPath, 5),
            };
            let mut row = row.icon(IconSpec::svg(icon.id())).selected(shown.contains(&i));
            if let Some(b) = &bars[i] {
                let pair = (Mixed::Same(b.start), Mixed::Same(b.start + b.span));
                let slider = RangeSlider::new(Bind::given(pair), range.clone())
                    .form(RangeSliderForm::Span)
                    .step(f64::from(animtimeline::SNAP_MS) / 1000.0)
                    .min_span(f64::from(animtimeline::MIN_DURATION_MS) / 1000.0)
                    .series(series)
                    .readout(format!("Start: {:.2}s, End: {:.2}s", b.start, b.start + b.span))
                    .label(format!("Timing bar {}", i + 1));
                let commits = &commits;
                row = row.cell_field(TIMING, slider, move |out| {
                    if let Some((Mixed::Same(start), Mixed::Same(end))) = out.events.committed() {
                        commits.borrow_mut().push((i, (*start, *end)));
                    }
                });
            }
            if a.repeat == u32::MAX {
                row = row.cell_field(REPEAT, DisplayIcon::new(IconSpec::svg(Icon::Loop.id())).label("Repeat"), |_| {});
            }
            row
        });
    for (i, pair) in commits.into_inner() {
        let Some(bar) = &bars[i] else { continue };
        match animtimeline::timing_of(bar, &anims[i], pair) {
            Some(animtimeline::Retime::Delay(delay)) => run(app, "animation.timing", json!({"index": i, "delay": delay})),
            Some(animtimeline::Retime::Duration(duration)) => run(app, "animation.timing", json!({"index": i, "duration": duration})),
            None => {}
        }
    }
    let before = picked.clone();
    for event in out.events {
        match event {
            CollectionEvent::Selection { change, .. } => match change {
                SelectionChange::Set(keys) => {
                    let rows: Vec<usize> = keys.into_iter().filter(|&i| i < anims.len()).collect();
                    app.anim_pane.pick_rows(uid, slide_index, &rows);
                }
                SelectionChange::Toggle(key) if key < anims.len() => {
                    let base = app.anim_pane.picked_effects(uid, slide_index, anims.len()).unwrap_or_else(|| shown.clone());
                    app.anim_pane.toggle(uid, slide_index, &base, key);
                }
                SelectionChange::Clear => app.anim_pane.clear(),
                _ => {}
            },
            CollectionEvent::Picked { key, .. } if key < anims.len() => app.anim_pane.pick(uid, slide_index, key),
            // Enter or a double-click on a row outside the pick picks it alone; inside, the pick stays.
            CollectionEvent::Activate(key) if key < anims.len() && !shown.contains(&key) => app.anim_pane.pick(uid, slide_index, key),
            _ => {}
        }
    }
    let after = app.anim_pane.picked_effects(uid, slide_index, anims.len());
    if after != before {
        // The canvas selects the picked effects' shapes, so the pick stays live.
        let mut ids: Vec<u32> = Vec::new();
        for a in after.iter().flatten().filter_map(|&i| anims.get(i)) {
            if !ids.contains(&a.shape.0) {
                ids.push(a.shape.0);
            }
        }
        if ids.is_empty() {
            app.anim_pane.clear();
            run(app, "edit.deselect", json!({}));
        } else {
            run(app, "edit.select", json!({"ids": ids}));
        }
    }
    if let Some(request) = out.menu.filter(|request| request.key < anims.len()) {
        let i = request.key;
        Menu::context("Animation", &out.response).show(ui, |ui, _| {
            for (label, start) in [("Start On Click", "onClick"), ("Start With Previous", "withPrevious"), ("Start After Previous", "afterPrevious")]
            {
                if MenuItem::new(label).show(ui).ran {
                    run(app, "animation.timing", json!({"index": i, "start": start}));
                }
            }
            Divider::horizontal().show(ui);
            for (label, command, params) in [
                ("Move Up", "animation.move", json!({"index": i, "to": i.saturating_sub(1)})),
                ("Move Down", "animation.move", json!({"index": i, "to": i + 1})),
                ("Remove", "animation.remove", json!({"index": i})),
            ] {
                if MenuItem::new(tl!(label)).show(ui).ran {
                    app.anim_pane.clear();
                    run(app, command, params);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::AnimPaneState;

    #[test]
    fn plain_click_picks_one_and_ctrl_click_toggles() {
        let mut st = AnimPaneState::default();
        assert_eq!(st.picked_effects(1, 0, 3), None, "nothing picked");
        st.pick(1, 0, 2);
        assert_eq!(st.picked_effects(1, 0, 3), Some(vec![2]));
        let base = st.picked_effects(1, 0, 3).unwrap_or_default();
        st.toggle(1, 0, &base, 0);
        assert_eq!(st.picked_effects(1, 0, 3), Some(vec![0, 2]), "Ctrl+Click adds a row");
        let base = st.picked_effects(1, 0, 3).unwrap_or_default();
        st.toggle(1, 0, &base, 2);
        assert_eq!(st.picked_effects(1, 0, 3), Some(vec![0]), "Ctrl+Click on a picked row removes it");
        st.pick(1, 0, 1);
        assert_eq!(st.picked_effects(1, 0, 3), Some(vec![1]), "a plain click replaces the pick");
    }

    #[test]
    fn a_pick_from_another_slide_or_document_or_beyond_the_effects_is_stale() {
        let mut st = AnimPaneState::default();
        st.pick_rows(1, 0, &[2, 0, 2]);
        assert_eq!(st.picked_effects(1, 0, 3), Some(vec![0, 2]), "sorted, each once");
        assert_eq!(st.picked_effects(1, 1, 3), None, "another slide");
        assert_eq!(st.picked_effects(2, 0, 3), None, "another document");
        assert_eq!(st.picked_effects(1, 0, 2), None, "an effect was removed");
    }
}
