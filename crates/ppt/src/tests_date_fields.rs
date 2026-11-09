//! .ppt date fields in text: `DateTimeMCAtom` (0x0FF7: position, format index) and
//! `GenericDateMCAtom` (0x0FF8: the slide's header/footer date format), [MS-PPT] 2.9.
#![allow(clippy::unwrap_used)]

use super::{MASTER_ID, anchor, drawing, fsp, slide_atom, streams_with, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};
use deckcraft_model::Presentation;
use deckcraft_model::text::RunKind;

const DATETIME_MC: u16 = 0x0FF7;
const GENERIC_DATE_MC: u16 = 0x0FF8;

/// A slide holding one text box "Today: *" whose star is the given field record.
fn import_with(field_record: Vec<u8>, doc_extra: &[Vec<u8>]) -> Presentation {
    let tb = container(rt::SP_CONTAINER, 0, &[fsp(202, 3001, 0xA00), anchor(1000, 500, 4000, 1400), text_box(4, "Today: *", &[field_record])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[tb])]);
    let (cu, doc, pics) = streams_with(0xE391_C05F, slide, doc_extra);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// The field of the text box that starts "Today:".
fn date_field(p: &Presentation) -> Option<String> {
    let shape = p.slides[0].shapes.iter().find(|s| s.text.as_ref().is_some_and(|t| t.text().starts_with("Today:")))?;
    shape.text.as_ref()?.paragraphs.iter().flat_map(|p| &p.runs).find_map(|r| match &r.kind {
        RunKind::Field { field } => Some(field.clone()),
        _ => None,
    })
}

fn datetime_mc(index: u8) -> Vec<u8> {
    let mut b = 7u32.to_le_bytes().to_vec();
    b.extend_from_slice(&[index, 0, 0, 0]);
    atom(DATETIME_MC, 0, &b)
}

#[test]
fn datetime_index_picks_the_format() {
    for (index, want) in [(0u8, "datetime1"), (3, "datetime4"), (12, "datetime13"), (13, "datetime1"), (255, "datetime1")] {
        assert_eq!(date_field(&import_with(datetime_mc(index), &[])).as_deref(), Some(want), "index {index}");
    }
}

#[test]
fn a_short_datetime_atom_is_the_first_format() {
    let p = import_with(atom(DATETIME_MC, 0, &7u32.to_le_bytes()), &[]);
    assert_eq!(date_field(&p).as_deref(), Some("datetime1"));
}

#[test]
fn generic_date_follows_the_header_footer_format() {
    // Document HeadersFootersContainer (instance 3): formatId 5, fHasDate | fHasTodayDate.
    let mut a = 5i16.to_le_bytes().to_vec();
    a.extend_from_slice(&0x0003u16.to_le_bytes());
    let hf = container(0x0FD9, 3, &[atom(0x0FDA, 0, &a)]);
    let p = import_with(atom(GENERIC_DATE_MC, 0, &7u32.to_le_bytes()), &[hf]);
    assert_eq!(date_field(&p).as_deref(), Some("datetime6"));
}

#[test]
fn generic_date_without_settings_is_the_first_format() {
    let p = import_with(atom(GENERIC_DATE_MC, 0, &7u32.to_le_bytes()), &[]);
    assert_eq!(date_field(&p).as_deref(), Some("datetime1"));
}
