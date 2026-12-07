//! End-to-end tests over `.ppt` files built here from records (never files made by PowerPoint).
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::{Align, Bullet, RunKind};
use deckcraft_model::{Background, Fill, PhType, Rgba, ShapeKind};

use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};
use crate::text::tests::{cf_bytes, pf_bytes};

fn le32(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn fopt(entries: &[(u16, u32)]) -> Vec<u8> {
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    atom(rt::FOPT, entries.len() as u16, &b)
}

fn fsp(shape_type: u16, spid: u32, flags: u32) -> Vec<u8> {
    atom(rt::FSP, shape_type, &le32(&[spid, flags]))
}

/// A client anchor in master units: top, left, right, bottom.
fn anchor(t: i16, l: i16, r: i16, b: i16) -> Vec<u8> {
    atom(rt::CLIENT_ANCHOR, 0, &[t, l, r, b].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>())
}

fn text_box(text_type: u32, text: &str, extra: &[Vec<u8>]) -> Vec<u8> {
    let mut kids = vec![atom(rt::TEXT_HEADER, 0, &text_type.to_le_bytes()), atom(rt::TEXT_CHARS, 0, &utf16(text))];
    kids.extend_from_slice(extra);
    container(rt::CLIENT_TEXTBOX, 0, &kids)
}

fn placeholder(kind: u8) -> Vec<u8> {
    container(rt::CLIENT_DATA, 0, &[atom(rt::PLACEHOLDER_ATOM, 0, &[0, 0, 0, 0, kind, 0, 0, 0])])
}

fn drawing(background: Option<Vec<u8>>, shapes: &[Vec<u8>]) -> Vec<u8> {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let mut dg = vec![container(rt::SPGR_CONTAINER, 0, &tree)];
    dg.extend(background);
    container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &dg)])
}

fn solid_background(rgb: u32) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, 1025, 0x400 | 0x800), fopt(&[(prop::FILL_COLOR, rgb), (prop::FILL_BOOLS, 0x0010_0010)])])
}

fn slide_atom(geom: u32, master_id: u32, flags: u16) -> Vec<u8> {
    let mut b = geom.to_le_bytes().to_vec();
    b.extend_from_slice(&[0; 8]);
    b.extend_from_slice(&le32(&[master_id, 0]));
    b.extend_from_slice(&flags.to_le_bytes());
    b.extend_from_slice(&[0; 2]);
    atom(rt::SLIDE_ATOM, 0, &b)
}

/// A master text style with one level: a paragraph and a character exception.
fn master_style(instance: u16, pf: &[u8], cf: &[u8]) -> Vec<u8> {
    atom(rt::TEXT_MASTER_STYLE, instance, &[&1u16.to_le_bytes()[..], pf, cf].concat())
}

const MASTER_ID: u32 = 0x8000_0001;
const SLIDE_ID: u32 = 256;

fn master() -> Vec<u8> {
    master_with(&[])
}

/// [`master`] with extra shapes after its decoration.
fn master_with(extra: &[Vec<u8>]) -> Vec<u8> {
    // Background, text, shadow, title, fill, accent, hyperlink, followed hyperlink.
    let scheme: Vec<u8> = [0xFFFFFFu32, 0x000000, 0x808080, 0x000099, 0x00CC00, 0x0000FF, 0x00FF00, 0xFF0000]
        .iter()
        .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 0])
        .collect();
    let decoration = container(
        rt::SP_CONTAINER,
        0,
        &[
            fsp(1, 1026, 0xA00),
            fopt(&[(prop::FILL_COLOR, 0x0800_0004), (prop::FILL_BOOLS, 0x0010_0010), (prop::LINE_BOOLS, 0x0008_0000)]),
            anchor(0, 0, 5760, 400),
        ],
    );
    container(
        rt::MAIN_MASTER,
        0,
        &[
            slide_atom(1, 0, 0),
            atom(rt::COLOR_SCHEME, 1, &scheme),
            master_style(0, &pf_bytes(1, false), &cf_bytes(true, 0, 44, [0x11, 0x22, 0x33])),
            master_style(1, &pf_bytes(0, true), &cf_bytes(false, 0, 28, [0, 0, 0])),
            drawing(Some(solid_background(0x0000_00FF)), &[vec![decoration], extra.to_vec()].concat()),
        ],
    )
}

