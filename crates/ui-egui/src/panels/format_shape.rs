//! Shape formatting uses command-backed fields seeded from the selected document object.

mod effects;
mod size;

use craft::behavior::Mixed;
use std::collections::HashMap;

use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::{Checkbox, Radio, RadioGroup, Segmented};
use craft::ui::contract::{Bind, Entry, FieldLayout, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::form::{Field, FieldDecimals, FieldGroup, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::env::{UnitKind, Word};
use craft::ui::sections::Section;
use craft::ui::text::{NumberField, StepArrows};
use deckcraft_model::{Fill, Shape, ShapeKind};
use egui::Ui;
use serde_json::json;

use super::color_row::color_row;
use super::{SlideApp, cref_param, run};
use crate::icons::Icon;

/// A transparency reads to a tenth of a percent ("0.0%").
pub(crate) const TRANSPARENCY_DECIMALS: FieldDecimals = FieldDecimals::Fixed(1);

/// The formatting pane scale bases and reference options.
#[derive(Default)]
pub struct FormatPaneState {
    scale_base: HashMap<(u64, u32), (f64, f64)>,
    lock_aspect: bool,
    centre_origin: bool,
}

/// The effects for a shape, resolved from the shape itself or its layout/master placeholder (#1661).
/// Returns `(effects, is_inherited)`.
pub(crate) fn resolved_shape_effects(app: &SlideApp, sh: &Shape) -> (deckcraft_model::style::Effects, bool) {
    if let Some(fx) = &sh.effects {
        return (fx.clone(), false);
    }
    if let Some(d) = app.session.active()
        && let Some(slide) = d.current_slide()
        && let Some(ctx) = deckcraft_model::resolve::Ctx::for_slide(&d.doc, slide)
        && let (Some(inherited_fx), _) = deckcraft_model::resolve::effects(&ctx, sh)
    {
        return (inherited_fx, true);
    }
    (deckcraft_model::style::Effects::default(), false)
}

/// Text effects for a shape's runs, resolved from the first run or its layout/master list style (#1661).
/// Returns `(effects, is_inherited)`.
pub(crate) fn resolved_text_effects(app: &SlideApp, sh: &Shape) -> (deckcraft_model::style::Effects, bool) {
    let mut fx = deckcraft_model::style::Effects::default();
    let mut inherited = false;
    if let Some(t) = &sh.text
        && let Some(p) = t.paragraphs.first()
    {
        if let Some(r) = p.runs.first() {
            if let Some(s) = &r.props.shadow {
                fx.outer_shadow = Some(s.clone());
                return (fx, false);
            }
            if let Some(s) = &r.props.inner_shadow {
                fx.inner_shadow = Some(s.clone());
                return (fx, false);
            }
            // The run's own effect list (an empty one included) hides any shadow of the text styles.
            if r.props.effects_own == Some(true) {
                return (fx, false);
            }
        }
        if let Some(d) = app.session.active()
            && let Some(slide) = d.current_slide()
            && let Some(ctx) = deckcraft_model::resolve::Ctx::for_slide(&d.doc, slide)
        {
            let def_r = deckcraft_model::text::RunProps::default();
            let r = p.runs.first().map(|r| &r.props).unwrap_or(&def_r);
            let resolved = deckcraft_model::resolve::run(&ctx, sh, p, r);
            if let Some(s) = resolved.shadow {
                fx.outer_shadow = Some(s);
                inherited = true;
            } else if let Some(s) = resolved.inner_shadow {
                fx.inner_shadow = Some(s);
                inherited = true;
            }
        }
    }
    (fx, inherited)
}

/// Text Options › Text Effects: the text shadow, inherited ones included. An inherited shadow
/// stays editable: switching it off writes an empty effect list on the run, leaving the layout
/// and master untouched.
fn text_effects_section(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let (fx, from_style) = resolved_text_effects(app, sh);
    Section::fixed(Word::plain("Text Effects")).id_salt((sh.id.0, "text-effects")).show(ui, |ui, _| {
        if from_style {
            Text::new(Word::plain("Shadow inherited from the text style")).shade(Shade::Muted).show(ui);
        }
        let shadow = fx.inner_shadow.as_ref().or(fx.outer_shadow.as_ref());
        if let Some(on) = checkbox(ui, "Text shadow", shadow.is_some()) {
            run(app, "format.textShadow", json!({"on": on}));
        }
        if let Some(sw) = shadow {
            for (label, shown) in [
                ("Transparency", format!("{:.0}%", (1.0 - sw.color.alpha()) * 100.0)),
                ("Size", format!("{:.0}%", sw.sx * 100.0)),
                ("Blur", format!("{:.1} pt", sw.blur)),
                ("Angle", format!("{:.0}°", sw.dir)),
                ("Distance", format!("{:.1} pt", sw.dist)),
            ] {
                Field::new(Word::plain(label)).layout(FieldLayout::Beside).id_salt(("text-shadow", label)).show(ui, |ui, _| {
                    Text::new(shown.clone()).show(ui);
                });
            }
        }
    });
}

/// Percent transparency (0 = opaque) of a solid fill, the same number `shape.fill`'s
/// `transparency` parameter writes as an alpha transform. Anything else (no fill, a
/// gradient, a picture, a pattern) is 0.
pub(super) fn solid_fill_transparency_percent(fill: Option<&Fill>) -> f32 {
    let Some(Fill::Solid { color }) = fill else {
        return 0.0;
    };
    ((1.0 - color.alpha()) * 100.0) as f32
}

/// Fraction to pass to `shape.fill` when the slider moved. An unchanged value (a focus
/// loss, or switching to another shape) is `None`, so the pane does not rewrite the fill.
pub(super) fn fill_transparency_to_apply(shown_percent: f32, seed_percent: f32) -> Option<f64> {
    if !shown_percent.is_finite() {
        return None;
    }
    let shown = shown_percent.clamp(0.0, 100.0);
    if (shown - seed_percent).abs() <= 0.01 {
        return None;
    }
    Some(f64::from(shown) / 100.0)
}

fn format_tabs(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let mut entries: Vec<_> = [
        ("fill", Icon::ShapeFill, "Fill & Line"),
        ("effects", Icon::ShapeEffects, "Effects"),
        ("size", Icon::SlideSize, "Size & Properties"),
        ("text", Icon::TextBox, "Text Options"),
    ]
    .into_iter()
    .map(|(tab, icon, label)| Entry::new(tab.to_owned(), Word::plain(tl!(label))).icon(IconSpec::svg(icon.id())))
    .collect();
    if matches!(sh.kind, ShapeKind::Picture { .. }) {
        entries.push(Entry::new("picture".to_owned(), Word::plain(tl!("Picture"))).icon(IconSpec::svg(Icon::Picture.id())));
    }
    Segmented::new(Word::plain("Format options"), Bind::bound(&mut app.ui.format_tab), &entries).show(ui);
}

/// A group keeps no slide background fill of its own. It shows Slide background fill when every
/// shape or text box in it has one, including when the group keeps a fill that a picture in it uses.
fn members_have_background_fill(sh: &deckcraft_model::Shape) -> bool {
    if !matches!(sh.kind, ShapeKind::Group { .. }) {
        return false;
    }
    let (mut any, mut all) = (false, true);
    deckcraft_model::walk(sh.children(), &mut |m, _| {
        if matches!(m.kind, ShapeKind::Shape) {
            any = true;
            all &= m.fill == Some(Fill::Background);
        }
    });
    any && all
}

/// Only a shape or text box saves a slide background fill. A group offers it when it holds one.
fn selection_takes_background_fill(app: &SlideApp) -> bool {
    let mut ok = false;
    if let Some(st) = app.session.active() {
        for s in st.selected_shapes() {
            deckcraft_model::walk(std::slice::from_ref(s), &mut |m, _| ok |= matches!(m.kind, ShapeKind::Shape));
        }
    }
    ok
}

fn slider(
    ui: &mut Ui,
    label: &'static str,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
    unit: UnitKind,
    decimals: FieldDecimals,
) -> Option<f64> {
    slider_field(ui, label, Mixed::Same(value), range, unit, decimals)
}

fn slider_field(
    ui: &mut Ui,
    label: &'static str,
    value: Mixed<f64>,
    range: std::ops::RangeInclusive<f64>,
    unit: UnitKind,
    decimals: FieldDecimals,
) -> Option<f64> {
    let mut field = Field::new(Word::plain(crate::i18n::t(label))).layout(FieldLayout::Beside).id_salt(label).show(ui, |ui, _| {
        SliderField::new(Word::plain(crate::i18n::t(label)), Bind::given(value), range.clone())
            .layout(SliderFieldLayout::Inline)
            .unit_kind(unit)
            .field_decimals(decimals)
            .show(ui)
    });
    field.settle(|_, output| output.events.committed().copied()).flatten().filter(|shown| match value {
        // Percent/fraction round trips can differ below the field's displayed precision.
        Mixed::Same(current) => (*shown - current).abs() > 1e-9,
        Mixed::Mixed => true,
    })
}

fn number(ui: &mut Ui, label: &'static str, value: f64, step: f64, unit: UnitKind) -> Option<f64> {
    let mut field = Field::new(Word::plain(crate::i18n::t(label))).layout(FieldLayout::Beside).id_salt(label).show(ui, |ui, _| {
        NumberField::new(Word::plain(crate::i18n::t(label)), Bind::given(Some(value)))
            .step(step)
            .unit_kind(unit)
            .step_arrows(StepArrows::Trailing)
            .show(ui)
    });
    field.settle(|_, output| output.events.committed().copied().flatten()).flatten().filter(|shown| *shown != value)
}

fn select(ui: &mut Ui, label: &'static str, current: &str, items: &[(&'static str, &str)]) -> Option<String> {
    let entries: Vec<_> = items.iter().map(|(name, value)| Entry::new((*value).to_owned(), Word::plain(name))).collect();
    let mut field = Field::new(Word::plain(crate::i18n::t(label)))
        .layout(FieldLayout::Beside)
        .id_salt(label)
        .show(ui, |ui, _| Select::new(Word::plain(crate::i18n::t(label)), Bind::given(current.to_owned()), &entries).show(ui));
    field.settle(|_, output| output.events.committed().cloned()).flatten().filter(|picked| picked != current)
}

