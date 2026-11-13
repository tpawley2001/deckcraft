//! .ppt legacy curved arrows (msosptCurvedRightArrow..msosptCurvedDownArrow, [MS-ODRAW] 2.4.24)
//! keep their own adjust values (adjustValue 0x0147, adjust2Value 0x0148, adjust3Value 0x0149),
//! mapped to DrawingML's band thickness, head width and head length, with the legacy defaults
//! when absent.

use crate::draw::Props;
use crate::geom::geometry_in;
use crate::record::Rec;
use crate::record::build::atom;
use deckcraft_geom::KurboShape;
use deckcraft_model::Geom;

const ADJ1: u16 = 0x0147;
const ADJ2: u16 = 0x0148;
const ADJ3: u16 = 0x0149;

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
        Geom::Preset { name, adj } => (name, adj),
        g => panic!("type {shape_type}: not a preset: {g:?}"),
    }
}

fn assert_close(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: {got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-6, "{what}: {got:?} vs {want:?}");
    }
}

#[test]
fn absent_values_take_the_legacy_defaults() {
    // A 57.6 x 21.6 pt curvedLeftArrow: ss = 21.6, cross axis = height (1 ss), long axis = width
    // (8/3 ss). Legacy defaults a1 12960, a2 19440, a3 7200 (left orientation):
    //   adj1 = (2 * 19440 - 12960 - 21600) / 21600 * 1e5 = 20000 (band thickness)
    //   adj2 = (21600 - 12960) / 21600 * 1e5 = 40000 (head width)
    //   adj3 = 7200 / 21600 * 8/3 * 1e5 = 88888.888... (head length)
    let (name, a) = adj(103, &[], 57.6, 21.6);
    assert_eq!(name, "curvedLeftArrow");
    assert_close(&a, &[20000.0, 40000.0, 800_000.0 / 9.0], "103 defaults");
    // The right arrow's default head base is at x = 14400, the same head length.
    let (name, a) = adj(102, &[], 57.6, 21.6);
    assert_eq!(name, "curvedRightArrow");
    assert_close(&a, &[20000.0, 40000.0, 800_000.0 / 9.0], "102 defaults");
}

#[test]
fn explicit_values_convert_per_orientation() {
    let vals = [(ADJ1, 10800), (ADJ2, 18900), (ADJ3, 16200)];
    // band = (2 * 18900 - 10800 - 21600) / 21600 = 0.25, head = 10800 / 21600 = 0.5 of the cross
    // side; head length 5400 (right, down) or 16200 (left, up) of 21600 of the long side.
    let cases: [(u16, &str, f64, f64, [f64; 3]); 8] = [
        (102, "curvedRightArrow", 200.0, 100.0, [25000.0, 50000.0, 50000.0]),
        (103, "curvedLeftArrow", 200.0, 100.0, [25000.0, 50000.0, 150_000.0]),
        (104, "curvedUpArrow", 100.0, 200.0, [25000.0, 50000.0, 150_000.0]),
        (105, "curvedDownArrow", 100.0, 200.0, [25000.0, 50000.0, 50000.0]),
        // Taller than wide for a sideways arrow: the cross side (height) is 2 ss.
        (102, "curvedRightArrow", 100.0, 200.0, [50000.0, 100_000.0, 25000.0]),
        (103, "curvedLeftArrow", 100.0, 200.0, [50000.0, 100_000.0, 75000.0]),
        (104, "curvedUpArrow", 200.0, 100.0, [50000.0, 100_000.0, 75000.0]),
        (105, "curvedDownArrow", 200.0, 100.0, [50000.0, 100_000.0, 25000.0]),
    ];
    for (t, name, w, h, want) in cases {
        let (n, a) = adj(t, &vals, w, h);
        assert_eq!(n, name);
        assert_close(&a, &want, name);
    }
}

#[test]
fn hostile_values_are_pinned() {
    let (_, a) = adj(102, &[(ADJ1, 30000), (ADJ2, -5000), (ADJ3, i32::MIN)], 100.0, 100.0);
    assert!(a.iter().all(|v| v.is_finite() && *v >= 0.0), "{a:?}");
    let (_, a) = adj(104, &[(ADJ1, i32::MIN), (ADJ2, i32::MAX), (ADJ3, i32::MAX)], 0.0, f64::NAN);
    assert!(a.iter().all(|v| v.is_finite() && *v >= 0.0), "{a:?}");
}

/// The area a preset fills at `w` x `h`, sampled on a fine grid.
fn ink(name: &str, adj: &[f64], w: f64, h: f64) -> f64 {
    let g = deckcraft_geom::preset::build(name, w, h, adj).unwrap();
    let step = 0.1;
    let (nx, ny) = ((w / step) as usize, (h / step) as usize);
    let mut n = 0usize;
    for i in 0..nx {
        for j in 0..ny {
            let p = deckcraft_geom::Point::new((i as f64 + 0.5) * step, (j as f64 + 0.5) * step);
            if g.paths.iter().any(|s| s.path.winding(p) != 0) {
                n += 1;
            }
        }
    }
    n as f64 * step * step
}

#[test]
fn default_legacy_arrow_inks_less_than_drawingml_default() {
    // 0.8 x 0.3 in. PowerPoint drew the legacy arrows with 0.72-0.76 of the ink the DrawingML
    // defaults give at the same size.
    let (w, h) = (57.6, 21.6);
    let (name, a) = adj(103, &[], w, h);
    let ratio = ink(&name, &a, w, h) / ink("curvedLeftArrow", &[], w, h);
    assert!((0.70..=0.82).contains(&ratio), "ink ratio {ratio}");
}