fn slide() -> Vec<u8> {
    let title = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, 2049, 0xA00), fopt(&[(prop::ANCHOR_TEXT, 1)]), anchor(400, 500, 5260, 1200), placeholder(0x0D), text_box(0, "Hello\rWorld", &[])],
    );
    let picture = container(rt::SP_CONTAINER, 0, &[fsp(75, 2050, 0xA00), fopt(&[(prop::PIB, 1)]), anchor(1600, 800, 2400, 2400)]);
    let group = container(
        rt::SPGR_CONTAINER,
        0,
        &[
            container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &le32(&[0, 0, 1000, 1000])), fsp(0, 2051, 0x201), anchor(1600, 3000, 4000, 3200)]),
            container(
                rt::SP_CONTAINER,
                0,
                &[
                    fsp(3, 2052, 0x2),
                    fopt(&[(prop::FILL_COLOR, 0x0000_FF00), (prop::LINE_WIDTH, 25400)]),
                    atom(rt::CHILD_ANCHOR, 0, &le32(&[500, 0, 1000, 500])),
                ],
            ),
        ],
    );
    // "Page *": the star is a slide number field. The first four characters are bold.
    let mut style = vec![];
    style.extend_from_slice(&7u32.to_le_bytes());
    style.extend_from_slice(&0u16.to_le_bytes());
    style.extend_from_slice(&pf_bytes(2, false));
    for (n, bold) in [(4u32, true), (3, false)] {
        style.extend_from_slice(&n.to_le_bytes());
        style.extend_from_slice(&cf_bytes(bold, 1, 12, [0xAB, 0xCD, 0xEF]));
    }
    let footer = container(
        rt::SP_CONTAINER,
        0,
        &[
            fsp(202, 2053, 0xA00),
            anchor(4000, 500, 2000, 4200),
            text_box(4, "Page *", &[atom(rt::STYLE_TEXT_PROP, 0, &style), atom(rt::SLIDE_NUMBER_MC, 0, &5u32.to_le_bytes())]),
        ],
    );
    // A hidden slide (SlideShowSlideInfoAtom fHidden).
    let mut info = vec![0u8; 16];
    info[10] = 0x4;
    container(
        rt::SLIDE,
        0,
        &[slide_atom(1, MASTER_ID, 0x7), atom(rt::SLIDE_SHOW_SLIDE_INFO, 0, &info), drawing(None, &[title, picture, group, footer])],
    )
}

fn notes() -> Vec<u8> {
    let number = container(rt::SP_CONTAINER, 0, &[fsp(1, 3073, 0xA00), anchor(0, 0, 100, 100), placeholder(0x08), text_box(2, "*", &[])]);
    let body = container(
        rt::SP_CONTAINER,
        0,
        &[fsp(1, 3074, 0xA00), anchor(100, 0, 4000, 4000), placeholder(0x0C), text_box(2, "Say hello\rThen wave", &[])],
    );
    container(rt::NOTES, 0, &[atom(rt::NOTES_ATOM, 0, &le32(&[SLIDE_ID, 0])), drawing(None, &[number, body])])
}

fn png() -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255])).write_to(&mut buf, image::ImageFormat::Png).unwrap();
    buf.into_inner()
}

/// The streams of a one-slide presentation, with `edit` choosing the current user's header token.
fn streams(token: u32) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_with_slide(token, slide())
}

/// [`streams`] with the given `Slide` container as its one slide.
fn streams_with_slide(token: u32, slide_record: Vec<u8>) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_with(token, slide_record, &[])
}

/// [`streams_with_slide`] with extra records appended to the `Document` container.
fn streams_with(token: u32, slide_record: Vec<u8>, doc_extra: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_with_outline(token, slide_record, doc_extra, &[])
}

/// [`streams_with`] with outline text blocks (records from a `TextHeaderAtom` on) after the slide's
/// `SlidePersistAtom` in the slide list ([MS-PPT] 2.4.14.3).
fn streams_with_outline(token: u32, slide_record: Vec<u8>, doc_extra: &[Vec<u8>], outline: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_full(token, master(), slide_record, doc_extra, outline)
}

/// [`streams_with`] with the given `MainMaster` container as the slide's master.
fn streams_with_master(token: u32, master_record: Vec<u8>, slide_record: Vec<u8>, doc_extra: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_full(token, master_record, slide_record, doc_extra, &[])
}

/// The streams with every part given: master, slide, extra `Document` records and outline text.
fn streams_full(
    token: u32,
    master_record: Vec<u8>,
    slide_record: Vec<u8>,
    doc_extra: &[Vec<u8>],
    outline: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_full_dgg(token, master_record, slide_record, doc_extra, outline, &[])
}

/// [`streams_with_outline`] with extra records appended to the `DggContainer` (e.g. drawing defaults).
fn streams_with_dgg(
    token: u32,
    slide_record: Vec<u8>,
    doc_extra: &[Vec<u8>],
    outline: &[Vec<u8>],
    dgg_extra: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_full_dgg(token, master(), slide_record, doc_extra, outline, dgg_extra)
}

/// [`streams_full`] with extra records appended to the `DggContainer`.
fn streams_full_dgg(
    token: u32,
    master_record: Vec<u8>,
    slide_record: Vec<u8>,
    doc_extra: &[Vec<u8>],
    outline: &[Vec<u8>],
    dgg_extra: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    streams_full_env(token, master_record, slide_record, doc_extra, outline, dgg_extra, &[])
}

/// [`streams_full_dgg`] with extra records appended to the document's `EnvironmentContainer`
/// (e.g. the document-level `TextMasterStyleAtom`s).
fn streams_full_env(
    token: u32,
    master_record: Vec<u8>,
    slide_record: Vec<u8>,
    doc_extra: &[Vec<u8>],
    outline: &[Vec<u8>],
    dgg_extra: &[Vec<u8>],
    env_extra: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut font = utf16("Arial");
    font.resize(68, 0);
    let mut wing = utf16("Wingdings");
    wing.resize(68, 0);
    streams_full_fonts(token, master_record, slide_record, doc_extra, outline, dgg_extra, env_extra, &[font, wing])
}

