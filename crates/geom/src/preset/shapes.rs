use super::builder::{Corner, Pb, corner_rect, fill, mid_sites, shade, simple, stroke_only, tip_handle};
use super::catalog::{FillMode, Geometry, SubPath};
use super::{BezPath, Point, Rect};

pub(super) fn wedge_rect(w: f64, h: f64, a0: f64, a1: f64, r: f64) -> Geometry {
    let tip = Point::new(w / 2.0 + w * a0 / 1e5, h / 2.0 + h * a1 / 1e5);
    let inside = tip.x > 0.0 && tip.x < w && tip.y > 0.0 && tip.y < h;
    let (dx, dy) = ((tip.x - w / 2.0) / w.max(1e-9), (tip.y - h / 2.0) / h.max(1e-9));
    let mut b = Pb::new();
    let r = r.min(w / 2.0).min(h / 2.0);
    // Walk clockwise from the top-left; insert the wedge on the edge facing the tip.
    let horiz = dx.abs() > dy.abs();
    // The wedge's base: 2..5 twelfths of the edge on the tip's side of the centre when it is
    // before it, 7..10 twelfths when after (presetShapeDefinitions' xg1/xg2, yg1/yg2).
    let (bx0, bx1) = if tip.x < w / 2.0 { (w * 2.0 / 12.0, w * 5.0 / 12.0) } else { (w * 7.0 / 12.0, w * 10.0 / 12.0) };
    let (by0, by1) = if tip.y < h / 2.0 { (h * 2.0 / 12.0, h * 5.0 / 12.0) } else { (h * 7.0 / 12.0, h * 10.0 / 12.0) };
    b.m(r, 0.0);
    if !inside && !horiz && dy < 0.0 {
        b.l(bx0, 0.0).l(tip.x, tip.y).l(bx1, 0.0);
    }
    b.l(w - r, 0.0);
    if r > 0.0 {
        b.arc(r, r, 270.0, 90.0);
    }
    if !inside && horiz && dx > 0.0 {
        b.l(w, by0).l(tip.x, tip.y).l(w, by1);
    }
    b.l(w, h - r);
    if r > 0.0 {
        b.arc(r, r, 0.0, 90.0);
    }
    if !inside && !horiz && dy > 0.0 {
        b.l(bx1, h).l(tip.x, tip.y).l(bx0, h);
    }
    b.l(r, h);
    if r > 0.0 {
        b.arc(r, r, 90.0, 90.0);
    }
    if !inside && horiz && dx < 0.0 {
        b.l(0.0, by1).l(tip.x, tip.y).l(0.0, by0);
    }
    b.l(0.0, r);
    if r > 0.0 {
        b.arc(r, r, 180.0, 90.0);
    }
    b.z();
    let mut g = simple(b.take(), Rect::new(0.0, 0.0, w, h).inset(-r * 0.29289), w, h);
    g.handles.push(tip_handle(w, h, tip));
    g
}

/// ECMA-376 cloud outline arcs (radii in 43200ths of the box, angles in 60000ths of a degree,
/// as DrawingML `arcTo` takes them), from the start point (3900, 14370).
const CLOUD_ARCS: [(f64, f64, f64, f64); 11] = [
    (6753.0, 9190.0, -11429249.0, 7426832.0),
    (5333.0, 7267.0, -8646143.0, 5396714.0),
    (4365.0, 5945.0, -8748475.0, 5983381.0),
    (4857.0, 6595.0, -7859164.0, 7034504.0),
    (5333.0, 7273.0, -4722533.0, 6541615.0),
    (6775.0, 9220.0, -2776035.0, 7816140.0),
    (5785.0, 7867.0, 37501.0, 6842000.0),
    (6752.0, 9215.0, 1347096.0, 6910353.0),
    (7720.0, 10543.0, 3974558.0, 4542661.0),
    (4360.0, 5918.0, -16496525.0, 8804134.0),
    (4345.0, 5945.0, -14809710.0, 9151131.0),
];

