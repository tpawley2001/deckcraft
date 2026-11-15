//! Shape click / hover actions read from `MouseClickInteractiveInfoContainer` /
//! `MouseOverInteractiveInfoContainer` ([MS-PPT] 2.6.10 InteractiveInfoAtom) and the document's
//! `ExObjListContainer` hyperlinks (2.10.1). The deck is the one `super::streams` builds.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::{Action, Hyperlink};

use super::{SLIDE_ID, anchor, drawing, fsp, le32, slide_atom, streams, utf16};
use crate::doc::rt;
use crate::record::Rec;
use crate::record::build::{atom, container};

fn plain() -> deckcraft_model::Presentation {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// Guard: shapes without InteractiveInfo records get no actions.
#[test]
fn shapes_without_actions_have_none() {
    let p = plain();
    for sh in &p.slides[0].shapes {
        assert!(sh.click.is_none() && sh.hover.is_none());
    }
}

/// A `CString` record.
fn cstring(instance: u16, s: &str) -> Vec<u8> {
    atom(rt::CSTRING, instance, &utf16(s))
}

/// An `InteractiveInfo` container (instance 0 click, 1 hover) with its atom and an optional
/// macro / program / show name.
fn info(instance: u16, action: u8, jump: u8, flags: u8, link_type: u8, link_id: u32, name: Option<&str>) -> Vec<u8> {
    let mut body = le32(&[0, link_id]);
    body.extend_from_slice(&[action, 0, jump, flags, link_type, 0, 0, 0]);
    let mut kids = vec![atom(rt::INTERACTIVE_INFO_ATOM, 0, &body)];
    kids.extend(name.map(|n| cstring(2, n)));
    container(rt::INTERACTIVE_INFO, instance, &kids)
}

/// A rectangle with the given `InteractiveInfo` containers in its client data.
fn shape(spid: u32, infos: &[Vec<u8>]) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(100, 100, 200, 200), container(rt::CLIENT_DATA, 0, infos)])
}

fn hyperlink(id: u32, target: &str, location: &str) -> Vec<u8> {
    container(
        rt::EX_HYPERLINK,
        0,
        &[atom(rt::EX_HYPERLINK_ATOM, 0, &id.to_le_bytes()), cstring(0, "friendly"), cstring(1, target), cstring(3, location)],
    )
}

/// The document's hyperlink list.
fn ex_obj_list() -> Vec<u8> {
    container(
        rt::EX_OBJ_LIST,
        0,
        &[
            atom(0x040A, 0, &10u32.to_le_bytes()),
            hyperlink(1, "http://example.com/", ""),
            hyperlink(2, "http://example.com/a", "part"),
            hyperlink(3, "notes.txt", ""),
            hyperlink(4, "", &format!("{SLIDE_ID},1,Hello")),
            hyperlink(5, "", "999,2,Nowhere"),
            hyperlink(6, "", ""),
        ],
    )
}

/// The `super::streams` deck with `extra` appended to the document container and `shapes` on its
/// slide instead of the usual ones: the stream re-assembled with its persist directory and edit.
fn file_with(extra: &[Vec<u8>], shapes: &[Vec<u8>]) -> Vec<u8> {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let parts: Vec<Rec> = crate::record::Records::new(&doc).collect();
    let mut kids = vec![parts[0].data.to_vec()];
    kids.extend_from_slice(extra);
    let document = container(rt::DOCUMENT, 0, &kids);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, super::MASTER_ID, 0x7), drawing(None, shapes)]);
    let raw = |r: &Rec| doc[r.offset..r.offset + 8 + r.data.len()].to_vec();
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, raw(&parts[1]), slide, raw(&parts[3])] {
        offsets.push(stream.len() as u32);
        stream.extend_from_slice(&part);
    }
    let dir_at = stream.len() as u32;
    let mut dir = vec![1u32 | (4 << 20)];
    dir.extend_from_slice(&offsets);
    stream.extend_from_slice(&atom(rt::PERSIST_DIRECTORY, 0, &le32(&dir)));
    let edit_at = stream.len() as u32;
    let mut edit = le32(&[0, 0x0300_03F4, 0, dir_at, 1, 5]);
    edit.extend_from_slice(&[0; 4]);
    stream.extend_from_slice(&atom(rt::USER_EDIT, 0, &edit));
    let mut cu = cu;
    cu[16..20].copy_from_slice(&edit_at.to_le_bytes());
    crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &stream), ("Pictures", &pics)])
}

