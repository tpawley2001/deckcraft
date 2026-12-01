//! Multi-level category axes (`c:multiLvlStrRef`): the leaf labels next to the axis, then one
//! band per outer level with each group's label centred on the categories it spans, and
//! separator lines from the axis between the groups, as PowerPoint draws them.
//!
//! Each band is as deep as its tallest label plus padding. The leaf labels turn to read bottom to
//! top when the longest does not fit its category band; on a horizontal bar chart (category axis
//! on the left) the structure is turned: leaf labels across, outer labels turned.

use crate::canvas::Canvas;
use deckcraft_color::Rgba;
use deckcraft_model::chart::{AxisLabelText, Chart, ChartType};
use deckcraft_model::resolve::Ctx;
use deckcraft_model::text::{Align, Anchor};
use kurbo::{Affine, BezPath, Point, Rect};

use crate::chart::{LabelStyle, axis_label_extent, label_with_axis, stroke_chart_line};

/// The padding a band adds to its labels' depth, in multiples of the text size (34.5 pt bands
/// for 18 pt text, measured on PowerPoint's PDF).
const PAD: f64 = 0.65;

/// Labels per level and the bands' depths, worked out once per chart.
pub(crate) struct Levels {
    /// The leaves, then each outer level (one label per category, blank = continues).
    labels: Vec<Vec<String>>,
    /// Each level's band depth from the axis outwards, leaves first.
    depths: Vec<f64>,
    /// The leaf labels read bottom to top (they don't fit their bands across).
    leaves_turned: bool,
    horiz: bool,
}

impl Levels {
    /// The total depth of the bands.
    fn depth(&self) -> f64 {
        self.depths.iter().sum()
    }
}

/// The axis' levels when the chart draws them: it has outer levels, doesn't ask for leaf labels
/// only, and its category labels sit below (or left of) the plot. `band` is a category's length
/// along the axis.
fn levels(rctx: &Ctx, c: &Chart, leaves: &[String], base: f64, horiz: bool, band: f64) -> Option<Levels> {
    if c.no_multi_level_labels || c.category_levels.is_empty() || leaves.is_empty() {
        return None;
    }
    let n = leaves.len();
    let mut labels = vec![leaves.to_vec()];
    for lv in c.category_levels.iter().take(deckcraft_model::chart::MAX_LEVELS) {
        labels.push((0..n).map(|i| lv.get(i).map(|s| s.trim().to_string()).unwrap_or_default()).collect());
    }
    let axis = flat(&c.cat_label_text);
    let extent = |s: &str| if s.is_empty() { (0.0, 0.0) } else { axis_label_extent(rctx, s, base, &axis) };
    let pad = base * PAD;
    let line = axis_label_extent(rctx, "X", base, &axis).1;
    let leaf_w = leaves.iter().map(|s| extent(s).0).fold(0.0, f64::max);
    let leaves_turned = !horiz && leaf_w + base * 0.3 > band;
    // The leaf band holds the leaves' widths when they run away from the axis (turned, or
    // across beside a vertical axis), else a line.
    let leaf_depth = if leaves_turned || horiz { leaf_w } else { line };
    let mut depths = vec![leaf_depth + pad];
    for lv in labels.iter().skip(1) {
        // Outer labels lie along the axis: a line deep.
        let h = lv.iter().filter(|s| !s.is_empty()).map(|s| extent(s).1).fold(0.0, f64::max);
        depths.push(h.max(line) + pad);
    }
    Some(Levels { labels, depths, leaves_turned, horiz })
}

/// The plot shrunk so a multi-level axis' bands fit in `area`, the plot area's box, and the
/// levels; the plot unchanged and `None` when the axis has one level. `nspan` is the number of
/// category bands along the axis.
pub(crate) fn fit(rctx: &Ctx, c: &Chart, (plot, area): (Rect, Rect), base: f64, horiz: bool, nspan: f64) -> (Rect, Option<Levels>) {
    if matches!(c.kind, ChartType::Scatter | ChartType::Bubble) {
        return (plot, None);
    }
    let leaves: Vec<String> = (0..c.categories.len()).map(|i| c.category_label(i)).collect();
    let band = if horiz { plot.height() } else { plot.width() } / nspan.max(1.0);
    let Some(lv) = levels(rctx, c, &leaves, base, horiz, band) else { return (plot, None) };
    let plot = if horiz {
        Rect { x0: (area.x0 + lv.depth()).min(plot.x1 - 1.0), ..plot }
    } else {
        Rect { y1: (area.y1 - lv.depth()).max(plot.y0 + 1.0), ..plot }
    };
    (plot, Some(lv))
}

/// The axis text without a rotation of its own: the multi-level rule sets each label's angle.
fn flat(axis: &AxisLabelText) -> AxisLabelText {
    AxisLabelText { rotation: None, ..axis.clone() }
}

