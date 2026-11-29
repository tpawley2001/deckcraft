//! The other artistic effects: marker, sketches, smears, textures, mosaic, glass… Each works on
//! a float copy of the picture with separable or running-sum filters, so the cost per pixel does
//! not grow with the effect's radius. Noise is hashed from the pixel position, so the same
//! picture always gives the same result.

use image::{Rgba, RgbaImage};

/// A picture's colour channels as floats (0–255), row by row.
#[derive(Clone)]
struct Buf {
    w: usize,
    h: usize,
    px: Vec<[f32; 3]>,
}

impl Buf {
    fn from_rgba(img: &RgbaImage) -> Self {
        let px = img.pixels().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
        Buf { w: img.width() as usize, h: img.height() as usize, px }
    }

    /// The pixel at (x, y), the nearest edge pixel when outside.
    fn at(&self, x: i64, y: i64) -> [f32; 3] {
        let x = x.clamp(0, self.w as i64 - 1) as usize;
        let y = y.clamp(0, self.h as i64 - 1) as usize;
        self.px.get(y * self.w + x).copied().unwrap_or_default()
    }

    fn map(&self, f: impl Fn(usize, usize, [f32; 3]) -> [f32; 3]) -> Buf {
        let w = self.w.max(1);
        let px = self.px.iter().enumerate().map(|(i, c)| f(i % w, i / w, *c)).collect();
        Buf { w: self.w, h: self.h, px }
    }

    /// Back to RGBA, with `img`'s alpha per pixel.
    fn to_rgba(&self, img: &RgbaImage) -> RgbaImage {
        let mut out = img.clone();
        for (o, c) in out.pixels_mut().zip(&self.px) {
            let q = |v: f32| v.round().clamp(0.0, 255.0) as u8;
            *o = Rgba([q(c[0]), q(c[1]), q(c[2]), o[3]]);
        }
        out
    }

    /// Averages along each line over a window of `r` either side (running sums). A line is
    /// (first pixel index, index step, pixel count).
    fn smear_lines(&self, lines: impl Iterator<Item = (i64, i64, i64)>, r: usize) -> Buf {
        let mut out = self.clone();
        let mut pre: Vec<[f32; 3]> = Vec::new();
        for (start, step, len) in lines {
            let line = (0..len).map(|j| (start + j * step).max(0) as usize);
            pre.clear();
            pre.push([0.0; 3]);
            let mut acc = [0.0f32; 3];
            for i in line.clone() {
                let c = self.px.get(i).copied().unwrap_or_default();
                for (a, v) in acc.iter_mut().zip(c) {
                    *a += v;
                }
                pre.push(acc);
            }
            let n = len.max(0) as usize;
            for (j, i) in line.enumerate() {
                let (lo, hi) = (j.saturating_sub(r), (j + r + 1).min(n));
                let (a, b) = (pre.get(lo).copied().unwrap_or_default(), pre.get(hi).copied().unwrap_or_default());
                let cnt = (hi - lo).max(1) as f32;
                if let Some(o) = out.px.get_mut(i) {
                    *o = [(b[0] - a[0]) / cnt, (b[1] - a[1]) / cnt, (b[2] - a[2]) / cnt];
                }
            }
        }
        out
    }

    /// Box blur of radius `r` (one horizontal and one vertical pass).
    fn box_blur(&self, r: usize) -> Buf {
        if r == 0 {
            return self.clone();
        }
        let (w, h) = (self.w as i64, self.h as i64);
        self.smear_lines((0..h).map(|y| (y * w, 1, w)), r).smear_lines((0..w).map(|x| (x, w, h)), r)
    }

    /// Three box blurs: close to a Gaussian.
    fn soft_blur(&self, r: usize) -> Buf {
        self.box_blur(r).box_blur(r).box_blur(r)
    }

    /// Averages along 45° lines: down-right when `down`, else up-right.
    fn diagonal_smear(&self, r: usize, down: bool) -> Buf {
        let (w, h) = (self.w as i64, self.h as i64);
        let lines = (0..(w + h - 1)).map(|d| {
            // Down-right lines start on the left column or the top row; up-right ones on the
            // left column or the bottom row.
            let (x, y) = if down {
                if d < h { (0, h - 1 - d) } else { (d - h + 1, 0) }
            } else if d < h {
                (0, d)
            } else {
                (d - h + 1, h - 1)
            };
            let room_y = if down { h - y } else { y + 1 };
            (y * w + x, if down { w + 1 } else { 1 - w }, (w - x).min(room_y))
        });
        self.smear_lines(lines, r)
    }