/// Import a deck whose slide has one shape per entry, each with the given containers.
fn import(shapes: &[Vec<Vec<u8>>]) -> deckcraft_model::Presentation {
    let shapes: Vec<Vec<u8>> = shapes.iter().enumerate().map(|(i, infos)| shape(2049 + i as u32, infos)).collect();
    crate::import(&file_with(&[ex_obj_list()], &shapes)).unwrap()
}

fn click_actions(shapes: &[Vec<Vec<u8>>]) -> Vec<Option<Action>> {
    let p = import(shapes);
    assert_eq!(p.slides[0].shapes.len(), shapes.len());
    p.slides[0].shapes.iter().map(|s| s.click.as_ref().map(|h| h.action.clone())).collect()
}

#[test]
fn jumps_map_to_slide_navigation() {
    let got = click_actions(&(1..=6).map(|j| vec![info(0, 3, j, 0, 0xFF, 0, None)]).collect::<Vec<_>>());
    let want = [Action::NextSlide, Action::PreviousSlide, Action::FirstSlide, Action::LastSlide, Action::LastViewed, Action::EndShow];
    assert_eq!(got, want.into_iter().map(Some).collect::<Vec<_>>());
    // An unknown jump is no action.
    assert_eq!(click_actions(&[vec![info(0, 3, 9, 0, 0xFF, 0, None)]]), vec![None]);
}

#[test]
fn hyperlinks_map_to_urls_slides_and_navigation() {
    let p = import(&[
        vec![info(0, 4, 0, 0, 8, 1, None)],
        vec![info(0, 4, 0, 0, 8, 2, None)],
        vec![info(0, 4, 0, 0, 10, 3, None)],
        vec![info(0, 4, 0, 0, 7, 4, None)],
        vec![info(0, 4, 0, 0, 0, 6, None)],
        vec![info(0, 4, 0, 0, 1, 6, None)],
        vec![info(0, 4, 0, 0, 2, 6, None)],
        vec![info(0, 4, 0, 0, 3, 6, None)],
    ]);
    let s = &p.slides[0];
    let got: Vec<Option<Action>> = s.shapes.iter().map(|s| s.click.as_ref().map(|h| h.action.clone())).collect();
    assert_eq!(
        got,
        vec![
            Some(Action::Url { url: "http://example.com/".into() }),
            Some(Action::Url { url: "http://example.com/a#part".into() }),
            Some(Action::Url { url: "notes.txt".into() }),
            Some(Action::Slide { slide: s.id }),
            Some(Action::NextSlide),
            Some(Action::PreviousSlide),
            Some(Action::FirstSlide),
            Some(Action::LastSlide),
        ]
    );
}

#[test]
fn programs_macros_custom_shows_and_media() {
    let got = click_actions(&[
        vec![info(0, 2, 0, 0, 0xFF, 0, Some("tool.exe"))],
        vec![info(0, 1, 0, 0, 0xFF, 0, Some("Module1.Go"))],
        vec![info(0, 7, 0, 0x4, 0xFF, 0, Some("Short"))],
        vec![info(0, 7, 0, 0, 0xFF, 0, Some("Long"))],
        vec![info(0, 6, 0, 0, 0xFF, 0, None)],
    ]);
    assert_eq!(
        got,
        vec![
            Some(Action::Program { path: "tool.exe".into() }),
            Some(Action::Macro { name: "Module1.Go".into() }),
            Some(Action::CustomShow { name: "Short".into(), returns: true }),
            Some(Action::CustomShow { name: "Long".into(), returns: false }),
            Some(Action::PlayMedia),
        ]
    );
}

#[test]
fn flags_become_highlight_and_stop_sound() {
    let p = import(&[vec![info(0, 3, 1, 0x1 | 0x2, 0xFF, 0, None)]]);
    let h: &Hyperlink = p.slides[0].shapes[0].click.as_ref().unwrap();
    assert!(h.highlight_click && h.stop_sound);
    assert!(h.tooltip.is_empty());
    let p = import(&[vec![info(0, 3, 1, 0, 0xFF, 0, None)]]);
    let h = p.slides[0].shapes[0].click.as_ref().unwrap();
    assert!(!h.highlight_click && !h.stop_sound);
}

