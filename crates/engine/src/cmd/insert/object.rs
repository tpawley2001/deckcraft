//! Insert › Object › Create from file: a Word, Excel or PowerPoint file embedded (or linked) as an
//! OLE object shown as an icon (`p:oleObj`, ECMA-376 Part 1 §19.3.2.4).

use super::{
    EngineError, NO_ID_SPACE, Result, Session, Shape, ShapeKind, Value, Xfrm, add_shape, bad, base64_decode, bool_or, default_rect, json, rect_param,
    str_param,
};

const CMD: &str = "insert.object";
const RT_PACKAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package";
const RT_OLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";
const RT_IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const EMU_PER_PT: f64 = 12700.0;
/// The icon's side: 0.75 in.
const ICON_PT: f64 = 54.0;
/// The icon picture's side in pixels.
const ICON_PX: u32 = 96;

/// An Office file type that can be embedded: its application, ProgID, content type and tint.
struct Kind {
    app: &'static str,
    prog_id: &'static str,
    content_type: &'static str,
    tint: [u8; 3],
}

const WORD: [u8; 3] = [0x2B, 0x57, 0x9A];
const EXCEL: [u8; 3] = [0x21, 0x73, 0x46];
const POWERPOINT: [u8; 3] = [0xB7, 0x47, 0x2A];

fn kind_of(name: &str) -> Option<Kind> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase())?;
    let (app, prog_id, content_type, tint) = match ext.as_str() {
        "docx" => ("Word", "Word.Document.12", "application/vnd.openxmlformats-officedocument.wordprocessingml.document", WORD),
        "docm" => ("Word", "Word.DocumentMacroEnabled.12", "application/vnd.ms-word.document.macroEnabled.12", WORD),
        "xlsx" => ("Excel", "Excel.Sheet.12", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", EXCEL),
        "xlsm" => ("Excel", "Excel.SheetMacroEnabled.12", "application/vnd.ms-excel.sheet.macroEnabled.12", EXCEL),
        "pptx" => ("PowerPoint", "PowerPoint.Show.12", "application/vnd.openxmlformats-officedocument.presentationml.presentation", POWERPOINT),
        "pptm" => ("PowerPoint", "PowerPoint.ShowMacroEnabled.12", "application/vnd.ms-powerpoint.presentation.macroEnabled.12", POWERPOINT),
        _ => return None,
    };
    Some(Kind { app, prog_id, content_type, tint })
}

/// Escape text for an XML attribute value.
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// `file:///` URL of an absolute path, with `/` separators and unsafe bytes percent-encoded.
fn file_url(path: &str) -> String {
    let abs = std::path::absolute(path).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| path.to_string());
    let abs = abs.replace('\\', "/");
    let mut out = String::from("file:///");
    for b in abs.trim_start_matches('/').bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~:!$&()*+,;=@".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A document glyph tinted with the application's colour: a white page with a folded corner,