    fn luma(&self) -> Vec<f32> {
        self.px.iter().map(|c| lum(*c)).collect()
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn posterize(v: f32, levels: f32) -> f32 {
    ((v / 255.0).clamp(0.0, 1.0) * (levels - 1.0)).round() / (levels - 1.0) * 255.0
}

/// A value in 0..1 from a position and seed.
fn hash(x: i64, y: i64, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h & 0xFF_FFFF) as f32 / 16_777_216.0
}

/// Smooth noise in 0..1 with features about `cell` pixels apart.
fn smooth_noise(x: f32, y: f32, cell: f32, seed: u32) -> f32 {
    let (fx, fy) = (x / cell, y / cell);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = (fx - ix, fy - iy);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (ix as i64, iy as i64);
    let a = hash(ix, iy, seed) + (hash(ix + 1, iy, seed) - hash(ix, iy, seed)) * sx;
    let b = hash(ix, iy + 1, seed) + (hash(ix + 1, iy + 1, seed) - hash(ix, iy + 1, seed)) * sx;
    a + (b - a) * sy
}

/// Sobel edge strength per pixel (about 0–255) of a luminance plane.
fn edge_map(l: &[f32], w: usize, h: usize) -> Vec<f32> {
    let at = |x: i64, y: i64| l.get(y.clamp(0, h as i64 - 1) as usize * w + x.clamp(0, w as i64 - 1) as usize).copied().unwrap_or(0.0);
    (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let gx = at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1) - at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1);
            let gy = at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1) - at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1);
            ((gx * gx + gy * gy).sqrt() / 4.0).min(255.0)
        })
        .collect()
}

fn gray3(v: f32) -> [f32; 3] {
    [v, v, v]
}

/// Moves `c`'s saturation by `k` (1 = unchanged) around its luminance.
fn saturate(c: [f32; 3], k: f32) -> [f32; 3] {
    let l = lum(c);
    [l + (c[0] - l) * k, l + (c[1] - l) * k, l + (c[2] - l) * k]
}

fn radius(scale: f32, k: f32) -> usize {
    (k * scale).round().max(1.0) as usize
}