/// [`streams_full_env`] with the given `FontEntityAtom` bodies as the document's font collection.
#[allow(clippy::too_many_arguments)]
fn streams_full_fonts(
    token: u32,
    master_record: Vec<u8>,
    slide_record: Vec<u8>,
    doc_extra: &[Vec<u8>],
    outline: &[Vec<u8>],
    dgg_extra: &[Vec<u8>],
    env_extra: &[Vec<u8>],
    fonts: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let pictures = atom(0xF01E, 0x6E0, &[&[0u8; 17][..], &png()].concat());
    let mut fbse = vec![0u8; 36];
    fbse[0] = 6;
    fbse[1] = 6;
    fbse[20..24].copy_from_slice(&(pictures.len() as u32).to_le_bytes());
    let bstore = container(rt::BSTORE, 1, &[atom(rt::FBSE, 6, &fbse)]);
    let entities: Vec<Vec<u8>> = fonts.iter().zip(0u16..).map(|(f, i)| atom(rt::FONT_ENTITY, i, f)).collect();
    let mut doc_atom = le32(&[5760, 4320, 4320, 5760, 1, 2, 0, 0]);
    doc_atom.extend_from_slice(&1u16.to_le_bytes());
    doc_atom.resize(40, 0);
    let persist = |id: u32| {
        atom(
            rt::SLIDE_PERSIST_ATOM,
            0,
            &le32(&[
                id,
                0,
                0,
                if id == 2 {
                    MASTER_ID
                } else if id == 3 {
                    SLIDE_ID
                } else {
                    SLIDE_ID + 1
                },
                0,
            ]),
        )
    };
    let document = container(
        rt::DOCUMENT,
        0,
        &[
            atom(rt::DOCUMENT_ATOM, 0, &doc_atom),
            container(rt::ENVIRONMENT, 0, &[vec![container(rt::FONT_COLLECTION, 0, &entities)], env_extra.to_vec()].concat()),
            container(rt::DRAWING_GROUP, 0, &[container(rt::DGG_CONTAINER, 0, &[vec![bstore], dgg_extra.to_vec()].concat())]),
            container(rt::SLIDE_LIST_WITH_TEXT, 1, &[persist(2)]),
            container(rt::SLIDE_LIST_WITH_TEXT, 0, &[vec![persist(3)], outline.to_vec()].concat()),
            container(rt::SLIDE_LIST_WITH_TEXT, 2, &[persist(4)]),
        ]
        .into_iter()
        .chain(doc_extra.iter().cloned())
        .collect::<Vec<_>>(),
    );
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in [document, master_record, slide_record, notes()] {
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
    let current_user = atom(rt::CURRENT_USER, 0, &le32(&[0x14, token, edit_at, 0, 0]));
    (current_user, stream, pictures)
}

fn file_with(token: u32) -> Vec<u8> {
    let (cu, doc, pics) = streams(token);
    crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)])
}

fn file() -> Vec<u8> {
    file_with(0xE391_C05F)
}

#[test]
fn imports_a_presentation() {
    let bytes = file();
    assert!(crate::sniff(&bytes));
    let p = crate::import(&bytes).unwrap();
    assert_eq!((p.slide_size.width, p.slide_size.height), (720.0, 540.0));
    assert_eq!(p.slides.len(), 1);
    let s = &p.slides[0];
    assert!(s.hidden);
    assert_eq!(s.notes.text(), "Say hello\nThen wave");

    // The title placeholder: its box, its text and the master's title style.
    let title = &s.shapes[0];
    assert_eq!(title.ph_type(), Some(PhType::Title));
    let x = title.xfrm.unwrap();
    assert_eq!((x.x, x.y, x.w, x.h), (62.5, 50.0, 595.0, 100.0));
    assert_eq!(title.fill, Some(Fill::None));
    let t = title.text.as_ref().unwrap();
    assert_eq!(t.text(), "Hello\nWorld");
    assert_eq!(t.body.anchor, Some(deckcraft_model::text::Anchor::Middle));
    let p0 = &t.paragraphs[0];
    assert_eq!(p0.props.align, Some(Align::Center));
    assert_eq!(p0.props.bullet, Some(Bullet::None));
    let r = &p0.runs[0].props;
    assert_eq!((r.size, r.bold, r.font.as_deref()), (Some(44.0), Some(true), Some("Arial")));
    assert_eq!(r.fill, Some(Fill::solid(deckcraft_model::ColorRef::rgb(Rgba::rgb(0x11, 0x22, 0x33)))));
    assert_eq!(s.title(), "Hello\nWorld");
}

#[test]
fn imports_pictures_and_groups() {
    let p = crate::import(&file()).unwrap();
    let s = &p.slides[0];

    // The picture.
    let ShapeKind::Picture { fill } = &s.shapes[1].kind else { panic!("not a picture: {:?}", s.shapes[1].kind) };
    let media = p.media.iter().find(|m| m.id == fill.media).unwrap();
    assert_eq!(media.content_type, "image/png");
    assert!(media.data.starts_with(b"\x89PNG"));

    // The group: children in slide points, the child space the group's own box.
    let g = &s.shapes[2];
    let ShapeKind::Group { children, child } = &g.kind else { panic!("not a group") };
    let gx = g.xfrm.unwrap();
    assert_eq!((gx.x, gx.y, gx.w, gx.h), (375.0, 200.0, 125.0, 200.0));
    assert_eq!((child.x, child.y, child.w, child.h), (gx.x, gx.y, gx.w, gx.h));
    let e = children[0].xfrm.unwrap();
    assert_eq!((e.x, e.y, e.w, e.h, e.flip_h), (437.5, 200.0, 62.5, 100.0, false));
    assert_eq!(children[0].geom.preset_name(), Some("ellipse"));
    assert_eq!(children[0].fill, Some(Fill::solid(deckcraft_model::ColorRef::rgb(Rgba::rgb(0, 0xFF, 0)))));
    assert_eq!(children[0].line.as_ref().and_then(|l| l.width), Some(2.0));
}

