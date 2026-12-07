//! File menu: new, open, save, export, close, properties.

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_media::MediaInfo;
use deckcraft_model::{MediaId, MediaItem, Presentation, Shape, ShapeKind, defaults};
use serde_json::{Value, json};

use super::{
    CommandSpec, NOTHING_SELECTED, always, bad, base64_decode, base64_encode, bool_or, cmd, f64_or, has_doc, has_selection, ok, opt_usize_param,
    str_param, targets, usize_param,
};
use crate::{DocState, EngineError, Result, Session};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            noundo "file.new",
            "New Presentation",
            ["File"],
            Some("Cmd+N"),
            "{theme?: name, template?: starter name, size?: [w,h] pt, blank?: bool}",
            always,
            new
        ),
        cmd!(query "file.templates", "Starter Templates", [], None, "{} → [{name, summary, theme, slides}]", always, templates),
        cmd!(noundo "file.open", "Open…", ["File"], Some("Cmd+O"), "{path, password?}", always, open),
        cmd!(
            noundo "file.adopt",
            "Open",
            [],
            None,
            "{path, token?, data?: base64} (a presentation the host read in the background and staged with Session::stage_loaded; without one, reads data when given, else path like file.open)",
            always,
            adopt
        ),
        cmd!(noundo "file.openBytes", "Open Data", [], None, "{name, data: base64, password?}", always, open_bytes),
        cmd!(noundo "file.save", "Save", ["File"], Some("Cmd+S"), "{path?, format?: deckcraft|pptx, password?: string (\"\" saves unprotected; kept for later saves; absent: the document's password)}", has_doc, save),
        cmd!(noundo "file.saveAs", "Save As…", ["File"], Some("Cmd+Shift+S"), "{path, format?, password?}", has_doc, save_as),
        cmd!(noundo "file.saveTemplate", "Save as Template…", ["File"], None, "{path}", has_doc, save_as),
        cmd!(query "file.saveBytes", "Save to Data", [], None, "{format?: deckcraft|pptx, password?} → {data: base64}", has_doc, save_bytes_cmd),
        cmd!(
            noundo "file.encryptWithPassword",
            "Encrypt with Password…",
            ["File"],
            None,
            "{password?, confirm?} → {encrypted}: the password Save encrypts .pptx files with (agile AES-256); \"\" removes it; without `password` the app asks for one",
            has_doc,
            encrypt_with_password
        ),
        cmd!(noundo "file.export", "Export…", ["File"], None, "{path, format?: png|jpeg|tiff|bmp|pptx|odp|deckcraft|outline|txt|rtf|pdf|gif|picture-presentation (else by path), slide?: index, all?: bool, scale?: px per pt, layout?: slides|notes|handouts (pdf), perPage?: 1|2|3|4|6|9, paper?: letter|a4|legal|a3 (pdf), orientation?: portrait|landscape (pdf), vector? (pdf; true), dpi?, slides?: [index]|range (\"1-3,5\"), includeHidden?, textLayer?, frame?, tagged? (pdf; true: structure tags for accessibility), transparentBackground?: bool (png: leave the slide background out), width?: px 16-3840|small|medium|large|extraLarge (gif), secondsPerSlide?: 0.1-600 (gif; 5), loop?: bool (gif; true: forever)} → {path, bytes} or {files} (png, jpeg, tiff, bmp); gif adds frames, width, height, secondsPerSlide", has_doc, export),
        cmd!(
            noundo "shape.saveAsPicture",
            "Save as Picture…",
            [],
            None,
            "{path, format?: png|jpeg|gif|tiff|bmp (else by the path's extension), ids?: [shape id] (else the selection), scale?: px per pt (2; the longer side stops at 2048 px)} → {path, bytes, width, height}: the shapes as one picture cut to them (with what their outlines and effects draw outside them, at least 8 pt); PNG and TIFF keep the background see-through, JPEG, GIF and BMP put the shapes on white",
            has_selection,
            save_as_picture
        ),
        cmd!(
            query "file.info",
            "Info",
            ["File"],
            None,
            "{} → {title, path, format, dirty, slides, hiddenSlides, sections, bytes?, properties}",
            has_doc,
            info
        ),
        cmd!(query "file.render", "Render Slide", [], None, "{slide?: index, scale?, edit?: bool, transparentBackground?: bool} → {png: base64, width, height}", has_doc, render),
        cmd!(
            query "slide.colorAt",
            "Color At",
            [],
            None,
            "{slide?: index, x, y (slide units), scale?: px per unit (2)} → {color: \"RRGGBB\", alpha: 0..255, x, y}: the colour drawn at a point of the slide (the Eyedropper)",
            has_doc,
            color_at
        ),
        cmd!(noundo "file.close", "Close", ["File"], Some("Cmd+W"), "{}", has_doc, close),
        cmd!(
            "file.properties",
            "Properties",
            ["File"],
            None,
            "{title?, subject?, author?, keywords?, comments?, category?, company?} → properties",
            has_doc,
            properties
        ),
        cmd!(noundo "file.recovery.save", "Save AutoRecover Information", [], None, "{} → {written}", has_doc, recovery_save),
        cmd!(query "file.recovery.list", "Recovered Presentations", [], None, "{} → [{uid, path, title, saved}]", always, recovery_list),
        cmd!(noundo "file.recovery.open", "Open Recovered Presentations", [], None, "{} → {opened: [document index]}", always, recovery_open),
        cmd!(noundo "file.recovery.discard", "Discard Recovered Presentations", [], None, "{uid?: one entry (else all)}", always, recovery_discard),
        cmd!(noundo "file.revert", "Revert", [], None, "{}", has_doc, revert),
        cmd!(noundo "window.next", "Next Window", ["Window"], Some("Cmd+`"), "{index?}", has_doc, next_window),
    ]
}

fn theme_named(name: &str) -> Option<deckcraft_model::Theme> {
    deckcraft_model::theme::builtin_themes().into_iter().find(|t| t.name.eq_ignore_ascii_case(name))
}

fn slide_size(p: &Value) -> deckcraft_geom::Size {
    p.get("size")
        .and_then(Value::as_array)
        .and_then(|a| Some(deckcraft_geom::Size::new(a.first()?.as_f64()?, a.get(1)?.as_f64()?)))
        .filter(|s| s.width >= 1.0 && s.height >= 1.0 && s.width < 5000.0 && s.height < 5000.0)
        .unwrap_or(defaults::WIDE)
}

fn templates(_s: &mut Session, _p: &Value) -> Result<Value> {
    Ok(json!({
        "templates": crate::templates::starters().iter().map(|t| json!({
            "name": t.name,
            "summary": t.summary,
            "theme": t.theme,
            "slides": t.slides.len(),
        })).collect::<Vec<_>>(),
    }))
}

fn new(s: &mut Session, p: &Value) -> Result<Value> {
    let template = str_param(p, "template").filter(|t| !t.is_empty());
    let theme_name = str_param(p, "theme").filter(|t| !t.is_empty());
    if template.is_some() && theme_name.is_some() {
        return Err(bad("file.new", "pass `theme` or `template`, not both"));
    }
    if template.is_some() && bool_or(p, "blank", false) {
        return Err(bad("file.new", "a template is not a blank presentation"));
    }
    let size = slide_size(p);
    let (doc, template_name) = if let Some(name) = template {
        let doc = crate::templates::build(name, size)?;
        let chosen = crate::templates::find(name).map(|t| t.name);
        (doc, chosen)
    } else {
        let theme = theme_name.and_then(theme_named).unwrap_or_default();
        (defaults::blank_presentation(size, theme, !bool_or(p, "blank", false)), None)
    };
    let slides = doc.slides.len();
    let title = s.next_untitled();
    let i = s.add_document(DocState::new(doc, None, title));
    let mut out = json!({"document": i, "slides": slides});
    if let Some(name) = template_name {
        out["template"] = json!(name);
    }
    Ok(out)
}

/// Recognise and read presentation bytes (native, PPTX), optionally with a password.
pub fn open_presentation_with_password(name: &str, bytes: &[u8], password: Option<&str>) -> Result<Presentation> {
    open_checked_with_password(name, bytes, password).map(|(p, _)| p)
}

/// [`open_presentation_with_password`] without a password (callers: `design.rs`, `reuse.rs`,
/// `review.rs`, tests, CLI).
pub fn open_presentation(name: &str, bytes: &[u8]) -> Result<Presentation> {
    open_presentation_with_password(name, bytes, None)
}

/// What a file lost on opening.
#[derive(Debug, Default, Clone)]
pub struct Damage {
    /// Pictures and media a `.deckcraft` file had lost or damaged.
    pub media: Vec<String>,
    /// Slides a `.pptx` lists but that couldn't be read, so they are not in the presentation.
    pub slides: Vec<String>,
    /// Content a `.pptx` had that was cut to fit a limit; the file still opened.
    pub warnings: Vec<String>,
}

