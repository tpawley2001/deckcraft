//! Shape geometry: OfficeArt shape types (`MSOSPT`, [MS-ODRAW] §2.4.24) as DrawingML preset
//! names, and freeform paths from the vertices and segment properties (§2.3.6).

use deckcraft_geom::preset::FillMode;
use deckcraft_model::{CustomPath, Geom};

use crate::draw::{Props, prop};

/// The preset for a shape type, `None` for a freeform (`msosptNotPrimitive`) or a type with no
/// preset counterpart.
pub fn preset_name(shape_type: u16) -> Option<&'static str> {
    Some(match shape_type {
        1 | 75 | 202 | 201 => "rect",
        2 => "roundRect",
        3 => "ellipse",
        4 => "diamond",
        5 => "triangle",
        6 => "rtTriangle",
        7 => "parallelogram",
        8 => "trapezoid",
        9 => "hexagon",
        10 => "octagon",
        11 => "plus",
        12 => "star5",
        13 | 14 => "rightArrow",
        15 => "homePlate",
        16 => "cube",
        17 => "wedgeRoundRectCallout",
        18 => "star16",
        19 => "arc",
        20 => "line",
        21 => "plaque",
        22 => "can",
        23 => "donut",
        32 => "straightConnector1",
        33 => "bentConnector2",
        34 => "bentConnector3",
        35 => "bentConnector4",
        36 => "bentConnector5",
        37 => "curvedConnector2",
        38 => "curvedConnector3",
        39 => "curvedConnector4",
        40 => "curvedConnector5",
        41 | 178 => "callout1",
        42 => "callout2",
        43 => "callout3",
        44 | 179 => "accentCallout1",
        45 => "accentCallout2",
        46 => "accentCallout3",
        47 | 180 => "borderCallout1",
        48 => "borderCallout2",
        49 => "borderCallout3",
        50 | 181 => "accentBorderCallout1",
        51 => "accentBorderCallout2",
        52 => "accentBorderCallout3",
        53 => "ribbon",
        54 => "ribbon2",
        55 => "chevron",
        56 => "pentagon",
        57 => "noSmoking",
        58 => "star8",
        59 => "star16",
        60 => "star32",
        61 => "wedgeRectCallout",
        62 => "wedgeRoundRectCallout",
        63 => "wedgeEllipseCallout",
        64 => "wave",
        65 => "foldedCorner",
        66 => "leftArrow",
        67 => "downArrow",
        68 => "upArrow",
        69 => "leftRightArrow",
        70 => "upDownArrow",
        71 => "irregularSeal1",
        72 => "irregularSeal2",
        73 => "lightningBolt",
        74 => "heart",
        76 => "quadArrow",
        77 => "leftArrowCallout",
        78 => "rightArrowCallout",
        79 => "upArrowCallout",
        80 => "downArrowCallout",
        81 => "leftRightArrowCallout",
        82 => "upDownArrowCallout",
        83 => "quadArrowCallout",
        84 => "bevel",
        85 => "leftBracket",
        86 => "rightBracket",
        87 => "leftBrace",
        88 => "rightBrace",
        89 => "leftUpArrow",
        90 => "bentUpArrow",
        91 => "bentArrow",
        92 => "star24",
        93 => "stripedRightArrow",
        94 => "notchedRightArrow",
        95 => "blockArc",
        96 => "smileyFace",
        97 => "verticalScroll",
        98 => "horizontalScroll",
        99 => "circularArrow",
        100 => "cloud",
        101 => "uturnArrow",
        102 => "curvedRightArrow",
        103 => "curvedLeftArrow",
        104 => "curvedUpArrow",
        105 => "curvedDownArrow",
        106 => "cloudCallout",
        107 => "ellipseRibbon",
        108 => "ellipseRibbon2",
        109 => "flowChartProcess",
        110 => "flowChartDecision",
        111 => "flowChartInputOutput",
        112 => "flowChartPredefinedProcess",
        113 => "flowChartInternalStorage",
        114 => "flowChartDocument",
        115 => "flowChartMultidocument",
        116 => "flowChartTerminator",
        117 => "flowChartPreparation",
        118 => "flowChartManualInput",
        119 => "flowChartManualOperation",
        120 => "flowChartConnector",
        121 => "flowChartPunchedCard",
        122 => "flowChartPunchedTape",
        123 => "flowChartSummingJunction",
        124 => "flowChartOr",
        125 => "flowChartCollate",
        126 => "flowChartSort",
        127 => "flowChartExtract",
        128 => "flowChartMerge",
        129 => "flowChartOfflineStorage",
        130 => "flowChartOnlineStorage",
        131 => "flowChartMagneticTape",
        132 => "flowChartMagneticDisk",
        133 => "flowChartMagneticDrum",
        134 => "flowChartDisplay",
        135 => "flowChartDelay",
        176 => "flowChartAlternateProcess",
        177 => "flowChartOffpageConnector",
        182 => "leftRightUpArrow",
        183 => "sun",
        184 => "moon",
        185 => "bracketPair",
        186 => "bracePair",
        187 => "star4",
        188 => "doubleWave",
        189 => "actionButtonBlank",
        190 => "actionButtonHome",
        191 => "actionButtonHelp",
        192 => "actionButtonInformation",
        193 => "actionButtonForwardNext",
        194 => "actionButtonBackPrevious",
        195 => "actionButtonEnd",
        196 => "actionButtonBeginning",
        197 => "actionButtonReturn",
        198 => "actionButtonDocument",
        199 => "actionButtonSound",
        200 => "actionButtonMovie",
        // WordArt text shapes (24–31, 136–175) draw their text as plain text in a rectangle.
        24..=31 | 136..=175 => "rect",
        _ => return None,
    })
}

