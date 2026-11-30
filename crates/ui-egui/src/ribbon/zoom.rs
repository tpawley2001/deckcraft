//! The Zoom tab, shown when the selection holds a slide, section or summary zoom: Change Image,
//! Zoom Background, Return to Zoom and Duration (`zoom.options`).

use super::{Icon, SlideApp, json};
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::form::Field;
use craft::ui::layout_components::Stack;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::text::{NumberField, StepArrows};

/// Opens the first selected zoom's image, background, return and duration controls.
pub(crate) fn zoom_tab(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    // The controls show the first selected zoom.
    let first = app.session.active().and_then(|d| {
        d.selected_shapes().into_iter().find_map(|s| s.zoom.as_ref().map(|z| (z.clone(), s.click.as_ref().is_some_and(|l| l.zoom_return.is_some()))))
    });
    let has = first.is_some();
    row.group(RibbonGroup::new("zoom.image", "Image", Icon::ChangePicture.id().into()), |ui| {
        let opener = Button::new("Change Image")
            .icon(Icon::ChangePicture.id())
            .arrangement(Arrangement::Stacked)
            .trailing_icon(DisclosureGlyph::menu_button())
            .enabled(has)
            .show(ui);
        Menu::new("Change Image").opened_by(&opener.response, Trigger::Click).show(ui, |ui, cx| {
            if MenuItem::new("Change Image…").show(ui).ran {
                let _ = app.run("app.zoomImageDialog", json!({}));
                cx.request_close();
            }
            if MenuItem::new("Reset Image").show(ui).ran {
                let _ = app.run("zoom.options", json!({"resetImage": true}));
                cx.request_close();
            }
        });
    });
    row.group(RibbonGroup::new("zoom.background", "Zoom Background", Icon::FormatBackground.id().into()), |ui| {
        let left_out = first.as_ref().is_some_and(|(z, _)| !z.show_background());
        let output = ToggleButton::new("Zoom Background", Bind::given(left_out))
            .icon(Icon::FormatBackground.id())
            .arrangement(Arrangement::Stacked)
            .tooltip("Leave the target slide's background out")
            .enabled(has)
            .show(ui);
        if output.clicks > 0 {
            let _ = app.run("zoom.options", json!({"background": !left_out}));
        }
    });
    row.group(RibbonGroup::new("zoom.options", "Zoom Options", Icon::Duration.id().into()), |ui| {
        Stack::new().show(ui, |ui, _| {
            let back = first.as_ref().is_some_and(|(_, b)| *b);
            if let Some(value) = Checkbox::new(Bind::given(back)).label("Return to Zoom").enabled(has).show(ui).value() {
                let _ = app.run("zoom.options", json!({"returnToZoom": *value}));
            }
            let duration = first.as_ref().map(|(z, _)| f64::from(z.transition_ms) / 1000.0).unwrap_or(1.0);
            let mut field = Field::new("Duration").id_salt("zoom-duration").show(ui, |ui, _| {
                NumberField::new("Duration", Bind::given(Some(duration)))
                    .range(0.0..=f64::MAX)
                    .step(0.25)
                    .unit("s")
                    .step_arrows(StepArrows::Trailing)
                    .enabled(has)
                    .show(ui)
                    .events
                    .committed()
                    .copied()
                    .flatten()
            });
            if let Some(seconds) = field.settle(|_, value| value.take()).flatten() {
                let _ = app.run("zoom.options", json!({"durationMs": (seconds.max(0.0) * 1000.0).round()}));
            }
        });
    });
}
