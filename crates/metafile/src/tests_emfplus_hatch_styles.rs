//! GDI+ hatch styles ([MS-EMFPLUS] 2.1.1.13): every style 0..=52 is an 8x8 pattern of the two colours.
//! Stripe styles keep their direction, percent styles their density.

use crate::canvas::{gdiplus_hatch_tile, hatch_tile};

const FG: [u8; 4] = [0x99, 0x99, 0xFF, 0xFF];
const BG: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// The tile as 8 rows of 8 booleans (true = foreground).
fn grid(style: u32) -> [[bool; 8]; 8] {
    let px = gdiplus_hatch_tile(style, FG, BG).unwrap_or_else(|| panic!("style {style} has no tile"));
    assert_eq!(px.len(), 8 * 8 * 4, "style {style}: 8x8 RGBA");
    let mut g = [[false; 8]; 8];
    for y in 0..8 {
        for x in 0..8 {
            let p = &px[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
            assert!(p == FG || p == BG, "style {style} pixel ({x},{y}) is {p:?}: only the two colours");
            g[y][x] = p == FG;
        }
    }
    g
}

fn count(g: &[[bool; 8]; 8]) -> usize {
    g.iter().flatten().filter(|b| **b).count()
}

#[test]
fn gdi_styles_match_the_gdi_tiles() {
    for s in 0..=5 {
        assert_eq!(gdiplus_hatch_tile(s, FG, BG), hatch_tile(s, FG, Some(BG)), "style {s}");
    }
}

#[test]
fn every_style_is_a_two_colour_pattern() {
    for s in 0..=52 {
        let n = count(&grid(s));
        assert!(n > 0 && n < 64, "style {s} is flat ({n} fg pixels)");
    }
    assert!(gdiplus_hatch_tile(53, FG, BG).is_none(), "53 is not a hatch style");
}

#[test]
fn light_horizontal_is_horizontal_stripes() {
    // 25 = HatchStyleLightHorizontal (the MS Graph column series PowerPoint draws as stripes).
    let g = grid(25);
    let rows: Vec<bool> = g.iter().map(|r| r[0]).collect();
    for (y, r) in g.iter().enumerate() {
        assert!(r.iter().all(|b| *b == r[0]), "row {y} not uniform: {g:?}");
    }
    assert!(rows.iter().filter(|b| **b).count() >= 2, "at least two stripes: {rows:?}");
    assert!(rows.iter().filter(|b| !**b).count() >= 4, "mostly background: {rows:?}");
}

#[test]
fn light_vertical_is_vertical_stripes() {
    let g = grid(24);
    for x in 0..8 {
        assert!((0..8).all(|y| g[y][x] == g[0][x]), "column {x} not uniform: {g:?}");
    }
    assert!((0..8).filter(|x| g[0][*x]).count() >= 2, "at least two stripes: {g:?}");
}

/// Every fg pixel continues along (dx, dy) (wrapping): a 45-degree line family.
fn diagonal(g: &[[bool; 8]; 8], dy: i32) -> bool {
    (0..8).all(|y| (0..8).all(|x| !g[y][x] || g[((y as i32 + dy).rem_euclid(8)) as usize][(x + 1) % 8]))
}

#[test]
fn diagonal_styles_slant_the_right_way() {
    // 18 LightDownward, 20 DarkDownward, 22 WideDownward: going right goes down.
    for s in [18, 20, 22] {
        let g = grid(s);
        assert!(diagonal(&g, 1), "style {s} is not a downward diagonal: {g:?}");
    }
    // 19 LightUpward, 21 DarkUpward, 23 WideUpward: going right goes up.
    for s in [19, 21, 23] {
        let g = grid(s);
        assert!(diagonal(&g, -1), "style {s} is not an upward diagonal: {g:?}");
    }
    assert!(count(&grid(20)) > count(&grid(18)), "dark lines are thicker than light ones");
}

#[test]
fn percent_styles_have_their_density() {
    let pct = [5.0, 10.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 70.0, 75.0, 80.0, 90.0];
    let mut last = 0;
    for (i, p) in pct.iter().enumerate() {
        let s = 6 + i as u32;
        let n = count(&grid(s));
        let got = n as f64 * 100.0 / 64.0;
        assert!((got - p).abs() <= 7.0, "style {s}: {got:.1}% fg, want about {p}%");
        assert!(n > last, "style {s} ({n}) not denser than the previous ({last})");
        last = n;
    }
}