/// Whether a shape type is a connector.
pub fn is_connector(shape_type: u16) -> bool {
    (32..=40).contains(&shape_type)
}

/// The geometry of a shape of size `w` x `h` (any unit, only the ratio matters): its
/// stored freeform path when it has one (except for arcs), else its preset with its OfficeArt
/// adjust values mapped to DrawingML's, else a rectangle.
pub fn geometry_in(shape_type: u16, props: &Props, w: f64, h: f64) -> Geom {
    // A legacy arc's anchor is the box of its own arc (and centre), not the whole ellipse.
    if shape_type == 19 {
        let (start, end) = (props.get(prop::ADJUST_VALUE), props.get(prop::ADJUST2_VALUE));
        if start.is_none() && end.is_none() {
            return legacy_arc(w, h);
        }
        // 16.16 fixed-point degrees; absent angles take the defaults (270 and 0).
        let deg = |v: Option<u32>, default: f64| v.map_or(default, |v| f64::from(v as i32) / 65536.0);
        return legacy_arc_angles(deg(start, 270.0), deg(end, 0.0), w, h);
    }
    // A legacy circular arrow with its own angles or thickness draws as the ring segment and head
    // they describe, which DrawingML's `circularArrow` adjust values do not express.
    if shape_type == 99
        && let Some(geom) = legacy_circular_arrow(props, w, h)
    {
        return geom;
    }
    // Stored geometry (vertices and segments) is what PowerPoint draws, whatever the shape type;
    // legacy arcs keep their own handling.
    if shape_type != 19
        && let Some(paths) = custom_path(props, w, h)
    {
        return Geom::custom(paths);
    }
    if shape_type == 8 {
        return legacy_trapezoid(props, w, h);
    }
    if let Some(name) = preset_name(shape_type).filter(|n| deckcraft_geom::preset::build(n, 100.0, 100.0, &[]).is_some()) {
        return Geom::Preset { name: name.into(), adj: adjust(shape_type, props, w, h) };
    }
    custom_path(props, w, h).map(Geom::custom).unwrap_or_default()
}

/// A legacy trapezoid (`msosptTrapezoid`) is wide at the top, with its adjustment measuring the
/// inset of each bottom corner in 21600ths of the shape width.
fn legacy_trapezoid(props: &Props, w: f64, h: f64) -> Geom {
    let (w, h) = if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 { (w, h) } else { (1.0, 1.0) };
    let adjust = props.get(prop::ADJUST_VALUE).map_or(5400.0, |v| f64::from(v as i32));
    let d = (adjust / 21600.0 * w).clamp(0.0, w / 2.0);
    Geom::custom(vec![CustomPath { w, h, d: format!("M 0 0 L {w} 0 L {} {h} L {d} {h} Z", w - d), fill: FillMode::Norm, stroke: true }])
}

/// The circle-to-cubic constant: a quarter circle's control points sit this fraction of the radius
/// from its ends.
const KAPPA: f64 = 0.552_284_749_8;

/// A legacy arc (`msosptArc`, [MS-ODRAW] 2.4.24) with the default angles: the anchor is the quarter
/// of the ellipse itself, running from its top-left corner to its bottom-right corner on an ellipse
/// centred at its bottom-left corner with radii (w, h), as PowerPoint draws it. Two sub-paths, like
/// DrawingML's `arc` preset: the pie wedge (fill only) and the open arc (stroke only).
fn legacy_arc(w: f64, h: f64) -> Geom {
    let (w, h) = if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 { (w, h) } else { (1.0, 1.0) };
    let (kx, ky) = (KAPPA * w, h - KAPPA * h);
    let arc = format!("C {kx} 0 {w} {ky} {w} {h}");
    Geom::custom(vec![
        CustomPath { w, h, d: format!("M 0 {h} L 0 0 {arc} Z"), fill: FillMode::Norm, stroke: false },
        CustomPath { w, h, d: format!("M 0 0 {arc}"), fill: FillMode::None, stroke: true },
    ])
}

