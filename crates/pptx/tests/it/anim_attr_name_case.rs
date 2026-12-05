//! `p:attrName` values are case-insensitive (ECMA-376 Part 1 §19.5.7; PowerPoint treats the names as
//! case-insensitive): a Change Font Size written by another producer as `Style.FontSize` opens with
//! its size, like `style.fontSize`.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::anim::{AnimClass, Animation};
use deckcraft_model::{Presentation, Shape, ShapeId, defaults};

fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    let id = ShapeId(p.alloc_id().expect("id"));
    let sl = Arc::make_mut(&mut p.slides[0]);
    sl.shapes = vec![Shape { id, name: "Box".into(), xfrm: Some(Xfrm::new(100.0, 100.0, 200.0, 100.0)), ..Default::default() }];
    sl.animations = vec![Animation {
        shape: id,
        class: AnimClass::Emphasis,
        effect: "changeFontSize".into(),
        option: "increase".into(),
        duration_ms: 2000,
        amount: Some(2.0),
        ..Default::default()
    }];
    p
}

/// `bytes` with `from` replaced by `to` in ppt/slides/slide1.xml (every other part copied as is).
fn rewrite_slide(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for i in 0..zin.len() {
        let mut f = zin.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).expect("read");
        if name == "ppt/slides/slide1.xml" {
            let xml = String::from_utf8(data).expect("utf8");
            assert!(xml.contains(from), "slide has {from}");
            data = xml.replace(from, to).into_bytes();
        }
        out.start_file(name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

#[test]
fn mixed_case_style_font_size_keeps_the_size() {
    let bytes = deckcraft_pptx::export(&deck()).expect("export");
    let lower = deckcraft_pptx::import(&bytes).expect("import");
    let a = lower.slides[0].animations.first().expect("animation").clone();
    assert_eq!((a.effect.as_str(), a.amount), ("changeFontSize", Some(2.0)), "baseline");
    let mixed = rewrite_slide(&bytes, "<p:attrName>style.fontSize</p:attrName>", "<p:attrName>Style.FontSize</p:attrName>");
    let back = deckcraft_pptx::import(&mixed).expect("import mixed case");
    let b = back.slides[0].animations.first().expect("animation").clone();
    assert_eq!((b.effect.as_str(), b.amount), ("changeFontSize", Some(2.0)));
}
