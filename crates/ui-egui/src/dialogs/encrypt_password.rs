//! File › Info › Protect Presentation › Encrypt with Password: a masked password and its
//! confirmation. Saving a `.pptx` then writes an encrypted package; an empty password removes the
//! protection.

use craft::ui::contract::{Bind, Outcome as _, Show as _};
use craft::ui::dialog::DialogHost;
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog, ParamLayout, ParamResult};
use craft::ui::text::TextField;
use egui::Context;
use serde_json::{Value, json};

use crate::SlideApp;

/// A masked text row bound to the field `key`.
fn masked(key: &'static str, label: &'static str) -> Param {
    Param::custom(key, label, move |ui, fields, _| {
        let mut typed = fields.text(key).unwrap_or_default().to_string();
        let shown = TextField::new(label, Bind::bound(&mut typed)).masked().show(ui);
        if shown.value().is_some() {
            fields.set(key, typed);
        }
        shown.response().clone()
    })
}

/// The dialog over `params`: `{encrypted?}` (whether the presentation already has a password).
pub(crate) fn open(_app: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
    let mut fields = DialogFields::new();
    fields.set("password", String::new());
    fields.set("confirm", String::new());
    let note = if params.get("encrypted").and_then(Value::as_bool) == Some(true) {
        tl!("This presentation has a password. Type a new one to change it, or leave both boxes empty to remove it.")
    } else {
        tl!("Encrypt the contents of this file. If you lose or forget the password, it cannot be recovered.")
    };
    let rows =
        vec![Param::read_only_text("note", "", note.to_string()).full_width(), masked("password", "Password"), masked("confirm", "Reenter password")];
    HostedParamDialog::new(ctx, "encryptPassword", fields, move |fields| {
        ParamDialog::new("encryptPassword", tl!("Encrypt Presentation"), rows.clone()).values(Bind::bound(fields)).layout(ParamLayout::Document)
    })
}

/// OK: set the password (a mismatch keeps the dialog open with the reason).
pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let password = result.fields.text("password").unwrap_or_default().to_string();
    let confirm = result.fields.text("confirm").unwrap_or_default().to_string();
    let v = app.run("file.encryptWithPassword", json!({"password": password, "confirm": confirm})).map_err(|e| e.to_string())?;
    app.set_status(if v["encrypted"] == json!(true) {
        "A password is required to open this presentation once it is saved"
    } else {
        "The password was removed; save to write an unprotected file"
    });
    Ok(())
}
