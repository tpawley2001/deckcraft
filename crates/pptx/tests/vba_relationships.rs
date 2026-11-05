//! Optional VBA projects are found through internal relationships, not fixed part names.

use std::io::{Cursor, Read, Write};

use deckcraft_model::defaults;

fn deck_with_target(target: &str, external: bool, include_part: bool) -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.vba_project = Some(b"opaque project".to_vec());
    let bytes = deckcraft_pptx::export_as(&p, "pptm").expect("export");
    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for i in 0..input.len() {
        let mut file = input.by_index(i).expect("entry");
        let mut name = file.name().to_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).expect("read");
        if name == "ppt/vbaProject.bin" {
            if !include_part {
                continue;
            }
            name = "projects/opaque.bin".into();
        } else if name == "ppt/_rels/presentation.xml.rels" {
            let mode = if external { " TargetMode=\"External\"" } else { "" };
            data = String::from_utf8(data)
                .expect("xml")
                .replace("Target=\"vbaProject.bin\"", &format!("Target=\"{target}\"{mode}"))
                .into_bytes();
        }
        output.start_file(name, options).expect("start");
        output.write_all(&data).expect("write");
    }
    output.finish().expect("finish").into_inner()
}

#[test]
fn project_target_is_resolved_relative_to_presentation() {
    let p = deckcraft_pptx::import(&deck_with_target("../projects/opaque.bin", false, true)).expect("import");
    assert_eq!(p.vba_project.as_deref(), Some(b"opaque project".as_slice()));
}

#[test]
fn missing_and_external_project_targets_are_optional() {
    for (target, external, include_part) in [
        ("../projects/opaque.bin", false, false),
        ("../projects/opaque.bin", true, true),
    ] {
        let p = deckcraft_pptx::import(&deck_with_target(target, external, include_part)).expect("import");
        assert_eq!(p.vba_project, None);
    }
}

#[test]
fn macro_types_without_project_also_apply_to_thumbnail_exports() {
    let p = defaults::new_presentation(None);
    for (ext, kind) in [("PPTM", "presentation"), ("PPSM", "slideshow"), ("POTM", "template")] {
        let bytes = deckcraft_pptx::export_with_thumbnail(&p, ext, Some(b"thumbnail".to_vec())).expect("export");
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
        let mut types = String::new();
        zip.by_name("[Content_Types].xml").expect("types").read_to_string(&mut types).expect("read");
        assert!(types.contains(&format!("application/vnd.ms-powerpoint.{kind}.macroEnabled.main+xml")));
        assert!(!types.contains("vbaProject"));
        assert!(zip.by_name("ppt/vbaProject.bin").is_err());
        assert!(zip.by_name("docProps/thumbnail.jpeg").is_ok());
    }
}