fn choice_buttons(ui: &mut Ui, label: &'static str, current: &str, items: &[(&'static str, &str)]) -> Option<String> {
    let mut field = Field::new(Word::plain(crate::i18n::t(label))).layout(FieldLayout::Beside).id_salt(label).show(ui, |ui, _| {
        let mut row = Row::new().wrap(true).show(ui, |ui, _| {
            let mut picked = None;
            for (name, value) in items {
                if Button::new(Word::plain(name)).id_salt(value).show(ui).clicked() {
                    picked = Some((*value).to_owned());
                }
            }
            picked
        });
        row.settle(|_, picked| picked.take()).flatten()
    });
    field.settle(|_, picked| picked.take()).flatten().filter(|picked| picked != current)
}

/// The dash presets the Line section offers: name, preset, and the sample's dash and gap lengths as fractions of the
/// sample's width, so each reads at icon size (an empty pattern draws solid). Every dash type of PowerPoint's list,
/// in its order: Round Dot is `sysDot` and Square Dot `sysDash`, as in the ribbon's Dashes menu.
const DASHES: [(&str, &str, &[f32]); 8] = [
    ("Solid", "solid", &[]),
    ("Round dot", "sysDot", &[0.08, 0.13]),
    ("Square dot", "sysDash", &[0.1, 0.1]),
    ("Dash", "dash", &[0.25, 0.12]),
    ("Dash dot", "dashDot", &[0.3, 0.12, 0.08, 0.12]),
    ("Long dash", "lgDash", &[0.44, 0.12]),
    ("Long dash dot", "lgDashDot", &[0.4, 0.1, 0.08, 0.1]),
    ("Long dash dot dot", "lgDashDotDot", &[0.34, 0.08, 0.06, 0.08, 0.06, 0.08]),
];