impl Damage {
    pub fn is_empty(&self) -> bool {
        self.media.is_empty() && self.slides.is_empty() && self.warnings.is_empty()
    }
}

/// [`open_presentation`], plus what the file had lost or damaged.
pub fn open_checked(name: &str, bytes: &[u8]) -> Result<(Presentation, Damage)> {
    open_checked_with_password(name, bytes, None)
}

/// [`open_checked`], decrypting a password-protected package (or `.ppt`) with `password`.
pub fn open_checked_with_password(name: &str, bytes: &[u8], password: Option<&str>) -> Result<(Presentation, Damage)> {
    if deckcraft_format::sniff(bytes) {
        let (p, media) = deckcraft_format::load_checked(bytes).map_err(|e| EngineError::Other(e.to_string()))?;
        return Ok((p, Damage { media, ..Default::default() }));
    }
    open_other(name, bytes, password).map(|(p, slides, warnings)| (p, Damage { slides, warnings, ..Default::default() }))
}

fn open_other(name: &str, bytes: &[u8], password: Option<&str>) -> Result<(Presentation, Vec<String>, Vec<String>)> {
    if deckcraft_pptx::sniff(bytes) || deckcraft_pptx::is_encrypted(bytes) {
        let (mut p, lost_slides, warnings) = deckcraft_pptx::import_report_with_password(bytes, password).map_err(|e| match e {
            deckcraft_pptx::PptxError::PasswordRequired => EngineError::PasswordRequired(name.to_string()),
            deckcraft_pptx::PptxError::WrongPassword => EngineError::WrongPassword(name.to_string()),
            e => EngineError::Other(e.to_string()),
        })?;
        deckcraft_format::repair(&mut p);
        probe_clips(&mut p);
        draw_undrawn_smartart(&mut p);
        return Ok((p, lost_slides, warnings));
    }
    if deckcraft_pptx::sniff_odp(bytes) {
        let mut p = deckcraft_pptx::import_odp(bytes).map_err(|e| EngineError::Other(format!("{name}: {e}")))?;
        deckcraft_format::repair(&mut p);
        return Ok((p, vec![], vec![]));
    }
    if deckcraft_ppt::sniff(bytes) {
        let imported = match password {
            Some(pw) => deckcraft_ppt::import_with_password_checked(bytes, pw),
            None => deckcraft_ppt::import_checked(bytes),
        };
        // A protected `.ppt` asks for its password through the same prompt as a protected `.pptx`.
        let (mut p, lost_slides) = imported.map_err(|e| match e {
            deckcraft_ppt::PptError::Encrypted if password.is_none() => EngineError::PasswordRequired(name.to_string()),
            deckcraft_ppt::PptError::Encrypted | deckcraft_ppt::PptError::WrongPassword => EngineError::WrongPassword(name.to_string()),
            other => EngineError::Other(format!("{name}: {other}")),
        })?;
        deckcraft_format::repair(&mut p);
        return Ok((p, lost_slides, vec![]));
    }
    if is_cfb(bytes) {
        return Err(EngineError::Other(format!(
            "{name}: this compound document is not a legacy binary PowerPoint (.ppt) presentation {} can read — save it as .pptx",
            crate::brand::APP_NAME
        )));
    }
    let lower = name.to_ascii_lowercase();
    let rtf = deckcraft_format::rtf::sniff_rtf(bytes);
    if rtf || lower.ends_with(".txt") || lower.ends_with(".md") {
        let text = if rtf { String::from_utf8_lossy(bytes).into_owned() } else { decode_outline_bytes(bytes) };
        let mut p = defaults::blank_presentation(defaults::WIDE, Default::default(), false);
        if rtf {
            deckcraft_format::rtf::rtf_to_slides(&mut p, &text);
        } else if lower.ends_with(".md") {
            deckcraft_format::markdown_to_slides(&mut p, &text);
        } else {
            deckcraft_format::outline_to_slides(&mut p, &text);
        }
        if p.slides.is_empty() {
            p = defaults::new_presentation(None);
        }
        return Ok((p, vec![], vec![]));
    }
    Err(EngineError::Other(format!("{name}: not a presentation {} can read", crate::brand::APP_NAME)))
}

/// Does this look like an OLE/CFB Compound File? An encrypted Office document and a legacy `.ppt`
/// share this container, so the eight magic bytes alone say nothing about encryption.
pub fn is_cfb(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}

/// Ask the UI to prompt for a password. Only raised when none was supplied: a rejected password is
/// reported to the caller, which already holds the text the user typed.
fn password_prompt(s: &mut Session, name: &str, params: Value) -> Result<Value> {
    s.ui_requests.push(crate::UiRequest::Dialog { id: "password".into(), params });
    Err(EngineError::PasswordRequired(name.to_string()))
}

/// Lay out each SmartArt graphic the file saved without a pre-drawn drawing (an empty group with
/// its outline): PowerPoint draws those from their data, so they are drawn from their nodes with
/// DeckCraft's own layout for the kind, with fresh ids.
fn draw_undrawn_smartart(p: &mut Presentation) {
    fn undrawn(shapes: &[Shape], depth: usize) -> bool {
        depth <= 64
            && shapes.iter().any(|s| match &s.kind {
                ShapeKind::Group { children, .. } => (children.is_empty() && s.diagram.is_some()) || undrawn(children, depth + 1),
                _ => false,
            })
    }
    fn fill(shapes: &mut [Shape], p: &mut Presentation, slide: usize, depth: usize) {
        if depth > 64 {
            return;
        }
        for s in shapes {
            let ShapeKind::Group { children, child } = &mut s.kind else { continue };
            if !children.is_empty() {
                fill(children, p, slide, depth + 1);
                continue;
            }
            let Some(d) = &s.diagram else { continue };
            if !(child.w.is_finite() && child.h.is_finite() && child.w > 0.0 && child.h > 0.0) {
                continue;
            }
            // `layout` draws at most the commands' shape cap; with the slide's fonts and theme the
            // node text is fitted as the layout constrains it.
            let pres: &Presentation = p;
            let mut v = match pres.slides.get(slide).and_then(|sl| deckcraft_model::resolve::Ctx::for_slide(pres, sl)) {
                Some(ctx) => crate::cmd::smartart::layout_fitted(d, *child, &ctx),
                None => crate::cmd::smartart::layout(d, *child),
            };
            for sh in &mut v {
                let Some(id) = p.alloc_id() else { return };
                sh.id = deckcraft_model::ShapeId(id);
            }
            *children = v;
        }
    }
    for i in 0..p.slides.len() {
        let Some(slide) = p.slides.get(i) else { break };
        if !undrawn(&slide.shapes, 0) {
            continue;
        }
        let mut shapes = slide.shapes.clone();
        fill(&mut shapes, p, i, 0);
        if let Some(slide) = p.slides.get_mut(i) {
            Arc::make_mut(slide).shapes = shapes;
        }
    }
}

/// Fill in each audio and video clip's length and picture size from its bytes: a `.pptx` doesn't
/// store them. Headers only, so opening never decodes a whole audio file.
fn probe_clips(p: &mut Presentation) {
    fn rec(shapes: &mut [Shape], media: &[MediaItem], probed: &mut HashMap<MediaId, Option<MediaInfo>>, depth: usize) {
        if depth > 64 {
            return;
        }
        for s in shapes {
            if let ShapeKind::Media(m) = &mut s.kind
                && (m.duration_ms == 0 || m.width == 0 && m.height == 0)
                && let Some(info) = probed
                    .entry(m.media)
                    .or_insert_with(|| media.iter().find(|i| i.id == m.media).and_then(|i| deckcraft_media::probe_headers(&i.data).ok()))
            {
                if m.duration_ms == 0 {
                    m.duration_ms = info.duration_ms.min(u32::MAX as u64) as u32;
                }
                if m.width == 0
                    && m.height == 0
                    && let Some(v) = &info.video
                {
                    (m.width, m.height) = (v.width, v.height);
                }
            }
            if let Some(children) = s.children_mut() {
                rec(children, media, probed, depth + 1);
            }
        }
    }
    let mut probed = HashMap::new();
    // Just read, so no slide is shared yet and `make_mut` doesn't copy.
    for slide in &mut p.slides {
        rec(&mut Arc::make_mut(slide).shapes, &p.media, &mut probed, 0);
    }
}

/// Decode outline text bytes by BOM: `EF BB BF` strips the UTF-8 BOM, `FF FE` decodes UTF-16LE,
/// `FE FF` decodes UTF-16BE, and anything else keeps lossy UTF-8 decoding.
fn decode_outline_bytes(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(rest).into_owned()
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        decode_utf16(rest, u16::from_le_bytes)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        decode_utf16(rest, u16::from_be_bytes)
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

fn decode_utf16(bytes: &[u8], decode: fn([u8; 2]) -> u16) -> String {
    let (chunks, tail) = bytes.as_chunks::<2>();
    let mut out: String = char::decode_utf16(chunks.iter().copied().map(decode)).map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER)).collect();
    if !tail.is_empty() {
        out.push(char::REPLACEMENT_CHARACTER);
    }
    out
}