/// Where groups start on level `d`: a label there, or a group starting on any outer level.
fn starts(lv: &Levels, d: usize, i: usize) -> bool {
    i == 0 || (d.max(1)..lv.labels.len()).any(|k| lv.labels.get(k).and_then(|l| l.get(i)).is_some_and(|s| !s.is_empty()))
}

pub(crate) struct LevelDrawing<'a, 'ctx> {
    pub(crate) rctx: &'a Ctx<'ctx>,
    pub(crate) chart: &'a Chart,
    pub(crate) transform: Affine,
    pub(crate) base: f64,
    pub(crate) text_color: Rgba,
    /// The axis line's position across the axis (y, or x on a horizontal bar chart).
    pub(crate) axis: f64,
    /// Category `i`'s band along the axis: (start, end), lowest first.
    pub(crate) edges: &'a dyn Fn(usize) -> (f64, f64),
    /// The separators' paint: the axis line's.
    pub(crate) line: Option<crate::chart::ChartPen<'a>>,
}

/// Draw the labels of every level and the separators between their groups.
pub(crate) fn draw(ctx: &mut dyn Canvas, lv: &Levels, d: &LevelDrawing<'_, '_>) {
    let n = lv.labels.first().map_or(0, Vec::len);
    let c = d.chart;
    let base = d.base;
    let axis = flat(&c.cat_label_text);
    let pad = base * PAD;
    // Distance from the axis to the outer side of band `k`.
    let outer = |k: usize| lv.depths.iter().take(k + 1).sum::<f64>();
    let dir = if lv.horiz { -1.0 } else { 1.0 };
    let across = |off: f64| d.axis + dir * off;
    let style = |align, anchor| LabelStyle { size: base, align, anchor, col: d.text_color, bold: false };
    for (k, labels) in lv.labels.iter().enumerate() {
        let inner = if k == 0 { 0.0 } else { outer(k - 1) };
        let mut i = 0;
        while i < n {
            // A group: from `i` to the next start on this level (each leaf is its own group).
            let mut j = i + 1;
            while k > 0 && j < n && !starts(lv, k, j) {
                j += 1;
            }
            let text = labels.get(i).map(String::as_str).unwrap_or("");
            let ((a0, a1), (b0, b1)) = ((d.edges)(i), (d.edges)(j - 1));
            let mid = (a0.min(b0) + a1.max(b1)) / 2.0;
            if !text.is_empty() {
                let (w, h) = axis_label_extent(d.rctx, text, base, &axis);
                let turned = if k == 0 { lv.leaves_turned } else { lv.horiz };
                if turned {
                    // Reads bottom to top, centred on its span; a leaf's end sits next to the axis.
                    let (cx, cy) = if lv.horiz { (across((inner + outer(k)) / 2.0), mid) } else { (mid, d.axis + pad * 0.85 + w / 2.0) };
                    let turn = AxisLabelText { rotation: Some(-90.0), ..axis.clone() };
                    let pivot = Point::new(cx - h / 2.0, cy - w / 2.0);
                    let r = Rect::new(pivot.x - w, pivot.y, pivot.x, pivot.y + h);
                    label_with_axis(ctx, d.rctx, d.transform, text, r, style(Align::Right, Anchor::Top), &turn);
                } else if lv.horiz {
                    // Leaves across, right-aligned against the axis.
                    let r = Rect::new(across(outer(k)), mid - h, across(pad * 0.5), mid + h);
                    label_with_axis(ctx, d.rctx, d.transform, text, r, style(Align::Right, Anchor::Middle), &axis);
                } else {
                    let r = Rect::new(mid - w / 2.0 - 1.0, across(inner + pad * 0.5), mid + w / 2.0 + 1.0, across(outer(k)));
                    label_with_axis(ctx, d.rctx, d.transform, text, r, style(Align::Center, Anchor::Middle), &axis);
                }
            }
            i = j;
        }
    }
    let Some(line) = d.line else { return };
    // Separators: from the axis to the outer side of the outermost level a group starts on there.
    let deepest = lv.labels.len().saturating_sub(1);
    let mut p = BezPath::new();
    let mut sep = |at: f64, k: usize| {
        let (a, b) = (d.axis, across(outer(k)));
        if lv.horiz {
            p.move_to((a, at));
            p.line_to((b, at));
        } else {
            p.move_to((at, a));
            p.line_to((at, b));
        }
    };
    // The axis may run backwards (a reversed axis, or bottom to top beside a vertical one).
    let backwards = n > 1 && (d.edges)(1).0 < (d.edges)(0).0;
    for i in 0..n {
        let k = if i == 0 { deepest } else { (1..lv.labels.len()).rev().find(|&k| starts(lv, k, i)).unwrap_or(0) };
        let (lo, hi) = (d.edges)(i);
        sep(if backwards { hi } else { lo }, k);
    }
    if let Some(last) = n.checked_sub(1) {
        let (lo, hi) = (d.edges)(last);
        sep(if backwards { lo } else { hi }, deepest);
    }
    stroke_chart_line(ctx, d.transform, &p, line);
}
