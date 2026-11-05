//! Macro-enabled decks (`.pptm`/`.ppsm`/`.potm`): the VBA project part (`ppt/vbaProject.bin`) is
//! kept as opaque bytes and written back with the macro-enabled main content type; a plain
//! `.pptx` save never carries it.

use std::io::{Cursor, Read};

use deckcraft_model::defaults;

const VBA_BIN: &[u8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1 pretend VBA project storage";
const REL_VBA: &str = "http://schemas.microsoft.com/office/2006/relationships/vbaProject";
const CT_VBA: &str = "application/vnd.ms-office.vbaProject";
const CT_PRES: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";
const CT_PPTM: &str = "application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml";
const CT_PPSM: &str = "application/vnd.ms-powerpoint.slideshow.macroEnabled.main+xml";
const CT_POTM: &str = "application/vnd.ms-powerpoint.template.macroEnabled.main+xml";

fn parts(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).expect("zip");
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).expect("entry");
            let mut d = vec![];
            f.read_to_end(&mut d).expect("read");
            (f.name().to_string(), d)
        })
        .collect()
}

fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    parts(bytes).into_iter().find(|(n, _)| n == name).map(|(_, d)| d)
}

fn text(bytes: &[u8], name: &str) -> String {
    String::from_utf8(part(bytes, name).unwrap_or_else(|| panic!("{name} missing"))).expect("utf8")
}

/// The whole `<Override .../>` element for `part_name` in `[Content_Types].xml`, if any.
fn override_for(ct: &str, part_name: &str) -> Option<String> {
    let at = ct.find(&format!("PartName=\"{part_name}\""))?;
    let start = ct[..at].rfind("<Override")?;
    let end = at + ct[at..].find("/>")? + 2;
    Some(ct[start..end].to_string())
}

/// A new deck repackaged the way PowerPoint writes a `.pptm`: macro-enabled main content type,
/// `ppt/vbaProject.bin` with its Override and a vbaProject relationship from the presentation.
fn pptm_deck() -> Vec<u8> {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let o = zip::write::SimpleFileOptions::default();
    for (name, mut d) in parts(&bytes) {
        if name == "[Content_Types].xml" {
            let s = String::from_utf8(d).expect("utf8").replace(CT_PRES, CT_PPTM);
            assert!(s.contains(CT_PPTM), "fixture: main content type not replaced");
            d = s
                .replace("</Types>", &format!("<Override PartName=\"/ppt/vbaProject.bin\" ContentType=\"{CT_VBA}\"/></Types>"))
                .into_bytes();
        } else if name == "ppt/_rels/presentation.xml.rels" {
            let s = String::from_utf8(d).expect("utf8");
            d = s
                .replace("</Relationships>", &format!("<Relationship Id=\"rIdVba9\" Type=\"{REL_VBA}\" Target=\"vbaProject.bin\"/></Relationships>"))
                .into_bytes();
        }
        out.start_file(name, o).expect("start");
        std::io::Write::write_all(&mut out, &d).expect("write");
    }
    out.start_file("ppt/vbaProject.bin", o).expect("start");
    std::io::Write::write_all(&mut out, VBA_BIN).expect("write");
    out.finish().expect("finish").into_inner()
}

fn assert_vba_written(bytes: &[u8], main_ct: &str) {
    let ct = text(bytes, "[Content_Types].xml");
    let main = override_for(&ct, "/ppt/presentation.xml").expect("presentation override");
    assert!(main.contains(main_ct), "main content type: {main}");
    let vba = override_for(&ct, "/ppt/vbaProject.bin").expect("vbaProject.bin override");
    assert!(vba.contains(CT_VBA), "vba content type: {vba}");
    assert_eq!(part(bytes, "ppt/vbaProject.bin").as_deref(), Some(VBA_BIN), "VBA bytes kept verbatim");
    let rels = text(bytes, "ppt/_rels/presentation.xml.rels");
    let at = rels.find(REL_VBA).expect("vbaProject relationship");
    let start = rels[..at].rfind("<Relationship").expect("rel start");
    let end = at + rels[at..].find("/>").expect("rel end");
    assert!(rels[start..end].contains("Target=\"vbaProject.bin\""), "rel target: {}", &rels[start..end]);
}

#[test]
fn import_keeps_the_vba_project_bytes() {
    let p = deckcraft_pptx::import(&pptm_deck()).expect("import");
    assert_eq!(p.vba_project.as_deref(), Some(VBA_BIN));
}

#[test]
fn plain_deck_has_no_vba_project() {
    let bytes = deckcraft_pptx::export(&defaults::new_presentation(None)).expect("export");
    let p = deckcraft_pptx::import(&bytes).expect("import");
    assert_eq!(p.vba_project, None);
}

#[test]
fn macro_enabled_saves_write_the_project_and_main_type() {
    let p = deckcraft_pptx::import(&pptm_deck()).expect("import");
    for (ext, main_ct) in [("pptm", CT_PPTM), ("ppsm", CT_PPSM), ("potm", CT_POTM)] {
        let bytes = deckcraft_pptx::export_as(&p, ext).unwrap_or_else(|e| panic!("{ext}: {e:?}"));
        assert_vba_written(&bytes, main_ct);
        let back = deckcraft_pptx::import(&bytes).expect("reimport");
        assert_eq!(back.vba_project.as_deref(), Some(VBA_BIN), "{ext}: kept through a second round trip");
        assert_eq!(back.slides.len(), p.slides.len(), "{ext}: slides kept");
    }
}

#[test]
fn pptm_without_macros_is_still_macro_enabled_but_has_no_vba_part() {
    let p = defaults::new_presentation(None);
    let bytes = deckcraft_pptx::export_as(&p, "pptm").expect("export");
    let ct = text(&bytes, "[Content_Types].xml");
    assert!(override_for(&ct, "/ppt/presentation.xml").expect("main").contains(CT_PPTM));
    assert!(part(&bytes, "ppt/vbaProject.bin").is_none());
    assert!(!ct.contains(CT_VBA));
    assert!(!text(&bytes, "ppt/_rels/presentation.xml.rels").contains(REL_VBA));
}

#[test]
fn plain_saves_never_carry_the_vba_project() {
    let p = deckcraft_pptx::import(&pptm_deck()).expect("import");
    assert!(p.vba_project.is_some());
    for ext in ["pptx", "ppsx", "potx"] {
        let bytes = deckcraft_pptx::export_as(&p, ext).expect("export");
        let ct = text(&bytes, "[Content_Types].xml");
        assert!(!ct.contains("macroEnabled"), "{ext}: main type must not be macro-enabled");
        assert!(!ct.contains(CT_VBA), "{ext}: no VBA content type");
        assert!(part(&bytes, "ppt/vbaProject.bin").is_none(), "{ext}: no VBA part");
        assert!(!text(&bytes, "ppt/_rels/presentation.xml.rels").contains(REL_VBA), "{ext}: no VBA relationship");
    }
    let bytes = deckcraft_pptx::export(&p).expect("export");
    assert!(part(&bytes, "ppt/vbaProject.bin").is_none(), "export(): no VBA part");
}