/// A legacy arc with its own start and end angles (degrees on screen axes, y down, 0 = +x), running
/// clockwise from `start` to `end` on a circle; the anchor is the bounding box of the arc and its
/// centre, scaled to `w` x `h` in each axis separately. Same two sub-paths as [`legacy_arc`].
fn legacy_arc_angles(start: f64, end: f64, w: f64, h: f64) -> Geom {
    let (w, h) = if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 { (w, h) } else { (1.0, 1.0) };
    let norm = |a: f64| if a.is_finite() { a.rem_euclid(360.0) } else { 0.0 };
    let a0 = norm(start);
    let sweep = match norm(norm(end) - a0) {
        s if s <= 1e-9 => 360.0,
        s => s,
    };
    // A point on the unit circle, with values within rounding of 0 or 1 snapped exactly.
    let snap = |v: f64| {
        let r = v.round();
        if (v - r).abs() < 1e-12 { r + 0.0 } else { v }
    };
    let on = |deg: f64| {
        let t = deg.to_radians();
        (snap(t.cos()), snap(t.sin()))
    };
    // The box: centre, both ends and every axis crossing inside the sweep.
    let (mut x0, mut y0, mut x1, mut y1) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut grow = |(x, y): (f64, f64)| {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    };
    grow(on(a0));
    grow(on(a0 + sweep));
    let mut q = (a0 / 90.0).floor() * 90.0 + 90.0;
    while q < a0 + sweep {
        grow(on(q));
        q += 90.0;
    }
    let sx = if x1 - x0 > 1e-9 { w / (x1 - x0) } else { 1.0 };
    let sy = if y1 - y0 > 1e-9 { h / (y1 - y0) } else { 1.0 };
    let map = |(x, y): (f64, f64)| ((x - x0) * sx, (y - y0) * sy);
    // Cubic segments of at most 90 degrees each.
    let n = (sweep / 90.0 - 1e-9).ceil().clamp(1.0, 4.0);
    let step = sweep / n;
    let k = 4.0 / 3.0 * (step.to_radians() / 4.0).tan();
    let (sx0, sy0) = map(on(a0));
    let mut arc = String::new();
    let mut a = a0;
    for _ in 0..n as u32 {
        let b = a + step;
        let (p0, p3) = (on(a), on(b));
        let (ta, tb) = (a.to_radians(), b.to_radians());
        let c1 = map((p0.0 - k * ta.sin(), p0.1 + k * ta.cos()));
        let c2 = map((p3.0 + k * tb.sin(), p3.1 - k * tb.cos()));
        let e = map(p3);
        arc.push_str(&format!(" C {} {} {} {} {} {}", c1.0, c1.1, c2.0, c2.1, e.0, e.1));
        a = b;
    }
    let (cx, cy) = map((0.0, 0.0));
    Geom::custom(vec![
        CustomPath { w, h, d: format!("M {cx} {cy} L {sx0} {sy0}{arc} Z"), fill: FillMode::Norm, stroke: false },
        CustomPath { w, h, d: format!("M {sx0} {sy0}{arc}"), fill: FillMode::None, stroke: true },
    ])
}

/// A legacy circular arrow (`msosptCircularArrow`, [MS-ODRAW] 2.4.24) with any of its adjust
/// values set, as PowerPoint draws it; `None` when none is set (the preset mapping applies).
///
/// The body is the ring segment between the radius R (half the box) and R - t, where
/// t = R * adjust3Value / 21600 (default 5400), running clockwise on screen from the tail angle
/// (adjustValue, 16.16 fixed degrees, default -180) to the head-base angle (adjust2Value, default
/// 0). The head is a triangle whose base lies on the head-base angle, spanning the mid radius
/// R - t/2 plus and minus 1.25 t, with its tip 1.25 t past the base's middle along the clockwise
/// tangent. A non-square box scales x and y separately. One closed path, filled and stroked.
fn legacy_circular_arrow(props: &Props, w: f64, h: f64) -> Option<Geom> {
    let (a1, a2, a3) = (props.get(prop::ADJUST_VALUE), props.get(prop::ADJUST2_VALUE), props.get(prop::ADJUST3_VALUE));
    if a1.is_none() && a2.is_none() && a3.is_none() {
        return None;
    }
    let (w, h) = if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 { (w, h) } else { (1.0, 1.0) };
    let fixed_deg = |v: Option<u32>, default: f64| v.map_or(default, |v| f64::from(v as i32) / 65536.0);
    let tail = fixed_deg(a1, -180.0).to_radians();
    let head = fixed_deg(a2, 0.0).to_radians();
    // Thickness as a fraction of the radius.
    let t = a3.map_or(5400.0, |v| f64::from(v as i32)).clamp(0.0, SPACE) / SPACE;
    let sweep = (head - tail).rem_euclid(std::f64::consts::TAU);
    let (rx, ry) = (w / 2.0, h / 2.0);
    // A point at radius `r` (in radii) and screen angle `a`, in box coordinates.
    let at = |r: f64, a: f64| (rx + rx * r * a.cos(), ry + ry * r * a.sin());
    let pt = |(x, y): (f64, f64)| format!("{x} {y}");
    let (outer, inner, mid, half) = (1.0, 1.0 - t, 1.0 - t / 2.0, 1.25 * t);
    let mut d = format!("M {} L {}", pt(at(inner, tail)), pt(at(outer, tail)));
    ellipse_arc(&mut d, outer, tail, sweep, rx, ry);
    // Tip: from the base's middle, `half` along the clockwise tangent (-sin, cos).
    let (mx, my) = (mid * head.cos() - half * head.sin(), mid * head.sin() + half * head.cos());
    let tip = (rx + rx * mx, ry + ry * my);
    d.push_str(&format!(" L {} L {} L {} L {}", pt(at(mid + half, head)), pt(tip), pt(at(mid - half, head)), pt(at(inner, head))));
    ellipse_arc(&mut d, inner, head, -sweep, rx, ry);
    d.push_str(" Z");
    Some(Geom::custom(vec![CustomPath { w, h, d, fill: FillMode::Norm, stroke: true }]))
}

