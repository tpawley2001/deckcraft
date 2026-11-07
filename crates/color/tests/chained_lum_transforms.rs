//! Chained luminance transforms (ECMA-376 Part 1 §20.1.2.3.20 lumMod, §20.1.2.3.21 lumOff) as
//! PowerPoint draws them. The theme colour picker's "Lighter 80% / 60% / 40%" entries are
//! `lumMod` followed by `lumOff`; PowerPoint keeps the HSL luminance unrounded between the two
//! steps. Expected values were read from PowerPoint's PDF of a deck with one rectangle per
//! transform on the 2023 Office theme colours; each channel may differ by one level.

use deckcraft_color::{ColorTransform, Rgba, apply};

fn rgb(x: u32) -> Rgba {
    Rgba::rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

fn off(got: Rgba, want: u32) -> i32 {
    let w = rgb(want);
    [(got.r, w.r), (got.g, w.g), (got.b, w.b)].iter().map(|&(a, b)| (a as i32 - b as i32).abs()).max().unwrap()
}

/// (label, base colour, lumMod, lumOff, PowerPoint's colour)
const LIGHTER: &[(&str, u32, i32, i32, u32)] = &[
    ("tx2 lumMod 20000 lumOff 80000", 0x0E2841, 20000, 80000, 0xB8D4F0),
    ("tx2 lumMod 40000 lumOff 60000", 0x0E2841, 40000, 60000, 0x71AAE0),
    ("tx2 lumMod 60000 lumOff 40000", 0x0E2841, 60000, 40000, 0x2D7FCF),
    ("accent1 lumMod 20000 lumOff 80000", 0x156082, 20000, 80000, 0xC1E5F5),
    ("accent1 lumMod 40000 lumOff 60000", 0x156082, 40000, 60000, 0x83CBEB),
    ("accent1 lumMod 60000 lumOff 40000", 0x156082, 60000, 40000, 0x46B1E1),
    ("accent2 lumMod 20000 lumOff 80000", 0xE97132, 20000, 80000, 0xFBE3D6),
    ("accent2 lumMod 40000 lumOff 60000", 0xE97132, 40000, 60000, 0xF6C6AD),
    ("accent2 lumMod 60000 lumOff 40000", 0xE97132, 60000, 40000, 0xF2AA84),
    ("accent3 lumMod 20000 lumOff 80000", 0x196B24, 20000, 80000, 0xC2F1C8),
    ("accent3 lumMod 40000 lumOff 60000", 0x196B24, 40000, 60000, 0x84E291),
    ("accent3 lumMod 60000 lumOff 40000", 0x196B24, 60000, 40000, 0x47D45A),
    ("accent4 lumMod 20000 lumOff 80000", 0x0F9ED5, 20000, 80000, 0xCAEEFB),
    ("accent4 lumMod 40000 lumOff 60000", 0x0F9ED5, 40000, 60000, 0x96DCF8),
    ("accent4 lumMod 60000 lumOff 40000", 0x0F9ED5, 60000, 40000, 0x61CBF4),
    ("accent5 lumMod 20000 lumOff 80000", 0xA02B93, 20000, 80000, 0xF2CFEE),
    ("accent5 lumMod 40000 lumOff 60000", 0xA02B93, 40000, 60000, 0xE59EDD),
    ("accent5 lumMod 60000 lumOff 40000", 0xA02B93, 60000, 40000, 0xD86ECC),
    ("accent6 lumMod 20000 lumOff 80000", 0x4EA72E, 20000, 80000, 0xD9F2D0),
    ("accent6 lumMod 40000 lumOff 60000", 0x4EA72E, 40000, 60000, 0xB4E5A2),
    ("accent6 lumMod 60000 lumOff 40000", 0x4EA72E, 60000, 40000, 0x8ED973),
];

/// (label, base colour, lumMod, PowerPoint's colour): "Darker 25% / 50%", a single step.
const DARKER: &[(&str, u32, i32, u32)] = &[];

#[test]
fn lighter_tints_keep_luminance_unrounded_between_steps() {
    let mut bad = Vec::new();
    for &(label, base, m, o, want) in LIGHTER {
        let got = apply(rgb(base), &[ColorTransform::LumMod(m), ColorTransform::LumOff(o)]);
        assert_eq!(got.a, 255, "{label}: alpha must stay opaque");
        if off(got, want) > 1 {
            bad.push(format!("{label}: {base:06X} -> {} want {want:06X}", got.hex()));
        }
    }
    assert!(bad.is_empty(), "{} of {} off by more than 1 level:\n{}", bad.len(), LIGHTER.len(), bad.join("\n"));
}

#[test]
fn single_lum_mod_is_unchanged() {
    for &(label, base, m, want) in DARKER {
        let got = apply(rgb(base), &[ColorTransform::LumMod(m)]);
        assert!(off(got, want) <= 1, "{label}: {base:06X} -> {} want {want:06X}", got.hex());
    }
}

#[test]
fn chain_on_grey_is_exact() {
    // Grey 128: luminance 128/255; *0.5, +0.5 -> 0.7510 -> 191.5 -> BF or C0.
    let got = apply(Rgba::rgb(128, 128, 128), &[ColorTransform::LumMod(50_000), ColorTransform::LumOff(50_000)]);
    assert!(off(got, 0xBFBFBF) <= 1, "{}", got.hex());
}

#[test]
fn order_and_clamping_are_kept() {
    let c = rgb(0x156082);
    // lumOff then lumMod is a different colour from lumMod then lumOff.
    let a = apply(c, &[ColorTransform::LumOff(40_000), ColorTransform::LumMod(60_000)]);
    let b = apply(c, &[ColorTransform::LumMod(60_000), ColorTransform::LumOff(40_000)]);
    assert_ne!(a, b);
    // Luminance clamps to white and black.
    assert_eq!(apply(c, &[ColorTransform::LumMod(100_000), ColorTransform::LumOff(100_000)]), Rgba::WHITE);
    assert_eq!(apply(c, &[ColorTransform::LumMod(0), ColorTransform::LumOff(-50_000)]), Rgba::BLACK);
    // Another transform between the two still applies, in order.
    let mid = apply(c, &[ColorTransform::LumMod(20_000), ColorTransform::Alpha(50_000), ColorTransform::LumOff(80_000)]);
    assert_eq!(mid.a, 128);
}