#[test]
fn imports_text_boxes_and_the_master() {
    let p = crate::import(&file()).unwrap();
    let s = &p.slides[0];

    // The text box: runs split at the format change, the star a slide number field.
    let tb = s.shapes[3].text.as_ref().unwrap();
    let runs = &tb.paragraphs[0].runs;
    assert_eq!(tb.paragraphs[0].props.align, Some(Align::Right));
    assert_eq!(runs.len(), 3, "{runs:?}");
    assert_eq!((runs[0].text.as_str(), runs[0].props.bold), ("Page", Some(true)));
    assert_eq!((runs[1].text.as_str(), runs[1].props.bold), (" ", Some(false)));
    assert_eq!(runs[2].kind, RunKind::Field { field: "slidenum".into() });
    assert_eq!(runs[0].props.font.as_deref(), Some("Wingdings"));
    // No fill flags stored: the property defaults (fFilled on) apply, so PowerPoint fills it (white).
    assert_eq!(s.shapes[3].fill, Some(Fill::solid(deckcraft_model::ColorRef::rgb(Rgba::rgb(0xFF, 0xFF, 0xFF)))));

    // The master: its background, colours and decoration.
    let m = &p.masters[0];
    assert_eq!(m.background, Some(Background::fill(Fill::solid(deckcraft_model::ColorRef::rgb(Rgba::rgb(0xFF, 0, 0))))));
    assert_eq!(m.theme.colors.get(deckcraft_model::SchemeSlot::Accent1), Rgba::rgb(0, 0xCC, 0));
    assert!(m.shapes.iter().any(|sh| sh.ph.is_none() && sh.fill == Some(Fill::solid(deckcraft_model::ColorRef::rgb(Rgba::rgb(0, 0xCC, 0))))));
    assert_eq!(m.title_style.level(0).and_then(|l| l.run.size), Some(44.0));
    assert!(p.layout(s.layout).is_some());
}

#[test]
fn an_encrypted_presentation_says_so() {
    assert!(matches!(crate::import(&file_with(0xF3D1_C4DF)), Err(crate::PptError::Encrypted)));
}

#[test]
fn other_files_are_not_ppt() {
    assert!(!crate::sniff(b"PK\x03\x04"));
    assert!(!crate::sniff(&crate::cfb::build(&[("WordDocument", b"x")])));
    assert!(matches!(crate::import(b"not a presentation"), Err(crate::PptError::NotPpt)));
    assert!(matches!(crate::import(&crate::cfb::build(&[("Workbook", b"x")])), Err(crate::PptError::NotPpt)));
}

/// Damaged input never panics, loops or allocates without bound: every 4-byte word of the
/// document stream set to hostile values, and truncations of it.
#[test]
fn hostile_documents_never_panic() {
    let (cu, doc, pics) = streams(0xE391_C05F);
    for at in (0..doc.len().saturating_sub(4)).step_by(3) {
        for v in [0u32, 1, 0x7FFF_FFFF, 0xFFFF_FFFF, 0x0000_FFFF, 0xF00F_000F] {
            let mut d = doc.clone();
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
            let f = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &d), ("Pictures", &pics)]);
            let _ = crate::import(&f);
        }
    }
    for cut in (0..doc.len()).step_by(7) {
        let f = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc[..cut]), ("Pictures", &pics[..cut.min(pics.len())])]);
        let _ = crate::import(&f);
    }
}