/// a tinted outline and fold, a tinted band with text lines under it. PNG bytes.
fn icon_png(tint: [u8; 3]) -> Option<Vec<u8>> {
    let n = ICON_PX;
    let (left, right, top, bottom, fold) = (18u32, 78u32, 6u32, 90u32, 20u32);
    let tinted = image::Rgba([tint[0], tint[1], tint[2], 255]);
    let white = image::Rgba([255, 255, 255, 255]);
    let grey = image::Rgba([0x9A, 0x9A, 0x9A, 255]);
    let img = image::RgbaImage::from_fn(n, n, |x, y| {
        if x < left || x > right || y < top || y > bottom {
            return image::Rgba([0, 0, 0, 0]);
        }
        // The folded corner: cut off above the diagonal, the flap drawn tinted below it.
        let (cx, cy) = (right - fold, top + fold);
        if x > cx && y < cy {
            let (dx, dy) = (x - cx, cy - y);
            if dx > fold.saturating_sub(dy) {
                return image::Rgba([0, 0, 0, 0]);
            }
            return if dx + 2 >= fold.saturating_sub(dy) || dx < 2 || dy < 2 {
                tinted
            } else {
                image::Rgba([tint[0] / 2 + 127, tint[1] / 2 + 127, tint[2] / 2 + 127, 255])
            };
        }
        let edge = x < left + 2 || x + 2 > right || y < top + 2 || y + 2 > bottom;
        if edge {
            return tinted;
        }
        // A tinted band across the lower half, like a label.
        if (50..=70).contains(&y) && x >= left + 6 && x + 6 <= right {
            return tinted;
        }
        // Text lines above and below the band.
        let line = matches!(y, 30..=32 | 38..=40 | 78..=80);
        if line && x >= left + 8 && x + 8 <= right {
            return grey;
        }
        white
    });
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

fn emu(v: f64) -> i64 {
    (v * EMU_PER_PT).round() as i64
}

/// The graphic frame (`p:graphicFrame`) holding the object, as the pptx writer keeps it.
fn frame_xml(name: &str, rect: Xfrm, kind: &Kind, rid: &str, link: bool, pic_rid: &str) -> String {
    let (x, y, w, h) = (emu(rect.x), emu(rect.y), emu(rect.w), emu(rect.h));
    let xfrm = |tag: &str| format!(r#"<{tag}><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></{tag}>"#);
    let source = if link { r#"<p:link updateAutomatic="1"/>"# } else { "<p:embed/>" };
    let name = esc(name);
    format!(
        concat!(
            r#"<p:graphicFrame xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" "#,
            r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
            r#"<p:nvGraphicFramePr><p:cNvPr id="0" name="{name}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>"#,
            "{frame_xfrm}",
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/presentationml/2006/ole">"#,
            r#"<p:oleObj r:id="{rid}" imgW="{w}" imgH="{h}" progId="{prog}" showAsIcon="1">{source}"#,
            r#"<p:pic><p:nvPicPr><p:cNvPr id="0" name=""/><p:cNvPicPr/><p:nvPr/></p:nvPicPr>"#,
            r#"<p:blipFill><a:blip r:embed="{pic}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill>"#,
            r#"<p:spPr>{pic_xfrm}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
            "</p:oleObj></a:graphicData></a:graphic></p:graphicFrame>"
        ),
        name = name,
        frame_xfrm = xfrm("p:xfrm"),
        rid = rid,
        w = w,
        h = h,
        prog = kind.prog_id,
        source = source,
        pic = pic_rid,
        pic_xfrm = xfrm("a:xfrm"),
    )
}

pub(super) fn object(s: &mut Session, p: &Value) -> Result<Value> {
    let link = bool_or(p, "link", false);
    let path = str_param(p, "path");
    if link && path.is_none() {
        return Err(bad(CMD, "link needs a path"));
    }
    let (name, bytes) = if let Some(path) = path {
        let bytes = crate::io::read_file(path).map_err(EngineError::Other)?;
        let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        (name, bytes)
    } else if let Some(d) = str_param(p, "data") {
        let name = str_param(p, "name").filter(|n| !n.is_empty()).ok_or_else(|| bad(CMD, "`name` is needed with `data`"))?;
        (name.to_string(), base64_decode(d).ok_or_else(|| bad(CMD, "invalid base64 `data`"))?)
    } else {
        // No file: the app opens Insert Object, which runs this command with one.
        s.ui_requests.push(crate::UiRequest::Dialog { id: "insertObject".into(), params: json!({}) });
        return Ok(json!({"dialog": "insertObject"}));
    };
    let kind = kind_of(&name).ok_or_else(|| bad(CMD, "only Word, Excel and PowerPoint files can be embedded"))?;
    if !bytes.starts_with(b"PK\x03\x04") {
        return Err(bad(CMD, format!("not a valid {} file", kind.app)));
    }
    let icon = icon_png(kind.tint).ok_or_else(|| EngineError::Other(format!("{CMD}: the icon could not be made")))?;
    let rect = rect_param(p, "rect").unwrap_or_else(|| default_rect(s, ICON_PT, ICON_PT));
    let target = path.filter(|_| link).map(file_url);
    let (rid, pic_rid) = ("rId1", "rId2");
    let content_type = kind.content_type;
    let (preview, embedded) = s.edit(|doc, _| {
        let preview = doc.add_media(&format!("{name}.png"), "image/png", icon).ok_or_else(|| bad(CMD, NO_ID_SPACE))?;
        let embedded = match target {
            Some(_) => None,
            None => Some(doc.add_media(&name, content_type, bytes).ok_or_else(|| bad(CMD, NO_ID_SPACE))?),
        };
        Ok((preview, embedded))
    })?;
    let mut parts = vec![(pic_rid.to_string(), RT_IMAGE.to_string(), preview)];
    if let Some(m) = embedded {
        parts.insert(0, (rid.to_string(), RT_PACKAGE.to_string(), m));
    }
    let external = target.map(|t| vec![(rid.to_string(), RT_OLE.to_string(), t)]).unwrap_or_default();
    let shape = Shape {
        name: name.clone(),
        xfrm: Some(rect),
        kind: ShapeKind::Opaque {
            xml: frame_xml(&name, rect, &kind, rid, link, pic_rid),
            preview: Some(preview),
            label: kind.prog_id.to_string(),
            parts,
            external,
        },
        ..Default::default()
    };
    let id = add_shape(s, CMD, shape, true)?;
    Ok(json!({"id": id}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_urls_use_forward_slashes_and_escape_spaces() {
        let u = file_url("/tmp/My Report.docx");
        assert!(u.starts_with("file:///") && u.ends_with("/My%20Report.docx"), "{u}");
        assert!(!u.contains('\\'));
    }
}
