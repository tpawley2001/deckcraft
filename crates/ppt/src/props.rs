//! File ▸ Properties: the `\u{5}SummaryInformation` and `\u{5}DocumentSummaryInformation`
//! property set streams ([MS-OLEPS] 2.21 PropertySetStream, 2.20 PropertySet).
//!
//! Only the first property set of each stream is read, and only when its FMTID is the expected
//! one. Every read is bounds-checked; a missing or damaged stream leaves its fields empty.

use crate::cfb::{u16_at, u32_at};
use deckcraft_model::Properties;

/// FMTID_SummaryInformation, F29F85E0-4FF9-1068-AB91-08002B27B3D9, as stored.
const FMTID_SUMMARY: [u8; 16] = [0xE0, 0x85, 0x9F, 0xF2, 0xF9, 0x4F, 0x68, 0x10, 0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27, 0xB3, 0xD9];
/// FMTID_DocSummaryInformation, D5CDD502-2E9C-101B-9397-08002B2CF9AE, as stored.
const FMTID_DOC_SUMMARY: [u8; 16] = [0x02, 0xD5, 0xCD, 0xD5, 0x9C, 0x2E, 0x1B, 0x10, 0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE];

/// FMTID_UserDefinedProperties, D5CDD505-2E9C-101B-9397-08002B2CF9AE, as stored.
const FMTID_USER_DEFINED: [u8; 16] = [0x05, 0xD5, 0xCD, 0xD5, 0x9C, 0x2E, 0x1B, 0x10, 0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE];

const VT_I2: u16 = 0x0002;
const VT_I4: u16 = 0x0003;
const VT_LPSTR: u16 = 0x001E;
const VT_LPWSTR: u16 = 0x001F;
const VT_FILETIME: u16 = 0x0040;
const VT_BLOB: u16 = 0x0041;

/// More property sets than a stream holds; bounds the work on a damaged count.
const MAX_SETS: usize = 16;
/// More hyperlinks than any real document holds; bounds the work on a damaged count.
const MAX_HLINKS: usize = 65_536;

/// More properties than any real set holds; bounds the work on a damaged count.
const MAX_PROPERTIES: usize = 1024;
/// Longest string kept, in bytes.
const MAX_STRING: usize = 64 * 1024;

/// One typed property value.
enum Value {
    Int(i32),
    /// VT_LPSTR bytes in the set's codepage, terminator included.
    Bytes(Vec<u8>),
    Text(String),
    FileTime(u64),
}

/// The document properties held in the two property set streams. Empty or damaged streams
/// leave their fields at the default.
pub(crate) fn read_properties(summary: &[u8], doc_summary: &[u8]) -> Properties {
    let mut props = Properties::default();
    for (pid, value) in property_set(summary, &FMTID_SUMMARY) {
        match (pid, value) {
            (2, Value::Text(s)) => props.title = s,
            (3, Value::Text(s)) => props.subject = s,
            (4, Value::Text(s)) => props.author = s,
            (5, Value::Text(s)) => props.keywords = s,
            (6, Value::Text(s)) => props.comments = s,
            (8, Value::Text(s)) => props.last_modified_by = s,
            (9, Value::Text(s)) => props.revision = s.trim().parse().unwrap_or(0),
            (12, Value::FileTime(t)) => props.created = w3cdtf(t),
            (13, Value::FileTime(t)) => props.modified = w3cdtf(t),
            _ => {}
        }
    }
    for (pid, value) in property_set(doc_summary, &FMTID_DOC_SUMMARY) {
        match (pid, value) {
            (2, Value::Text(s)) => props.category = s,
            (15, Value::Text(s)) => props.company = s,
            _ => {}
        }
    }
    props
}