/// Appends cubic segments for the arc of radius `r` (in radii `rx`, `ry` of a box centred at
/// (rx, ry)) from screen angle `start` through `sweep` radians, at most a quarter turn each.
fn ellipse_arc(d: &mut String, r: f64, start: f64, sweep: f64, rx: f64, ry: f64) {
    let n = (sweep.abs() / std::f64::consts::FRAC_PI_2).ceil().clamp(1.0, 4.0);
    let step = sweep / n;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let p = |x: f64, y: f64| (rx + rx * r * x, ry + ry * r * y);
    let mut a = start;
    for _ in 0..(n as usize) {
        let b = a + step;
        let (c1, c2, e) = (p(a.cos() - k * a.sin(), a.sin() + k * a.cos()), p(b.cos() + k * b.sin(), b.sin() - k * b.cos()), p(b.cos(), b.sin()));
        d.push_str(&format!(" C {} {} {} {} {} {}", c1.0, c1.1, c2.0, c2.1, e.0, e.1));
        a = b;
    }
}

/// The OfficeArt geometry space's side.
const SPACE: f64 = 21600.0;
/// DrawingML's 100% for adjust values.
const FULL: f64 = 100_000.0;

/// DrawingML adjust values (ECMA-376 §20.1.10.56) for the OfficeArt adjust values of a shape of
/// size `w` x `h`; empty for shapes whose mapping is not known.
fn adjust(shape_type: u16, props: &Props, w: f64, h: f64) -> Vec<f64> {
    // OfficeArt adjust values are signed 21600-space coordinates; absent ones take the shape
    // type's own default.
    let a = |id: u16, default: f64| props.get(id).map_or(default, |v| f64::from(v as i32));
    let a1 = |default| a(prop::ADJUST_VALUE, default);
    let a2 = |default| a(prop::ADJUST2_VALUE, default);
    // A degenerate or non-finite size is treated as square.
    let (w, h) = if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 { (w, h) } else { (1.0, 1.0) };
    let ss = w.min(h);
    let (wr, hr) = (w / ss, h / ss);
    let pin = |v: f64, max: f64| if v.is_finite() { v.clamp(0.0, max) } else { 0.0 };
    // A block arrow's shaft thickness from the shaft's top (or left) edge.
    let shaft = |edge: f64| pin((SPACE - 2.0 * edge) / SPACE * FULL, FULL);
    // A connector adjust, 10800 (the middle) when absent.
    let conn = |id: u16| a(id, SPACE / 2.0) / SPACE * FULL;
    match shape_type {
        // Rounded rectangle: the corner radius, a fraction of the shorter side.
        2 => props.get(prop::ADJUST_VALUE).map(|v| vec![f64::from(v as i32).clamp(0.0, 10800.0) / SPACE * FULL]).unwrap_or_default(),
        // Triangle: the apex's x.
        5 => vec![pin(a1(10800.0) / SPACE * FULL, FULL)],
        // Parallelogram: the top-left vertex's x offset.
        7 => vec![pin(a1(5400.0) / SPACE * wr * FULL, FULL * wr)],
        // Hexagon: the top vertices' x offset.
        9 => vec![pin(a1(5400.0) / SPACE * wr * FULL, FULL / 2.0 * wr)],
        // Right arrow: the head starts at x = a1, the shaft's top edge at y = a2.
        13 | 93 => vec![shaft(a2(5400.0)), pin((SPACE - a1(16200.0)) / SPACE * wr * FULL, FULL * wr)],
        // Left arrow: the head ends at x = a1.
        66 => vec![shaft(a2(5400.0)), pin(a1(5400.0) / SPACE * wr * FULL, FULL * wr)],
        // Down arrow: the head starts at y = a1, the shaft's left edge at x = a2.
        67 => vec![shaft(a2(5400.0)), pin((SPACE - a1(16200.0)) / SPACE * hr * FULL, FULL * hr)],
        // Up arrow: the head ends at y = a1.
        68 => vec![shaft(a2(5400.0)), pin(a1(5400.0) / SPACE * hr * FULL, FULL * hr)],
        // Double-headed arrows: OfficeArt stores shaft edges and the first head base.
        69 => vec![shaft(a2(5400.0)), pin(a1(4320.0) / SPACE * wr * FULL, FULL / 2.0 * wr)],
        70 => vec![shaft(a1(5400.0)), pin(a2(4320.0) / SPACE * hr * FULL, FULL / 2.0 * hr)],
        // Single-arrow callouts: OfficeArt stores box/head coordinates and symmetric
        // shaft/head edges. DrawingML measures the first three lengths in shorter sides,
        // and the box length in the arrow's longitudinal dimension.
        77..=80 => {
            let reverse = matches!(shape_type, 77 | 79);
            let (along, across) = if shape_type <= 78 { (wr, hr) } else { (hr, wr) };
            let box_edge = a1(if reverse { 7200.0 } else { 14400.0 });
            let head_base = a(prop::ADJUST3_VALUE, if reverse { 3600.0 } else { 18000.0 });
            let box_length = if reverse { SPACE - box_edge } else { box_edge };
            let head_length = if reverse { head_base } else { SPACE - head_base };
            vec![
                pin((SPACE - 2.0 * a(0x014A, 8100.0)) / SPACE * across * FULL, FULL * across),
                pin((SPACE / 2.0 - a2(5400.0)) / SPACE * across * FULL, FULL / 2.0 * across),
                pin(head_length / SPACE * along * FULL, FULL * along),
                pin(box_length / SPACE * FULL, FULL),
            ]
        }
        // Octagon, plaque, bevel and donut: the corner cut, inset, bevel width or ring thickness.
        // OfficeArt scales it by width and height separately; DrawingML uses the shorter side.
        10 => vec![pin(a1(6326.0) / SPACE * FULL, FULL / 2.0)],
        21 => vec![pin(a1(3600.0) / SPACE * FULL, FULL / 2.0)],
        84 => vec![pin(a1(2700.0) / SPACE * FULL, FULL / 2.0)],
        23 => vec![pin(a1(5400.0) / SPACE * FULL, FULL / 2.0)],
        // Cube: the depth.
        16 => vec![pin(a1(5400.0) / SPACE * FULL, FULL)],
        // Pentagon (home plate) and chevron: the point starts at x = a1.
        15 | 55 => vec![pin((SPACE - a1(16200.0)) / SPACE * wr * FULL, FULL * wr)],
        // Speech-bubble callouts (rectangle, rounded rectangle, ellipse, cloud): the tail tip at
        // (a1, a2), which DrawingML gives as an offset from the centre in fractions of the width
        // and height. Not pinned: the tip may lie far outside the shape. The rounded rectangle's
        // corner keeps the preset default, which matches OfficeArt's fixed 3600.
        61 | 62 | 63 | 106 => {
            let off = |v: f64| if v.is_finite() { (v - SPACE / 2.0) / SPACE * FULL } else { 0.0 };
            vec![off(a1(1350.0)), off(a2(25920.0))]
        }
        // Elbow and curved connectors: each adjust places a segment along the connector's own box
        // (adj1, adj3 in widths, adj2 in heights). Not pinned: a segment may run outside the box.
        34 | 38 => vec![conn(prop::ADJUST_VALUE)],
        35 | 39 => vec![conn(prop::ADJUST_VALUE), conn(prop::ADJUST2_VALUE)],
        36 | 40 => vec![conn(prop::ADJUST_VALUE), conn(prop::ADJUST2_VALUE), conn(prop::ADJUST3_VALUE)],
        // Brackets and braces: OfficeArt gives the curl height in the shape's height (a1), and a
        // brace's middle point's y (a2); DrawingML measures the curl in the shorter side.
        85..=88 => {
            let curl = pin(a1(1800.0) / SPACE * hr * FULL, FULL / 2.0 * hr);
            if shape_type <= 86 { vec![curl] } else { vec![curl, pin(a2(10800.0) / SPACE * FULL, FULL)] }
        }
        102..=105 => curved_arrow_adjust(shape_type, props, w, h),
        // Folded corner: OfficeArt stores the fold's starting x coordinate; DrawingML uses its size.
        65 => vec![pin((SPACE - a1(18900.0)) / SPACE * FULL, FULL / 2.0)],
        _ => vec![],
    }
}

