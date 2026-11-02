//! ActiveX controls (`p:controls`): an old-style control whose picture and position are only in the
//! slide's VML drawing, and a modern one with its own `p:pic`. Both are drawn as their picture and
//! both survive saving with their ActiveX part (and its binary) intact.

use std::io::{Cursor, Read, Write};

use deckcraft_model::{Presentation, Shape, ShapeKind, defaults};

const CONTROLS: &str = r#"<p:controls><p:control spid="3074" name="WindowsMediaPlayer1" r:id="rIdAx1" imgW="2540000" imgH="1905000"/><p:control name="ShockwaveFlash1" r:id="rIdAx2" imgW="914400" imgH="457200"><p:pic><p:nvPicPr><p:cNvPr id="77" name="ShockwaveFlash1"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rIdPic"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="3810000" y="2540000"/><a:ext cx="914400" cy="457200"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic></p:control></p:controls>"#;

const VML: &str = r#"<xml xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office"><v:shape id="WindowsMediaPlayer1" o:spid="_x0000_s3074" style="position:absolute;left:100pt;top:50pt;width:200pt;height:150pt"><v:imagedata o:relid="rIdImg" o:title=""/></v:shape></xml>"#;

const VML_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdImg" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/player.png"/></Relationships>"#;

const SLIDE_RELS: &str = r#"<Relationship Id="rIdVml" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/vmlDrawing" Target="../drawings/vmlDrawing1.vml"/><Relationship Id="rIdAx1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/control" Target="../activeX/activeX1.xml"/><Relationship Id="rIdAx2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/control" Target="../activeX/activeX2.xml"/><Relationship Id="rIdPic" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/flash.png"/>"#;

const AX1: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><ax:ocx ax:classid="{6BF52A52-394A-11D3-B153-00C04F79FAA6}" ax:persistence="persistStorage" r:id="rIdBin" xmlns:ax="http://schemas.microsoft.com/office/2006/activeX" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"/>"#;
const AX1_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rIdBin" Type="http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary" Target="activeX1.bin"/></Relationships>"#;
const AX1_BIN: &[u8] = b"\xd0\xcf\x11\xe0 pretend compound file for the media player";
const AX2: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?><ax:ocx ax:classid="{D27CDB6E-AE6D-11CF-96B8-444553540000}" ax:persistence="persistPropertyBag" xmlns:ax="http://schemas.microsoft.com/office/2006/activeX"><ax:ocxPr ax:name="Movie" ax:value="clip.swf"/></ax:ocx>"#;

const CT_AX: &str = r#"<Override PartName="/ppt/activeX/activeX1.xml" ContentType="application/vnd.ms-office.activeX+xml"/><Override PartName="/ppt/activeX/activeX2.xml" ContentType="application/vnd.ms-office.activeX+xml"/><Default Extension="bin" ContentType="application/vnd.ms-office.activeX"/><Default Extension="vml" ContentType="application/vnd.openxmlformats-officedocument.vmlDrawing"/>"#;

const REL_CONTROL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/control";
const REL_AX_BIN: &str = "http://schemas.microsoft.com/office/2006/relationships/activeXControlBinary";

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

fn read(z: &mut Zip, n: &str) -> Vec<u8> {
    let mut d = vec![];
    z.by_name(n).unwrap_or_else(|_| panic!("part {n} missing")).read_to_end(&mut d).expect("read");
    d
}

fn text(z: &mut Zip, n: &str) -> String {
    String::from_utf8(read(z, n)).expect("utf8")
}

/// The relationship `id` in a rels part: (type, target).
fn rel(rels: &str, id: &str) -> (String, String) {
    let r = rels.split("<Relationship ").find(|r| r.contains(&format!("Id=\"{id}\""))).unwrap_or_else(|| panic!("relationship {id} in {rels}"));
    let attr = |n: &str| r.split(&format!("{n}=\"")).nth(1).and_then(|s| s.split('"').next()).unwrap_or_default().to_string();
    (attr("Type"), attr("Target"))
}

