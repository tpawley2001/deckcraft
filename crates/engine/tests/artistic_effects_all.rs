//! Artistic Effects: all 22 of PowerPoint's gallery, in its order, each a distinct, deterministic
//! pixel effect that keeps the picture's size and alpha.

use deckcraft_engine::cmd::artistic::{EFFECTS, apply};
use image::{Rgba, RgbaImage};

const ORDER: [&str; 22] = [
    "artisticMarker",
    "artisticPencilGrayscale",
    "artisticPencilSketch",
    "artisticLineDrawing",
    "artisticChalkSketch",
    "artisticPaintStrokes",
    "artisticPaintBrush",
    "artisticGlowDiffused",
    "artisticBlur",
    "artisticLightScreen",
    "artisticWatercolorSponge",
    "artisticFilmGrain",
    "artisticMosaicBubbles",
    "artisticGlass",
    "artisticCement",
    "artisticTexturizer",
    "artisticCrisscrossEtching",
    "artisticPastelsSmooth",
    "artisticPlasticWrap",
    "artisticCutout",
    "artisticPhotocopy",
    "artisticGlowEdges",
];

/// A colour gradient with a dark disc and a bright bar; alpha varies by column.
fn sample() -> RgbaImage {
    RgbaImage::from_fn(160, 120, |x, y| {
        let (dx, dy) = (x as i32 - 60, y as i32 - 60);
        let a = 155 + (x % 101) as u8;
        if dx * dx + dy * dy < 30 * 30 {
            Rgba([30, 40, 90, a])
        } else if (100..120).contains(&x) {
            Rgba([250, 230, 60, a])
        } else {
            Rgba([(x * 255 / 159) as u8, (y * 255 / 119) as u8, 128, a])
        }
    })
}

fn mad(a: &RgbaImage, b: &RgbaImage) -> f64 {
    let sum: u64 = a.pixels().zip(b.pixels()).map(|(p, q)| (0..3).map(|c| (p[c] as i32 - q[c] as i32).unsigned_abs() as u64).sum::<u64>()).sum();
    sum as f64 / (a.width() * a.height() * 3) as f64
}

#[test]
fn gallery_lists_all_22_in_powerpoints_order() {
    let names: Vec<&str> = EFFECTS.iter().map(|e| e.0).collect();
    assert_eq!(names, ORDER);
    assert!(EFFECTS.iter().all(|e| !e.1.is_empty()));
}

#[test]
fn every_effect_keeps_size_and_alpha_and_changes_the_picture() {
    let img = sample();
    for e in ORDER {
        let out = apply(e, &img).unwrap_or_else(|| panic!("{e}: not applied"));
        assert_eq!(out.dimensions(), img.dimensions(), "{e}");
        assert!(out.pixels().zip(img.pixels()).all(|(p, q)| p[3] == q[3]), "{e}: alpha changed");
        assert!(mad(&out, &img) >= 4.0, "{e}: barely changes the picture ({})", mad(&out, &img));
    }
    assert!(apply("artisticBogus", &img).is_none());
}

#[test]
fn effects_are_deterministic_and_distinct() {
    let img = sample();
    let outs: Vec<RgbaImage> = ORDER.iter().map(|e| apply(e, &img).unwrap()).collect();
    for (e, out) in ORDER.iter().zip(&outs) {
        assert_eq!(apply(e, &img).as_ref(), Some(out), "{e}: not deterministic");
    }
    for i in 0..outs.len() {
        for j in i + 1..outs.len() {
            assert_ne!(outs[i], outs[j], "{} and {} draw the same", ORDER[i], ORDER[j]);
        }
    }
}

#[test]
fn gray_effects_are_gray() {
    let img = sample();
    for e in ["artisticChalkSketch", "artisticCement", "artisticCrisscrossEtching"] {
        let out = apply(e, &img).unwrap();
        for p in out.pixels() {
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            assert!(hi - lo <= 12, "{e}: not gray {p:?}");
        }
    }
}

#[test]
fn mosaic_bubbles_draws_cells() {
    // A smooth gradient: the mosaic has far fewer distinct colours than the input.
    let img = RgbaImage::from_fn(200, 150, |x, y| Rgba([x as u8, y as u8, ((x + y) / 2) as u8, 255]));
    let out = apply("artisticMosaicBubbles", &img).unwrap();
    let distinct = |m: &RgbaImage| m.pixels().map(|p| (p[0], p[1], p[2])).collect::<std::collections::HashSet<_>>().len();
    assert!(distinct(&out) * 3 < distinct(&img), "{} vs {}", distinct(&out), distinct(&img));
}
