//! Embedded OLE objects ([MS-PPT] 2.10.27 ExOleEmbedContainer, 2.10.12 ExOleObjAtom, 2.10.34
//! ExOleObjStg, 2.7.7 ExObjRefAtom): a shape that shows an embedded object's preview opens as an
//! object that keeps its storage, so a `.pptx` save writes a real `p:oleObj` PowerPoint can edit.
//! The deck is the one `super::streams` builds, with an object list and a storage persist object.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Presentation, ShapeKind};

use super::{anchor, drawing, fopt, fsp, le32, png, slide_atom, streams, utf16};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::Rec;
use crate::record::build::{atom, container};

const OLE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";
const IMAGE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const OLE_CT: &str = "application/vnd.openxmlformats-officedocument.oleObject";

/// Persist id of the object's storage (the base deck uses 1..=4).
const STG_ID: u32 = 5;
/// `exObjId` of the embedded object.
const OBJ_ID: u32 = 7;

/// The embedded object's storage: a real compound file, as an Excel 97 worksheet's would be.
fn storage() -> Vec<u8> {
    crate::cfb::build(&[("Workbook", b"BIFF8 workbook bytes".as_slice()), ("\u{1}CompObj", b"compobj".as_slice())])
}

/// An `ExOleObjStg` record: compressed (instance 1, size + zlib) or not (instance 0).
fn stg(data: &[u8], compressed: bool) -> Vec<u8> {
    if compressed {
        let mut body = (data.len() as u32).to_le_bytes().to_vec();
        body.extend_from_slice(&miniz_oxide::deflate::compress_to_vec_zlib(data, 6));
        atom(0x1011, 1, &body)
    } else {
        atom(0x1011, 0, data)
    }
}

fn cstring(instance: u16, s: &str) -> Vec<u8> {
    atom(rt::CSTRING, instance, &utf16(s))
}

/// The document's object list with one embedded object.
/// `kind`: ExOleObjAtom.type (0 embedded, 1 linked); `aspect`: drawAspect (1 content, 4 icon).
fn ex_obj_list(kind: u32, aspect: u32, persist: u32) -> Vec<u8> {
    let embed = container(
        0x0FCC,
        0,
        &[
            atom(0x0FCD, 0, &[0, 0, 0, 0, 0, 0, 0, 0]),
            atom(0x0FC3, 0, &le32(&[aspect, kind, OBJ_ID, 0, persist, 0])),
            cstring(1, "Worksheet"),
            cstring(2, "Excel.Sheet.8"),
            cstring(3, "Microsoft Excel Worksheet"),
        ],
    );
    container(rt::EX_OBJ_LIST, 0, &[atom(0x040A, 0, &10u32.to_le_bytes()), embed])
}

/// A picture frame showing blip 1 (the base deck's PNG) as an OLE shape; `obj` adds an ExObjRefAtom.
fn ole_shape(spid: u32, obj: Option<u32>) -> Vec<u8> {
    let mut kids = vec![fsp(75, spid, 0xA00 | 0x10), fopt(&[(prop::PIB, 1)]), anchor(800, 1600, 2400, 2400)];
    if let Some(id) = obj {
        kids.push(container(rt::CLIENT_DATA, 0, &[atom(0x0BC1, 0, &id.to_le_bytes())]));
    }
    container(rt::SP_CONTAINER, 0, &kids)
}

/// The `super::streams` deck with `extra` in the document container, `shapes` on its slide and
/// `stg_record` as persist object 5, re-assembled with its persist directory and edit.
fn file(extra: &[Vec<u8>], shapes: &[Vec<u8>], stg_record: Option<Vec<u8>>) -> Vec<u8> {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let parts: Vec<Rec> = crate::record::Records::new(&doc).collect();
    let mut kids = vec![parts[0].data.to_vec()];
    kids.extend_from_slice(extra);
    let document = container(rt::DOCUMENT, 0, &kids);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, super::MASTER_ID, 0x7), drawing(None, shapes)]);
    let raw = |r: &Rec| doc[r.offset..r.offset + 8 + r.data.len()].to_vec();
    let mut objects = vec![document, raw(&parts[1]), slide, raw(&parts[3])];
    objects.extend(stg_record);
    let mut stream = vec![];
    let mut offsets = vec![];
    for part in &objects {
        offsets.push(stream.len() as u32);
        stream.extend_from_slice(part);
    }
    let dir_at = stream.len() as u32;
    let mut dir = vec![1u32 | ((objects.len() as u32) << 20)];
    dir.extend_from_slice(&offsets);
    stream.extend_from_slice(&atom(rt::PERSIST_DIRECTORY, 0, &le32(&dir)));
    let edit_at = stream.len() as u32;
    let mut edit = le32(&[0, 0x0300_03F4, 0, dir_at, 1, objects.len() as u32 + 1]);
    edit.extend_from_slice(&[0; 4]);
    stream.extend_from_slice(&atom(rt::USER_EDIT, 0, &edit));
    let mut cu = cu;
    cu[16..20].copy_from_slice(&edit_at.to_le_bytes());
    crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &stream), ("Pictures", &pics)])
}