/// `base` is the folder of the source part (`ppt/slides`); targets are relative to it.
fn resolve(base: &str, target: &str) -> String {
    let mut parts: Vec<&str> = base.split('/').collect();
    for seg in target.split('/') {
        match seg {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            s => parts.push(s),
        }
    }
    parts.join("/")
}

fn attr<'a>(el: &'a str, n: &str) -> Option<&'a str> {
    el.split(&format!(" {n}=\"")).nth(1).and_then(|s| s.split('"').next())
}

fn shape<'a>(p: &'a Presentation, name: &str) -> &'a Shape {
    p.slides[0]
        .shapes
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no shape named {name}: {:?}", p.slides[0].shapes.iter().map(|s| &s.name).collect::<Vec<_>>()))
}

/// The bytes of the picture a shape is drawn with (a picture, or a kept object's preview).
fn picture_bytes(p: &Presentation, s: &Shape) -> Option<Vec<u8>> {
    let id = match &s.kind {
        ShapeKind::Picture { fill } => Some(fill.media),
        ShapeKind::Opaque { preview, .. } => *preview,
        _ => None,
    }?;
    p.media.iter().find(|m| m.id == id).map(|m| m.data.as_ref().clone())
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn an_old_control_is_drawn_with_its_vml_picture_at_its_vml_position() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    let s = shape(&p, "WindowsMediaPlayer1");
    assert_eq!(picture_bytes(&p, s), Some(red()), "the VML imagedata is the picture");
    let x = s.xfrm.expect("position from the VML style");
    assert!(near(x.x, 100.0) && near(x.y, 50.0) && near(x.w, 200.0) && near(x.h, 150.0), "{x:?}");
}

#[test]
fn a_modern_control_is_drawn_with_its_own_picture() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    let s = shape(&p, "ShockwaveFlash1");
    assert_eq!(picture_bytes(&p, s), Some(blue()));
    let x = s.xfrm.expect("position from p:pic");
    // 3810000 x 2540000 EMU offset, 914400 x 457200 EMU size.
    assert!(near(x.x, 300.0) && near(x.y, 200.0) && near(x.w, 72.0) && near(x.h, 36.0), "{x:?}");
}

/// Checks a saved deck: both controls are in `p:controls`, each with its ActiveX part (and the
/// media player's binary) byte for byte, and a `p:pic` carrying its picture.
fn check_saved(out: Vec<u8>) {
    let mut z = zip::ZipArchive::new(Cursor::new(out)).expect("zip");
    let slide = text(&mut z, "ppt/slides/slide1.xml");
    let rels = text(&mut z, "ppt/slides/_rels/slide1.xml.rels");
    let ct = text(&mut z, "[Content_Types].xml");
    let tree_end = slide.find("</p:spTree>").expect("spTree");
    let c0 = slide.find("<p:controls>").expect("p:controls written");
    assert!(c0 > tree_end, "p:controls comes after p:spTree");
    let controls = &slide[c0..slide.find("</p:controls>").expect("controls end")];
    for (name, ax, bin, pic, img) in
        [("WindowsMediaPlayer1", AX1, Some(AX1_BIN), red(), ("2540000", "1905000")), ("ShockwaveFlash1", AX2, None, blue(), ("914400", "457200"))]
    {
        let at = controls.find(&format!("name=\"{name}\"")).unwrap_or_else(|| panic!("{name} control written: {controls}"));
        let start = controls[..at].rfind("<p:control ").expect("control start");
        let end = controls[start..].find("</p:control>").map(|e| start + e).unwrap_or(controls.len());
        let el = &controls[start..end];
        let head = &el[..el.find('>').expect("tag end")];
        assert_eq!(attr(head, "imgW"), Some(img.0), "{name} imgW");
        assert_eq!(attr(head, "imgH"), Some(img.1), "{name} imgH");
        let rid = attr(head, "r:id").expect("control r:id");
        let (kind, target) = rel(&rels, rid);
        assert_eq!(kind, REL_CONTROL, "{name}");
        let part = resolve("ppt/slides", &target);
        assert_eq!(text(&mut z, &part), ax, "{name}: ActiveX part kept byte for byte");
        let file = part.rsplit('/').next().expect("file");
        assert!(ct.contains(&format!("PartName=\"/{part}\" ContentType=\"application/vnd.ms-office.activeX+xml\"")), "{part} content type");
        if let Some(bin) = bin {
            let folder = &part[..part.rfind('/').expect("folder")];
            let prels = text(&mut z, &format!("{folder}/_rels/{file}.rels"));
            let id = prels.split("Id=\"").nth(1).and_then(|s| s.split('"').next()).expect("binary relationship");
            let (k, t) = rel(&prels, id);
            assert_eq!(k, REL_AX_BIN);
            let bpart = resolve(folder, &t);
            assert_eq!(read(&mut z, &bpart), bin, "{name}: ActiveX binary kept");
            let ext = bpart.rsplit('.').next().expect("ext");
            assert!(
                ct.contains(&format!("PartName=\"/{bpart}\" ContentType=\"application/vnd.ms-office.activeX\""))
                    || ct.contains(&format!("Extension=\"{ext}\" ContentType=\"application/vnd.ms-office.activeX\"")),
                "{bpart} content type"
            );
        }
        let blip = el
            .split("r:embed=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .unwrap_or_else(|| panic!("{name}: p:pic with a blip inside the control: {el}"));
        let (_, t) = rel(&rels, blip);
        assert_eq!(read(&mut z, &resolve("ppt/slides", &t)), pic, "{name}: picture kept");
    }
}

#[test]
fn both_controls_and_their_activex_parts_survive_saving() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    check_saved(deckcraft_pptx::export(&p).expect("export"));
}

