//! The PostScript name of a variable font's instance.
//!
//! A PDF names an embedded font by the PostScript name in its `name` table (name ID 6). A variable
//! font has one such name, its default instance's ("Montserrat-Thin"), so an embedded Black
//! instance would be listed as the Thin face. [`renamed`] returns a copy of the font file whose name
//! ID 6 is the instance's own name, built as OpenType's `name` table chapter describes for
//! instances: the PostScript prefix (name ID 25, else the default name up to its hyphen), a hyphen
//! and the style without spaces ("Montserrat-Black", "Montserrat-BlackItalic").

/// Longest PostScript name written (OpenType limits name ID 6 to 63 characters).
const MAX_PS_NAME: usize = 63;

pub(crate) fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    let b = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([*b.first()?, *b.get(1)?]))
}

pub(crate) fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    let b = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([*b.first()?, *b.get(1)?, *b.get(2)?, *b.get(3)?]))
}

/// One `name` table record: platform, encoding, language, name id and its string bytes.
struct NameRecord {
    platform: u16,
    encoding: u16,
    language: u16,
    name_id: u16,
    bytes: Vec<u8>,
}

/// The records of a format 0 `name` table; None for other formats or a damaged table.
fn name_records(table: &[u8]) -> Option<Vec<NameRecord>> {
    if u16_at(table, 0)? != 0 {
        return None;
    }
    let count = usize::from(u16_at(table, 2)?);
    let strings = usize::from(u16_at(table, 4)?);
    let mut records = Vec::with_capacity(count);
    for i in 0..count {
        let at = 6 + i * 12;
        let (len, off) = (usize::from(u16_at(table, at + 8)?), usize::from(u16_at(table, at + 10)?));
        let start = strings.checked_add(off)?;
        records.push(NameRecord {
            platform: u16_at(table, at)?,
            encoding: u16_at(table, at + 2)?,
            language: u16_at(table, at + 4)?,
            name_id: u16_at(table, at + 6)?,
            bytes: table.get(start..start.checked_add(len)?)?.to_vec(),
        });
    }
    Some(records)
}

/// A record's string: UTF-16BE on the Unicode and Windows platforms, ASCII-compatible otherwise.
fn record_text(r: &NameRecord) -> String {
    if matches!(r.platform, 0 | 3) {
        let units: Vec<u16> = r.bytes.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
        String::from_utf16_lossy(&units)
    } else {
        r.bytes.iter().map(|&b| if b.is_ascii() { char::from(b) } else { '?' }).collect()
    }
}

/// The first usable string with `name_id` (Windows English first).
fn find_name(records: &[NameRecord], name_id: u16) -> Option<String> {
    let mut cands: Vec<&NameRecord> = records.iter().filter(|r| r.name_id == name_id).collect();
    cands.sort_by_key(|r| !(r.platform == 3 && r.language == 0x409));
    cands.into_iter().map(record_text).find(|s| !s.trim().is_empty())
}

/// PostScript-safe characters of `s` (printable ASCII other than spaces and `[](){}<>/%`).
fn ps_chars(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_graphic() && !"[](){}<>/%".contains(*c)).collect()
}

/// The instance's PostScript name: `prefix-Style`, axis settings in braces as `_<value><tag>`.
fn instance_ps_name(records: &[NameRecord], style: &str) -> Option<String> {
    let prefix = find_name(records, 25).or_else(|| find_name(records, 6).map(|n| n.split('-').next().unwrap_or_default().to_string()))?;
    let prefix = ps_chars(&prefix);
    if prefix.is_empty() {
        return None;
    }
    let base = deckcraft_fonts::base_style(style);
    let mut suffix = ps_chars(base);
    if let Some(open) = style.find('{') {
        for kv in style.get(open + 1..).unwrap_or_default().trim_end_matches('}').split(',') {
            if let Some((tag, value)) = kv.split_once(':') {
                suffix.push_str(&format!("_{}{}", ps_chars(value), ps_chars(tag)));
            }
        }
    }
    if suffix.is_empty() {
        suffix.push_str("Regular");
    }
    let mut name = format!("{prefix}-{suffix}");
    name.truncate(MAX_PS_NAME);
    Some(name)
}

/// A format 0 `name` table holding `records`, sorted as the format requires.
fn build_name_table(mut records: Vec<NameRecord>) -> Option<Vec<u8>> {
    records.sort_by_key(|r| (r.platform, r.encoding, r.language, r.name_id));
    let count = u16::try_from(records.len()).ok()?;
    let strings_at = u16::try_from(6 + records.len() * 12).ok()?;
    let mut head = Vec::new();
    let mut strings: Vec<u8> = Vec::new();
    head.extend_from_slice(&0u16.to_be_bytes());
    head.extend_from_slice(&count.to_be_bytes());
    head.extend_from_slice(&strings_at.to_be_bytes());
    for r in &records {
        let len = u16::try_from(r.bytes.len()).ok()?;
        let off = u16::try_from(strings.len()).ok()?;
        for v in [r.platform, r.encoding, r.language, r.name_id, len, off] {
            head.extend_from_slice(&v.to_be_bytes());
        }
        strings.extend_from_slice(&r.bytes);
    }
    head.extend_from_slice(&strings);
    Some(head)
}

