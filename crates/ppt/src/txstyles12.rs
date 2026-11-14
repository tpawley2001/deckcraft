//! The kerning of a main master's round-trip text styles.
//!
//! A `.ppt` last saved by PowerPoint 2007 or later stores its master's text styles a second time,
//! as DrawingML, in a `RoundTripOArtTextStyles12Atom` ([MS-PPT] 2.13; record type 0x0423, a child
//! of the `MainMasterContainer`). Its body is an Office Open XML package (a zip archive) whose
//! `drs/slideMasters/slideMaster1.xml` part holds a `p:txStyles` element (ECMA-376 19.3.1.51).
//! PowerPoint kerns the master's text by those styles: a level whose `a:defRPr` has no `kern`
//! attribute (ECMA-376 21.1.2.3.9) is not pair-kerned at all.
//!
//! Only the `kern` attribute is read. Anything unreadable (a damaged archive, a missing part,
//! unexpected XML) yields `None`, and the caller keeps the legacy default.

/// The record type of `RoundTripOArtTextStyles12Atom`.
pub const RT_TEXT_STYLES12: u16 = 0x0423;

/// The package part holding the text styles.
const PART: &str = "drs/slideMasters/slideMaster1.xml";

/// The most an inflated part may grow to.
const MAX_PART: usize = 4 << 20;

/// The most central directory entries examined.
const MAX_ENTRIES: usize = 4096;

/// Per text style (title, body, other) and level 1-9: the kerning threshold in points, `None`
/// where the level gives none (no kerning).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KernStyles {
    pub title: [Option<f64>; 9],
    pub body: [Option<f64>; 9],
    pub other: [Option<f64>; 9],
}

impl KernStyles {
    /// The kerning of text of `text_type` ([MS-PPT] 2.13.33 TextTypeEnum) at indent `level` (0-based).
    pub fn of(&self, text_type: u32, level: u8) -> Option<f64> {
        let levels = match text_type {
            // Title, CenterTitle
            0 | 6 => &self.title,
            // Body, CenterBody, HalfBody, QuarterBody
            1 | 5 | 7 | 8 => &self.body,
            _ => &self.other,
        };
        levels.get(usize::from(level)).copied().flatten()
    }
}

/// The round-trip text styles' kerning of a main master record, if it carries a readable one.
pub fn master_kerning(master: &crate::record::Rec<'_>) -> Option<KernStyles> {
    let atom = master.child(RT_TEXT_STYLES12)?;
    let xml = zip_entry(atom.data, PART)?;
    parse(&String::from_utf8_lossy(&xml))
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The bytes of the zip entry `name`, found through the central directory; stored (0) and
/// deflated (8) entries only.
fn zip_entry(zip: &[u8], name: &str) -> Option<Vec<u8>> {
    // End of central directory record: 22 bytes plus a comment of up to 65535 bytes.
    let earliest = zip.len().saturating_sub(22 + 0xFFFF);
    let eocd = (earliest..=zip.len().checked_sub(22)?).rev().find(|&i| u32_at(zip, i) == Some(0x0605_4B50))?;
    let count = usize::from(u16_at(zip, eocd + 10)?).min(MAX_ENTRIES);
    let mut at = usize::try_from(u32_at(zip, eocd + 16)?).ok()?;
    for _ in 0..count {
        if u32_at(zip, at)? != 0x0201_4B50 {
            return None;
        }
        let method = u16_at(zip, at + 10)?;
        let csize = usize::try_from(u32_at(zip, at + 20)?).ok()?;
        let size = usize::try_from(u32_at(zip, at + 24)?).ok()?;
        let nlen = usize::from(u16_at(zip, at + 28)?);
        let elen = usize::from(u16_at(zip, at + 30)?);
        let clen = usize::from(u16_at(zip, at + 32)?);
        let local = usize::try_from(u32_at(zip, at + 42)?).ok()?;
        let entry_name = zip.get(at + 46..(at + 46).checked_add(nlen)?)?;
        if entry_name == name.as_bytes() {
            if u32_at(zip, local)? != 0x0403_4B50 {
                return None;
            }
            let start =
                local.checked_add(30)?.checked_add(usize::from(u16_at(zip, local + 26)?))?.checked_add(usize::from(u16_at(zip, local + 28)?))?;
            let data = zip.get(start..start.checked_add(csize)?)?;
            return match method {
                0 => (data.len() <= MAX_PART).then(|| data.to_vec()),
                8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, size.min(MAX_PART)).ok(),
                _ => None,
            };
        }
        at = at.checked_add(46)?.checked_add(nlen)?.checked_add(elen)?.checked_add(clen)?;
    }
    None
}