#[test]
fn a_saved_deck_reopens_and_saves_the_same_controls_again() {
    let p = deckcraft_pptx::import(&deck()).expect("import");
    let once = deckcraft_pptx::export(&p).expect("export");
    let p2 = deckcraft_pptx::import(&once).expect("reimport");
    let s = shape(&p2, "WindowsMediaPlayer1");
    assert_eq!(picture_bytes(&p2, s), Some(red()));
    let x = s.xfrm.expect("position");
    assert!(near(x.x, 100.0) && near(x.y, 50.0) && near(x.w, 200.0) && near(x.h, 150.0), "{x:?}");
    check_saved(deckcraft_pptx::export(&p2).expect("export again"));
}

#[test]
fn a_moved_control_saves_its_new_position() {
    let mut p = deckcraft_pptx::import(&deck()).expect("import");
    let s = std::sync::Arc::make_mut(&mut p.slides[0]).shapes.iter_mut().find(|s| s.name == "WindowsMediaPlayer1").expect("control");
    let mut x = s.xfrm.expect("position");
    x.x = 10.0;
    x.y = 20.0;
    s.xfrm = Some(x);
    let out = deckcraft_pptx::export(&p).expect("export");
    let p2 = deckcraft_pptx::import(&out).expect("reimport");
    let x = shape(&p2, "WindowsMediaPlayer1").xfrm.expect("position");
    assert!(near(x.x, 10.0) && near(x.y, 20.0) && near(x.w, 200.0) && near(x.h, 150.0), "{x:?}");
}

#[test]
fn a_deleted_control_leaves_no_controls_element() {
    let mut p = deckcraft_pptx::import(&deck()).expect("import");
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes.retain(|s| s.name != "WindowsMediaPlayer1" && s.name != "ShockwaveFlash1");
    let out = deckcraft_pptx::export(&p).expect("export");
    let mut z = zip::ZipArchive::new(Cursor::new(out)).expect("zip");
    let slide = text(&mut z, "ppt/slides/slide1.xml");
    assert!(!slide.contains("p:controls"), "no empty p:controls");
    assert!(!z.file_names().any(|n| n.starts_with("ppt/activeX/")), "no orphan ActiveX parts");
}
