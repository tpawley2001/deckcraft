//! Saturation transforms (ECMA-376 Part 1 §20.1.2.3.30-32) on a grey base colour, checked against
//! Microsoft PowerPoint's own rendering of a deck with one rectangle per transform on theme lt2
//! E8E8E8. Expected values were read from PowerPoint's PDF; each channel may differ by one level.

use deckcraft_color::{ColorTransform, Rgba, apply};

fn rgb(x: u32) -> Rgba {
    Rgba::rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

fn check(rows: &[(&str, u32, ColorTransform, u32)]) {
    let mut bad = Vec::new();
    for &(label, base, t, want) in rows {
        let got = apply(rgb(base), &[t]);
        let w = rgb(want);
        let off = [(got.r, w.r), (got.g, w.g), (got.b, w.b)].iter().map(|&(a, b)| (a as i32 - b as i32).abs()).max().unwrap();
        if off > 1 || got.a != 255 {
            bad.push(format!("{label}: got {:02X}{:02X}{:02X} a={}, want {want:06X}", got.r, got.g, got.b, got.a));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn grey_sat_and_sat_off_tint_like_powerpoint() {
    check(&[
        ("sat 50%", 0xE8E8E8, ColorTransform::Sat(50_000), 0xF4DDAE),
        ("sat 100%", 0xE8E8E8, ColorTransform::Sat(100_000), 0xFFD175),
        ("satOff -50%", 0xE8E8E8, ColorTransform::SatOff(-50_000), 0xDDF4FF),
        ("satOff -25%", 0xE8E8E8, ColorTransform::SatOff(-25_000), 0xE2EEFF),
        ("satOff +25%", 0xE8E8E8, ColorTransform::SatOff(25_000), 0xEEE2CB),
    ]);
}

#[test]
fn grey_stays_grey_for_sat_zero_sat_mod_and_hue() {
    check(&[
        ("sat 0", 0xE8E8E8, ColorTransform::Sat(0), 0xE8E8E8),
        ("satMod 50%", 0xE8E8E8, ColorTransform::SatMod(50_000), 0xE8E8E8),
        ("satMod 150%", 0xE8E8E8, ColorTransform::SatMod(150_000), 0xE8E8E8),
        ("satMod 200%", 0xE8E8E8, ColorTransform::SatMod(200_000), 0xE8E8E8),
        ("hue 0", 0xE8E8E8, ColorTransform::Hue(0), 0xE8E8E8),
        ("hue 120", 0xE8E8E8, ColorTransform::Hue(7_200_000), 0xE8E8E8),
        ("hue 240", 0xE8E8E8, ColorTransform::Hue(14_400_000), 0xE8E8E8),
        ("hueOff +30", 0xE8E8E8, ColorTransform::HueOff(1_800_000), 0xE8E8E8),
        ("hueOff -30", 0xE8E8E8, ColorTransform::HueOff(-1_800_000), 0xE8E8E8),
        ("hueOff +90", 0xE8E8E8, ColorTransform::HueOff(5_400_000), 0xE8E8E8),
        ("hueMod 50%", 0xE8E8E8, ColorTransform::HueMod(50_000), 0xE8E8E8),
        ("hueMod 150%", 0xE8E8E8, ColorTransform::HueMod(150_000), 0xE8E8E8),
        ("hueMod 200%", 0xE8E8E8, ColorTransform::HueMod(200_000), 0xE8E8E8),
    ]);
}

#[test]
fn chromatic_saturation_unchanged() {
    // Same PowerPoint deck, chromatic bases: these already match and must keep matching.
    check(&[
        ("accent4 satMod 200%", 0x0F9ED5, ColorTransform::SatMod(200_000), 0x00CAFF),
        ("accent2 satMod 150%", 0xE97132, ColorTransform::SatMod(150_000), 0xFF6304),
        ("accent4 satOff +25%", 0x0F9ED5, ColorTransform::SatOff(25_000), 0x00ABF2),
    ]);
}