/// The (PID, value) pairs of the stream's first property set, strings decoded in its codepage.
fn property_set(stream: &[u8], fmtid: &[u8; 16]) -> Vec<(u32, Value)> {
    let raw = raw_property_set(stream, fmtid).unwrap_or_default();
    let codepage = raw
        .iter()
        .find_map(|(pid, v)| match (pid, v) {
            (1, Value::Int(cp)) => Some(*cp),
            _ => None,
        })
        .unwrap_or(1252);
    raw.into_iter()
        .map(|(pid, v)| match v {
            Value::Bytes(b) => (pid, Value::Text(decode(&b, codepage))),
            other => (pid, other),
        })
        .collect()
}

fn raw_property_set(stream: &[u8], fmtid: &[u8; 16]) -> Option<Vec<(u32, Value)>> {
    if u16_at(stream, 0)? != 0xFFFE || u32_at(stream, 24)? == 0 {
        return None;
    }
    if stream.get(28..44)? != fmtid {
        return None;
    }
    let set = usize::try_from(u32_at(stream, 44)?).ok()?;
    let size = usize::try_from(u32_at(stream, set)?).ok()?;
    let set_bytes = stream.get(set..set.checked_add(size)?)?;
    let count = usize::try_from(u32_at(set_bytes, 4)?).ok()?.min(MAX_PROPERTIES);
    let mut out = Vec::new();
    for i in 0..count {
        let entry = 8 + i * 8;
        let (Some(pid), Some(offset)) = (u32_at(set_bytes, entry), u32_at(set_bytes, entry + 4)) else {
            break;
        };
        let Ok(offset) = usize::try_from(offset) else { continue };
        if let Some(v) = value(set_bytes, offset) {
            out.push((pid, v));
        }
    }
    Some(out)
}

/// The typed value at `at` in the property set, for the types read here.
fn value(set: &[u8], at: usize) -> Option<Value> {
    let ty = u16_at(set, at)?;
    let body = at.checked_add(4)?;
    match ty {
        VT_I2 => Some(Value::Int(i32::from(u16_at(set, body)? as i16))),
        VT_I4 => Some(Value::Int(u32_at(set, body)? as i32)),
        VT_LPSTR => {
            let len = usize::try_from(u32_at(set, body)?).ok()?.min(MAX_STRING);
            let start = body.checked_add(4)?;
            let end = start.checked_add(len)?.min(set.len());
            Some(Value::Bytes(set.get(start..end)?.to_vec()))
        }
        VT_LPWSTR => {
            let units = usize::try_from(u32_at(set, body)?).ok()?.min(MAX_STRING / 2);
            let start = body.checked_add(4)?;
            let end = start.checked_add(units.checked_mul(2)?)?.min(set.len());
            Some(Value::Text(utf16(set.get(start..end)?)))
        }
        VT_FILETIME => {
            let lo = u64::from(u32_at(set, body)?);
            let hi = u64::from(u32_at(set, body.checked_add(4)?)?);
            Some(Value::FileTime(lo | (hi << 32)))
        }
        _ => None,
    }
}

/// The `(target, location)` pairs of the `_PID_HLINKS` user-defined property ([MS-OSHARED]
/// 2.3.3.1.20 VtHyperlinks) of a DocumentSummaryInformation stream, in stored order. A missing or
/// damaged property gives the entries that parsed cleanly before the damage, or none.
pub(crate) fn hyperlinks(doc_summary: &[u8]) -> Vec<(String, String)> {
    let Some(set) = section(doc_summary, &FMTID_USER_DEFINED) else { return Vec::new() };
    let Some(entries) = property_offsets(set) else { return Vec::new() };
    let codepage = entries
        .iter()
        .find(|&&(pid, _)| pid == 1)
        .and_then(|&(_, at)| match value(set, at) {
            Some(Value::Int(cp)) => Some(cp),
            _ => None,
        })
        .unwrap_or(1252);
    let Some(pid) = entries.iter().find(|&&(pid, _)| pid == 0).and_then(|&(_, at)| dictionary_pid(set, at, codepage, "_PID_HLINKS")) else {
        return Vec::new();
    };
    let Some(&(_, at)) = entries.iter().find(|&&(p, _)| p == pid) else { return Vec::new() };
    blob(set, at).map(hyperlink_vector).unwrap_or_default()
}