/// The cloud's creases: short arcs inside the outline, each from its own start point.
const CLOUD_CREASES: [(f64, f64, f64, f64, f64, f64); 11] = [
    (4693.0, 26177.0, 4345.0, 5945.0, 5204520.0, 1585770.0),
    (6928.0, 34899.0, 4360.0, 5918.0, 4416628.0, 686848.0),
    (16478.0, 39090.0, 6752.0, 9215.0, 8257449.0, 844866.0),
    (28827.0, 34751.0, 6752.0, 9215.0, 387196.0, 959901.0),
    (34129.0, 22954.0, 5785.0, 7867.0, -4217541.0, 4255042.0),
    (41798.0, 15354.0, 5333.0, 7273.0, 1819082.0, 1665090.0),
    (38324.0, 5426.0, 4857.0, 6595.0, -824660.0, 891534.0),
    (29078.0, 3952.0, 4857.0, 6595.0, -8950887.0, 1091722.0),
    (22141.0, 4720.0, 4365.0, 5945.0, -9809656.0, 1061181.0),
    (14000.0, 5192.0, 6753.0, 9190.0, -4002417.0, 739161.0),
    (4127.0, 15789.0, 6753.0, 9190.0, 9459261.0, 711490.0),
];

pub(super) fn cloud(name: &str, w: f64, h: f64, a0: f64, a1: f64) -> Geometry {
    // Drawn in the path's own 43200-unit square, then stretched to the box (as DrawingML lays out
    // a path with its own w and h), so the arcs keep their shape's proportions at any aspect.
    let to_box = kurbo::Affine::scale_non_uniform(w / 43200.0, h / 43200.0);
    let deg = |v: f64| v / 60000.0;
    let mut b = Pb::new();
    b.m(3900.0, 14370.0);
    for (wr, hr, st, sw) in CLOUD_ARCS {
        b.arc_spec(wr, hr, deg(st), deg(sw));
    }
    b.z();
    let mut creases = Pb::new();
    for (x, y, wr, hr, st, sw) in CLOUD_CREASES {
        creases.m(x, y).arc_spec(wr, hr, deg(st), deg(sw));
    }
    let mut outline = b.take();
    outline.apply_affine(to_box);
    let mut paths = vec![fill(outline)];
    if name == "cloud" {
        let mut c = creases.take();
        c.apply_affine(to_box);
        paths.push(stroke_only(c));
    }
    let text_rect = Rect::new(w * 2977.0 / 21600.0, h * 3262.0 / 21600.0, w * 17087.0 / 21600.0, h * 17337.0 / 21600.0);
    let mut handles = vec![];
    if name == "cloudCallout" {
        let tip = Point::new(w / 2.0 + w * a0 / 1e5, h / 2.0 + h * a1 / 1e5);
        let c = Point::new(w / 2.0, h / 2.0);
        let mut bubbles = Pb::new();
        for (k, r) in [(0.55, 0.06), (0.75, 0.045), (0.95, 0.03)] {
            let p = c + (tip - c) * k;
            if !(p.x > w * 0.1 && p.x < w * 0.9 && p.y > h * 0.1 && p.y < h * 0.9) || k > 0.9 {
                bubbles.ellipse(p.x, p.y, w * r, h * r);
            }
        }
        paths.push(fill(bubbles.take()));
        handles.push(tip_handle(w, h, tip));
    }
    Geometry { paths, text_rect, handles, sites: mid_sites(w, h) }
}

