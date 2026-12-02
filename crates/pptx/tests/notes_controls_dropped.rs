//! PowerPoint accepts ActiveX controls (`p:controls`) only on slides, layouts and slide masters,
//! not in the common slide data of a notes page, the notes master or the handout master
//! ([MS-OI29500] 2.1.1121; ECMA-376 Part 1 §19.3.1.16). A control shape that ends up on one of
//! those pages is saved as a plain picture in the shape tree instead.
use std::io::{Cursor, Read, Write};

use std::sync::Arc;

use deckcraft_model::{Master, Presentation, Shape, defaults};

const CONTROLS: &str = r#"<p:controls><p:control spid="3074" name="WindowsMediaPlayer1" r:id="rIdAx1" imgW="2540000" imgH="1905000"/><p:control name="ShockwaveFlash1" r:id="rIdAx2" imgW="914400" imgH="457200"><p:pic><p:nvPicPr><p:cNvPr id="77" name="ShockwaveFlash1"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdPic"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="3810000" y="2540000"/><a:ext cx="914400" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:control></p:controls>"#;

const VML: &str = r#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><v:shape id="WindowsMediaPlayer1" o:spid="_x0000_s3074" style="position:absolute;left:100pt;top:50pt;width:200pt;height:150pt"><v:imagedata o:relid="rIdImg" o:title=""/></v:shape></xml>"#;

const VML_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/player.png"/></Relationships>"#;

const SLIDE_RELS: &str = r#"<Relationship Id="rIdVml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing" Target="../drawings/vmlDrawing1.vml"/><Relationship Id="rIdAx1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/control" Target="../activeX/activeX1.xml"/><Relationship Id="rIdAx2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/control" Target="../activeX/activeX2.xml"/><Relationship Id="rIdPic" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/flash.png"/>"#;

const AX1: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><ax:ocx ax:classid="{6BF52A52-394A-11D3-B153-00C04F79FAA6}" ax:persistence="persistStorage" r:id="rIdBin" xmlns:ax="http://schemas.microsoft.com/office/2006/activeX" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/>"#;
const AX1_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdBin" Type="http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary" Target="activeX1.bin"/></Relationships>"#;
const AX1_BIN: &[u8] = b"\xd0\xcf\x11\xe0 pretend compound file for the media player";
const AX2: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><ax:ocx ax:classid="{D27CDB6E-AE6D-11CF-96B8-444553540000}" ax:persistence="persistPropertyBag" xmlns:ax="http://schemas.microsoft.com/office/2006/activeX"><ax:ocxPr ax:name="Movie" ax:value="clip.swf"/></ax:ocx>"#;

const CT_AX: &str = r#"<Override PartName="/ppt/activeX/activeX1.xml" ContentType="application/vnd.ms-office.activeX+xml"/><Override PartName="/ppt/activeX/activeX2.xml" ContentType="application/vnd.ms-office.activeX+xml"/><Default Extension="bin" ContentType="application/vnd.ms-office.activeX"/><Default Extension="vml" ContentType="application/vnd.openxmlformats-officedocument.vmlDrawing"/>"#;

fn png(rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 3, image::Rgb(rgb))).write_to(&mut out, image::ImageFormat::Png).expect("png");
    out.into_inner()
}

fn red() -> Vec<u8> {
    png([255, 0, 0])
}

fn blue() -> Vec<u8> {
    png([0, 0, 255])
}