/// Legacy curved arrows (`msosptCurvedRightArrow`..`msosptCurvedDownArrow`): their three adjust
/// values mapped to DrawingML's band thickness (adj1), head width (adj2) and head length (adj3).
///
/// In the curvedRightArrow orientation (the band sweeps down the left side, the head points right
/// at the bottom) the legacy values are 21600-space coordinates: the head spans y = a1 to the
/// bottom edge, so its tip sits at y = (a1 + 21600) / 2; a2 is the y of the band's lower edge
/// where it meets the head, so the band is 2 (a2 - tip) = 2 a2 - a1 - 21600 thick; the head's base
/// is at x = a3. The cross-axis values scale with the height, the head length with the width.
/// DrawingML gives all three in fractions of the shorter side, so
///   adj1 = (2 a2 - a1 - 21600) / 21600 * h / ss,
///   adj2 = (21600 - a1) / 21600 * h / ss,
///   adj3 = (21600 - a3) / 21600 * w / ss.
/// The left arrow is the mirror image (its head base at x = a3, so the head is a3 long); the down
/// and up arrows swap the axes the same way (down: head base at y = a3; up: head ends at y = a3).
/// Absent values take the legacy defaults, 12960, 19440 and 14400 (7200 for the left and up
/// arrows): at those PowerPoint draws a band 0.2 and a head 0.4 of the cross side, with a head a
/// third of the long side.
fn curved_arrow_adjust(shape_type: u16, props: &Props, w: f64, h: f64) -> Vec<f64> {
    let head_at_far_end = matches!(shape_type, 102 | 105);
    let a = |id: u16, default: f64| props.get(id).map_or(default, |v| f64::from(v as i32));
    let a1 = a(prop::ADJUST_VALUE, 12960.0);
    let a2 = a(prop::ADJUST2_VALUE, 19440.0);
    let a3 = a(prop::ADJUST3_VALUE, if head_at_far_end { 14400.0 } else { 7200.0 });
    let (w, h) = if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 { (w, h) } else { (1.0, 1.0) };
    let ss = w.min(h);
    // The cross axis (band thickness, head width) and the long axis (head length).
    let (cross, long) = if matches!(shape_type, 102 | 103) { (h / ss, w / ss) } else { (w / ss, h / ss) };
    let pin = |v: f64, max: f64| if v.is_finite() { v.clamp(0.0, max) } else { 0.0 };
    let head = pin((SPACE - a1) / SPACE * cross * FULL, FULL * cross);
    let band = pin((2.0 * a2 - a1 - SPACE) / SPACE * cross * FULL, head);
    let len = if head_at_far_end { SPACE - a3 } else { a3 };
    vec![band, head, pin(len / SPACE * long * FULL, FULL * long)]
}