/// The equation shapes, by ECMA-376's formulas (checked against PowerPoint's outlines at several
/// sizes and adjust values). Their bars span 73.49% of the width; the plus and multiply bars are
/// `adj1` of the shorter side thick, the others' `adj1` of the height.
pub(super) fn math(name: &str, w: f64, h: f64, a0: f64, a1: f64, a2: f64) -> Geometry {
    let pin = |lo: f64, v: f64, hi: f64| v.max(lo).min(hi.max(lo));
    let ss = w.min(h);
    let (hc, vc) = (w / 2.0, h / 2.0);
    let dx1 = w * 73490.0 / 200000.0;
    let (x1, x2) = (hc - dx1, hc + dx1);
    let mut b = Pb::new();
    let text = match name {
        "mathPlus" => {
            let a = pin(0.0, a0, 73490.0);
            let dy1 = h * 73490.0 / 200000.0;
            let dx2 = ss * a / 200000.0;
            let (y1, y2, y3, y4) = (vc - dy1, vc - dx2, vc + dx2, vc + dy1);
            let (xa, xb) = (hc - dx2, hc + dx2);
            b.poly(&[(x1, y2), (xa, y2), (xa, y1), (xb, y1), (xb, y2), (x2, y2), (x2, y3), (xb, y3), (xb, y4), (xa, y4), (xa, y3), (x1, y3)]);
            Rect::new(x1, y2, x2, y3)
        }
        "mathMinus" => {
            let dy1 = h * pin(0.0, a0, 100000.0) / 200000.0;
            b.poly(&[(x1, vc - dy1), (x2, vc - dy1), (x2, vc + dy1), (x1, vc + dy1)]);
            Rect::new(x1, vc - dy1, x2, vc + dy1)
        }
        "mathEqual" => {
            let a = pin(0.0, a0, 36745.0);
            let g = pin(0.0, a1, 100000.0 - 2.0 * a);
            let (dy1, dy2) = (h * a / 100000.0, h * g / 200000.0);
            let (y2, y3) = (vc - dy2, vc + dy2);
            let (y1, y4) = (y2 - dy1, y3 + dy1);
            b.poly(&[(x1, y1), (x2, y1), (x2, y2), (x1, y2)]);
            b.poly(&[(x1, y3), (x2, y3), (x2, y4), (x1, y4)]);
            Rect::new(x1, y1, x2, y4)
        }
        "mathNotEqual" => {
            let a = pin(0.0, a0, 50000.0);
            let cr_ang = pin(4200000.0, a1, 6600000.0);
            let g = pin(0.0, a2, 100000.0 - 2.0 * a);
            let (dy1, dy2) = (h * a / 100000.0, h * g / 200000.0);
            let hd2 = (h / 2.0).max(1e-9);
            let (y2, y3) = (vc - dy2, vc + dy2);
            let (y1, y4) = (y2 - dy1, y3 + dy1);
            let cadj2 = cr_ang - 5400000.0;
            let xadj2 = hd2 * (cadj2 / 60000.0).to_radians().tan();
            let len = xadj2.hypot(hd2);
            let bhw = len * dy1 / hd2;
            let x7 = hc + xadj2 - bhw / 2.0;
            let at = |y: f64| x7 - xadj2 * y / hd2;
            let (x6, x5, x4, x3) = (at(y1), at(y2), at(y3), at(y4));
            let rx7 = x7 + bhw;
            let dx7 = dy1 * hd2 / len;
            let dy3 = dy1 * xadj2 / len;
            let (rx, lx, ry, ly) = if cadj2 > 0.0 { (x7 + dx7, x7, dy3, 0.0) } else { (rx7, rx7 - dx7, 0.0, -dy3) };
            b.poly(&[
                (x1, y1),
                (x6, y1),
                (lx, ly),
                (rx, ry),
                (x6 + bhw, y1),
                (x2, y1),
                (x2, y2),
                (x5 + bhw, y2),
                (x4 + bhw, y3),
                (x2, y3),
                (x2, y4),
                (x3 + bhw, y4),
                (w - lx, h - ly),
                (w - rx, h - ry),
                (x3, y4),
                (x1, y4),
                (x1, y3),
                (x4, y3),
                (x5, y2),
                (x1, y2),
            ]);
            Rect::new(x1, y1, x2, y4)
        }
        "mathDivide" => {
            let a = pin(1000.0, a0, 36745.0);
            let max3 = ((73490.0 - a) / 4.0).min(36745.0 * w / h.max(1e-9));
            let r3 = pin(1000.0, a2, max3);
            let g = pin(0.0, a1, 73490.0 - 4.0 * r3 - a);
            let dy1 = h * a / 200000.0;
            let yg = h * g / 100000.0;
            let rad = h * r3 / 100000.0;
            let (y3, y4) = (vc - dy1, vc + dy1);
            let y2 = y3 - (yg + rad);
            let y1 = y2 - rad;
            b.ellipse(hc, y1 + rad, rad, rad);
            b.ellipse(hc, h - y1 - rad, rad, rad);
            b.poly(&[(x1, y3), (x2, y3), (x2, y4), (x1, y4)]);
            Rect::new(x1, y3, x2, y4)
        }
        _ => {
            // mathMultiply: an X whose arms run along the box's diagonals.
            let th = ss * pin(0.0, a0, 51965.0) / 100000.0;
            let ang = h.atan2(w);
            let (sa, ca, ta) = (ang.sin(), ang.cos(), ang.tan().max(1e-9));
            let lm = w.hypot(h) * (1.0 - 51965.0 / 100000.0);
            let (xm, ym) = (ca * lm / 2.0, sa * lm / 2.0);
            let (dxam, dyam) = (sa * th / 2.0, ca * th / 2.0);
            let (xa, ya, xb, yb) = (xm - dxam, ym + dyam, xm + dxam, ym - dyam);
            let yc = (hc - xb) * ta + yb;
            let (xd, xe) = (w - xb, w - xa);
            let xfe = (vc - ya) / ta;
            let (xf, xl) = (xe - xfe, xa + xfe);
            let (yg, yh, yi) = (h - ya, h - yb, h - yc);
            b.poly(&[(xa, ya), (xb, yb), (hc, yc), (xd, yb), (xe, ya), (xf, vc), (xe, yg), (xd, yh), (hc, yi), (xb, yh), (xa, yg), (xl, vc)]);
            Rect::new(xa, yb, xe, yh)
        }
    };
    Geometry { paths: vec![fill(b.take())], text_rect: text, handles: vec![], sites: mid_sites(w, h) }
}