/// A dash preset's sample: a line across the icon box in the preset's dashes.
struct DashSample(usize);

impl craft::ui::contract::MemoProps for DashSample {
    fn key(&self, key: &mut craft::ui::contract::MemoKey) {
        key.feed_hash(&self.0);
    }
}

impl craft::ui::primitives::Glyph for DashSample {
    fn paint(&self, painter: &egui::Painter, tokens: &craft::ui::style::UiTokens, rect: egui::Rect, color: egui::Color32, _: bool) {
        let width = tokens.stroke.medium;
        let stroke = egui::Stroke::new(width, color);
        let (left, right, y) = (rect.left(), rect.right(), rect.center().y);
        let pattern = DASHES[self.0].2;
        if pattern.is_empty() {
            painter.line_segment([egui::pos2(left, y), egui::pos2(right, y)], stroke);
            return;
        }
        let mut x = left;
        for (i, length) in pattern.iter().cycle().enumerate() {
            if x >= right {
                break;
            }
            let end = (x + length * rect.width()).min(right);
            if i % 2 == 0 {
                painter.line_segment([egui::pos2(x, y), egui::pos2(end, y)], stroke);
            }
            x = end;
        }
    }
}

static DASH_ICONS: [DashSample; 8] =
    [DashSample(0), DashSample(1), DashSample(2), DashSample(3), DashSample(4), DashSample(5), DashSample(6), DashSample(7)];

/// The Dash row: one line sample per preset, in one row; returns the picked preset when it differs from `current`.
fn dash_samples(ui: &mut Ui, current: &str) -> Option<String> {
    let mut field = Field::new(Word::plain(tl!("Dash"))).layout(FieldLayout::Beside).id_salt("Dash").show(ui, |ui, _| {
        let mut row = Row::new().wrap(true).show(ui, |ui, _| {
            let mut picked = None;
            for (sample, (name, preset, _)) in DASH_ICONS.iter().zip(DASHES) {
                if craft::ui::contract::clicked(&IconButton::new(IconSpec::glyph(sample)).label(Word::plain(name)).id_salt(preset).show(ui)) {
                    picked = Some(preset.to_owned());
                }
            }
            picked
        });
        row.settle(|_, picked| picked.take()).flatten()
    });
    field.settle(|_, picked| picked.take()).flatten().filter(|picked| picked != current)
}

fn radios(ui: &mut Ui, label: &'static str, current: &str, items: &[(&'static str, &str)]) -> Option<String> {
    let mut group = RadioGroup::new(Word::plain(crate::i18n::t(label)), Bind::given(current.to_owned())).id_salt(label).show(ui, |ui, _| {
        Stack::new().show(ui, |ui, _| {
            for (name, value) in items {
                Radio::new((*value).to_owned()).label(Word::plain(name)).show(ui);
            }
        });
    });
    group.settle(|_, _| ()).and_then(|()| group.output.events.committed().cloned()).filter(|picked| picked != current)
}