fn import(extra: &[Vec<u8>], shapes: &[Vec<u8>], stg_record: Option<Vec<u8>>) -> Presentation {
    crate::import(&file(extra, shapes, stg_record)).unwrap()
}

/// The usual deck: one embedded worksheet shown by one shape.
fn worksheet(compressed: bool, aspect: u32) -> Presentation {
    import(&[ex_obj_list(0, aspect, STG_ID)], &[ole_shape(2049, Some(OBJ_ID))], Some(stg(&storage(), compressed)))
}

struct Obj {
    xml: String,
    preview: Option<deckcraft_model::MediaId>,
    label: String,
    parts: Vec<(String, String, deckcraft_model::MediaId)>,
}

fn object(p: &Presentation) -> Obj {
    let shapes = &p.slides[0].shapes;
    assert_eq!(shapes.len(), 1);
    match &shapes[0].kind {
        ShapeKind::Opaque { xml, preview, label, parts, .. } => {
            Obj { xml: xml.clone(), preview: *preview, label: label.clone(), parts: parts.clone() }
        }
        other => panic!("expected an embedded object, got {}", kind_name(other)),
    }
}

fn kind_name(k: &ShapeKind) -> &'static str {
    match k {
        ShapeKind::Picture { .. } => "a picture",
        ShapeKind::Opaque { .. } => "an object",
        _ => "another kind",
    }
}

/// The relationship id `attr="..."` names in `xml`.
fn attr<'x>(xml: &'x str, attr: &str) -> Option<&'x str> {
    let at = xml.find(&format!(" {attr}=\""))? + attr.len() + 3;
    Some(&xml[at..at + xml[at..].find('"')?])
}

/// Guard: a picture frame with no ExObjRefAtom stays a picture of its blip.
#[test]
fn a_plain_picture_frame_stays_a_picture() {
    let p = import(&[ex_obj_list(0, 1, STG_ID)], &[ole_shape(2049, None)], Some(stg(&storage(), true)));
    assert!(matches!(p.slides[0].shapes[0].kind, ShapeKind::Picture { .. }));
}