/// The bytes of the property set with `fmtid`, wherever it sits in the stream's set list.
fn section<'a>(stream: &'a [u8], fmtid: &[u8; 16]) -> Option<&'a [u8]> {
    if u16_at(stream, 0)? != 0xFFFE {
        return None;
    }
    let sets = usize::try_from(u32_at(stream, 24)?).ok()?.min(MAX_SETS);
    (0..sets).find_map(|i| {
        let entry = 28 + i * 20;
        if stream.get(entry..entry + 16)? != fmtid {
            return None;
        }
        let at = usize::try_from(u32_at(stream, entry + 16)?).ok()?;
        let size = usize::try_from(u32_at(stream, at)?).ok()?;
        stream.get(at..at.checked_add(size)?)
    })
}

/// The (PID, offset) pairs of a property set.
fn property_offsets(set: &[u8]) -> Option<Vec<(u32, usize)>> {
    let count = usize::try_from(u32_at(set, 4)?).ok()?.min(MAX_PROPERTIES);
    let mut out = Vec::new();
    for i in 0..count {
        let entry = 8 + i * 8;
        let (Some(pid), Some(offset)) = (u32_at(set, entry), u32_at(set, entry + 4)) else { break };
        if let Ok(offset) = usize::try_from(offset) {
            out.push((pid, offset));
        }
    }
    Some(out)
}

/// The PID the dictionary at `at` ([MS-OLEPS] 2.17) gives the name `wanted` (ignoring ASCII case).
fn dictionary_pid(set: &[u8], at: usize, codepage: i32, wanted: &str) -> Option<u32> {
    let unicode = codepage as u16 == 1200;
    let count = usize::try_from(u32_at(set, at)?).ok()?.min(MAX_PROPERTIES);
    let mut pos = at.checked_add(4)?;
    for _ in 0..count {
        let pid = u32_at(set, pos)?;
        let len = usize::try_from(u32_at(set, pos.checked_add(4)?)?).ok()?.min(MAX_STRING);
        let start = pos.checked_add(8)?;
        let bytes = if unicode { len.checked_mul(2)? } else { len };
        let end = start.checked_add(bytes)?;
        let name = decode(set.get(start..end)?, codepage);
        if name.eq_ignore_ascii_case(wanted) {
            return Some(pid);
        }
        // Unicode names are padded to a multiple of 4 bytes.
        pos = if unicode { end.checked_add(3)? & !3 } else { end };
    }
    None
}

/// The bytes of the VT_BLOB value at `at`.
fn blob(set: &[u8], at: usize) -> Option<&[u8]> {
    if u16_at(set, at)? != VT_BLOB {
        return None;
    }
    let len = usize::try_from(u32_at(set, at.checked_add(4)?)?).ok()?;
    let start = at.checked_add(8)?;
    let end = start.checked_add(len)?.min(set.len());
    set.get(start..end)
}

/// A VtVecHyperlink ([MS-OSHARED] 2.3.3.1.21): a count of six times the hyperlinks, then per
/// hyperlink four VT_I4 values and the VT_LPWSTR target (hlink1) and location (hlink2).
fn hyperlink_vector(data: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(elements) = u32_at(data, 0).and_then(|n| usize::try_from(n).ok()) else { return out };
    let mut pos = 4;
    for _ in 0..(elements / 6).min(MAX_HLINKS) {
        let Some(entry) = hyperlink_entry(data, pos) else { break };
        out.push((entry.0, entry.1));
        pos = entry.2;
    }
    out
}

/// One hyperlink of a VtVecHyperlink at `pos`: its target, location and the offset after it.
fn hyperlink_entry(data: &[u8], mut pos: usize) -> Option<(String, String, usize)> {
    for _ in 0..4 {
        if u16_at(data, pos)? != VT_I4 {
            return None;
        }
        u32_at(data, pos.checked_add(4)?)?;
        pos = pos.checked_add(8)?;
    }
    let (target, after) = lpwstr(data, pos)?;
    let (location, after) = lpwstr(data, after)?;
    Some((target, location, after))
}