fn checkbox(ui: &mut Ui, label: &'static str, value: bool) -> Option<bool> {
    Checkbox::new(Bind::given(value)).label(Word::plain(label)).show(ui).events.committed().copied()
}

/// Renders the shape-format pane's fill, effects, size, text and picture controls.
pub(super) fn format_shape(app: &mut SlideApp, ui: &mut Ui) {
    let Some(st) = app.session.active() else { return };
    let Some(sh) = st.selected_shapes().first().map(|s| (*s).clone()) else {
        Text::new(Word::plain(tl!("Select a shape to format it."))).shade(Shade::Muted).show(ui);
        return;
    };
    let uid = st.uid;
    Stack::new().id_salt(("format-shape", uid, sh.id.0)).show(ui, |ui, _| {
        format_tabs(app, ui, &sh);
        Divider::horizontal().show(ui);
        match app.ui.format_tab.as_str() {
            "effects" => effects::tab(app, ui, &sh),
            "size" => size::tab(app, ui, &sh, uid),
            "text" => text_tab(app, ui, &sh),
            "picture" => picture_tab(app, ui, &sh),
            _ => {
                Section::fixed(Word::plain(tl!("Fill"))).id_salt("shape-fill").show(ui, |ui, _| fill_options(app, ui, &sh));
                Section::fixed(Word::plain(tl!("Line"))).id_salt("shape-line").show(ui, |ui, _| line_options(app, ui, &sh));
            }
        }
    });
}

fn fill_options(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let members_background = members_have_background_fill(sh);
    let kind = match &sh.fill {
        _ if members_background => "background",
        None => "auto",
        Some(Fill::None) => "none",
        Some(Fill::Solid { .. }) => "solid",
        Some(Fill::Gradient(_)) => "gradient",
        Some(Fill::Picture(_)) => "picture",
        Some(Fill::Pattern(_)) => "pattern",
        Some(Fill::Background) => "background",
        _ => "auto",
    };
    let items: Vec<_> = [
        ("No fill", "none"),
        ("Solid fill", "solid"),
        ("Gradient fill", "gradient"),
        ("Picture or texture fill", "picture"),
        ("Pattern fill", "pattern"),
        ("Slide background fill", "background"),
        ("Automatic", "auto"),
    ]
    .into_iter()
    .filter(|(_, key)| *key != "background" || selection_takes_background_fill(app))
    .collect();
    if let Some(picked) = radios(ui, "Fill type", kind, &items) {
        match picked.as_str() {
            "none" => run(app, "shape.fill", json!({"none": true})),
            "solid" => run(app, "shape.fill", json!({"color": "accent1"})),
            "gradient" => {
                run(app, "shape.fill", json!({"gradient": {"stops": [[0, "accent1"], [1, {"scheme": "accent1", "lumMod": 50000}]], "angle": 90}}))
            }
            "pattern" => run(app, "shape.fill", json!({"pattern": {"preset": "pct25", "fg": "accent1", "bg": "bg1"}})),
            "picture" => pick_fill_picture(app),
            "background" => run(app, "shape.fill", json!({"background": true})),
            _ => run(app, "shape.fill", json!({"reset": true})),
        }
    }
    // A solid colour pick cannot edit a gradient stop or a pattern's two colours.
    if matches!(kind, "solid" | "auto") {
        color_row(app, ui, &format!("shape:{}:fill", sh.id.0), "Color", Some("No Fill"), |app, pick| {
            let params = pick.map_or_else(|| json!({"none": true}), |color| json!({"color": cref_param(&color)}));
            run(app, "shape.fill", params);
        });
    }
    if !members_background && matches!(sh.fill, None | Some(Fill::Solid { .. } | Fill::Picture(_))) {
        let seed = match &sh.fill {
            Some(Fill::Picture(pf)) => ((1.0 - pf.alpha.unwrap_or(1.0)) * 100.0) as f32,
            fill => solid_fill_transparency_percent(fill.as_ref()),
        };
        if let Some(shown) = slider(ui, "Transparency", f64::from(seed), 0.0..=100.0, UnitKind::Percent, TRANSPARENCY_DECIMALS)
            && let Some(value) = fill_transparency_to_apply(shown as f32, seed)
        {
            run(app, "shape.fill", json!({"transparency": value}));
        }
    }
    // The group's retained fill belongs to its pictures, while its shape members use the background.
    match sh.fill.as_ref().filter(|_| !members_background) {
        Some(Fill::Picture(picture)) => picture_fill_options(app, ui, picture),
        Some(Fill::Gradient(gradient)) => {
            if let Some(changed) = crate::fillui::gradient_editor(app, ui, "Gradient", gradient) {
                run(app, "shape.fill", json!({"gradient": crate::fillui::gradient_json(&changed)}));
            }
            if let Some(rotate) = checkbox(ui, tl!("Rotate with shape"), gradient.rotate_with_shape) {
                let changed = deckcraft_model::style::Gradient { rotate_with_shape: rotate, ..gradient.clone() };
                run(app, "shape.fill", json!({"gradient": crate::fillui::gradient_json(&changed)}));
            }
        }
        Some(Fill::Pattern(pattern)) => {
            if let Some(changed) = crate::fillui::pattern_editor(app, ui, pattern) {
                run(app, "shape.fill", json!({"pattern": crate::fillui::pattern_json(&changed)}));
            }
        }
        _ => {}
    }
}

