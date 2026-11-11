//! Latin text draws no contextual alternates, as PowerPoint draws it: in a face whose `calt`
//! joins "--" into a dash or "->" into an arrow (the bundled Inter stand-in does both), the
//! characters keep one glyph each.

use deckcraft_fonts::FontDb;
use deckcraft_geom::Rect;
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Bullet, Paragraph, Run, RunProps, TextBody};
use deckcraft_model::{Presentation, Shape, Slide};
use deckcraft_text::{NoFields, Opts, layout};

const FAMILY: &str = "Inter";

/// Does `FAMILY` (as installed or bundled) substitute "--" with its default features?
fn face_joins_hyphens() -> bool {
    let db = FontDb::global();
    if !db.has_family(FAMILY) {
        return false;
    }
    let face = db.face(FAMILY, "Regular");
    deckcraft_fonts::shape(&face, "a--b", &[], |c| c).len() < 4
}

/// (glyph ids, family of the first run) for `text` laid out at 18 pt in `FAMILY`.
fn glyphs(text: &str) -> (Vec<u32>, String) {
    let mut p = Presentation::default();
    p.slides = vec![std::sync::Arc::new(Slide::default())];
    let props = RunProps { font: Some(FAMILY.into()), size: Some(18.0), kern: Some(0.0), ..Default::default() };
    let mut para = Paragraph::default();
    para.props.bullet = Some(Bullet::None);
    para.runs = vec![Run::with(text, props)];
    let body = TextBody { paragraphs: vec![para], ..Default::default() };
    let cell = Shape::table_cell(body.clone());
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("slide context");
    let l = layout(&ctx, &cell, &body, &Opts { rect: Rect::new(0.0, 0.0, 4000.0, 200.0), fields: &NoFields, prompt_color: None, no_shrink: false });
    let family = l.runs.first().map(|r| r.face.family.clone()).unwrap_or_default();
    (l.runs.iter().flat_map(|r| r.glyphs.iter().map(|g| g.0)).collect(), family)
}

#[test]
fn hyphen_pairs_and_arrows_keep_their_characters() {
    if !face_joins_hyphens() {
        eprintln!("skipped: {FAMILY} does not join \"--\" with default features");
        return;
    }
    let (hyphen, _) = glyphs("-");
    let hyphen = hyphen[0];
    // (text, positions of the hyphens in it)
    let cases: &[(&str, &[usize])] = &[
        ("ONLY--DRAFT", &[4, 5]),
        ("DOCUMENT--", &[8, 9]),
        ("a->b", &[1]),
        ("x---y", &[1, 2, 3]),
        ("<-->", &[1, 2]),
    ];
    for &(text, hyphens) in cases {
        let (g, family) = glyphs(text);
        assert_eq!(family, FAMILY, "{text}: drawn in {family}");
        assert_eq!(g.len(), text.chars().count(), "{text}: one glyph per character, got {g:?}");
        for &i in hyphens {
            assert_eq!(g[i], hyphen, "{text}: character {i} is the plain hyphen glyph");
        }
    }
}

/// Plain words are unaffected (one glyph per character, as before).
#[test]
fn plain_words_unchanged() {
    let (g, _) = glyphs("Draft discussion");
    assert_eq!(g.len(), "Draft discussion".chars().count());
}