/// The local name of a qualified XML name (`a:defRPr` -> `defRPr`).
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// The value of attribute `name` (unprefixed) in a start tag's attribute text.
fn attr<'x>(attrs: &'x str, name: &str) -> Option<&'x str> {
    let mut rest = attrs;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        let eq = rest.find('=')?;
        let key = rest.get(..eq)?.trim();
        let after = rest.get(eq + 1..)?.trim_start();
        let quote = after.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let body = after.get(1..)?;
        let close = body.find(quote)?;
        if key == name {
            return body.get(..close);
        }
        rest = body.get(close + 1..)?;
    }
}

/// The kerning of each style level in a `p:txStyles` document. `None` when there is no such element.
fn parse(xml: &str) -> Option<KernStyles> {
    let mut out = KernStyles::default();
    let mut seen = false;
    // 0 title, 1 body, 2 other; and the level (0-based) inside it.
    let (mut style, mut level): (Option<usize>, Option<usize>) = (None, None);
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        let after = rest.get(lt + 1..)?;
        let gt = after.find('>')?;
        let tag = after.get(..gt)?;
        rest = after.get(gt + 1..)?;
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        let (end, tag) = match tag.strip_prefix('/') {
            Some(t) => (true, t),
            None => (false, tag),
        };
        let self_closing = tag.ends_with('/');
        let split = tag.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(tag.len());
        let (name, attrs) = (local(tag.get(..split)?), tag.get(split..)?);
        match name {
            "txStyles" => seen = true,
            "titleStyle" | "bodyStyle" | "otherStyle" => {
                style = if end || self_closing {
                    None
                } else {
                    Some(match name {
                        "titleStyle" => 0,
                        "bodyStyle" => 1,
                        _ => 2,
                    })
                };
                level = None;
            }
            _ if name.starts_with("lvl") && name.ends_with("pPr") => {
                let n = name.get(3..name.len() - 3).and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=9).contains(n));
                level = if end || self_closing { None } else { n.map(|n| n - 1) };
            }
            "defRPr" if !end => {
                let kern = attr(attrs, "kern").and_then(|v| v.trim().parse::<i32>().ok()).map(|v| f64::from(v.clamp(0, 400_000)) / 100.0);
                let slot = match style {
                    Some(0) => out.title.get_mut(level.unwrap_or(usize::MAX)),
                    Some(1) => out.body.get_mut(level.unwrap_or(usize::MAX)),
                    Some(_) => out.other.get_mut(level.unwrap_or(usize::MAX)),
                    None => None,
                };
                if let Some(slot) = slot {
                    *slot = kern;
                }
            }
            _ => {}
        }
    }
    seen.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_take_their_own_kern() {
        let xml = r#"<p:txStyles xmlns:a="a" xmlns:p="p"><p:titleStyle><a:lvl1pPr><a:defRPr kern="1200"/></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl2pPr algn="l"><a:defRPr sz="2000"/></a:lvl2pPr></p:bodyStyle><p:otherStyle><a:defPPr><a:defRPr kern="900"/></a:defPPr><a:lvl9pPr><a:defRPr kern='1000'></a:defRPr></a:lvl9pPr></p:otherStyle></p:txStyles>"#;
        let k = parse(xml).unwrap_or_default();
        assert_eq!(k.of(0, 0), Some(12.0));
        assert_eq!(k.of(6, 0), Some(12.0));
        assert_eq!(k.of(1, 1), None);
        assert_eq!(k.of(4, 0), None, "defPPr is not a level");
        assert_eq!(k.of(4, 8), Some(10.0));
        assert_eq!(k.of(4, 200), None);
    }

    #[test]
    fn not_text_styles_or_not_a_zip_is_none() {
        assert_eq!(parse("<p:sldMaster/>"), None);
        assert_eq!(parse("<p:txStyles><a:defRPr kern="), None);
        assert_eq!(zip_entry(b"PK\x03\x04 junk", PART), None);
        assert_eq!(zip_entry(b"", PART), None);
    }
}
