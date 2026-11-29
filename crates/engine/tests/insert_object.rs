//! Insert › Object › Create from file: a Word, Excel or PowerPoint file is embedded (or linked) as an
//! OLE object shown as an icon (`p:oleObj`, ECMA-376 Part 1 §19.3.2.4), saved with its bytes under
//! `/ppt/embeddings/` and kept through a reopen, as PowerPoint's Insert Object dialog does.

use std::io::{Cursor, Read, Write};

use deckcraft_engine::Session;
use deckcraft_engine::cmd::{base64_decode, base64_encode};
use serde_json::{Value, json};

const RT_PACKAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package";
const RT_OLE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";

/// A small zip standing in for an Office file: the command keeps the bytes as they are.
fn office_zip(tag: &str) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("[Content_Types].xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(format!("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><!-- {tag} --></Types>").as_bytes()).unwrap();
    z.finish().unwrap().into_inner()
}

fn save(s: &mut Session) -> Vec<u8> {
    let v = s.execute("file.saveBytes", &json!({"format": "pptx"})).expect("save pptx");
    base64_decode(v["data"].as_str().expect("data")).expect("base64")
}

fn names(pkg: &[u8]) -> Vec<String> {
    let zip = zip::ZipArchive::new(Cursor::new(pkg)).expect("zip");
    zip.file_names().map(str::to_string).collect()
}

fn part(pkg: &[u8], name: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(pkg)).expect("zip");
    let mut e = zip.by_name(name).unwrap_or_else(|_| panic!("no part {name}"));
    let mut d = vec![];
    e.read_to_end(&mut d).unwrap();
    d
}

fn text(pkg: &[u8], name: &str) -> String {
    String::from_utf8(part(pkg, name)).unwrap()
}

