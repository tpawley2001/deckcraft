//! Save As `.odp` keeps mirrored (axial) gradients and solid gradient borders (ODF 1.3 Part 3
//! §20.152 `draw:style`, §20.140 `draw:border`) instead of writing only the first and last colour,
//! and our importer reads them back with the same stops.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::style::{Gradient, GradientShape, GradientStop};
use deckcraft_model::{ColorRef, Fill, LayoutType, Presentation, Rgba, Shape, ShapeId, defaults};

const RED: Rgba = Rgba::rgb(0xff, 0x00, 0x00);
const BLUE: Rgba = Rgba::rgb(0x00, 0x00, 0xff);
const GREEN: Rgba = Rgba::rgb(0x00, 0x80, 0x00);

fn stops(list: &[(f64, Rgba)]) -> Vec<GradientStop> {
    list.iter().map(|&(pos, c)| GradientStop { pos, color: ColorRef::rgb(c) }).collect()
}

fn linear(list: &[(f64, Rgba)]) -> Fill {
    Fill::Gradient(Gradient {
        stops: stops(list),
        shape: GradientShape::Linear { angle: 0.0, scaled: false },
        flip: None,
        rotate_with_shape: true,
        tile: [0.0; 4],
    })
}

fn radial(list: &[(f64, Rgba)]) -> Fill {
    Fill::Gradient(Gradient {
        stops: stops(list),
        shape: GradientShape::Path { path: "circle".into(), focus: [0.5, 0.5, 0.5, 0.5] },
        flip: None,
        rotate_with_shape: true,
        tile: [0.0; 4],
    })
}

/// One slide with one rectangle per fill, named `S0`, `S1`, ...
fn deck(fills: Vec<Fill>) -> Presentation {
    let mut p = defaults::new_presentation(None);
    p.slides.clear();
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).unwrap_or_default();
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    for (i, f) in fills.into_iter().enumerate() {
        let id = ShapeId(p.alloc_id().expect("id"));
        slide.shapes.push(Shape {
            id,
            name: format!("S{i}"),
            xfrm: Some(Xfrm::new(20.0 + 110.0 * i as f64, 40.0, 100.0, 80.0)),
            fill: Some(f),
            ..Default::default()
        });
    }
    p.slides.push(Arc::new(slide));
    p
}

fn entry(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut f = zip.by_name(name).expect(name);
    let mut s = String::new();
    f.read_to_string(&mut s).expect("utf8");
    s
}

/// Every `<draw:gradient .../>` start tag in styles.xml and content.xml.
fn gradients(bytes: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    for part in ["styles.xml", "content.xml"] {
        let xml = entry(bytes, part);
        let mut rest = xml.as_str();
        while let Some(i) = rest.find("<draw:gradient ") {
            let end = rest[i..].find('>').expect("tag end") + i;
            out.push(rest[i..=end].to_string());
            rest = &rest[end..];
        }
    }
    out
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    Some(&tag[i..i + tag[i..].find('"')?])
}

fn export(fills: Vec<Fill>) -> Vec<u8> {
    deckcraft_pptx::odp_write::export_odp(&deck(fills)).expect("export")
}

fn only_gradient(fill: Fill) -> String {
    let g = gradients(&export(vec![fill]));
    assert_eq!(g.len(), 1, "{g:?}");
    g[0].clone()
}

/// Stops of shape `name` after export + import, as (pos rounded to 0.01, colour).
fn round_trip(fills: Vec<Fill>, name: &str) -> Vec<(f64, ColorRef)> {
    let back = deckcraft_pptx::import_odp(&export(fills)).expect("import");
    let sh = back.slides[0].shapes.iter().find(|s| s.name == name).unwrap_or_else(|| panic!("no {name}"));
    match sh.fill.as_ref() {
        Some(Fill::Gradient(g)) => g.stops.iter().map(|s| ((s.pos * 100.0).round() / 100.0, s.color.clone())).collect(),
        other => panic!("{name}: not a gradient: {other:?}"),
    }
}

#[test]
fn mirrored_linear_gradient_saves_as_axial() {
    let tag = only_gradient(linear(&[(0.0, RED), (0.5, BLUE), (1.0, RED)]));
    assert_eq!(attr(&tag, "draw:style"), Some("axial"), "{tag}");
    assert_eq!(attr(&tag, "draw:start-color"), Some("#ff0000"), "{tag}");
    assert_eq!(attr(&tag, "draw:end-color"), Some("#0000ff"), "{tag}");
    assert_eq!(attr(&tag, "draw:border"), Some("0%"), "{tag}");
    // Same angle mapping as linear: DrawingML 0° (left to right) is ODF 90° = 900 tenths.
    assert_eq!(attr(&tag, "draw:angle"), Some("900"), "{tag}");
}