/// An outline file's text: RTF is read into the tab-indented outline; plain text and Markdown
/// honour UTF-8, UTF-16LE and UTF-16BE BOMs and otherwise decode as UTF-8.
pub fn outline_text(bytes: &[u8]) -> String {
    if deckcraft_format::rtf::sniff_rtf(bytes) {
        deckcraft_format::rtf::rtf_to_outline(&String::from_utf8_lossy(bytes))
    } else {
        decode_outline_bytes(bytes)
    }
}

pub fn add_opened(s: &mut Session, name: &str, path: Option<String>, p: Presentation) -> usize {
    let title = std::path::Path::new(name).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| name.to_string());
    crate::fonts::install_embedded_fonts(&p);
    let missing_fonts = crate::fonts::missing_fonts(&p);
    let mut st = DocState::new(p, path, title);
    st.missing_fonts = missing_fonts;
    s.add_document(st)
}

/// A presentation read from disk, not yet added to a session: [`read_presentation_file`] needs no
/// session, so a host can run it on a background thread, hand the result to
/// [`Session::stage_loaded`] and add it with `file.adopt`.
#[derive(Debug)]
pub struct LoadedFile {
    pub path: String,
    pub doc: Presentation,
    /// A native or PPTX file (saving goes back to it); an outline import has no file to save to.
    pub native: bool,
    /// What the file had lost or damaged.
    pub damaged: Damage,
    /// Read with a password: saving the copy encrypts it with the same password.
    pub encrypted: bool,
    /// The password the file was read with, kept for Save.
    pub password: Option<crate::DocPassword>,
}

/// Read and parse the presentation at `path`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_presentation_file(path: &str) -> Result<LoadedFile> {
    read_presentation_file_with_password(path, None)
}

/// Read and parse the presentation at `path`, decrypting it with `password` when it is protected.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_presentation_file_with_password(path: &str, password: Option<&str>) -> Result<LoadedFile> {
    let bytes = crate::io::read_file(path).map_err(EngineError::Other)?;
    loaded_file_with_password(path, &bytes, password)
}

/// Read presentation bytes already in memory, decrypting with `password`. `native` is false: the
/// copy has no file to save back to (as `file.openBytes` opens it).
pub fn read_presentation_bytes_with_password(name: &str, bytes: &[u8], password: Option<&str>) -> Result<LoadedFile> {
    let encrypted = is_protected(bytes, password);
    let (doc, damaged) = open_checked_with_password(name, bytes, password)?;
    Ok(LoadedFile { path: name.to_string(), doc, native: false, damaged, encrypted, password: kept_password(encrypted, password) })
}

/// The password a protected file was read with, which Save keeps encrypting with.
fn kept_password(encrypted: bool, password: Option<&str>) -> Option<crate::DocPassword> {
    password.filter(|p| encrypted && !p.is_empty()).map(|p| crate::DocPassword(p.to_string()))
}

/// Was this file opened through a password: an encrypted package, or a `.ppt` opened with one (a
/// `.ppt` read without a password that succeeds was not protected).
fn is_protected(bytes: &[u8], password: Option<&str>) -> bool {
    deckcraft_pptx::is_encrypted(bytes) || (password.is_some() && deckcraft_ppt::sniff(bytes))
}

/// Parse `bytes` as the presentation file `path`, as [`read_presentation_file`] does after
/// reading it. The web host bridge uses it for a file its page sent, which then saves back to
/// that name like a file opened on the desktop.
pub fn loaded_file(path: &str, bytes: &[u8]) -> Result<LoadedFile> {
    loaded_file_with_password(path, bytes, None)
}

/// [`loaded_file`], decrypting a password-protected file with `password`.
pub fn loaded_file_with_password(path: &str, bytes: &[u8], password: Option<&str>) -> Result<LoadedFile> {
    let encrypted = is_protected(bytes, password);
    let (doc, damaged) = open_checked_with_password(path, bytes, password)?;
    let native = deckcraft_format::sniff(bytes) || deckcraft_pptx::sniff(bytes) || encrypted;
    Ok(LoadedFile { path: path.to_string(), doc, native, damaged, encrypted, password: kept_password(encrypted, password) })
}

/// Add a loaded presentation as the active document: the shared end of `file.open` and
/// `file.adopt`. A damaged file, or one whose extension Save would not write as a presentation
/// (`.ppt`, `.zip`, none …), opens untitled, so Save can't overwrite the original.
fn adopt_loaded(s: &mut Session, f: LoadedFile) -> Result<Value> {
    let LoadedFile { path, doc, native, damaged, encrypted, password } = f;
    // A file read with a password has no path to save back to: Save asks for a new name, so the
    // protected original is never overwritten, and encrypts the copy with the same password.
    let keep_path = native && damaged.is_empty() && !encrypted && saves_in_place(&path);
    let i = add_opened(s, &path, keep_path.then(|| path.clone()), doc);
    s.doc_mut()?.password = password;
    report_damage(s, &damaged)?;
    let st = s.doc()?;
    Ok(json!({
        "document": i, "slides": st.doc.slides.len(), "missingFonts": st.missing_fonts,
        "encrypted": encrypted, "damagedMedia": damaged.media, "lostSlides": damaged.slides, "importWarnings": damaged.warnings,
    }))
}

#[cfg(not(target_arch = "wasm32"))]
fn open(s: &mut Session, p: &Value) -> Result<Value> {
    let path = str_param(p, "path").ok_or_else(|| bad("file.open", "missing `path`"))?;
    match read_presentation_file_with_password(path, str_param(p, "password")) {
        Ok(f) => adopt_loaded(s, f),
        Err(EngineError::PasswordRequired(name)) => password_prompt(s, &name, json!({"name": name, "path": path})),
        Err(e) => Err(e),
    }
}

/// `file.adopt {path, token?, data?}`: add the presentation a host read in the background and staged
/// with [`Session::stage_loaded`]. Without that staged file (a replayed journal, a stale token) it
/// reads `data` when the host opened bytes, else `path` like `file.open`, so the journal entry stays
/// replayable.
fn adopt(s: &mut Session, p: &Value) -> Result<Value> {
    let path = str_param(p, "path").ok_or_else(|| bad("file.adopt", "missing `path`"))?;
    let staged = p.get("token").and_then(Value::as_u64).and_then(|t| s.take_loaded(t)).filter(|f| f.path == path);
    match staged {
        Some(f) => adopt_loaded(s, f),
        None => match str_param(p, "data").and_then(base64_decode) {
            Some(data) => adopt_loaded(s, read_presentation_bytes_with_password(path, &data, None)?),
            #[cfg(not(target_arch = "wasm32"))]
            None => adopt_loaded(s, read_presentation_file(path)?),
            #[cfg(target_arch = "wasm32")]
            None => Err(bad("file.adopt", format!("{path} was not loaded"))),
        },
    }
}
#[cfg(target_arch = "wasm32")]
fn open(_s: &mut Session, _p: &Value) -> Result<Value> {
    Err(EngineError::Other("use file.openBytes in the browser".into()))
}

fn open_bytes(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").unwrap_or("Presentation");
    let raw = str_param(p, "data");
    let data = raw.and_then(base64_decode).ok_or_else(|| bad("file.openBytes", "missing or invalid base64 `data`"))?;
    let password = str_param(p, "password");
    let (doc, damaged) = match open_checked_with_password(name, &data, password) {
        Ok(r) => r,
        Err(EngineError::PasswordRequired(n)) => return password_prompt(s, &n, json!({"name": n, "data": raw.unwrap_or_default()})),
        Err(e) => return Err(e),
    };
    let encrypted = is_protected(&data, password);
    let i = add_opened(s, name, None, doc);
    s.doc_mut()?.password = kept_password(encrypted, password);
    report_damage(s, &damaged)?;
    Ok(json!({
        "document": i, "encrypted": encrypted, "missingFonts": s.doc()?.missing_fonts, "damagedMedia": damaged.media,
        "lostSlides": damaged.slides, "importWarnings": damaged.warnings,
    }))
}

/// Tell the user which pictures, media and slides a damaged file lost, and mark the copy repaired.
fn report_damage(s: &mut Session, damaged: &Damage) -> Result<()> {
    if damaged.is_empty() {
        return Ok(());
    }
    let st = s.doc_mut()?;
    st.title = format!("{} (Repaired)", st.title);
    let mut text = String::new();
    let n = damaged.media.len();
    if n > 0 {
        text = format!(
            "{n} picture{} or media file{} in this presentation couldn't be read and {} empty. ",
            if n == 1 { "" } else { "s" },
            if n == 1 { "" } else { "s" },
            if n == 1 { "is" } else { "are" },
        );
    }
    let n = damaged.slides.len();
    if n > 0 {
        text.push_str(&format!(
            "{n} slide{} in this file couldn't be read and {} left out. ",
            if n == 1 { "" } else { "s" },
            if n == 1 { "was" } else { "were" },
        ));
    }
    for w in &damaged.warnings {
        text.push_str(w);
        text.push_str(". ");
    }
    text.push_str("It was opened as a repaired copy; save it under a new name to keep the original file.");
    s.ui_requests.push(crate::UiRequest::Message { text });
    Ok(())
}

