//! A shape's embedded WAV sound (`a:wavAudioFile`, ECMA-376 §20.1.3.6) survives open + save.

use std::io::{Cursor, Read, Write};
use std::sync::Arc;

use deckcraft_model::{LayoutType, defaults};

const SLIDE: &str = "ppt/slides/slide1.xml";
const SLIDE_RELS: &str = "ppt/slides/_rels/slide1.xml.rels";
const TRANSITIONAL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/audio";
const STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships/audio";
const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

/// A tiny but well-formed PCM WAV (8 kHz mono 8-bit, 8 samples).
fn wav() -> Vec<u8> {
    let data = [128u8, 140, 150, 140, 128, 116, 106, 116];
    let mut v = b"RIFF".to_vec();
    v.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&8000u32.to_le_bytes());
    v.extend_from_slice(&8000u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&8u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(data.len() as u32).to_le_bytes());
    v.extend_from_slice(&data);
    v
}

/// A 1x1 opaque PNG for the speaker icon.
const PNG_1X1: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65,
    84, 120, 156, 99, 56, 33, 39, 7, 0, 2, 182, 1, 5, 52, 166, 117, 170, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn png() -> Vec<u8> {
    PNG_1X1.to_vec()
}

fn blank_pptx() -> Vec<u8> {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let slide = defaults::new_slide(&mut p, layout).expect("slide");
    p.slides.push(Arc::new(slide));
    deckcraft_pptx::export(&p).expect("export")
}

const PIC: &str = r#"<p:pic><p:nvPicPr><p:cNvPr id="900" name="CHIME.WAV"><a:hlinkClick r:id="" action="ppaction://media"/></p:cNvPr><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr><a:wavAudioFile r:embed="rIdSnd1" name="CHIME.WAV"/></p:nvPr></p:nvPicPr><p:blipFill><a:blip r:embed="rIdIcon1"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="4038600" y="1371600"/><a:ext cx="304800" cy="304800"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#;

fn with_sound(src: &[u8], audio_type: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(src)).expect("zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).expect("entry");
        let name = f.name().to_string();
        let mut data = vec![];
        f.read_to_end(&mut data).expect("read");
        let text = String::from_utf8(data.clone()).unwrap_or_default();
        if name == SLIDE {
            assert!(text.contains("</p:spTree>"), "{text}");
            data = text.replacen("</p:spTree>", &format!("{PIC}</p:spTree>"), 1).into_bytes();
        } else if name == SLIDE_RELS {
            let rels = format!(
                r#"<Relationship Id="rIdSnd1" Type="{audio_type}" Target="../media/audio1.wav"/><Relationship Id="rIdIcon1" Type="{IMAGE}" Target="../media/soundicon1.png"/></Relationships>"#
            );
            data = text.replacen("</Relationships>", &rels, 1).into_bytes();
        } else if name == "[Content_Types].xml" {
            let mut t = text;
            for (ext, ct) in [("wav", "audio/wav"), ("png", "image/png")] {
                if !t.contains(&format!("Extension=\"{ext}\"")) {
                    t = t.replacen("<Default ", &format!(r#"<Default Extension="{ext}" ContentType="{ct}"/><Default "#), 1);
                }
            }
            data = t.into_bytes();
        }
        out.start_file(&name, opts).expect("start");
        out.write_all(&data).expect("write");
    }
    out.start_file("ppt/media/audio1.wav", opts).expect("wav");
    out.write_all(&wav()).expect("wav bytes");
    out.start_file("ppt/media/soundicon1.png", opts).expect("png");
    out.write_all(&png()).expect("png bytes");
    out.finish().expect("finish").into_inner()
}

fn read_part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name(name).ok()?;
    let mut v = vec![];
    f.read_to_end(&mut v).expect("read");
    Some(v)
}

fn attr(el: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let start = el.find(&key)? + key.len();
    let end = el[start..].find('"')?;
    Some(el[start..start + end].to_string())
}

fn roundtrip(bytes: &[u8]) -> Vec<u8> {
    deckcraft_pptx::export(&deckcraft_pptx::import(bytes).expect("import")).expect("export")
}

/// The saved slide's one `a:wavAudioFile`, checked against its relationship and part.
fn assert_sound_kept(saved: &[u8]) {
    let slide = String::from_utf8(read_part(saved, SLIDE).expect("slide")).expect("utf8");
    let els: Vec<&str> = slide.split("<a:wavAudioFile").skip(1).map(|s| s.split('>').next().unwrap_or("")).collect();
    assert_eq!(els.len(), 1, "exactly one a:wavAudioFile: {slide}");
    assert_eq!(attr(els[0], "name").as_deref(), Some("CHIME.WAV"), "{}", els[0]);
    let rid = attr(els[0], "r:embed").expect("r:embed");
    assert!(slide.contains("ppaction://media"), "the play-on-click action stays: {slide}");
    let rels = String::from_utf8(read_part(saved, SLIDE_RELS).expect("rels")).expect("utf8");
    let rel = rels
        .split("<Relationship ")
        .skip(1)
        .map(|r| r.split('>').next().unwrap_or("").to_string())
        .find(|r| attr(&format!(" {r}"), "Id").as_deref() == Some(rid.as_str()))
        .unwrap_or_else(|| panic!("no relationship {rid}: {rels}"));
    let rel = format!(" {rel}");
    assert_eq!(attr(&rel, "Type").as_deref(), Some(TRANSITIONAL), "{rel}");
    assert!(attr(&rel, "TargetMode").is_none(), "{rel}");
    let target = attr(&rel, "Target").expect("Target");
    let part = match target.strip_prefix('/') {
        Some(abs) => abs.to_string(),
        None => {
            let mut base: Vec<&str> = vec!["ppt", "slides"];
            for seg in target.split('/') {
                match seg {
                    ".." => {
                        base.pop();
                    }
                    "." | "" => {}
                    s => base.push(s),
                }
            }
            base.join("/")
        }
    };
    assert_eq!(read_part(saved, &part), Some(wav()), "the WAV part {part} must hold the original bytes");
}

#[test]
fn an_embedded_wav_sound_is_kept_on_save() {
    let saved = roundtrip(&with_sound(&blank_pptx(), TRANSITIONAL));
    assert_sound_kept(&saved);
}

#[test]
fn a_strict_audio_relationship_reads_the_same() {
    let saved = roundtrip(&with_sound(&blank_pptx(), STRICT));
    assert_sound_kept(&saved);
}

#[test]
fn a_kept_sound_is_stable_over_a_second_save() {
    let once = roundtrip(&with_sound(&blank_pptx(), TRANSITIONAL));
    let twice = roundtrip(&once);
    assert_sound_kept(&twice);
}