/// Segments followed at most in one path.
const MAX_SEGMENTS: usize = 1 << 16;
/// Guides evaluated at most for one shape.
const MAX_GUIDES: usize = 1024;
/// `pGuides` ([MS-ODRAW] 2.3.6.1): the shape's guide formulas.
const GUIDES: u16 = 0x0156;

/// Whether any guide formula takes `geoRight` or `geoBottom` as a calculated parameter.
fn guides_use_geo_far_edges(props: &Props) -> bool {
    let Some((8, raw)) = props.array(GUIDES) else { return false };
    raw.as_chunks::<8>().0.iter().take(MAX_GUIDES).any(|c| {
        let word = |i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
        let sgf = word(0);
        [(2, 0x2000), (4, 0x4000), (6, 0x8000)].iter().any(|&(i, flag)| sgf & flag != 0 && matches!(word(i), prop::GEO_RIGHT | prop::GEO_BOTTOM))
    })
}

/// The geometry box (left, top, right, bottom) a freeform of size `w` x `h` is evaluated in. It is
/// the stored `geoLeft`..`geoRight` x `geoTop`..`geoBottom`, except when a guide formula takes
/// `geoRight` or `geoBottom` and the stored box is square (so it carries no aspect of its own):
/// then PowerPoint evaluates the geometry in a box with the shape's own aspect ratio (a pill end
/// built from geoBottom / 2 stays a half circle on a wide band), so the box keeps its stored height
/// and takes the width that height gives at the shape's aspect. A stored box with its own aspect
/// is kept.
fn geo_box(props: &Props, w: f64, h: f64) -> (f64, f64, f64, f64) {
    let geo = |id: u16, default: u32| f64::from(props.get(id).unwrap_or(default) as i32);
    let (left, top, right, bottom) = (geo(prop::GEO_LEFT, 0), geo(prop::GEO_TOP, 0), geo(prop::GEO_RIGHT, 21600), geo(prop::GEO_BOTTOM, 21600));
    let sized = w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0;
    let square = (right - left) == (bottom - top);
    if sized && square && guides_use_geo_far_edges(props) {
        let width = (bottom - top) * w / h;
        if width.is_finite() && width > 0.0 {
            return (left, top, left + width, bottom);
        }
    }
    (left, top, right, bottom)
}

/// The values of a shape's guide formulas ([MS-ODRAW] 2.2.59 MSOSG), in order; a guide may refer
/// to the geometry box `(left, top, right, bottom)`, the adjust values and earlier guides.
fn guide_values(props: &Props, (left, top, right, bottom): (f64, f64, f64, f64)) -> Vec<f64> {
    let Some((8, raw)) = props.array(GUIDES) else { return vec![] };
    let mut vals: Vec<f64> = Vec::new();
    for c in raw.as_chunks::<8>().0.iter().take(MAX_GUIDES) {
        let word = |i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
        let sgf = word(0);
        let param = |i: usize, calculated: bool| -> f64 {
            let v = word(i);
            if !calculated {
                return f64::from(v);
            }
            match v {
                prop::GEO_LEFT => left,
                prop::GEO_TOP => top,
                prop::GEO_RIGHT => right,
                prop::GEO_BOTTOM => bottom,
                0x0147..=0x0150 => props.get(v).map_or(0.0, |x| f64::from(x as i32)),
                0x0400.. => vals.get(usize::from(v - 0x0400)).copied().unwrap_or(0.0),
                _ => 0.0,
            }
        };
        let a = param(2, sgf & 0x2000 != 0);
        let b = param(4, sgf & 0x4000 != 0);
        let c3 = param(6, sgf & 0x8000 != 0);
        let deg = |fixed: f64| (fixed / 65536.0).to_radians();
        let v = match sgf & 0x1FFF {
            0 => a + b - c3,
            1 => {
                if c3 == 0.0 {
                    0.0
                } else {
                    a * b / c3
                }
            }
            2 => (a + b) / 2.0,
            3 => a.abs(),
            4 => a.min(b),
            5 => a.max(b),
            6 => {
                if a > 0.0 {
                    b
                } else {
                    c3
                }
            }
            7 => (a * a + b * b + c3 * c3).sqrt(),
            8 => b.atan2(a).to_degrees() * 65536.0,
            9 => a * deg(b).sin(),
            10 => a * deg(b).cos(),
            11 => a * c3.atan2(b).cos(),
            12 => a * c3.atan2(b).sin(),
            13 => {
                if a < 0.0 {
                    0.0
                } else {
                    a.sqrt()
                }
            }
            14 => a + b * 65536.0 - c3 * 65536.0,
            15 => {
                let r = 1.0 - (a / b) * (a / b);
                if b == 0.0 || r < 0.0 { 0.0 } else { c3 * r.sqrt() }
            }
            16 => a * deg(b).tan(),
            _ => 0.0,
        };
        vals.push(if v.is_finite() { v } else { 0.0 });
    }
    vals
}

/// A 32-bit vertex coordinate: a literal, or the value of guide `n` when its bits are
/// `0x8000_0000 | n`.
fn coord(raw: u32, guides: &[f64]) -> f64 {
    if raw & 0xFFFF_0000 == 0x8000_0000 { guides.get((raw & 0xFFFF) as usize).copied().unwrap_or(0.0) } else { f64::from(raw as i32) }
}