#[test]
fn mirrored_gradient_with_solid_edges_keeps_its_border_and_round_trips() {
    let fill = linear(&[(0.0, RED), (0.2, RED), (0.5, BLUE), (0.8, RED), (1.0, RED)]);
    let tag = only_gradient(fill.clone());
    assert_eq!(attr(&tag, "draw:style"), Some("axial"), "{tag}");
    assert_eq!(attr(&tag, "draw:border"), Some("40%"), "{tag}");
    let red = ColorRef::rgb(RED);
    let blue = ColorRef::rgb(BLUE);
    assert_eq!(round_trip(vec![fill], "S0"), vec![(0.0, red.clone()), (0.2, red.clone()), (0.5, blue), (0.8, red.clone()), (1.0, red)]);
}

#[test]
fn linear_gradient_with_a_solid_start_writes_draw_border() {
    let fill = linear(&[(0.0, RED), (0.3, RED), (1.0, BLUE)]);
    let tag = only_gradient(fill.clone());
    assert_eq!(attr(&tag, "draw:style"), Some("linear"), "{tag}");
    assert_eq!(attr(&tag, "draw:start-color"), Some("#ff0000"), "{tag}");
    assert_eq!(attr(&tag, "draw:end-color"), Some("#0000ff"), "{tag}");
    assert_eq!(attr(&tag, "draw:border"), Some("30%"), "{tag}");
    assert_eq!(round_trip(vec![fill], "S0"), vec![(0.0, ColorRef::rgb(RED)), (0.3, ColorRef::rgb(RED)), (1.0, ColorRef::rgb(BLUE))]);
}

#[test]
fn radial_gradient_with_a_solid_outer_band_writes_draw_border() {
    // Centre blue, red from 60% of the radius outwards: ODF radial start (outer) red, end (centre) blue, border 40%.
    let fill = radial(&[(0.0, BLUE), (0.6, RED), (1.0, RED)]);
    let tag = only_gradient(fill.clone());
    assert_eq!(attr(&tag, "draw:style"), Some("radial"), "{tag}");
    assert_eq!(attr(&tag, "draw:start-color"), Some("#ff0000"), "{tag}");
    assert_eq!(attr(&tag, "draw:end-color"), Some("#0000ff"), "{tag}");
    assert_eq!(attr(&tag, "draw:border"), Some("40%"), "{tag}");
    assert_eq!(round_trip(vec![fill], "S0"), vec![(0.0, ColorRef::rgb(BLUE)), (0.6, ColorRef::rgb(RED)), (1.0, ColorRef::rgb(RED))]);
}

#[test]
fn other_multi_stop_gradients_keep_first_and_last() {
    // Not symmetric, no solid run: unchanged behaviour.
    let tag = only_gradient(linear(&[(0.0, RED), (0.5, GREEN), (1.0, BLUE)]));
    assert_eq!(attr(&tag, "draw:style"), Some("linear"), "{tag}");
    assert_eq!(attr(&tag, "draw:start-color"), Some("#ff0000"), "{tag}");
    assert_eq!(attr(&tag, "draw:end-color"), Some("#0000ff"), "{tag}");
    assert_eq!(attr(&tag, "draw:border"), Some("0%"), "{tag}");
    // Edge colours equal but the middle isn't at 0.5: not axial.
    let tag = only_gradient(linear(&[(0.0, RED), (0.3, BLUE), (1.0, RED)]));
    assert_eq!(attr(&tag, "draw:style"), Some("linear"), "{tag}");
}

#[test]
fn gradients_differing_only_in_border_get_their_own_definitions() {
    let g = gradients(&export(vec![linear(&[(0.0, RED), (1.0, BLUE)]), linear(&[(0.0, RED), (0.3, RED), (1.0, BLUE)])]));
    assert_eq!(g.len(), 2, "{g:?}");
    let mut borders: Vec<_> = g.iter().filter_map(|t| attr(t, "draw:border")).collect();
    borders.sort_unstable();
    assert_eq!(borders, vec!["0%", "30%"]);
}