pub(super) fn ribbon(up: bool, w: f64, h: f64, a0: f64, a1: f64) -> Geometry {
    let fold = h * a0.clamp(0.0, 33333.0) / 1e5;
    let cw = w * a1.clamp(25000.0, 75000.0) / 1e5; // centre band width
    let x0 = (w - cw) / 2.0;
    let x1 = w - x0;
    let ear = w / 8.0;
    let (top, bot) = (0.0, h);
    let mut b = Pb::new();
    let mut shade_p = Pb::new();
    if up {
        // centre band sits high; ends hang low.
        b.poly(&[(x0, top), (x1, top), (x1, bot - fold), (x0, bot - fold)]);
        let mut ends = Pb::new();
        ends.poly(&[(0.0, fold), (x0 + ear * 0.5, fold), (x0 + ear * 0.5, bot), (0.0, bot), (ear, (fold + bot) / 2.0)]);
        ends.poly(&[(w, fold), (x1 - ear * 0.5, fold), (x1 - ear * 0.5, bot), (w, bot), (w - ear, (fold + bot) / 2.0)]);
        shade_p.poly(&[(x0, bot - fold), (x0 + ear * 0.5, bot - fold), (x0 + ear * 0.5, bot)]);
        shade_p.poly(&[(x1, bot - fold), (x1 - ear * 0.5, bot - fold), (x1 - ear * 0.5, bot)]);
        let text = Rect::new(x0, top, x1, bot - fold);
        return Geometry {
            paths: vec![fill(ends.take()), shade(shade_p.take(), FillMode::DarkenLess), fill(b.take())],
            text_rect: text,
            handles: vec![],
            sites: mid_sites(w, h),
        };
    }
    b.poly(&[(x0, top + fold), (x1, top + fold), (x1, bot), (x0, bot)]);
    let mut ends = Pb::new();
    ends.poly(&[(0.0, top), (x0 + ear * 0.5, top), (x0 + ear * 0.5, bot - fold), (0.0, bot - fold), (ear, (bot - fold) / 2.0)]);
    ends.poly(&[(w, top), (x1 - ear * 0.5, top), (x1 - ear * 0.5, bot - fold), (w, bot - fold), (w - ear, (bot - fold) / 2.0)]);
    shade_p.poly(&[(x0, top + fold), (x0 + ear * 0.5, top + fold), (x0 + ear * 0.5, top)]);
    shade_p.poly(&[(x1, top + fold), (x1 - ear * 0.5, top + fold), (x1 - ear * 0.5, top)]);
    let text = Rect::new(x0, top + fold, x1, bot);
    Geometry {
        paths: vec![fill(ends.take()), shade(shade_p.take(), FillMode::DarkenLess), fill(b.take())],
        text_rect: text,
        handles: vec![],
        sites: mid_sites(w, h),
    }
}