/// A path's d-string under construction, with its current point.
struct PathBuilder {
    d: String,
    cur: (f64, f64),
    start: (f64, f64),
}

impl PathBuilder {
    fn push(&mut self, cmd: &str, ps: &[(f64, f64)]) {
        self.d.push_str(cmd);
        for (x, y) in ps {
            self.d.push_str(&format!(" {x} {y}"));
        }
        self.d.push(' ');
        if let Some(&p) = ps.last() {
            self.cur = p;
        }
        match cmd {
            "M" => self.start = self.cur,
            "Z" => self.cur = self.start,
            _ => {}
        }
    }

    /// An elliptical arc in the box `(l, t)`-`(r, b)` from the direction of `from` to the
    /// direction of `to` (both seen from the centre), clockwise on screen (y down) when
    /// `clockwise`. A new sub-path starts at the arc's start when `jump`, else a line leads there.
    fn arc(&mut self, corners: [(f64, f64); 4], clockwise: bool, jump: bool) {
        let [(l, t), (r, b), from, to] = corners;
        let (cx, cy) = ((l + r) / 2.0, (t + b) / 2.0);
        let (rx, ry) = (((r - l) / 2.0).abs(), ((b - t) / 2.0).abs());
        let near = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).abs() < 1e-6 && (p.1 - q.1).abs() < 1e-6;
        if !(rx > 0.0 && ry > 0.0 && rx.is_finite() && ry.is_finite()) {
            // A degenerate ellipse: straight to its end point.
            if jump {
                self.push("M", &[from]);
            } else if !near(self.cur, from) {
                self.push("L", &[from]);
            }
            self.push("L", &[to]);
            return;
        }
        let angle = |p: (f64, f64)| ((p.1 - cy) / ry).atan2((p.0 - cx) / rx);
        let at = |a: f64| (cx + rx * a.cos(), cy + ry * a.sin());
        let (a0, a1) = (angle(from), angle(to));
        let tau = std::f64::consts::TAU;
        let mut sweep = if clockwise { (a1 - a0).rem_euclid(tau) } else { -(a0 - a1).rem_euclid(tau) };
        if sweep.abs() < 1e-9 || !sweep.is_finite() {
            sweep = if clockwise { tau } else { -tau };
        }
        let p0 = at(a0);
        if jump {
            self.push("M", &[p0]);
        } else if !near(self.cur, p0) {
            self.push("L", &[p0]);
        }
        let n = (sweep.abs() / std::f64::consts::FRAC_PI_2 - 1e-9).ceil().clamp(1.0, 4.0);
        let step = sweep / n;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        let tangent = |a: f64| (-rx * a.sin(), ry * a.cos());
        // n is 1..=4.
        for i in 0..(n as u32) {
            let s = a0 + step * f64::from(i);
            let e = s + step;
            let (ps, pe) = (at(s), at(e));
            let (ts, te) = (tangent(s), tangent(e));
            self.push("C", &[(ps.0 + k * ts.0, ps.1 + k * ts.1), (pe.0 - k * te.0, pe.1 - k * te.1), pe]);
        }
    }
}

