//! A 3-D model as PowerPoint writes it: `p:graphicFrame` + `am3d:model3d r:embed` in an
//! `mc:Choice Requires="am3d"`, with a poster picture as the fallback. Open + save must keep the
//! model part, its camera/rotation/lights and the poster.

use std::io::{Cursor, Read, Write};

use deckcraft_geom::Xfrm;
use deckcraft_model::{Presentation, Shape, defaults};

const MODEL_REL: &str = "http://schemas.microsoft.com/office/2017/06/relationships/model3d";
const IMAGE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

fn png(rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 4, image::Rgb(rgb))).write_to(&mut out, image::ImageFormat::Png).expect("png");
    out.into_inner()
}

fn glb() -> Vec<u8> {
    b"glTF\x02\x00\x00\x00\x0e\x00\x00\x00\x2a\x3d".to_vec()
}

/// The `am3d:model3d` children that must come back unchanged.
const KEPT: [&str; 6] = [
    r#"<am3d:perspective fov="2700000"/>"#,
    r#"<am3d:rot ax="339745" ay="1192550" az="115842"/>"#,
    r#"<am3d:meterPerModelUnit n="61067647" d="1000000"/>"#,
    r#"<am3d:objViewport viewportSz="5318587"/>"#,
    r#"<am3d:intensity n="9765625" d="1000000"/>"#,
    r#"<am3d:pos x="21959998" y="70920001" z="16344003"/>"#,
];

fn frame() -> String {
    let model = r#"<am3d:model3d r:embed="rIdModel"><am3d:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2540000" cy="1905000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></am3d:spPr><am3d:camera><am3d:pos x="0" y="0" z="80938013"/><am3d:up dx="0" dy="36000000" dz="0"/><am3d:lookAt x="0" y="0" z="0"/><am3d:perspective fov="2700000"/></am3d:camera><am3d:trans><am3d:meterPerModelUnit n="61067647" d="1000000"/><am3d:preTrans dx="0" dy="-2" dz="1153533"/><am3d:scale><am3d:sx n="1000000" d="1000000"/><am3d:sy n="1000000" d="1000000"/><am3d:sz n="1000000" d="1000000"/></am3d:scale><am3d:rot ax="339745" ay="1192550" az="115842"/><am3d:postTrans dx="0" dy="0" dz="0"/></am3d:trans><am3d:raster rName="Office3DRenderer" rVer="16.0.8326"><am3d:blip r:embed="rIdRaster"/></am3d:raster><am3d:objViewport viewportSz="5318587"/><am3d:ambientLight><am3d:clr><a:scrgbClr r="50000" g="50000" b="50000"/></am3d:clr><am3d:illuminance n="500000" d="1000000"/></am3d:ambientLight><am3d:ptLight rad="0"><am3d:clr><a:scrgbClr r="100000" g="75000" b="50000"/></am3d:clr><am3d:intensity n="9765625" d="1000000"/><am3d:pos x="21959998" y="70920001" z="16344003"/></am3d:ptLight></am3d:model3d>"#;
    format!(
        r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Choice xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" Requires="am3d"><p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="4" name="3D Model 3" descr="Smiling face"/><p:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x="508000" y="635000"/><a:ext cx="2540000" cy="1905000"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/drawing/2017/model3d">{model}</a:graphicData></a:graphic></p:graphicFrame></mc:Choice><mc:Fallback><p:pic><p:nvPicPr><p:cNvPr id="4" name="3D Model 3" descr="Smiling face"/><p:cNvPicPr><a:picLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdPoster"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="508000" y="635000"/><a:ext cx="2540000" cy="1905000"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></mc:Fallback></mc:AlternateContent>"#
    )
}

