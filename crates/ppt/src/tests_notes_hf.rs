//! Header & footer on slides, single slides and notes pages, and the automatic date format:
//! the document's `SlideHeadersFootersContainer` (instance 3), a slide's own
//! `PerSlideHeadersFootersContainer` (instance 0 inside the SlideContainer, [MS-PPT] 2.5.16) and the
//! `NotesHeadersFootersContainer` (instance 4, [MS-PPT] 2.4.15.6); `formatId` ([MS-PPT] 2.4.15.2).
#![allow(clippy::unwrap_used)]

use super::{HAS_DATE, HAS_FOOTER, HAS_SLIDE_NUMBER, HAS_USER_DATE, hf, import, slide, streams_with};
use crate::doc::rt;
use crate::record::build::{atom, container};
use crate::tests::{anchor, fsp, master_with, placeholder, streams_with_master, text_box};
use deckcraft_model::text::RunKind;
use deckcraft_model::{PhType, Presentation, Shape};

const HAS_TODAY_DATE: u16 = 1 << 1;
const HAS_HEADER: u16 = 1 << 4;

/// A container record with `child` appended (its length field grows by the child's size).
fn with_child(mut rec: Vec<u8>, child: &[u8]) -> Vec<u8> {
    let len = u32::from_le_bytes(rec[4..8].try_into().unwrap()) + u32::try_from(child.len()).unwrap();
    rec[4..8].copy_from_slice(&len.to_le_bytes());
    rec.extend_from_slice(child);
    rec
}

fn import_slide(slide_record: Vec<u8>, doc_extra: &[Vec<u8>]) -> Presentation {
    let (cu, doc, pics) = streams_with(0xE391_C05F, slide_record, doc_extra);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A main master placeholder of PlaceholderEnum `kind` ([MS-PPT] 2.13.21).
fn master_ph(spid: u32, kind: u8, a: (i16, i16, i16, i16)) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &ph_field(kind))])
}

/// The field record PowerPoint stores for the "*" of a master placeholder of `kind`: date, footer or
/// slide number at character 0.
fn ph_field(kind: u8) -> Vec<Vec<u8>> {
    let rec = match kind {
        0x07 => rt::GENERIC_DATE_MC,
        0x08 => rt::SLIDE_NUMBER_MC,
        0x09 => rt::FOOTER_MC,
        _ => return vec![],
    };
    vec![atom(rec, 0, &0u32.to_le_bytes())]
}

