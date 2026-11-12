//! Preset pattern fills (`a:pattFill`): an 8×8 two-colour tile, each cell one 96-dpi pixel
//! (0.75 pt) of the slide, as PowerPoint draws them.
//!
//! The tiles were read from PowerPoint's own slide export of every preset (black on white, at
//! exactly two output pixels per pattern pixel), so the marks, their density and their phase
//! match it. Bit 7 of each row is the leftmost cell; a set bit is the foreground colour. The
//! cells live in `deckcraft_model::pattern`.

use std::sync::Arc;

use deckcraft_color::Rgba;
use kurbo::{Affine, BezPath};
use vello_cpu::{Pixmap, RenderContext, peniko};

use crate::canvas::{Canvas, Paint};

/// Side of one pattern cell, in points.
pub const CELL: f64 = 0.75;

/// The cells of every preset, shared with the importers that map bitmaps onto them.
const TILES: &[(&str, [u8; 8])] = deckcraft_model::pattern::PRESET_TILES;

/// Every preset name, in the order of the tiles.
pub fn presets() -> impl Iterator<Item = &'static str> {
    TILES.iter().map(|(n, _)| *n)
}

/// The 8×8 tile of preset `name` (`pct50` for an unknown name).
pub fn tile(name: &str) -> [u8; 8] {
    TILES
        .iter()
        .find(|(n, _)| *n == name)
        .or_else(|| TILES.iter().find(|(n, _)| *n == "pct50"))
        .map(|(_, t)| *t)
        .unwrap_or([0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55, 0xAA, 0x55])
}

/// Is cell (`x`, `y`) of the tile the foreground?
pub fn is_fg(tile: &[u8; 8], x: usize, y: usize) -> bool {
    tile.get(y % 8).is_some_and(|row| row & (0x80 >> (x % 8)) != 0)
}

fn premul(c: Rgba, alpha: f64) -> vello_cpu::color::PremulRgba8 {
    let a = (c.a as f64 * alpha.clamp(0.0, 1.0)).round().clamp(0.0, 255.0);
    let m = |v: u8| (v as f64 * a / 255.0).round().clamp(0.0, 255.0) as u8;
    vello_cpu::color::PremulRgba8 { r: m(c.r), g: m(c.g), b: m(c.b), a: a as u8 }
}

/// The repeating 8 × 8 pixel image of tile `t` in `fg` on `bg`, faded by `alpha`: one pixel per
/// cell.
pub(crate) fn image(t: &[u8; 8], fg: Rgba, bg: Rgba, alpha: f64) -> vello_cpu::Image {
    let (f, b) = (premul(fg, alpha), premul(bg, alpha));
    let data: Vec<vello_cpu::color::PremulRgba8> = (0..64).map(|i| if is_fg(t, i % 8, i / 8) { f } else { b }).collect();
    let pm = Arc::new(Pixmap::from_parts(data, 8, 8));
    vello_cpu::Image {
        image: vello_cpu::ImageSource::Pixmap(pm),
        sampler: peniko::ImageSampler {
            x_extend: peniko::Extend::Repeat,
            y_extend: peniko::Extend::Repeat,
            // Bilinear, as PowerPoint samples the tile: exact at a whole number of output pixels
            // per cell; between, a pixel straddling two cells takes a blend of both (fitted to its
            // export at 0.75 px per cell: mean error 0.067 against 0.082 for the nearest cell).
            quality: peniko::ImageQuality::Medium,
            alpha: 1.0,
        },
    }
}

/// Where the cells of a pattern filling a path under `m` lie: the map from tile space (one unit
/// per cell) to the path's coordinates. Cells are laid out on the output from its origin (the
/// slide's top-left corner), so neighbouring shapes' patterns line up, as in PowerPoint; each is
/// [`CELL`] points times the output's scale. `None` for a degenerate `m`.
fn layout(m: Affine) -> Option<Affine> {
    let det = m.determinant();
    if !det.is_finite() || det.abs() <= 1e-12 {
        return None;
    }
    let k = crate::scale_of(m);
    let k = if k.is_finite() && k > 0.0 { k } else { 1.0 };
    Some(m.inverse() * Affine::scale(CELL * k))
}

