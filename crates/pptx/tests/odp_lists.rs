//! OpenDocument (.odp) import: list styles (`text:list-style` with `text:list-level-style-bullet` /
//! `text:list-level-style-number`, ODF 1.3 Part 3 §16.30-16.32) give paragraphs their real bullet
//! character, font, colour and size, or their numbering scheme and start value, per list level,
//! and a numbered list saved with Save As .odp opens with the same numbering.

use std::io::{Cursor, Write};

use deckcraft_geom::Xfrm;
use deckcraft_model::text::{Bullet, ParaProps, Paragraph, Run, TextBody};
use deckcraft_model::{ColorRef, LayoutType, Presentation, Rgba, Shape, ShapeId, defaults};
use zip::write::SimpleFileOptions;

const NS: &str = r##"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""##;

/// A one-slide .odp: `auto` goes into content.xml's automatic styles, `page` onto the slide.
fn odp(auto: &str, page: &str) -> Vec<u8> {
    let styles = format!(r##"<?xml version="1.0"?><office:document-styles {NS}><office:styles/></office:document-styles>"##);
    let content = format!(
        r##"<?xml version="1.0"?><office:document-content {NS}><office:automatic-styles>{auto}</office:automatic-styles><office:body><office:presentation><draw:page draw:name="One">{page}</draw:page></office:presentation></office:body></office:document-content>"##
    );
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    z.start_file("mimetype", stored).expect("start");
    z.write_all(b"application/vnd.oasis.opendocument.presentation").expect("write");
    z.start_file("styles.xml", stored).expect("start");
    z.write_all(styles.as_bytes()).expect("write");
    z.start_file("content.xml", stored).expect("start");
    z.write_all(content.as_bytes()).expect("write");
    z.finish().expect("finish").into_inner()
}

/// A plain text frame named `name` whose text box holds `body`.
fn frame(name: &str, body: &str) -> String {
    format!(
        r#"<draw:frame draw:name="{name}" svg:x="1in" svg:y="1in" svg:width="6in" svg:height="3in"><draw:text-box>{body}</draw:text-box></draw:frame>"#
    )
}

fn open(auto: &str, page: &str) -> Presentation {
    deckcraft_pptx::import_odp(&odp(auto, page)).expect("import")
}

fn paras<'a>(p: &'a Presentation, name: &str) -> &'a [Paragraph] {
    let s = p.slides[0].shapes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no shape {name}"));
    &s.text.as_ref().unwrap_or_else(|| panic!("{name} has no text")).paragraphs
}

fn num(scheme: &str, start_at: u32) -> Option<Bullet> {
    Some(Bullet::AutoNum { scheme: scheme.into(), start_at })
}

const BULLET_STYLE: &str = r##"<text:list-style style:name="L1"><text:list-level-style-bullet text:level="1" text:bullet-char="–" text:bullet-relative-size="75%"><style:text-properties fo:font-family="Symbol" fo:color="#ff0000"/></text:list-level-style-bullet><text:list-level-style-bullet text:level="2" text:bullet-char="▪"/></text:list-style>"##;

#[test]
fn bullet_list_style_sets_char_font_colour_and_size_per_level() {
    let body = r#"<text:list text:style-name="L1"><text:list-item><text:p>One</text:p><text:list><text:list-item><text:p>Two</text:p></text:list-item></text:list></text:list-item></text:list>"#;
    let p = open(BULLET_STYLE, &frame("Box", body));
    let ps = paras(&p, "Box");
    assert_eq!(ps.len(), 2);
    assert_eq!(ps[0].level, 0);
    assert_eq!(ps[0].props.bullet, Some(Bullet::Char { char: "–".into() }));
    assert_eq!(ps[0].props.bullet_font.as_deref(), Some("Symbol"));
    assert_eq!(ps[0].props.bullet_color, Some(ColorRef::rgb(Rgba::from_hex("ff0000").expect("hex"))));
    let size = ps[0].props.bullet_size.expect("bullet size from bullet-relative-size");
    assert!((size - 0.75).abs() < 1e-9, "bullet size {size}");
    assert_eq!(ps[1].level, 1);
    assert_eq!(ps[1].props.bullet, Some(Bullet::Char { char: "▪".into() }), "level 2 uses the level-2 style");
}