fn line_options(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let none = matches!(sh.line.as_ref().and_then(|line| line.fill.as_ref()), Some(Fill::None));
    let kind = if none {
        "none"
    } else if sh.line.is_some() {
        "solid"
    } else {
        "auto"
    };
    if let Some(picked) = radios(ui, "Line type", kind, &[("No line", "none"), ("Solid line", "solid"), ("Automatic", "auto")]) {
        let params = match picked.as_str() {
            "none" => json!({"none": true}),
            "solid" => json!({"color": "tx1", "width": 1}),
            _ => json!({"reset": true}),
        };
        run(app, "shape.line", params);
    }
    color_row(app, ui, &format!("shape:{}:line", sh.id.0), "Color", Some("No Outline"), |app, pick| {
        let params = pick.map_or_else(|| json!({"none": true}), |color| json!({"color": cref_param(&color)}));
        run(app, "shape.line", params);
    });
    let width = sh.line.as_ref().and_then(|line| line.width).unwrap_or(0.75);
    if let Some(value) = number(ui, "Width", width, 0.25, UnitKind::Points) {
        run(app, "shape.line", json!({"width": value.max(0.0)}));
    }
    let dash = match sh.line.as_ref().and_then(|line| line.dash.as_ref()) {
        Some(deckcraft_model::style::Dash::Preset { name }) => name.as_str(),
        Some(deckcraft_model::style::Dash::Custom { .. }) => "custom",
        None => "solid",
    };
    if let Some(value) = dash_samples(ui, dash) {
        run(app, "shape.line", json!({"dash": value}));
    }
    line_details(app, ui, sh);
}

fn line_choice(app: &mut SlideApp, ui: &mut Ui, label: &'static str, key: &str, current: &str, items: &[(&'static str, &str)]) {
    if let Some(value) = select(ui, label, current, items) {
        run(app, "shape.line", json!({key: value}));
    }
}

fn line_details(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    use deckcraft_model::style::{Compound, LineCap, LineJoin};
    let line = sh.line.clone().unwrap_or_default();
    let compound = match line.compound.unwrap_or_default() {
        Compound::Single => "single",
        Compound::Double => "double",
        Compound::ThickThin => "thickThin",
        Compound::ThinThick => "thinThick",
        Compound::Triple => "triple",
    };
    line_choice(
        app,
        ui,
        "Compound type",
        "compound",
        compound,
        &[("Single", "single"), ("Double", "double"), ("Thick Thin", "thickThin"), ("Thin Thick", "thinThick"), ("Triple", "triple")],
    );
    let cap = match line.cap.unwrap_or_default() {
        LineCap::Flat => "flat",
        LineCap::Round => "round",
        LineCap::Square => "square",
    };
    line_choice(app, ui, "Cap type", "cap", cap, &[("Flat", "flat"), ("Round", "round"), ("Square", "square")]);
    let join = match line.join.unwrap_or_default() {
        LineJoin::Round => "round",
        LineJoin::Bevel => "bevel",
        LineJoin::Miter => "miter",
    };
    line_choice(app, ui, "Join type", "join", join, &[("Round", "round"), ("Bevel", "bevel"), ("Miter", "miter")]);
    let arrows = [("None", "none"), ("Arrow", "triangle"), ("Open Arrow", "arrow"), ("Stealth", "stealth"), ("Diamond", "diamond"), ("Oval", "oval")];
    let sizes = [("Small", "sm"), ("Medium", "med"), ("Large", "lg")];
    for (label, key, size_label, size_key, end) in
        [("Begin arrow", "head", "Begin size", "headSize", &line.head), ("End arrow", "tail", "End size", "tailSize", &line.tail)]
    {
        line_choice(app, ui, label, key, end.as_ref().map_or("none", |end| end.kind.as_str()), &arrows);
        if let Some(end) = end {
            line_choice(app, ui, size_label, size_key, &end.w, &sizes);
        }
    }
}

/// Asks for a picture file and makes it the selected shapes' fill.
fn pick_fill_picture(app: &mut SlideApp) {
    app.pick_and_run("picture", "shape.fill", json!({}));
}

