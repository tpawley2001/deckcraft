//! Slide and master names: the `SlideNameAtom` ([MS-PPT] 2.5.17), a `CString` with instance 3.

use crate::record::Rec;

/// `RT_CString`.
const CSTRING: u16 = 0x0FBA;
/// The `CString` instance that marks a slide name.
const NAME_INSTANCE: u16 = 3;
/// Longest name kept, in UTF-16 code units.
const MAX_UNITS: usize = 1024;

/// The name a slide or main master container gives itself, if any.
pub(crate) fn slide_name(container: &Rec) -> Option<String> {
    let atom = container.children().find(|r| r.kind == CSTRING && r.instance == NAME_INSTANCE)?;
    let units: Vec<u16> = atom.data.chunks_exact(2).take(MAX_UNITS).filter_map(|c| <[u8; 2]>::try_from(c).ok()).map(u16::from_le_bytes).collect();
    let name = String::from_utf16_lossy(&units);
    let name = name.trim_end_matches('\0');
    if name.trim().is_empty() { None } else { Some(name.to_string()) }
}

#[cfg(test)]
#[path = "tests_names.rs"]
mod tests;
