//! OpenDocument (.odp): a picture's crop (`fo:clip`, ODF 1.3 Part 3 §20.179), flips (`style:mirror`,
//! §20.312), transparency (`draw:image-opacity`, §20.142), colour mode (`draw:color-mode`, §20.135) and
//! brightness/contrast (`draw:luminance` §20.150, `draw:contrast` §20.134) open from .odp and survive
//! Save As .odp -> reopen.

use std::io::{Cursor, Write};

use deckcraft_geom::Xfrm;
use deckcraft_model::style::PictureFill;
use deckcraft_model::{LayoutType, Presentation, Shape, ShapeId, ShapeKind, defaults};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

/// A PNG header claiming 400 x 200 pixels (300 x 150 pt at 96 dpi). Never decoded.
fn png() -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    b.extend_from_slice(&400u32.to_be_bytes());
    b.extend_from_slice(&200u32.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b.extend_from_slice(&[0, 0, 0, 0, b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82]);
    b
}

fn odp(props: &str) -> Vec<u8> {
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles><style:style style:name="gr1" style:family="graphic"><style:graphic-properties {props}/></style:style></office:automatic-styles><office:body><office:presentation><draw:page draw:name="One"><draw:frame draw:name="Pic" draw:style-name="gr1" svg:x="1cm" svg:y="1cm" svg:width="8cm" svg:height="4cm"><draw:image xlink:href="Pictures/a.png"/></draw:frame></draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    z.start_file("Pictures/a.png", stored).expect("start");
    z.write_all(&png()).expect("write");
    z.finish().expect("finish").into_inner()
}

fn pic(p: &Presentation) -> (&Shape, &PictureFill) {
    p.slides[0]
        .shapes
        .iter()
        .find_map(|s| match &s.kind {
            ShapeKind::Picture { fill } => Some((s, fill)),
            _ => None,
        })
        .expect("a picture")
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.005
}

#[test]
fn clip_mirror_opacity_and_adjustments_open_from_odp() {
    // rect(top, right, bottom, left) on a 300 x 150 pt image: crop l .1, t .2, r .25, b 0.
    let p = deckcraft_pptx::import_odp(&odp(
        r#"draw:fill="none" fo:clip="rect(1.0583cm, 2.6458cm, 0cm, 1.0583cm)" style:mirror="horizontal" draw:image-opacity="60%" draw:luminance="20%" draw:contrast="-30%""#,
    ))
    .expect("import");
    let (s, f) = pic(&p);
    let want = [0.1, 0.2, 0.25, 0.0];
    for (k, (got, want)) in f.crop.iter().zip(want).enumerate() {
        assert!(near(*got, want), "crop[{k}] {got} vs {want}: {:?}", f.crop);
    }
    let x = s.xfrm.as_ref().expect("xfrm");
    assert!(x.flip_h && !x.flip_v, "mirror=horizontal -> flip_h only");
    assert!(f.alpha.is_some_and(|a| near(a, 0.6)), "alpha {:?}", f.alpha);
    assert!(near(f.adjust.brightness, 0.2) && near(f.adjust.contrast, -0.3), "{:?}", f.adjust);
    assert!(!f.adjust.grayscale);
}

#[test]
fn greyscale_and_watermark_colour_modes() {
    let p = deckcraft_pptx::import_odp(&odp(r#"draw:fill="none" draw:color-mode="greyscale" style:mirror="vertical""#)).expect("import");
    let (s, f) = pic(&p);
    assert!(f.adjust.grayscale);
    let x = s.xfrm.as_ref().expect("xfrm");
    assert!(x.flip_v && !x.flip_h);
    let p = deckcraft_pptx::import_odp(&odp(r#"draw:fill="none" draw:color-mode="watermark""#)).expect("import");
    let (_, f) = pic(&p);
    assert!(near(f.adjust.brightness, 0.7) && near(f.adjust.contrast, -0.7), "washout: {:?}", f.adjust);
}

#[test]
fn a_plain_picture_keeps_defaults() {
    let p = deckcraft_pptx::import_odp(&odp(r#"draw:fill="none""#)).expect("import");
    let (s, f) = pic(&p);
    assert_eq!(f.crop, [0.0; 4]);
    assert_eq!(f.alpha, None);
    assert!(!f.adjust.grayscale && f.adjust.brightness == 0.0 && f.adjust.contrast == 0.0);
    let x = s.xfrm.as_ref().expect("xfrm");
    assert!(!x.flip_h && !x.flip_v);
}

#[test]
fn picture_properties_survive_save_as_odp() {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let media = p.add_media("a.png", "image/png", png()).expect("media");
    let mut fill = PictureFill { media, crop: [0.1, 0.2, 0.25, 0.0], alpha: Some(0.6), ..Default::default() };
    fill.adjust.grayscale = true;
    fill.adjust.brightness = 0.2;
    fill.adjust.contrast = -0.3;
    let id = ShapeId(p.alloc_id().expect("id"));
    slide.shapes.push(Shape {
        id,
        name: "Pic".into(),
        xfrm: Some(Xfrm { x: 50.0, y: 50.0, w: 200.0, h: 100.0, flip_h: true, flip_v: true, ..Default::default() }),
        kind: ShapeKind::Picture { fill },
        ..Default::default()
    });
    p.slides.push(slide.into());
    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("reopen");
    let (s, f) = pic(&back);
    for (k, (got, want)) in f.crop.iter().zip([0.1, 0.2, 0.25, 0.0]).enumerate() {
        assert!(near(*got, want), "crop[{k}] {got} vs {want}");
    }
    let x = s.xfrm.as_ref().expect("xfrm");
    assert!(x.flip_h && x.flip_v);
    assert!(f.alpha.is_some_and(|a| near(a, 0.6)), "alpha {:?}", f.alpha);
    assert!(f.adjust.grayscale);
    assert!(near(f.adjust.brightness, 0.2) && near(f.adjust.contrast, -0.3), "{:?}", f.adjust);
}
