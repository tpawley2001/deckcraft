//! Text rectangles from ECMA-376 Part 1 Annex D (presetShapeDefinitions): each preset's
//! `<a:rect l t r b>` evaluated with the guide formulas (§20.1.9.11) that feed it. PowerPoint lays a
//! shape's text out in exactly this rectangle, before the bodyPr insets. Only the guides the
//! rectangle depends on are written out; the outlines are built elsewhere.
//!
//! Adjust values are raw spec numbers (50000 = 50 %, angles in 1/60 000 degree), pinned the way the
//! preset's own `pin` guides pin them.

use super::Rect;

/// Angle units per degree (`ST_Angle`).
const DEG: f64 = 60_000.0;
const CD4: f64 = 5_400_000.0;
const CD2: f64 = 10_800_000.0;
const C3D4: f64 = 16_200_000.0;
const C360: f64 = 21_600_000.0;

/// `pin lo v hi`.
fn pin(lo: f64, v: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// `*/ a b c`, with a zero divisor giving 0 instead of a non-finite value.
fn md(a: f64, b: f64, c: f64) -> f64 {
    if c == 0.0 { 0.0 } else { a * b / c }
}

/// `?: x y z`.
fn ifp(x: f64, y: f64, z: f64) -> f64 {
    if x > 0.0 { y } else { z }
}

/// `cos r a`.
fn cos(r: f64, a: f64) -> f64 {
    r * (a / DEG).to_radians().cos()
}

/// `sin r a`.
fn sin(r: f64, a: f64) -> f64 {
    r * (a / DEG).to_radians().sin()
}

/// `at2 x y`, in 1/60 000 degree.
fn at2(x: f64, y: f64) -> f64 {
    y.atan2(x).to_degrees() * DEG
}

/// The `wt`/`ht`/`cat2`/`sat2` guide quartet: the offset from the centre of the point at angle `a`
/// on the ellipse with radii `wr`, `hr`.
fn ell(wr: f64, hr: f64, a: f64) -> (f64, f64) {
    let (wt, ht) = (sin(wr, a), cos(hr, a));
    let t = wt.atan2(ht);
    (wr * t.cos(), hr * t.sin())
}

/// The `bA`/`n`/`dx`/`dy` guides of the gears: the offset of the point at angle `a` on the ellipse
/// with radii `rw`, `rh`.
fn gear_pt(rw: f64, rh: f64, a: f64) -> (f64, f64) {
    let b = at2(cos(rw, a), sin(rh, a));
    let m = cos(rh, b).hypot(sin(rw, b));
    let n = md(rw, rh, m);
    (cos(n, b), sin(n, b))
}

/// The `il`/`it`/`ir`/`ib` guides of arc and blockArc: a side of the box when the sweep from `st`
/// crosses it, else the extreme of the end points `xs`/`ys`.
fn arc_rect(st: f64, sw: f64, xs: &[f64], ys: &[f64], w: f64, h: f64) -> Rect {
    let crosses = |to: f64, wrap: f64| {
        let d = to - st;
        sw - ifp(d, d, wrap - st) > 0.0
    };
    let max = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let ir = if sw - (C360 - st) > 0.0 { w } else { max(xs) };
    let ib = if crosses(CD4, 27_000_000.0) { h } else { max(ys) };
    let il = if crosses(CD2, 32_400_000.0) { 0.0 } else { min(xs) };
    let it = if crosses(C3D4, 37_800_000.0) { 0.0 } else { min(ys) };
    Rect::new(il, it, ir, ib)
}

/// The sweep guides `sw11`/`sw12`/`swAng`: from `st` to `en`, positive.
fn sweep(st: f64, en: f64) -> f64 {
    let d = en - st;
    ifp(d, d, d + C360)
}

/// The spec text rectangle of preset `name` at `w`×`h`, `a(i)` giving adjust value `i` (the
/// caller's or the preset default). `None` for presets this table does not cover, or a degenerate box.
pub(super) fn spec_text_rect(name: &str, w: f64, h: f64, a: &dyn Fn(usize) -> f64) -> Option<Rect> {
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    let ss = w.min(h);
    let (hc, vc, wd2, hd2) = (w / 2.0, h / 2.0, w / 2.0, h / 2.0);
    let r = |l: f64, t: f64, r: f64, b: f64| Some(Rect::new(l, t, r, b));
    let centred = |dx: f64, dy: f64| Some(Rect::new(hc - dx, vc - dy, hc + dx, vc + dy));
    let rect = match name {
        "arc" => {
            let st = pin(0.0, a(0), 21_599_999.0);
            let en = pin(0.0, a(1), 21_599_999.0);
            let (dx1, dy1) = ell(wd2, hd2, st);
            let (dx2, dy2) = ell(wd2, hd2, en);
            Some(arc_rect(st, sweep(st, en), &[hc + dx1, hc + dx2], &[vc + dy1, vc + dy2], w, h))
        }
        "blockArc" => {
            let st = pin(0.0, a(0), 21_599_999.0);
            let ist = pin(0.0, a(1), 21_599_999.0);
            let dr = ss * pin(0.0, a(2), 50_000.0) / 100_000.0;
            let (iwd2, ihd2) = (wd2 - dr, hd2 - dr);
            let (dx1, dy1) = ell(wd2, hd2, st);
            let (dx3, dy3) = ell(wd2, hd2, ist);
            let (dx2, dy2) = ell(iwd2, ihd2, ist);
            let (dx4, dy4) = ell(iwd2, ihd2, st);
            let xs = [hc + dx1, hc + dx2, hc + dx3, hc + dx4];
            let ys = [vc + dy1, vc + dy2, vc + dy3, vc + dy4];
            Some(arc_rect(st, sweep(st, ist), &xs, &ys, w, h))
        }
        "bentUpArrow" => {
            let a1 = pin(0.0, a(0), 50_000.0);
            let a2 = pin(0.0, a(1), 50_000.0);
            let x3 = w - ss * a2 / 100_000.0;
            let x4 = x3 + ss * a1 / 200_000.0;
            r(0.0, h - ss * a1 / 100_000.0, x4, h)
        }
        "bracePair" => {
            let x1 = ss * pin(0.0, a(0), 25_000.0) / 100_000.0;
            let it = x1 * 29_289.0 / 100_000.0;
            let il = x1 + it;
            r(il, il, w - il, h - it)
        }
        "circularArrow" | "leftCircularArrow" | "leftRightCircularArrow" => {
            let a5 = pin(0.0, a(4), 25_000.0);
            let a1 = pin(0.0, a(0), a5 * 2.0);
            let (th, thh) = (ss * a1 / 100_000.0, ss * a5 / 100_000.0);
            let rw1 = wd2 + th / 2.0 - thh;
            let rh1 = hd2 + th / 2.0 - thh;
            centred(cos(rw1, 2_700_000.0), sin(rh1, 2_700_000.0))
        }
        "corner" => {
            let a1 = pin(0.0, a(0), md(100_000.0, h, ss));
            let a2 = pin(0.0, a(1), md(100_000.0, w, ss));
            let x1 = ss * a2 / 100_000.0;
            let y1 = h - ss * a1 / 100_000.0;
            let d = w - h;
            r(0.0, ifp(d, y1, 0.0), ifp(d, w, x1), h)
        }
        "decagon" => {
            let shd2 = hd2 * 105_146.0 / 100_000.0;
            centred(cos(wd2, 2_160_000.0), sin(shd2, 2_160_000.0))
        }
        "diagStripe" => {
            let a = pin(0.0, a(0), 100_000.0);
            r(0.0, 0.0, (w * a / 100_000.0 + w) / 2.0, (h * a / 100_000.0 + h) / 2.0)
        }
        "dodecagon" => r(w * 2894.0 / 21600.0, h * 2894.0 / 21600.0, w * 18706.0 / 21600.0, h * 18706.0 / 21600.0),
        "flowChartDelay" => {
            let idy = sin(hd2, 2_700_000.0);
            r(0.0, vc - idy, hc + cos(wd2, 2_700_000.0), vc + idy)
        }
        "flowChartInputOutput" | "flowChartPreparation" => r(w / 5.0, 0.0, w * 4.0 / 5.0, h),
        "flowChartMultidocument" => r(0.0, h * 3675.0 / 21600.0, w * 18595.0 / 21600.0, h * 20782.0 / 21600.0),
        "flowChartOfflineStorage" => r(w / 4.0, 0.0, w * 3.0 / 4.0, vc),
        "flowChartTerminator" => r(w * 1018.0 / 21600.0, h * 3163.0 / 21600.0, w * 20582.0 / 21600.0, h * 18437.0 / 21600.0),
        "funnel" => r(0.0, 0.0, w, h),
        "gear6" | "gear9" => {
            let (max1, max2, base) = if name == "gear6" { (20_000.0, 5_358.0, 19_800_000.0) } else { (20_000.0, 2_679.0, 18_600_000.0) };
            let th = ss * pin(0.0, a(0), max1) / 100_000.0;
            let lfd = ss * pin(0.0, a(1), max2) / 100_000.0;
            let l3 = th / 2.0 + lfd / 2.0;
            let (rh, rw) = (hd2 - th, wd2 - th);
            let maxr = ifp(rw - rh, rh, rw);
            let ha = at2(maxr, l3);
            let (dxa1, dya1) = gear_pt(rw, rh, base - ha);
            let (dxd1, dyd1) = gear_pt(rw, rh, base + ha);
            if name == "gear6" {
                let (xa1, ya1) = (hc + dxa1, vc + dya1);
                r(w - xa1, ya1, xa1, h - ya1)
            } else {
                let (_, dyd3) = gear_pt(rw, rh, 1_800_000.0 + ha);
                let xd1 = hc + dxd1;
                r(w - xd1, vc + dyd1, xd1, vc + dyd3)
            }
        }
        "heart" => r(w / 6.0, h / 4.0, w * 5.0 / 6.0, h * 2.0 / 3.0),
        "heptagon" => {
            let swd2 = wd2 * 102_572.0 / 100_000.0;
            let shd2 = hd2 * 105_210.0 / 100_000.0;
            let svc = vc * 105_210.0 / 100_000.0;
            let dx2 = swd2 * 78_183.0 / 100_000.0;
            let y1 = svc - shd2 * 62_349.0 / 100_000.0;
            r(hc - dx2, y1, hc + dx2, h - y1)
        }
        "hexagon" => {
            let max = md(50_000.0, w, ss);
            let a = pin(0.0, a(0), max);
            let q1 = -max / 2.0;
            let q2 = a + q1;
            let (q3, q4, q5) = (ifp(q2, 4.0, 2.0), ifp(q2, 3.0, 2.0), ifp(q2, q1, 0.0));
            let q6 = md(a + q5, 1.0, q1);
            let q8 = q3 - q6 * q4;
            let (il, it) = (w * q8 / 24.0, h * q8 / 24.0);
            r(il, it, w - il, h - it)
        }
        "horizontalScroll" | "verticalScroll" => {
            let ch = ss * pin(0.0, a(0), 25_000.0) / 100_000.0;
            if name == "horizontalScroll" { r(ch, ch, w - ch / 2.0, h - ch) } else { r(ch, ch, w - ch, h - ch / 2.0) }
        }
        "leftBrace" | "rightBrace" => {
            let a2 = pin(0.0, a(1), 100_000.0);
            let q3 = (100_000.0 - a2).min(a2) / 2.0;
            let y1 = ss * pin(0.0, a(0), md(q3, h, ss)) / 100_000.0;
            let dx1 = cos(wd2, 2_700_000.0);
            let dy1 = sin(y1, 2_700_000.0);
            if name == "leftBrace" { r(w - dx1, y1 - dy1, w, h + dy1 - y1) } else { r(0.0, y1 - dy1, dx1, h + dy1 - y1) }
        }
        "leftBracket" | "rightBracket" => {
            let y1 = ss * pin(0.0, a(0), md(50_000.0, h, ss)) / 100_000.0;
            let dx1 = cos(w, 2_700_000.0);
            let dy1 = sin(y1, 2_700_000.0);
            if name == "leftBracket" { r(w - dx1, y1 - dy1, w, h + dy1 - y1) } else { r(0.0, y1 - dy1, dx1, h + dy1 - y1) }
        }
        "leftRightArrow" => {
            let a1 = pin(0.0, a(0), 100_000.0);
            let x2 = ss * pin(0.0, a(1), md(50_000.0, w, ss)) / 100_000.0;
            let dy = h * a1 / 200_000.0;
            let y1 = vc - dy;
            let dx1 = md(y1, x2, hd2);
            r(x2 - dx1, y1, w - x2 + dx1, vc + dy)
        }
        "leftRightRibbon" => {
            let a3 = pin(0.0, a(2), 33_333.0);
            let a1 = pin(0.0, a(0), 100_000.0 - a3);
            let w1 = wd2 - w / 32.0;
            let x1 = ss * pin(0.0, a(1), md(100_000.0, w1, ss)) / 100_000.0;
            let dy1 = h * a1 / 200_000.0;
            let dy2 = h * a3 / -200_000.0;
            r(x1, vc + dy2 - dy1, w - x1, vc + dy1 - dy2)
        }
        "leftRightUpArrow" | "quadArrow" | "leftUpArrow" => {
            let a2 = pin(0.0, a(1), 50_000.0);
            let max1 = a2 * 2.0;
            let a1 = pin(0.0, a(0), max1);
            let max3 = if name == "leftUpArrow" { 100_000.0 - max1 } else { (100_000.0 - max1) / 2.0 };
            let x1 = ss * pin(0.0, a(2), max3) / 100_000.0;
            let dx2 = ss * a2 / 100_000.0;
            let dx3 = ss * a1 / 200_000.0;
            let il = md(dx3, x1, dx2);
            match name {
                "quadArrow" => r(il, vc - dx3, w - il, vc + dx3),
                "leftRightUpArrow" => r(il, h - dx2 - dx3, w - il, h - dx2 + dx3),
                _ => r(il, h - dx2 - dx3, w - dx2, h - dx2 + dx3),
            }
        }
        "lightningBolt" => r(w * 8757.0 / 21600.0, h * 7437.0 / 21600.0, w * 13917.0 / 21600.0, h * 14277.0 / 21600.0),
        "nonIsoscelesTrapezoid" => {
            let max = md(50_000.0, w, ss);
            let a1 = pin(0.0, a(0), max);
            let a2 = pin(0.0, a(1), max);
            r(md(w / 3.0, a1, max), md(h / 3.0, a1.max(a2), max), w - md(w / 3.0, a2, max), h)
        }
        "trapezoid" => {
            let max = md(50_000.0, w, ss);
            let a = pin(0.0, a(0), max);
            let il = md(w / 3.0, a, max);
            r(il, md(h / 3.0, a, max), w - il, h)
        }
        "notchedRightArrow" | "stripedRightArrow" => {
            let striped = name == "stripedRightArrow";
            let a1 = pin(0.0, a(0), 100_000.0);
            let dx2 = ss * pin(0.0, a(1), md(if striped { 84_375.0 } else { 100_000.0 }, w, ss)) / 100_000.0;
            let dy1 = h * a1 / 200_000.0;
            let x1 = md(dy1, dx2, hd2);
            let l = if striped { ss * 5.0 / 32.0 } else { x1 };
            r(l, vc - dy1, w - x1, vc + dy1)
        }
        "parallelogram" => {
            let max = md(100_000.0, w, ss);
            let a = pin(0.0, a(0), max);
            let q2 = (1.0 + md(5.0, a, max)) / 12.0;
            let (il, it) = (q2 * w, q2 * h);
            r(il, it, w - il, h - it)
        }
        "plaque" => {
            let il = ss * pin(0.0, a(0), 50_000.0) / 100_000.0 * 70_711.0 / 100_000.0;
            r(il, il, w - il, h - il)
        }
        "plus" => {
            let x1 = ss * pin(0.0, a(0), 50_000.0) / 100_000.0;
            if w - h > 0.0 { r(0.0, x1, w, h - x1) } else { r(x1, 0.0, w - x1, h) }
        }
        "round1Rect" => r(0.0, 0.0, w - ss * pin(0.0, a(0), 50_000.0) / 100_000.0 * 29_289.0 / 100_000.0, h),
        "round2SameRect" | "snip2SameRect" => {
            let tx1 = ss * pin(0.0, a(0), 50_000.0) / 100_000.0;
            let bx1 = ss * pin(0.0, a(1), 50_000.0) / 100_000.0;
            let d = tx1 - bx1;
            if name == "round2SameRect" {
                let (tdx, bdx) = (tx1 * 29_289.0 / 100_000.0, bx1 * 29_289.0 / 100_000.0);
                let il = ifp(d, tdx, bdx);
                r(il, tdx, w - il, h - bdx)
            } else {
                let il = ifp(d, tx1, bx1) / 2.0;
                r(il, tx1 / 2.0, w - il, (h - bx1 + h) / 2.0)
            }
        }
        "snipRoundRect" => {
            let x1 = ss * pin(0.0, a(0), 50_000.0) / 100_000.0;
            let x2 = w - ss * pin(0.0, a(1), 50_000.0) / 100_000.0;
            let il = x1 * 29_289.0 / 100_000.0;
            r(il, il, (x2 + w) / 2.0, h)
        }
        "upDownArrow" => {
            let a1 = pin(0.0, a(0), 100_000.0);
            let y2 = ss * pin(0.0, a(1), md(50_000.0, h, ss)) / 100_000.0;
            let dx1 = w * a1 / 200_000.0;
            let x1 = hc - dx1;
            let dy1 = md(x1, y2, wd2);
            r(x1, y2 - dy1, hc + dx1, h - y2 + dy1)
        }
        "star6" | "star7" | "star8" | "star10" | "star12" | "star16" | "star24" | "star32" => {
            let a = pin(0.0, a(0), 50_000.0);
            match name {
                "star6" => {
                    let iwd2 = wd2 * 115_470.0 / 100_000.0 * a / 50_000.0;
                    centred(iwd2, sin(hd2 * a / 50_000.0, 3_600_000.0))
                }
                "star7" => {
                    let swd2 = wd2 * 102_572.0 / 100_000.0;
                    let shd2 = hd2 * 105_210.0 / 100_000.0;
                    let svc = vc * 105_210.0 / 100_000.0;
                    let (iwd2, ihd2) = (swd2 * a / 50_000.0, shd2 * a / 50_000.0);
                    let sdx2 = iwd2 * 78_183.0 / 100_000.0;
                    r(hc - sdx2, svc - ihd2 * 90_097.0 / 100_000.0, hc + sdx2, svc + ihd2 * 62_349.0 / 100_000.0)
                }
                "star8" => centred(wd2 * a / 50_000.0 * 92_388.0 / 100_000.0, hd2 * a / 50_000.0 * 92_388.0 / 100_000.0),
                "star10" => {
                    let iwd2 = wd2 * 105_146.0 / 100_000.0 * a / 50_000.0;
                    centred(iwd2 * 80_902.0 / 100_000.0, hd2 * a / 50_000.0 * 58_779.0 / 100_000.0)
                }
                _ => centred(cos(wd2 * a / 50_000.0, 2_700_000.0), sin(hd2 * a / 50_000.0, 2_700_000.0)),
            }
        }
        _ => None,
    }?;
    [rect.x0, rect.y0, rect.x1, rect.y1].iter().all(|v| v.is_finite()).then_some(rect)
}

#[cfg(test)]
mod tests {
    use super::spec_text_rect;

    #[test]
    fn degenerate_boxes_and_odd_adjust_values_stay_finite() {
        let names = ["arc", "blockArc", "corner", "hexagon", "gear6", "gear9", "leftUpArrow", "quadArrow", "upDownArrow", "star7", "circularArrow"];
        for name in names {
            assert!(spec_text_rect(name, 0.0, 72.0, &|_| 25_000.0).is_none(), "{name}");
            for v in [0.0, -1e9, 1e12, f64::MAX] {
                if let Some(r) = spec_text_rect(name, 72.0, 1.0, &|_| v) {
                    assert!([r.x0, r.y0, r.x1, r.y1].iter().all(|c| c.is_finite()), "{name} {v}");
                }
            }
        }
        assert!(spec_text_rect("rect", 72.0, 72.0, &|_| 0.0).is_none());
    }
}