pub(crate) fn table_checksum(table: &[u8]) -> u32 {
    table.chunks(4).fold(0u32, |sum, c| {
        let mut w = [0u8; 4];
        for (d, s) in w.iter_mut().zip(c) {
            *d = *s;
        }
        sum.wrapping_add(u32::from_be_bytes(w))
    })
}

/// A copy of the single-font file `data` whose PostScript name is the `style` instance's, or None
/// when the file is a collection, has no format 0 `name` table, or already carries that name.
/// The new `name` table is appended and the table directory points at it.
pub(crate) fn renamed(data: &[u8], index: u32, style: &str) -> Option<Vec<u8>> {
    if index != 0 || data.get(0..4)? == b"ttcf" {
        return None;
    }
    let num_tables = usize::from(u16_at(data, 4)?);
    let dir = (0..num_tables).map(|i| 12 + i * 16).find(|&at| data.get(at..at + 4) == Some(b"name".as_slice()))?;
    let (off, len) = (usize::try_from(u32_at(data, dir + 8)?).ok()?, usize::try_from(u32_at(data, dir + 12)?).ok()?);
    let records = name_records(data.get(off..off.checked_add(len)?)?)?;
    let name = instance_ps_name(&records, style)?;
    if find_name(&records, 6).as_deref() == Some(name.as_str()) {
        return None;
    }
    let mut records: Vec<NameRecord> = records.into_iter().filter(|r| r.name_id != 6).collect();
    records.push(NameRecord { platform: 1, encoding: 0, language: 0, name_id: 6, bytes: name.as_bytes().to_vec() });
    records.push(NameRecord {
        platform: 3,
        encoding: 1,
        language: 0x409,
        name_id: 6,
        bytes: name.encode_utf16().flat_map(u16::to_be_bytes).collect(),
    });
    let new_table = build_name_table(records)?;
    let mut out = Vec::new();
    out.try_reserve_exact(data.len().checked_add(new_table.len())?.checked_add(4)?).ok()?;
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
    let at = u32::try_from(out.len()).ok()?;
    let new_len = u32::try_from(new_table.len()).ok()?;
    let checksum = table_checksum(&new_table);
    out.extend_from_slice(&new_table);
    out.resize(out.len().next_multiple_of(4), 0);
    for (pos, value) in [(dir + 4, checksum), (dir + 8, at), (dir + 12, new_len)] {
        out.get_mut(pos..pos + 4)?.copy_from_slice(&value.to_be_bytes());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(platform: u16, name_id: u16, text: &str) -> NameRecord {
        let bytes = if platform == 3 { text.encode_utf16().flat_map(u16::to_be_bytes).collect() } else { text.as_bytes().to_vec() };
        NameRecord { platform, encoding: if platform == 3 { 1 } else { 0 }, language: if platform == 3 { 0x409 } else { 0 }, name_id, bytes }
    }

    #[test]
    fn instance_names_follow_the_postscript_prefix() {
        let records = vec![record(3, 6, "Sample-Thin")];
        assert_eq!(instance_ps_name(&records, "Black").as_deref(), Some("Sample-Black"));
        assert_eq!(instance_ps_name(&records, "Black Italic").as_deref(), Some("Sample-BlackItalic"));
        assert_eq!(instance_ps_name(&records, "Italic {wght:900}").as_deref(), Some("Sample-Italic_900wght"));
        let records = vec![record(3, 6, "Sample-Thin"), record(1, 25, "SampleVar")];
        assert_eq!(instance_ps_name(&records, "Bold").as_deref(), Some("SampleVar-Bold"));
    }

    #[test]
    fn a_built_name_table_reads_back() {
        let table = build_name_table(vec![record(3, 6, "A-B"), record(1, 6, "A-B"), record(3, 1, "A")]).unwrap_or_default();
        let back = name_records(&table).unwrap_or_default();
        assert_eq!(back.len(), 3);
        assert_eq!(find_name(&back, 6).as_deref(), Some("A-B"));
        assert!(back.windows(2).all(|w| (w[0].platform, w[0].name_id) <= (w[1].platform, w[1].name_id)));
    }

    #[test]
    fn damaged_or_collection_files_are_left_alone() {
        assert!(renamed(b"ttcf\0\0\0\0", 0, "Black").is_none());
        assert!(renamed(&[0, 1, 0, 0, 0, 9], 0, "Black").is_none());
        assert!(renamed(&[], 0, "Black").is_none());
        assert!(renamed(&[0, 1, 0, 0], 1, "Black").is_none());
    }
}
