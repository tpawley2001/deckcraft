//! Insert › Object: create the object from a Word, Excel or PowerPoint file, embedded or linked,
//! shown as an icon. OK runs `insert.object`.

use super::{Dialog, SlideApp, Tokens, Ui, buttons, check, json};

/// Returns true when the dialog should close.
pub(super) fn insert_object_dialog(app: &mut SlideApp, ui: &mut Ui, d: &mut Dialog) -> bool {
    ui.set_min_width(440.0);
    ui.label(egui::RichText::new("Create from file").strong());
    let mut path = d.get("path", "");
    ui.horizontal(|ui| {
        let l = ui.label("File:");
        ui.add(egui::TextEdit::singleline(&mut path).desired_width(280.0)).labelled_by(l.id);
        if ui.button("Browse…").clicked() {
            if let Some(pick) = app.services.pick_open.as_mut() {
                if let Some(p) = pick("object") {
                    path = p;
                }
            } else {
                app.set_status("Insert Object needs the desktop app for now".to_string());
            }
        }
    });
    d.fields.insert("path".into(), path.clone());
    let link = check(ui, d, "Link", "link", false);
    let mut icon = true;
    ui.add_enabled(false, egui::Checkbox::new(&mut icon, "Display as icon"));
    ui.add_space(4.0);
    let hint = if link {
        "The presentation links to the file instead of keeping a copy, and shows its icon."
    } else {
        "The file is embedded in the presentation and shown as its icon."
    };
    ui.add(egui::Label::new(egui::RichText::new(hint).size(11.0).color(Tokens::get(ui.ctx()).text_dim)).wrap());
    let (ok, cancel) = buttons(ui, "OK");
    if ok {
        let path = path.trim();
        if path.is_empty() {
            app.set_status("Choose a Word, Excel or PowerPoint file to insert".to_string());
            return false;
        }
        return app.run("insert.object", json!({"path": path, "link": link})).is_ok();
    }
    cancel
}