/// Encode the presentation in `format` (`deckcraft`, `pptx`, `potx`, `ppsx`, `pptm`, `potm`, `ppsm`, `outline`, `txt`, `pdf`, `gif`, `picture-presentation`).
pub fn save_bytes(doc: &Presentation, format: &str) -> Result<Vec<u8>> {
    match format {
        f @ ("pptx" | "potx" | "ppsx" | "pptm" | "potm" | "ppsm") => {
            // Live zooms save a picture of their target slide as it is now, for readers that
            // show the fallback picture.
            let fresh = super::zoom::refresh_pictures(doc);
            let doc = fresh.as_ref().unwrap_or(doc);
            deckcraft_pptx::export_with_thumbnail(doc, f, crate::thumbnail::jpeg(doc)).map_err(|e| EngineError::Other(e.to_string()))
        }
        "outline" => Ok(deckcraft_format::slides_to_outline(doc).into_bytes()),
        "txt" => Ok(outline_txt_bytes(&deckcraft_format::slides_to_outline(doc))),
        "rtf" => Ok(deckcraft_format::rtf::slides_to_rtf(doc).into_bytes()),
        "odp" => odp_bytes(doc),
        "pdf" => deckcraft_pdf::export(doc, &Default::default()).map_err(|e| EngineError::Other(e.to_string())),
        "gif" => gif_bytes(doc, &Value::Null),
        "picture-presentation" => crate::picture_presentation::encode(doc, crate::picture_presentation::DEFAULT_SCALE),
        "png" | "jpeg" | "jpg" | "tiff" | "tif" | "bmp" => {
            Err(EngineError::Other("saving a presentation as a single image isn't supported; use file.export".into()))
        }
        "deckcraft" => deckcraft_format::save(doc).map_err(|e| EngineError::Other(e.to_string())),
        _ => Err(EngineError::Other(format!("unknown save format `{format}`"))),
    }
}

/// OpenDocument presentation bytes for `doc`: table cells take their table style's look and
/// charts (and objects we only keep) are drawn as pictures by the renderer.
fn odp_bytes(doc: &Presentation) -> Result<Vec<u8>> {
    use deckcraft_model::resolve::{self, Ctx};
    let look = |p: &Presentation, sl: &deckcraft_model::Slide, t: &deckcraft_model::table::Table, r: usize, c: usize| {
        let ctx = Ctx::for_slide(p, sl)?;
        let l = deckcraft_render::table_cell_look(&ctx, t, r, c);
        let side = |k: usize| l.sides.get(k).copied().flatten().or(l.border);
        Some(deckcraft_pptx::odp_write::CellLook { fill: l.fill, text: l.text, bold: l.bold, borders: [side(0), side(1), side(2), side(3)] })
    };
    let picture = |p: &Presentation, sl: &deckcraft_model::Slide, sh: &deckcraft_model::Shape| {
        let mut one = sl.clone();
        let mut s = sh.clone();
        s.xfrm = Some(Ctx::for_slide(p, sl).map(|c| resolve::xfrm(&c, sh)).unwrap_or_default());
        one.shapes = vec![s];
        deckcraft_render::render_shape_tight(p, &one, sh.id, 2.0).map(|img| img.to_png())
    };
    let hooks = deckcraft_pptx::odp_write::Hooks { cell_look: Some(&look), picture: Some(&picture) };
    deckcraft_pptx::odp_write::export_odp_with(doc, hooks).map_err(|e| EngineError::Other(e.to_string()))
}

/// The `.txt` outline bytes: CRLF for the reference app, without doubling a CR that is
/// already in the text. A lone CR is an in-paragraph character, not a line break, so it becomes
/// a space (as `slides_to_outline` does for a vertical tab): writing it as CRLF would split the
/// paragraph into an unindented line on re-import. `TextBody::from_text` normalizes CR and CRLF
/// (`text.rs:739`), but imported text can still carry one, so normalize before adding CRLF.
/// Crate-visible so the regression test can feed it a CRLF string directly.
pub(crate) fn outline_txt_bytes(text: &str) -> Vec<u8> {
    text.replace("\r\n", "\n").replace('\r', " ").replace('\n', "\r\n").into_bytes()
}

/// Paper sizes for notes and handouts, for the UI's Print page.
pub use deckcraft_pdf::{PAPERS, paper_size};

/// PDF options from command params: `{layout: slides|notes|handouts, perPage, vector, dpi, slides,
/// includeHidden, textLayer, frame, tagged, paper: letter|a4|legal|a3, orientation: portrait|landscape}` for a presentation of `count` slides. `slides` is a list of
/// 0-based indices or a range as typed in PowerPoint's Print page (`"1-3, 5"`, 1-based).
pub fn pdf_options(p: &Value, count: usize) -> Result<deckcraft_pdf::PdfOptions> {
    let mut o = deckcraft_pdf::PdfOptions { layout: deckcraft_pdf::PageLayout::Slides, ..Default::default() };
    o.layout = match str_param(p, "layout").unwrap_or("slides") {
        "notes" => deckcraft_pdf::PageLayout::Notes,
        "handouts" => {
            let per_page = opt_usize_param(p, "perPage", "file.export")?.unwrap_or(6);
            if ![1, 2, 3, 4, 6, 9].contains(&per_page) {
                return Err(bad("file.export", format!("perPage {per_page} isn't one of 1, 2, 3, 4, 6, 9")));
            }
            deckcraft_pdf::PageLayout::Handouts { per_page: per_page as u8 }
        }
        _ => deckcraft_pdf::PageLayout::Slides,
    };
    o.vector = bool_or(p, "vector", true);
    o.dpi = f64_or(p, "dpi", o.dpi).clamp(36.0, 600.0);
    o.slides = match p.get("slides") {
        Some(Value::Array(a)) => Some(a.iter().filter_map(|v| v.as_u64().map(|x| x as usize)).filter(|i| *i < count).collect()),
        Some(Value::String(text)) if !text.trim().is_empty() => Some(parse_slide_range(text, count)?),
        _ => None,
    };
    o.include_hidden = bool_or(p, "includeHidden", false);
    o.text_layer = bool_or(p, "textLayer", true);
    o.frame_slides = bool_or(p, "frame", true);
    o.tagged = bool_or(p, "tagged", true);
    let landscape = match str_param(p, "orientation").unwrap_or("portrait") {
        "portrait" => false,
        "landscape" => true,
        other => return Err(bad("file.export", format!("orientation “{other}” isn't portrait or landscape"))),
    };
    let paper = str_param(p, "paper").unwrap_or("letter");
    o.paper = deckcraft_pdf::paper_size(paper, landscape).ok_or_else(|| {
        let ids: Vec<&str> = deckcraft_pdf::PAPERS.iter().map(|p| p.0).collect();
        bad("file.export", format!("paper “{paper}” isn't one of {}", ids.join(", ")))
    })?;
    Ok(o)
}

/// A slide range as typed in the Print page's Slides box (`"1-3, 5"`; 1-based, either separator
/// `,` or `;`, ranges either way round) → 0-based indices in order, without repeats. Numbers past
/// the last slide or a range that isn't numbers is an error, as in PowerPoint.
pub fn parse_slide_range(text: &str, count: usize) -> Result<Vec<usize>> {
    let invalid = || bad("file.export", format!("“{text}” isn't a valid slide range: use numbers and ranges such as 1-3, 5"));
    let mut out: Vec<usize> = vec![];
    let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
    for part in text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), b.trim()),
            None => (part, part),
        };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
        if !digits(a) || !digits(b) {
            return Err(invalid());
        }
        let (a, b) = (a.parse::<usize>().map_err(|_| invalid())?, b.parse::<usize>().map_err(|_| invalid())?);
        let (lo, hi) = (a.min(b), a.max(b));
        if lo == 0 || hi > count {
            return Err(bad("file.export", format!("the presentation has {count} slides; “{part}” is outside them")));
        }
        for i in lo - 1..hi {
            if seen.insert(i) {
                out.push(i);
            }
        }
    }
    if out.is_empty() {
        return Err(invalid());
    }
    Ok(out)
}

/// PDF bytes for `doc` with [`pdf_options`] from `p`.
pub fn pdf_bytes(doc: &Presentation, p: &Value) -> Result<Vec<u8>> {
    deckcraft_pdf::export(doc, &pdf_options(p, doc.slides.len())?).map_err(|e| EngineError::Other(e.to_string()))
}