/// A complete VT_LPWSTR typed value at `pos` and the 4-byte aligned offset after it.
fn lpwstr(data: &[u8], pos: usize) -> Option<(String, usize)> {
    if u16_at(data, pos)? != VT_LPWSTR {
        return None;
    }
    let units = usize::try_from(u32_at(data, pos.checked_add(4)?)?).ok()?;
    let start = pos.checked_add(8)?;
    let end = start.checked_add(units.checked_mul(2)?)?;
    let text = utf16(data.get(start..end)?);
    Some((text, end.checked_add(3)? & !3))
}

/// VT_LPSTR bytes as text in `codepage`, trailing NULs dropped.
fn decode(bytes: &[u8], codepage: i32) -> String {
    // The codepage is a VT_I2, so 65001 and 1200 arrive sign-extended.
    let s = match codepage as u16 {
        1200 => utf16(bytes),
        65001 => String::from_utf8_lossy(bytes).into_owned(),
        1252 => bytes.iter().map(|&b| cp1252(b)).collect(),
        _ => bytes.iter().map(|&b| if b < 0x80 { char::from(b) } else { '\u{FFFD}' }).collect(),
    };
    s.trim_end_matches('\0').to_string()
}

/// UTF-16LE bytes as text (an odd last byte is dropped), trailing NULs dropped.
fn utf16(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

/// Windows-1252 bytes 0x80–0x9F (Unicode's CP1252 mapping); unassigned ones stay C1 controls.
const CP1252_HIGH: [u16; 32] = [
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F, //
    0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178, //
];

/// A Windows-1252 byte as a character.
fn cp1252(b: u8) -> char {
    match b {
        0x80..=0x9F => CP1252_HIGH.get(usize::from(b - 0x80)).and_then(|&u| char::from_u32(u32::from(u))).unwrap_or('\u{FFFD}'),
        _ => char::from(b),
    }
}

/// A FILETIME (100 ns ticks since 1601-01-01 UTC) as W3CDTF UTC, `YYYY-MM-DDTHH:MM:SSZ`, the
/// form `docProps/core.xml` uses; zero is "not set" and gives an empty string.
fn w3cdtf(ticks: u64) -> String {
    if ticks == 0 {
        return String::new();
    }
    let secs = ticks / 10_000_000;
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days_since_1601(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem / 60 % 60, rem % 60)
}

/// The proleptic Gregorian date `days` after 1601-01-01 (the start of a 400-year cycle).
fn civil_from_days_since_1601(days: u64) -> (u64, u64, u64) {
    const CYCLE: u64 = 146_097; // days in 400 years
    let mut year = 1601 + days / CYCLE * 400;
    let mut rest = days % CYCLE;
    let leap = |y: u64| (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400);
    loop {
        let len = if leap(year) { 366 } else { 365 };
        if rest < len {
            break;
        }
        rest -= len;
        year += 1;
    }
    let months = [31, if leap(year) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut month = 1;
    for len in months {
        if rest < len {
            break;
        }
        rest -= len;
        month += 1;
    }
    (year, month, rest + 1)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn filetimes_format_as_w3cdtf() {
        assert_eq!(w3cdtf(0), "");
        assert_eq!(w3cdtf(1), "1601-01-01T00:00:00Z");
        // 2000-02-29T23:59:59Z, a leap day in a century year divisible by 400.
        assert_eq!(w3cdtf((11_644_473_600 + 951_868_799) * 10_000_000), "2000-02-29T23:59:59Z");
        assert!(w3cdtf(u64::MAX).ends_with('Z'));
    }

    #[test]
    fn garbage_gives_defaults() {
        assert_eq!(read_properties(&[0xFE, 0xFF, 0, 0], &[0xFF; 100]), Properties::default());
        assert!(hyperlinks(&[0xFF; 100]).is_empty());
        assert!(hyperlink_vector(&[0xFF; 100]).is_empty());
    }
}