pub(super) fn scroll(vertical: bool, w: f64, h: f64, a0: f64) -> Geometry {
    // presetShapeDefinitions: ch = ss·a/100000; the rolled ends are ch/2 round and their curls
    // ch/4. The paper's body runs between x = ch and x = r − ch (vertical): only the top-right
    // and bottom-left curls reach the box's edges. The horizontal scroll is the same drawing
    // with x and y swapped, built here in the transposed box and mapped back.
    let ss = w.min(h);
    let ch = ss * a0.clamp(0.0, 25000.0) / 1e5;
    let (ch2, ch4) = (ch / 2.0, ch / 4.0);
    let (bw, bh) = if vertical { (w, h) } else { (h, w) };
    let (x3, x6, x7) = (ch + ch2, bw - ch, bw - ch2);
    let (y3, y4) = (bh - ch, bh - ch2);
    // The paper's outline: left edge from the bottom roll up to the top roll, round the top
    // roll's ends, down the right edge, round the bottom roll's right end, along the bottom and
    // round the bottom-left curl.
    let mut body = Pb::new();
    body.m(ch, y3).l(ch, ch2).arc(ch2, ch2, 180.0, 90.0).l(x7, 0.0).arc(ch2, ch2, 270.0, 180.0).l(x6, ch);
    body.l(x6, y4).arc(ch2, ch2, 0.0, 90.0).l(ch2, bh).arc(ch2, ch2, 90.0, 180.0).z();
    // The inner curls, shaded darker: the top-right one curls in from the roll's underside, the
    // bottom-left one from its top.
    let mut curl = Pb::new();
    curl.m(x7, ch).arc(ch2, ch2, 90.0, 90.0).arc(ch4, ch4, 180.0, 180.0).arc(ch4, ch4, 270.0, 180.0).z();
    curl.m(ch2, y3).arc(ch2, ch2, 270.0, 90.0).arc(ch4, ch4, 0.0, 180.0).arc(ch4, ch4, 90.0, 180.0).z();
    // Lines only: the outline, the curls, and the top roll's lower edge with its rounded left end.
    let mut line = Pb::new();
    line.m(ch, y3).l(ch, ch2).arc(ch2, ch2, 180.0, 90.0).l(x7, 0.0).arc(ch2, ch2, 270.0, 180.0).l(x6, ch);
    line.l(x6, y4).arc(ch2, ch2, 0.0, 90.0).l(ch2, bh).arc(ch2, ch2, 90.0, 180.0).z();
    line.m(x7, ch).arc(ch2, ch2, 90.0, 90.0).arc(ch4, ch4, 180.0, 180.0).arc(ch4, ch4, 270.0, 180.0);
    line.m(x6, ch).l(x3, ch).arc(ch2, ch2, 90.0, 90.0);
    line.m(ch2, y3).arc(ch2, ch2, 270.0, 90.0).arc(ch4, ch4, 0.0, 180.0).arc(ch4, ch4, 90.0, 180.0);
    let mut paths = vec![
        SubPath { path: body.take(), fill: FillMode::Norm, stroke: false, even_odd: false },
        SubPath { path: curl.take(), fill: FillMode::DarkenLess, stroke: false, even_odd: false },
        stroke_only(line.take()),
    ];
    let r = ch2;
    if vertical {
        return Geometry { paths, text_rect: Rect::new(r, r * 2.0, w - r, h - r), handles: vec![], sites: mid_sites(w, h) };
    }
    let swap = kurbo::Affine::new([0.0, 1.0, 1.0, 0.0, 0.0, 0.0]);
    for p in &mut paths {
        p.path.apply_affine(swap);
    }
    Geometry { paths, text_rect: Rect::new(r * 2.0, r, w - r, h - r), handles: vec![], sites: mid_sites(w, h) }
}

