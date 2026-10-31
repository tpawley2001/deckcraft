//! Broadside's app icon, drawn in code: a ship's cannon firing at a slide, on deep-sea navy.
//!
//! The icon is a list of simple shapes in a unit square ([`shapes`]), so the same drawing is
//! painted by egui (About, the start page, the window icon) and written out as SVG and PNG by
//! `cargo run -p deckcraft-ui-egui --example app_icon`. Original work, MIT OR Apache-2.0.

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

/// One shape of the icon, in unit-square coordinates (0..1, y down).
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    /// A rectangle with rounded corners (radius in units).
    Rect { min: [f32; 2], max: [f32; 2], radius: f32, fill: [u8; 3] },
    /// A filled convex polygon.
    Poly { points: Vec<[f32; 2]>, fill: [u8; 3] },
    /// A filled circle.
    Circle { center: [f32; 2], radius: f32, fill: [u8; 3] },
    /// A straight line of width `width` (units).
    Line { from: [f32; 2], to: [f32; 2], width: f32, color: [u8; 3] },
}

const NAVY: [u8; 3] = [0x1F, 0x3A, 0x4D];
const NAVY_DEEP: [u8; 3] = [0x15, 0x2A, 0x38];
const PARCHMENT: [u8; 3] = [0xF4, 0xE9, 0xD0];
const BRASS: [u8; 3] = [0xB8, 0x86, 0x0B];
const GOLD: [u8; 3] = [0xD4, 0xA0, 0x17];
const INK: [u8; 3] = [0x2B, 0x1D, 0x0E];
const IRON: [u8; 3] = [0x26, 0x2B, 0x2F];
const WOOD: [u8; 3] = [0x8C, 0x6D, 0x46];
const OXBLOOD: [u8; 3] = [0x8B, 0x1E, 0x1E];

/// The barrel as a quadrilateral along the line `a`→`b`, `w0` wide at the breech, `w1` at the muzzle.
fn barrel(a: [f32; 2], b: [f32; 2], w0: f32, w1: f32) -> Vec<[f32; 2]> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (nx, ny) = (-dy / len, dx / len);
    vec![
        [a[0] + nx * w0 / 2.0, a[1] + ny * w0 / 2.0],
        [b[0] + nx * w1 / 2.0, b[1] + ny * w1 / 2.0],
        [b[0] - nx * w1 / 2.0, b[1] - ny * w1 / 2.0],
        [a[0] - nx * w0 / 2.0, a[1] - ny * w0 / 2.0],
    ]
}