/// The output extensions [`format_for_path`] maps to a writer of that format.
pub const WRITABLE_EXTENSIONS: &[&str] = &[
    "deckcraft",
    "pptx",
    "potx",
    "ppsx",
    "pptm",
    "potm",
    "ppsm",
    "odp",
    "pdf",
    "png",
    "jpg",
    "jpeg",
    "tif",
    "tiff",
    "bmp",
    "gif",
    "txt",
    "md",
    "rtf",
];

/// The format a file named `path` is written in, or `None` when its extension names no format
/// DeckCraft writes (`.svg`, no extension …): [`format_for_path`] would save
/// those as native `.deckcraft` bytes under the wrong name.
pub fn writable_format_for_path(path: &str) -> Option<&'static str> {
    let ext = std::path::Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    WRITABLE_EXTENSIONS.contains(&ext.as_str()).then(|| format_for_path(path))
}

/// Whether Save writes a presentation file named `path` back in its own format (`.pptx`,
/// `.odp`, `.deckcraft` …). Open keeps a file's path only then, so a misnamed file (Open XML
/// called `.ppt`, `.zip` or with no extension) can't be overwritten with another format.
pub fn saves_in_place(path: &str) -> bool {
    std::path::Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(e.to_ascii_lowercase().as_str(), "deckcraft" | "slidecraft" | "pptx" | "potx" | "ppsx" | "pptm" | "potm" | "ppsm" | "odp")
    })
}

/// The format a save path names, or an error listing the file types DeckCraft writes.
fn writable_format(path: &str) -> Result<&'static str> {
    writable_format_for_path(path).ok_or_else(|| {
        EngineError::Other(format!(
            "{path}: DeckCraft cannot save this file type; save as .pptx, .potx, .ppsx, .pptm, .potm, .ppsm, .odp, .deckcraft, .pdf, .png, .jpg/.jpeg, .tif/.tiff, .bmp, .gif, .txt, .md or .rtf"
        ))
    })
}

/// Whether an explicit save format names the same writer as the path. `txt`/`outline` are the
/// same writer only for a `.txt` or `.md` path, and `jpg`/`jpeg` and `tif`/`tiff` are aliases;
/// every other mismatch would write bytes that lie about the file type.
fn same_save_format(path: &str, path_format: &str, format: &str) -> bool {
    if format == path_format {
        return true;
    }
    let lower = path.to_ascii_lowercase();
    ((lower.ends_with(".txt") || lower.ends_with(".md")) && matches!((path_format, format), ("outline", "txt") | ("txt", "outline")))
        || matches!((path_format, format), ("jpeg", "jpg") | ("jpg", "jpeg") | ("tiff", "tif") | ("tif", "tiff") | ("pptx", "picture-presentation"))
}

/// `.txt` needs CRLF for the reference app's outline importer; every other outline target
/// keeps LF.
fn outline_format<'a>(path: &str, format: &'a str) -> &'a str {
    if format == "outline" && path.to_ascii_lowercase().ends_with(".txt") { "txt" } else { format }
}

/// Animated GIF bytes for `doc` with the options in `p` (see [`crate::gif_export::GifOptions::from_params`]).
pub fn gif_bytes(doc: &Presentation, p: &Value) -> Result<Vec<u8>> {
    Ok(crate::gif_export::encode(doc, &crate::gif_export::GifOptions::from_params(p)?)?.bytes)
}

pub fn format_for_path(path: &str) -> &'static str {
    let l = path.to_ascii_lowercase();
    if l.ends_with(".pptx") {
        "pptx"
    } else if l.ends_with(".potx") {
        "potx"
    } else if l.ends_with(".ppsx") {
        "ppsx"
    } else if l.ends_with(".pptm") {
        "pptm"
    } else if l.ends_with(".potm") {
        "potm"
    } else if l.ends_with(".ppsm") {
        "ppsm"
    } else if l.ends_with(".odp") {
        "odp"
    } else if l.ends_with(".png") {
        "png"
    } else if l.ends_with(".jpg") || l.ends_with(".jpeg") {
        "jpeg"
    } else if l.ends_with(".tif") || l.ends_with(".tiff") {
        "tiff"
    } else if l.ends_with(".bmp") {
        "bmp"
    } else if l.ends_with(".pdf") {
        "pdf"
    } else if l.ends_with(".gif") {
        "gif"
    } else if l.ends_with(".txt") {
        "txt"
    } else if l.ends_with(".md") {
        "outline"
    } else if l.ends_with(".rtf") {
        "rtf"
    } else {
        "deckcraft"
    }
}

/// The active presentation is saved as it is now: no unsaved changes, and `path` (when given)
/// becomes its file. `file.save` calls it after writing; the web host bridge calls it once the
/// page has the bytes.
pub fn mark_saved(s: &mut Session, path: Option<String>) -> Result<()> {
    let st = s.doc()?;
    let (uid, snapshot) = (st.uid, st.doc.clone());
    mark_saved_snapshot(s, uid, snapshot, path)
}

fn write_file(path: &str, bytes: &[u8]) -> Result<()> {
    crate::io::write_file(path, bytes).map_err(EngineError::Other)
}

fn save(s: &mut Session, p: &Value) -> Result<Value> {
    let explicit = str_param(p, "path").map(String::from);
    let path = explicit.clone().or_else(|| s.active().and_then(|d| d.path.clone()));
    let Some(path) = path else {
        s.ui_requests.push(crate::UiRequest::PickFile { purpose: "saveAs".into() });
        return Ok(json!({"needsPath": true}));
    };
    let path_format = match writable_format(&path) {
        Ok(f) => f,
        Err(e) if explicit.is_some() => return Err(e),
        Err(_) => {
            // Ctrl+S on a presentation opened from a file we can't write (`.ppt`…): ask for a new
            // name and keep the original.
            let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
            let why = format!("{name} is in a format Broadside can't write; save a .pptx or .deckcraft copy instead");
            s.ui_requests.push(crate::UiRequest::Message { text: why.clone() });
            s.ui_requests.push(crate::UiRequest::PickFile { purpose: "saveAs".into() });
            return Ok(json!({"needsPath": true, "reason": why}));
        }
    };
    let format = str_param(p, "format").unwrap_or(path_format);
    if !same_save_format(&path, path_format, format) {
        return Err(EngineError::Other(format!(
            "{path}: format `{format}` does not match the file type; save as {path_format} or choose a matching extension"
        )));
    }
    let format = outline_format(&path, format);
    let password = save_password(s, p)?;
    let bytes = save_bytes_with_password(&s.doc()?.doc, format, password.as_ref())?;
    write_file(&path, &bytes)?;
    let encrypted = password.is_some() && is_pptx_family(format);
    if p.get("password").is_some() {
        s.doc_mut()?.password = password;
    }
    mark_saved(s, Some(path.clone()))?;
    Ok(json!({"path": path, "bytes": bytes.len(), "encrypted": encrypted}))
}

/// The password a save uses: the `password` parameter when given (`""` for none), else the
/// document's own.
fn save_password(s: &Session, p: &Value) -> Result<Option<crate::DocPassword>> {
    Ok(match p.get("password") {
        Some(v) => v.as_str().filter(|t| !t.is_empty()).map(|t| crate::DocPassword(t.to_string())),
        None => s.doc()?.password.clone(),
    })
}

fn is_pptx_family(format: &str) -> bool {
    matches!(format, "pptx" | "potx" | "ppsx" | "pptm" | "potm" | "ppsm" | "picture-presentation")
}

/// [`save_bytes`], encrypted with `password` when there is one (see [`protect`]): what Save writes
/// for a document with that password.
pub fn save_bytes_with_password(doc: &Presentation, format: &str, password: Option<&crate::DocPassword>) -> Result<Vec<u8>> {
    protect(save_bytes(doc, format)?, format, password)
}

/// `bytes` in `format`, encrypted with `password` when there is one: Open XML packages become an
/// agile-encrypted file. The other presentation formats have no encryption DeckCraft writes, so
/// they are refused rather than saved unprotected; exports (PDF, pictures, outlines) are written as is.
fn protect(bytes: Vec<u8>, format: &str, password: Option<&crate::DocPassword>) -> Result<Vec<u8>> {
    let Some(password) = password else { return Ok(bytes) };
    if is_pptx_family(format) {
        return deckcraft_pptx::crypt::encrypt(&bytes, &password.0).map_err(|e| EngineError::Other(e.to_string()));
    }
    if matches!(format, "deckcraft" | "odp") {
        return Err(EngineError::Other(format!(
            "A password can only be saved in a PowerPoint file (.pptx, .potx, .ppsx, .pptm, .potm, .ppsm), not in .{format}; save as .pptx, or remove the password (File › Info › Encrypt with Password, left empty) first"
        )));
    }
    Ok(bytes)
}