/// Applies one of the effects not handled in the parent module; `None` for unknown names.
pub(super) fn apply(effect: &str, img: &RgbaImage, scale: f32) -> Option<RgbaImage> {
    let src = Buf::from_rgba(img);
    let (w, h) = (src.w, src.h);
    let out = match effect {
        "artisticMarker" => {
            let soft = src.soft_blur(radius(scale, 1.5));
            let e = edge_map(&soft.luma(), w, h);
            soft.map(|x, y, c| {
                let k = 1.0 - (e.get(y * w + x).copied().unwrap_or(0.0) / 255.0 * 3.0).min(0.85);
                [posterize(c[0], 6.0) * k, posterize(c[1], 6.0) * k, posterize(c[2], 6.0) * k]
            })
        }
        "artisticPencilSketch" => {
            let soft = src.box_blur(radius(scale, 0.8));
            let sl = soft.luma();
            let e = edge_map(&sl, w, h);
            src.map(|x, y, c| {
                let i = y * w + x;
                let (ev, gv) = (e.get(i).copied().unwrap_or(0.0), sl.get(i).copied().unwrap_or(0.0));
                let v = (255.0 - ev * 2.0 - (255.0 - gv) * 0.25).clamp(0.0, 255.0);
                let l = lum(c);
                [v + (c[0] - l) * 0.25, v + (c[1] - l) * 0.25, v + (c[2] - l) * 0.25]
            })
        }
        "artisticChalkSketch" => {
            let soft = src.box_blur(radius(scale, 0.8));
            let sl = soft.luma();
            let e = edge_map(&sl, w, h);
            src.map(|x, y, _| {
                let i = y * w + x;
                let v = 55.0
                    + e.get(i).copied().unwrap_or(0.0) * 2.5
                    + sl.get(i).copied().unwrap_or(0.0) * 0.2
                    + (hash(x as i64, y as i64, 7) - 0.5) * 16.0;
                let v = v.clamp(0.0, 243.0);
                [v, v + 4.0, v + 10.0]
            })
        }
        "artisticPaintStrokes" => {
            src.diagonal_smear(radius(scale, 4.0), true).map(|_, _, c| [posterize(c[0], 12.0), posterize(c[1], 12.0), posterize(c[2], 12.0)])
        }
        "artisticPaintBrush" => src
            .diagonal_smear(radius(scale, 10.0).max(3), false)
            .box_blur(radius(scale, 1.0))
            .map(|_, _, c| [posterize(c[0], 10.0), posterize(c[1], 10.0), posterize(c[2], 10.0)]),
        "artisticGlowDiffused" => {
            let bright = src.map(|_, _, c| {
                let k = ((lum(c) - 140.0) / 115.0).clamp(0.0, 1.0);
                [c[0] * k, c[1] * k, c[2] * k]
            });
            let bloom = bright.soft_blur(radius(scale, 6.0));
            src.map(|x, y, c| {
                let b = bloom.px.get(y * w + x).copied().unwrap_or_default();
                let c = saturate(c, 0.5);
                [c[0] * 0.7 + 70.0 + b[0] * 0.8, c[1] * 0.7 + 70.0 + b[1] * 0.8, c[2] * 0.7 + 70.0 + b[2] * 0.8]
            })
        }
        "artisticLightScreen" => {
            let p = radius(scale, 5.0).max(4);
            src.map(|x, y, c| {
                let k = if x % p == 0 || y % p == 0 { 0.82 } else { 1.0 };
                [(c[0] * 0.6 + 102.0) * k, (c[1] * 0.6 + 102.0) * k, (c[2] * 0.6 + 102.0) * k]
            })
        }
        "artisticWatercolorSponge" => {
            let cell = 8.0 * scale.max(0.5);
            src.soft_blur(radius(scale, 2.0)).map(|x, y, c| {
                let n = (smooth_noise(x as f32, y as f32, cell, 11) - 0.5) * 40.0 + (hash(x as i64, y as i64, 12) - 0.5) * 14.0;
                [posterize(c[0], 8.0) + n, posterize(c[1], 8.0) + n, posterize(c[2], 8.0) + n]
            })
        }
        "artisticMosaicBubbles" => mosaic(&src, scale),
        "artisticGlass" => {
            let soft = src.box_blur(radius(scale, 0.7));
            let (cell, amp) = (20.0 * scale.max(0.3), (5.0 * scale).max(6.0));
            src.map(|x, y, _| {
                let (fx, fy) = (x as f32, y as f32);
                let dx = (smooth_noise(fx, fy, cell, 21) - 0.5) * 2.0 * amp;
                let dy = (smooth_noise(fx, fy, cell, 22) - 0.5) * 2.0 * amp;
                soft.at((fx + dx).round() as i64, (fy + dy).round() as i64)
            })
        }
        "artisticCement" => {
            let l = src.luma();
            let tex = |x: i64, y: i64| hash(x, y, 31) * 0.6 + smooth_noise(x as f32, y as f32, 3.0 * scale.max(0.5), 32) * 0.4;
            src.map(|x, y, _| {
                let (xi, yi) = (x as i64, y as i64);
                let emboss = (tex(xi - 1, yi - 1) - tex(xi + 1, yi + 1)) * 90.0;
                let v = l.get(y * w + x).copied().unwrap_or(0.0) * 0.7 + 50.0 + emboss + (hash(xi, yi, 33) - 0.5) * 30.0;
                gray3(v)
            })
        }
        "artisticTexturizer" => {
            let p = 6.0 * scale.max(0.7);
            let weave = |x: f32, y: f32| {
                let (u, v) = ((x / p).rem_euclid(2.0), (y / p).rem_euclid(2.0));
                // Alternating over/under threads: horizontal in two squares, vertical in two.
                let horiz = (u < 1.0) == (v < 1.0);
                let t = if horiz { (y / p * std::f32::consts::PI * 2.0).sin() } else { (x / p * std::f32::consts::PI * 2.0).sin() };
                0.5 + 0.5 * t
            };
            src.map(|x, y, c| {
                let (fx, fy) = (x as f32, y as f32);
                let light = (weave(fx - 1.0, fy - 1.0) - weave(fx + 1.0, fy + 1.0)) * 0.25;
                let m = (0.78 + 0.22 * weave(fx, fy) + light).clamp(0.4, 1.2);
                [c[0] * m, c[1] * m, c[2] * m]
            })
        }
        "artisticCrisscrossEtching" => {
            let l = src.box_blur(radius(scale, 1.0)).luma();
            let p = radius(scale, 6.0).max(5) as i64;
            src.map(|x, y, _| {
                let d = 1.0 - l.get(y * w + x).copied().unwrap_or(0.0) / 255.0;
                let (xi, yi) = (x as i64, y as i64);
                let a = (xi + yi).rem_euclid(p) == 0;
                let b = (xi - yi).rem_euclid(p) == 0;
                let a2 = (xi + yi + p / 2).rem_euclid(p) == 0;
                let ink = (a && d > 0.2) || (b && d > 0.45) || (a2 && d > 0.7);
                gray3(if ink { 60.0 + (1.0 - d) * 60.0 } else { 235.0 - d * 40.0 })
            })
        }
        "artisticPastelsSmooth" => {
            let smooth = src.soft_blur(radius(scale, 3.0));
            let e = edge_map(&src.luma(), w, h);
            src.map(|x, y, c| {
                let i = y * w + x;
                let k = (e.get(i).copied().unwrap_or(0.0) / 255.0 * 2.0).min(0.6);
                let s = smooth.px.get(i).copied().unwrap_or_default();
                let m = [s[0] + (c[0] - s[0]) * k, s[1] + (c[1] - s[1]) * k, s[2] + (c[2] - s[2]) * k];
                let m = saturate(m, 1.35);
                [m[0] * 0.85 + 45.0, m[1] * 0.85 + 45.0, m[2] * 0.85 + 45.0]
            })
        }
        "artisticPlasticWrap" => {
            let sl = src.soft_blur(radius(scale, 3.0)).luma();
            let at = |x: i64, y: i64| sl.get(y.clamp(0, h as i64 - 1) as usize * w + x.clamp(0, w as i64 - 1) as usize).copied().unwrap_or(0.0);
            let st = radius(scale, 2.0) as i64;
            src.map(|x, y, c| {
                let (xi, yi) = (x as i64, y as i64);
                let gx = at(xi + st, yi) - at(xi - st, yi);
                let gy = at(xi, yi + st) - at(xi, yi - st);
                let g = (gx * gx + gy * gy).sqrt() / (2.0 * st as f32);
                let hl = ((g - 2.0) / 10.0).clamp(0.0, 1.0);
                let hl = hl * hl * 230.0;
                [c[0] * 0.9 + hl, c[1] * 0.9 + hl, c[2] * 0.9 + hl]
            })
        }
        _ => return None,
    };
    Some(out.to_rgba(img))
}

