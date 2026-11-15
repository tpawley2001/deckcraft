//! A `.ppt` last saved by PowerPoint 2007 or later carries its master's text styles as DrawingML in
//! a `RoundTripOArtTextStyles12Atom` (record type 0x0423, a child of the `MainMasterContainer`,
//! [MS-PPT] 2.3.? "RoundTripMainMasterRecord"): a zip package whose `drs/slideMasters/slideMaster1.xml`
//! holds `<p:txStyles>` (ECMA-376 19.3.1.51). PowerPoint uses that kerning, not its legacy default:
//! where a level's `a:defRPr` has no `kern` attribute the text is NOT pair-kerned.
//!
//! Measured in PowerPoint's PDF export of three such decks (title and body levels without `kern`,
//! other-style levels `kern="1200"`): words after "A " / "P " sit 1.0-1.7 pt further right than
//! kerned Arial puts them, and words holding kern pairs ("To", "Av", "y.") are 5-6 % of an em wider
//! than kerned; decks without the atom match the kerned widths.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::TextBody;

use super::{MASTER_ID, anchor, drawing, fsp, master, placeholder, slide_atom, streams_with_master, text_box};
use crate::doc::rt;
use crate::record::build::{atom, container};

/// `<p:txStyles>` with every title and body level unkerned and every other level kerned from 12 pt.
fn tx_styles() -> String {
    let lvl = |n: u8, kern: &str| format!(r#"<a:lvl{n}pPr algn="l"><a:defRPr sz="2400"{kern}><a:latin typeface="Arial"/></a:defRPr></a:lvl{n}pPr>"#);
    let levels = |kern: &str| (1..=9).map(|n| lvl(n, kern)).collect::<String>();
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<p:txStyles xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
            "<p:titleStyle>{t}</p:titleStyle><p:bodyStyle>{b}</p:bodyStyle>",
            r#"<p:otherStyle><a:defPPr><a:defRPr lang="en-US"/></a:defPPr>{o}</p:otherStyle></p:txStyles>"#
        ),
        t = levels(""),
        b = levels(""),
        o = levels(r#" kern="1200""#)
    )
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// A minimal zip archive of `(name, data)` entries, stored (method 0) or raw-deflated (method 8).
fn zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    let (mut out, mut central) = (vec![], vec![]);
    for (name, data) in entries {
        let body = if deflate { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
        let method: u16 = if deflate { 8 } else { 0 };
        let offset = u32::try_from(out.len()).unwrap();
        let (crc, csize, usize_) = (crc32(data), u32::try_from(body.len()).unwrap(), u32::try_from(data.len()).unwrap());
        let nlen = u16::try_from(name.len()).unwrap();
        let mut common = vec![];
        common.extend_from_slice(&20u16.to_le_bytes()); // version needed
        common.extend_from_slice(&0u16.to_le_bytes()); // flags
        common.extend_from_slice(&method.to_le_bytes());
        common.extend_from_slice(&[0, 0, 0x21, 0]); // time, date
        common.extend_from_slice(&crc.to_le_bytes());
        common.extend_from_slice(&csize.to_le_bytes());
        common.extend_from_slice(&usize_.to_le_bytes());
        common.extend_from_slice(&nlen.to_le_bytes());
        common.extend_from_slice(&0u16.to_le_bytes()); // extra length
        out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        out.extend_from_slice(&common);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&body);
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&common);
        central.extend_from_slice(&[0; 6]); // comment len, disk number, internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }
    let (cd_offset, cd_len) = (u32::try_from(out.len()).unwrap(), u32::try_from(central.len()).unwrap());
    let n = u16::try_from(entries.len()).unwrap();
    out.extend_from_slice(&central);
    out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(&cd_len.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// The test master with `child` appended to the `MainMaster` container.
fn master_plus(child: &[u8]) -> Vec<u8> {
    let mut m = master();
    m.extend_from_slice(child);
    let len = u32::try_from(m.len() - 8).unwrap();
    m[4..8].copy_from_slice(&len.to_le_bytes());
    m
}

/// A slide with a title placeholder, a body placeholder and a plain text box; the master carries
/// the round-trip text styles when `atom_zip` is given.
fn import(atom_zip: Option<Vec<u8>>) -> deckcraft_model::Presentation {
    let title =
        container(rt::SP_CONTAINER, 0, &[fsp(1, 2049, 0xA00), anchor(400, 500, 5260, 1200), placeholder(0x0D), text_box(0, "To Travel", &[])]);
    let body = container(rt::SP_CONTAINER, 0, &[fsp(1, 2050, 0xA00), anchor(400, 1300, 5260, 3000), placeholder(0x0E), text_box(1, "NASA Way", &[])]);
    let note = container(rt::SP_CONTAINER, 0, &[fsp(202, 2051, 0xA00), anchor(400, 3100, 5260, 3600), text_box(4, "AVA Today", &[])]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing(None, &[title, body, note])]);
    let master_record = match atom_zip {
        Some(z) => master_plus(&atom(0x0423, 0, &z)),
        None => master(),
    };
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master_record, slide, &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn package(deflate: bool) -> Vec<u8> {
    let types =
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#;
    let xml = tx_styles();
    zip(&[("[Content_Types].xml", types), ("drs/slideMasters/slideMaster1.xml", xml.as_bytes())], deflate)
}

fn text(p: &deckcraft_model::Presentation, i: usize) -> &TextBody {
    p.slides[0].shapes[i].text.as_ref().unwrap()
}

/// Kerning is off when the threshold is absent or zero (`RunProps::kern`).
fn off(k: Option<f64>) -> bool {
    k.is_none_or(|k| k <= 0.0)
}

fn check_unkerned_title_and_body(p: &deckcraft_model::Presentation) {
    let m = &p.masters[0];
    for (name, ls) in [("title", &m.title_style), ("body", &m.body_style)] {
        for (i, l) in ls.levels.iter().enumerate() {
            if let Some(l) = l {
                assert!(off(l.run.kern), "{name} style level {}: kern {:?}, want none", i + 1, l.run.kern);
            }
        }
    }
    for (i, what) in [(0, "title placeholder"), (1, "body placeholder")] {
        for r in &text(p, i).paragraphs[0].runs {
            assert!(off(r.props.kern), "{what} run {:?}: kern {:?}, want none", r.text, r.props.kern);
        }
    }
}

#[test]
fn round_trip_styles_without_kern_turn_title_and_body_kerning_off() {
    check_unkerned_title_and_body(&import(Some(package(false))));
}

#[test]
fn deflated_round_trip_package_is_read_too() {
    // PowerPoint writes the package deflated; both entry methods must be understood.
    check_unkerned_title_and_body(&import(Some(package(true))));
}

#[test]
fn other_style_kern_is_kept_for_text_boxes() {
    let p = import(Some(package(true)));
    for r in &text(&p, 2).paragraphs[0].runs {
        let k = r.props.kern.or_else(|| p.masters[0].other_style.levels.first().and_then(Option::as_ref).and_then(|l| l.run.kern));
        assert_eq!(k, Some(12.0), "text box run {:?}", r.text);
    }
}

#[test]
fn without_the_atom_legacy_text_keeps_powerpoints_default_kerning() {
    // Guard: decks saved by PowerPoint 97-2003 have no round-trip styles and stay kerned from 12 pt.
    let p = import(None);
    for i in 0..3 {
        for r in &text(&p, i).paragraphs[0].runs {
            assert_eq!(r.props.kern, Some(12.0), "shape {i} run {:?}", r.text);
        }
    }
}

#[test]
fn a_broken_package_is_ignored() {
    // Guard: an atom that is not a readable zip changes nothing (and never panics).
    let p = import(Some(b"PK\x03\x04 not really a zip".to_vec()));
    assert_eq!(text(&p, 0).paragraphs[0].runs[0].props.kern, Some(12.0));
}