/// `file.encryptWithPassword {password?, confirm?}`: set (or with `""` remove) the password Save
/// encrypts with. Without `password` the app shows its Encrypt with Password dialog.
fn encrypt_with_password(s: &mut Session, p: &Value) -> Result<Value> {
    let Some(password) = p.get("password") else {
        let encrypted = s.doc()?.password.is_some();
        s.ui_requests.push(crate::UiRequest::Dialog { id: "encryptPassword".into(), params: json!({"encrypted": encrypted}) });
        return Ok(json!({"needsPassword": true}));
    };
    let password = password.as_str().ok_or_else(|| bad("file.encryptWithPassword", "`password` must be a string"))?;
    if let Some(confirm) = p.get("confirm")
        && confirm.as_str() != Some(password)
    {
        return Err(EngineError::Other("The passwords don't match".into()));
    }
    let st = s.doc_mut()?;
    st.password = (!password.is_empty()).then(|| crate::DocPassword(password.to_string()));
    Ok(json!({"encrypted": st.password.is_some()}))
}

fn save_as(s: &mut Session, p: &Value) -> Result<Value> {
    if str_param(p, "path").is_none() {
        s.ui_requests.push(crate::UiRequest::PickFile { purpose: "saveAs".into() });
        return Ok(json!({"needsPath": true}));
    }
    save(s, p)
}

fn save_bytes_cmd(s: &mut Session, p: &Value) -> Result<Value> {
    let format = str_param(p, "format").unwrap_or("deckcraft");
    let password = save_password(s, p)?;
    let bytes = save_bytes_with_password(&s.doc()?.doc, format, password.as_ref())?;
    Ok(json!({"data": base64_encode(&bytes), "bytes": bytes.len()}))
}

/// `scale` for rendering `doc`'s slides to an image: within 0.01–16, and small enough that the
/// slide fits the renderer's largest picture ([`deckcraft_render::MAX_SIDE`]). Past that the
/// renderer clips, so a 4× export of a 4032 pt slide came out cropped to its first 16,000 pixels.
pub fn image_scale(doc: &Presentation, scale: f64) -> f64 {
    let scale = if scale.is_finite() { scale.clamp(0.01, 16.0) } else { 1.0 };
    let longest = doc.slide_size.width.max(doc.slide_size.height).max(1.0);
    scale.min(f64::from(deckcraft_render::MAX_SIDE) / longest)
}

/// Render slide `index` (current when absent) to PNG bytes.
pub fn render_png(doc: &Presentation, index: usize, scale: f64, edit: bool) -> (Vec<u8>, u32, u32) {
    render_png_with(doc, index, scale, edit, false)
}

/// [`render_png`]; `transparent` leaves the slide background out (#784).
pub fn render_png_with(doc: &Presentation, index: usize, scale: f64, edit: bool, transparent: bool) -> (Vec<u8>, u32, u32) {
    let scale = image_scale(doc, scale);
    let opts = deckcraft_render::RenderOpts { scale, edit, transparent_background: transparent, ..Default::default() };
    let img = deckcraft_render::render_slide(doc, index, &opts);
    (img.to_png_at(deckcraft_render::dpi_for_scale(scale)), img.width, img.height)
}

fn finite_scale(scale: f64) -> f64 {
    if scale.is_finite() { scale.clamp(0.01, 16.0) } else { 1.0 }
}

fn picture_bytes(img: &deckcraft_render::Image, format: &str, scale: f64) -> Vec<u8> {
    let dpi = deckcraft_render::dpi_for_scale(scale);
    match format {
        "png" => img.to_png_at(dpi),
        "tiff" | "tif" => img.to_tiff(),
        "bmp" => img.to_bmp(),
        _ => img.to_jpeg_at(92, Some(dpi)),
    }
}

/// The right-click menu's Save as Picture… (#1073): the shapes, not the slide, as one picture.
fn save_as_picture(s: &mut Session, p: &Value) -> Result<Value> {
    let path = str_param(p, "path").ok_or_else(|| bad(SAVE_AS_PICTURE, "missing `path`"))?.to_string();
    let format = match str_param(p, "format") {
        Some(f) => f.to_ascii_lowercase(),
        None => picture_format_for_path(&path).ok_or_else(|| bad(SAVE_AS_PICTURE, PICTURE_TYPES))?.to_string(),
    };
    let ids = targets(s, p)?;
    let (bytes, width, height) = shapes_picture(s.doc()?, &ids, &format, finite_scale(f64_or(p, "scale", 2.0)))?;
    write_file(&path, &bytes)?;
    Ok(json!({"path": path, "bytes": bytes.len(), "width": width, "height": height}))
}

const SAVE_AS_PICTURE: &str = "shape.saveAsPicture";
/// Why Save as Picture refused a file name: the types it writes.
pub const PICTURE_TYPES: &str = "Save as Picture writes PNG, JPEG, GIF, TIFF or BMP: end the file name with .png, .jpg, .gif, .tif or .bmp";

/// The picture type Save as Picture writes for a file name, by its extension.
pub fn picture_format_for_path(path: &str) -> Option<&'static str> {
    let ext = std::path::Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "png" => "png",
        "jpg" | "jpeg" | "jpe" | "jfif" => "jpeg",
        "gif" => "gif",
        "tif" | "tiff" => "tiff",
        "bmp" | "dib" => "bmp",
        _ => return None,
    })
}

/// Every shape id of `shapes`, groups before their children, back to front.
fn paint_order(shapes: &[deckcraft_model::Shape]) -> Vec<deckcraft_model::ShapeId> {
    fn walk(shapes: &[deckcraft_model::Shape], depth: usize, out: &mut Vec<deckcraft_model::ShapeId>) {
        if depth > 64 {
            return;
        }
        for s in shapes {
            out.push(s.id);
            walk(s.children(), depth + 1, out);
        }
    }
    let mut out = vec![];
    walk(shapes, 0, &mut out);
    out
}

/// Whether a group holding `id`, at any depth, is among `ids`.
fn has_ancestor_in(
    shapes: &[deckcraft_model::Shape],
    id: deckcraft_model::ShapeId,
    ids: &std::collections::HashSet<deckcraft_model::ShapeId>,
) -> bool {
    let mut parent = deckcraft_model::parent_of(shapes, id).flatten();
    while let Some(g) = parent {
        if ids.contains(&g) {
            return true;
        }
        parent = deckcraft_model::parent_of(shapes, g).flatten();
    }
    false
}

/// Shape `id` of the page being edited with its box in page space: a shape inside groups gets
/// the box their transforms give it. `None` when the page has no such shape.
fn on_the_page(st: &DocState, id: deckcraft_model::ShapeId) -> Option<deckcraft_model::Shape> {
    let shapes = st.shapes();
    let mut shape = deckcraft_model::find_shape(shapes, id)?.clone();
    let mut parent = deckcraft_model::parent_of(shapes, id)?;
    // parent_of stops at 64 levels, so this walk does too.
    while let Some(g) = parent {
        let group = deckcraft_model::find_shape(shapes, g)?;
        if let (deckcraft_model::ShapeKind::Group { child, .. }, Some(gx), Some(x)) = (&group.kind, group.xfrm, shape.xfrm) {
            shape.xfrm = Some(super::arrange::child_to_parent(&gx, child, &x));
        }
        parent = deckcraft_model::parent_of(shapes, g)?;
    }
    Some(shape)
}

