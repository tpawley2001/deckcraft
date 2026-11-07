//! Table cells with rotated text (`a:tcPr/@vert`, ECMA-376 Part 1 §21.1.3.16) keep their margins on the
//! cell's physical sides, and a cell spanning rows (`a:tc/@rowSpan`, §21.1.3.15) makes them tall enough
//! for its text. Measured from PowerPoint's PDF of a table with Calibri 18 pt and default margins
//! (marL = marR = 7.2 pt, marT = marB = 3.6 pt): a `vert` cell's text starts 3.62 pt below the cell top
//! (marT), a `vert270` cell's text ends 3.58 pt above the cell bottom (marB), and three rows spanned by a
//! five-line cell total 115.23 pt = 5 x 21.6 + 3.6 + 3.6.
//!
//! The assertions compare ink offsets inside the same cell with the text horizontal and rotated, so they
//! do not depend on the font's side bearings: rotated, the inset along the line start is marT / marB
//! (3.6), horizontal it is marL (7.2), so the rotated offset is 3.6 pt smaller.

use deckcraft_color::Rgba;
use deckcraft_model::style::Fill;
use deckcraft_model::text::{Paragraph, TextBody, TextDir};
use deckcraft_model::{ColorRef, Presentation, Shape, ShapeId, ShapeKind, Table, Xfrm};
use deckcraft_render::{RenderOpts, render_slide};

const SCALE: f64 = 8.0; // px per pt
const X: f64 = 100.0;
const Y: f64 = 100.0;
const W: f64 = 150.0;
const H: f64 = 120.0;

fn body(lines: &[&str]) -> TextBody {
    let paragraphs = lines
        .iter()
        .map(|s| {
            let mut p = Paragraph::new(s);
            p.runs[0].props.size = Some(18.0);
            p.runs[0].props.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0))));
            p
        })
        .collect();
    TextBody { paragraphs, ..Default::default() }
}

fn deck(t: Table, w: f64, h: f64) -> Presentation {
    let mut p = Presentation::default();
    let shape = Shape { id: ShapeId(2), xfrm: Some(Xfrm::new(X, Y, w, h)), kind: ShapeKind::Table(t), ..Default::default() };
    std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
    p
}

/// A one-cell table W x H at (X, Y), no fill or borders, the text "H" in black, turned by `dir`.
fn one_cell(dir: Option<TextDir>) -> Presentation {
    let mut t = Table::new(1, 1, W, H);
    let c = t.cell_mut(0, 0).unwrap();
    c.text = body(&["H"]);
    c.fill = Some(Fill::None);
    c.vertical = dir;
    deck(t, W, H)
}

/// Ink box (x0, y0, x1, y1) in points of the dark pixels inside the cell.
fn ink(p: &Presentation) -> (f64, f64, f64, f64) {
    let img = render_slide(p, 0, &RenderOpts { scale: SCALE, ..Default::default() });
    let px = |pt: f64| (pt * SCALE).round() as u32;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in px(Y + 1.0)..px(Y + H - 1.0) {
        for x in px(X + 1.0)..px(X + W - 1.0) {
            let c = img.pixel(x, y);
            if c[3] > 0 && u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]) < 200 {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    assert!(x1 >= x0, "no text ink in the cell");
    let pt = |v: u32| f64::from(v) / SCALE;
    (pt(x0), pt(y0), pt(x1 + 1), pt(y1 + 1))
}

#[test]
fn vert_cell_insets_stay_on_physical_sides() {
    // Horizontal: ink starts marL (7.2) + the glyph's own offset from the cell's left.
    let (hx0, ..) = ink(&one_cell(None));
    let horizontal = hx0 - X;
    // `vert`: the line runs top to bottom; PowerPoint starts it marT (3.6) below the top.
    let (_, vy0, ..) = ink(&one_cell(Some(TextDir::Vertical)));
    let rotated = vy0 - Y;
    assert!(
        (rotated - (horizontal - 3.6)).abs() <= 0.6,
        "vert text starts {rotated:.2} pt below the cell top; horizontal starts {horizontal:.2} pt in, expected {:.2}",
        horizontal - 3.6
    );
}

#[test]
fn vert270_cell_insets_stay_on_physical_sides() {
    let (hx0, ..) = ink(&one_cell(None));
    let horizontal = hx0 - X;
    // `vert270`: the line runs bottom to top; PowerPoint starts it marB (3.6) above the bottom.
    let (_, _, _, vy1) = ink(&one_cell(Some(TextDir::Vertical270)));
    let rotated = Y + H - vy1;
    assert!(
        (rotated - (horizontal - 3.6)).abs() <= 0.6,
        "vert270 text starts {rotated:.2} pt above the cell bottom; horizontal starts {horizontal:.2} pt in, expected {:.2}",
        horizontal - 3.6
    );
}

#[test]
fn horizontal_cell_insets_unchanged() {
    // Guard: horizontal "H" at 18 pt starts marL 7.2 pt in plus Calibri/Carlito's small left bearing.
    let (hx0, ..) = ink(&one_cell(None));
    let horizontal = hx0 - X;
    assert!((7.2..=9.5).contains(&horizontal), "horizontal ink starts {horizontal:.2} pt in");
}

#[test]
fn row_span_cell_grows_its_rows() {
    // Column 0: one cell spanning rows 0..3 with five lines; column 1: one line per row.
    // Stored heights as in the measured file: 14.6, 54.33, 0 pt.
    let mut t = Table::new(3, 2, 200.0, 0.0);
    for (r, h) in [14.6, 54.33, 0.0].into_iter().enumerate() {
        t.rows[r].height = h;
        t.cell_mut(r, 1).unwrap().text = body(&["x"]);
    }
    {
        let c = t.cell_mut(0, 0).unwrap();
        c.text = body(&["one", "two", "three", "four", "five"]);
        c.row_span = 3;
    }
    for r in 1..3 {
        let c = t.cell_mut(r, 0).unwrap();
        c.v_merge = true;
        c.text = TextBody::default();
    }
    let p = deck(t.clone(), 200.0, 69.0);
    let ctx = deckcraft_model::resolve::Ctx::for_slide(&p, &p.slides[0]).unwrap();
    let hs = deckcraft_render::table_row_heights(&ctx, &t, &deckcraft_text::NoFields);

    // One line of 18 pt text in a row of its own: line pitch + 3.6 + 3.6.
    let mut single = Table::new(1, 1, 100.0, 0.0);
    single.cell_mut(0, 0).unwrap().text = body(&["x"]);
    let ps = deck(single.clone(), 100.0, 0.0);
    let cs = deckcraft_model::resolve::Ctx::for_slide(&ps, &ps.slides[0]).unwrap();
    let one = deckcraft_render::table_row_heights(&cs, &single, &deckcraft_text::NoFields)[0];
    let pitch = one - 7.2;
    assert!((20.0..=23.0).contains(&pitch), "18 pt line pitch {pitch:.2}");

    let total: f64 = hs.iter().sum();
    let want = 5.0 * pitch + 7.2;
    assert!((total - want).abs() <= 0.5, "rows {hs:?} total {total:.2}, the 5-line spanning cell needs {want:.2}");
    // Rows never shrink below what their own cells need.
    assert!(hs[0] >= one - 0.01 && hs[1] >= 54.33 - 0.01 && hs[2] >= one - 0.01, "{hs:?}");
}