/// A point `t` of the way from `a` to `b`.
fn lerp(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// The icon, back to front.
pub fn shapes() -> Vec<Prim> {
    let breech = [0.20, 0.70];
    let muzzle = [0.58, 0.47];
    let mut v = vec![
        // Background tile and a darker sea along the bottom.
        Prim::Rect { min: [0.04, 0.04], max: [0.96, 0.96], radius: 0.20, fill: NAVY },
        Prim::Rect { min: [0.04, 0.74], max: [0.96, 0.96], radius: 0.20, fill: NAVY_DEEP },
        Prim::Rect { min: [0.04, 0.74], max: [0.96, 0.84], radius: 0.0, fill: NAVY_DEEP },
        // The slide: a brass frame around parchment, a title bar and a bar chart.
        Prim::Rect { min: [0.40, 0.14], max: [0.90, 0.50], radius: 0.035, fill: BRASS },
        Prim::Rect { min: [0.425, 0.165], max: [0.875, 0.475], radius: 0.02, fill: PARCHMENT },
        Prim::Rect { min: [0.47, 0.205], max: [0.83, 0.245], radius: 0.01, fill: INK },
        Prim::Rect { min: [0.49, 0.36], max: [0.54, 0.44], radius: 0.0, fill: OXBLOOD },
        Prim::Rect { min: [0.58, 0.31], max: [0.63, 0.44], radius: 0.0, fill: BRASS },
        Prim::Rect { min: [0.67, 0.28], max: [0.72, 0.44], radius: 0.0, fill: NAVY },
        Prim::Rect { min: [0.76, 0.33], max: [0.81, 0.44], radius: 0.0, fill: OXBLOOD },
        // Smoke puffs at the muzzle.
        Prim::Circle { center: [0.66, 0.52], radius: 0.055, fill: PARCHMENT },
        Prim::Circle { center: [0.72, 0.58], radius: 0.04, fill: PARCHMENT },
        Prim::Circle { center: [0.63, 0.59], radius: 0.035, fill: PARCHMENT },
        // Carriage: a wooden wedge on two wheels.
        Prim::Poly { points: vec![[0.13, 0.80], [0.50, 0.80], [0.44, 0.66], [0.17, 0.70]], fill: WOOD },
    ];
    // Barrel: iron, wider at the breech, with a brass muzzle ring, a band and a knob.
    v.push(Prim::Poly { points: barrel(breech, muzzle, 0.15, 0.10), fill: IRON });
    v.push(Prim::Poly { points: barrel(lerp(breech, muzzle, 0.88), muzzle, 0.125, 0.125), fill: BRASS });
    v.push(Prim::Poly { points: barrel(lerp(breech, muzzle, 0.35), lerp(breech, muzzle, 0.42), 0.145, 0.14), fill: BRASS });
    v.push(Prim::Circle { center: [breech[0] - 0.035, breech[1] + 0.02], radius: 0.045, fill: IRON });
    // Wheels with brass hubs.
    for (x, r) in [(0.22, 0.085), (0.42, 0.075)] {
        v.push(Prim::Circle { center: [x, 0.81], radius: r, fill: INK });
        v.push(Prim::Circle { center: [x, 0.81], radius: r * 0.62, fill: WOOD });
        v.push(Prim::Circle { center: [x, 0.81], radius: r * 0.28, fill: GOLD });
    }
    v
}

fn c32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

/// Paint the icon into `r` (square or not; it fits the shorter side, centred).
pub fn paint(p: &Painter, r: Rect) {
    let side = r.width().min(r.height());
    let origin = r.center() - vec2(side / 2.0, side / 2.0);
    let at = |q: [f32; 2]| -> Pos2 { pos2(origin.x + q[0] * side, origin.y + q[1] * side) };
    for prim in shapes() {
        match prim {
            Prim::Rect { min, max, radius, fill } => {
                let rad = (radius * side).clamp(0.0, 255.0) as u8;
                p.rect_filled(Rect::from_min_max(at(min), at(max)), CornerRadius::same(rad), c32(fill));
            }
            Prim::Poly { points, fill } => {
                p.add(Shape::convex_polygon(points.into_iter().map(at).collect(), c32(fill), Stroke::NONE));
            }
            Prim::Circle { center, radius, fill } => {
                p.circle_filled(at(center), radius * side, c32(fill));
            }
            Prim::Line { from, to, width, color } => {
                p.line_segment([at(from), at(to)], Stroke::new(width * side, c32(color)));
            }
        }
    }
}

/// The icon as an SVG document `size` pixels square.
pub fn svg(size: u32) -> String {
    let s = size as f32;
    let hex = |c: [u8; 3]| format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
    let mut out = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"0 0 {size} {size}\">\n");
    for prim in shapes() {
        let line = match prim {
            Prim::Rect { min, max, radius, fill } => format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{}\"/>\n",
                min[0] * s,
                min[1] * s,
                (max[0] - min[0]) * s,
                (max[1] - min[1]) * s,
                radius * s,
                hex(fill)
            ),
            Prim::Poly { points, fill } => {
                let pts: Vec<String> = points.iter().map(|q| format!("{:.2},{:.2}", q[0] * s, q[1] * s)).collect();
                format!("  <polygon points=\"{}\" fill=\"{}\"/>\n", pts.join(" "), hex(fill))
            }
            Prim::Circle { center, radius, fill } => {
                format!("  <circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"/>\n", center[0] * s, center[1] * s, radius * s, hex(fill))
            }
            Prim::Line { from, to, width, color } => format!(
                "  <line x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>\n",
                from[0] * s,
                from[1] * s,
                to[0] * s,
                to[1] * s,
                hex(color),
                width * s
            ),
        };
        out.push_str(&line);
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_stays_inside_its_square() {
        let inside = |q: [f32; 2]| (0.0..=1.0).contains(&q[0]) && (0.0..=1.0).contains(&q[1]);
        for prim in shapes() {
            match prim {
                Prim::Rect { min, max, .. } => assert!(inside(min) && inside(max) && min[0] < max[0] && min[1] < max[1]),
                Prim::Poly { points, .. } => assert!(points.len() >= 3 && points.iter().all(|q| inside(*q))),
                Prim::Circle { center, radius, .. } => {
                    assert!(inside([center[0] - radius, center[1] - radius]) && inside([center[0] + radius, center[1] + radius]))
                }
                Prim::Line { from, to, .. } => assert!(inside(from) && inside(to)),
            }
        }
    }

    #[test]
    fn the_svg_has_every_shape() {
        let s = svg(256);
        assert!(s.starts_with("<svg") && s.trim_end().ends_with("</svg>"));
        assert_eq!(s.lines().count(), shapes().len() + 2);
    }
}