/// `c` faded by `alpha`.
fn faded(c: Rgba, alpha: f64) -> Rgba {
    let a = (c.a as f64 * alpha.clamp(0.0, 1.0)).round().clamp(0.0, 255.0) as u8;
    Rgba { a, ..c }
}

/// Fill `path` (in the space `m` maps to the output) with preset `name` in `fg` on `bg`, faded by
/// `alpha`.
pub fn fill(ctx: &mut RenderContext, name: &str, fg: Rgba, bg: Rgba, alpha: f64, path: &BezPath, m: Affine) {
    let Some(cells) = layout(m) else { return };
    ctx.set_transform(m);
    ctx.set_paint(image(&tile(name), fg, bg, alpha));
    ctx.set_paint_transform(cells);
    ctx.fill_path(path);
    ctx.reset_paint_transform();
}

/// [`fill`] on any canvas: the pixel context draws it directly, a vector canvas gets a
/// [`Paint::Tile`] it can write as a pattern of its own (a PDF tiling pattern).
pub(crate) fn fill_on(ctx: &mut dyn Canvas, name: &str, fg: Rgba, bg: Rgba, alpha: f64, path: &BezPath, m: Affine) {
    if let Some(px) = ctx.raster() {
        fill(px, name, fg, bg, alpha, path, m);
        return;
    }
    let Some(transform) = layout(m) else { return };
    ctx.set_transform(m);
    ctx.set_paint(Paint::Tile { bits: tile(name), fg: faded(fg, alpha), bg: faded(bg, alpha), transform });
    ctx.fill_path(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawingml_preset_has_a_tile() {
        // ECMA-376 ST_PresetPatternVal.
        let all = [
            "pct5",
            "pct10",
            "pct20",
            "pct25",
            "pct30",
            "pct40",
            "pct50",
            "pct60",
            "pct70",
            "pct75",
            "pct80",
            "pct90",
            "horz",
            "vert",
            "ltHorz",
            "ltVert",
            "dkHorz",
            "dkVert",
            "narHorz",
            "narVert",
            "dashHorz",
            "dashVert",
            "cross",
            "dnDiag",
            "upDiag",
            "ltDnDiag",
            "ltUpDiag",
            "dkDnDiag",
            "dkUpDiag",
            "wdDnDiag",
            "wdUpDiag",
            "dashDnDiag",
            "dashUpDiag",
            "diagCross",
            "smCheck",
            "lgCheck",
            "smGrid",
            "lgGrid",
            "dotGrid",
            "smConfetti",
            "lgConfetti",
            "horzBrick",
            "diagBrick",
            "solidDmnd",
            "openDmnd",
            "dotDmnd",
            "plaid",
            "sphere",
            "weave",
            "divot",
            "shingle",
            "wave",
            "trellis",
            "zigZag",
        ];
        assert_eq!(all.len(), 54);
        for n in all {
            assert!(TILES.iter().any(|(t, _)| *t == n), "{n}");
        }
        assert_eq!(TILES.len(), 54);
    }

    #[test]
    fn percent_presets_get_denser() {
        // The pctN tiles set more cells as N grows (PowerPoint's own: pct5 sets 2 of 64, pct50
        // half, pct90 all but 2).
        let share = |n: &str| {
            let t = tile(n);
            (0..64).filter(|i| is_fg(&t, i % 8, i / 8)).count()
        };
        let names = ["pct5", "pct10", "pct20", "pct25", "pct30", "pct40", "pct50", "pct60", "pct70", "pct75", "pct80", "pct90"];
        assert!(names.windows(2).all(|w| share(w[0]) <= share(w[1])), "{:?}", names.map(share));
        assert_eq!((share("pct5"), share("pct50"), share("pct90")), (2, 32, 62));
        assert_eq!(tile("nonsense"), tile("pct50"));
    }
}