/// The slide part holding the object (the new deck's first slide).
fn slide_xml(pkg: &[u8]) -> (String, String) {
    let slide = names(pkg).into_iter().find(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml")).expect("a slide");
    let rels = slide.replace("ppt/slides/", "ppt/slides/_rels/") + ".rels";
    (text(pkg, &slide), text(pkg, &rels))
}

fn embeddings(pkg: &[u8]) -> Vec<String> {
    names(pkg).into_iter().filter(|n| n.starts_with("ppt/embeddings/")).collect()
}

fn insert(s: &mut Session, name: &str, data: &[u8]) -> Result<Value, String> {
    s.execute("insert.object", &json!({"name": name, "data": base64_encode(data)})).map_err(|e| e.to_string())
}

#[test]
fn each_office_type_is_embedded_with_its_prog_id_and_bytes() {
    let cases = [
        ("Report.docx", "Word.Document.12", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        ("Budget.XLSX", "Excel.Sheet.12", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        ("Talk.pptx", "PowerPoint.Show.12", "application/vnd.openxmlformats-officedocument.presentationml.presentation"),
        ("Macro.pptm", "PowerPoint.ShowMacroEnabled.12", "application/vnd.ms-powerpoint.presentation.macroEnabled.12"),
        ("Macro.docm", "Word.DocumentMacroEnabled.12", "application/vnd.ms-word.document.macroEnabled.12"),
        ("Macro.xlsm", "Excel.SheetMacroEnabled.12", "application/vnd.ms-excel.sheet.macroEnabled.12"),
    ];
    for (name, prog_id, content_type) in cases {
        let mut s = Session::with_new();
        let data = office_zip(name);
        insert(&mut s, name, &data).unwrap_or_else(|e| panic!("{name}: {e}"));
        let pkg = save(&mut s);
        let emb = embeddings(&pkg);
        assert_eq!(emb.len(), 1, "{name}: one embedded part, got {emb:?}");
        let ext = name.rsplit('.').next().unwrap().to_ascii_lowercase();
        assert!(emb[0].to_ascii_lowercase().ends_with(&format!(".{ext}")), "{name}: part keeps the extension: {}", emb[0]);
        assert_eq!(part(&pkg, &emb[0]), data, "{name}: bytes unchanged");
        let (xml, rels) = slide_xml(&pkg);
        assert!(xml.contains(&format!("progId=\"{prog_id}\"")), "{name}: progId in {xml}");
        assert!(xml.contains("showAsIcon=\"1\""), "{name}: shown as an icon");
        assert!(xml.contains("<p:embed"), "{name}: embedded, not linked");
        assert!(xml.contains("uri=\"http://schemas.openxmlformats.org/presentationml/2006/ole\""), "{name}: OLE graphic data");
        assert!(rels.contains(RT_PACKAGE), "{name}: package relationship in {rels}");
        let target = emb[0].trim_start_matches("ppt/");
        assert!(rels.contains(&format!("../{target}")), "{name}: relationship targets the embedding: {rels}");
        let types = text(&pkg, "[Content_Types].xml");
        assert!(types.contains(content_type), "{name}: content type {content_type} in {types}");
    }
}

#[test]
fn the_object_survives_reopen_and_save() {
    let mut s = Session::with_new();
    let data = office_zip("roundtrip");
    insert(&mut s, "Report.docx", &data).unwrap();
    let first = save(&mut s);
    let doc = deckcraft_pptx::import(&first).expect("reopen");
    let again = deckcraft_pptx::export(&doc).expect("save again");
    let emb = embeddings(&again);
    assert_eq!(emb.len(), 1, "{emb:?}");
    assert_eq!(part(&again, &emb[0]), data);
    let (xml, _) = slide_xml(&again);
    assert!(xml.contains("progId=\"Word.Document.12\"") && xml.contains("<p:embed"), "{xml}");
}

#[test]
fn the_object_has_an_icon_picture_and_sits_on_the_slide() {
    let mut s = Session::with_new();
    insert(&mut s, "Budget.xlsx", &office_zip("icon")).unwrap();
    let pkg = save(&mut s);
    let (xml, rels) = slide_xml(&pkg);
    // The fallback picture of the object (p:oleObj/p:pic) points at a PNG preview.
    let ole = &xml[xml.find("<p:oleObj").expect("oleObj")..];
    assert!(ole.contains("<p:pic>") || ole.contains("<p:pic "), "oleObj carries its preview picture: {ole}");
    assert!(ole.contains("<a:blip"), "{ole}");
    assert!(rels.contains("relationships/image"), "preview image relationship: {rels}");
    assert!(names(&pkg).iter().any(|n| n.starts_with("ppt/media/") && n.ends_with(".png")), "PNG preview part");
    for attr in ["imgW=\"", "imgH=\""] {
        assert!(ole.contains(attr), "{attr} on oleObj");
    }
}

#[test]
fn other_files_and_non_zip_data_are_refused() {
    let mut s = Session::with_new();
    let e = insert(&mut s, "notes.pdf", b"%PDF-1.4").unwrap_err();
    assert!(e.contains("only Word, Excel and PowerPoint files"), "{e}");
    let e = insert(&mut s, "fake.docx", b"not a zip at all").unwrap_err();
    assert!(e.contains("not a valid"), "{e}");
    let e = s.execute("insert.object", &json!({"name": "x.docx", "data": base64_encode(&office_zip("x")), "link": true})).unwrap_err().to_string();
    assert!(e.contains("link needs a path"), "{e}");
    assert!(embeddings(&save(&mut s)).is_empty(), "nothing was inserted");
}

#[test]
fn undo_removes_the_object() {
    let mut s = Session::with_new();
    insert(&mut s, "Report.docx", &office_zip("undo")).unwrap();
    s.execute("edit.undo", &json!({})).expect("undo");
    let pkg = save(&mut s);
    assert!(embeddings(&pkg).is_empty());
    assert!(!slide_xml(&pkg).0.contains("<p:oleObj"));
}

#[test]
fn a_linked_file_is_an_external_ole_relationship_with_no_embedding() {
    let dir = std::env::temp_dir().join(format!("deckcraft-insert-object-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Linked Report.docx");
    std::fs::write(&path, office_zip("linked")).unwrap();
    let mut s = Session::with_new();
    s.execute("insert.object", &json!({"path": path.to_str().unwrap(), "link": true})).expect("insert linked");
    let pkg = save(&mut s);
    assert!(embeddings(&pkg).is_empty(), "a link embeds nothing");
    let (xml, rels) = slide_xml(&pkg);
    assert!(xml.contains("<p:link"), "{xml}");
    assert!(xml.contains("progId=\"Word.Document.12\""));
    assert!(rels.contains(RT_OLE) && rels.contains("TargetMode=\"External\""), "{rels}");
    assert!(rels.contains("file:///"), "file URL target: {rels}");
    let doc = deckcraft_pptx::import(&pkg).expect("reopen");
    let (_, rels2) = slide_xml(&deckcraft_pptx::export(&doc).unwrap());
    assert!(rels2.contains(RT_OLE) && rels2.contains("TargetMode=\"External\""), "link kept on resave: {rels2}");
    let _ = std::fs::remove_dir_all(&dir);
}