fn picture_fill_options(app: &mut SlideApp, ui: &mut Ui, picture: &deckcraft_model::style::PictureFill) {
    use deckcraft_model::style::PictureMode;
    let mut source = Field::new(Word::plain(tl!("Picture source")))
        .layout(FieldLayout::Beside)
        .show(ui, |ui, _| Button::new(Word::plain(tl!("Insert…"))).show(ui));
    if source.settle(|_, output| output.clicked()).unwrap_or(false) {
        pick_fill_picture(app);
    }
    if let Some(tile) = checkbox(ui, tl!("Tile picture as texture"), matches!(picture.mode, PictureMode::Tile { .. })) {
        run(app, "shape.fill", json!({"pictureProps": {"tile": tile}}));
    }
    match &picture.mode {
        PictureMode::Tile { tx, ty, sx, sy, flip, align } => {
            for (label, value, unit, key, scale) in [
                ("Offset X", *tx, UnitKind::Points, "offsetX", 1.0),
                ("Offset Y", *ty, UnitKind::Points, "offsetY", 1.0),
                ("Scale X", sx * 100.0, UnitKind::Percent, "scaleX", 0.01),
                ("Scale Y", sy * 100.0, UnitKind::Percent, "scaleY", 0.01),
            ] {
                if let Some(value) = number(ui, label, value, 0.1, unit) {
                    run(app, "shape.fill", json!({"pictureProps": {key: value * scale}}));
                }
            }
            let aligns = [
                ("Top left", "tl"),
                ("Top", "t"),
                ("Top right", "tr"),
                ("Left", "l"),
                ("Center", "ctr"),
                ("Right", "r"),
                ("Bottom left", "bl"),
                ("Bottom", "b"),
                ("Bottom right", "br"),
            ];
            let mirrors = [("None", "none"), ("Horizontal", "x"), ("Vertical", "y"), ("Both", "xy")];
            for (label, key, options, current) in [("Alignment", "align", &aligns[..], align), ("Mirror type", "mirror", &mirrors[..], flip)] {
                if let Some(value) = select(ui, label, current, options) {
                    run(app, "shape.fill", json!({"pictureProps": {key: value}}));
                }
            }
        }
        PictureMode::Stretch { fill_rect } => {
            // [left, top, right, bottom]: editing top (index 1) preserves indices 0, 2 and 3.
            for (index, label) in ["Offset left", "Offset top", "Offset right", "Offset bottom"].into_iter().enumerate() {
                if let Some(value) = number(ui, label, fill_rect[index] * 100.0, 1.0, UnitKind::Percent) {
                    let mut rect = *fill_rect;
                    rect[index] = value / 100.0;
                    run(app, "shape.fill", json!({"pictureProps": {"stretch": rect}}));
                }
            }
        }
    }
    if let Some(rotate) = checkbox(ui, tl!("Rotate with shape"), !picture.upright) {
        run(app, "shape.fill", json!({"pictureProps": {"rotateWithShape": rotate}}));
    }
}

fn text_tab(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    use deckcraft_model::text::{Anchor, AutoFit, TextDir};
    Section::fixed(Word::plain(tl!("Text Fill"))).id_salt("text-fill").show(ui, |ui, _| text_fill_options(app, ui, sh));
    Section::fixed(Word::plain(tl!("Text Outline"))).id_salt("text-outline").show(ui, |ui, _| text_outline_options(app, ui, sh));
    text_effects_section(app, ui, sh);
    let body = effective_body(app, sh);
    Section::fixed(Word::plain(tl!("Text Box"))).id_salt("text-box").show(ui, |ui, _| {
        let dir = match body.vert {
            None | Some(TextDir::Horizontal) => "horizontal",
            Some(TextDir::Vertical270) => "rotate270",
            Some(TextDir::Stacked | TextDir::StackedRtl) => "stacked",
            Some(_) => "rotate90",
        };
        if let Some(dir) = select(
            ui,
            "Text direction",
            dir,
            &[("Horizontal", "horizontal"), ("Rotate all text 90°", "rotate90"), ("Rotate all text 270°", "rotate270"), ("Stacked", "stacked")],
        ) {
            run(app, "format.direction", json!({"dir": dir}));
        }
        let anchor = match body.anchor.unwrap_or(Anchor::Top) {
            Anchor::Top => "top",
            Anchor::Middle => "middle",
            Anchor::Bottom => "bottom",
            Anchor::Justified => "justified",
            Anchor::Distributed => "distributed",
        };
        if let Some(anchor) = choice_buttons(ui, "Vertical alignment", anchor, &[("Top", "top"), ("Middle", "middle"), ("Bottom", "bottom")]) {
            run(app, "format.anchor", json!({"anchor": anchor}));
        }
        let autofit = match body.autofit {
            Some(AutoFit::Shrink { .. }) => "shrink",
            Some(AutoFit::Shape) => "resize",
            _ => "none",
        };
        if let Some(mode) = choice_buttons(
            ui,
            "Autofit",
            autofit,
            &[("Do not Autofit", "none"), ("Shrink text on overflow", "shrink"), ("Resize shape to fit text", "resize")],
        ) {
            run(app, "format.autofit", json!({"mode": mode}));
        }
        if let Some(on) = checkbox(ui, tl!("Do not rotate text"), body.upright == Some(true)) {
            run(app, "format.upright", json!({"on": on}));
        }
        if let Some(wrap) = checkbox(ui, tl!("Wrap text in shape"), body.wrap.unwrap_or(true)) {
            run(app, "format.wrap", json!({"on": wrap}));
        }
        Section::fixed(Word::plain(tl!("Margins (pt)"))).show(ui, |ui, _| {
            for (label, key, value) in [
                ("Left", "left", body.inset_l.unwrap_or(7.2)),
                ("Right", "right", body.inset_r.unwrap_or(7.2)),
                ("Top", "top", body.inset_t.unwrap_or(3.6)),
                ("Bottom", "bottom", body.inset_b.unwrap_or(3.6)),
            ] {
                if let Some(value) = number(ui, label, value, 1.0, UnitKind::Points) {
                    run(app, "format.margins", json!({key: value.max(0.0)}));
                }
            }
        });
        let mut columns = Field::new(Word::plain(tl!("Columns"))).layout(FieldLayout::Beside).show(ui, |ui, _| {
            let mut row = Row::new().wrap(true).show(ui, |ui, _| {
                let mut picked = None;
                for count in 1..=3 {
                    if Button::new(count.to_string()).show(ui).clicked() {
                        picked = Some(count);
                    }
                }
                (picked, Button::new(Word::plain(tl!("Columns…"))).show(ui).clicked())
            });
            row.settle(|_, output| *output)
        });
        if let Some((count, dialog)) = columns.settle(|_, output| *output).flatten() {
            if let Some(count) = count {
                run(app, "format.columns", json!({"count": count, "spacing": 18}));
            }
            if dialog {
                app.open_dialog("columns", json!({}));
            }
        }
    });
}