/// The shapes `ids` of the page being edited drawn as one picture file in `format`, with its
/// width and height in pixels. Shared by Save as Picture and the web app's download.
pub fn shapes_picture(st: &DocState, ids: &[deckcraft_model::ShapeId], format: &str, scale: f64) -> Result<(Vec<u8>, u32, u32)> {
    if ids.is_empty() {
        return Err(bad(SAVE_AS_PICTURE, NOTHING_SELECTED));
    }
    if !matches!(format, "png" | "jpeg" | "jpg" | "gif" | "tiff" | "tif" | "bmp") {
        return Err(bad(SAVE_AS_PICTURE, format!("{PICTURE_TYPES}, not “{format}”")));
    }
    let shapes = st.shapes();
    // Back to front as the page stacks them, whatever order they were picked in, and a shape
    // whose group is picked too only once, with the group.
    let order: std::collections::HashMap<deckcraft_model::ShapeId, usize> =
        paint_order(shapes).into_iter().enumerate().map(|(i, id)| (id, i)).collect();
    if let Some(id) = ids.iter().find(|id| !order.contains_key(id)) {
        return Err(bad(SAVE_AS_PICTURE, format!("unknown shape id {}", id.0)));
    }
    let picked: std::collections::HashSet<deckcraft_model::ShapeId> = ids.iter().copied().collect();
    let mut ids: Vec<deckcraft_model::ShapeId> = ids.iter().copied().filter(|id| !has_ancestor_in(shapes, *id, &picked)).collect();
    ids.sort_by_key(|id| order.get(id).copied());
    ids.dedup();
    // The shapes are drawn on a copy of the current slide (a master or layout is not a slide),
    // each lifted out of its groups to where the slide shows it, as Ungroup would place it.
    let mut page = st.current_slide().cloned().unwrap_or_default();
    page.shapes = ids.iter().filter_map(|id| on_the_page(st, *id)).collect();
    let (img, drawn) =
        deckcraft_render::render_shapes_scaled(&st.doc, &page, &ids, scale).ok_or_else(|| bad(SAVE_AS_PICTURE, "the shapes could not be drawn"))?;
    let (w, h) = (img.width, img.height);
    let dpi = deckcraft_render::dpi_for_scale(drawn);
    // JPEG and BMP have no transparency and GIF only an on/off one: the shapes go on white, as
    // in File › Export, rather than on the black a dropped alpha channel leaves.
    let on_white = || deckcraft_render::Image { width: w, height: h, pixels: crate::gif_export::on_white(&img, w, h) };
    let encode_err = |e: image::ImageError| EngineError::Other(format!("the picture could not be written: {e}"));
    let bytes = match format {
        "png" => img.to_png_at(dpi),
        "jpeg" | "jpg" => on_white().to_jpeg_at(92, Some(dpi)),
        "gif" => {
            let mut buf = Vec::new();
            let mut enc = image::codecs::gif::GifEncoder::new_with_speed(&mut buf, crate::gif_export::QUANTIZER_SPEED);
            enc.encode(&on_white().pixels, w, h, image::ExtendedColorType::Rgba8).map_err(encode_err)?;
            drop(enc);
            buf
        }
        "bmp" => {
            let rgb: Vec<u8> = on_white().pixels.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
            let mut buf = Vec::new();
            image::codecs::bmp::BmpEncoder::new(&mut buf).encode(&rgb, w, h, image::ExtendedColorType::Rgb8).map_err(encode_err)?;
            buf
        }
        _ => {
            let mut buf = std::io::Cursor::new(Vec::new());
            image::ImageEncoder::write_image(
                image::codecs::tiff::TiffEncoder::new(&mut buf),
                &img.to_straight(),
                w,
                h,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(encode_err)?;
            buf.into_inner()
        }
    };
    if bytes.is_empty() {
        return Err(bad(SAVE_AS_PICTURE, "the picture could not be written"));
    }
    Ok((bytes, w, h))
}

fn render(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let i = opt_usize_param(p, "slide", "file.render")?.unwrap_or(st.selection.slide);
    if i >= st.doc.slides.len() {
        return Err(bad("file.render", format!("no slide {i}")));
    }
    let (png, w, h) = render_png_with(&st.doc, i, f64_or(p, "scale", 1.0), bool_or(p, "edit", false), bool_or(p, "transparentBackground", false));
    Ok(json!({"png": base64_encode(&png), "width": w, "height": h}))
}

/// The colour the slide is drawn with at one point: what the Eyedropper takes.
fn color_at(s: &mut Session, p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let i = opt_usize_param(p, "slide", "slide.colorAt")?.unwrap_or(st.selection.slide);
    if i >= st.doc.slides.len() {
        return Err(bad("slide.colorAt", format!("no slide {i}")));
    }
    let coord = |key: &str| {
        p.get(key)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .ok_or_else(|| bad("slide.colorAt", format!("`{key}` (a number, in slide units) is required")))
    };
    let (x, y) = (coord("x")?, coord("y")?);
    let scale = f64_or(p, "scale", 2.0).clamp(0.01, 16.0);
    let img = deckcraft_render::render_slide(&st.doc, i, &deckcraft_render::RenderOpts { scale, ..Default::default() });
    let (px, py) = (x * scale, y * scale);
    let inside = px >= 0.0 && py >= 0.0 && px < f64::from(img.width) && py < f64::from(img.height);
    let [r, g, b, a] =
        img.straight_at(px as u32, py as u32).filter(|_| inside).ok_or_else(|| bad("slide.colorAt", "the point is outside the slide"))?;
    Ok(json!({"color": format!("{r:02X}{g:02X}{b:02X}"), "alpha": a, "x": x, "y": y}))
}

fn export(s: &mut Session, p: &Value) -> Result<Value> {
    let path = str_param(p, "path").ok_or_else(|| bad("file.export", "missing `path`"))?.to_string();
    let format = match str_param(p, "format") {
        Some(f) => {
            // A name whose extension DeckCraft writes must get that writer's bytes, so an explicit
            // format can't replace a `.pptm` with another file type. Other names keep the format.
            if let Some(path_format) = writable_format_for_path(&path)
                && !same_save_format(&path, path_format, f)
            {
                let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
                let ext = std::path::Path::new(&path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                return Err(bad(
                    "file.export",
                    format!("{name} is a {ext} file name; format `{f}` does not match it (use a matching name or format {path_format})"),
                ));
            }
            f.to_string()
        }
        None => writable_format(&path)?.to_string(),
    };
    let format = outline_format(&path, &format).to_string();
    let st = s.doc()?;
    let scale = finite_scale(f64_or(p, "scale", 2.0));
    let transparent = bool_or(p, "transparentBackground", false);
    if transparent && format != "png" {
        return Err(bad("file.export", format!("a transparent background is for PNG export, not {format}")));
    }
    match format.as_str() {
        "png" | "jpeg" | "jpg" | "tiff" | "tif" | "bmp" => {
            let slides: Vec<usize> = match opt_usize_param(p, "slide", "file.export")? {
                Some(i) => vec![i],
                None if bool_or(p, "all", false) => (0..st.doc.slides.len()).collect(),
                None => vec![st.selection.slide],
            };
            // Every slide checked before any file is written, so a bad index leaves nothing behind.
            if let Some(i) = slides.iter().find(|i| **i >= st.doc.slides.len()) {
                return Err(bad("file.export", format!("no slide {i}")));
            }
            let scale = image_scale(&st.doc, scale);
            let mut written = vec![];
            for (k, i) in slides.iter().enumerate() {
                let img = deckcraft_render::render_slide(
                    &st.doc,
                    *i,
                    &deckcraft_render::RenderOpts { scale, transparent_background: transparent, ..Default::default() },
                );
                let bytes = picture_bytes(&img, &format, scale);
                let out = if slides.len() == 1 {
                    path.clone()
                } else {
                    let pth = std::path::Path::new(&path);
                    let stem = pth.file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "Slide".into());
                    let ext = pth.extension().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| format.clone());
                    pth.with_file_name(format!("{stem}{}.{ext}", k + 1)).to_string_lossy().to_string()
                };
                // Say which slides made it when one can't be written (disk full part-way).
                write_file(&out, &bytes)
                    .map_err(|e| if written.is_empty() { e } else { EngineError::Other(format!("{e} (slides 1–{k} were written)")) })?;
                written.push(out);
            }
            Ok(json!({"files": written}))
        }
        "pdf" => {
            let bytes = pdf_bytes(&st.doc, p)?;
            write_file(&path, &bytes)?;
            Ok(json!({"path": path, "bytes": bytes.len()}))
        }
        "gif" => {
            // `slides` may be a range, as for PDF ("1-3,5").
            let mut gp = p.clone();
            if let Some(text) = p.get("slides").and_then(Value::as_str) {
                gp["slides"] = json!(parse_slide_range(text, st.doc.slides.len())?);
            }
            let out = crate::gif_export::encode(&st.doc, &crate::gif_export::GifOptions::from_params(&gp)?)?;
            write_file(&path, &out.bytes)?;
            Ok(json!({
                "path": path,
                "bytes": out.bytes.len(),
                "frames": out.frames,
                "width": out.width,
                "height": out.height,
                "secondsPerSlide": f64::from(out.delay_cs) / 100.0,
            }))
        }
        "picture-presentation" => {
            let bytes = crate::picture_presentation::encode(&st.doc, scale)?;
            write_file(&path, &bytes)?;
            Ok(json!({"path": path, "bytes": bytes.len()}))
        }
        "pptx" | "potx" | "ppsx" | "pptm" | "potm" | "ppsm" | "odp" | "deckcraft" | "outline" | "txt" | "rtf" => {
            let bytes = save_bytes(&st.doc, &format)?;
            write_file(&path, &bytes)?;
            Ok(json!({"path": path, "bytes": bytes.len()}))
        }
        other => Err(bad("file.export", format!("unknown format `{other}`"))),
    }
}

/// File › Info: what the Info page shows about the active presentation.
fn info(s: &mut Session, _p: &Value) -> Result<Value> {
    let st = s.doc()?;
    let doc = &st.doc;
    #[cfg(not(target_arch = "wasm32"))]
    let bytes = st.path.as_deref().and_then(crate::io::file_len);
    #[cfg(target_arch = "wasm32")]
    let bytes: Option<u64> = None;
    Ok(json!({
        "title": st.title(),
        "path": st.path,
        "format": st.path.as_deref().map(format_for_path),
        "dirty": st.is_dirty(),
        "slides": doc.slides.len(),
        "hiddenSlides": doc.slides.iter().filter(|sl| sl.hidden).count(),
        "sections": doc.sections.len(),
        "encrypted": st.password.is_some(),
        "bytes": bytes,
        "properties": serde_json::to_value(&doc.props).unwrap_or_default(),
    }))
}