#[test]
fn hover_is_read_apart_from_click() {
    let p = import(&[vec![info(0, 3, 6, 0, 0xFF, 0, None), info(1, 4, 0, 0, 8, 1, None)]]);
    let sh = &p.slides[0].shapes[0];
    assert_eq!(sh.click.as_ref().unwrap().action, Action::EndShow);
    assert_eq!(sh.hover.as_ref().unwrap().action, Action::Url { url: "http://example.com/".into() });
    let p = import(&[vec![info(1, 3, 1, 0, 0xFF, 0, None)]]);
    assert!(p.slides[0].shapes[0].click.is_none());
    assert_eq!(p.slides[0].shapes[0].hover.as_ref().unwrap().action, Action::NextSlide);
}

/// No action, OLE verbs, unknown actions, dangling hyperlink ids, unknown slides and unknown link
/// types are no hyperlink.
#[test]
fn unusable_actions_are_none() {
    let got = click_actions(&[
        vec![info(0, 0, 0, 0, 0xFF, 0, None)],
        vec![info(0, 5, 0, 0, 0xFF, 0, None)],
        vec![info(0, 42, 0, 0, 0xFF, 0, None)],
        vec![info(0, 4, 0, 0, 8, 77, None)],
        vec![info(0, 4, 0, 0, 7, 5, None)],
        vec![info(0, 4, 0, 0, 0xFF, 1, None)],
    ]);
    assert_eq!(got, vec![None; 6]);
    // Without any ExObjList, a hyperlink action has nothing to point at.
    let p = crate::import(&file_with(&[], &[shape(2049, &[info(0, 4, 0, 0, 8, 1, None)])])).unwrap();
    assert!(p.slides[0].shapes[0].click.is_none());
}

/// A truncated InteractiveInfoAtom (recLen 8) is no hyperlink, and never panics.
#[test]
fn a_truncated_atom_is_none() {
    let short = container(rt::INTERACTIVE_INFO, 0, &[atom(rt::INTERACTIVE_INFO_ATOM, 0, &le32(&[0, 1]))]);
    let empty = container(rt::INTERACTIVE_INFO, 0, &[]);
    let p = import(&[vec![short], vec![empty]]);
    assert!(p.slides[0].shapes.iter().all(|s| s.click.is_none()));
}

/// The links survive saving as `.pptx` and opening that again.
#[test]
fn actions_survive_a_pptx_round_trip() {
    let p = import(&[vec![info(0, 4, 0, 0, 8, 1, None)], vec![info(0, 3, 1, 0, 0xFF, 0, None)]]);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Links.pptx", &bytes).unwrap();
    let shapes = &back.slides[0].shapes;
    let action = |name: &str| shapes.iter().find(|s| s.name == name).and_then(|s| s.click.as_ref()).map(|h| h.action.clone());
    let names: Vec<&str> = p.slides[0].shapes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(action(names[0]), Some(Action::Url { url: "http://example.com/".into() }));
    assert_eq!(action(names[1]), Some(Action::NextSlide));
}

/// Numbered paragraphs ([MS-PPT] StyleTextProp9Atom in the ___PPT9 tag).
#[path = "tests_autonum.rs"]
mod autonum;
/// Numbering entry chosen by the text run's pp9rt ([MS-PPT] 2.9.13 CFStyle).
#[path = "tests_autonum_pp9rt.rs"]
mod autonum_pp9rt;
#[path = "tests_autonum_pp9rt_absent.rs"]
mod autonum_pp9rt_absent;
/// Grid spacing from the document's ___PPT10 tag (GridSpacing10Atom).
#[path = "tests_grid_spacing.rs"]
mod grid_spacing;
/// Linked movies and sounds ([MS-PPT] 2.10.4-2.10.33).
#[path = "tests_media.rs"]
mod media;
/// Custom shows and Set Up Slide Show settings ([MS-PPT] 2.6.1, 2.6.2).
#[path = "tests_show.rs"]
mod show;
/// Embedded sounds on transitions and actions ([MS-PPT] 2.4.16).
#[path = "tests_sound.rs"]
mod sound;
/// Custom shows and Set Up Slide Show settings ([MS-PPT] 2.6.1, 2.6.2).
#[path = "tests_show_pen.rs"]
mod tests_show_pen;
/// Text links whose target can't be resolved still draw as links.
#[path = "tests_unresolved_text_links.rs"]
mod tests_unresolved_text_links;
/// Hyperlinked text ranges draw in the hyperlink colour, underlined.
#[path = "tests_text_link_style.rs"]
mod text_link_style;
/// Hyperlinks on text ranges ([MS-PPT] 2.9.56 TextInteractiveInfoInstance).
#[path = "tests_text_links.rs"]
mod text_links;
/// Drawing guides and snap settings ([MS-PPT] 2.4.21).
#[path = "tests_view.rs"]
mod view;
/// Document-level ___PPT9: master numbering and picture bullets.
#[rustfmt::skip]
#[path = "tests_pp9_doc.rs"]
#[allow(clippy::op_ref)] // `&*m.data == PNG` compares slices; kept as written.
mod pp9_doc;
/// Main-master ___PPT9: master picture bullets and numbering.
#[path = "tests_pp9_master.rs"]
#[allow(clippy::op_ref)]
mod pp9_master;