fn picture_tab(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let ShapeKind::Picture { fill } = &sh.kind else { return };
    // One label column for the four sliders, so their tracks line up.
    let mut adjusts = Vec::new();
    FieldGroup::new(Word::plain("Picture Corrections")).show(ui, |ui, _| {
        for (label, key, value, range) in [
            ("Brightness", "brightness", fill.adjust.brightness * 100.0, -100.0..=100.0),
            ("Contrast", "contrast", fill.adjust.contrast * 100.0, -100.0..=100.0),
            ("Saturation", "saturation", fill.adjust.saturation.unwrap_or(1.0) * 100.0, 0.0..=400.0),
            ("Transparency", "transparency", (1.0 - fill.alpha.unwrap_or(1.0)) * 100.0, 0.0..=100.0),
        ] {
            let shown = app.session.active().map_or(Mixed::Same(value), |st| {
                let differs = st.selected_shapes().iter().any(|shape| picture_adjustment(shape, key).is_some_and(|other| other * 100.0 != value));
                if differs { Mixed::Mixed } else { Mixed::Same(value) }
            });
            if let Some(value) = slider_field(ui, label, shown, range, UnitKind::Percent, FieldDecimals::Look) {
                adjusts.push(json!({key: value / 100.0}));
            }
        }
    });
    for params in adjusts {
        run(app, "picture.adjust", params);
    }
    if Button::new(Word::plain(tl!("Reset Picture"))).show(ui).clicked() {
        run(app, "picture.reset", json!({}));
    }
}

/// The effective body properties shown by Text Options, including placeholder inheritance.
fn effective_body(app: &SlideApp, sh: &Shape) -> deckcraft_model::text::BodyProps {
    let local = || sh.text.as_ref().map(|t| t.body.clone()).unwrap_or_default();
    let Some(st) = app.session.active() else { return local() };
    let Some(ctx) = selection_context(st) else { return local() };
    deckcraft_model::resolve::body(&ctx, sh)
}

/// The inheritance context of the page the selection is on.
fn selection_context(st: &deckcraft_engine::DocState) -> Option<deckcraft_model::resolve::Ctx<'_>> {
    use deckcraft_engine::Target;
    use deckcraft_model::resolve::Ctx;
    match st.selection.target {
        Target::Slides => st.current_slide().and_then(|slide| Ctx::for_slide(&st.doc, slide)),
        Target::Master { master } => st.doc.masters.get(master).map(|m| Ctx::for_master(&st.doc, m)),
        Target::Layout { master, layout } => st.doc.masters.get(master).and_then(|m| m.layouts.get(layout).map(|l| Ctx::for_layout(&st.doc, m, l))),
        target @ (Target::Handout | Target::NotesMaster) => deckcraft_engine::page_master(&st.doc, target).map(|m| Ctx::for_master(&st.doc, m)),
    }
}