/// File > Open on a `.ppt` gives an untitled-to-disk copy: Save asks where to save instead of
/// writing DeckCraft's own format under the `.ppt` name.
#[test]
fn the_app_opens_a_ppt_and_save_asks_for_a_new_name() {
    let dir = std::env::temp_dir().join(format!("deckcraft-ppt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Lecture.ppt");
    std::fs::write(&path, file()).unwrap();
    let mut s = deckcraft_engine::Session::new();
    let r = s.execute("file.open", &serde_json::json!({"path": path.to_string_lossy()})).unwrap();
    assert_eq!(r["slides"], 1);
    let st = s.doc().unwrap();
    assert_eq!(st.path, None);
    assert_eq!(st.title(), "Lecture");
    let saved = s.execute("file.save", &serde_json::json!({})).unwrap();
    assert_eq!(saved["needsPath"], true);
    // Saved as .pptx, it opens again with its slide.
    let out = dir.join("Lecture.pptx");
    s.execute("file.saveAs", &serde_json::json!({"path": out.to_string_lossy()})).unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Lecture.pptx", &std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(back.slides.len(), 1);
    assert_eq!(back.slides[0].shapes[0].text.as_ref().unwrap().text(), "Hello\nWorld");
    std::fs::remove_dir_all(&dir).ok();

    // Password-protected: the same needs-password message as for a .pptx (#435).
    let err = deckcraft_engine::cmd::file::open_presentation("Locked.ppt", &file_with(0xF3D1_C4DF)).unwrap_err().to_string();
    assert!(err.contains("Locked.ppt: this file is password-protected"), "{err}");
}

#[path = "tests_actions.rs"]
mod tests_actions;
#[path = "tests_adjust.rs"]
mod tests_adjust;
#[path = "tests_adjust_double_arrows.rs"]
mod tests_adjust_double_arrows;
#[path = "tests_anim.rs"]
mod tests_anim;
#[path = "tests_anim_follow.rs"]
mod tests_anim_follow;
/// .ppt bullet fonts keep the font entity's charset and pitch/family ([MS-PPT] 2.9.8).
#[path = "tests_bullet_font_charset.rs"]
mod tests_bullet_font_charset;
#[path = "tests_bullet_font_follows_text.rs"]
mod tests_bullet_font_follows_text;
#[path = "tests_bullet_size_follows_text.rs"]
mod tests_bullet_size_follows_text;
#[path = "tests_legacy_cloud.rs"]
mod tests_legacy_cloud;
#[path = "tests_pid_hlinks.rs"]
mod tests_pid_hlinks;

/// .ppt slide transitions ([MS-PPT] 2.6.6).
#[path = "tests_transition.rs"]
mod transition;

/// .ppt slide and master names ([MS-PPT] 2.5.17).
#[path = "tests_names_e2e.rs"]
mod names_e2e;
#[path = "tests_header_footer.rs"]
mod tests_header_footer;
/// .ppt embedded OLE objects ([MS-PPT] 2.10.27, 2.10.34).
#[path = "tests_ole.rs"]
mod tests_ole;
#[path = "tests_table.rs"]
mod tests_table;
#[path = "tests_table_row_minimums.rs"]
mod tests_table_row_minimums;
/// .ppt text direction relative to the shape (`cdirFont`).
#[path = "tests_text_direction.rs"]
mod tests_text_direction;

/// .ppt File ▸ Properties from the OLE property set streams ([MS-OLEPS]).
#[path = "tests_doc_properties.rs"]
mod tests_doc_properties;

/// .ppt PowerPoint 95 & 97-2003 dual-format files (`PP97_DUALSTORAGE`).
#[path = "tests_dual_storage.rs"]
mod tests_dual_storage;
/// Placeholder text stored in the slide list, referenced by `OutlineTextRefAtom` ([MS-PPT] 2.9.78).
// Kept byte-for-byte as written (acceptance test file), so rustfmt leaves it alone.
#[rustfmt::skip]
#[path = "tests_outline_text.rs"]
mod tests_outline_text;
/// Slide-list placeholder text keeps the shape's own TextRulerAtom ([MS-PPT] 2.9.42).
#[rustfmt::skip]
#[path = "tests_outline_ruler.rs"]
mod tests_outline_ruler;
/// Half-body placeholder levels keep the body's hanging indent.
#[path = "tests_halfbody_hanging_indent.rs"]
mod tests_halfbody_hanging_indent;
#[path = "tests_legacy_circular_arrow.rs"]
mod tests_legacy_circular_arrow;
/// Negative TextRulerAtom margins and indents ([MS-PPT] 2.9.39) start the text at 0.
#[path = "tests_negative_ruler_indent.rs"]
mod tests_negative_ruler_indent;
/// Bulleted paragraphs in .ppt placeholders get no automatic hang (PowerPoint PDF measured).
#[path = "tests_placeholder_no_auto_hang.rs"]
mod tests_placeholder_no_auto_hang;
/// Bulleted text-box paragraphs whose ruler sets the level's left margin get no automatic hang (PowerPoint PDF measured).
#[path = "tests_ruler_margin_no_auto_hang.rs"]
mod tests_ruler_margin_no_auto_hang;
#[path = "tests_ruler_tabs_no_auto_hang.rs"]
mod tests_ruler_tabs_no_auto_hang;
/// Bulleted paragraphs in .ppt table cells get no automatic hang (PowerPoint PDF measured).
#[path = "tests_table_cell_no_auto_hang.rs"]
mod tests_table_cell_no_auto_hang;
#[path = "tests_textbox_auto_hang.rs"]
mod tests_textbox_auto_hang;
/// Bulleted text-box paragraphs with a positive first-line indent hang at the left margin (PowerPoint PDF measured).
#[path = "tests_textbox_positive_indent.rs"]
mod tests_textbox_positive_indent;
#[path = "tests_textbox_ruler_hang.rs"]
mod tests_textbox_ruler_hang;
/// StyleTextProp9 of slide-list placeholder text, from the document's "___PPT9" tag (OutlineTextProps9Container).
#[rustfmt::skip]
#[path = "tests_outline_pp9.rs"]
mod tests_outline_pp9;
/// .ppt text flow, fit-shape-to-text and automatic margins ([MS-ODRAW] 2.3.21).
#[path = "tests_text_flow.rs"]
mod text_flow;
/// .ppt connector rules ([MS-ODRAW] 2.2.36).
/// .ppt connector rules ([MS-ODRAW] 2.2.36). The file is kept as committed, so rustfmt leaves it alone.
#[rustfmt::skip]
#[path = "tests_connectors.rs"]
mod connectors;
/// .ppt picture colour modes and transparent colour ([MS-ODRAW] 2.3.23).
#[path = "tests_picture_modes.rs"]
mod picture_modes;
// Kept exactly as written (a protected acceptance test), so rustfmt leaves it alone.
#[rustfmt::skip]
#[path = "tests_notes_master.rs"]
mod tests_notes_master;
#[path = "tests_notes_master_pptx.rs"]
mod tests_notes_master_pptx;
/// OfficeArt boolean property sets inherited bit by bit ([MS-ODRAW] 2.3.7.43, 2.3.8.38).
#[rustfmt::skip]
#[path = "tests_bool_props.rs"]
mod tests_bool_props;
/// .ppt master date / footer / slide number placeholder positions on layouts and slides.
#[rustfmt::skip]
#[path = "tests_footer_position.rs"]
mod tests_footer_position;
#[path = "tests_footer_z_order.rs"]
mod tests_footer_z_order;
/// .ppt text shadow (TextCFException fontStyle bit 4, [MS-PPT] 2.9.13).
#[rustfmt::skip]
#[path = "tests_text_shadow.rs"]
mod tests_text_shadow;
/// .ppt embossed text (TextCFException fontStyle bit 9, [MS-PPT] 2.9.13).
#[path = "tests_emboss.rs"]
mod tests_emboss;
#[path = "tests_kerning.rs"]
mod tests_kerning;
#[path = "tests_kerning_roundtrip12.rs"]
mod tests_kerning_roundtrip12;
/// .ppt picture frames whose picture is missing draw PowerPoint's empty picture box.
#[path = "tests_missing_picture.rs"]
mod tests_missing_picture;
/// .ppt embedded objects without a preview picture draw their empty object frame.
#[path = "tests_ole_no_preview.rs"]
mod tests_ole_no_preview;
/// .ppt legacy text shadow colour versus the slide background.
#[path = "tests_text_shadow_background.rs"]
mod tests_text_shadow_background;
#[path = "tests_text_shadow_off.rs"]
mod tests_text_shadow_off;
#[path = "tests_text_shadow_size.rs"]
mod tests_text_shadow_size;
#[path = "tests_text_shadow_tone.rs"]
mod tests_text_shadow_tone;
/// .ppt placeholders ignore the drawing defaults' `WrapText` ([MS-ODRAW] 2.3.21).
#[rustfmt::skip]
#[path = "tests_ph_wrap.rs"]
mod ph_wrap;
/// .ppt picture brightness and contrast ([MS-ODRAW] 2.3.23).
#[path = "tests_picture_adjust.rs"]
mod picture_adjust;
/// .ppt picture frames ignore the drawing defaults' fill and line ([MS-ODRAW] 2.3.7.43, 2.3.8.38).
#[rustfmt::skip]
#[path = "tests_picture_frame_defaults.rs"]
mod picture_frame_defaults;
/// .ppt master date, footer and slide number placeholders' own run formatting ([MS-PPT] 2.9.13).
#[rustfmt::skip]
#[path = "tests_master_footer_runs.rs"]
mod master_footer_runs;

/// .ppt adjust values for octagon, plaque, bevel, donut, cube, homePlate and chevron.
#[path = "tests_adjust2.rs"]
mod adjust2;
/// .ppt speech-bubble callout tail positions.
#[path = "tests_adjust_callouts.rs"]
mod adjust_callouts;
/// .ppt legacy curved arrows' adjust values.
#[path = "tests_curved_arrow_adjust.rs"]
mod curved_arrow_adjust;
/// .ppt arrow callouts' adjust values.
#[path = "tests_adjust_arrow_callouts.rs"]
mod tests_adjust_arrow_callouts;
#[path = "tests_date_fields.rs"]
mod tests_date_fields;

// Kept exactly as written (a protected acceptance test), so rustfmt leaves it alone.
#[rustfmt::skip]
#[path = "tests_sys_color_mods.rs"]
mod tests_sys_color_mods;
/// .ppt linear gradient stop order by fillFocus ([MS-ODRAW] 0x018C), measured from PowerPoint.
#[rustfmt::skip]
#[path = "tests_fill_focus.rs"]
mod tests_fill_focus;
/// .ppt sigma-shaded mirrored gradients (fillShadeType 0x019C, fShadeSigma).
#[rustfmt::skip]
#[path = "tests_fill_shade_type.rs"]
mod tests_fill_shade_type;
#[path = "tests_fill_shade_gamma.rs"]
mod tests_fill_shade_gamma;
/// .ppt path gradient focus rectangle (fillToLeft/Top/Right/Bottom, [MS-ODRAW] 0x018D-0x0190).
#[rustfmt::skip]
#[path = "tests_fill_to_rect.rs"]
mod tests_fill_to_rect;
/// .ppt path gradient focus ids: fillToLeft..fillToBottom are 0x018D-0x0190, not fillRect 0x0191-0x0194.
#[rustfmt::skip]
#[path = "tests_fill_to_rect_ids.rs"]
mod tests_fill_to_rect_ids;

/// .ppt multi-colour linear gradients from fillShadeColors ([MS-ODRAW] 0x0197), measured from PowerPoint.
#[rustfmt::skip]
#[path = "tests_fill_shade_colors.rs"]
mod tests_fill_shade_colors;
/// .ppt picture fills recoloured as PowerPoint draws them (pictureRecolor duotone) and fillBlip high words.
#[rustfmt::skip]
#[path = "tests_fill_recolor.rs"]
mod tests_fill_recolor;
/// .ppt texture and picture fills of shapes faded by fillOpacity, as PowerPoint draws them.
#[path = "tests_fill_picture_opacity.rs"]
mod tests_fill_picture_opacity;

#[path = "tests_legacy_arc.rs"]
mod tests_legacy_arc;
/// .ppt legacy arcs with their own start and end angles fill their anchor with the stored arc.
#[path = "tests_legacy_arc_angles.rs"]
mod tests_legacy_arc_angles;

/// .ppt main master placeholders keep their stored text anchor and insets ([MS-ODRAW] 2.3.21).
#[path = "tests_master_ph_body.rs"]
mod master_ph_body;
/// .ppt master placeholders that store no AnchorText are top-anchored ([MS-ODRAW] 2.3.21.2).
#[path = "tests_master_ph_default_anchor.rs"]
mod master_ph_default_anchor;
/// .ppt main master placeholders override only the text-box properties they store.
#[path = "tests_master_ph_props.rs"]
mod master_ph_props;
/// A .ppt main master without a title placeholder leaves slide titles top-anchored ([MS-ODRAW] 2.3.21.2).
#[path = "tests_master_without_title_anchor.rs"]
mod master_without_title_anchor;
#[path = "tests_default_wrap.rs"]
mod tests_default_wrap;

/// .ppt placeholders keep their master placeholder's text anchor, not the drawing defaults' ([MS-ODRAW] 2.3.21.2).
/// Kept as committed (a protected acceptance test), so rustfmt leaves it alone.
#[rustfmt::skip]
#[path = "tests_crypt.rs"]
mod tests_crypt;
/// Encrypted .ppt: pictures, 40-bit keys, unsupported encryptions and hostile input.
#[path = "tests_crypt_more.rs"]
mod tests_crypt_more;
#[path = "tests_ph_anchor.rs"]
mod tests_ph_anchor;

/// .ppt text boxes without their own anchor are top-anchored, not the drawing defaults' ([MS-ODRAW] 2.3.21.2).
#[rustfmt::skip]
#[path = "tests_textbox_anchor.rs"]
mod tests_textbox_anchor;

/// .ppt rectangles and other autoshapes without their own anchor are top-anchored too ([MS-ODRAW] 2.3.21.2).
#[rustfmt::skip]
#[path = "tests_autoshape_anchor.rs"]
mod tests_autoshape_anchor;

/// .ppt text boxes without their own insets ignore the drawing defaults ([MS-ODRAW] 2.3.21).
#[path = "tests_textbox_default_insets.rs"]
mod tests_textbox_default_insets;

/// .ppt title slides: fOmitTitlePlace and title masters without footer placeholders.
#[rustfmt::skip]
#[path = "tests_title_footers.rs"]
mod tests_title_footers;
/// .ppt title slides: the footer field shows FooterAtom text only, not the main master literal.
#[rustfmt::skip]
#[path = "tests_title_master_footer_text.rs"]
mod tests_title_master_footer_text;

#[rustfmt::skip]
#[path = "tests_default_fill_colour.rs"]
mod tests_default_fill_colour;
/// Stored autoshapes without a fill colour of their own fill white.
#[rustfmt::skip]
#[path = "tests_autoshape_default_fill.rs"]
mod tests_autoshape_default_fill;
/// Stored shapes without a fill type of their own fill solid, not in the drawing defaults' type.
#[rustfmt::skip]
#[path = "tests_default_fill_type.rs"]
mod tests_default_fill_type;
/// Pattern fills whose bitmap is not an 8 x 8 cell tile it as a recoloured picture.
#[path = "tests_background_picture_pattern.rs"]
mod tests_background_picture_pattern;
/// Pattern fills (fillType 1) import as preset patterns.
#[path = "tests_fill_pattern.rs"]
mod tests_fill_pattern;
/// Pattern-filled lines (lineType 1) keep their pattern.
#[path = "tests_line_pattern.rs"]
mod tests_line_pattern;
/// Slides with their own colour scheme recolour the master background they follow.
#[path = "tests_slide_scheme_background.rs"]
mod tests_slide_scheme_background;
#[path = "tests_table_anchor_ctr.rs"]
mod tests_table_anchor_ctr;
#[path = "tests_table_border_default_colour.rs"]
mod tests_table_border_default_colour;
#[path = "tests_table_cell_default_fill.rs"]
mod tests_table_cell_default_fill;
#[path = "tests_table_cell_vertical.rs"]
mod tests_table_cell_vertical;

#[rustfmt::skip]
#[path = "tests_default_line_colour.rs"]
mod default_line_colour;
/// The master's footer / fixed-date text when the deck stores no FooterAtom / UserDateAtom.
#[path = "tests_master_footer_text.rs"]
mod tests_master_footer_text;
#[path = "tests_textbox_default_fill_line.rs"]
mod tests_textbox_default_fill_line;
/// .ppt WordArt warp adjust values (adjustValue).
#[path = "tests_wordart_adj.rs"]
mod tests_wordart_adj;
/// .ppt WordArt letter spacing (gtextSpacing).
#[path = "tests_wordart_spacing.rs"]
mod tests_wordart_spacing;
/// .ppt 3-D WordArt: extrusion on the letters.
#[path = "tests_wordart_three_d.rs"]
mod tests_wordart_three_d;
#[path = "tests_textbox_default_line_colour.rs"]
mod textbox_default_line_colour;

#[path = "tests_blip_pict_tail.rs"]
mod blip_pict_tail;
#[path = "tests_blip_win_copy.rs"]
mod blip_win_copy;
#[path = "tests_diagonal_mirrored_focus.rs"]
mod diagonal_mirrored_focus;

/// .ppt main masters without date / footer placeholders give their slides none.
#[rustfmt::skip]
#[path = "tests_master_footer_kinds.rs"]
mod tests_master_footer_kinds;
/// .ppt footer fields ("*" + FooterMCAtom) draw the FooterAtom text when the footer is on.
#[path = "tests_footer_mc_text.rs"]
mod tests_footer_mc_text;
#[path = "tests_footer_meta_char.rs"]
mod tests_footer_meta_char;
/// .ppt master footer text with a slide number field ("Slide *") keeps the field on every slide.
#[path = "tests_footer_slide_number_field.rs"]
mod tests_footer_slide_number_field;
#[path = "tests_master_date_slide_number.rs"]
mod tests_master_date_slide_number;
/// .ppt slides draw the master's date box text; an empty one draws no date.
#[path = "tests_master_empty_date.rs"]
mod tests_master_empty_date;
#[path = "tests_master_literal_date.rs"]
mod tests_master_literal_date;
/// .ppt master slide number text around the field ("VI - *") is kept on every slide.
#[path = "tests_slide_number_text.rs"]
mod tests_slide_number_text;

/// .ppt shapes with no fillBackColor of their own: white, not the drawing defaults.
#[rustfmt::skip]
#[path = "tests_default_back_colour.rs"]
mod tests_default_back_colour;

/// .ppt shapes storing no shadow flags: no shadow, whatever the drawing defaults say. Protected acceptance test.
#[path = "tests_default_shadow.rs"]
mod tests_default_shadow;

/// .ppt 3-D extrusion (ODRAW 3D Object properties) imports as scene3d + sp3d. Protected acceptance test.
#[path = "tests_three_d.rs"]
mod tests_three_d;

/// Turned 3-D .ppt shapes and WordArt: a legacy camera with its rotation, and the extrusion.
#[path = "tests_three_d_rotation.rs"]
mod tests_three_d_rotation;

/// Turned perspective .ppt 3-D: the viewpoint picks the legacyPerspective preset. Protected acceptance test.
#[path = "tests_legacy_viewpoint.rs"]
mod tests_legacy_viewpoint;

/// .ppt linear gradient direction (fillAngle).
#[path = "tests_fill_angle.rs"]
mod tests_fill_angle;
/// .ppt flipped shapes keep their linear gradient unflipped. Acceptance test.
#[path = "tests_flipped_gradient.rs"]
mod tests_flipped_gradient;
/// .ppt flipped and rotated shapes keep their linear gradient's page direction. Acceptance test.
#[path = "tests_rotated_flipped_gradient.rs"]
mod tests_rotated_flipped_gradient;
/// .ppt fills whose fillBlip is an inline OfficeArtBlip ([MS-ODRAW] 2.3.7.3). Protected acceptance test.
#[rustfmt::skip]
#[path = "tests_fill_blip_inline.rs"]
mod fill_blip_inline;
/// .ppt master footer alignment falls back to the Other master text style. Protected acceptance test.
#[path = "tests_master_footer_align.rs"]
mod master_footer_align;
/// .ppt master footer colour falls back to the Other master text style. Protected acceptance test.
#[path = "tests_master_footer_color.rs"]
mod master_footer_color;
/// .ppt master footer-family placeholders without AnchorText are top-anchored. Protected acceptance test.
#[path = "tests_master_footer_top_anchor.rs"]
mod master_footer_top_anchor;
/// .ppt paragraph end formatting comes from the paragraph mark's character run. Protected acceptance test.
#[path = "tests_para_end_props.rs"]
mod para_end_props;
/// .ppt non-placeholder Other text takes the document environment's text style. Protected acceptance test.
#[path = "tests_textbox_env_style.rs"]
mod textbox_env_style;

#[path = "tests_adjust_connectors.rs"]
mod tests_adjust_connectors;
/// .ppt Rotation with one flip turns the other way in DrawingML ([MS-ODRAW] 2.2.40). Protected acceptance test.
#[rustfmt::skip]
#[path = "tests_flip_rotation.rs"]
mod flip_rotation;
/// .ppt RecolorInfoAtom (0x0FE7) recolours metafile pictures, as PowerPoint draws them. Acceptance test.
#[rustfmt::skip]
#[path = "tests_recolor_info.rs"]
mod tests_recolor_info;

/// .ppt date / footer / slide number: hidden on slides that omit master graphics and on title-layout
/// slides with fOmitTitlePlace; a whitespace master date keeps the user date. Acceptance test.
#[rustfmt::skip]
#[path = "tests_footer_slide_rules.rs"]
mod tests_footer_slide_rules;
/// .ppt date fields in text boxes that are not placeholders follow the Header & Footer date setting.
#[path = "tests_textbox_date_field_hf.rs"]
mod tests_textbox_date_field_hf;

/// .ppt brackets and braces keep their legacy curl size. Protected acceptance test.
#[path = "tests_adjust_brackets.rs"]
mod tests_adjust_brackets;
/// .ppt folded corners and striped right arrows keep their legacy proportions. Protected acceptance test.
#[path = "tests_adjust_fold_stripe.rs"]
mod tests_adjust_fold_stripe;
/// .ppt legacy trapezoids are wide at the top. Protected acceptance test.
#[path = "tests_legacy_trapezoid.rs"]
mod tests_legacy_trapezoid;
/// .ppt picture fills with fillDztype 8 (fixed aspect, enlarge). Protected acceptance test.
#[path = "tests_picture_fill_dztype.rs"]
mod tests_picture_fill_dztype;