/// An `ExHyperlinkContainer` with only its friendly name (`CString` instance 0), as older
/// PowerPoint versions wrote them ([MS-PPT] 2.10.16): no target (1) or location (3).
fn friendly_only(id: u32, friendly: &str) -> Vec<u8> {
    container(rt::EX_HYPERLINK, 0, &[atom(rt::EX_HYPERLINK_ATOM, 0, &id.to_le_bytes()), cstring(0, friendly)])
}

/// Import a deck whose hyperlink list holds `links` and whose slide has one shape per click
/// action `(link type, exHyperlinkId)`; returns each shape's click action.
fn friendly_actions(links: &[Vec<u8>], clicks: &[(u8, u32)]) -> Vec<Option<Action>> {
    let mut kids = vec![atom(0x040A, 0, &40u32.to_le_bytes())];
    kids.extend_from_slice(links);
    let list = container(rt::EX_OBJ_LIST, 0, &kids);
    let shapes: Vec<Vec<u8>> = clicks.iter().enumerate().map(|(i, &(ty, id))| shape(2049 + i as u32, &[info(0, 4, 0, 0, ty, id, None)])).collect();
    let p = crate::import(&file_with(&[list], &shapes)).unwrap();
    assert_eq!(p.slides[0].shapes.len(), clicks.len());
    p.slides[0].shapes.iter().map(|s| s.click.as_ref().map(|h| h.action.clone())).collect()
}

fn url(u: &str) -> Option<Action> {
    Some(Action::Url { url: u.into() })
}

/// PowerPoint opens the address in the friendly name when the link has no target string.
#[test]
fn friendly_name_only_links_open_their_address() {
    let links = [
        friendly_only(21, "http://www.crl.go.jp/t/team1/APII"),
        friendly_only(22, "ftp://www.nerc.com/pub/x.pdf"),
        friendly_only(23, "pkoehn@fnal.gov"),
        friendly_only(24, "www.thep.lu.se/public_html/manual.html"),
        friendly_only(25, "mailto:someone@example.com"),
        friendly_only(26, "docs/a.html"),
        friendly_only(27, "  "),
        // A real target still wins over the friendly name.
        container(
            rt::EX_HYPERLINK,
            0,
            &[atom(rt::EX_HYPERLINK_ATOM, 0, &28u32.to_le_bytes()), cstring(0, "Click here"), cstring(1, "http://example.org/")],
        ),
    ];
    let got = friendly_actions(&links, &[(8, 21), (8, 22), (8, 23), (8, 24), (8, 25), (10, 26), (8, 27), (8, 28)]);
    assert_eq!(
        got,
        vec![
            url("http://www.crl.go.jp/t/team1/APII"),
            url("ftp://www.nerc.com/pub/x.pdf"),
            url("mailto:pkoehn@fnal.gov"),
            url("http://www.thep.lu.se/public_html/manual.html"),
            url("mailto:someone@example.com"),
            url("docs/a.html"),
            None,
            url("http://example.org/"),
        ]
    );
}

/// Slide jumps (7) and other-presentation links (9) keep display text in the friendly name, not an
/// address: no fallback there.
#[test]
fn friendly_name_fallback_is_only_for_url_links() {
    let links = [friendly_only(31, "Before the Meeting"), friendly_only(32, "www.example.com")];
    assert_eq!(friendly_actions(&links, &[(7, 31), (9, 32)]), vec![None, None]);
}
