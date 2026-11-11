//! File ▸ Properties of a `.ppt`: the `\u{5}SummaryInformation` and `\u{5}DocumentSummaryInformation`
//! property set streams ([MS-OLEPS] 2.21) fill `Presentation::props`.
#![allow(clippy::unwrap_used)]

use super::streams;
use crate::cfb::build;

const PLAIN: u32 = 0xE391_C05F;
const FMTID_SI: [u8; 16] = [0xE0, 0x85, 0x9F, 0xF2, 0xF9, 0x4F, 0x68, 0x10, 0xAB, 0x91, 0x08, 0x00, 0x2B, 0x27, 0xB3, 0xD9];
const FMTID_DSI: [u8; 16] = [0x02, 0xD5, 0xCD, 0xD5, 0x9C, 0x2E, 0x1B, 0x10, 0x93, 0x97, 0x08, 0x00, 0x2B, 0x2C, 0xF9, 0xAE];

enum V<'a> {
    I2(i16),
    Lpstr(&'a [u8]),
    Filetime(u64),
}

/// One property set stream with a single section: `props` as (PID, value).
fn property_set(fmtid: [u8; 16], props: &[(u32, V)]) -> Vec<u8> {
    let mut values: Vec<Vec<u8>> = Vec::new();
    for (_, v) in props {
        let mut b = Vec::new();
        match v {
            V::I2(x) => {
                b.extend(2u16.to_le_bytes());
                b.extend(0u16.to_le_bytes());
                b.extend(x.to_le_bytes());
                b.extend([0, 0]);
            }
            V::Lpstr(s) => {
                b.extend(0x1Eu16.to_le_bytes());
                b.extend(0u16.to_le_bytes());
                b.extend(((s.len() + 1) as u32).to_le_bytes());
                b.extend(*s);
                b.push(0);
                while b.len() % 4 != 0 {
                    b.push(0);
                }
            }
            V::Filetime(t) => {
                b.extend(0x40u16.to_le_bytes());
                b.extend(0u16.to_le_bytes());
                b.extend(t.to_le_bytes());
            }
        }
        values.push(b);
    }
    let head = 8 + 8 * props.len();
    let mut section = Vec::new();
    let total: usize = head + values.iter().map(Vec::len).sum::<usize>();
    section.extend((total as u32).to_le_bytes());
    section.extend((props.len() as u32).to_le_bytes());
    let mut off = head;
    for ((pid, _), v) in props.iter().zip(&values) {
        section.extend(pid.to_le_bytes());
        section.extend((off as u32).to_le_bytes());
        off += v.len();
    }
    for v in &values {
        section.extend(v);
    }
    let mut s = Vec::new();
    s.extend([0xFE, 0xFF]); // byte order
    s.extend(0u16.to_le_bytes()); // version
    s.extend(0x0002_0105u32.to_le_bytes()); // system identifier
    s.extend([0u8; 16]); // CLSID
    s.extend(1u32.to_le_bytes());
    s.extend(fmtid);
    s.extend(48u32.to_le_bytes());
    s.extend(section);
    s
}

fn import_with(extra: &[(&str, &[u8])]) -> deckcraft_model::Presentation {
    let (cu, doc, pics) = streams(PLAIN);
    let mut all: Vec<(&str, &[u8])> = vec![("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)];
    all.extend_from_slice(extra);
    crate::import(&build(&all)).unwrap()
}

fn summary_cp1252() -> Vec<u8> {
    property_set(
        FMTID_SI,
        &[
            (1, V::I2(1252)),
            (2, V::Lpstr(b"PowerPoint Presentation")),
            (3, V::Lpstr(b"Q3")),
            (4, V::Lpstr(b"Booz Allen User")),
            (5, V::Lpstr(b"a;b")),
            (6, V::Lpstr(b"Caf\xE9")),
            (8, V::Lpstr(b"Y M")),
            (9, V::Lpstr(b"365")),
            (12, V::Filetime(126_731_157_790_000_000)),
            (13, V::Filetime(126_960_941_980_000_000)),
        ],
    )
}

#[test]
fn summary_and_document_summary_fill_the_properties() {
    let si = summary_cp1252();
    let dsi = property_set(FMTID_DSI, &[(1, V::I2(1252)), (2, V::Lpstr(b"Briefing")), (15, V::Lpstr(b"Booz Allen Hamilton"))]);
    let p = import_with(&[("\u{5}SummaryInformation", &si), ("\u{5}DocumentSummaryInformation", &dsi)]);
    assert_eq!(p.slides.len(), 1);
    let props = &p.props;
    assert_eq!(props.title, "PowerPoint Presentation");
    assert_eq!(props.subject, "Q3");
    assert_eq!(props.author, "Booz Allen User");
    assert_eq!(props.keywords, "a;b");
    assert_eq!(props.comments, "Café");
    assert_eq!(props.last_modified_by, "Y M");
    assert_eq!(props.revision, 365);
    assert_eq!(props.created, "2002-08-06T13:56:19Z");
    assert_eq!(props.modified, "2003-04-29T12:49:58Z");
    assert_eq!(props.category, "Briefing");
    assert_eq!(props.company, "Booz Allen Hamilton");
}

#[test]
fn codepage_1200_strings_are_utf16() {
    let title: Vec<u8> = "Über".encode_utf16().flat_map(u16::to_le_bytes).collect();
    // VT_LPSTR in a codepage-1200 set holds UTF-16LE; the builder adds one NUL byte, so add the second.
    let mut t = title.clone();
    t.push(0);
    let si = property_set(FMTID_SI, &[(1, V::I2(1200)), (2, V::Lpstr(&t))]);
    let p = import_with(&[("\u{5}SummaryInformation", &si)]);
    assert_eq!(p.props.title, "Über");
}

#[test]
fn without_property_streams_the_properties_stay_empty() {
    let p = import_with(&[]);
    assert_eq!(p.slides.len(), 1);
    assert_eq!(p.props, deckcraft_model::Properties::default());
}

#[test]
fn damaged_property_streams_are_ignored() {
    let si = summary_cp1252();
    for bad in [si[..60].to_vec(), {
        let mut b = si.clone();
        b[0] = 0x00; // wrong byte order
        b
    }] {
        let p = import_with(&[("\u{5}SummaryInformation", &bad)]);
        assert_eq!(p.slides.len(), 1);
        assert_eq!(p.props, deckcraft_model::Properties::default());
    }
}
