use deckcraft_model::{PhotoAlbum, Shape, ShapeId, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::sync::Arc;

const P: &[u8] = b"http://schemas.openxmlformats.org/presentationml/2006/main";

type Element = (Vec<String>, BTreeMap<String, String>);

fn elements(bytes: &[u8], part: &str) -> Vec<Element> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(part).unwrap().read_to_string(&mut xml).unwrap();
    let mut reader = NsReader::from_str(&xml);
    let mut path = Vec::new();
    let mut out = Vec::new();
    loop {
        let (ns, event) = reader.read_resolved_event().unwrap();
        let start = matches!(event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let name = String::from_utf8(e.local_name().as_ref().to_vec()).unwrap();
                let mut here = path.clone();
                here.push(name);
                if matches!(ns, ResolveResult::Bound(n) if n.as_ref() == P) {
                    let attrs = e
                        .attributes()
                        .map(|a| {
                            let a = a.unwrap();
                            (
                                String::from_utf8(a.key.as_ref().to_vec()).unwrap(),
                                a.normalized_value(quick_xml::XmlVersion::default()).unwrap().into_owned(),
                            )
                        })
                        .collect();
                    out.push((here.clone(), attrs));
                }
                if start {
                    path = here;
                }
            }
            Event::End(_) => {
                path.pop().unwrap();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out
}

#[test]
fn optional_album_attributes_and_photo_flags_keep_their_owners() {
    for album in [
        None,
        Some(PhotoAlbum::default()),
        Some(PhotoAlbum { layout: Some("2pic2title".into()), frame: Some("frameStyle7".into()), bw: Some(false), show_captions: Some(true) }),
    ] {
        let mut p = defaults::new_presentation(None);
        p.photo_album = album.clone();
        p.tags.push(("neighbor".into(), "kept".into()));
        Arc::make_mut(&mut p.slides[0]).shapes = [Some(true), Some(false), None]
            .into_iter()
            .enumerate()
            .map(|(i, flag)| Shape { id: ShapeId(1000 + i as u32), is_photo: flag, ..Default::default() })
            .collect();
        for _ in 0..2 {
            let bytes = deckcraft_pptx::export(&p).unwrap();
            let pres = elements(&bytes, "ppt/presentation.xml");
            let children: Vec<_> = pres.iter().filter(|(path, _)| path.len() == 2).collect();
            let albums: Vec<_> = children.iter().filter(|(path, _)| path[1] == "photoAlbum").collect();
            if let Some(album) = &album {
                assert_eq!(albums.len(), 1);
                let mut expected = BTreeMap::new();
                for (key, value) in [
                    ("layout", album.layout.clone()),
                    ("frame", album.frame.clone()),
                    ("bw", album.bw.map(|b| if b { "1" } else { "0" }.into())),
                    ("showCaptions", album.show_captions.map(|b| if b { "1" } else { "0" }.into())),
                ] {
                    if let Some(value) = value {
                        expected.insert(key.into(), value);
                    }
                }
                assert_eq!(albums[0].1, expected);
                let position = |name| children.iter().position(|(path, _)| path[1] == name).unwrap();
                assert!(position("photoAlbum") < position("custDataLst"));
                assert!(position("photoAlbum") < position("defaultTextStyle"));
            } else {
                assert!(albums.is_empty());
            }
            let slide = elements(&bytes, "ppt/slides/slide1.xml");
            let flags: Vec<_> = slide
                .iter()
                .filter(|(path, _)| path == &["sld", "cSld", "spTree", "sp", "nvSpPr", "nvPr"])
                .map(|(_, attrs)| attrs.get("isPhoto").map(String::as_str))
                .collect();
            assert_eq!(flags, [Some("1"), Some("0"), None]);
            p = deckcraft_pptx::import(&bytes).unwrap();
            assert_eq!(p.photo_album, album);
            assert_eq!(p.tags, [("neighbor".into(), "kept".into())]);
            assert_eq!(p.slides[0].shapes.len(), 3);
        }
    }
}

#[test]
fn picture_photo_identity_stays_on_each_picture() {
    use deckcraft_model::{ShapeKind, style::PictureFill};
    let mut p = defaults::new_presentation(None);
    let mut png = Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(1, 1).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let media = p.add_media("synthetic.png", "image/png", png.into_inner()).unwrap();
    Arc::make_mut(&mut p.slides[0]).shapes = [Some(true), None, Some(false)]
        .into_iter()
        .enumerate()
        .map(|(i, flag)| Shape {
            id: ShapeId(2000 + i as u32),
            name: format!("picture-{i}"),
            is_photo: flag,
            kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
            ..Default::default()
        })
        .collect();
    for _ in 0..2 {
        let bytes = deckcraft_pptx::export(&p).unwrap();
        let slide = elements(&bytes, "ppt/slides/slide1.xml");
        let flags: Vec<_> = slide
            .iter()
            .filter(|(path, _)| path == &["sld", "cSld", "spTree", "pic", "nvPicPr", "nvPr"])
            .map(|(_, attrs)| attrs.get("isPhoto").map(String::as_str))
            .collect();
        assert_eq!(flags, [Some("1"), None, Some("0")]);
        p = deckcraft_pptx::import(&bytes).unwrap();
        assert_eq!(p.slides[0].shapes.len(), 3);
        for (i, shape) in p.slides[0].shapes.iter().enumerate() {
            assert_eq!(shape.name, format!("picture-{i}"));
            assert!(matches!(shape.kind, ShapeKind::Picture { .. }));
        }
    }
}
