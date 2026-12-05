//! OpenDocument (.odp): a master's title and body text styles (`Master::title_style` /
//! `body_style`) are saved as presentation styles (`style:family="presentation"`, ODF 1.3 Part 3)
//! referenced by the master page's title and outline placeholders, and read back on open.

use std::io::Read;
use std::sync::Arc;

use deckcraft_model::text::{Align, LevelStyle, ParaProps, RunProps};
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Rgba, defaults};

const RED: Rgba = Rgba::rgb(0xC0, 0x10, 0x10);
const GREEN: Rgba = Rgba::rgb(0x10, 0x80, 0x30);

fn read(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    let mut s = String::new();
    z.by_name(name).expect(name).read_to_string(&mut s).expect("utf-8");
    s
}

fn run(size: f64, bold: bool, color: Rgba, font: &str) -> RunProps {
    RunProps {
        size: Some(size),
        bold: Some(bold),
        font: Some(font.into()),
        fill: Some(Fill::Solid { color: ColorRef::rgb(color) }),
        ..Default::default()
    }
}

fn set_level(levels: &mut Vec<Option<LevelStyle>>, i: usize, lv: LevelStyle) {
    if levels.len() <= i {
        levels.resize(i + 1, None);
    }
    levels[i] = Some(lv);
}

/// Master: titles 50 pt bold red Georgia centred; body level 1 30 pt green Verdana, level 2 22 pt
/// italic. Two slides on "Title and Content".
fn deck() -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    {
        let m = Arc::make_mut(&mut p.masters[0]);
        set_level(
            &mut m.title_style.levels,
            0,
            LevelStyle { para: ParaProps { align: Some(Align::Center), ..Default::default() }, run: run(50.0, true, RED, "Georgia") },
        );
        set_level(&mut m.body_style.levels, 0, LevelStyle { para: ParaProps::default(), run: run(30.0, false, GREEN, "Verdana") });
        set_level(
            &mut m.body_style.levels,
            1,
            LevelStyle { para: ParaProps::default(), run: RunProps { size: Some(22.0), italic: Some(true), ..Default::default() } },
        );
    }
    let lay = defaults::layout_of_kind(&p, LayoutType::TitleAndContent).expect("title and content layout");
    for _ in 0..2 {
        let s = defaults::new_slide(&mut p, lay).expect("slide");
        p.slides.push(Arc::new(s));
    }
    p
}

fn reopened() -> Presentation {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck()).expect("export");
    deckcraft_pptx::import_odp(&bytes).expect("import")
}

fn master_of_first_slide(p: &Presentation) -> &deckcraft_model::Master {
    let (m, _) = p.layout(p.slides[0].layout).expect("layout of slide 1");
    m
}

fn solid(r: &RunProps) -> Option<Rgba> {
    match &r.fill {
        Some(Fill::Solid { color: ColorRef { base: deckcraft_model::ColorBase::Rgb { rgb }, .. } }) => Some(*rgb),
        _ => None,
    }
}

#[test]
fn styles_xml_has_presentation_styles_the_master_placeholders_use() {
    let bytes = deckcraft_pptx::odp_write::export_odp(&deck()).expect("export");
    let styles = read(&bytes, "styles.xml");
    // The title placeholder of the master page names a presentation style...
    let mp = styles.split("<style:master-page ").nth(1).expect("a master page");
    let title_frame = mp.split("presentation:class=\"title\"").next().expect("frame");
    let frame_start = title_frame.rfind("<draw:frame").expect("title frame");
    let frame = &mp[frame_start..];
    let frame = &frame[..frame.find('>').expect("frame tag end")];
    let name = frame.split("presentation:style-name=\"").nth(1).and_then(|r| r.split('"').next()).expect("title presentation:style-name");
    // ...defined in styles.xml as a presentation-family style carrying the 50 pt size.
    let def = styles.split("<style:style ").find(|s| s.contains(&format!("style:name=\"{name}\""))).expect("the named presentation style is defined");
    assert!(def.contains("style:family=\"presentation\""), "{def}");
    let def = &def[..def.find("</style:style>").unwrap_or(def.len())];
    assert!(def.contains("fo:font-size=\"50pt\""), "{def}");
    assert!(def.contains("fo:font-weight=\"bold\""), "{def}");
    assert!(def.to_ascii_lowercase().contains("fo:color=\"#c01010\""), "{def}");
}

#[test]
fn title_style_comes_back() {
    let back = reopened();
    let t = master_of_first_slide(&back).title_style.level(0).expect("title level 1");
    assert_eq!(t.run.size, Some(50.0));
    assert_eq!(t.run.bold, Some(true));
    assert_eq!(solid(&t.run), Some(RED));
    assert_eq!(t.run.font.as_deref(), Some("Georgia"));
    assert_eq!(t.para.align, Some(Align::Center));
}

#[test]
fn body_levels_come_back() {
    let back = reopened();
    let m = master_of_first_slide(&back);
    let l1 = m.body_style.level(0).expect("body level 1");
    assert_eq!(l1.run.size, Some(30.0));
    assert_eq!(solid(&l1.run), Some(GREEN));
    assert_eq!(l1.run.font.as_deref(), Some("Verdana"));
    let l2 = m.body_style.level(1).expect("body level 2");
    assert_eq!(l2.run.size, Some(22.0));
    assert_eq!(l2.run.italic, Some(true));
}

#[test]
fn slides_on_the_master_still_open() {
    let back = reopened();
    assert_eq!(back.slides.len(), 2);
}