/// A freeform's path in its geometry box: its vertices (which may refer to guides) followed along
/// its segments ([MS-ODRAW] 2.2.58 MSOPATHINFO), arcs included. A path-end segment finishes
/// one sub-path and the next segment starts another; each becomes its own `CustomPath` in the
/// same geometry box. The noFill / noLine escapes switch off the fill / line of their sub-path.
fn custom_path(props: &Props, shape_w: f64, shape_h: f64) -> Option<Vec<CustomPath>> {
    let (size, verts) = props.array(prop::VERTICES)?;
    let (left, top, right, bottom) = geo_box(props, shape_w, shape_h);
    let points: Vec<(f64, f64)> = match size {
        8 => {
            let guides = guide_values(props, (left, top, right, bottom));
            verts
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| (coord(u32::from_le_bytes([c[0], c[1], c[2], c[3]]), &guides), coord(u32::from_le_bytes([c[4], c[5], c[6], c[7]]), &guides)))
                .collect()
        }
        4 => verts
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| (f64::from(i16::from_le_bytes([c[0], c[1]])), f64::from(i16::from_le_bytes([c[2], c[3]]))))
            .collect(),
        _ => return None,
    };
    if points.is_empty() {
        return None;
    }
    let (w, h) = ((right - left).abs().max(1.0), (bottom - top).abs().max(1.0));
    let mut pts = points.iter().map(|(x, y)| (x - left, y - top));
    let mut path = PathBuilder { d: String::new(), cur: (0.0, 0.0), start: (0.0, 0.0) };
    let mut out: Vec<CustomPath> = Vec::new();
    let (mut fill, mut stroke) = (FillMode::Norm, true);
    // Moves the sub-path built so far into `out` (dropped unless it starts with a move) and
    // resets the per-sub-path flags.
    let finish = |path: &mut PathBuilder, out: &mut Vec<CustomPath>, fill: &mut FillMode, stroke: &mut bool| {
        let d = path.d.trim_end().to_string();
        if d.starts_with('M') {
            out.push(CustomPath { w, h, d, fill: *fill, stroke: *stroke });
        }
        path.d.clear();
        (*fill, *stroke) = (FillMode::Norm, true);
    };
    match props.array(prop::SEGMENT_INFO) {
        Some((2, segs)) => {
            for c in segs.as_chunks::<2>().0.iter().take(MAX_SEGMENTS) {
                let v = u16::from_le_bytes(*c);
                let count = usize::from(v & 0x1FFF);
                match v >> 13 {
                    // lineTo
                    0 => {
                        for _ in 0..count.max(1) {
                            let Some(p) = pts.next() else { break };
                            path.push("L", &[p]);
                        }
                    }
                    // curveTo: three points per segment
                    1 => {
                        for _ in 0..count.max(1) {
                            let ps: Vec<_> = pts.by_ref().take(3).collect();
                            if ps.len() < 3 {
                                break;
                            }
                            path.push("C", &ps);
                        }
                    }
                    2 => {
                        let Some(p) = pts.next() else { break };
                        path.push("M", &[p]);
                    }
                    3 => path.push("Z", &[]),
                    // End: this sub-path is complete; the next segment starts another.
                    4 => finish(&mut path, &mut out, &mut fill, &mut stroke),
                    // Escape: bits 8-12 the code, bits 0-7 the vertices it consumes.
                    5 => {
                        let code = (v >> 8) & 0x1F;
                        let used = usize::from(v & 0xFF);
                        match code {
                            // noFill / noLine: this sub-path is not filled / not stroked.
                            0xA | 0xB => {
                                if code == 0xA {
                                    fill = FillMode::None;
                                } else {
                                    stroke = false;
                                }
                                for _ in 0..used {
                                    pts.next();
                                }
                            }
                            // arcTo, arc, clockwiseArcTo, clockwiseArc: four vertices per arc.
                            3..=6 => {
                                for _ in 0..(used / 4).max(1) {
                                    let ps: Vec<_> = pts.by_ref().take(4).collect();
                                    let Ok(corners) = <[(f64, f64); 4]>::try_from(ps) else { break };
                                    path.arc(corners, code >= 5, code == 4 || code == 6);
                                }
                            }
                            _ => {
                                for _ in 0..used {
                                    pts.next();
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        // No segments: a polyline through every vertex.
        _ => {
            if let Some(p) = pts.next() {
                path.push("M", &[p]);
            }
            for p in pts {
                path.push("L", &[p]);
            }
        }
    }
    finish(&mut path, &mut out, &mut fill, &mut stroke);
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::record::Rec;
    use crate::record::build::atom;

    fn props(entries: &[(u16, u32)], complex: &[u8]) -> Vec<u8> {
        let mut b = vec![];
        for (id, op) in entries {
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&op.to_le_bytes());
        }
        b.extend_from_slice(complex);
        atom(crate::doc::rt::FOPT, entries.len() as u16, &b)
    }

    fn array(size: u16, elems: &[u8]) -> Vec<u8> {
        let n = (elems.len() / usize::from(size)) as u16;
        [&n.to_le_bytes()[..], &n.to_le_bytes(), &size.to_le_bytes(), elems].concat()
    }

    #[test]
    fn every_mapped_preset_is_one_deckcraft_draws() {
        for t in 0..=255u16 {
            if let Some(name) = preset_name(t) {
                assert!(deckcraft_geom::preset::build(name, 100.0, 100.0, &[]).is_some(), "type {t}: {name}");
            }
        }
    }

    #[test]
    fn reads_a_freeform_triangle() {
        let verts: Vec<u8> = [(0i16, 100i16), (50, 0), (100, 100)].iter().flat_map(|(x, y)| [x.to_le_bytes(), y.to_le_bytes()].concat()).collect();
        // moveTo, lineTo ×2, close, end
        let segs: Vec<u8> = [0x4000u16, 0x0002, 0x6001, 0x8000].iter().flat_map(|v| v.to_le_bytes()).collect();
        let v = array(4, &verts);
        let s = array(2, &segs);
        let t = props(
            &[
                (prop::GEO_RIGHT, 100),
                (prop::GEO_BOTTOM, 100),
                (0x8000 | prop::VERTICES, v.len() as u32),
                (0x8000 | prop::SEGMENT_INFO, s.len() as u32),
            ],
            &[v, s].concat(),
        );
        let mut p = Props::default();
        p.add_table(&Rec::at(&t, 0).unwrap());
        let Geom::Custom { paths, .. } = geometry_in(0, &p, 1.0, 1.0) else { panic!("not custom") };
        assert_eq!(paths[0].d, "M 0 100 L 50 0 L 100 100 Z");
        assert_eq!((paths[0].w, paths[0].h), (100.0, 100.0));
    }

    #[test]
    fn a_rounded_rectangle_keeps_its_corner() {
        let t = props(&[(prop::ADJUST_VALUE, 5400)], &[]);
        let mut p = Props::default();
        p.add_table(&Rec::at(&t, 0).unwrap());
        assert_eq!(geometry_in(2, &p, 1.0, 1.0), Geom::Preset { name: "roundRect".into(), adj: vec![25000.0] });
        assert_eq!(geometry_in(9999, &Props::default(), 1.0, 1.0), Geom::default());
    }
}

#[cfg(test)]
#[path = "tests_stored_geometry.rs"]
mod tests_stored_geometry;

#[cfg(test)]
#[path = "tests_geo_box_guides.rs"]
mod tests_geo_box_guides;

#[cfg(test)]
#[path = "tests_segment_end.rs"]
mod tests_segment_end;