/// Mosaic Bubbles: round cells of the cell's average colour, shaded like a bubble in a few steps.
fn mosaic(src: &Buf, scale: f32) -> Buf {
    let (w, h) = (src.w, src.h);
    let cell = ((scale * 1000.0 * 0.03).round()).max(6.0);
    // Hex-like packing: rows sqrt(3)/2 of a cell apart, every other row shifted by half a cell.
    let row_h = cell * 0.866;
    let cols = (w as f32 / cell).ceil() as usize + 2;
    let rows = (h as f32 / row_h).ceil() as usize + 2;
    // The nearest bubble centre to pixel (x, y): (cell index, dx, dy, distance).
    let nearest = |x: usize, y: usize| -> (usize, f32, f32, f32) {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let r0 = ((fy - row_h / 2.0) / row_h).floor() as i64;
        let mut best = (0usize, 0.0f32, 0.0f32, f32::MAX);
        for r in (r0 - 1)..=(r0 + 2) {
            if r < 0 || r as usize >= rows {
                continue;
            }
            let off = if r % 2 == 1 { cell / 2.0 } else { 0.0 };
            let cy = r as f32 * row_h + row_h / 2.0;
            let c = ((fx - off - cell / 2.0) / cell).round().clamp(0.0, cols as f32 - 1.0);
            let cx = c * cell + cell / 2.0 + off;
            let (dx, dy) = (fx - cx, fy - cy);
            let d = (dx * dx + dy * dy).sqrt();
            if d < best.3 {
                best = (r as usize * cols + c as usize, dx, dy, d);
            }
        }
        best
    };
    let mut sums = vec![([0.0f32; 3], 0.0f32); cols * rows];
    for (i, c) in src.px.iter().enumerate() {
        let (k, ..) = nearest(i % w.max(1), i / w.max(1));
        if let Some(s) = sums.get_mut(k) {
            for (a, v) in s.0.iter_mut().zip(c) {
                *a += v;
            }
            s.1 += 1.0;
        }
    }
    let radius = cell * 0.48;
    src.map(|x, y, _| {
        let (k, dx, dy, d) = nearest(x, y);
        let (s, n) = sums.get(k).copied().unwrap_or(([0.0; 3], 1.0));
        let avg = [s[0] / n.max(1.0), s[1] / n.max(1.0), s[2] / n.max(1.0)];
        // Seven shades inside the disc (lit from the upper left, darker at the rim), the eighth for the gap.
        let step = if d > radius {
            7.0
        } else {
            let t = d / radius;
            let toward_light = (-(dx + dy) / (std::f32::consts::SQRT_2 * radius)).clamp(-1.0, 1.0);
            let lit = (1.0 - t * t) * 0.6 + (toward_light * 0.5 + 0.5) * 0.4;
            ((1.0 - lit) * 6.0).round().clamp(0.0, 6.0)
        };
        let k = 1.22 - step * 0.08;
        [avg[0] * k, avg[1] * k, avg[2] * k]
    })
}