/// A new deck whose first slide carries the model frame, its model, raster and poster parts.
fn deck(model: &[u8], raster: &[u8], poster: &[u8]) -> Vec<u8> {
    let base = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(base)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        if name == "ppt/slides/slide1.xml" {
            d = String::from_utf8(d).expect("utf8").replacen("</p:spTree>", &format!("{}</p:spTree>", frame()), 1).into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            let rels = format!(
                r#"<Relationship Id="rIdModel" Type="{MODEL_REL}" Target="../media/model3d1.glb"/><Relationship Id="rIdRaster" Type="{IMAGE_REL}" Target="../media/raster1.png"/><Relationship Id="rIdPoster" Type="{IMAGE_REL}" Target="../media/poster1.png"/></Relationships>"#
            );
            d = String::from_utf8(d).expect("utf8").replacen("</Relationships>", &rels, 1).into_bytes();
        } else if name == "[Content_Types].xml" {
            d = String::from_utf8(d)
                .expect("utf8")
                .replacen("</Types>", r#"<Default Extension="glb" ContentType="model/gltf-binary"/></Types>"#, 1)
                .into_bytes();
        }
        out.start_file(name, o).expect("start");
        out.write_all(&d).expect("write");
    }
    for (name, data) in [("ppt/media/model3d1.glb", model), ("ppt/media/raster1.png", raster), ("ppt/media/poster1.png", poster)] {
        out.start_file(name, o).expect("start");
        out.write_all(data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn zip_text(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = z.by_name(name).unwrap_or_else(|_| panic!("no {name}"));
    let mut d = String::new();
    f.read_to_string(&mut d).expect("read");
    d
}

/// The bytes of the part `rel_id` points to from slide 1, with the relationship's type.
fn rel_part(bytes: &[u8], rel_id: &str) -> (String, Vec<u8>) {
    let rels = zip_text(bytes, "ppt/slides/_rels/slide1.xml.rels");
    let start = rels.find(&format!(r#"Id="{rel_id}""#)).unwrap_or_else(|| panic!("no relationship {rel_id}"));
    let open = rels[..start].rfind("<Relationship ").expect("open");
    let end = open + rels[open..].find("/>").expect("end");
    let el = &rels[open..end];
    let attr = |k: &str| {
        let s = el.find(&format!(r#"{k}=""#)).unwrap_or_else(|| panic!("no {k} in {el}")) + k.len() + 2;
        el[s..s + el[s..].find('"').expect("quote")].to_string()
    };
    let target = attr("Target");
    let name = match target.strip_prefix("../") {
        Some(t) => format!("ppt/{t}"),
        None => target.trim_start_matches('/').to_string(),
    };
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = z.by_name(&name).unwrap_or_else(|_| panic!("no part {name}"));
    let mut d = vec![];
    f.read_to_end(&mut d).expect("read");
    (attr("Type"), d)
}

/// The `r:embed` value of the first `tag` element after `from` in `xml`.
fn embed_after(xml: &str, from: &str, tag: &str) -> String {
    let at = xml.find(from).unwrap_or_else(|| panic!("no {from} in slide"));
    let rest = &xml[at..];
    let t = rest.find(tag).unwrap_or_else(|| panic!("no {tag} after {from}"));
    let rest = &rest[t..];
    let s = rest.find(r#"r:embed=""#).expect("r:embed") + 9;
    rest[s..s + rest[s..].find('"').expect("quote")].to_string()
}

fn models(p: &Presentation) -> Vec<&Shape> {
    p.slides[0].shapes.iter().filter(|s| s.name == "3D Model 3").collect()
}

fn check_saved(bytes: &[u8], model: &[u8], raster: &[u8], poster: &[u8], off: (i64, i64)) {
    let slide = zip_text(bytes, "ppt/slides/slide1.xml");
    assert!(slide.contains(r#"Requires="am3d""#), "model choice missing: {slide}");
    assert!(slide.contains(r#"uri="http://schemas.microsoft.com/office/drawing/2017/model3d""#), "model graphicData missing");
    for k in KEPT {
        assert!(slide.contains(k), "{k} was not kept");
    }
    let (ty, data) = rel_part(bytes, &embed_after(&slide, "<am3d:model3d", "<am3d:model3d"));
    assert_eq!(ty, MODEL_REL);
    assert_eq!(data, model, "the .glb part");
    let (ty, data) = rel_part(bytes, &embed_after(&slide, "<am3d:raster", "<am3d:blip"));
    assert_eq!(ty, IMAGE_REL);
    assert_eq!(data, raster, "the raster view");
    let (ty, data) = rel_part(bytes, &embed_after(&slide, "<mc:Fallback", "<a:blip"));
    assert_eq!(ty, IMAGE_REL);
    assert_eq!(data, poster, "the fallback poster");
    let want = format!(r#"<a:off x="{}" y="{}"/>"#, off.0, off.1);
    let choice = &slide[slide.find(r#"Requires="am3d""#).unwrap()..slide.find("<mc:Fallback").unwrap()];
    let frame_xfrm = &choice[choice.find("<p:xfrm>").expect("frame p:xfrm")..];
    assert!(frame_xfrm.starts_with(&format!("<p:xfrm>{want}")), "frame position: {}", &frame_xfrm[..80.min(frame_xfrm.len())]);
    let fallback = &slide[slide.find("<mc:Fallback").unwrap()..];
    assert!(fallback.contains(&want), "fallback position");
    // am3d:spPr keeps its own (model-space) frame.
    assert!(choice.contains(r#"<am3d:spPr><a:xfrm><a:off x="0" y="0"/>"#), "am3d:spPr frame changed");
}

#[test]
fn a_graphic_frame_model_is_one_shape_not_its_poster() {
    let bytes = deck(&glb(), &png([1, 2, 3]), &png([200, 30, 40]));
    let p = deckcraft_pptx::import(&bytes).expect("import");
    let found = models(&p);
    assert_eq!(found.len(), 1, "one shape for the model");
    assert_eq!(found[0].xfrm, Some(Xfrm::new(40.0, 50.0, 200.0, 150.0)));
}

#[test]
fn a_graphic_frame_model_survives_open_and_save_twice() {
    let (model, raster, poster) = (glb(), png([1, 2, 3]), png([200, 30, 40]));
    let p = deckcraft_pptx::import(&deck(&model, &raster, &poster)).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    check_saved(&once, &model, &raster, &poster, (508000, 635000));
    let twice = deckcraft_pptx::export(&deckcraft_pptx::import(&once).expect("reimport")).expect("export");
    check_saved(&twice, &model, &raster, &poster, (508000, 635000));
}

#[test]
fn a_moved_model_saves_at_its_new_place() {
    let (model, raster, poster) = (glb(), png([1, 2, 3]), png([200, 30, 40]));
    let mut p = deckcraft_pptx::import(&deck(&model, &raster, &poster)).expect("import");
    let s = std::sync::Arc::make_mut(&mut p.slides[0]).shapes.iter_mut().find(|s| s.name == "3D Model 3").expect("model shape");
    s.xfrm = Some(Xfrm::new(100.0, 60.0, 200.0, 150.0));
    let saved = deckcraft_pptx::export(&p).expect("export");
    // 100 pt = 1270000 EMU, 60 pt = 762000 EMU.
    check_saved(&saved, &model, &raster, &poster, (1270000, 762000));
}

#[test]
fn a_frame_without_its_model_part_falls_back_to_the_poster() {
    let (raster, poster) = (png([1, 2, 3]), png([200, 30, 40]));
    let bytes = deck(&glb(), &raster, &poster);
    // Drop the .glb part from the package.
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let name = f.name().to_string();
        if name.ends_with(".glb") {
            continue;
        }
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        out.start_file(name, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    let p = deckcraft_pptx::import(&out.finish().expect("finish").into_inner()).expect("import");
    assert_eq!(models(&p).len(), 1, "the poster picture stands in");
}
