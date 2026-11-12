//! Embedded OLE objects ([MS-PPT] 2.10.27 ExOleEmbedContainer, 2.10.12 ExOleObjAtom, 2.10.34
//! ExOleObjStg): the document's object list names each embedded object's storage, a persist object
//! holding a compound file (stored as is or zlib-compressed). That compound file is what a `.pptx`
//! keeps as an `oleObject` part, so it is carried unchanged.

use std::collections::HashMap;

use crate::doc::{Doc, rt};
use crate::record::Rec;

/// Inflated storages are capped at this size (a damaged size field must not allocate gigabytes).
const MAX_INFLATED: usize = 64 << 20;
/// The compound file signature every storage starts with ([MS-CFB] 2.2).
const CFB_SIGNATURE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// `ExOleObjAtom.type` of an embedded object.
const EMBEDDED: u32 = 0;
/// `drawAspect` DVASPECT_ICON: the object is shown as its icon.
pub const ASPECT_ICON: u32 = 4;

/// One embedded object with a usable storage.
#[derive(Clone, Debug)]
pub struct Embed {
    pub prog_id: String,
    pub menu_name: String,
    pub draw_aspect: u32,
    /// The object's storage: a whole compound file.
    pub storage: Vec<u8>,
}

/// The document's embedded objects by `exObjId`, each storage read and inflated once.
pub fn embeds(doc: &Doc) -> HashMap<u32, Embed> {
    let mut out = HashMap::new();
    let Some(list) = doc.document.child(rt::EX_OBJ_LIST) else { return out };
    for c in list.children_of(rt::EX_OLE_EMBED) {
        let Some(atom) = c.child(rt::EX_OLE_OBJ_ATOM) else { continue };
        let (Some(draw_aspect), Some(kind), Some(id), Some(persist)) = (atom.u32(0), atom.u32(4), atom.u32(8), atom.u32(16)) else { continue };
        if kind != EMBEDDED || out.contains_key(&id) {
            continue;
        }
        let Some(storage) = storage(doc, persist) else {
            log::warn!("ppt: embedded object {id} has no usable storage (persist id {persist}); kept as its picture");
            continue;
        };
        let text = |instance: u16| c.children_of(rt::CSTRING).find(|r| r.instance == instance).map(|r| cstring(&r)).unwrap_or_default();
        out.insert(id, Embed { prog_id: text(2), menu_name: text(1), draw_aspect, storage });
    }
    out
}

/// The compound file an `ExOleObjStg` persist object holds.
fn storage(doc: &Doc, persist: u32) -> Option<Vec<u8>> {
    let r = doc.persist_object(persist).filter(|r| r.kind == rt::EX_OLE_OBJ_STG)?;
    let data = match r.instance {
        0 => r.data.to_vec(),
        1 => {
            let size = r.u32(0)? as usize;
            let body = r.data.get(4..)?;
            miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(body, size.min(MAX_INFLATED)).ok()?
        }
        _ => return None,
    };
    data.starts_with(&CFB_SIGNATURE).then_some(data)
}

/// A `CString` body: UTF-16LE up to the first NUL.
fn cstring(r: &Rec) -> String {
    let units: Vec<u16> = r.data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).collect();
    String::from_utf16_lossy(&units)
}

/// Escape text for an XML attribute value.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// The `p:graphicFrame` of an embedded object, its storage at relationship `ole_rid` and its
/// preview at `preview_rid`; the box is in EMUs (`x`, `y`, `cx`, `cy`). The preview's `crop`
/// (fractions: left, top, right, bottom; negative pads) is its `a:srcRect` (ECMA-376 Part 1
/// §20.1.8.55, in 1/1000 percent), written only for the sides that are cropped.
pub fn frame_xml(e: &Embed, name: &str, ole_rid: &str, preview_rid: &str, [x, y, cx, cy]: [i64; 4], crop: [f64; 4]) -> String {
    let attr = |k: &str, v: &str| if v.is_empty() { String::new() } else { format!(" {k}=\"{}\"", esc(v)) };
    let icon = if e.draw_aspect == ASPECT_ICON { " showAsIcon=\"1\"" } else { "" };
    let mut src = String::new();
    for (k, v) in ["l", "t", "r", "b"].into_iter().zip(crop) {
        let v = if v.is_finite() { (v.clamp(-1.0, 1.0) * 100_000.0).round() as i64 } else { 0 };
        if v != 0 {
            src.push_str(&format!(" {k}=\"{v}\""));
        }
    }
    let src_rect = if src.is_empty() { String::new() } else { format!("<a:srcRect{src}/>") };
    let off = format!("<a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/>");
    format!(
        concat!(
            "<p:graphicFrame xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"",
            " xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"",
            " xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">",
            "<p:nvGraphicFramePr><p:cNvPr id=\"1\" name=\"{name}\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>",
            "<p:xfrm>{off}</p:xfrm>",
            "<a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/presentationml/2006/ole\">",
            "<p:oleObj{menu} r:id=\"{ole}\"{prog}{icon}><p:embed/>",
            "<p:pic><p:nvPicPr><p:cNvPr id=\"0\" name=\"\"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>",
            "<p:blipFill><a:blip r:embed=\"{preview}\"/>{src_rect}<a:stretch><a:fillRect/></a:stretch></p:blipFill>",
            "<p:spPr><a:xfrm>{off}</a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>",
            "</p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"
        ),
        name = esc(name),
        off = off,
        menu = attr("name", &e.menu_name),
        ole = esc(ole_rid),
        prog = attr("progId", &e.prog_id),
        icon = icon,
        preview = esc(preview_rid),
        src_rect = src_rect,
    )
}