#[test]
fn number_list_styles_map_format_prefix_suffix_and_start() {
    // (num-format, prefix, suffix, start-value) -> (scheme, start_at); the inverse of Save As .odp.
    let cases = [
        ("1", "", ".", "3", "arabicPeriod", 3),
        ("a", "", ")", "1", "alphaLcParenR", 1),
        ("A", "", ".", "2", "alphaUcPeriod", 2),
        ("I", "", ".", "1", "romanUcPeriod", 1),
        ("i", "", ")", "1", "romanLcParenR", 1),
        ("1", "(", ")", "1", "arabicParenBoth", 1),
        ("1", "", "", "5", "arabicPlain", 5),
    ];
    let mut auto = String::new();
    let mut page = String::new();
    for (i, (fmt, pre, suf, start, _, _)) in cases.iter().enumerate() {
        auto.push_str(&format!(
            r#"<text:list-style style:name="N{i}"><text:list-level-style-number text:level="1" style:num-format="{fmt}" style:num-prefix="{pre}" style:num-suffix="{suf}" text:start-value="{start}"/></text:list-style>"#
        ));
        page.push_str(&frame(
            &format!("Box{i}"),
            &format!(r#"<text:list text:style-name="N{i}"><text:list-item><text:p>Item</text:p></text:list-item></text:list>"#),
        ));
    }
    let p = open(&auto, &page);
    for (i, (fmt, pre, suf, _, scheme, start_at)) in cases.iter().enumerate() {
        let ps = paras(&p, &format!("Box{i}"));
        assert_eq!(ps[0].props.bullet, num(scheme, *start_at), "num-format {fmt:?} prefix {pre:?} suffix {suf:?}");
    }
}

#[test]
fn a_style_without_start_value_starts_at_one() {
    let auto = r#"<text:list-style style:name="N"><text:list-level-style-number text:level="1" style:num-format="1" style:num-suffix="."/></text:list-style>"#;
    let p = open(auto, &frame("Box", r#"<text:list text:style-name="N"><text:list-item><text:p>A</text:p></text:list-item></text:list>"#));
    assert_eq!(paras(&p, "Box")[0].props.bullet, num("arabicPeriod", 1));
}

#[test]
fn an_unstyled_list_in_a_text_frame_and_plain_paragraphs_stay_unbulleted() {
    let body = r#"<text:p>Plain</text:p><text:list><text:list-item><text:p>Unstyled</text:p></text:list-item></text:list>"#;
    let p = open("", &frame("Box", body));
    let ps = paras(&p, "Box");
    assert_eq!(ps.len(), 2);
    assert!(matches!(ps[0].props.bullet, None | Some(Bullet::None)), "plain paragraph: {:?}", ps[0].props.bullet);
    assert!(matches!(ps[1].props.bullet, None | Some(Bullet::None)), "unstyled list: {:?}", ps[1].props.bullet);
}

#[test]
fn numbered_and_custom_bullet_paragraphs_survive_save_as_odp() {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let id = ShapeId(p.alloc_id().expect("id"));
    let mut sh =
        Shape { id, name: "List".into(), xfrm: Some(Xfrm { x: 40.0, y: 40.0, w: 500.0, h: 200.0, ..Default::default() }), ..Default::default() };
    sh.text_box = true;
    let para = |text: &str, bullet: Bullet| Paragraph {
        props: ParaProps { bullet: Some(bullet), margin_left: Some(27.0), indent: Some(-27.0), ..Default::default() },
        runs: vec![Run::new(text)],
        ..Default::default()
    };
    sh.text = Some(TextBody {
        paragraphs: vec![
            para("First", Bullet::AutoNum { scheme: "alphaLcParenR".into(), start_at: 2 }),
            para("Dash", Bullet::Char { char: "–".into() }),
        ],
        ..Default::default()
    });
    slide.shapes.push(sh);
    p.slides.push(slide.into());

    let bytes = deckcraft_pptx::odp_write::export_odp(&p).expect("export");
    let back = deckcraft_pptx::import_odp(&bytes).expect("import");
    let ps = paras(&back, "List");
    assert_eq!(ps[0].props.bullet, num("alphaLcParenR", 2));
    assert_eq!(ps[1].props.bullet, Some(Bullet::Char { char: "–".into() }));
}