pub(super) fn action_button(name: &str, w: f64, h: f64) -> Geometry {
    let body = corner_rect(w, h, [Corner::Square; 4]);
    let ss = w.min(h);
    let (cx, cy) = (w / 2.0, h / 2.0);
    // Every icon spans 3/4 of the shorter side, centred on the button.
    let d = ss * 3.0 / 8.0;
    let mut g = Pb::new();
    let icons = match name {
        "actionButtonBackPrevious" => {
            g.poly(&[(cx + d, cy - d), (cx + d, cy + d), (cx - d, cy)]);
            vec![shade(g.take(), FillMode::Darken)]
        }
        "actionButtonForwardNext" => {
            g.poly(&[(cx - d, cy - d), (cx - d, cy + d), (cx + d, cy)]);
            vec![shade(g.take(), FillMode::Darken)]
        }
        "actionButtonBeginning" => {
            // A bar at the left edge and a triangle pointing left, both the icon's full height.
            let (bar, tri) = (d * 0.25, d * 0.5);
            g.poly(&[(cx - d, cy - d), (cx - d + bar, cy - d), (cx - d + bar, cy + d), (cx - d, cy + d)]);
            g.poly(&[(cx + d, cy - d), (cx + d, cy + d), (cx - d + tri, cy)]);
            vec![shade(g.take(), FillMode::Darken)]
        }
        "actionButtonEnd" => {
            let (bar, tri) = (d * 0.25, d * 0.5);
            g.poly(&[(cx + d - bar, cy - d), (cx + d, cy - d), (cx + d, cy + d), (cx + d - bar, cy + d)]);
            g.poly(&[(cx - d, cy - d), (cx - d, cy + d), (cx + d - tri, cy)]);
            vec![shade(g.take(), FillMode::Darken)]
        }
        "actionButtonHome" => {
            // The roof is shaded darker than the walls below it.
            let mut walls = Pb::new();
            g.poly(&[(cx, cy - d), (cx + d, cy), (cx - d, cy)]);
            walls.poly(&[(cx + d * 0.7, cy), (cx + d * 0.7, cy + d), (cx - d * 0.7, cy + d), (cx - d * 0.7, cy)]);
            vec![shade(g.take(), FillMode::Darken), shade(walls.take(), FillMode::DarkenLess)]
        }
        "actionButtonHelp" => question_mark(cx, cy, ss),
        "actionButtonInformation" => {
            // A circle with an "i" inside it, the "i" shaded lighter than the circle.
            g.ellipse(cx, cy, d, d);
            let mut i = Pb::new();
            i.ellipse(cx, cy - d * 0.5, d * 0.1, d * 0.1);
            i.poly(&[(cx - d * 0.1, cy - d * 0.2), (cx + d * 0.1, cy - d * 0.2), (cx + d * 0.1, cy + d * 0.5), (cx - d * 0.1, cy + d * 0.5)]);
            vec![shade(g.take(), FillMode::Darken), shade(i.take(), FillMode::Lighten)]
        }
        "actionButtonReturn" => {
            // A U-turn arrow (ECMA-376 guides in eighths of the icon's side `t`): the arrowhead's tip
            // at the top right of centre, a shaft down the right, a rounded U at the bottom and a
            // shaft back up on the left.
            let t = d * 2.0;
            let (l, top) = (cx - d, cy - d);
            let (neck, low) = (top + t / 4.0, top + t * 5.0 / 8.0);
            let (r_in, r_out) = (t / 8.0, t * 3.0 / 8.0);
            g.m(cx + d, neck)
                .l(l + t * 3.0 / 4.0, top)
                .l(cx, neck)
                .l(l + t * 5.0 / 8.0, neck)
                .l(l + t * 5.0 / 8.0, low)
                .arc(r_in, r_in, 0.0, 90.0)
                .l(l + t * 3.0 / 8.0, top + t * 3.0 / 4.0)
                .arc(r_in, r_in, 90.0, 90.0)
                .l(l + t / 4.0, neck)
                .l(l, neck)
                .l(l, low)
                .arc(r_out, r_out, 180.0, -90.0)
                .l(cx, cy + d)
                .arc(r_out, r_out, 90.0, -90.0)
                .l(l + t * 7.0 / 8.0, neck)
                .z();
            vec![shade(g.take(), FillMode::Darken)]
        }
        "actionButtonMovie" => {
            // A film camera traced through the standard's guides, given in 1/21600 of the icon's side.
            let t = d * 2.0;
            let x = |k: f64| cx - d + t * k / 21600.0;
            let y = |k: f64| cy - d + t * k / 21600.0;
            let (x1, x2, x3, x4, x5, x6, x7, x8) = (x(1455.0), x(1905.0), x(2325.0), x(16155.0), x(17010.0), x(19335.0), x(19725.0), x(20595.0));
            let (y1, y2, y3, y4, y5, y6, y7, y8, y9) =
                (y(5280.0), y(5730.0), y(6630.0), y(7492.0), y(9067.0), y(9555.0), y(13342.0), y(14580.0), y(15592.0));
            let (l, r) = (cx - d, cx + d);
            g.poly(&[
                (l, y1),
                (l, y6),
                (x1, y6),
                (x2, y5),
                (x3, y5),
                (x3, y9),
                (x5, y9),
                (x5, y7),
                (x6, y7),
                (x8, y8),
                (r, y8),
                (r, y3),
                (x8, y3),
                (x7, y4),
                (x5, y4),
                (x5, y3),
                (x4, y2),
                (x2, y2),
                (x1, y1),
            ]);
            vec![shade(g.take(), FillMode::Darken)]
        }
        "actionButtonDocument" => {
            // A page with its top-right corner folded over.
            let (x0, x1) = (cx - d * 0.75, cx + d * 0.75);
            let (y0, y1) = (cy - d, cy + d);
            let fold = d * 0.375;
            g.poly(&[(x0, y0), (x1 - fold, y0), (x1, y0 + fold), (x1, y1), (x0, y1)]);
            let mut corner = Pb::new();
            corner.poly(&[(x1 - fold, y0), (x1, y0 + fold), (x1 - fold, y0 + fold)]);
            vec![shade(g.take(), FillMode::DarkenLess), shade(corner.take(), FillMode::Darken)]
        }
        "actionButtonSound" => {
            // A speaker and three straight sound lines fanning out to the icon's right edge.
            let t = d * 2.0;
            let (l, r, top) = (cx - d, cx + d, cy - d);
            let (y0, y1) = (top + t * 5.0 / 16.0, top + t * 11.0 / 16.0);
            g.poly(&[(l, y0), (l, y1), (l + t * 5.0 / 16.0, y1), (l + t * 5.0 / 8.0, cy + d), (l + t * 5.0 / 8.0, top), (l + t * 5.0 / 16.0, y0)]);
            let x0 = l + t * 3.0 / 4.0;
            let mut lines = Pb::new();
            lines.m(x0, y0).l(r, top + t / 8.0);
            lines.m(x0, cy).l(r, cy);
            lines.m(x0, y1).l(r, top + t * 7.0 / 8.0);
            // The lines have no area; they belong to the icon and are stroked with it.
            vec![shade(g.take(), FillMode::Darken), shade(lines.take(), FillMode::Darken)]
        }
        _ => vec![shade(g.take(), FillMode::Darken)],
    };
    action_icons(body, w, h, icons)
}