/// The selected run's effective props, or the first run's for a shape-level selection.
pub(crate) fn first_run_props(app: &SlideApp, sh: &Shape) -> Option<deckcraft_model::text::RunProps> {
    let st = app.session.active()?;
    let ctx = selection_context(st)?;
    let shape = if let Some(t) = st.selection.text.as_ref() { st.shape(t.shape)? } else { sh };
    let (para, run) = if let Some(t) = st.selection.text.as_ref() {
        let body = deckcraft_engine::cmd::text::body_of(st, t)?;
        let (a, _) = t.ordered();
        let para = body.paragraphs.get(a.0)?;
        let pos = if t.is_range() { (a.0, a.1.saturating_add(1)) } else { a };
        (para, deckcraft_model::edit::props_at(body, pos))
    } else {
        let body = sh.text.as_ref()?;
        let para = body.paragraphs.iter().find(|p| !p.runs.is_empty()).or_else(|| body.paragraphs.first())?;
        let run = para.runs.first().map(|r| r.props.clone()).unwrap_or_default();
        (para, run)
    };
    Some(deckcraft_model::resolve::run(&ctx, shape, para, &run))
}

/// Text Fill: No fill, Solid fill or Gradient fill (with its angle), the colour and the transparency.
fn text_fill_options(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    use deckcraft_model::style::GradientShape;
    let fill = first_run_props(app, sh).and_then(|r| r.fill);
    let (kind, angle) = match &fill {
        Some(Fill::None) => ("none", 0.0),
        Some(Fill::Gradient(g)) => ("gradient", if let GradientShape::Linear { angle, .. } = g.shape { angle } else { 0.0 }),
        _ => ("solid", 0.0),
    };
    if let Some(mode) = radios(ui, "Text fill type", kind, &[("No fill", "none"), ("Solid fill", "solid"), ("Gradient fill", "gradient")]) {
        run(app, "format.textFill", json!({"mode": mode}));
    }
    if kind == "solid" {
        color_row(app, ui, &format!("shape:{}:text-fill", sh.id.0), "Color", None, |app, pick| {
            if let Some(color) = pick {
                run(app, "format.color", json!({"color": cref_param(&color)}));
            }
        });
    }
    if kind == "gradient"
        && let Some(angle) = number(ui, "Angle", angle, 15.0, UnitKind::Degrees)
    {
        run(app, "format.textFill", json!({"mode": "gradient", "angle": angle}));
    }
    if kind != "none" {
        text_transparency_slider(app, ui, fill.as_ref());
    }
}

/// Text Outline: No line or Solid line, with its colour, width and dash.
fn text_outline_options(app: &mut SlideApp, ui: &mut Ui, sh: &Shape) {
    let line = first_run_props(app, sh).and_then(|r| r.outline).filter(|l| !matches!(l.fill, Some(Fill::None)));
    let kind = if line.is_some() { "solid" } else { "none" };
    if let Some(picked) = radios(ui, "Text outline type", kind, &[("No line", "none"), ("Solid line", "solid")]) {
        let params = if picked == "none" { json!({"none": true}) } else { json!({"width": 0.75}) };
        run(app, "format.textOutline", params);
    }
    let Some(line) = line else { return };
    color_row(app, ui, &format!("shape:{}:text-outline", sh.id.0), "Color", Some("No Outline"), |app, pick| {
        let params = pick.map_or_else(|| json!({"none": true}), |color| json!({"color": cref_param(&color)}));
        run(app, "format.textOutline", params);
    });
    if let Some(width) = number(ui, "Width", line.width.unwrap_or(0.75), 0.25, UnitKind::Points) {
        run(app, "format.textOutline", json!({"width": width.clamp(0.0, 1584.0)}));
    }
    let dash = match &line.dash {
        None => "solid",
        Some(deckcraft_model::style::Dash::Preset { name }) => name.as_str(),
        Some(deckcraft_model::style::Dash::Custom { .. }) => "custom",
    };
    if let Some(dash) = dash_samples(ui, dash) {
        run(app, "format.textOutline", json!({"dash": dash}));
    }
}

fn picture_adjustment(shape: &Shape, key: &str) -> Option<f64> {
    let ShapeKind::Picture { fill } = &shape.kind else { return None };
    Some(match key {
        "brightness" => fill.adjust.brightness,
        "contrast" => fill.adjust.contrast,
        "saturation" => fill.adjust.saturation.unwrap_or(1.0),
        "transparency" => 1.0 - fill.alpha.unwrap_or(1.0),
        _ => return None,
    })
}

/// The transparency (0–1) of the effective text fill shown by Text Options.
pub(crate) fn text_transparency_of(fill: Option<&Fill>) -> f64 {
    match fill {
        Some(Fill::Solid { color }) => 1.0 - color.alpha(),
        Some(Fill::Gradient(g)) => g.stops.first().map_or(0.0, |s| 1.0 - s.color.alpha()),
        _ => 0.0,
    }
}

/// Edits the selected text's transparency without a draft shared across shapes.
pub(crate) fn text_transparency_slider(app: &mut SlideApp, ui: &mut Ui, fill: Option<&Fill>) {
    if let Some(value) = slider(ui, "Transparency", text_transparency_of(fill) * 100.0, 0.0..=100.0, UnitKind::Percent, TRANSPARENCY_DECIMALS) {
        run(app, "format.textTransparency", json!({"value": value / 100.0}));
    }
}