/// A new deck whose first slide carries the two controls, the VML drawing and the ActiveX parts.
fn deck() -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).expect("entry");
        let mut d = vec![];
        f.read_to_end(&mut d).expect("read");
        let name = f.name().to_string();
        let s = String::from_utf8(d.clone()).unwrap_or_default();
        if name == "ppt/slides/slide1.xml" {
            let at = s.find("</p:spTree>").expect("spTree") + "</p:spTree>".len();
            d = format!("{}{CONTROLS}{}", &s[..at], &s[at..]).into_bytes();
        } else if name == "ppt/slides/_rels/slide1.xml.rels" {
            d = s.replace("</Relationships>", &format!("{SLIDE_RELS}</Relationships>")).into_bytes();
        } else if name == "[Content_Types].xml" {
            // Drop any existing defaults for the extensions we declare, then add ours.
            let mut t = s;
            for ext in ["bin", "vml"] {
                while let Some(a) = t.find(&format!("<Default Extension=\"{ext}\"")) {
                    let b = a + t[a..].find("/>").expect("default end") + 2;
                    t.replace_range(a..b, "");
                }
            }
            d = t.replace("</Types>", &format!("{CT_AX}</Types>")).into_bytes();
        }
        out.start_file(name, o).expect("start");
        out.write_all(&d).expect("write");
    }
    for (name, data) in [
        ("ppt/drawings/vmlDrawing1.vml", VML.as_bytes().to_vec()),
        ("ppt/drawings/_rels/vmlDrawing1.vml.rels", VML_RELS.as_bytes().to_vec()),
        ("ppt/activeX/activeX1.xml", AX1.as_bytes().to_vec()),
        ("ppt/activeX/_rels/activeX1.xml.rels", AX1_RELS.as_bytes().to_vec()),
        ("ppt/activeX/activeX1.bin", AX1_BIN.to_vec()),
        ("ppt/activeX/activeX2.xml", AX2.as_bytes().to_vec()),
        ("ppt/media/player.png", red()),
        ("ppt/media/flash.png", blue()),
    ] {
        out.start_file(name, o).expect("start");
        out.write_all(&data).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

type Zip = zip::ZipArchive<Cursor<Vec<u8>>>;

fn text(z: &mut Zip, n: &str) -> String {
    let mut d = vec![];
    z.by_name(n).unwrap_or_else(|_| panic!("part {n} missing")).read_to_end(&mut d).expect("read");
    String::from_utf8(d).expect("utf8")
}

fn names(z: &Zip) -> Vec<String> {
    z.file_names().map(str::to_string).collect()
}

fn control(p: &Presentation) -> Shape {
    p.slides[0].shapes.iter().find(|s| s.name == "ShockwaveFlash1").expect("control imported").clone()
}

fn first_part(z: &Zip, prefix: &str) -> String {
    let mut n: Vec<String> = names(z).into_iter().filter(|n| n.starts_with(prefix) && n.ends_with(".xml") && !n.contains("_rels")).collect();
    n.sort();
    n.into_iter().next().unwrap_or_else(|| panic!("no part under {prefix}"))
}

fn rels_of(part: &str) -> String {
    let (folder, file) = part.rsplit_once('/').expect("folder");
    format!("{folder}/_rels/{file}.rels")
}

/// The page `part` has no controls, keeps the control as a `p:pic` in its tree, and its rels hold
/// no control relationship.
fn check_page(z: &mut Zip, part: &str) {
    let xml = text(z, part);
    assert!(!xml.contains("<p:controls") && !xml.contains("<p:control "), "{part}: no p:controls allowed here: {xml}");
    let tree = &xml[xml.find("<p:spTree>").expect("spTree")..xml.find("</p:spTree>").expect("spTree end")];
    let at = tree.find("name=\"ShockwaveFlash1\"").unwrap_or_else(|| panic!("{part}: the control is kept as a shape: {tree}"));
    let pic = tree[..at].rfind("<p:pic>").expect("written as a p:pic");
    assert!(!tree[pic..at].contains("</p:pic>"), "{part}: the name belongs to that p:pic");
    let rels = rels_of(part);
    if names(z).contains(&rels) {
        let r = text(z, &rels);
        assert!(!r.contains("/relationships/control\""), "{part}: no control relationship: {r}");
    }
}

fn saved(p: &Presentation) -> Zip {
    zip::ZipArchive::new(Cursor::new(deckcraft_pptx::export(p).expect("export"))).expect("zip")
}

#[test]
fn a_control_on_a_notes_page_is_saved_as_a_picture() {
    let mut p = deckcraft_pptx::import(&deck()).expect("import");
    let c = control(&p);
    Arc::make_mut(&mut p.slides[0]).notes_shapes.push(c);
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(bytes.clone())).expect("zip");
    let notes = first_part(&z, "ppt/notesSlides/");
    check_page(&mut z, &notes);
    let slide = text(&mut z, "ppt/slides/slide1.xml");
    assert_eq!(slide.matches("<p:control ").count(), 2, "the slide keeps both controls");
    let back = deckcraft_pptx::import(&bytes).expect("reimport");
    assert!(back.slides[0].notes_shapes.iter().any(|s| s.name == "ShockwaveFlash1"), "the notes picture survives a reload");
}

#[test]
fn a_control_on_the_notes_master_is_saved_as_a_picture() {
    let mut p = deckcraft_pptx::import(&deck()).expect("import");
    let c = control(&p);
    let mut nm = p.notes_master.as_deref().cloned().unwrap_or_else(|| p.masters[0].as_ref().clone());
    nm.shapes.push(c);
    p.notes_master = Some(Arc::new(nm));
    let mut z = saved(&p);
    let part = first_part(&z, "ppt/notesMasters/");
    check_page(&mut z, &part);
}

#[test]
fn a_control_on_the_handout_master_is_saved_as_a_picture() {
    let mut p = deckcraft_pptx::import(&deck()).expect("import");
    let c = control(&p);
    let mut hm: Master = p.handout_master.as_deref().cloned().unwrap_or_else(|| p.masters[0].as_ref().clone());
    hm.shapes.push(c);
    p.handout_master = Some(Arc::new(hm));
    let mut z = saved(&p);
    let part = first_part(&z, "ppt/handoutMasters/");
    check_page(&mut z, &part);
}