/// The button body followed by its shaded icon sub-paths.
fn action_icons(body: BezPath, w: f64, h: f64, icons: Vec<SubPath>) -> Geometry {
    let mut paths = vec![fill(body)];
    paths.extend(icons);
    Geometry { paths, text_rect: Rect::new(0.0, 0.0, w, h), handles: vec![], sites: mid_sites(w, h) }
}

/// A question mark 3/4 of `ss` tall and 0.44 `ss` wide centred on (`cx`, `cy`): a thick hook that
/// curls over the top and turns down into a short stem, and a separate round dot at the bottom.
fn question_mark(cx: f64, cy: f64, ss: f64) -> Vec<SubPath> {
    let half = ss * 3.0 / 8.0;
    let outer = ss * 0.22;
    let thick = ss * 0.1;
    let inner = outer - thick;
    let hook_y = cy - half + outer;
    let stem_bottom = cy + ss * 0.17;
    let dot_r = ss * 0.06;
    // Sweep from the left end of the hook, over the top, round the right side to the bottom.
    let (start, sweep) = (std::f64::consts::PI, std::f64::consts::PI * 1.5);
    const STEPS: u32 = 24;
    let at = |r: f64, i: u32| {
        let t = start + sweep * f64::from(i) / f64::from(STEPS);
        (cx + r * t.cos(), hook_y + r * t.sin())
    };
    let mut pts: Vec<(f64, f64)> = (0..=STEPS).map(|i| at(outer, i)).collect();
    pts.extend([(cx, stem_bottom), (cx - thick, stem_bottom), (cx - thick, hook_y + inner)]);
    pts.extend((0..=STEPS).rev().map(|i| at(inner, i)));
    let mut hook = Pb::new();
    hook.poly(&pts);
    let mut dot = Pb::new();
    dot.ellipse(cx - thick / 2.0, cy + half - dot_r, dot_r, dot_r);
    vec![shade(hook.take(), FillMode::Darken), shade(dot.take(), FillMode::Darken)]
}