/// A compressed storage: the object keeps the inflated compound file byte for byte, its ProgID as
/// label, the preview picture, and `p:oleObj` XML naming both parts.
#[test]
fn an_embedded_worksheet_keeps_its_storage_and_preview() {
    let p = worksheet(true, 1);
    let o = object(&p);
    assert_eq!(o.label, "Excel.Sheet.8");
    let preview = o.preview.expect("preview");
    assert_eq!(*p.media(preview).unwrap().data, png());
    let ole = o.parts.iter().find(|(_, kind, _)| kind == OLE_REL).expect("oleObject part");
    let m = p.media(ole.2).unwrap();
    assert_eq!(*m.data, storage());
    assert_eq!(m.content_type, OLE_CT);
    assert!(m.name.ends_with(".bin"), "{}", m.name);
    let img = o.parts.iter().find(|(_, kind, _)| kind == IMAGE_REL).expect("preview part");
    assert_eq!(img.2, preview);

    assert!(o.xml.starts_with("<p:graphicFrame"), "{}", o.xml);
    assert!(o.xml.contains(r#"uri="http://schemas.openxmlformats.org/presentationml/2006/ole""#), "{}", o.xml);
    let ole_el = &o.xml[o.xml.find("<p:oleObj").expect("p:oleObj")..];
    assert_eq!(attr(ole_el, "progId"), Some("Excel.Sheet.8"));
    assert_eq!(attr(ole_el, "name"), Some("Worksheet"));
    assert_eq!(attr(ole_el, "r:id"), Some(ole.0.as_str()));
    assert!(ole_el.contains("<p:embed"), "{ole_el}");
    assert!(!ole_el[..ole_el.find('>').unwrap()].contains("showAsIcon"), "{ole_el}");
    let blip = &o.xml[o.xml.find("<a:blip").expect("a:blip")..];
    assert_eq!(attr(blip, "r:embed"), Some(img.0.as_str()));
}

/// An uncompressed storage (instance 0) is the compound file as it is.
#[test]
fn an_uncompressed_storage_is_kept_as_is() {
    let p = worksheet(false, 1);
    let o = object(&p);
    let ole = o.parts.iter().find(|(_, kind, _)| kind == OLE_REL).expect("oleObject part");
    assert_eq!(*p.media(ole.2).unwrap().data, storage());
}

/// drawAspect 4 (DVASPECT_ICON) is an object shown as its icon.
#[test]
fn an_icon_object_is_shown_as_icon() {
    let o = object(&worksheet(true, 4));
    let ole_el = &o.xml[o.xml.find("<p:oleObj").expect("p:oleObj")..];
    assert_eq!(attr(&ole_el[..ole_el.find('>').unwrap()], "showAsIcon"), Some("1"));
}

/// Anything that can't give a usable storage keeps today's picture: a linked object, a missing
/// persist object, a damaged zlib stream, a storage that is no compound file.
#[test]
fn unusable_objects_stay_pictures() {
    let shapes = [ole_shape(2049, Some(OBJ_ID))];
    let picture = |p: Presentation| matches!(p.slides[0].shapes[0].kind, ShapeKind::Picture { .. });
    assert!(picture(import(&[ex_obj_list(1, 1, STG_ID)], &shapes, Some(stg(&storage(), true)))), "linked");
    assert!(picture(import(&[ex_obj_list(0, 1, STG_ID)], &shapes, None)), "no storage");
    let mut broken = stg(&storage(), true);
    let n = broken.len();
    broken[n - 20..].fill(0xAA);
    assert!(picture(import(&[ex_obj_list(0, 1, STG_ID)], &shapes, Some(broken))), "damaged zlib");
    assert!(picture(import(&[ex_obj_list(0, 1, STG_ID)], &shapes, Some(stg(b"not a compound file", false)))), "not CFB");
    assert!(picture(import(&[ex_obj_list(0, 1, STG_ID)], &[ole_shape(2049, Some(OBJ_ID + 1))], Some(stg(&storage(), true)))), "other id");
}

/// Two shapes showing the same object share one storage.
#[test]
fn two_shapes_share_one_storage() {
    let p = import(&[ex_obj_list(0, 1, STG_ID)], &[ole_shape(2049, Some(OBJ_ID)), ole_shape(2050, Some(OBJ_ID))], Some(stg(&storage(), true)));
    let ids: Vec<_> = p.slides[0]
        .shapes
        .iter()
        .map(|s| match &s.kind {
            ShapeKind::Opaque { parts, .. } => parts.iter().find(|(_, k, _)| k == OLE_REL).map(|x| x.2).expect("oleObject part"),
            other => panic!("expected an object, got {}", kind_name(other)),
        })
        .collect();
    assert_eq!(ids[0], ids[1]);
}

/// Saved as `.pptx` and opened again, it is still an embedded worksheet with the same storage.
#[test]
fn an_embedded_worksheet_survives_a_pptx_round_trip() {
    let p = worksheet(true, 1);
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Object.pptx", &bytes).unwrap();
    let o = object(&back);
    assert_eq!(o.label, "Excel.Sheet.8");
    assert!(o.preview.is_some());
    let ole = o.parts.iter().find(|(_, kind, _)| kind == OLE_REL).expect("oleObject part after the round trip");
    assert_eq!(*back.media(ole.2).unwrap().data, storage());
}

/// The preview's crop on an object frame ([MS-ODRAW] 2.3.23 cropFrom*).
#[path = "tests_ole_crop.rs"]
mod crop;
/// .ppt embedded-object previews keep their transparent colour and colour mode.
#[path = "tests_ole_preview_adjust.rs"]
mod preview_adjust;
