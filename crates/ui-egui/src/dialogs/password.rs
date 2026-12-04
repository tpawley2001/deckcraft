//! The Password prompt for a password-protected presentation (#435): the file's name, a masked
//! field and the reason a password was refused under it.

use craft::ui::contract::{Bind, Outcome as _, Show as _};
use craft::ui::dialog::DialogHost;
use craft::ui::patterns::form_dialogs::{DialogFields, HostedParamDialog, Param, ParamDialog, ParamLayout, ParamResult};
use craft::ui::text::TextField;
use egui::Context;
use serde_json::{Value, json};

use crate::SlideApp;

/// The engine's message for a deck that can't open without a password ([`deckcraft_engine::EngineError::PasswordRequired`]).
pub(crate) const NEEDS_PASSWORD: &str = ": this file is password-protected";
/// The engine's message for a rejected password ([`deckcraft_engine::EngineError::WrongPassword`]).
pub(crate) const INCORRECT: &str = ": incorrect password";

/// What the user is told when a deck opened with a password is saved: the app cannot write an
/// encrypted package, so saving drops the protection the file had.
pub(crate) fn drops_password_note(name: &str) -> String {
    let label = std::path::Path::new(name).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| name.to_string());
    format!(
        "{label}: opened decrypted — {} can't encrypt on save, so Save will ask for a new file name; the original stays protected",
        deckcraft_engine::brand::APP_NAME
    )
}

/// The message under a rejected password field. The engine reports a bad password as
/// `<name>: incorrect password`; any other failure is not the password's fault and is shown as is.
pub(crate) fn rejected_password(name: &str, err: &str) -> String {
    match err.strip_prefix(name).and_then(|rest| rest.strip_prefix(": ")) {
        Some("incorrect password") => "Incorrect password. Please try again.".into(),
        _ => err.to_string(),
    }
}

/// The prompt over `params`: `{name, path?, data?, password?, error?}`. A retry after a rejection
/// opens with the text the user typed (`password`) and the reason under the field (`error`).
pub(crate) fn open(_app: &SlideApp, ctx: &Context, params: &Value) -> HostedParamDialog {
    let name = params.get("name").and_then(Value::as_str).unwrap_or("Presentation").to_string();
    let file_label = std::path::Path::new(&name).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| name.clone());
    let mut fields = DialogFields::new();
    fields.set("password", params.get("password").and_then(Value::as_str).unwrap_or_default().to_string());
    for key in ["name", "path", "data"] {
        if let Some(v) = params.get(key).and_then(Value::as_str) {
            fields.set(key, v.to_string());
        }
    }
    let error = params.get("error").and_then(Value::as_str).map(str::to_string);
    if let Some(error) = &error {
        fields.set("error", error.clone());
    }
    let mut rows = vec![
        Param::read_only_text("prompt", "", format!("“{file_label}” is protected by a password.")).full_width(),
        Param::custom("password", "Password", |ui, fields, _| {
            let mut typed = fields.text("password").unwrap_or_default().to_string();
            let shown = TextField::new("Password", Bind::bound(&mut typed)).masked().show(ui);
            if shown.value().is_some() {
                fields.set("password", typed);
            }
            shown.response().clone()
        })
        .companions(["name", "path", "data", "error"]),
    ];
    // A rejected password is explained under the field, not in the status bar.
    if let Some(error) = error {
        rows.push(Param::read_only_text("reason", "", error).full_width());
    }
    HostedParamDialog::new(ctx, "password", fields, move |fields| {
        ParamDialog::new("password", "Password", rows.clone()).values(Bind::bound(fields)).layout(ParamLayout::Document)
    })
}

/// Open: hand the read to the background (a key derivation can take seconds), so a rejected
/// password comes back through `poll_opening` as this prompt again, with the text typed.
pub(crate) fn finish(app: &mut SlideApp, result: &ParamResult, _host: &mut DialogHost) -> Result<(), String> {
    let name = result.fields.text("name").unwrap_or("Presentation").to_string();
    let pwd = result.fields.text("password").unwrap_or_default().to_string();
    match (result.fields.text("path"), result.fields.text("data")) {
        (Some(path), _) => {
            app.open_path_with_password_in_background(&path.to_string(), &pwd);
            Ok(())
        }
        (None, Some(data)) => match deckcraft_engine::cmd::base64_decode(data) {
            Some(bytes) => {
                app.open_bytes_with_password_in_background(&name, &bytes, &pwd);
                Ok(())
            }
            None => Err("This file's data could not be read.".into()),
        },
        (None, None) => Err("missing file path or data".into()),
    }
}

/// The prompt again after a rejection: the same file, the text typed and the reason.
pub(crate) fn retry_params(prompt: &Value, password: Option<&str>, reason: &str) -> Value {
    let mut params = if prompt.is_object() { prompt.clone() } else { json!({}) };
    params["password"] = json!(password.unwrap_or_default());
    params["error"] = json!(reason);
    params
}
