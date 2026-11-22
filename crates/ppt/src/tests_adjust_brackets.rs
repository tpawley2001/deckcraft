//! .ppt brackets and braces (`msosptLeftBracket` 85 .. `msosptRightBrace` 88) keep their legacy curl
//! size: OfficeArt measures the curl in the shape's height (default 1800/21600), DrawingML in the
//! shorter side, so the stored or default value is rescaled for the shape's size.
//! Expected values computed from the OfficeArt and DrawingML shape definitions (see the task spec table).
#![allow(clippy::unwrap_used)]

use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_model::Geom;

const ADJ1: u16 = 0x0147;
const ADJ2: u16 = 0x0148;

fn table(entries: &[(u16, i32)]) -> Vec<u8> {
    let mut b = vec![];
    for (id, v) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    atom(crate::doc::rt::FOPT, entries.len() as u16, &b)
}

fn adj(shape_type: u16, entries: &[(u16, i32)], w: f64, h: f64) -> (String, Vec<f64>) {
    let rec = table(entries);
    let mut p = Props::default();
    p.add_table(&Rec::at(&rec, 0).unwrap());
    match geometry_in(shape_type, &p, w, h) {
        Geom::Preset { name, adj } => (name, adj.iter().map(|v| (v * 1000.0).round() / 1000.0).collect()),
        g => panic!("type {shape_type}: not a preset: {g:?}"),
    }
}

#[test]
fn tall_brace_default_curl_is_a_twelfth_of_the_height() {
    // Measured on PowerPoint's PDF: a 72.25 x 252 pt right brace curls over ~21 pt.
    assert_eq!(adj(88, &[], 72.25, 252.0), ("rightBrace".into(), vec![29065.744, 50000.0]));
    assert_eq!(adj(87, &[], 72.25, 252.0), ("leftBrace".into(), vec![29065.744, 50000.0]));
    // Wider than tall: the height is the shorter side, so DrawingML's own default comes out.
    assert_eq!(adj(88, &[], 100.0, 50.0), ("rightBrace".into(), vec![8333.333, 50000.0]));
}

#[test]
fn brace_stored_values_map_and_pin() {
    assert_eq!(adj(87, &[(ADJ1, 3600), (ADJ2, 5400)], 50.0, 200.0), ("leftBrace".into(), vec![66666.667, 25000.0]));
    // Curl larger than half the height pins to half; a negative middle pins to the top.
    assert_eq!(adj(88, &[(ADJ1, 20000), (ADJ2, -100)], 50.0, 50.0), ("rightBrace".into(), vec![50000.0, 0.0]));
}

#[test]
fn bracket_default_and_stored_curl() {
    assert_eq!(adj(85, &[], 20.0, 100.0), ("leftBracket".into(), vec![41666.667]));
    assert_eq!(adj(86, &[], 20.0, 100.0), ("rightBracket".into(), vec![41666.667]));
    assert_eq!(adj(86, &[(ADJ1, 3600)], 20.0, 100.0), ("rightBracket".into(), vec![83333.333]));
    assert_eq!(adj(85, &[(ADJ1, 21600)], 30.0, 30.0), ("leftBracket".into(), vec![50000.0]));
}
