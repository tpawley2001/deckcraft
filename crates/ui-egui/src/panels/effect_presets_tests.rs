//! Format Shape ▸ Effects: the Shadow, Glow and Soft Edges preset tiles.

use craft::ui::runtime::env::{Label, WordSet as _};
use deckcraft_engine::Session;
use deckcraft_model::style::Effects;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::effect_presets::PresetWords;
use crate::{Services, SlideApp};

fn harness() -> Harness<'static, SlideApp> {
    let mut s = Session::with_new();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [80.0, 80.0, 200.0, 120.0]})).unwrap();
    let id = r.get("id").and_then(|v| v.as_u64()).unwrap();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();
    let mut h = crate::test_harness::harness_with(s, Services::default(), Harness::builder().with_size(egui::vec2(1800.0, 1100.0)), |_| {});
    h.state_mut().ui.pane = Some("format".into());
    h.state_mut().ui.format_tab = "fill".into();
    h.run_steps(3);
    click(&mut h, "Effects");
    h
}

fn effects(h: &Harness<'_, SlideApp>) -> Effects {
    h.state().session.active().unwrap().selected_shapes()[0].effects.clone().unwrap_or_default()
}

fn click(h: &mut Harness<'_, SlideApp>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn preset_tiles_set_shadow_glow_and_soft_edges() {
    let mut h = harness();
    let sizes = h.query_all_by_label("Size").count();
    click(&mut h, "Bottom shadow");
    let shadow = effects(&h).outer_shadow.expect("the bottom tile adds an outer shadow");
    assert!(shadow.dist > 0.0 && (shadow.dir - 90.0).abs() < 45.0, "the shadow falls below the shape: {shadow:?}");
    assert!(h.query_all_by_label("Size").count() > sizes, "the shadow's Size slider appears once there is a shadow");

    click(&mut h, "Inner shadow");
    let fx = effects(&h);
    assert!(fx.outer_shadow.is_none() && fx.inner_shadow.is_some(), "{fx:?}");
    click(&mut h, "No shadow");
    let fx = effects(&h);
    assert!(fx.outer_shadow.is_none() && fx.inner_shadow.is_none(), "{fx:?}");

    // A radius tile keeps the glow's colour and transparency.
    h.state_mut().session.execute("shape.effects", &json!({"glowProps": {"color": "accent2", "transparency": 0.35, "radius": 8.0}})).unwrap();
    h.run_steps(3);
    let before = effects(&h).glow.unwrap();
    click(&mut h, "18 pt glow");
    let glow = effects(&h).glow.unwrap();
    assert!(glow.radius > before.radius, "the 18 pt tile widens the 8 pt glow");
    assert_eq!(glow.color, before.color, "a radius tile keeps the glow colour");
    click(&mut h, "No glow");
    assert!(effects(&h).glow.is_none());

    click(&mut h, "10 pt soft edges");
    assert!(effects(&h).soft_edge.is_some_and(|radius| radius > 0.0));
    click(&mut h, "No soft edges");
    assert_eq!(effects(&h).soft_edge, None);
}

#[test]
fn the_current_preset_tile_is_marked_selected() {
    let mut h = harness();
    let shadows = super::effect_presets::SHADOWS;
    for (preset, expected) in shadows {
        h.state_mut().session.execute("shape.effects", &json!({"shadow": preset})).unwrap();
        // Both zero distance and a downward direction match weaker classifications; alignment wins.
        if matches!(preset, "perspective" | "center") {
            h.state_mut().session.execute("shape.effects", &json!({"shadowProps": {"dist": 0, "dir": 90}})).unwrap();
        }
        let before = effects(&h);
        h.run_steps(3);
        for (_, label) in shadows {
            assert_eq!(h.get_by_label(label).accesskit_node().is_selected(), Some(label == expected), "{preset}: {label}");
        }
        assert_eq!(effects(&h), before, "showing a preset must not rewrite it");
    }
    let radii: Vec<_> = std::iter::once(0.0).chain(super::effect_presets::GLOWS).collect();
    let words = PresetWords::english();
    for radius in &radii {
        h.state_mut().session.execute("shape.effects", &json!({"glowProps": {"radius": radius}})).unwrap();
        h.run_steps(3);
        for candidate in &radii {
            let label: Label =
                if *candidate == 0.0 { words.no_glow.clone() } else { words.glow_radius.fill(&[("radius", &candidate.to_string())]).into() };
            assert_eq!(h.get_by_label(label.as_str()).accesskit_node().is_selected(), Some(candidate == radius), "{radius}: {}", label.as_str());
        }
    }
}

/// #1661: text with an inherited shadow displays the shadow in the Format Shape Text Options
/// rather than showing "Shadow: None", while Shape Effects shows only the shape's own effects.
#[test]
fn inherited_text_shadow_is_shown_in_text_options() {
    let mut s = Session::with_new();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [80.0, 80.0, 200.0, 120.0], "text": "Quote"})).unwrap();
    let id = r.get("id").and_then(|v| v.as_u64()).unwrap();
    s.execute("edit.select", &json!({"ids": [id]})).unwrap();

    // Set an inherited shadow on the master's body style (simulating layout/master inheritance).
    s.edit(|doc, _| {
        let slide = std::sync::Arc::make_mut(&mut doc.slides[0]);
        let sh = slide.shapes.iter_mut().find(|s| s.id.0 as u64 == id).unwrap();
        sh.ph =
            Some(deckcraft_model::Placeholder { kind: deckcraft_model::PhType::Body, idx: 1, vertical: false, size: None, has_custom_prompt: false });
        let master = std::sync::Arc::make_mut(&mut doc.masters[0]);
        let mut lvl = master.body_style.level(0).cloned().unwrap_or_default();
        lvl.run.shadow = Some(deckcraft_model::style::Shadow {
            color: deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Dk1),
            blur: 4.0,
            dist: 3.0,
            dir: 90.0,
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: String::new(),
            rotate_with_shape: false,
        });
        master.body_style.set(0, lvl);
        Ok(())
    })
    .unwrap();

    let mut app = SlideApp::new(s, Services::default());
    app.ui.pane = Some("format".into());
    app.ui.format_tab = "text".into();
    let mut h = Harness::builder().with_size(egui::vec2(1800.0, 1100.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);

    // Under Text Options, the text shadow checkbox reflects the inherited shadow and can turn it off.
    assert_eq!(h.get_by_label("Text shadow").accesskit_node().toggled(), Some(Toggled::True));
    assert!(!h.get_by_label("Text shadow").accesskit_node().is_disabled());
    assert!(h.query_all_by_label("Size").count() >= 1);
    assert!(h.query_all_by_label("Distance").count() >= 1);
    // Switch to Shape Effects tab: the shape has no shape-level shadow, so it shows "No shadow" toggled.
    h.state_mut().ui.format_tab = "effects".into();
    h.run_steps(2);
    assert_eq!(h.get_by_label("No shadow").accesskit_node().toggled(), Some(Toggled::True));
}