/// [`import_slide`] with a main master storing the date, footer and slide number placeholders.
fn import_slide_with_footer_master(slide_record: Vec<u8>, doc_extra: &[Vec<u8>]) -> Presentation {
    let master = master_with(&[
        master_ph(1030, 0x07, (4100, 300, 1500, 4250)),
        master_ph(1031, 0x09, (4100, 3500, 5400, 4250)),
        master_ph(1032, 0x08, (4100, 5450, 5700, 4250)),
    ]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide_record, doc_extra);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// A HeadersFootersContainer with an explicit formatId.
fn hf_format(instance: u16, format_id: i16, flags: u16) -> Vec<u8> {
    let mut a = format_id.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    crate::record::build::container(0x0FD9, instance, &[atom(0x0FDA, 0, &a)])
}

fn find(shapes: &[Shape], kind: PhType) -> Option<&Shape> {
    shapes.iter().find(|s| s.ph_type() == Some(kind))
}

fn text(s: &Shape) -> String {
    s.text.as_ref().map(|t| t.text()).unwrap_or_default()
}

fn field(s: &Shape) -> Option<String> {
    s.text.as_ref()?.paragraphs.iter().flat_map(|p| &p.runs).find_map(|r| match &r.kind {
        RunKind::Field { field } => Some(field.clone()),
        _ => None,
    })
}

fn footer_kinds(shapes: &[Shape]) -> Vec<PhType> {
    let mut v: Vec<PhType> =
        shapes.iter().filter_map(Shape::ph_type).filter(|k| matches!(k, PhType::Date | PhType::Footer | PhType::SlideNum | PhType::Header)).collect();
    v.sort_by_key(|k| format!("{k:?}"));
    v
}

/// Guard: no header/footer records, no footer row on the slide and nothing extra on the notes page.
#[test]
fn without_records_slides_and_notes_get_no_footer_row() {
    let p = import(&[]);
    assert_eq!(footer_kinds(&p.slides[0].shapes), vec![]);
    assert_eq!(footer_kinds(&p.slides[0].notes_shapes).into_iter().filter(|k| *k != PhType::SlideNum).count(), 0);
}

/// The document's settings put date, footer and slide number placeholders on the slide, positioned by the master.
#[test]
fn document_settings_show_on_the_slide() {
    let p = import_slide_with_footer_master(
        slide(),
        &[hf(3, HAS_DATE | HAS_USER_DATE | HAS_SLIDE_NUMBER | HAS_FOOTER, Some("Quarterly review"), Some("1 March 2001"))],
    );
    let s = &p.slides[0];
    assert_eq!(footer_kinds(&s.shapes), vec![PhType::Date, PhType::Footer, PhType::SlideNum]);
    let footer = find(&s.shapes, PhType::Footer).unwrap();
    assert_eq!(text(footer), "Quarterly review");
    assert!(footer.xfrm.is_none(), "inherits the master's position");
    let master_footer = p.masters[0].shapes.iter().find(|m| m.ph_type() == Some(PhType::Footer)).unwrap();
    assert_eq!(footer.ph.as_ref().unwrap().idx, master_footer.ph.as_ref().unwrap().idx);
    let date = find(&s.shapes, PhType::Date).unwrap();
    assert_eq!(text(date), "1 March 2001");
    assert_eq!(field(date), None, "a fixed date is plain text");
    assert_eq!(field(find(&s.shapes, PhType::SlideNum).unwrap()).as_deref(), Some("slidenum"));
    // Notes pages are not affected by the slides' settings.
    assert_eq!(footer_kinds(&s.notes_shapes).into_iter().filter(|k| *k != PhType::SlideNum).count(), 0);
}

/// An automatic date is a date field; flags that are off add nothing.
#[test]
fn automatic_date_only() {
    let p = import_slide_with_footer_master(slide(), &[hf(3, HAS_DATE, Some("unused"), Some("2 April 2002"))]);
    let s = &p.slides[0];
    assert_eq!(footer_kinds(&s.shapes), vec![PhType::Date]);
    assert_eq!(field(find(&s.shapes, PhType::Date).unwrap()).as_deref(), Some("datetime1"));
}

/// A slide's own container (instance 0 inside the SlideContainer) wins over the document's.
#[test]
fn a_single_slide_keeps_its_own_settings() {
    let own = hf(0, HAS_FOOTER, Some("Only this slide"), None);
    let p = import_slide_with_footer_master(with_child(slide(), &own), &[hf(3, HAS_SLIDE_NUMBER | HAS_FOOTER, Some("Every slide"), None)]);
    let s = &p.slides[0];
    assert_eq!(footer_kinds(&s.shapes), vec![PhType::Footer]);
    assert_eq!(text(find(&s.shapes, PhType::Footer).unwrap()), "Only this slide");
    // The deck-wide settings are still the document's.
    assert_eq!(p.header_footer.footer_text, "Every slide");
}

/// A slide whose own container turns everything off shows no footer row.
#[test]
fn a_single_slide_can_hide_the_footer_row() {
    let own = hf(0, 0, None, None);
    let p = import_slide(with_child(slide(), &own), &[hf(3, HAS_DATE | HAS_SLIDE_NUMBER | HAS_FOOTER, Some("Every slide"), None)]);
    assert_eq!(footer_kinds(&p.slides[0].shapes), vec![]);
}

/// The notes container (instance 4) gives notes pages their header, footer and date; slides stay bare.
#[test]
fn notes_pages_get_header_footer_and_date() {
    let p = import(&[hf_notes(HAS_HEADER | HAS_FOOTER | HAS_DATE | HAS_USER_DATE, "Notes header", "Notes footer", "5 May 2005")]);
    let s = &p.slides[0];
    assert_eq!(text(find(&s.notes_shapes, PhType::Header).unwrap()), "Notes header");
    assert_eq!(text(find(&s.notes_shapes, PhType::Footer).unwrap()), "Notes footer");
    assert_eq!(text(find(&s.notes_shapes, PhType::Date).unwrap()), "5 May 2005");
    assert_eq!(s.notes.text(), "Say hello\nThen wave");
    assert_eq!(footer_kinds(&s.shapes), vec![]);
}

fn hf_notes(flags: u16, header: &str, footer: &str, user_date: &str) -> Vec<u8> {
    let mut a = 0i16.to_le_bytes().to_vec();
    a.extend_from_slice(&flags.to_le_bytes());
    let u = |s: &str| super::super::utf16(s);
    crate::record::build::container(
        0x0FD9,
        4,
        &[atom(0x0FDA, 0, &a), atom(0x0FBA, 0, &u(user_date)), atom(0x0FBA, 1, &u(header)), atom(0x0FBA, 2, &u(footer))],
    )
}

/// formatId n is the dialog's (n+1)th date format, used only with fHasTodayDate; 13 reads as 0.
#[test]
fn automatic_date_format_is_mapped() {
    for (format_id, today, want) in [
        (0i16, true, "datetime1"),
        (2, true, "datetime3"),
        (7, true, "datetime8"),
        (12, true, "datetime13"),
        (13, true, "datetime1"),
        (5, false, "datetime1"),
    ] {
        let flags = HAS_DATE | if today { HAS_TODAY_DATE } else { 0 };
        let p = import_slide_with_footer_master(slide(), &[hf_format(3, format_id, flags)]);
        assert_eq!(p.header_footer.date_format, want, "formatId {format_id} today {today}");
        assert_eq!(field(find(&p.slides[0].shapes, PhType::Date).unwrap()).as_deref(), Some(want), "formatId {format_id}");
    }
}
