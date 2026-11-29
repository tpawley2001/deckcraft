//! The Zoom tab, shown when the selection holds a slide, section or summary zoom: Change Image,
//! Zoom Background, Return to Zoom and Duration (`zoom.options`).

use super::{Icon, SlideApp, Ui, big_button, group, json, rows, run, widgets};

pub(super) fn zoom_tab(app: &mut SlideApp, ui: &mut Ui) {
    // The toggles show the first selected zoom.
    let first = app.session.active().and_then(|d| {
        d.selected_shapes().into_iter().find_map(|s| s.zoom.as_ref().map(|z| (z.clone(), s.click.as_ref().is_some_and(|l| l.zoom_return.is_some()))))
    });
    let has = first.is_some();
    group(ui, |ui| {
        let r = big_button(ui, Icon::ChangePicture, "Change\nImage", has);
        egui::Popup::menu(&r).show(|ui| {
            if ui.button("Change Image…").clicked() {
                run(app, "app.zoomImageDialog", json!({}));
            }
            if ui.button("Reset Image").clicked() {
                run(app, "zoom.options", json!({"resetImage": true}));
            }
        });
    });
    group(ui, |ui| {
        let bg = first.as_ref().is_some_and(|(z, _)| !z.show_background());
        let r = widgets::big_button_ex(ui, Icon::FormatBackground, "Zoom\nBackground", has, false, bg)
            .0
            .on_hover_text("Leave the target slide's background out");
        if r.clicked() {
            run(app, "zoom.options", json!({"background": !bg}));
        }
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, has, bg, "Zoom Background"));
    });
    group(ui, |ui| {
        rows(ui, |ui| {
            let mut back = first.as_ref().is_some_and(|(_, b)| *b);
            if ui.add_enabled(has, egui::Checkbox::new(&mut back, "Return to Zoom")).changed() {
                run(app, "zoom.options", json!({"returnToZoom": back}));
            }
            ui.horizontal(|ui| {
                ui.label("Duration:");
                let d = first.as_ref().map(|(z, _)| f64::from(z.transition_ms) / 1000.0).unwrap_or(1.0);
                if let Some(v) = widgets::spinner(ui, "zoomdur", "Duration", d, 0.25, "", 46.0) {
                    run(app, "zoom.options", json!({"durationMs": (v.max(0.0) * 1000.0).round()}));
                }
            });
        });
    });
}
