//! A theme's extension list survives a save when its prefix is declared on `a:theme` rather than on
//! the fragment itself: the written fragment carries the declaration it needs.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const THEME: &str = "ppt/theme/theme1.xml";
const THM15: &str = "http://schemas.microsoft.com/office/thememl/2012/main";

fn deck() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

fn rewrite(bytes: &[u8], name: &str, f: impl Fn(&str) -> String) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).expect("entry");
        let n = e.name().to_string();
        let mut d = vec![];
        e.read_to_end(&mut d).expect("read");
        if n == name {
            d = f(&String::from_utf8(d).unwrap()).into_bytes();
        }
        out.start_file(&n, zip::write::SimpleFileOptions::default()).expect("start");
        out.write_all(&d).expect("write");
    }
    out.finish().expect("finish").into_inner()
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    zip.by_name(name).expect(name).read_to_string(&mut s).expect("read");
    s
}

#[test]
fn prefix_declared_on_the_theme_root_is_kept() {
    let src = rewrite(&deck(), THEME, |xml| {
        // Declare the prefix on the root element, not on the fragment that uses it.
        let at = xml.find("<a:theme ").expect("theme root");
        let root_end = at + xml[at..].find('>').expect("root end");
        let head = format!("{} xmlns:thm15=\"{THM15}\"{}", &xml[..root_end], &xml[root_end..]);
        let tail = r#"<a:objectDefaults/><a:extraClrSchemeLst/><a:extLst><a:ext uri="{05A4C25C-085E-4340-85A3-A5531E510DB2}"><thm15:themeFamily name="Root Declared" id="{62F939B6-93AF-4DB8-9C6B-D6C7DFDC589F}"/></a:ext></a:extLst>"#;
        let a = xml.find("</a:themeElements>").expect("themeElements") + "</a:themeElements>".len() + (head.len() - xml.len());
        let b = xml.rfind("</a:theme>").expect("/theme") + (head.len() - xml.len());
        format!("{}{tail}{}", &head[..a], &head[b..])
    });
    let saved = part(&deckcraft_pptx::export(&deckcraft_pptx::import(&src).expect("import")).expect("export"), THEME);
    assert!(saved.contains("Root Declared"), "{saved}");
    assert!(saved.contains(&format!("xmlns:thm15=\"{THM15}\"")), "declaration dropped: {saved}");
}