fn close(s: &mut Session, _p: &Value) -> Result<Value> {
    if let Some(i) = s.active_index() {
        s.close_document(i);
    }
    ok()
}

fn properties(s: &mut Session, p: &Value) -> Result<Value> {
    let fields = ["title", "subject", "author", "keywords", "comments", "category", "company"];
    if fields.iter().any(|f| p.get(*f).is_some()) {
        s.edit(|doc, _| {
            let pr = &mut doc.props;
            for f in fields {
                if let Some(v) = str_param(p, f) {
                    let slot = match f {
                        "title" => &mut pr.title,
                        "subject" => &mut pr.subject,
                        "author" => &mut pr.author,
                        "keywords" => &mut pr.keywords,
                        "comments" => &mut pr.comments,
                        "category" => &mut pr.category,
                        _ => &mut pr.company,
                    };
                    *slot = v.to_string();
                }
            }
            Ok(())
        })?;
    }
    Ok(serde_json::to_value(&s.doc()?.doc.props).unwrap_or_default())
}

fn revert(s: &mut Session, _p: &Value) -> Result<Value> {
    let st = s.doc_mut()?;
    st.doc = st.saved_doc.clone();
    st.history = crate::History { limit: st.history.limit, ..Default::default() };
    st.revision += 1;
    ok()
}

fn next_window(s: &mut Session, p: &Value) -> Result<Value> {
    let n = s.documents().len();
    if n == 0 {
        return ok();
    }
    let i = usize_param(p, "index").unwrap_or_else(|| (s.active_index().unwrap_or(0) + 1) % n);
    s.set_active(i.min(n - 1));
    ok()
}

fn recovery_dir(s: &Session) -> Result<std::path::PathBuf> {
    s.recovery_dir.clone().ok_or_else(|| EngineError::Other("no recovery folder is set".into()))
}

fn recovery_save(s: &mut Session, _p: &Value) -> Result<Value> {
    let dir = recovery_dir(s)?;
    Ok(json!({"written": crate::recovery::save(s, &dir)?}))
}

fn recovery_list(s: &mut Session, _p: &Value) -> Result<Value> {
    let dir = recovery_dir(s)?;
    Ok(Value::Array(
        crate::recovery::list(&dir)
            .into_iter()
            .map(|(uid, mut m)| {
                if let Some(o) = m.as_object_mut() {
                    o.insert("uid".into(), json!(uid));
                }
                m
            })
            .collect(),
    ))
}

fn recovery_open(s: &mut Session, _p: &Value) -> Result<Value> {
    let dir = recovery_dir(s)?;
    Ok(json!({"opened": crate::recovery::open(s, &dir)?}))
}

fn recovery_discard(s: &mut Session, p: &Value) -> Result<Value> {
    let dir = recovery_dir(s)?;
    match p.get("uid").and_then(Value::as_u64) {
        Some(uid) => crate::recovery::discard(&dir, uid),
        None => {
            for (uid, _) in crate::recovery::list(&dir) {
                crate::recovery::discard(&dir, uid);
            }
        }
    }
    ok()
}

#[cfg(test)]
#[path = "color_at_tests.rs"]
mod color_at_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "tests_save_picture.rs"]
mod save_picture_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::{parse_slide_range, write_file};

    #[test]
    fn broad_and_repeated_slide_ranges_expand_once() {
        // 200 copies of a 100,000-slide range: each index once, in order, without a scan per index.
        let text = vec!["1-100000"; 200].join(",");
        let v = parse_slide_range(&text, 100_000).unwrap();
        assert_eq!(v.len(), 100_000);
        assert!(v.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(parse_slide_range("3, 1-3, 2", 3).unwrap(), vec![2, 0, 1]);
    }

    #[test]
    fn slide_range_rejects_plus_sign() {
        assert!(parse_slide_range("+2", 3).is_err());
        assert!(parse_slide_range("+1-+3", 3).is_err());
        assert_eq!(parse_slide_range("1-3", 3).unwrap(), vec![0, 1, 2]);
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("deckcraft-write-file-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_file_does_not_touch_a_predictable_saving_sibling() {
        let dir = scratch("sibling");
        let dest = dir.join("deck.deckcraft");
        let dest_str = dest.to_str().unwrap();
        std::fs::write(&dest, b"old").unwrap();
        std::fs::write(dir.join("deck.deckcraft.saving"), b"precious").unwrap();
        write_file(dest_str, b"new").unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert_eq!(std::fs::read(dir.join("deck.deckcraft.saving")).unwrap(), b"precious");
        let names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names.len(), 2, "no temporary file may be left behind: {names:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_file_failed_rename_keeps_destination_and_cleans_up() {
        let dir = scratch("failed");
        let dest = dir.join("target");
        std::fs::create_dir(&dest).unwrap();
        assert!(write_file(dest.to_str().unwrap(), b"new").is_err());
        assert!(dest.is_dir());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Saving a presentation opened from a format we cannot write asks for a new name,
    /// and an explicit path in that format is refused to preserve the original file.
    #[test]
    fn save_never_writes_our_format_over_a_file_we_cannot_write() {
        use serde_json::json;
        let dir = scratch("pptm");
        let mut s = crate::Session::new();
        crate::sample::open_sample(&mut s).unwrap();
        for ext in ["ppt", "pps"] {
            let path = dir.join(format!("deck.{ext}"));
            std::fs::write(&path, b"ORIGINAL").unwrap();
            s.doc_mut().unwrap().path = Some(path.to_str().unwrap().to_string());
            s.ui_requests.clear();
            let v = s.execute("file.save", &json!({})).unwrap();
            assert_eq!(v["needsPath"], true, "{ext}: {v}");
            assert!(s.ui_requests.iter().any(|r| matches!(r, crate::UiRequest::PickFile { purpose } if purpose == "saveAs")), "{ext}");
            assert_eq!(std::fs::read(&path).unwrap(), b"ORIGINAL", "{ext}: the original file is untouched");
            assert!(s.execute("file.save", &json!({"path": path.to_str().unwrap()})).is_err(), "{ext}: an explicit path is refused");
            assert_eq!(std::fs::read(&path).unwrap(), b"ORIGINAL", "{ext}");
        }
        // The formats we write still save in place; an explicit format must match the extension
        // (pptx bytes under a .pptm name would lie about the file type).
        for ext in ["pptx", "deckcraft", "odp"] {
            let path = dir.join(format!("deck.{ext}"));
            let v = s.execute("file.save", &json!({"path": path.to_str().unwrap()})).unwrap();
            assert!(v["bytes"].as_u64().unwrap_or(0) > 0, "{ext}: {v}");
        }
        let odd = dir.join("deck.pptm");
        assert!(s.execute("file.save", &json!({"path": odd.to_str().unwrap(), "format": "pptm"})).is_ok());
        assert!(s.execute("file.save", &json!({"path": odd.to_str().unwrap(), "format": "pptx"})).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Reads through the common validated transport callbacks and parses the presentation.
/// Maps transport failures to the engine error type.
pub fn read_presentation_file_with<M, R>(path: &str, metadata: M, read: R) -> crate::Result<LoadedFile>
where
    M: FnOnce(&str) -> std::result::Result<(bool, u64), String>,
    R: FnOnce(&str) -> std::result::Result<Vec<u8>, String>,
{
    read_presentation_file_with_password_with(path, None, metadata, read)
}

/// [`read_presentation_file_with`], decrypting a password-protected file with `password`.
pub fn read_presentation_file_with_password_with<M, R>(path: &str, password: Option<&str>, metadata: M, read: R) -> crate::Result<LoadedFile>
where
    M: FnOnce(&str) -> std::result::Result<(bool, u64), String>,
    R: FnOnce(&str) -> std::result::Result<Vec<u8>, String>,
{
    let bytes = crate::io::read_file_with(path, metadata, read).map_err(EngineError::Other)?;
    loaded_file_with_password(path, &bytes, password)
}

/// Records the serialized snapshot as the saved state of its originating document.
/// Leaves later edits dirty and never switches or redirects a closed document.
pub fn mark_saved_snapshot(s: &mut Session, uid: u64, snapshot: std::sync::Arc<deckcraft_model::Presentation>, path: Option<String>) -> Result<()> {
    let st = s.docs.iter_mut().find(|d| d.uid == uid).ok_or_else(|| EngineError::Other("the presentation is closed".into()))?;
    st.saved_doc = snapshot;
    if path.is_some() {
        st.path = path;
    }
    st.revision += 1;
    if !st.is_dirty()
        && let Some(dir) = &s.recovery_dir
    {
        crate::recovery::discard(dir, uid);
    }
    Ok(())
}
