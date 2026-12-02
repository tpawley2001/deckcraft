//! Charts: title, plot area with axes and gridlines, series marks, legend.

use std::collections::HashMap;

use crate::canvas::Canvas;
use deckcraft_color::{ColorTransform, Rgba, SchemeSlot};
use deckcraft_model::Shape;
use deckcraft_model::chart::{
    AxisCrossing, AxisTicks, Chart, ChartType, DispBlanks, ManualLayout, ManualLayoutTarget, TickMark, TrendlineType, axis_scale,
    value_axis_max_intervals,
};
use deckcraft_model::resolve::Ctx;
use deckcraft_model::style::{ColorRef, Fill};
use deckcraft_model::text::{Align, Anchor, Bullet, Paragraph, TextBody};
use kurbo::{Affine, BezPath, Point, Rect, Shape as _};
use vello_cpu::RenderContext;

use crate::color;

const SLOTS: [SchemeSlot; 6] =
    [SchemeSlot::Accent1, SchemeSlot::Accent2, SchemeSlot::Accent3, SchemeSlot::Accent4, SchemeSlot::Accent5, SchemeSlot::Accent6];

/// Colour of series/point `i` when the file gives none.
///
/// An explicit `cs:colorStyle` palette (`monochromeN`, `colorfulN` other than the default
/// `colorful1`) wins; otherwise the chart's `c:style` number (ECMA-376 §21.2.2.196, 1–48) picks
/// it. The 48 styles are six rows of eight and only the column `(style - 1) % 8` changes the
/// colours: 0 grayscale, 1 colorful (accent 1–6, then darker and lighter rounds), 2–7 monochrome
/// of accent 1–6. Rows only change effects.
pub fn series_color(ctx: &Ctx, c: &Chart, i: usize) -> Rgba {
    let n = palette_len(c);
    if let Some(k) = c.palette.strip_prefix("monochrome") {
        let slot = k.parse::<usize>().ok().filter(|k| (1..=6).contains(k)).and_then(|k| SLOTS.get(k - 1).copied());
        return monochrome(ctx.color(&ColorRef::scheme(slot.unwrap_or(SchemeSlot::Accent1)), None), i, n);
    }
    let explicit = !c.palette.is_empty() && c.palette != "colorful1";
    let column = if explicit || !(1..=48).contains(&c.style) { 1 } else { (c.style - 1) % 8 };
    match column {
        0 => {
            // Greys from the text colour: tx1 desaturated and lifted to mid-grey, then spread.
            let tx = ctx.color(&ColorRef::scheme(SchemeSlot::Tx1), None);
            let grey = deckcraft_color::apply(tx, &[ColorTransform::SatMod(0), ColorTransform::LumMod(50000), ColorTransform::LumOff(50000)]);
            monochrome(grey, i, n)
        }
        1 => colorful(ctx, i),
        k => {
            let slot = SLOTS.get(k as usize - 2).copied().unwrap_or(SchemeSlot::Accent1);
            monochrome(ctx.color(&ColorRef::scheme(slot), None), i, n)
        }
    }
}

/// The "colorful" palette: accents 1–6, then darker and lighter rounds.
fn colorful(ctx: &Ctx, i: usize) -> Rgba {
    let slot = SLOTS.get(i % 6).copied().unwrap_or(SchemeSlot::Accent1);
    let base = ctx.color(&ColorRef::scheme(slot), None);
    match i / 6 {
        0 => base,
        1 => deckcraft_color::apply(base, &[ColorTransform::Shade(60000)]),
        2 => deckcraft_color::apply(base, &[ColorTransform::Tint(60000)]),
        n => deckcraft_color::apply(base, &[ColorTransform::LumMod(100000 - (n as i32 % 5) * 12000)]),
    }
}

/// Whether a chart gives each data point its own palette colour: `c:varyColors` on a single-series chart,
/// except the kinds PowerPoint never varies (area 2-D/3-D in any grouping, stock, filled radar) and Waterfall
/// (which has its own up/down/total colours). [MS-OI29500] 2.1.1571 c/d.
pub(crate) fn varies_by_point(c: &Chart) -> bool {
    c.vary_colors
        && c.series.len() == 1
        && !matches!(
            c.kind,
            ChartType::Waterfall | ChartType::Area | ChartType::StackedArea | ChartType::PercentArea | ChartType::Stock | ChartType::FilledRadar
        )
}

/// How many colours the palette is spread over: the categories of a single series that varies
/// colours by point, else the series.
pub(crate) fn palette_len(c: &Chart) -> usize {
    if c.kind == ChartType::Waterfall {
        3
    } else if varies_by_point(c) {
        c.categories.len().max(1)
    } else {
        c.series.len().max(1)
    }
}

/// Colour `i` of `n` spread from a shade of `base` to a tint of it, darkest first.
///
/// Series `i` sits at `t = 2i / (n - 1) - 1` in −1..1 (`t = 0` for one series, which keeps `base`
/// itself). A series with `t < 0` takes `shade(1 - 0.42·|t|)`, one with `t > 0`
/// `tint(1 - 0.42·|t|)`, both in linear light as DrawingML applies them. Four series get shade
/// 58 %, shade 86 %, tint 86 %, tint 58 %: the colours PowerPoint draws for a monochrome style.
fn monochrome(base: Rgba, i: usize, n: usize) -> Rgba {
    const REACH: f64 = 0.42;
    if n <= 1 {
        return base;
    }
    let t = (2.0 * i as f64 / (n - 1) as f64 - 1.0).clamp(-1.0, 1.0);
    let k = ((1.0 - REACH * t.abs()) * 100_000.0).round() as i32;
    if t < 0.0 {
        deckcraft_color::apply(base, &[ColorTransform::Shade(k)])
    } else if t > 0.0 {
        deckcraft_color::apply(base, &[ColorTransform::Tint(k)])
    } else {
        base
    }
}

/// A series' one colour (lines, areas, markers): its solid fill, a pattern's foreground, else the
/// palette's.
pub(crate) fn series_fill(ctx: &Ctx, c: &Chart, i: usize, s: Option<&deckcraft_model::chart::Series>) -> Rgba {
    match s.and_then(|s| s.fill.as_ref()) {
        Some(Fill::Solid { color: cc }) => ctx.color(cc, None),
        Some(Fill::Pattern(p)) => ctx.color(&p.fg, None),
        _ => series_color(ctx, c, i),
    }
}

/// How a bar, or its legend key, is painted.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Paint {
    Color(Rgba),
    /// A preset pattern: name, foreground, background.
    Pattern(String, Rgba, Rgba),
    /// `a:noFill`: only the outline, if any, shows.
    Nothing,
    /// A gradient of stops (position, colour) laid out over the box of the bar or slice it fills,
    /// and the flat palette colour it stands in for (what a 3-D bar is painted).
    Gradient(deckcraft_model::style::GradientShape, Vec<(f64, Rgba)>, Rgba),
}

/// The paint of a bar or slice with no fill of its own in palette colour `col`. Chart styles
/// 17–24 (row 2 of the ECMA-376 §21.2.2.196 grid) use the theme's intense fill (`a:fillStyleLst`
/// idx 3) with `phClr` = `col`, as PowerPoint draws them; a solid theme fill, or any other style,
/// keeps the flat colour.
fn styled_paint(ctx: &Ctx, c: &Chart, col: Rgba) -> Paint {
    if (17..=24).contains(&c.style)
        && let Some(Fill::Gradient(g)) = ctx.master.theme.format.fills.get(2)
        && !g.stops.is_empty()
    {
        return Paint::Gradient(g.shape.clone(), g.stops.iter().map(|s| (s.pos, ctx.color(&s.color, Some(col)))).collect(), col);
    }
    Paint::Color(col)
}

/// The paint of fill `f` as a bar or legend key draws it; the palette's `fallback` when the file
/// gives none (or one a bar can't show).
fn paint_of(ctx: &Ctx, f: Option<&Fill>, fallback: Rgba) -> Paint {
    match f {
        Some(Fill::Solid { color: cc }) => Paint::Color(ctx.color(cc, None)),
        Some(Fill::Pattern(p)) => Paint::Pattern(p.preset.clone(), ctx.color(&p.fg, None), ctx.color(&p.bg, None)),
        Some(Fill::None) => Paint::Nothing,
        _ => Paint::Color(fallback),
    }
}

/// Fill `r` (in the space `m` maps to the output) with `p`.
fn fill_with(ctx: &mut dyn Canvas, p: &Paint, r: Rect, m: Affine) {
    match p {
        Paint::Color(c) => {
            ctx.set_transform(m);
            ctx.set_paint(color(*c, 1.0));
            ctx.fill_rect(&r);
        }
        Paint::Pattern(name, fg, bg) => crate::pattern::fill_on(ctx, name, *fg, *bg, 1.0, &r.to_path(0.1), m),
        Paint::Nothing => {}
        Paint::Gradient(shape, stops, _) => {
            ctx.set_transform(m);
            ctx.set_paint(crate::paint::gradient(shape, stops.clone(), r, 1.0));
            ctx.fill_rect(&r);
        }
    }
}

/// Fill `path` (in the space `m` maps to the output) with `p`; a gradient is laid out over its box.
fn fill_path_with(ctx: &mut dyn Canvas, p: &Paint, path: &BezPath, m: Affine) {
    match p {
        Paint::Color(c) => {
            ctx.set_transform(m);
            ctx.set_paint(color(*c, 1.0));
            ctx.fill_path(path);
        }
        Paint::Pattern(name, fg, bg) => crate::pattern::fill_on(ctx, name, *fg, *bg, 1.0, path, m),
        Paint::Nothing => {}
        Paint::Gradient(shape, stops, _) => {
            ctx.set_transform(m);
            ctx.set_paint(crate::paint::gradient(shape, stops.clone(), path.bounding_box(), 1.0));
            ctx.fill_path(path);
        }
    }
}

/// The theme's intense effect (`a:effectStyleLst` 3rd `a:effectStyle`, ECMA-376 §20.1.4.1.12) outer
/// shadow, which chart styles 17–24 (row 2 of the §21.2.2.196 grid) cast under every bar, bubble
/// and 2-D pie or doughnut slice, as PowerPoint draws them; `None` for any other style or a theme
/// without one.
fn style_shadow<'a>(ctx: &'a Ctx, c: &Chart) -> Option<&'a deckcraft_model::style::Shadow> {
    if !(17..=24).contains(&c.style) {
        return None;
    }
    ctx.master.theme.format.effects.get(2)?.outer_shadow.as_ref().filter(|sh| !sh.inner)
}

/// Does chart `c` cast the style shadow ([`style_shadow`])? It is drawn through a blur filter, so
/// the slide needs a canvas that can run filters. Conservative: true for any chart type.
pub(crate) fn casts_style_shadow(ctx: &Ctx, c: &Chart) -> bool {
    style_shadow(ctx, c).is_some()
}

/// The colour a paint stands for, as an effect's `phClr`; `None` for a paint that draws nothing.
fn paint_color(p: &Paint) -> Option<Rgba> {
    match p {
        Paint::Color(c) | Paint::Gradient(_, _, c) | Paint::Pattern(_, c, _) => Some(*c),
        Paint::Nothing => None,
    }
}

/// Cast outer shadow `sh` under `items` (each a path in the space `m` maps to the output, and the
/// colour that stands for `phClr`), by the shape-shadow rule: offset `dist` along `dir`, blurred
/// with a sigma of a third of the blur radius, the colour's alpha as the layer's opacity. Items
/// sharing a shadow colour share one blurred layer.
pub(crate) fn cast_shadows(ctx: &mut dyn Canvas, rctx: &Ctx, sh: &deckcraft_model::style::Shadow, m: Affine, items: &[(BezPath, Rgba)]) {
    let k = crate::scale_of(m);
    let d = kurbo::Vec2::new(sh.dir.to_radians().cos(), sh.dir.to_radians().sin()) * sh.dist;
    if !d.x.is_finite() || !d.y.is_finite() || !sh.blur.is_finite() {
        return;
    }
    let sm = Affine::translate(d * k) * m;
    let mut groups: Vec<(Rgba, Vec<&BezPath>)> = vec![];
    for (path, ph) in items {
        let col = rctx.color(&sh.color, Some(*ph));
        match groups.iter_mut().find(|(c, _)| *c == col) {
            Some((_, paths)) => paths.push(path),
            None => groups.push((col, vec![path])),
        }
    }
    // Blurs need pixels: vector canvases get each shadow rasterized over the area it can reach.
    let pad = (sh.blur.max(0.0) + 2.0).min(1.0e4) * k;
    for (col, paths) in groups {
        let Some(area) = paths.iter().map(|p| sm.transform_rect_bbox(p.bounding_box())).reduce(|a, b| a.union(b)) else { continue };
        crate::canvas::pixels(ctx, area.inflate(pad, pad), &mut |v, pre| {
            v.set_transform(Affine::IDENTITY);
            let sigma = sh.blur.max(0.0) / 3.0 * k * crate::scale_of(pre);
            v.push_layer(None, None, Some((col.a as f32) / 255.0), None, Some(crate::geometry::blur(sigma)));
            v.set_transform(pre * sm);
            v.set_paint(color(col.with_alpha(255), 1.0));
            for path in &paths {
                v.fill_path(path);
            }
            v.pop_layer();
        });
    }
}

/// A bar series' outline (`c:spPr/a:ln`) where the file gives it a solid colour: colour and width.
pub(crate) fn bar_outline<'a>(ctx: &Ctx, s: &'a deckcraft_model::chart::Series) -> Option<ChartPen<'a>> {
    let l = s.line.as_ref()?;
    match l.fill.as_ref()? {
        Fill::Solid { color: cc } => {
            Some(ChartPen { col: ctx.color(cc, None), width: l.width.unwrap_or(0.75).clamp(0.0, 20.0), dash: line_dash(Some(l)) })
        }
        _ => None,
    }
}

/// Paint of one bar: a `<c:dPt>` fill wins, and a single-series chart that varies colours by point uses one accent per point
/// (not waterfalls, which are never read from a `<c:barChart>`). Pattern fills draw as patterns and
/// `a:noFill` leaves the bar empty, as in PowerPoint.
pub(crate) fn bar_paint(
    ctx: &Ctx,
    c: &Chart,
    si: usize,
    pi: usize,
    s: &deckcraft_model::chart::Series,
    fills: Option<&HashMap<usize, &Fill>>,
) -> Paint {
    let own = match fills {
        Some(m) => m.get(&pi).copied(),
        None => s.point_fills.iter().find(|(k, _)| *k == pi).map(|(_, f)| f),
    };
    if let Some(f) = own {
        return paint_of(ctx, Some(f), series_fill(ctx, c, si, Some(s)));
    }
    if varies_by_point(c) && s.fill.is_none() {
        return styled_paint(ctx, c, series_color(ctx, c, pi));
    }
    match &s.fill {
        None => styled_paint(ctx, c, series_color(ctx, c, si)),
        f => paint_of(ctx, f.as_ref(), series_color(ctx, c, si)),
    }
}

/// `pts` cut before each index in `breaks` (ascending): the runs of points a `gap` line draws.
fn split_runs<'a>(pts: &'a [Point], breaks: &[usize]) -> Vec<&'a [Point]> {
    let mut runs = vec![];
    let mut start = 0;
    for &b in breaks.iter().chain(std::iter::once(&pts.len())) {
        if let Some(run) = pts.get(start..b.min(pts.len()))
            && !run.is_empty()
        {
            runs.push(run);
        }
        start = start.max(b);
    }
    runs
}

/// Point `i` of series `s` as drawn: its value, 0 for a blank drawn as zero, `None` when nothing
/// is drawn there.
fn point_value(s: &deckcraft_model::chart::Series, i: usize, blanks: DispBlanks) -> Option<f64> {
    match s.values.get(i) {
        Some(Some(v)) => Some(*v),
        Some(None) if blanks == DispBlanks::Zero => Some(0.0),
        _ => None,
    }
}

/// One line through each run of points (smoothed when `smooth` and the run has over two points).
fn runs_path(runs: &[&[Point]], smooth: bool) -> BezPath {
    let mut p = BezPath::new();
    for run in runs {
        p.extend(if smooth && run.len() > 2 { smooth_path(run) } else { polyline(run) });
    }
    p
}

/// An area polygon per run of points, closed down to the baseline at `zero`.
fn area_to_baseline(runs: &[&[Point]], zero: f64) -> BezPath {
    let mut a = BezPath::new();
    for run in runs {
        if let (Some(l), Some(f)) = (run.last(), run.first()) {
            a.extend(polyline(run));
            a.line_to((l.x, zero));
            a.line_to((f.x, zero));
            a.close_path();
        }
    }
    a
}

fn polyline(pts: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    for (k, q) in pts.iter().enumerate() {
        if k == 0 {
            p.move_to(*q);
        } else {
            p.line_to(*q);
        }
    }
    p
}

/// A smoothed line (`c:smooth`) through `pts`: a Catmull-Rom spline as cubic Béziers, the curve
/// PowerPoint draws, passing through every point.
pub(crate) fn smooth_path(pts: &[Point]) -> BezPath {
    let mut p = BezPath::new();
    let Some(first) = pts.first() else { return p };
    p.move_to(*first);
    for k in 0..pts.len() - 1 {
        let p0 = pts[k.saturating_sub(1)];
        let (p1, p2) = (pts[k], pts[k + 1]);
        let p3 = pts[(k + 2).min(pts.len() - 1)];
        let c1 = p1 + (p2 - p0) / 6.0;
        let c2 = p2 - (p3 - p1) / 6.0;
        p.curve_to(c1, c2, p2);
    }
    p
}

/// A line series' colour: its line's own (where PowerPoint keeps it), else its fill's, else the
/// palette's.
pub(crate) fn series_line(ctx: &Ctx, c: &Chart, i: usize, s: &deckcraft_model::chart::Series) -> Rgba {
    match s.line.as_ref().and_then(|l| l.fill.as_ref()) {
        Some(Fill::Solid { color: cc }) => ctx.color(cc, None),
        _ => series_fill(ctx, c, i, Some(s)),
    }
}

/// A category label on two lines, split at its middle space or dash ("03.11.2025 - 09.11.2025").
fn split_label(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mid = chars.len() / 2;
    let best = chars.iter().enumerate().filter(|(_, c)| c.is_whitespace()).map(|(i, _)| i).min_by_key(|i| i.abs_diff(mid));
    match best {
        Some(i) if i > 0 && i + 1 < chars.len() => {
            let (a, b) = chars.split_at(i);
            format!("{}\n{}", a.iter().collect::<String>().trim_end(), b.iter().collect::<String>().trim_start())
        }
        _ => name.to_string(),
    }
}

pub(crate) struct LabelStyle {
    pub(crate) size: f64,
    pub(crate) align: Align,
    pub(crate) anchor: Anchor,
    pub(crate) col: Rgba,
    pub(crate) bold: bool,
}

pub(crate) fn label(ctx: &mut dyn Canvas, rctx: &Ctx, m: Affine, text: &str, r: Rect, style: LabelStyle) {
    label_with_axis(ctx, rctx, m, text, r, style, &Default::default());
}

pub(crate) fn label_with_axis(
    ctx: &mut dyn Canvas,
    rctx: &Ctx,
    m: Affine,
    text: &str,
    r: Rect,
    style: LabelStyle,
    axis: &deckcraft_model::chart::AxisLabelText,
) {
    let body = label_body(text, &style, axis);
    let tmp = Shape { text: Some(body.clone()), ..Default::default() };
    let angle = label_angle(axis);
    let m = if angle == 0.0 {
        m
    } else {
        let pivot = Point::new(
            match style.align {
                Align::Right => r.x1,
                Align::Left => r.x0,
                _ => r.center().x,
            },
            r.y0,
        );
        m * Affine::translate(pivot.to_vec2()) * Affine::rotate(angle.to_radians()) * Affine::translate(-pivot.to_vec2())
    };
    place_label(ctx, rctx, m, (tmp, body), r, axis_label_size(axis, style.size), angle != 0.0);
}

/// Lay out and draw (or hand to the text sink) a chart label's `body` in `r`; `em` is the first
/// line's size, for [`chart_text_lift`].
fn place_label(ctx: &mut dyn Canvas, rctx: &Ctx, m: Affine, (tmp, body): (Shape, TextBody), r: Rect, em: f64, no_shrink: bool) {
    let opts = deckcraft_text::Opts { rect: r, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink };
    let layout = deckcraft_text::layout(rctx, &tmp, &body, &opts);
    let lift = if TEXT_LIFT.with(std::cell::Cell::get) { chart_text_lift(layout.lines.first(), em * layout.font_scale) } else { 0.0 };
    let m = m * Affine::translate((0.0, -lift));
    let transform = crate::text_transform(m, r, layout.rotation);
    let unplaced = TEXT_SINK.with(|sink| match sink.try_borrow_mut().as_deref_mut() {
        Ok(Some(texts)) => {
            texts.push(crate::PlacedText { layout, transform, body, shape: None });
            None
        }
        _ => Some(layout),
    });
    if let Some(layout) = unplaced {
        crate::draw_layout(ctx, &layout, r, m);
    }
}

/// How far chart text sits above where the text layout puts it. Shape text takes a line box of
/// 1.2 x its size split at the font's ascent; PowerPoint places chart text (legend entries, axis
/// labels, titles, data labels) from the ascent+descent box without the line gap, one size tall,
/// split at the same point and centred where the full line box is centred. The baseline is then
/// higher by half the difference of the two boxes' asymmetries: `(a - d) / 2 x (1 - em / h)` for a
/// line of ascent `a`, descent `d` and height `h = a + d`. Measured on PowerPoint's PDF export of an
/// 18 pt Calibri column chart: value labels, category labels and legend entries all sit ~1 pt higher
/// than the full line box puts them.
fn chart_text_lift(line: Option<&deckcraft_text::LineInfo>, em: f64) -> f64 {
    let Some(l) = line else { return 0.0 };
    let (a, d) = (l.baseline - l.top, l.bottom - l.baseline);
    let h = a + d;
    let lift = if h > 0.0 && em.is_finite() && em > 0.0 { (a - d) / 2.0 * (1.0 - (em / h).min(1.0)) } else { 0.0 };
    if lift.is_finite() { lift.clamp(0.0, em) } else { 0.0 }
}

thread_local! {
    /// Whether chart text is lifted onto its ascent+descent box ([`chart_text_lift`]) while the
    /// chart being drawn is a flat one ([`TextLift`]).
    static TEXT_LIFT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Sets [`TEXT_LIFT`] for the chart being drawn and restores the previous value when dropped
/// (on every return path and when a panic unwinds, so a later chart starts clean).
struct TextLift(bool);

impl TextLift {
    fn set(on: bool) -> Self {
        Self(TEXT_LIFT.with(|t| t.replace(on)))
    }
}

impl Drop for TextLift {
    fn drop(&mut self) {
        TEXT_LIFT.with(|t| t.set(self.0));
    }
}

thread_local! {
    /// While [`placed_text`] runs, every chart label is recorded here instead of being drawn.
    static TEXT_SINK: std::cell::RefCell<Option<Vec<crate::PlacedText>>> = const { std::cell::RefCell::new(None) };
}

/// Every piece of text chart `c` draws in shape-local → slide `m` (frame `w`×`h`), laid out
/// exactly as [`draw`] lays it out, without drawing anything: for the PDF text layer and other
/// consumers of placed text. Only a 1×1 scratch context is used.
pub(crate) fn placed_text(rctx: &Ctx, c: &Chart, m: Affine, w: f64, h: f64) -> Vec<crate::PlacedText> {
    // A nested call (not expected) keeps the outer collection intact.
    let outer = TEXT_SINK.with(|sink| sink.try_borrow_mut().ok().map(|mut s| s.replace(Vec::new())));
    let Some(outer) = outer else { return Vec::new() };
    // Single-threaded: the chart may push blur layers (style shadows), which the
    // multi-threaded dispatcher does not support.
    let mut scratch = RenderContext::new_with(1, 1, vello_cpu::RenderSettings { num_threads: 0, ..Default::default() });
    draw(&mut scratch, rctx, c, m, w, h);
    TEXT_SINK.with(|sink| sink.try_borrow_mut().ok().map(|mut s| std::mem::replace(&mut *s, outer))).flatten().unwrap_or_default()
}

/// The size an axis's labels are drawn at: its own, else `base` (as [`label_body`] draws them).
fn axis_label_size(axis: &deckcraft_model::chart::AxisLabelText, base: f64) -> f64 {
    axis.size.filter(|v| v.is_finite()).map_or(base, |v| v.clamp(1.0, 400.0))
}

/// The text properties series `s`'s data labels are drawn with (`c:dLbls/c:txPr`): its own size,
/// weight, slant, colour and typeface; the rotation is kept in the model but not drawn.
pub(crate) fn data_label_text(s: &deckcraft_model::chart::Series) -> deckcraft_model::chart::AxisLabelText {
    deckcraft_model::chart::AxisLabelText { rotation: None, ..s.label_text.clone() }
}

fn label_angle(axis: &deckcraft_model::chart::AxisLabelText) -> f64 {
    axis.rotation.filter(|v| v.is_finite()).unwrap_or(0.0).clamp(-90.0, 90.0)
}

fn label_body(text: &str, style: &LabelStyle, axis: &deckcraft_model::chart::AxisLabelText) -> TextBody {
    let LabelStyle { size, align, anchor, col, bold } = *style;
    let mut body = TextBody::from_text(text);
    body.body.inset_l = Some(0.0);
    body.body.inset_r = Some(0.0);
    body.body.inset_t = Some(0.0);
    body.body.inset_b = Some(0.0);
    body.body.anchor = Some(anchor);
    body.body.wrap = Some(false);
    for p in &mut body.paragraphs {
        p.props.align = Some(align);
        p.props.bullet = Some(Bullet::None);
        p.props.margin_left = Some(0.0);
        p.props.indent = Some(0.0);
        for run in &mut p.runs {
            run.props.size = Some(axis_label_size(axis, size));
            run.props.bold = Some(axis.bold.unwrap_or(bold));
            run.props.italic = axis.italic;
            run.props.font = axis.typeface.clone();
            run.props.fill = Some(Fill::solid(axis.color.clone().unwrap_or_else(|| ColorRef::rgb(col))));
        }
    }
    body
}

/// A chart title drawn run by run ([`Chart::title_runs`]): its text body and each line's pitch.
struct TitleLines {
    body: TextBody,
    /// 1.2 x each line's largest run size.
    pitches: Vec<f64>,
}

/// The title's runs as a text body, one paragraph per line, each run at its own size, weight and
/// slant (else the title's), with the widest line's width. `None` when the title has no runs.
fn title_runs_body(rctx: &Ctx, c: &Chart, style: &LabelStyle) -> Option<(TitleLines, f64)> {
    if c.title_runs.is_empty() {
        return None;
    }
    let mut body = label_body("", style, &deckcraft_model::chart::AxisLabelText::default());
    let template = body.paragraphs.first().cloned().unwrap_or_default();
    body.paragraphs.clear();
    let mut pitches: Vec<f64> = Vec::new();
    for r in &c.title_runs {
        let size = r.size.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(style.size);
        // A line break inside a run (`a:br`) starts a new line as a new paragraph does.
        for (j, part) in r.text.split('\n').enumerate() {
            if body.paragraphs.is_empty() || r.new_paragraph && j == 0 || j > 0 {
                body.paragraphs.push(Paragraph { runs: vec![], ..template.clone() });
                pitches.push(0.0);
            }
            if let Some(pitch) = pitches.last_mut() {
                *pitch = pitch.max(size * 1.2);
            }
            if part.is_empty() {
                continue;
            }
            let mut run = deckcraft_model::text::Run::new(part);
            run.props.size = Some(size);
            run.props.bold = Some(r.bold.unwrap_or(style.bold));
            run.props.italic = r.italic.or(c.title_italic.filter(|i| *i));
            run.props.fill = Some(Fill::solid(ColorRef::rgb(style.col)));
            if let Some(p) = body.paragraphs.last_mut() {
                p.runs.push(run);
            }
        }
    }
    let tmp = Shape { text: Some(body.clone()), ..Default::default() };
    let opts = deckcraft_text::Opts {
        rect: Rect::new(0.0, 0.0, 100_000.0, 100_000.0),
        fields: &deckcraft_text::NoFields,
        prompt_color: None,
        no_shrink: true,
    };
    let wide = deckcraft_text::layout(rctx, &tmp, &body, &opts).content_width;
    Some((TitleLines { body, pitches }, wide))
}

/// Draw the chart title `t` from the top of `top` (its width is the chart's) and return how far
/// the plot area moves down for its band.
fn draw_title(ctx: &mut dyn Canvas, rctx: &Ctx, m: Affine, (c, t): (&Chart, &str), style: LabelStyle, top: Rect) -> f64 {
    let band = title_band(is_flat_pie(c));
    // Runs that differ in weight, slant or size: each paragraph one centred line of its own runs,
    // unless a line is wider than the chart (then the joined text in the title's one style).
    if let Some(pitch) = draw_title_runs(ctx, rctx, m, c, &style, top) {
        // The band grows by the lines' own pitches; the gap below keeps the title's factor.
        return pitch + style.size * (band - 1.2);
    }
    // Italic when its first run (else its paragraph defaults) says so.
    let title_text = deckcraft_model::chart::AxisLabelText { italic: c.title_italic.filter(|i| *i), ..Default::default() };
    let size = style.size;
    label_with_axis(ctx, rctx, m, t, Rect::new(top.x0, top.y0, top.x1, top.y0 + size * 1.3), style, &title_text);
    size * band
}

/// Draw a title whose runs differ in style ([`Chart::title_runs`]) from the top of `top` (its
/// width is the chart's) and return the sum of its line pitches; `None` (nothing drawn) when it has
/// no runs or a line is wider than the chart.
fn draw_title_runs(ctx: &mut dyn Canvas, rctx: &Ctx, m: Affine, c: &Chart, style: &LabelStyle, top: Rect) -> Option<f64> {
    let (lines, _) = title_runs_body(rctx, c, style).filter(|(_, wide)| *wide <= top.width())?;
    let pitch: f64 = lines.pitches.iter().sum();
    let r = Rect::new(top.x0, top.y0, top.x1, top.y0 + pitch * 1.3 / 1.2);
    let first = lines.pitches.first().map_or(style.size, |p| p / 1.2);
    let tmp = Shape { text: Some(lines.body.clone()), ..Default::default() };
    place_label(ctx, rctx, m, (tmp, lines.body), r, first, false);
    Some(pitch)
}

/// Measure the same unwrapped runs that are drawn, including resolved font faces.
pub(crate) fn axis_label_extent(rctx: &Ctx, text: &str, base: f64, axis: &deckcraft_model::chart::AxisLabelText) -> (f64, f64) {
    let body = label_body(text, &LabelStyle { size: base, align: Align::Left, anchor: Anchor::Top, col: Rgba::BLACK, bold: false }, axis);
    let tmp = Shape { text: Some(body.clone()), ..Default::default() };
    let layout = deckcraft_text::layout(
        rctx,
        &tmp,
        &body,
        &deckcraft_text::Opts {
            rect: Rect::new(0.0, 0.0, 100_000.0, 1000.0),
            fields: &deckcraft_text::NoFields,
            prompt_color: None,
            no_shrink: true,
        },
    );
    (layout.content_width, layout.content_height)
}

fn fmt_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 { format!("{}", v.round() as i64) } else { format!("{v:.1}") }
}

/// A scatter or bubble chart's value x axis (min, max, major unit): one scale over every series'
/// x values, from zero when they're all positive, with headroom above the data.
/// `None` for other charts and when there are no x values.
fn value_x_scale(c: &Chart, max_intervals: usize) -> Option<(f64, f64, f64)> {
    if c.series.is_empty() || !c.series.iter().all(|s| matches!(c.series_kind(s), ChartType::Scatter | ChartType::Bubble)) {
        return None;
    }
    let (lo, hi) = extent(c.series.iter().flat_map(|s| s.x_values.iter().flatten().copied()))?;
    Some(axis_scale(lo.min(0.0), hi, None, None, None, max_intervals, true))
}

/// A scatter or bubble chart's (x axis, y axis) scales as (min, max, major unit) for a plot area of
/// `plot` (points) with axis labels of `label_pt` points. `None` unless every series is scatter or bubble.
///
/// A scatter chart's axes take [`value_axis_max_intervals`] (the x axis as a horizontal value
/// axis). With bubbles, PowerPoint widens both automatic axes so the bubbles as drawn fit inside
/// the plot. This rule reproduces its automatic axes (measured on PDF exports with 12 and 18 pt
/// labels and several bubble scales, plot sizes and sign mixes):
///
/// - Bubbles are sized in plot points ([`bubble_diameter`]), so how far one reaches in data units
///   depends on the span the axis ends up with: each axis is chosen again from the reach its last
///   span gives until it stops changing.
/// - The y axis takes every shown bubble's drawn circle (its radius in points converted with the
///   axis' span over the plot height), Office's zero rule on that extent and 5 % headroom above it,
///   and allows one interval per 1.18 label heights up to 12. Limits and unit the file gives are kept.
/// - The x axis spans every bubble's reach and zero, with no further headroom (a bubble near zero
///   takes it below zero), and allows one interval per 3.5 label heights. A bubble reaches
///   `0.12 × f × bubbleScale/100` of the axis span past its centre, where `f` is its diameter over
///   the largest one's; the search starts from a generous first guess (each bubble reaching
///   `0.2 × f × bubbleScale/100` of the largest centre magnitude), as the measured axes are the
///   widest that fit.
///
/// A hidden negative bubble reaches nowhere.
pub(crate) fn xy_axis_scales(c: &Chart, plot: Rect, label_pt: f64) -> Option<((f64, f64, f64), (f64, f64, f64))> {
    let reach = bubble_reach(c);
    if reach.is_empty() {
        let x = value_x_scale(c, value_axis_max_intervals(plot.width(), label_pt, true))?;
        let y = c.axis_scale(false, value_axis_max_intervals(plot.height(), label_pt, false))?;
        return Some((x, y));
    }
    value_x_scale(c, 2)?;
    let x_intervals = (plot.width() / (label_pt * 3.5)).floor().clamp(2.0, 12.0) as usize;
    let (x_lo, x_hi) = extent(c.series.iter().flat_map(|s| s.x_values.iter().flatten().copied()))?;
    let scale = bubble_scale(c);
    let x_reach = |guess: f64| {
        let (mut lo, mut hi) = (x_lo.min(0.0), x_hi);
        for &(x, _, ratio) in &reach {
            let f = ratio * scale;
            lo = lo.min(x - f * guess);
            hi = hi.max(x + f * guess);
        }
        axis_scale(lo, hi, None, None, None, x_intervals, false)
    };
    let x_mag = x_lo.abs().max(x_hi.abs());
    let x = refine_scale(x_reach(BUBBLE_X_FIRST_GUESS * x_mag), |s| x_reach(BUBBLE_X_REACH * (s.1 - s.0)));

    let y_intervals = bubble_y_intervals(plot.height(), label_pt);
    let (y_lo, y_hi) = extent(c.series.iter().filter(|s| !c.on_secondary(s)).flat_map(|s| s.values.iter().flatten().copied())).unwrap_or((0.0, 0.0));
    let height = plot.height();
    let y_fit = |span: f64| {
        let per_pt = if height > 0.0 { span / height } else { 0.0 };
        let (mut lo, mut hi) = (y_lo, y_hi);
        for &(_, y, ratio) in &reach {
            let r = bubble_diameter(c, plot, ratio) / 2.0 * per_pt;
            lo = lo.min(y - r);
            hi = hi.max(y + r);
        }
        if hi > 0.0 {
            hi += (hi - lo) / 20.0;
        }
        axis_scale(lo, hi, c.y_min, c.y_max, c.y_major, y_intervals, false)
    };
    let first = axis_scale(y_lo, y_hi, c.y_min, c.y_max, c.y_major, y_intervals, true);
    let y = refine_scale(first, |s| y_fit(s.1 - s.0));
    Some((x, y))
}

/// Re-chooses an axis scale from the last one until it stops changing (at most a few rounds).
fn refine_scale(first: (f64, f64, f64), next: impl Fn((f64, f64, f64)) -> (f64, f64, f64)) -> (f64, f64, f64) {
    let mut scale = first;
    for _ in 0..8 {
        let n = next(scale);
        if n == scale {
            break;
        }
        scale = n;
    }
    scale
}

/// How many intervals a bubble chart's automatic y axis allows: one per 1.18 label heights less
/// one, as any vertical value axis, but up to 12 (a 288 pt axis with 18 pt labels draws -1..10 by 1).
fn bubble_y_intervals(axis_len: f64, label_pt: f64) -> usize {
    let n = axis_len / (label_pt * 1.18);
    if n.is_finite() && n > 0.0 { (n.floor() - 1.0).clamp(1.0, 12.0) as usize } else { value_axis_max_intervals(axis_len, label_pt, false) }
}

/// The (least, greatest) finite value; `None` without one.
fn extent(vals: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    vals.filter(|v| v.is_finite()).fold(None, |r, v| Some(r.map_or((v, v), |(a, b): (f64, f64)| (a.min(v), b.max(v)))))
}

/// How far a bubble reaches past its centre on the x axis, as a fraction of the axis span, for the
/// largest bubble at `c:bubbleScale` 100 (see [`xy_axis_scales`]).
const BUBBLE_X_REACH: f64 = 0.12;

/// The first guess of [`BUBBLE_X_REACH`]'s search: the largest bubble's reach as a fraction of the
/// largest x centre magnitude.
const BUBBLE_X_FIRST_GUESS: f64 = 0.2;

/// Every shown bubble with an x value on the primary axes: centre (x, y) and its diameter as a
/// fraction of the largest bubble's ([`bubble_size_ratio`]).
fn bubble_reach(c: &Chart) -> Vec<(f64, f64, f64)> {
    let max_size = largest_bubble_size(c);
    if max_size <= 0.0 {
        return vec![];
    }
    c.series
        .iter()
        .filter(|s| c.series_kind(s) == ChartType::Bubble && !c.on_secondary(s))
        .flat_map(|s| {
            s.sizes.iter().enumerate().filter_map(move |(i, size)| {
                let size = size.filter(|v| v.is_finite())?;
                if size <= 0.0 && !c.show_neg_bubbles {
                    return None;
                }
                let x = s.x_values.get(i).copied().flatten().filter(|v| v.is_finite())?;
                let y = s.values.get(i).copied().flatten().filter(|v| v.is_finite())?;
                Some((x, y, bubble_size_ratio(c, size, max_size)))
            })
        })
        .collect()
}

/// The plot box a scatter or bubble chart's axes are scaled for: the plot's width and the value
/// axis' length. The y axis depends only on the height, which the label gutters don't change, so
/// the scale chosen before the gutters is the one drawn.
fn xy_plot(width: f64, axis_len: f64) -> Rect {
    Rect::new(0.0, 0.0, width.max(0.0), axis_len.max(0.0))
}

/// The primary (linear) value axis' scale: a scatter or bubble chart's y axis from
/// [`xy_axis_scales`] (the bubbles widen it), else the chart's own automatic or fixed scale.
fn primary_value_scale(c: &Chart, xy: Rect, base: f64, horiz: bool, max_intervals: usize) -> (f64, f64, f64) {
    let pair = if horiz { None } else { xy_axis_scales(c, xy, base) };
    match pair {
        Some((_, y)) => y,
        None => c.axis_scale(false, max_intervals).unwrap_or_else(|| axis_scale(0.0, 1.0, None, None, None, max_intervals, true)),
    }
}

/// Where the legend goes for `c:legendPos`, and the plot area left over.
/// `size` is the legend block (width, height); the result is its top-left corner and the plot area.
/// `r` (also the OOXML default and the fallback for unknown values) and `l` are vertical stacks centred
/// on the area, `tr` is a vertical stack in the top-right corner, `t` and `b` are centred rows.
/// `gap` separates the legend from the plot area. An overlaid legend leaves the plot area as it was.
fn legend_layout(pos: &str, size: (f64, f64), area: Rect, gap: f64, overlay: bool) -> (Point, Rect) {
    let (lw, lh) = size;
    let cx = (area.x0 + area.x1) / 2.0;
    let cy = ((area.y0 + area.y1) / 2.0 - lh / 2.0).max(area.y0);
    let mut plot = area;
    let origin = match pos {
        "b" => {
            plot.y1 = area.y1 - lh - gap;
            Point::new(cx - lw / 2.0, area.y1 - lh)
        }
        "t" => {
            plot.y0 = area.y0 + lh + gap;
            Point::new(cx - lw / 2.0, area.y0)
        }
        "l" => {
            plot.x0 = area.x0 + lw + gap;
            Point::new(area.x0, cy)
        }
        "tr" => {
            plot.x1 = area.x1 - lw - gap;
            Point::new(area.x1 - lw, area.y0)
        }
        _ => {
            plot.x1 = area.x1 - lw - gap;
            Point::new(area.x1 - lw, cy)
        }
    };
    (origin, if overlay { area } else { plot })
}

/// An axis span to divide by: the span itself when positive, else 1 (no absolute floor, so tiny data keeps its scale).
pub(crate) fn positive_span(s: f64) -> f64 {
    if s > 0.0 && s.is_finite() { s } else { 1.0 }
}

/// The tick values of an axis (min, max, major step), one per step (at most 51).
fn axis_ticks((lo, hi, st): (f64, f64, f64)) -> impl Iterator<Item = f64> {
    let n = if st > 0.0 { (((hi - lo) / st).round() as i64).clamp(1, 50) } else { 1 };
    (0..=n).map(move |k| lo + k as f64 * st)
}

/// Most category-by-series cells one chart draws: Excel's 255 series x 32,000 points per series
/// (8,160,000); ordinary charts hold a few hundred.
const MAX_CHART_CELLS: usize = 255 * 32_000;

/// Whether the independent category and series lists make the drawing loops multiply past the budget.
fn over_cell_budget(c: &Chart) -> bool {
    let ncat = c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0));
    cells_over_budget(ncat, c.series.len())
}

fn cells_over_budget(categories: usize, series: usize) -> bool {
    categories.saturating_mul(series.max(1)) > MAX_CHART_CELLS
}

pub fn draw(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, w: f64, h: f64) {
    if over_cell_budget(c) {
        return;
    }
    let local = c.theme_override.as_ref().and_then(|t| t.colors.as_ref()).map(|colors| {
        let mut local = rctx.clone();
        local.color_override = Some(colors.clone());
        local
    });
    let rctx = local.as_ref().unwrap_or(rctx);
    match c.kind {
        // Histograms and Pareto charts are drawn as the column (and line) chart of their bins.
        ChartType::Histogram | ChartType::Pareto => {
            draw_inner(ctx, rctx, &c.histogram_view(), ChartFrame { transform: m, width: w, height: h, boxes: None })
        }
        ChartType::BoxWhisker => {
            let (view, boxes) = crate::chartex::box_view(c);
            draw_inner(ctx, rctx, &view, ChartFrame { transform: m, width: w, height: h, boxes: Some(&boxes) });
        }
        _ => draw_inner(ctx, rctx, c, ChartFrame { transform: m, width: w, height: h, boxes: None }),
    }
    chart_outline(ctx, rctx, c, m, w, h);
}

/// The chart area's outline (`c:chartSpace/c:spPr/a:ln`) where it has a solid colour, centred on
/// the area's edge as a shape's outline is (0.75 pt when the file gives no width).
fn chart_outline(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, w: f64, h: f64) {
    let Some(l) = &c.chart_line else { return };
    let Some(Fill::Solid { color: cc }) = &l.fill else { return };
    let lw = l.width.filter(|v| v.is_finite()).unwrap_or(0.75).clamp(0.0, 20.0);
    if lw <= 0.0 {
        return;
    }
    ctx.set_transform(m);
    ctx.set_paint(color(rctx.color(cc, None), 1.0));
    let frame = Rect::new(0.0, 0.0, w, h).to_path(0.1);
    ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(lw), line_dash(Some(l)), &frame));
    ctx.stroke_path(&frame);
}

struct ChartFrame<'a> {
    transform: Affine,
    width: f64,
    height: f64,
    boxes: Option<&'a crate::chartex::Boxes>,
}

/// PowerPoint's default chart text colour: `tx1` with `lumMod` 65000 and `lumOff` 35000, which
/// is 595959 on a light theme and a light grey on a dark one.
pub fn default_text_color() -> ColorRef {
    use deckcraft_color::ColorTransform;
    ColorRef::scheme(SchemeSlot::Tx1).with(ColorTransform::LumMod(65000)).with(ColorTransform::LumOff(35000))
}

/// The line PowerPoint draws for gridlines and axes of an imported chart that gives them no
/// formatting of their own: 868686 at 0.75 pt.
pub(crate) const IMPLICIT_LINE: (Rgba, f64) = (Rgba::rgb(0x86, 0x86, 0x86), 0.75);

/// Length in points of the value axis' implicit outside tick marks.
pub(crate) const IMPLICIT_TICK: f64 = 5.5;

/// How a chart line is stroked: colour, width in points and the line's dash (`a:prstDash` /
/// `a:custDash`, ECMA-376 Part 1 §20.1.8.48 and §20.1.8.21), if any.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ChartPen<'a> {
    pub col: Rgba,
    pub width: f64,
    pub dash: Option<&'a deckcraft_model::style::Dash>,
}

impl From<(Rgba, f64)> for ChartPen<'_> {
    fn from((col, width): (Rgba, f64)) -> Self {
        ChartPen { col, width, dash: None }
    }
}

/// A line's dash, unless it is solid.
pub(crate) fn line_dash(line: Option<&deckcraft_model::Line>) -> Option<&deckcraft_model::style::Dash> {
    line.and_then(|l| l.dash.as_ref()).filter(|d| !d.pattern().is_empty())
}

/// `sk` dashed with `dash` along `path`, as a shape's line is (`stroke.rs`): the pattern's
/// lengths are multiples of the line width, round caps sit inside each dash, and square caps
/// end each dash flat. Each sub-path starts at the pattern's start.
pub(crate) fn dashed_stroke(sk: kurbo::Stroke, dash: Option<&deckcraft_model::style::Dash>, path: &BezPath) -> kurbo::Stroke {
    let Some(d) = dash else { return sk };
    let w = sk.width;
    let pat: Vec<f64> = d.pattern().iter().map(|v| v * w.max(0.75)).collect();
    let pat = crate::stroke::limit_dash_count(path, crate::stroke::dash_with_caps(pat, sk.start_cap, w));
    if pat.is_empty() || !pat.iter().all(|v| v.is_finite() && *v > 0.0) {
        return sk;
    }
    let sk = if sk.start_cap == kurbo::Cap::Square { sk.with_caps(kurbo::Cap::Butt) } else { sk };
    sk.with_dashes(0.0, pat)
}

/// A series line's stroke `sk` dashed with the series' `a:ln` dash, if it has one. A dashed line
/// takes the line's own cap (`a:ln cap`) when it gives one; a solid line keeps `sk` as it is.
pub(crate) fn series_line_stroke(line: Option<&deckcraft_model::Line>, sk: kurbo::Stroke, path: &BezPath) -> kurbo::Stroke {
    use deckcraft_model::style::LineCap;
    let Some(dash) = line_dash(line) else { return sk };
    let sk = match line.and_then(|l| l.cap) {
        Some(LineCap::Flat) => sk.with_caps(kurbo::Cap::Butt),
        Some(LineCap::Round) => sk.with_caps(kurbo::Cap::Round),
        Some(LineCap::Square) => sk.with_caps(kurbo::Cap::Square),
        None => sk,
    };
    dashed_stroke(sk, Some(dash), path)
}

/// A chart line's colour and width: the file's own (`None` when it has `a:noFill`), else
/// `fallback`. A line without a fill of its own takes the fallback's colour.
pub(crate) fn chart_line<'a>(ctx: &Ctx, line: Option<&'a deckcraft_model::Line>, fallback: (Rgba, f64)) -> Option<ChartPen<'a>> {
    let Some(l) = line else { return Some(fallback.into()) };
    let col = match &l.fill {
        Some(Fill::None) => return None,
        Some(Fill::Solid { color: cc }) => ctx.color(cc, None),
        Some(Fill::Gradient(g)) => g.stops.first().map_or(fallback.0, |s| ctx.color(&s.color, None)),
        _ => fallback.0,
    };
    let width = l.width.filter(|w| w.is_finite()).unwrap_or(fallback.1).clamp(0.25, 20.0);
    Some(ChartPen { col, width, dash: line_dash(Some(l)) })
}

/// Strokes gridlines or axis lines. Under an unrotated transform each horizontal or vertical
/// segment is moved by under a pixel so its edges fall on device pixels: crisp lines, as
/// PowerPoint draws them, rather than half-covered pixel rows either side. A dashed line starts
/// its pattern afresh at each segment.
pub(crate) fn stroke_chart_line<'a>(ctx: &mut dyn Canvas, m: Affine, path: &BezPath, pen: impl Into<ChartPen<'a>>) {
    let ChartPen { col, width, dash } = pen.into();
    let [a, b, c, d, e, f] = m.as_coeffs();
    let mut snapped = BezPath::new();
    if b == 0.0 && c == 0.0 && a != 0.0 && d != 0.0 {
        // A device coordinate whose stroke of device width `dw` starts on a pixel edge.
        let snap = |v: f64, scale: f64, offset: f64| {
            let dw = (width * scale).abs();
            let dev = scale * v + offset;
            let out = ((dev - dw / 2.0).round() + dw / 2.0 - offset) / scale;
            if out.is_finite() { out } else { v }
        };
        let mut start = Point::ZERO;
        for el in path.elements() {
            match *el {
                kurbo::PathEl::MoveTo(p) => start = p,
                kurbo::PathEl::LineTo(p) if p.y == start.y => {
                    let y = snap(p.y, d, f);
                    snapped.move_to((start.x, y));
                    snapped.line_to((p.x, y));
                    start = p;
                }
                kurbo::PathEl::LineTo(p) if p.x == start.x => {
                    let x = snap(p.x, a, e);
                    snapped.move_to((x, start.y));
                    snapped.line_to((x, p.y));
                    start = p;
                }
                kurbo::PathEl::LineTo(p) => {
                    snapped.move_to(start);
                    snapped.line_to(p);
                    start = p;
                }
                _ => {}
            }
        }
    } else {
        snapped = path.clone();
    }
    ctx.set_transform(m);
    ctx.set_paint(color(col, 1.0));
    ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(width), dash, &snapped));
    ctx.stroke_path(&snapped);
}

fn draw_inner(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, frame: ChartFrame<'_>) {
    let ChartFrame { transform: m, width: w, height: h, boxes } = frame;
    // Text without a colour of its own takes PowerPoint's default, the theme's text colour at
    // lumMod 65 % / lumOff 35 % (595959 on a light theme, light grey on a dark one), so a chart
    // on a dark theme is readable (a fixed grey used to vanish there). An imported chart whose
    // text has no colour gets plain `tx1`, as PowerPoint draws it.
    let implicit = c.implicit_format;
    let default_text = if implicit { ColorRef::scheme(SchemeSlot::Tx1) } else { default_text_color() };
    let text_col = rctx.color(c.text_color.as_ref().unwrap_or(&default_text), None);
    let grid_line = chart_line(rctx, c.gridline_line.as_ref(), if implicit { IMPLICIT_LINE } else { (Rgba::rgb(0xD9, 0xD9, 0xD9), 0.75) });
    let minor_line = chart_line(rctx, c.minor_gridline_line.as_ref(), if implicit { IMPLICIT_LINE } else { (Rgba::rgb(0xF2, 0xF2, 0xF2), 0.75) });
    if let Some(f) = &c.chart_fill {
        crate::paint::fill_path(
            ctx,
            rctx,
            f,
            None,
            &Rect::new(0.0, 0.0, w, h).to_path(0.1),
            Rect::new(0.0, 0.0, w, h),
            m,
            deckcraft_geom::preset::FillMode::Norm,
            1.0,
            rctx.pres,
        );
    }
    // The file's text sizes when it has them (PowerPoint draws chart text at them); otherwise a size
    // that suits the chart.
    // An Office 2016 chart's style part gives the defaults the chart itself leaves unset.
    let style = &c.style_text_sizes;
    let text_size_given = c.text_size.or(style.labels()).is_some();
    let base = c.text_size.or(style.labels()).unwrap_or_else(|| (h.min(w) / 22.0).clamp(7.0, 18.0));
    // A title without a size of its own is drawn, as PowerPoint draws it, at 1.2 times the whole
    // chart's text size, else at 18 pt; and bold unless the file says otherwise.
    let title_size = c.title_size.or(style.title).unwrap_or_else(|| c.chart_text_size.map_or(18.0, |s| s * 1.2));
    let title_bold = c.title_bold.unwrap_or(true);
    let pie = matches!(c.kind, ChartType::Pie | ChartType::Doughnut);
    let flat_pie = is_flat_pie(c);
    let pie3d_right = is_pie3d_right(c);
    let ChartKinds { bar_kind, horiz, chart3d } = chart_kinds(c, boxes.is_some());
    // The measured layout's bands are multiples of the text size PowerPoint used. A chart that gives
    // none but draws axis labels (sized by our own estimate from the frame) keeps the older inset; one
    // that draws no axis labels takes the measured padding, which doesn't depend on the text.
    let sized = c.text_size.or(style.labels()).or(c.chart_text_size).is_some();
    let axis_text = !c.y_hidden || (!c.x_hidden && category_names(c).iter().any(|n| !n.is_empty()));
    // A waterfall, or a box & whisker chart (drawn as the column chart of its boxes), takes
    // PowerPoint's measured padding whatever its text size.
    let chart_ex = c.kind == ChartType::Waterfall || boxes.is_some();
    let (mut area, auto) = start_area(c, pie || chart3d || (!sized && axis_text && !chart_ex), chart_ex, w, h);
    // Flat charts take the ascent+descent text box ([`chart_text_lift`]); 3-D charts and chartex
    // charts (waterfall, box & whisker) keep the positions measured against PowerPoint for them.
    let _lift = TextLift::set(!chart3d && !chart_ex && c.view3d.is_none());
    if let Some(t) = &c.title {
        // PowerPoint draws a flat chart's automatically placed title lower in its band than the
        // band's top: its ink sits 0.135 x the title size below (2.5 pt at 18 pt and 18.62 pt
        // Calibri, measured on its PDF export). Only the text moves; the band below keeps its height.
        let title_top = area.y0 + title_size * auto_title_drop(c, chart_ex);
        // The title's own colour (its rich text or `c:txPr`), else the chart's text colour.
        let title_col = c.title_color.as_ref().map_or(text_col, |tc| rctx.color(tc, None));
        let (align, top) = title_place(c, w, h, title_top);
        let style = LabelStyle { size: title_size, align, anchor: Anchor::Top, col: title_col, bold: title_bold };
        area.y0 += draw_title(ctx, rctx, m, (c, t), style, top);
    }
    // A chart (or the view drawn for it) with no series: PowerPoint draws only the chart area's
    // own fill, outline and an explicit title; no plot area, axes, gridlines, legend or data table.
    if c.series.is_empty() {
        return;
    }
    // Legend placed by `c:legendPos`.
    let waterfall = c.kind == ChartType::Waterfall;
    // Each legend entry: its name, its key's paint and the key's outline.
    let legend_items = build_legend_items(rctx, c, pie, waterfall);
    area = draw_legend(
        ctx,
        &LegendDraw {
            rctx,
            chart: c,
            transform: m,
            items: &legend_items,
            // The legend's own text size (`c:legend/c:txPr`) sizes its entries, keys and block.
            base: c.legend_text_size.filter(|v| v.is_finite() && *v > 0.0).map_or(base, |v| v.min(400.0)),
            text_color: text_col,
            width: w,
            height: h,
            // A flat pie whose text size comes from the file sizes its legend from the measured text
            // too: PowerPoint ends the widest entry's text at the chart's inner margin and leaves
            // the plot the gap beside it (measured with 18 pt Calibri entries, style 18 or 2).
            measured: auto || ((flat_pie || pie3d_right) && text_size_given),
            hug_right: flat_pie || pie3d_right,
            hug_text: chart3d,
            plot_to_keys: pie3d_right,
        },
        area,
    );
    area = pie3d_box(pie3d_right, area, c.title.is_some().then_some(title_size), h);
    // A manual plot rectangle: the area itself, or (the inner target of a chart with axes) the plot
    // inside the axes, with the tick labels and axis titles outside it.
    let (manual_area, manual_plot) = manual_plot_layout(c, w, h, pie || chart3d || draws_without_axes(c.kind));
    area = manual_area.unwrap_or(area);
    if pie {
        // An automatic layout leaves a flat pie's data labels room round the circle.
        let area = pie_label_room(c, area, w, manual_area.is_some());
        let legend_size = c.legend_text_size.filter(|v| v.is_finite() && *v > 0.0).map_or(base, |v| v.min(400.0));
        let area = pie_row_legend_room(c, area, h, manual_area.is_some(), title_size, legend_size);
        draw_pie(ctx, rctx, c, m, (area, (w, h)), base, text_col);
        return;
    }
    if matches!(c.kind, ChartType::Funnel | ChartType::Treemap | ChartType::Sunburst | ChartType::RegionMap) {
        crate::chartex::draw(ctx, rctx, c, m, area, base, text_col);
        return;
    }
    if matches!(c.kind, ChartType::Radar | ChartType::RadarMarkers | ChartType::FilledRadar) {
        draw_radar(ctx, rctx, c, m, (area, auto, !legend_items.is_empty()), base, text_col);
        return;
    }
    let titles = AxisTitleDrawing { chart: c, transform: m, base, text_color: text_col, horiz };
    area = draw_axis_titles_beside(ctx, rctx, &titles, area, manual_plot);
    if chart3d || c.kind == ChartType::Surface {
        draw_boxed(ctx, rctx, c, m, area, base, text_col);
        return;
    }
    // As many major units as the value axis has room for labels (PowerPoint's automatic unit).
    // Each axis's labels at its own size (an axis without one takes `base`).
    let (cat_pt, val_pt) = (axis_label_size(&c.cat_label_text, base), axis_label_size(&c.val_label_text, base));
    // A vertical axis's top label is centred on the plot's top, so half of it takes room too.
    let top_label = if auto && !c.y_hidden { val_pt * VALUE_LABEL_HALF_HEIGHT } else { 0.0 };
    // A horizontal value axis' labels are centred on the plot's left and right edges, so its
    // length is the plot's width, laid out as below (the category gutter doesn't depend on the scale).
    let axis_len = match manual_plot {
        Some(plot) => plot_value_extent(plot, horiz),
        None => auto_value_axis_len(rctx, c, GutterLayout { area, base, horiz, auto }, (cat_pt, top_label)),
    };
    let manual = manual_area.is_some() || manual_plot.is_some();
    let (scales, axis_len, xy_inside) = fitted_value_layout(rctx, c, (axis_len, val_pt, manual), GutterLayout { area, base, horiz, auto });
    let mid_cross = xy_inside.mid_cross(c, &scales, auto && !manual);
    let ncat = c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0)).max(1);
    // Forecast reserves empty category slots so the line can run past the data. Charts with no
    // forecast keep the old band.
    // A date axis is a time scale: one slot per base unit from the first date to the last.
    let (dates, (back, fwd), nspan) = category_span(c, boxes.is_none(), ncat);
    // Crossing at the categories (`midCat`), a line or area chart's first and last categories sit
    // on the plot's edges: `bands` gaps between them, and every slot half a band earlier.
    let (bands, offset) = midcat_bands(c, nspan);
    let ValueLayout { log, scale: (min, max, step), ticks: primary_ticks, second, gutters: (gutter, gutter_r), crossing } = scales;
    let CategoryCrossing { cross_e, labels_moved, labels_top } = crossing;
    let to_e = |v: f64| match log {
        Some((b, _)) => v.max(f64::MIN_POSITIVE).log(b).max(min - 1.0),
        None => v,
    };
    let no_levels = labels_moved || dates.is_some() || c.x_hidden;
    let gutter = if xy_inside.y_labels { base * XY_INSIDE_LEFT_INSET } else { gutter };
    let plot = category_band_plot(
        c,
        plot_rect(area, (gutter, gutter_r), base, (horiz, labels_top, auto), (c.x_hidden, c.y_hidden)),
        area,
        base,
        (horiz, labels_top, mid_cross),
    );
    let labels = CategoryLabelFit { dates: dates.as_ref(), horiz, bands, base };
    // The end labels of a `midCat` axis, centred on the plot's edges, stay inside the chart: the
    // plot narrows.
    let narrow = offset > 0.0 && auto && !c.x_hidden && !horiz;
    let (plot, mut names, (date_ticks, label_units), cat_text) = labels.place(rctx, c, plot, narrow.then_some(area));
    let reserve_bottom = (!horiz && !labels_top && !mid_cross && !c.x_hidden).then(|| under_plot_label_gap(base, auto, cat_label_shift(c, base)));
    // Automatic slanted labels that would crowd the plot are cut with an ellipsis.
    let auto_slant = auto && dates.is_none() && c.cat_label_text.rotation.is_none() && label_angle(&cat_text) != 0.0;
    let label_cap =
        reserve_bottom.filter(|_| auto_slant).and_then(|gap| ellipsize_slanted_labels(rctx, &mut names, &cat_text, (plot, area), base, gap));
    let plot = axis_label_plot(rctx, &names, &cat_text, plot, area, base, reserve_bottom.map(|gap| (gap, label_cap)));
    // A multi-level category axis: its bands take the room the labels had.
    let (plot, levels) = if no_levels { (plot, None) } else { crate::chart_levels::fit(rctx, c, (plot, area), base, horiz, bands) };
    let (plot, x2scale, top_x2) = secondary_x_layout(rctx, c, plot, area, base, horiz);
    let plot = value_label_overhang(rctx, c, plot, area, (min, max), base, horiz && auto && !c.y_hidden && manual_plot.is_none());
    let plot = manual_plot.unwrap_or(plot);
    if let Some(f) = &c.plot_fill {
        crate::paint::fill_path(ctx, rctx, f, None, &plot.to_path(0.1), plot, m, deckcraft_geom::preset::FillMode::Norm, 1.0, rctx.pres);
    }
    let span = positive_span(max - min);
    // Values past the axis limits (fixed ones, or zero on an axis that starts above it) stop at
    // the plot's edge.
    // A reversed axis (`maxMin`) runs from its maximum at the top (or left) down.
    let to_pos = |e: f64| {
        let t = (e - min) / span;
        let t = if c.y_reversed { 1.0 - t } else { t };
        if horiz { plot.x0 + t * plot.width() } else { plot.y1 - t * plot.height() }
    };
    let to_v = |v: f64| to_pos(to_e(v).max(min).min(max));
    // A series' value as a position on its own axis.
    let to_axis = |sec: bool, v: f64| match (sec, second) {
        (true, Some((min2, max2, _))) => {
            let t = (v.max(min2).min(max2) - min2) / positive_span(max2 - min2);
            plot.y1 - if c.y2_reversed { 1.0 - t } else { t } * plot.height()
        }
        _ => to_v(v),
    };
    // The category axis line.
    let cross = to_pos(cross_e);
    // Scatter and bubble charts have a value x axis: one scale over every series' x values, with its
    // own tick labels in place of category names.
    let xscale = if horiz { None } else { xy_axis_scales(c, xy_plot(plot.width(), axis_len), base).map(|(x, _)| x) };
    let to_x = |v: f64| xscale.or(x2scale).map(|(lo, hi, _)| plot.x0 + (v - lo) / positive_span(hi - lo) * plot.width());
    // A scatter chart's vertical axis line, where it meets the X axis.
    let val_x = value_axis_x(c, xscale, plot);
    let grid_drawing = GridlineDrawing {
        rctx,
        chart: c,
        transform: m,
        area,
        plot,
        horiz,
        base,
        text_color: text_col,
        label_gap: base * if auto { VALUE_LABEL_GAP } else { 0.4 },
        label_x: if xy_inside.y_labels { val_x } else { plot.x0 },
        under_gap: value_label_under_gap(base, auto),
        grid_line,
        minor_line,
        min,
        max,
        step,
        log,
        primary_ticks: &primary_ticks,
        second,
        to_v: &to_v,
        to_axis: &to_axis,
    };
    draw_gridlines(ctx, &grid_drawing);
    let band = if horiz { plot.height() / bands } else { plot.width() / bands };
    // Where category `i`'s band starts along its axis: left to right, or bottom to top on a
    // horizontal bar chart, unless the axis is reversed. The forecast's empty slots stay on
    // their own side of the data.
    let backwards = horiz != c.cat_reversed;
    let slots = CategorySlots { dates: dates.as_ref(), date_ticks: &date_ticks, ncat, pad: (back, fwd), nspan, backwards, offset };
    let slot = |i: usize| slots.slot(i);
    let label_slot = |k: usize| slots.label_slot(k);
    let label_y = if labels_moved || xy_inside.x_labels { cross } else { plot.y1 };
    let category_drawing = CategoryLabelDrawing {
        rctx,
        chart: c,
        transform: m,
        area,
        plot,
        horiz,
        band,
        label_band: band * label_units,
        slot: &label_slot,
        xscale,
        base,
        text_color: text_col,
        axis_y: label_y,
        above: labels_top,
        auto,
        names: &names,
        label_text: &cat_text,
        levels: levels.as_ref(),
        side_gap: category_side_gap(c, auto, horiz, base),
    };

    draw_category_gridlines(
        ctx,
        &CategoryGridlines {
            rctx,
            chart: c,
            transform: m,
            plot,
            horiz,
            band,
            nspan,
            offset,
            date_ticks: dates.as_ref().map(|_| date_ticks.as_slice()),
            backwards,
            xscale,
            implicit,
        },
    );
    if let Some(b) = boxes {
        crate::chartex::draw_boxes(ctx, rctx, c, b, m, plot, band, horiz, &to_v);
        draw_value_labels(ctx, &grid_drawing);
        draw_category_labels(ctx, &category_drawing);
        return;
    }
    let zero = match log {
        Some((b, _)) => to_v(b.powf(min)),
        None => to_v(clamp_soft(0.0, min, max)),
    };
    // Error bars, drawn over every series: (position across the value axis, from, to, cap length, cap).
    let mut err_marks = draw_bars(
        ctx,
        &BarDrawing {
            rctx,
            chart: c,
            transform: m,
            plot,
            band,
            horiz,
            ncat,
            bar_kind,
            waterfall,
            slot: &slot,
            to_v: &to_v,
            to_axis: &to_axis,
            base,
            text_color: text_col,
            frame: (w, h),
        },
    );
    // A stock chart's high-low lines and up/down bars (or close dashes) stand in for its series.
    if c.kind == ChartType::Stock {
        for i in 0..ncat {
            crate::radar::stock_marks(ctx, rctx, c, m, plot.x0 + band * (i as f64 + 0.5), band, i, &|v| to_axis(false, v));
        }
    }
    draw_lines(
        ctx,
        &mut LineDrawing {
            chart: c,
            rctx,
            transform: m,
            plot,
            category_count: ncat,
            band,
            slot: &slot,
            to_x: &to_x,
            to_axis: &to_axis,
            zero,
            base,
            text_color: text_col,
            error_marks: &mut err_marks,
            frame: (w, h),
        },
    );
    // A category position (0-based, fractional) as a slot, the way `slot` places the bars.
    let slot_at = |x: f64| if backwards { ncat as f64 - 1.0 - x + fwd } else { x + back } - offset;
    draw_trendlines(ctx, rctx, c, m, TrendlineLayout { plot, band, slot: &slot_at, xscale, ncat, horiz, base, text_col, to_axis: &to_axis });
    if !err_marks.is_empty() {
        let mut p = BezPath::new();
        for &(mid, a, b, cap, end_cap) in &err_marks {
            // A horizontal bar chart's error bars run across, its value axis being horizontal.
            let pt = |along: f64, across: f64| if horiz { Point::new(along, across) } else { Point::new(across, along) };
            p.move_to(pt(a, mid));
            p.line_to(pt(b, mid));
            if end_cap {
                for e in [a, b] {
                    p.move_to(pt(e, mid - cap));
                    p.line_to(pt(e, mid + cap));
                }
            }
        }
        ctx.set_transform(m);
        ctx.set_paint(color(text_col, 1.0));
        ctx.set_stroke(kurbo::Stroke::new(0.75));
        ctx.stroke_path(&p);
    }
    draw_axis_lines(
        ctx,
        rctx,
        c,
        m,
        AxisLines {
            plot,
            horiz,
            cross,
            val_x,
            primary_ticks: &primary_ticks,
            to_v: &to_v,
            band,
            nspan,
            offset,
            date_step: dates.as_ref().map(|_| label_units),
            xscale,
            to_x: &to_x,
        },
    );
    draw_value_labels(ctx, &grid_drawing);
    draw_category_labels(ctx, &category_drawing);
    if let Some(sc) = x2scale.filter(|_| top_x2) {
        draw_top_value_labels(ctx, rctx, c, m, plot, sc, base, text_col);
    }
}

/// A combo chart's scatter on the secondary axes: its horizontal value axis' scale, and the plot
/// with room for that axis' labels when it is shown on top (a label row above the plot). Returns
/// (plot, scale, labels on top).
fn secondary_x_layout(rctx: &Ctx, c: &Chart, plot: Rect, area: Rect, base: f64, horiz: bool) -> (Rect, Option<(f64, f64, f64)>, bool) {
    if horiz {
        return (plot, None, false);
    }
    let top = c.x2_axis.as_ref().is_some_and(|a| a.top && !a.hidden);
    let plot = if top { Rect::new(plot.x0, (plot.y0 + base * TOP_VALUE_AXIS_BAND).min(plot.y1 - 1.0), plot.x1, plot.y1) } else { plot };
    // One interval per 3.5 label heights at most (as a bubble chart's x axis: 1..4 gives 0..5 by 1
    // across a 346 pt plot with 12 pt labels).
    let scale = c.secondary_x_scale((plot.width() / (base * 3.5)).floor().clamp(2.0, 12.0) as usize);
    match scale.filter(|_| top) {
        Some(sc) => (top_label_overhang(rctx, c, plot, area, sc, base), scale, true),
        None => (plot, scale, false),
    }
}

/// The plot narrowed so the top x axis' first and last labels, centred on its ends, stay inside
/// `area` (PowerPoint pulls the plot's right edge in by half the last label's width).
fn top_label_overhang(rctx: &Ctx, c: &Chart, plot: Rect, area: Rect, sc: (f64, f64, f64), base: f64) -> Rect {
    let half = |v: f64| axis_label_extent(rctx, &fmt_num(v), base, &c.cat_label_text).0 / 2.0;
    let x0 = plot.x0.max(area.x0 + half(sc.0));
    let x1 = plot.x1.min(area.x1 - half(sc.1)).max(x0 + 1.0);
    Rect::new(x0, plot.y0, x1, plot.y1)
}

/// Keep the primary horizontal value-axis endpoint labels inside the chart area. The value scale
/// has already been selected, so this changes only the plot geometry, not its tick values.
fn value_label_overhang(rctx: &Ctx, c: &Chart, plot: Rect, area: Rect, (min, max): (f64, f64), base: f64, enabled: bool) -> Rect {
    if !enabled {
        return plot;
    }
    let half = |v: f64| axis_label_extent(rctx, &c.axis_label(false, v), base, &c.val_label_text).0 / 2.0;
    let (left, right) = if c.y_reversed { (max, min) } else { (min, max) };
    let x0 = plot.x0.max(area.x0 + half(left));
    let x1 = plot.x1.min(area.x1 - half(right)).max(x0 + 1.0);
    Rect::new(x0, plot.y0, x1, plot.y1)
}

/// A combo chart's top secondary x axis labels: centred above their positions, a row above the plot
/// (label centres 1.2 em above its top, as measured on PowerPoint with 12 pt text).
#[allow(clippy::too_many_arguments)]
fn draw_top_value_labels(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, plot: Rect, sc: (f64, f64, f64), base: f64, col: Rgba) {
    let mid = plot.y0 - base * 1.2;
    for v in axis_ticks(sc) {
        let pos = plot.x0 + (v - sc.0) / positive_span(sc.1 - sc.0) * plot.width();
        label_with_axis(
            ctx,
            rctx,
            m,
            &fmt_num(v),
            Rect::new(pos - 30.0, mid - base, pos + 30.0, mid + base),
            LabelStyle { size: base, align: Align::Center, anchor: Anchor::Middle, col, bold: false },
            &c.cat_label_text,
        );
    }
}

/// The category axis' date layout (when it is a time scale), its forecast padding and the number
/// of bands it holds: one per base unit on a date axis, else one per category plus the forecast's.
fn category_span(c: &Chart, date_ok: bool, ncat: usize) -> (Option<crate::chart_date::DateAxisLayout>, (f64, f64), f64) {
    match crate::chart_date::DateAxisLayout::of(c).filter(|_| date_ok) {
        Some(d) => {
            let n = d.units as f64;
            (Some(d), (0.0, 0.0), n)
        }
        None => {
            let (back, fwd) = forecast_pad(c);
            (None, (back, fwd), ncat as f64 + back + fwd)
        }
    }
}

/// On a date axis the labels are the major ticks, a time step apart, not one per category:
/// replaces `names` with the tick labels and gives the ticks' base-unit offsets and spacing.
/// Without a date axis the names stay, one per category band.
fn date_axis_labels(
    rctx: &Ctx,
    c: &Chart,
    dates: Option<&crate::chart_date::DateAxisLayout>,
    (plot, horiz, nspan, base): (Rect, bool, f64, f64),
    names: &mut Vec<String>,
) -> (Vec<f64>, f64) {
    let Some(d) = dates else { return (vec![], 1.0) };
    let unit_pt = if horiz { plot.height() } else { plot.width() } / nspan;
    let widest = names.iter().map(|n| axis_label_extent(rctx, n, base, &c.cat_label_text).0).fold(0.0, f64::max);
    let ticks = d.ticks(c, d.major(c, unit_pt, widest));
    let spacing = ticks.get(1).zip(ticks.first()).map_or(d.units as f64, |(b, a)| b.pos - a.pos).max(1.0);
    *names = ticks.iter().map(|t| t.label.clone()).collect();
    (ticks.iter().map(|t| t.pos).collect(), spacing)
}

/// Whether a category chart's first and last categories sit on the plot's left and right edges:
/// a 2-D line or area chart whose value axis crosses at the categories (`c:crossBetween
/// val="midCat"`, ECMA-376 Part 1 §21.2.2.32), as PowerPoint draws them. Category `k` of `n` is
/// then `k / (n - 1)` across the plot; bar charts keep their bands.
fn midcat_edges(c: &Chart) -> bool {
    c.cat_cross_mid
        && matches!(
            c.kind,
            ChartType::Line
                | ChartType::LineMarkers
                | ChartType::StackedLine
                | ChartType::PercentLine
                | ChartType::Area
                | ChartType::StackedArea
                | ChartType::PercentArea
        )
}

/// How the category labels are laid out along a plot: the date axis (if any), its direction, the
/// number of bands between label positions and the text size.
struct CategoryLabelFit<'a> {
    dates: Option<&'a crate::chart_date::DateAxisLayout>,
    horiz: bool,
    bands: f64,
    base: f64,
}

impl CategoryLabelFit<'_> {
    /// The labels along `plot`: their texts (a date axis' tick labels), the date ticks and their
    /// spacing in bands, and their text properties (slanted when they don't fit).
    fn fit<'c>(
        &self,
        rctx: &Ctx,
        c: &'c Chart,
        plot: Rect,
    ) -> (Vec<String>, (Vec<f64>, f64), std::borrow::Cow<'c, deckcraft_model::chart::AxisLabelText>) {
        let mut names = category_names(c);
        let (ticks, units) = date_axis_labels(rctx, c, self.dates, (plot, self.horiz, self.bands, self.base), &mut names);
        let text = category_label_text(rctx, c, &names, plot.width() / self.bands * units, self.base, self.horiz);
        (names, (ticks, units), text)
    }

    /// The labels along `plot` as [`Self::fit`], with the plot first narrowed to keep a `midCat`
    /// axis' end labels inside `area` when one is given (see `midcat_label_plot`).
    #[allow(clippy::type_complexity)]
    fn place<'c>(
        &self,
        rctx: &Ctx,
        c: &'c Chart,
        plot: Rect,
        area: Option<Rect>,
    ) -> (Rect, Vec<String>, (Vec<f64>, f64), std::borrow::Cow<'c, deckcraft_model::chart::AxisLabelText>) {
        let (names, ticks, text) = self.fit(rctx, c, plot);
        let narrowed = area.map_or(plot, |area| midcat_label_plot(rctx, c, &names, &text, plot, area, self.base));
        if narrowed == plot {
            return (plot, names, ticks, text);
        }
        let (names, ticks, text) = self.fit(rctx, c, narrowed);
        (narrowed, names, ticks, text)
    }
}

/// The number of bands between a category axis' first and last slots' band starts, and the
/// offset subtracted from every slot: `nspan` and none, or for an axis whose categories sit on
/// the plot's edges (`midcat_edges`) one band fewer and half a band.
fn midcat_bands(c: &Chart, nspan: f64) -> (f64, f64) {
    if midcat_edges(c) && nspan > 1.0 { (nspan - 1.0, 0.5) } else { (nspan, 0.0) }
}

/// The plot narrowed so a `midCat` axis' end labels, centred on the plot's left and right edges,
/// stay inside the chart: PowerPoint keeps them as far from the chart's left edge as from its
/// right one (the automatic layout's right inset, measured 10.5-11 pt on both sides), pulling each
/// plot edge in to half its label's width from there, but never to less than half the plot's
/// width. Slanted labels keep the plot.
fn midcat_label_plot(
    rctx: &Ctx,
    c: &Chart,
    names: &[String],
    text: &deckcraft_model::chart::AxisLabelText,
    plot: Rect,
    area: Rect,
    base: f64,
) -> Rect {
    if label_angle(text) != 0.0 {
        return plot;
    }
    let half = |n: Option<&String>| n.map_or(0.0, |n| axis_label_extent(rctx, n, base, text).0 / 2.0);
    let (left, right) = if c.cat_reversed { (names.last(), names.first()) } else { (names.first(), names.last()) };
    let inset_l = (AUTO_PAD_RIGHT - AUTO_PAD_LEFT).max(0.0);
    let cut_l = (area.x0 + inset_l + half(left) - plot.x0).max(0.0);
    let cut_r = (plot.x1 - (area.x1 - half(right))).max(0.0);
    let total = cut_l + cut_r;
    let room = plot.width() / 2.0;
    let k = if total > room && total > 0.0 { room / total } else { 1.0 };
    if !(k.is_finite() && total.is_finite()) {
        return plot;
    }
    Rect::new(plot.x0 + cut_l * k, plot.y0, plot.x1 - cut_r * k, plot.y1)
}

/// Where categories and their labels sit along the category axis, in bands from its start.
struct CategorySlots<'a> {
    dates: Option<&'a crate::chart_date::DateAxisLayout>,
    date_ticks: &'a [f64],
    ncat: usize,
    /// Forecast slots before and after the data.
    pad: (f64, f64),
    nspan: f64,
    backwards: bool,
    /// Subtracted from every slot: half a band when the first and last categories sit on the
    /// plot's edges (see `midcat_edges`), so `band * (slot + 0.5)` lands on the category.
    offset: f64,
}

impl CategorySlots<'_> {
    fn unit(&self, p: f64) -> f64 {
        if self.backwards { self.nspan - 1.0 - p } else { p }
    }

    /// Category `i`'s band: its date's on a date axis, else its index (the forecast's empty
    /// slots stay on their own side of the data).
    fn slot(&self, i: usize) -> f64 {
        let s = match self.dates {
            Some(d) => self.unit(d.pos(i)),
            None if self.backwards => self.ncat.saturating_sub(i + 1) as f64 + self.pad.1,
            None => i as f64 + self.pad.0,
        };
        s - self.offset
    }

    /// Label `k`'s band: a date axis' labels sit on its major ticks.
    fn label_slot(&self, k: usize) -> f64 {
        match self.dates {
            Some(_) => self.unit(self.date_ticks.get(k).copied().unwrap_or(0.0)) - self.offset,
            None => self.slot(k),
        }
    }
}

#[derive(Clone, Copy)]
struct CategoryCrossing {
    /// Where the category (or X) axis meets the value axis, in axis units (exponents of the base
    /// on a logarithmic axis).
    cross_e: f64,
    /// The category labels sit next to the axis wherever the file moves it (a reversed value
    /// axis, or a crossing other than zero) ...
    labels_moved: bool,
    /// ... and above it when the axis is at the top of the plot.
    labels_top: bool,
}

/// Where a 2-D chart's value axes sit: the plot area's bounds, text size and orientation, and
/// whether it is PowerPoint's automatic layout.
#[derive(Clone, Copy)]
struct GutterLayout {
    area: Rect,
    base: f64,
    horiz: bool,
    auto: bool,
}

/// The value label gutters left and right of the plot (`primary` ticks; `second`: a combo chart's
/// secondary scale).
fn value_gutters(rctx: &Ctx, c: &Chart, primary: &[f64], second: Option<(f64, f64, f64)>, l: GutterLayout) -> (f64, f64) {
    let GutterLayout { area, base, horiz, auto } = l;
    let min_gutter = if auto { base } else { base * 1.5 };
    // A hidden axis' labels leave only a small inset (the category labels sit left of a
    // horizontal bar chart).
    let gutter = if horiz && c.x_hidden {
        base * HIDDEN_LABEL_INSET
    } else if horiz && measured_category_gutter(c, auto) {
        // PowerPoint fits the gutter to the widest category label plus the value-label gap.
        let widest = category_names(c).iter().map(|n| axis_label_extent(rctx, n, base, &c.cat_label_text).0).fold(0.0, f64::max);
        clamp_soft(widest + base * VALUE_LABEL_GAP, min_gutter, area.width() * 0.3)
    } else if horiz {
        base * 4.5
    } else if c.y_hidden {
        base * HIDDEN_LABEL_INSET
    } else {
        clamp_soft(value_label_width(rctx, c, false, primary, base, auto), min_gutter, area.width() * 0.3)
    };
    let gutter_r = second
        .filter(|_| !c.y2_hidden)
        .map(|sc| {
            let vals: Vec<f64> = axis_ticks(sc).collect();
            clamp_soft(value_label_width(rctx, c, true, &vals, base, auto), min_gutter, area.width() * 0.3)
        })
        .unwrap_or(0.0);
    (gutter, gutter_r)
}

/// Whether a horizontal bar chart's category gutter is fitted to its labels (automatic layout,
/// shown and unrotated labels, no date axis); otherwise it keeps a fixed width.
fn measured_category_gutter(c: &Chart, auto: bool) -> bool {
    auto && !c.x_hidden && label_angle(&c.cat_label_text) == 0.0 && crate::chart_date::DateAxisLayout::of(c).is_none()
}

/// The gap between a horizontal bar chart's category labels and its plot: PowerPoint's value-label
/// gap when the gutter is fitted to the labels, otherwise the older 0.4 em.
fn category_side_gap(c: &Chart, auto: bool, horiz: bool, base: f64) -> f64 {
    base * if horiz && measured_category_gutter(c, auto) { VALUE_LABEL_GAP } else { 0.4 }
}

/// The room a value axis' labels `vals` take beside the plot: the widest label as drawn plus the
/// gap PowerPoint leaves before the plot (`auto`: automatic layout); otherwise an estimate from the
/// longest label's character count.
fn value_label_width(rctx: &Ctx, c: &Chart, sec: bool, vals: &[f64], base: f64, auto: bool) -> f64 {
    if !auto {
        return vals.iter().map(|v| c.axis_label(sec, *v).chars().count()).max().unwrap_or(1) as f64 * base * 0.55 + base * 0.6;
    }
    let widest = vals.iter().map(|v| axis_label_extent(rctx, &c.axis_label(sec, *v), base, &c.val_label_text).0).fold(0.0, f64::max);
    widest + base * VALUE_LABEL_GAP
}

/// How a chart's series are drawn: the bar kind drawn first (lines go over it), whether its bars run
/// horizontally, and whether it is drawn in 3-D.
struct ChartKinds {
    bar_kind: Option<ChartType>,
    horiz: bool,
    chart3d: bool,
}

/// `boxed`: a box and whisker chart, whose boxes are drawn over a 2-D plot.
fn chart_kinds(c: &Chart, boxed: bool) -> ChartKinds {
    let combo = c.kind == ChartType::Combo;
    // Bars are drawn first and lines over them; a combo chart has both.
    let bar_kind = c.series.iter().map(|s| c.series_kind(s)).find(|k| k.is_bar_like());
    let horiz = if combo { bar_kind.is_some_and(ChartType::horizontal) } else { c.kind.horizontal() };
    let chart3d = !combo && c.view3d.is_some() && (c.kind.is_bar_like() || crate::chart3d::is_area(c.kind)) && !boxed;
    ChartKinds { bar_kind, horiz, chart3d }
}

/// The plot area inside `area`, leaving room for the value labels (`gutters` left and right) and
/// for the category labels below it, or above it when they sit at the top. A vertical value
/// axis' top label is centred on the top of the plot, so half its height stays inside `area`
/// (`auto`: PowerPoint's automatic layout; otherwise the older fixed band). Hidden labels
/// (`hidden`: category, value) leave only a small inset, as PowerPoint gives their room to the plot.
pub(crate) fn plot_rect(
    area: Rect,
    (gutter, gutter_r): (f64, f64),
    base: f64,
    (horiz, labels_top, auto): (bool, bool, bool),
    hidden: (bool, bool),
) -> Rect {
    let (half_label, band) = if auto { (base * VALUE_LABEL_HALF_HEIGHT, base * CATEGORY_LABEL_BAND) } else { (0.0, base * 1.8) };
    let (cat_hidden, val_hidden) = hidden;
    let band = if cat_hidden { base * HIDDEN_LABEL_INSET } else { band };
    if horiz {
        let (top, value_band) = match (val_hidden, auto) {
            (true, _) => (0.0, base * HIDDEN_LABEL_INSET),
            (false, true) => (base * BAR_PLOT_TOP_INSET, base * UNDER_PLOT_BAND),
            (false, false) => (0.0, base * 1.6),
        };
        Rect::new(area.x0 + gutter, area.y0 + top, area.x1, area.y1 - value_band)
    } else if labels_top {
        Rect::new(area.x0 + gutter, area.y0 + band, area.x1 - gutter_r, area.y1 - half_label)
    } else {
        Rect::new(area.x0 + gutter, area.y0 + half_label, area.x1 - gutter_r, area.y1 - band)
    }
}

/// The gap between the plot's edge and the top of the label row under it (a horizontal bar chart's
/// value labels, a column chart's category labels), or above it when the labels sit at the top:
/// `UNDER_PLOT_LABEL_GAP` with automatic layout (`auto`), else the older fixed 3 pt; `shift` is the
/// category labels' `c:lblOffset` shift (see `cat_label_shift`).
pub(crate) fn under_plot_label_gap(base: f64, auto: bool, shift: f64) -> f64 {
    (if auto { base * UNDER_PLOT_LABEL_GAP } else { 3.0 } + shift).max(0.0)
}

/// The gap between the plot's bottom and a horizontal value axis' labels: as for the category
/// labels with automatic layout (`auto`), else the older fixed 2 pt.
fn value_label_under_gap(base: f64, auto: bool) -> f64 {
    if auto { under_plot_label_gap(base, true, 0.0) } else { 2.0 }
}

/// How much further the category labels sit from their axis than by default: the file's
/// `c:lblOffset` (a percentage of the default distance) scales a default gap of 0.3 em, as
/// measured on PowerPoint (labels 17.5 pt further away at 420 than at 100 with 18 pt text).
/// Negative (closer) below 100.
fn cat_label_shift(c: &Chart, base: f64) -> f64 {
    let pct = c.cat_label_offset.map_or(100.0, |v| f64::from(v.min(1000)));
    base * 0.3 * (pct / 100.0 - 1.0)
}

/// The plot area with room for category labels pushed further from the axis by `c:lblOffset`.
fn cat_label_offset_plot(c: &Chart, mut plot: Rect, base: f64, horiz: bool, labels_top: bool) -> Rect {
    let extra = cat_label_shift(c, base).max(0.0);
    if c.x_hidden || extra <= 0.0 {
        return plot;
    }
    if horiz {
        plot.x0 = (plot.x0 + extra).min(plot.x1 - 1.0);
    } else if labels_top {
        plot.y0 = (plot.y0 + extra).min(plot.y1 - 1.0);
    } else {
        plot.y1 = (plot.y1 - extra).max(plot.y0 + 1.0);
    }
    plot
}
/// The plot with the category labels' room under it: pushed further by `c:lblOffset`, or, when the
/// labels are drawn at a crossing strictly inside the value range (`mid_cross`, automatic layout),
/// with no band at all: PowerPoint keeps only the same half-label inset at the bottom as at the top.
fn category_band_plot(c: &Chart, plot: Rect, area: Rect, base: f64, (horiz, labels_top, mid_cross): (bool, bool, bool)) -> Rect {
    if mid_cross {
        Rect { y1: (area.y1 - base * VALUE_LABEL_HALF_HEIGHT).max(plot.y0 + 1.0), ..plot }
    } else {
        cat_label_offset_plot(c, plot, base, horiz, labels_top)
    }
}

/// The primary value axis laid out for a value axis `axis_len` points long: its scale (in exponents
/// of `log`'s base on a logarithmic axis), tick values, the secondary scale, the value-label
/// gutters (left, right) they take and where the category (or X) axis crosses it.
struct ValueLayout {
    log: Option<(f64, (f64, f64, f64))>,
    scale: (f64, f64, f64),
    ticks: Vec<f64>,
    second: Option<(f64, f64, f64)>,
    gutters: (f64, f64),
    crossing: CategoryCrossing,
}

fn value_layout(rctx: &Ctx, c: &Chart, axis_len: f64, l: GutterLayout, val_pt: f64) -> ValueLayout {
    let horiz = l.horiz;
    // As many major units as the value axis has room for labels (PowerPoint's automatic unit).
    let max_intervals = value_axis_max_intervals(axis_len, val_pt, horiz);
    // A logarithmic axis is scaled in exponents of its base.
    let log = c.log_axis_scale(max_intervals).map(|sc| (c.y_log_base.unwrap_or(10.0), sc));
    let (min, max, step) = match log {
        Some((_, sc)) => sc,
        None => primary_value_scale(c, xy_plot(l.area.width(), axis_len), val_pt, horiz, max_intervals),
    };
    // A combo chart's secondary value axis, on the right (vertical value axes only).
    let second = if horiz { None } else { c.axis_scale(true, max_intervals) };
    // Label gutters as wide as the widest value label as drawn, and the gap PowerPoint leaves
    // between the labels and the plot (automatic layout); otherwise from an estimate of the text.
    let ticks: Vec<f64> = axis_ticks((min, max, step)).map(|k| log.map_or(k, |(b, _)| b.powf(k))).collect();
    let gutters = value_gutters(rctx, c, &ticks, second, l);
    let to_e = |v: f64| match log {
        Some((b, _)) => v.max(f64::MIN_POSITIVE).log(b).max(min - 1.0),
        None => v,
    };
    let crossing = category_crossing(c, log.is_some(), &to_e, (min, max), horiz);
    ValueLayout { log, scale: (min, max, step), ticks, second, gutters, crossing }
}

/// The value axis laid out for a value axis `axis_len` long (`val_pt` labels; `manual`: a manual
/// layout), and the axis length it ends with. A scatter or bubble chart whose axes cross strictly
/// inside each other's range draws each axis' labels next to its line, inside the plot, and keeps
/// no label band for it: that is decided on the plot with its bands, then the axes are chosen
/// once more for the larger plot (and no further).
fn fitted_value_layout(rctx: &Ctx, c: &Chart, (axis_len, val_pt, manual): (f64, f64, bool), l: GutterLayout) -> (ValueLayout, f64, XyInside) {
    let GutterLayout { area, base, horiz, auto } = l;
    let scales = value_layout(rctx, c, axis_len, l, val_pt);
    if horiz || !auto || manual || scales.log.is_some() || value_x_scale(c, 2).is_none() {
        return (scales, axis_len, XyInside::default());
    }
    let banded = plot_rect(area, scales.gutters, base, (horiz, scales.crossing.labels_top, auto), (c.x_hidden, c.y_hidden));
    let inside = xy_inside_crossings(c, &scales, xy_plot(banded.width(), axis_len), base);
    if !inside.any() {
        return (scales, axis_len, inside);
    }
    let axis_len = xy_inside_plot(banded, area, base, inside).height();
    (value_layout(rctx, c, axis_len, l, val_pt), axis_len, inside)
}

/// Which of a scatter or bubble chart's axes cross strictly inside the other's range, so their
/// labels sit next to the axis line inside the plot (`c:tickLblPos val="nextTo"`).
#[derive(Clone, Copy, Default)]
struct XyInside {
    /// The rule was weighed (automatic layout, linear axes, every series scatter or bubble).
    applies: bool,
    /// The X axis meets the Y axis between its ends: the X labels hang under it, no band below.
    x_labels: bool,
    /// The Y axis meets the X axis between its ends: the Y labels sit left of it, no band at left.
    y_labels: bool,
}

impl XyInside {
    fn any(self) -> bool {
        self.x_labels || self.y_labels
    }

    /// Whether the category (or X) labels sit at a crossing strictly inside the value range, with
    /// no band under the plot (`auto_layout`: automatic layout without a manual plot).
    fn mid_cross(self, c: &Chart, scales: &ValueLayout, auto_layout: bool) -> bool {
        if self.applies {
            return self.x_labels;
        }
        let (min, max, _) = scales.scale;
        let CategoryCrossing { cross_e, labels_moved, labels_top } = scales.crossing;
        labels_moved && auto_layout && !c.x_hidden && !labels_top && cross_e > min && cross_e < max
    }
}

/// Where a scatter or bubble chart's axes cross, on the axes `scales` and `xy` (the plot with its
/// label bands) give.
fn xy_inside_crossings(c: &Chart, scales: &ValueLayout, xy: Rect, base: f64) -> XyInside {
    let (min, max, _) = scales.scale;
    let CategoryCrossing { cross_e, labels_top, .. } = scales.crossing;
    let x_labels = !c.x_hidden && !labels_top && cross_e > min && cross_e < max;
    let y_labels = !c.y_hidden
        && !c.y_reversed
        && xy_axis_scales(c, xy, base).is_some_and(|((lo, hi, _), _)| {
            let v = c.val_crosses.value(lo, hi);
            v > lo && v < hi
        });
    XyInside { applies: true, x_labels, y_labels }
}

/// A scatter or bubble plot without the label bands its inside crossings give up: the plot's left
/// edge a small inset in from the area's, and its bottom the same half-label inset from the area's bottom as its top.
fn xy_inside_plot(plot: Rect, area: Rect, base: f64, inside: XyInside) -> Rect {
    let x0 = if inside.y_labels { (area.x0 + base * XY_INSIDE_LEFT_INSET).min(plot.x1 - 1.0) } else { plot.x0 };
    let y1 = if inside.x_labels { (area.y1 - base * VALUE_LABEL_HALF_HEIGHT).max(plot.y0 + 1.0) } else { plot.y1 };
    Rect { x0, y1, ..plot }
}

/// A 3-D pie whose legend PowerPoint places automatically on the right (not overlaid).
fn is_pie3d_right(c: &Chart) -> bool {
    c.kind == ChartType::Pie && c.view3d.is_some() && c.legend.as_deref() == Some("r") && !c.legend_overlay && manual_legend_box(c).is_none()
}

/// The box a 3-D pie beside an automatic right legend (`on`; otherwise `area` itself) is centred
/// in: PowerPoint's plot box runs
/// from the chart's inner margins (below the title's line, `title` its size) to the legend keys,
/// whose side `area.x1` already gives (measured on its PDF export, 480 x 320 pt frame, 18 pt text,
/// 21.6 pt title: pie ink x 15.75..375.5, y 68.25..279.5).
fn pie3d_box(on: bool, area: Rect, title: Option<f64>, h: f64) -> Rect {
    if !on {
        return area;
    }
    let top = AUTO_PAD_TOP + title.map_or(0.0, |t| t * 1.3);
    let bottom = h - AUTO_PAD_BOTTOM;
    Rect::new(AUTO_PAD_LEFT.min(area.x1), top.min(bottom), area.x1, bottom.max(top))
}

/// The chart's valid manual plot layout (`c:plotArea/c:layout/c:manualLayout`) in a `w`×`h`
/// frame: the area to lay the chart out in (the `outer` target, or any target of a chart without
/// axes, `axisless`), or the plot itself (the `inner` target of a chart with axes).
fn manual_plot_layout(c: &Chart, w: f64, h: f64, axisless: bool) -> (Option<Rect>, Option<Rect>) {
    let Some(layout) = c.manual_layout.filter(|l| l.is_valid()) else { return (None, None) };
    let rect = manual_layout_rect(layout, w, h);
    if layout.target == ManualLayoutTarget::Inner && !axisless { (None, Some(rect)) } else { (Some(rect), None) }
}

/// The automatic layout's value-axis length in `l.area`: the plot's width for a horizontal value
/// axis, else the area's height less the category labels (`cat_pt`) and half the top value label.
fn auto_value_axis_len(rctx: &Ctx, c: &Chart, l: GutterLayout, (cat_pt, top_label): (f64, f64)) -> f64 {
    let GutterLayout { area, base, horiz, auto } = l;
    if horiz {
        let gutters = value_gutters(rctx, c, &[], None, l);
        let plot = plot_rect(area, gutters, base, (horiz, false, auto), (c.x_hidden, c.y_hidden));
        cat_label_offset_plot(c, plot, base, horiz, false).width()
    } else {
        area.height() - cat_pt * 1.8 - top_label
    }
}

/// The plot's length along its value axis.
fn plot_value_extent(plot: Rect, horiz: bool) -> f64 {
    if horiz { plot.width() } else { plot.height() }
}

/// Charts that draw no axes (beside pies): chartex charts and radars.
fn draws_without_axes(kind: ChartType) -> bool {
    matches!(
        kind,
        ChartType::Funnel
            | ChartType::Treemap
            | ChartType::Sunburst
            | ChartType::RegionMap
            | ChartType::Radar
            | ChartType::RadarMarkers
            | ChartType::FilledRadar
    )
}

/// Draws the axis titles: around a manually placed inner plot (the area is left as it was), or
/// in `area`, returning what is left of it.
fn draw_axis_titles_beside(ctx: &mut dyn Canvas, rctx: &Ctx, titles: &AxisTitleDrawing<'_>, area: Rect, manual_plot: Option<Rect>) -> Rect {
    match manual_plot {
        Some(plot) => {
            draw_axis_titles(ctx, rctx, titles, manual_axis_title_area(plot, titles.base));
            area
        }
        None => draw_axis_titles(ctx, rctx, titles, area),
    }
}

/// A manual layout's rectangle in a `w`×`h` frame.
fn manual_layout_rect(layout: ManualLayout, w: f64, h: f64) -> Rect {
    Rect::new(layout.x * w, layout.y * h, (layout.x + layout.width) * w, (layout.y + layout.height) * h)
}

/// Where the axis titles of a manually placed inner plot go: a band beside and below the plot,
/// outside its tick labels.
fn manual_axis_title_area(plot: Rect, base: f64) -> Rect {
    let pad = base * 1.9;
    Rect::new(plot.x0 - pad, plot.y0 - pad, plot.x1, plot.y1 + pad)
}

/// A flat pie or doughnut (a 3-D pie has its own layout in `pie3d`).
fn is_flat_pie(c: &Chart) -> bool {
    match c.kind {
        ChartType::Doughnut => true,
        ChartType::Pie => c.view3d.is_none(),
        _ => false,
    }
}

/// The plot area of a flat pie or doughnut that shows data labels, laid out automatically: PowerPoint
/// keeps a margin for the labels on every side of the circle, 3.65 % of the chart's width, so the
/// circle is drawn smaller than without labels (a 480 pt wide doughnut loses ~35 pt of diameter, a
/// 648 pt wide pie ~47 pt, measured on its PDF export) and stays centred. A chart without labels
/// keeps the whole area, as do a manual layout (`manual`) and a 3-D pie.
fn pie_label_room(c: &Chart, area: Rect, chart_width: f64, manual: bool) -> Rect {
    let labelled = c.series.first().is_some_and(|s| (0..s.values.len()).any(|i| c.pie_label_text(0, i).is_some()));
    if manual || !is_flat_pie(c) || !labelled || !chart_width.is_finite() {
        return area;
    }
    // Never more than a quarter of the shorter side, so a small chart keeps a visible circle.
    let room = (chart_width * 0.0365).min(area.width().min(area.height()) / 4.0).max(0.0);
    area.inset(-room)
}

/// The plot area of a flat pie or doughnut without data labels laid out automatically with a
/// legend in a row above or below it (`c:legendPos` t or b): PowerPoint keeps the circle
/// [`PIE_EDGE_PT`] plus [`PIE_EDGE_EM`] times the text size of the title or legend on that side
/// away from the frame's edge, leaving a clear gap between the circle and the title and legend
/// (measured on its PDF export: the circle's top 42.5-43.7 pt below the frame's top under an
/// 18.62 pt title, 37.5 pt under a 14 pt one; its bottom 37.2-38.3 pt above the frame's bottom
/// over an 11.97 pt legend, 34.6 pt over a 9 pt one). A side with both, or neither, keeps the
/// area's own edge; the area never grows. `h` is the frame's height.
fn pie_row_legend_room(c: &Chart, area: Rect, h: f64, manual: bool, title: f64, legend: f64) -> Rect {
    let labelled = c.series.first().is_some_and(|s| (0..s.values.len()).any(|i| c.pie_label_text(0, i).is_some()));
    let pos = c.legend.as_deref();
    if manual
        || labelled
        || c.legend_overlay
        || manual_legend_box(c).is_some()
        || !is_flat_pie(c)
        || !matches!(pos, Some("t" | "b"))
        || !h.is_finite()
    {
        return area;
    }
    let edge = |size: f64| PIE_EDGE_PT + PIE_EDGE_EM * size;
    let top = match (c.title.is_some(), pos == Some("t")) {
        (true, false) => area.y0.max(edge(title)),
        (false, true) => area.y0.max(edge(legend)),
        _ => area.y0,
    };
    let bottom = if pos == Some("b") { area.y1.min(h - edge(legend)) } else { area.y1 };
    // Never squeeze the circle away: a frame too short for the gaps keeps the area.
    if bottom - top < area.height() / 4.0 {
        return area;
    }
    Rect::new(area.x0, top, area.x1, bottom)
}

/// A flat pie's distance from the frame's edge on the side of its title or row legend (see
/// [`pie_row_legend_room`]): this many points plus [`PIE_EDGE_EM`] times that text's size.
const PIE_EDGE_PT: f64 = 26.6;
const PIE_EDGE_EM: f64 = 0.88;

/// The inset of a chart title's text from its box's left and top edges, in points. PowerPoint's
/// PDF export puts a hand-placed title's text 2.9 pt (18 pt title) and 3.1 pt (10.8 pt title) right
/// of its box's left edge, which includes the first glyph's side bearing.
const TITLE_BOX_INSET: f64 = 2.5;

/// The title's alignment and the rectangle it is drawn from the top of: a title placed by hand
/// (edge mode) starts at its corner, left-aligned; else centred across the frame at `auto_top`. The
/// plot keeps its automatic layout below the title's band either way.
fn title_place(c: &Chart, w: f64, h: f64, auto_top: f64) -> (Align, Rect) {
    match manual_title_corner(c, w, h) {
        Some((x, y)) => (Align::Left, Rect::new(x, y, w.max(x), y)),
        None => (Align::Center, Rect::new(0.0, auto_top, w, auto_top)),
    }
}

/// Where a hand-placed title's text starts in a `w` x `h` frame: its box's corner
/// ([`Chart::title_position`], edge mode) moved in by [`TITLE_BOX_INSET`]. `None`: the automatic
/// position.
fn manual_title_corner(c: &Chart, w: f64, h: f64) -> Option<(f64, f64)> {
    let (x, y) = c.title_position.filter(|(x, y)| x.is_finite() && y.is_finite())?;
    let corner = (x.clamp(0.0, 1.0) * w + TITLE_BOX_INSET, y.clamp(0.0, 1.0) * h + TITLE_BOX_INSET);
    (corner.0.is_finite() && corner.1.is_finite()).then_some(corner)
}

/// How far below the top of its band an automatically placed flat chart's title is drawn, as a
/// fraction of the title's size (measured on PowerPoint's PDF export). 3-D and chartex charts keep
/// their own measured title positions.
const AUTO_TITLE_DROP: f64 = 0.135;

/// [`AUTO_TITLE_DROP`] for a flat chart; 0 for 3-D and chartex charts.
fn auto_title_drop(c: &Chart, chart_ex: bool) -> f64 {
    if c.view3d.is_none() && !chart_ex { AUTO_TITLE_DROP } else { 0.0 }
}

/// The band a title takes above the plot, in multiples of the title size: under a flat pie's
/// title PowerPoint leaves 1.5 (measured: the pie's top at 46 pt under a 21.6 pt title in a 320 pt
/// frame); other charts keep 1.7.
fn title_band(flat_pie: bool) -> f64 {
    if flat_pie { PIE_TITLE_BAND } else { 1.7 }
}

/// A radar chart in `area` (`auto`: PowerPoint's automatic layout; `legend`: a legend is drawn).
/// A 3-D chart in its box, or a surface chart: a 3-D surface shares the 3-D box, a contour
/// chart is the surface seen from the top.
fn draw_boxed(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, area: Rect, base: f64, text_col: Rgba) {
    if c.kind == ChartType::Surface && c.view3d.is_none() {
        crate::surface::draw_contour(ctx, rctx, c, m, area, base, text_col);
    } else {
        crate::chart3d::draw(ctx, rctx, c, m, area, base, text_col);
    }
}

fn draw_radar(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, (mut area, auto, legend): (Rect, bool, bool), base: f64, text_col: Rgba) {
    if auto && legend && !c.legend_overlay && manual_legend_box(c).is_none() && c.legend.as_deref() == Some("r") {
        // PowerPoint centres an automatically laid out web closer to a right legend than the
        // gap it leaves beside other charts' plots.
        area.x1 += base * (LEGEND_GAP - RADAR_LEGEND_GAP);
    }
    // The category labels take the whole chart's text size (`c:chartSpace/c:txPr`) when the file
    // gives no label size of its own.
    let label_pt = c.text_size.or(c.style_text_sizes.labels()).or(c.chart_text_size).unwrap_or(base);
    crate::radar::draw(ctx, rctx, c, m, area, label_pt, text_col);
}

/// The area a chart is laid out in, and whether it is PowerPoint's automatic layout. A 2-D
/// column, bar, line, area, scatter, bubble or radar chart (or a combo of them) is placed as
/// PowerPoint's automatic layout places it, with a small fixed padding inside the frame (the plot
/// area's `c:layout` is empty, ECMA-376 Part 1, 21.2.2.95); 3-D charts (`no_axes`) and the other
/// kinds (pie, stock, surface), whose automatic layout has not been measured, keep a 4 % inset,
/// as does a chart that draws axis labels without a text size of its own (also `no_axes`).
/// `chart_ex`: a waterfall or box & whisker chart, padded as the measured kinds are.
fn start_area(c: &Chart, no_axes: bool, chart_ex: bool, w: f64, h: f64) -> (Rect, bool) {
    let measured = chart_ex
        || matches!(
            c.kind,
            ChartType::Column
                | ChartType::StackedColumn
                | ChartType::PercentColumn
                | ChartType::Bar
                | ChartType::StackedBar
                | ChartType::PercentBar
                | ChartType::Line
                | ChartType::LineMarkers
                | ChartType::StackedLine
                | ChartType::PercentLine
                | ChartType::Area
                | ChartType::StackedArea
                | ChartType::PercentArea
                | ChartType::Combo
                | ChartType::Scatter
                | ChartType::Bubble
                | ChartType::Radar
                | ChartType::RadarMarkers
                | ChartType::FilledRadar
        );
    if no_axes || !measured {
        (Rect::new(w * 0.04, h * 0.04, w * 0.96, h * 0.96), false)
    } else {
        let right = if chart_ex { CHART_EX_PAD_RIGHT } else { AUTO_PAD_RIGHT };
        (Rect::new(AUTO_PAD_LEFT, AUTO_PAD_TOP, (w - right).max(AUTO_PAD_LEFT), (h - AUTO_PAD_BOTTOM).max(AUTO_PAD_TOP)), true)
    }
}

/// PowerPoint's padding between the chart frame and an automatically laid out chart, in points.
const AUTO_PAD_LEFT: f64 = 6.5;
const AUTO_PAD_TOP: f64 = 6.5;
const AUTO_PAD_RIGHT: f64 = 10.5;
const AUTO_PAD_BOTTOM: f64 = 6.5;
/// The right padding of an automatically laid out waterfall or box & whisker chart, in points
/// (PowerPoint, 640 pt waterfall frame with no right legend: the plot ends ~6.5 pt inside the
/// frame, column pitch 75.4 pt with the last centre 37.7 pt before it; [`AUTO_PAD_RIGHT`] left
/// ours 10 pt in).
const CHART_EX_PAD_RIGHT: f64 = 6.5;
/// The gap between the value labels and the plot, in multiples of the text size.
const VALUE_LABEL_GAP: f64 = 0.93;
/// The inset left on the side of an axis whose labels are hidden, in multiples of the text size.
pub(crate) const HIDDEN_LABEL_INSET: f64 = 0.5;
/// Half a value label's height, in multiples of the text size.
const VALUE_LABEL_HALF_HEIGHT: f64 = 0.53;
/// The inset left of a scatter or bubble plot whose Y axis (and labels) sit inside it, from the
/// chart area's left, in multiples of the text size (PowerPoint: 12 pt with 18 pt text).
const XY_INSIDE_LEFT_INSET: f64 = 0.67;
/// The label row a combo chart's top secondary x axis takes above the plot, in ems (the plot's top
/// moves down 14.2 pt with 11.97 pt text in PowerPoint: a label line plus its gap).
const TOP_VALUE_AXIS_BAND: f64 = 1.19;
/// The category labels' band along the plot (the gap to the axis and the label line), in
/// multiples of the text size.
const CATEGORY_LABEL_BAND: f64 = 1.84;
/// The gap between the plot and the top of the label row under it with automatic layout, in
/// multiples of the text size (PowerPoint: 9.55 pt from the plot's bottom to the label glyphs'
/// top with 11.97 pt text on bar and column charts, ours drawing 1.2 pt below the box top).
pub(crate) const UNDER_PLOT_LABEL_GAP: f64 = 0.70;
/// A horizontal bar chart's inset above the plot with automatic layout, in multiples of the text
/// size (PowerPoint: the plot starts 3.9 pt below the chart area with 11.97 pt text).
pub(crate) const BAR_PLOT_TOP_INSET: f64 = 0.33;
/// The band a horizontal bar chart's value labels take under the plot with automatic layout, in
/// multiples of the text size (PowerPoint: 22.6 pt with 11.97 pt text).
pub(crate) const UNDER_PLOT_BAND: f64 = 1.89;
/// The gap between an automatically placed legend and the plot, in multiples of the text size.
const LEGEND_GAP: f64 = 0.82;
/// A vertical legend's step from one entry to the next (`c:legendPos` l, r or tr) is
/// `LEGEND_ROW_PITCH_EM` x the entry's text size plus [`LEGEND_ROW_PITCH_PT`]. Measured baseline to
/// baseline on PowerPoint's PDF export: 16.88 pt at 9 pt Calibri Light, 27.75 / 27.77 pt at 18 pt
/// Calibri, 30.17 pt at 20 pt Lucida Sans bold. The least-squares line fits all three within 0.02 pt
/// and does not depend on the face.
const LEGEND_ROW_PITCH_EM: f64 = 1.208_74;
/// The constant part of a vertical legend's row pitch, in points (see [`LEGEND_ROW_PITCH_EM`]).
const LEGEND_ROW_PITCH_PT: f64 = 6.003_11;

/// The distance from one vertical legend entry to the next for text of `size` points.
fn legend_row_pitch(size: f64) -> f64 {
    LEGEND_ROW_PITCH_EM * size + LEGEND_ROW_PITCH_PT
}
/// The gap between an automatically placed right legend and a radar chart's area, in multiples of
/// the text size (PowerPoint, 480 x 320 pt frame with 18 pt text: the web's centre 203.5 pt from
/// the frame's left, the legend's text ending 10 pt inside its right edge).
const RADAR_LEGEND_GAP: f64 = 0.2;
/// The band a flat pie's title takes above the plot, in multiples of the title size.
const PIE_TITLE_BAND: f64 = 1.5;

/// The category labels' names; with no category data PowerPoint numbers the points from 1.
fn category_names(c: &Chart) -> Vec<String> {
    if c.index_categories && c.categories.is_empty() {
        (1..=c.series.iter().map(|s| s.values.len()).max().unwrap_or(0)).map(|i| i.to_string()).collect()
    } else {
        (0..c.categories.len()).map(|i| c.category_label(i)).collect()
    }
}

/// The category labels' text properties as drawn. Labels along a horizontal axis with no angle
/// in the file turn to -45 degrees when the widest one is wider than its band, as PowerPoint
/// draws them; an explicit angle (0 included) is kept.
fn category_label_text<'a>(
    rctx: &Ctx,
    c: &'a Chart,
    names: &[String],
    band: f64,
    base: f64,
    horiz: bool,
) -> std::borrow::Cow<'a, deckcraft_model::chart::AxisLabelText> {
    let axis = &c.cat_label_text;
    if horiz || axis.rotation.is_some() || value_x_scale(c, 2).is_some() {
        return std::borrow::Cow::Borrowed(axis);
    }
    let widest = names.iter().map(|n| axis_label_extent(rctx, n, base, axis).0).fold(0.0, f64::max);
    if widest > band + 0.5 {
        std::borrow::Cow::Owned(deckcraft_model::chart::AxisLabelText { rotation: Some(-45.0), ..axis.clone() })
    } else {
        std::borrow::Cow::Borrowed(axis)
    }
}

/// Reserve the projected category-label height in the automatic plot; `reserve_bottom` is the
/// labels' gap from the axis when they hang below it, with the band's height when it is capped
/// (labels cut with an ellipsis).
fn axis_label_plot(
    rctx: &Ctx,
    names: &[String],
    axis: &deckcraft_model::chart::AxisLabelText,
    mut plot: Rect,
    area: Rect,
    base: f64,
    reserve_bottom: Option<(f64, Option<f64>)>,
) -> Rect {
    if let Some((gap, cap)) = reserve_bottom.filter(|_| label_angle(axis) != 0.0) {
        let height = cap.unwrap_or_else(|| names.iter().map(|name| slanted_label_height(rctx, name, base, axis)).fold(0.0, f64::max));
        plot.y1 = (area.y1 - height - gap).min(plot.y1).max(plot.y0 + 1.0);
    }
    plot
}

/// The height a label slanted at `axis`'s angle takes below the axis.
fn slanted_label_height(rctx: &Ctx, name: &str, base: f64, axis: &deckcraft_model::chart::AxisLabelText) -> f64 {
    let angle = label_angle(axis).to_radians().abs();
    let (width, height) = axis_label_extent(rctx, name, base, axis);
    width * angle.sin() + height * angle.cos()
}

/// The share of the height from the plot's top to the bottom of the category labels' room that
/// one automatically slanted label's ink may take before it is cut with an ellipsis. Tuned on two
/// charts measured on PowerPoint's PDF export (the slanted labels' ink spans about 31 % of the plot
/// and label band there); the ink is estimated as the label's slanted extent less one line.
const SLANTED_LABEL_INK_SHARE: f64 = 0.285;
/// The share of that height the gap and the category labels take once labels are cut (the plot
/// keeps the rest), from the same two charts.
const SLANTED_LABEL_ROOM_SHARE: f64 = 0.435;

/// Cuts automatically slanted category labels whose ink would take more than
/// [`SLANTED_LABEL_INK_SHARE`] of the height below the plot's top to the longest prefix (whole
/// characters, trailing spaces dropped) that fits with "…" appended, as PowerPoint does. Gives
/// the label band's height (below the `gap` from the axis) when a label was cut; `None`, with the
/// names kept, when every label fits.
fn ellipsize_slanted_labels(
    rctx: &Ctx,
    names: &mut [String],
    axis: &deckcraft_model::chart::AxisLabelText,
    (plot, area): (Rect, Rect),
    base: f64,
    gap: f64,
) -> Option<f64> {
    let total = (area.y1 - plot.y0).max(0.0);
    let cap = total * SLANTED_LABEL_INK_SHARE;
    let fits = |n: &str| {
        let line = axis_label_extent(rctx, n, base, axis).1;
        slanted_label_height(rctx, n, base, axis) - line <= cap
    };
    if names.iter().all(|n| fits(n)) {
        return None;
    }
    let uncut = names.iter().map(|n| slanted_label_height(rctx, n, base, axis)).fold(0.0, f64::max);
    for name in names.iter_mut().filter(|n| !fits(n)) {
        let cut = name
            .char_indices()
            .rev()
            .map(|(at, _)| at)
            .filter(|&at| at > 0)
            .map(|at| format!("{}\u{2026}", name.get(..at).unwrap_or("").trim_end()))
            .find(|s| fits(s))
            .unwrap_or_else(|| "\u{2026}".to_string());
        *name = cut;
    }
    Some((total * SLANTED_LABEL_ROOM_SHARE - gap).max(0.0).min(uncut))
}

/// Where a vertical value axis line is drawn: at a scatter chart's crossing of its X axis, else
/// at the plot's left edge.
fn value_axis_x(c: &Chart, xscale: Option<(f64, f64, f64)>, plot: Rect) -> f64 {
    xscale
        .map(|(lo, hi, _)| plot.x0 + (c.val_crosses.value(lo, hi) - lo) / positive_span(hi - lo) * plot.width())
        .filter(|x| x.is_finite())
        .unwrap_or(plot.x0)
}

fn category_crossing(c: &Chart, log: bool, to_e: &dyn Fn(f64) -> f64, (min, max): (f64, f64), horiz: bool) -> CategoryCrossing {
    let cross_e = match (log, c.cat_crosses) {
        (true, AxisCrossing::AutoZero | AxisCrossing::Min) => min,
        (true, AxisCrossing::Max) => max,
        (true, AxisCrossing::At(v)) => clamp_soft(to_e(v), min, max),
        (false, x) => x.value(min, max),
    };
    let labels_moved = !horiz && (c.y_reversed || !c.cat_crosses.is_auto_zero());
    let labels_top = labels_moved && if c.y_reversed { cross_e <= min } else { cross_e >= max };
    CategoryCrossing { cross_e, labels_moved, labels_top }
}

struct AxisLines<'a> {
    plot: Rect,
    horiz: bool,
    /// Where the category axis crosses the value axis.
    cross: f64,
    /// Where a vertical value axis is drawn (a scatter chart's crossing of its X axis).
    val_x: f64,
    primary_ticks: &'a [f64],
    to_v: &'a dyn Fn(f64) -> f64,
    /// One category's band along the category axis, and the number of bands.
    band: f64,
    nspan: f64,
    /// Half a band when the categories sit on the band edges rather than their centres.
    offset: f64,
    /// On a date axis, the major step in bands that the labels use: tick marks sit only every
    /// `date_step` bands from the first date. `None` on a text axis (a tick at every band).
    date_step: Option<f64>,
    /// A scatter chart's X axis scale (low, high, major unit) and its value-to-position map.
    xscale: Option<(f64, f64, f64)>,
    to_x: &'a dyn Fn(f64) -> Option<f64>,
}

/// The category axis line's colour and width.
fn category_axis_line<'a>(rctx: &Ctx, c: &'a Chart) -> Option<ChartPen<'a>> {
    chart_line(rctx, c.cat_axis_line.as_ref(), if c.implicit_format { IMPLICIT_LINE } else { (Rgba::rgb(0xBF, 0xBF, 0xBF), 0.75) })
}

/// Most tick marks drawn on one axis.
const MAX_AXIS_TICKS: usize = 10_000;

/// Whether item `k` (a category, or a category boundary counted from the axis' start) is drawn
/// under a category axis interval (`c:tickLblSkip`/`c:tickMarkSkip`): every `n`-th from the first,
/// 0, n, 2n, ...; every item with no interval.
fn on_interval(interval: Option<u32>, k: usize) -> bool {
    interval.is_none_or(|n| k.is_multiple_of(n.max(1) as usize))
}

/// One tick mark of kind `kind` and length `len` at `pos` along an axis line lying at `at` across
/// it (`horizontal`: a horizontal line, `pos` an x); `out` is the sign of the direction away from
/// the plot.
fn add_tick(ax: &mut BezPath, kind: TickMark, len: f64, (horizontal, at, pos, out): (bool, f64, f64, f64)) {
    let (a, b) = match kind {
        TickMark::None => return,
        TickMark::Out => (0.0, len),
        TickMark::In => (-len, 0.0),
        TickMark::Cross => (-len, len),
    };
    let (a, b) = (at + a * out, at + b * out);
    if !(a.is_finite() && b.is_finite() && pos.is_finite()) {
        return;
    }
    if horizontal {
        ax.move_to((pos, a));
        ax.line_to((pos, b));
    } else {
        ax.move_to((a, pos));
        ax.line_to((b, pos));
    }
}

/// The category axis' tick marks (`c:majorTickMark`): at the category boundaries, at the
/// categories themselves when the value axis crosses at their centres, or at a scatter chart's X
/// major values. Category axes take no minor ticks.
fn category_ticks(ax: &mut BezPath, c: &Chart, ticks: AxisTicks, axes: &AxisLines<'_>) {
    let AxisLines { plot, horiz, cross, band, nspan, offset, date_step, xscale, to_x, .. } = *axes;
    let (horizontal, out) = if horiz { (false, -1.0) } else { (true, 1.0) };
    let mut tick = |pos: f64| add_tick(ax, ticks.major, IMPLICIT_TICK, (horizontal, cross, pos, out));
    match xscale.filter(|_| !horiz) {
        Some(sc) => {
            for v in axis_ticks(sc) {
                if let Some(x) = to_x(v) {
                    tick(x);
                }
            }
        }
        None => {
            let n = if nspan.is_finite() && nspan > 0.0 { (nspan.round() as usize).min(MAX_AXIS_TICKS) } else { 0 };
            let start = if horiz { plot.y0 } else { plot.x0 };
            // A date axis ticks at its major unit, the labels' step (in base units), not at
            // every base unit.
            let step = date_step.filter(|s| s.is_finite() && *s >= 1.0).unwrap_or(1.0);
            let at = |k: usize| k as f64 * step;
            // A text axis' tick interval (`c:tickMarkSkip`) counts from the axis' start, which is
            // the plot's far end on a backwards axis.
            let interval = c.cat_mark_skip.filter(|_| date_step.is_none());
            let backwards = horiz != c.cat_reversed;
            let from_start = |k: usize, last: usize| if backwards { last.saturating_sub(k) } else { k };
            if c.cat_ticks_mid || offset > 0.0 {
                (0..n)
                    .filter(|&k| on_interval(interval, from_start(k, n.saturating_sub(1))))
                    .map(at)
                    .take_while(|&p| p < n as f64 - 1e-9)
                    .for_each(|p| tick(start + band * (p + 0.5 - offset)));
            } else {
                (0..=n)
                    .filter(|&k| on_interval(interval, from_start(k, n)))
                    .map(at)
                    .take_while(|&p| p <= nspan + 1e-9)
                    .for_each(|p| tick(start + band * p));
            }
        }
    }
}

/// The value axis' tick marks: major ones at each major value, minor ones (half as long) five to
/// a major unit.
fn value_ticks(ax: &mut BezPath, ticks: AxisTicks, axes: &AxisLines<'_>) {
    let AxisLines { plot, horiz, val_x, primary_ticks, to_v, .. } = *axes;
    let (horizontal, at, out) = if horiz { (true, plot.y1, 1.0) } else { (false, val_x, -1.0) };
    for &v in primary_ticks.iter().take(MAX_AXIS_TICKS) {
        add_tick(ax, ticks.major, IMPLICIT_TICK, (horizontal, at, to_v(v), out));
    }
    if ticks.minor != TickMark::None {
        for w in primary_ticks.windows(2).take(MAX_AXIS_TICKS) {
            if let [a, b] = *w {
                let (pa, pb) = (to_v(a), to_v(b));
                for k in 1..5 {
                    add_tick(ax, ticks.minor, IMPLICIT_TICK / 2.0, (horizontal, at, pa + (pb - pa) * f64::from(k) / 5.0, out));
                }
            }
        }
    }
}

/// The category and value axis lines with their tick marks: the file's (`c:majorTickMark`,
/// `c:minorTickMark`), or on a chart without them the value axis' implicit outside ticks.
fn draw_axis_lines(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, axes: AxisLines<'_>) {
    let AxisLines { plot, horiz, cross, val_x, primary_ticks, to_v, .. } = axes;
    let implicit = c.implicit_format;
    // Category axis line.
    if let Some(line) = category_axis_line(rctx, c) {
        let mut ax = BezPath::new();
        if horiz {
            ax.move_to((cross, plot.y0));
            ax.line_to((cross, plot.y1));
        } else {
            ax.move_to((plot.x0, cross));
            ax.line_to((plot.x1, cross));
        }
        if let Some(t) = c.cat_ticks.filter(|_| !c.x_hidden) {
            category_ticks(&mut ax, c, t, &axes);
        }
        stroke_chart_line(ctx, m, &ax, line);
    }
    // Value axis line: only where the file draws one, or (implicitly) on an imported chart, with
    // outside tick marks at the major units.
    let val_line = match &c.val_axis_line {
        Some(l) => chart_line(rctx, Some(l), IMPLICIT_LINE),
        None => implicit.then_some(IMPLICIT_LINE.into()),
    };
    if let Some(line) = val_line.filter(|_| !c.y_hidden) {
        let mut ax = BezPath::new();
        if horiz {
            ax.move_to((plot.x0, plot.y1));
            ax.line_to((plot.x1, plot.y1));
        } else {
            ax.move_to((val_x, plot.y0));
            ax.line_to((val_x, plot.y1));
        }
        match c.val_ticks {
            Some(t) => value_ticks(&mut ax, t, &axes),
            None if c.val_axis_line.is_none() => {
                for &v in primary_ticks {
                    let pos = to_v(v);
                    if horiz {
                        ax.move_to((pos, plot.y1));
                        ax.line_to((pos, plot.y1 + IMPLICIT_TICK));
                    } else {
                        ax.move_to((val_x - IMPLICIT_TICK, pos));
                        ax.line_to((val_x, pos));
                    }
                }
            }
            None => {}
        }
        stroke_chart_line(ctx, m, &ax, line);
    }
}

/// Diameter of a bubble series' legend dot, in points, as PowerPoint draws it.
const LEGEND_DOT_DIAMETER: f64 = 10.0;
/// A filled series' square legend key, as a fraction of the legend text size (PowerPoint's PDF export).
const LEGEND_SQUARE_KEY_EM: f64 = 0.5493;
/// The space from that key's right edge to the text origin, as a fraction of the text size.
const LEGEND_SQUARE_KEY_GAP_EM: f64 = 0.25;
/// A measured row legend's space after each entry: `size x (EM + PER_ENTRY_EM x min(n, MAX_COUNT))
/// + TEXT_SHARE x mean text width` (fitted to PowerPoint's PDF export, see `draw_legend`).
const LEGEND_ROW_GAP_EM: f64 = 0.28;
const LEGEND_ROW_GAP_PER_ENTRY_EM: f64 = 0.045;
const LEGEND_ROW_GAP_MAX_COUNT: usize = 6;
const LEGEND_ROW_GAP_TEXT_SHARE: f64 = 0.163;

#[derive(Clone)]
struct LegendItem<'a> {
    name: String,
    paint: Paint,
    outline: Option<ChartPen<'a>>,
    line_width: Option<f64>,
    /// A line series' dash, drawn in its legend key line.
    line_dash: Option<&'a deckcraft_model::style::Dash>,
    marker: Option<(String, f64, MarkerPaint)>,
    /// The key is a round dot (a bubble series) rather than a square.
    round: bool,
}

struct LegendDraw<'a, 'ctx> {
    rctx: &'a Ctx<'ctx>,
    chart: &'a Chart,
    transform: Affine,
    items: &'a [LegendItem<'a>],
    base: f64,
    text_color: Rgba,
    width: f64,
    /// The chart frame's height (a hand-placed legend box is a fraction of it).
    height: f64,
    /// Size the legend from its measured text and set it apart by PowerPoint's gap (automatic
    /// layout); otherwise from an estimate of its text.
    measured: bool,
    /// A right legend whose entries end [`AUTO_PAD_RIGHT`] from the frame's right edge, as PowerPoint
    /// places a flat pie's, rather than at the edge of the inset chart area.
    hug_right: bool,
    /// A right legend whose widest entry's measured text ends [`RIGHT_LEGEND_TEXT_END`] from the
    /// frame's right edge, as PowerPoint places a 3-D chart's automatic right legend. The plot keeps
    /// the room the legend block leaves.
    hug_text: bool,
    /// With `hug_right`, the plot ends [`LEGEND_GAP`] times the text size left of the legend's keys
    /// (a 3-D pie, measured: PowerPoint's pie box ends ~14 pt before 18 pt entries' keys).
    plot_to_keys: bool,
}

/// Where PowerPoint ends the text of an automatically placed right legend on a 3-D chart: this
/// many points plus [`RIGHT_LEGEND_TEXT_END_EM`] times the text size inside the frame's right edge
/// (measured: 19.1 pt at 18 pt text, on a clustered 3-D column chart in a 648 x 452.7 pt frame).
/// A chart with a depth (series) axis, whose labels already stand right of the plot box, ends it
/// at the 2-D margin instead, [`AUTO_PAD_RIGHT`] alone (measured: the legend text ends ~11 pt inside
/// the edge, as a 2-D chart's, on a standard-grouping 3-D column chart in a 648 x 356.37 pt frame).
/// Two measurements only: they tell the two cases apart by the depth axis, which is the plot's
/// difference, not by the frame's height.
const RIGHT_LEGEND_TEXT_END: f64 = AUTO_PAD_RIGHT;
const RIGHT_LEGEND_TEXT_END_EM: f64 = 0.48;

fn legend_key_width(item: &LegendItem<'_>, line_keys: bool, has_stroked_line: bool, mixed_key_slot: f64, base: f64) -> f64 {
    if has_stroked_line && (item.line_width.is_some() || (item.marker.is_none() && !item.round)) {
        mixed_key_slot
    } else if item.line_width.is_some() && line_keys {
        19.25 + item.line_width.unwrap_or(0.0)
    } else if item.line_width.is_some() || item.marker.is_some() {
        base * 23.0 / 18.0
    } else if item.marker.is_none() && !item.round {
        base * LEGEND_SQUARE_KEY_EM
    } else {
        base * 0.7
    }
}

/// The space between a stroked line key and its text, as a share of the legend's text size, in a
/// legend with no filled square key (line and scatter charts). Measured on PowerPoint's PDF export
/// of two decks (18 pt Calibri, right legend, chart styles 2 and 18, with and without markers): the
/// text's ink begins 0.96-1.44 pt after the key's round-capped ink, so with the first letter's own
/// side bearing (~0.84 pt) the text box starts only a fraction of a point after the key.
const LEGEND_LINE_KEY_GAP_EM: f64 = 0.02;

/// The space after an entry's key. `has_stroked_line` is set for a line, scatter or combo legend
/// with a stroked line key: its line keys and filled square keys share one slot
/// ([`legend_key_width`]), and PowerPoint starts all their texts at one x, right after that slot
/// (see [`LEGEND_LINE_KEY_GAP_EM`]; measured on its PDF export of a 3 bar + 2 line combo chart,
/// 18 pt Calibri, right legend: every row's text ink begins at 533.76 pt).
fn legend_key_gap(item: &LegendItem<'_>, has_stroked_line: bool, base: f64) -> f64 {
    let shared_slot = item.line_width.is_some() || (item.marker.is_none() && !item.round);
    if item.marker.is_some() && item.line_width.is_none() {
        0.0
    } else if has_stroked_line && shared_slot {
        base * LEGEND_LINE_KEY_GAP_EM
    } else if item.line_width.is_none() && item.marker.is_none() && !item.round {
        base * LEGEND_SQUARE_KEY_GAP_EM
    } else {
        base * 0.3
    }
}

struct LegendKeyLayout {
    vertical: bool,
    line_keys: bool,
    has_stroked_line: bool,
    mixed_key_slot: f64,
    row_gap: Option<f64>,
}

fn draw_legend(ctx: &mut dyn Canvas, draw: &LegendDraw<'_, '_>, area: Rect) -> Rect {
    let rctx = draw.rctx;
    let c = draw.chart;
    let base = draw.base;
    let text_col = draw.text_color;
    // Each entry's text: its own size, weight and colour (`c:legendEntry`) over the legend's.
    let own = |i: usize| c.legend_entries.iter().find(|e| usize::try_from(e.idx).ok() == Some(i));
    // An entry the file deletes (`c:legendEntry/c:delete`) is left out and the others close up;
    // its series is still plotted. With every entry deleted no legend is drawn.
    let mut shown: Vec<LegendItem<'_>> = Vec::with_capacity(draw.items.len());
    let mut styles: Vec<(f64, bool, Rgba)> = Vec::with_capacity(draw.items.len());
    for (i, item) in draw.items.iter().enumerate() {
        let e = own(i);
        if e.is_some_and(|e| e.deleted) {
            continue;
        }
        let size = e.and_then(|e| e.size).filter(|v| v.is_finite() && *v > 0.0).map_or(base, |v| v.min(400.0));
        let col = e.and_then(|e| e.color.as_ref()).map_or(text_col, |cr| rctx.color(cr, None));
        shown.push(item.clone());
        styles.push((size, e.and_then(|e| e.bold).unwrap_or(false), col));
    }
    draw_shown_legend(ctx, &LegendDraw { items: &shown, ..*draw }, area, &styles)
}

/// Lays out and draws the legend's shown entries (`draw.items`), each in its own text style.
fn draw_shown_legend(ctx: &mut dyn Canvas, draw: &LegendDraw<'_, '_>, area: Rect, styles: &[(f64, bool, Rgba)]) -> Rect {
    let rctx = draw.rctx;
    let c = draw.chart;
    let legend_items = draw.items;
    let base = draw.base;
    let width = draw.width;
    let Some(pos) = c.legend.as_ref().filter(|_| !legend_items.is_empty()) else { return area };
    let vertical = matches!(pos.as_str(), "l" | "r" | "tr");
    // A filled series' square key (bar, column, area, pie): PowerPoint draws it 0.5493 x the legend
    // text size (9.89 pt at 18 pt, 4.94 pt at 9 pt, on its PDF export) and starts the text 0.25 x
    // the size after it. A bubble series' round dot keeps its own slot.
    let filled_square = |item: &LegendItem<'_>| item.line_width.is_none() && item.marker.is_none() && !item.round;
    let line_keys = matches!(c.kind, ChartType::Line | ChartType::LineMarkers | ChartType::Scatter | ChartType::Combo);
    let has_stroked_line = line_keys && legend_items.iter().any(|item| item.line_width.is_some());
    let mixed_key_slot = if has_stroked_line { 19.25 + legend_items.iter().filter_map(|item| item.line_width).fold(0.0_f64, f64::max) } else { 0.0 };
    let key_width = |item: &LegendItem<'_>| legend_key_width(item, line_keys, has_stroked_line, mixed_key_slot, base);
    // A marker drawn without its line (a scatter series whose line is `a:noFill`) sits centred in
    // the line key's slot, and PowerPoint starts the text right after that slot: measured on its
    // PDF, the text begins 10.4 pt right of the marker's centre at 18 pt (half the 23 pt slot).
    let key_gap = |item: &LegendItem<'_>| legend_key_gap(item, has_stroked_line, base);
    let text_ws: Vec<f64> = legend_items
        .iter()
        .zip(styles)
        .map(|(item, &(sz, bold, _))| {
            if draw.measured {
                let text = deckcraft_model::chart::AxisLabelText { bold: bold.then_some(true), ..Default::default() };
                axis_label_extent(rctx, &item.name, sz, &text).0
            } else {
                item.name.chars().count() as f64 * sz * 0.55
            }
        })
        .collect();
    // Each entry's key and text, and the space after it in a row.
    let entry_w = |i: usize, item: &LegendItem| text_ws.get(i).copied().unwrap_or(0.0) + key_width(item) + key_gap(item);
    // The space after an entry's text, before the next key. A measured row legend (`b`, `t`) takes
    // PowerPoint's: one value for every entry of the row, growing with the entries' mean text width
    // and (up to six) with their count. Least-squares fit to PowerPoint's PDF export of 12 bottom
    // legends (9-12 pt Calibri and Aptos, 2-8 entries, 24-41 pt texts), within 0.26 pt of each.
    let any_row_gap = if draw.measured && !text_ws.is_empty() {
        let mean_w = text_ws.iter().sum::<f64>() / text_ws.len() as f64;
        let count = text_ws.len().min(LEGEND_ROW_GAP_MAX_COUNT) as f64;
        let g = base * (LEGEND_ROW_GAP_EM + LEGEND_ROW_GAP_PER_ENTRY_EM * count) + LEGEND_ROW_GAP_TEXT_SHARE * mean_w;
        if g.is_finite() && g >= 0.0 { Some(g) } else { None }
    } else {
        None
    };
    let row_gap = any_row_gap.filter(|_| !vertical);
    // The block is sized and centred with 0.6 x size after each entry: PowerPoint keeps the first
    // entry there and the wider row gap only moves the later entries right (measured on its PDF
    // export: the first text within 0.2 pt of that place, the later ones a whole gap further).
    let item_ws: Vec<f64> = legend_items.iter().enumerate().map(|(i, item)| entry_w(i, item) + base * 0.6).collect();
    // A measured legend ends at its last entry's text.
    let trail = if draw.measured { base * 0.6 } else { 0.0 };
    let tallest = styles.iter().map(|s| s.0).fold(base, f64::max);
    let size = if vertical {
        ((item_ws.iter().copied().fold(0.0, f64::max) - trail).min(width * 0.4), styles.iter().map(|s| legend_row_pitch(s.0)).sum::<f64>())
    } else {
        ((item_ws.iter().sum::<f64>() - trail).min(width * 0.9), tallest * 1.4)
    };
    if let Some(manual) = manual_legend_box(c) {
        let frame = Rect::new(manual.x * width, manual.y * draw.height, (manual.x + manual.width) * width, (manual.y + manual.height) * draw.height);
        let (origin, vertical, row_gap) = manual_legend_origin(frame, &item_ws, base, styles, any_row_gap);
        draw_legend_entries(ctx, draw, origin, styles, LegendKeyLayout { vertical, line_keys, has_stroked_line, mixed_key_slot, row_gap });
        // A hand-placed legend leaves the plot where it was, as an overlaid one does.
        return area;
    }
    let mut gap = base * if draw.measured { LEGEND_GAP } else { 0.5 };
    // The plot's place beside a side legend was fitted to PowerPoint (LEGEND_GAP, 3-D margins) when
    // square keys took a 1.0 x size slot (0.7 key, 0.3 gap). PowerPoint's own slot is smaller and its
    // plot ends where it did: beside square keys the gap to the plot takes the difference.
    if matches!(pos.as_str(), "l" | "r" | "tr") && legend_items.iter().any(filled_square) {
        gap += base * (1.0 - LEGEND_SQUARE_KEY_EM - LEGEND_SQUARE_KEY_GAP_EM);
    }
    let (mut origin, mut plot_area) = legend_layout(pos, size, area, gap, c.legend_overlay);
    if draw.hug_right && pos.as_str() == "r" {
        // The block above ends with the space after its widest entry (an estimated legend keeps
        // it); PowerPoint puts the entries' end, not that space, at the chart's inner margin. The
        // plot area keeps the room the full block leaves, so the pie stays where PowerPoint centres it.
        let spare = if draw.measured { 0.0 } else { base * 0.6 };
        origin.x = origin.x.max(width - AUTO_PAD_RIGHT - (size.0 - spare));
        let end = origin.x - base * LEGEND_GAP;
        if draw.plot_to_keys && end.is_finite() {
            plot_area.x1 = end.max(plot_area.x0);
        }
    } else if draw.hug_text && pos.as_str() == "r" {
        // The entries' measured extent (key, gap, text): the widest one's text ends at PowerPoint's
        // margin. Never left of where the block already sits (a legend capped at 40 % keeps its place).
        let widest = legend_items
            .iter()
            .zip(styles)
            .map(|(item, &(sz, bold, _))| {
                let text = deckcraft_model::chart::AxisLabelText { bold: bold.then_some(true), ..Default::default() };
                axis_label_extent(rctx, &item.name, sz, &text).0 + key_width(item) + key_gap(item)
            })
            .fold(0.0, f64::max);
        // Depth rows (`c:grouping val="standard"`, one row per series) carry the series axis.
        let series_axis = c.view3d.as_ref().is_some_and(|v| v.series_rows) && !c.kind.stacked() && c.series.len() > 1;
        let end = width - RIGHT_LEGEND_TEXT_END - if series_axis { 0.0 } else { base * RIGHT_LEGEND_TEXT_END_EM };
        if end.is_finite() && widest.is_finite() {
            origin.x = origin.x.max(end - widest);
        }
        // PowerPoint centres the rows without the spacing after the last one (measured on the
        // 648 x 356.37 pt chart: the entries sit 2 pt lower than a block of whole row pitches).
        if origin.y > area.y0 {
            origin.y += LEGEND_ROW_PITCH_PT / 2.0;
        }
    } else if vertical && !draw.hug_text && matches!(pos.as_str(), "l" | "r") && origin.y > area.y0 {
        // PowerPoint centres the entries themselves, not the spacing after the last one: the
        // middle entry's key sits on the centre (measured on its PDF export, 648 x 356.4 pt frame,
        // 18 pt Calibri, three series: Series 2's key centre 0.2 pt from the frame's centre).
        if let Some(&(sz, _, _)) = styles.last() {
            let spare = legend_row_pitch(sz) - sz.max(base) * 1.3;
            if spare.is_finite() && spare > 0.0 {
                origin.y += spare / 2.0;
            }
        }
    }
    draw_legend_entries(ctx, draw, origin, styles, LegendKeyLayout { vertical, line_keys, has_stroked_line, mixed_key_slot, row_gap });
    plot_area
}

/// The legend's hand-placed box (`c:legend/c:layout/c:manualLayout`, edge mode) when it is usable.
fn manual_legend_box(c: &Chart) -> Option<deckcraft_model::chart::ManualLayout> {
    c.legend_layout.filter(|l| l.is_valid())
}

/// Where a legend in the hand-placed box `frame` starts, whether its entries run in a column, and
/// the space after each entry of a row. The entries form one row when they fit side by side in the
/// box's width (with the spacing a bottom legend's row uses), else one column; the block is centred
/// in the box both ways and may overflow it. `item_ws` holds each entry's width plus 0.6 x `base`
/// (see [`draw_legend`]); `row_gap` is the measured row spacing, if any.
fn manual_legend_origin(frame: Rect, item_ws: &[f64], base: f64, styles: &[(f64, bool, Rgba)], row_gap: Option<f64>) -> (Point, bool, Option<f64>) {
    let spare = base * 0.6;
    let n = item_ws.len();
    // An entry's own extent and what follows it in a row.
    let entry = |i: usize| item_ws.get(i).copied().unwrap_or(0.0) - spare;
    let after = |i: usize| row_gap.unwrap_or_else(|| styles.get(i).map_or(base, |s| s.0) * 0.6);
    let row_w = (0..n).map(entry).sum::<f64>() + (0..n.saturating_sub(1)).map(after).sum::<f64>();
    let tallest = styles.iter().map(|s| s.0).fold(base, f64::max);
    let (cx, cy) = ((frame.x0 + frame.x1) / 2.0, (frame.y0 + frame.y1) / 2.0);
    if row_w.is_finite() && row_w <= frame.width() {
        return (Point::new(cx - row_w / 2.0, cy - tallest * 0.65), false, row_gap);
    }
    // A column: whole row pitches between entries, the last entry's own line height at the end.
    let col_w = (0..n).map(entry).fold(0.0, f64::max);
    let pitches = styles.iter().rev().skip(1).map(|s| legend_row_pitch(s.0)).sum::<f64>();
    let col_h = pitches + styles.last().map_or(base, |s| s.0.max(base)) * 1.3;
    (Point::new(cx - col_w / 2.0, cy - col_h / 2.0), true, None)
}

fn draw_legend_entries(ctx: &mut dyn Canvas, draw: &LegendDraw<'_, '_>, origin: Point, styles: &[(f64, bool, Rgba)], layout: LegendKeyLayout) {
    let rctx = draw.rctx;
    let m = draw.transform;
    let base = draw.base;
    let legend_items = draw.items;
    let (mut x, mut y) = (origin.x, origin.y);
    for (item, &(sz, bold, col)) in legend_items.iter().zip(styles) {
        let LegendItem { name, paint, outline, line_width, line_dash, marker, round } = item;
        let kw = legend_key_width(item, layout.line_keys, layout.has_stroked_line, layout.mixed_key_slot, base);
        if let (Some(lw), Paint::Color(col)) = (line_width, paint) {
            let mut key = BezPath::new();
            let line_width = 19.25;
            let line_x = x + (kw - line_width) * 0.5;
            key.move_to((line_x, y + base * 0.65));
            key.line_to((line_x + line_width, y + base * 0.65));
            ctx.set_transform(m);
            ctx.set_paint(color(*col, 1.0));
            ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(*lw).with_caps(kurbo::Cap::Round), *line_dash, &key));
            ctx.stroke_path(&key);
        } else if marker.is_none() {
            let key = if *round {
                kurbo::Circle::new((x + kw * 0.5, y + base * 0.65), LEGEND_DOT_DIAMETER / 2.0).to_path(0.1)
            } else {
                // Centred where the old 0.7-size key was centred (0.65 x the size down).
                let cy = y + base * 0.65;
                let square = item.line_width.is_none() && item.marker.is_none() && !item.round;
                let drawn_width = if layout.has_stroked_line && square { 19.25 } else { kw };
                let drawn_height = if layout.has_stroked_line && square { base * LEGEND_SQUARE_KEY_EM } else { kw };
                let key_x = x + (kw - drawn_width) * 0.5;
                Rect::new(key_x, cy - drawn_height / 2.0, key_x + drawn_width, cy + drawn_height / 2.0).to_path(0.1)
            };
            fill_path_with(ctx, paint, &key, m);
            if let Some(o) = outline.filter(|o| o.width > 0.0) {
                ctx.set_transform(m);
                ctx.set_paint(color(o.col, 1.0));
                ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(o.width.min(base * 0.2)), o.dash, &key));
                ctx.stroke_path(&key);
            }
        }
        if let Some((symbol, size, paint)) = marker {
            draw_marker(ctx, Point::new(x + kw * 0.5, y + base * 0.65), symbol, *size, paint, m);
        }
        let key_gap = legend_key_gap(item, layout.has_stroked_line, base);
        let text_width = if draw.measured {
            let text = deckcraft_model::chart::AxisLabelText { bold: bold.then_some(true), ..Default::default() };
            axis_label_extent(rctx, &item.name, sz, &text).0
        } else {
            item.name.chars().count() as f64 * sz * 0.55
        };
        let tw = text_width + kw + key_gap;
        label(
            ctx,
            rctx,
            m,
            name,
            Rect::new(x + kw + key_gap, y, x + kw + key_gap + tw, y + sz.max(base) * 1.3),
            LabelStyle { size: sz, align: Align::Left, anchor: Anchor::Middle, col, bold },
        );
        if layout.vertical {
            y += legend_row_pitch(sz);
        } else {
            x += tw + layout.row_gap.unwrap_or(sz * 0.6);
        }
    }
}

fn build_legend_items<'a>(rctx: &Ctx, c: &'a Chart, pie: bool, waterfall: bool) -> Vec<LegendItem<'a>> {
    let mut items = legend_items_in_order(rctx, c, pie, waterfall);
    // A stacked area chart's vertical legend lists its series top-down, as they are stacked.
    // A clustered horizontal bar chart's legend runs in the order its bars run up each category,
    // wherever it sits (PowerPoint lists a bottom legend's keys last series first too).
    let vertical_area = matches!(c.kind, ChartType::StackedArea | ChartType::PercentArea) && matches!(c.legend.as_deref(), Some("l" | "r" | "tr"));
    if vertical_area || (c.kind == ChartType::Bar && c.legend.is_some()) {
        items.reverse();
    }
    items
}

fn legend_items_in_order<'a>(rctx: &Ctx, c: &'a Chart, pie: bool, waterfall: bool) -> Vec<LegendItem<'a>> {
    if waterfall {
        ["Increase", "Decrease", "Total"]
            .iter()
            .enumerate()
            .map(|(i, n)| LegendItem {
                name: n.to_string(),
                paint: Paint::Color(series_color(rctx, c, i)),
                outline: None,
                line_width: None,
                line_dash: None,
                marker: None,
                round: false,
            })
            .collect()
    } else if matches!(c.kind, ChartType::Treemap | ChartType::Sunburst) {
        // A hierarchy's legend names its top-level groups.
        c.category_tree()
            .iter()
            .enumerate()
            .map(|(i, n)| LegendItem {
                name: n.name.clone(),
                paint: Paint::Color(series_color(rctx, c, i)),
                outline: None,
                line_width: None,
                line_dash: None,
                marker: None,
                round: false,
            })
            .collect()
    } else if matches!(c.kind, ChartType::Funnel | ChartType::RegionMap) {
        // A map draws its own colour scale.
        vec![]
    } else if c.kind == ChartType::Surface {
        // A surface chart's legend lists its value bands, lowest first: a filled key, or a
        // wireframe's line key.
        crate::surface::legend_bands(rctx, c)
            .into_iter()
            .map(|(name, fill, line)| LegendItem {
                name,
                paint: Paint::Color(fill.unwrap_or(line)),
                outline: None,
                line_width: fill.is_none().then_some(crate::surface::WIRE_WIDTH),
                line_dash: None,
                marker: None,
                round: false,
            })
            .collect()
    } else if pie {
        // A key shows its slice's paint: the point's own fill flat, else the style's fill.
        let key_paint = |i: usize| {
            let col = series_color(rctx, c, i);
            match c.series.first() {
                Some(s) => match s.point_fills.iter().find(|(k, _)| *k == i) {
                    Some((_, f)) => paint_of(rctx, Some(f), col),
                    None => styled_paint(rctx, c, col),
                },
                None => Paint::Color(col),
            }
        };
        (0..c.categories.len())
            .map(|i| LegendItem {
                name: c.category_label(i),
                paint: key_paint(i),
                outline: None,
                line_width: None,
                line_dash: None,
                marker: None,
                round: false,
            })
            .collect()
    } else {
        c.series
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let k = c.series_kind(s);
                if k == ChartType::Bubble {
                    // A bubble series' key is one dot in the bubbles' paint: no line, no marker.
                    let paint = match s.fill {
                        None => styled_paint(rctx, c, series_color(rctx, c, i)),
                        Some(_) => paint_of(rctx, s.fill.as_ref(), series_color(rctx, c, i)),
                    };
                    return LegendItem {
                        name: s.name.clone(),
                        paint,
                        outline: bar_outline(rctx, s),
                        line_width: None,
                        line_dash: None,
                        marker: None,
                        round: true,
                    };
                }
                let line =
                    !k.is_bar_like() && !matches!(k, ChartType::Area | ChartType::StackedArea | ChartType::PercentArea | ChartType::FilledRadar);
                if line {
                    let marker = if has_markers(k, s) {
                        let symbol = s.marker.as_deref().filter(|s| *s != "auto").unwrap_or(automatic_marker_symbol(i));
                        (symbol != "none").then(|| {
                            // An explicit size is capped at 7; an automatic one is the plot's
                            // (10 for a style 17-24 markers-only scatter, as PowerPoint's key).
                            let size = match s.marker_size.filter(|v| v.is_finite()) {
                                Some(v) => v.clamp(2.0, 7.0),
                                None => automatic_marker_size(c, k, s).clamp(2.0, 10.0),
                            };
                            let width = s.line.as_ref().and_then(|l| l.width).filter(|w| w.is_finite() && *w > 0.0).unwrap_or(2.25).clamp(0.25, 20.0);
                            let paint = marker_paint(
                                rctx,
                                s.marker_fill.as_ref(),
                                s.marker_line.as_ref(),
                                series_line(rctx, c, i, s),
                                width,
                                series_line_hidden(s),
                            );
                            // Chart styles 17-24 give an automatic marker interior the style's
                            // fill, as in the plot.
                            let mut paint = paint;
                            if s.marker_fill.is_none() {
                                paint.fill = styled_paint(rctx, c, series_line(rctx, c, i, s));
                            }
                            // The legend's marker outline has round joins: PowerPoint's size-7 marker
                            // with a 3.5 pt outline measures 10-11 pt (7 + 3.5) on its PDF, where a
                            // mitred triangle tip would reach 12.7 pt.
                            (symbol.to_string(), size, MarkerPaint { round_join: true, ..paint })
                        })
                    } else {
                        None
                    };
                    LegendItem {
                        name: s.name.clone(),
                        paint: if marker.is_none() && matches!(s.line.as_ref().and_then(|l| l.fill.as_ref()), Some(Fill::None)) {
                            Paint::Nothing
                        } else {
                            Paint::Color(series_line(rctx, c, i, s))
                        },
                        outline: None,
                        marker,
                        round: false,
                        line_dash: line_dash(s.line.as_ref()),
                        line_width: (!matches!(s.line.as_ref().and_then(|l| l.fill.as_ref()), Some(Fill::None))).then(|| {
                            s.line
                                .as_ref()
                                .and_then(|l| l.width)
                                .filter(|w| w.is_finite() && *w > 0.0)
                                .unwrap_or(default_line_width(c))
                                .clamp(0.25, 20.0)
                        }),
                    }
                } else if k.is_bar_like() {
                    // A key with no fill of its own carries its bars' paint (styles 17–24: the
                    // theme's intense gradient, laid out over the key's own box).
                    let paint = match &s.fill {
                        None => styled_paint(rctx, c, series_color(rctx, c, i)),
                        f => paint_of(rctx, f.as_ref(), series_color(rctx, c, i)),
                    };
                    LegendItem {
                        name: s.name.clone(),
                        paint,
                        outline: bar_outline(rctx, s),
                        line_width: None,
                        line_dash: None,
                        marker: None,
                        round: false,
                    }
                } else {
                    LegendItem {
                        name: s.name.clone(),
                        paint: Paint::Color(series_fill(rctx, c, i, Some(s))),
                        outline: None,
                        line_width: None,
                        line_dash: None,
                        marker: None,
                        round: false,
                    }
                }
            })
            .collect()
    }
}

struct GridlineDrawing<'a, 'ctx> {
    rctx: &'a Ctx<'ctx>,
    chart: &'a Chart,
    transform: Affine,
    area: Rect,
    plot: Rect,
    horiz: bool,
    base: f64,
    text_color: Rgba,
    /// The gap between the value labels and the plot, in points.
    label_gap: f64,
    /// The vertical value axis' labels end `label_gap` left of this: the plot's left edge, or a
    /// scatter chart's Y axis line where it crosses inside the plot.
    label_x: f64,
    /// The gap between the plot's bottom and a horizontal value axis' labels, in points.
    under_gap: f64,
    /// Major and minor gridlines' colour and width; `None`: not drawn.
    grid_line: Option<ChartPen<'a>>,
    minor_line: Option<ChartPen<'a>>,
    min: f64,
    max: f64,
    step: f64,
    log: Option<(f64, (f64, f64, f64))>,
    primary_ticks: &'a [f64],
    second: Option<(f64, f64, f64)>,
    to_v: &'a dyn Fn(f64) -> f64,
    to_axis: &'a dyn Fn(bool, f64) -> f64,
}

fn draw_gridlines(ctx: &mut dyn Canvas, draw: &GridlineDrawing<'_, '_>) {
    let c = draw.chart;
    let m = draw.transform;
    let plot = draw.plot;
    let horiz = draw.horiz;
    let min = draw.min;
    let max = draw.max;
    let step = draw.step;
    let log = draw.log;
    let primary_ticks = draw.primary_ticks;
    let to_v = draw.to_v;
    // Minor gridlines, under the major ones: five to a major unit.
    if let Some(line) = draw.minor_line.filter(|_| c.minor_gridlines) {
        let minor = step / 5.0;
        let n = if minor > 0.0 { (((max - min) / minor).round() as i64).clamp(1, 500) } else { 1 };
        let mut g = BezPath::new();
        for k in (0..=n).filter(|k| k % 5 != 0) {
            // On a logarithmic axis `min`, `max` and `step` are exponents of the base.
            let e = min + k as f64 * minor;
            let pos = to_v(log.map_or(e, |(b, _)| b.powf(e)));
            if horiz {
                g.move_to((pos, plot.y0));
                g.line_to((pos, plot.y1));
            } else {
                g.move_to((plot.x0, pos));
                g.line_to((plot.x1, pos));
            }
        }
        stroke_chart_line(ctx, m, &g, line);
    }
    for &v in primary_ticks {
        let pos = to_v(v);
        let mut g = BezPath::new();
        if horiz {
            g.move_to((pos, plot.y0));
            g.line_to((pos, plot.y1));
        } else {
            g.move_to((plot.x0, pos));
            g.line_to((plot.x1, pos));
        }
        if let Some(line) = draw.grid_line.filter(|_| c.gridlines) {
            stroke_chart_line(ctx, m, &g, line);
        }
    }
}

/// What the category (or X value) axis' gridlines are drawn from.
struct CategoryGridlines<'a, 'b> {
    rctx: &'a Ctx<'b>,
    chart: &'a Chart,
    transform: Affine,
    plot: Rect,
    horiz: bool,
    /// One category's share of the category axis, in points.
    band: f64,
    /// Category slots along the axis.
    nspan: f64,
    /// Half a band when the categories sit on the band edges (see `CategorySlots::offset`).
    offset: f64,
    /// A date axis' major ticks, as slots.
    date_ticks: Option<&'a [f64]>,
    /// The slots run against the axis (a reversed axis, or down a horizontal bar chart's).
    backwards: bool,
    /// A scatter or bubble chart's X axis scale (minimum, maximum, major unit).
    xscale: Option<(f64, f64, f64)>,
    implicit: bool,
}

/// Gridlines of the axis that runs along the categories (`c:majorGridlines`/`c:minorGridlines` on
/// a `c:catAx`, `c:dateAx` or a scatter chart's X `c:valAx`): at every X tick of a scatter or
/// bubble chart (minor: five to a major unit); at the category boundaries of a category chart, or
/// at the category centres when the value axis crosses there (`midCat`). Vertical lines, or
/// horizontal ones on a horizontal bar chart. Drawn under the series, as the value gridlines.
fn draw_category_gridlines(ctx: &mut dyn Canvas, d: &CategoryGridlines<'_, '_>) {
    let c = d.chart;
    if !c.cat_gridlines && !c.cat_minor_gridlines {
        return;
    }
    const MAX_LINES: f64 = 1000.0;
    let plot = d.plot;
    let line_at = |g: &mut BezPath, pos: f64| {
        if !pos.is_finite() {
            return;
        }
        if d.horiz {
            g.move_to((plot.x0, pos));
            g.line_to((plot.x1, pos));
        } else {
            g.move_to((pos, plot.y0));
            g.line_to((pos, plot.y1));
        }
    };
    let fallback = |modern: Rgba| if d.implicit { IMPLICIT_LINE } else { (modern, 0.75) };
    let major_line = chart_line(d.rctx, c.cat_gridline_line.as_ref(), fallback(Rgba::rgb(0xD9, 0xD9, 0xD9))).filter(|_| c.cat_gridlines);
    let minor_line = chart_line(d.rctx, c.cat_minor_gridline_line.as_ref(), fallback(Rgba::rgb(0xF2, 0xF2, 0xF2))).filter(|_| c.cat_minor_gridlines);
    let (mut major, mut minor) = (BezPath::new(), BezPath::new());
    if let Some((lo, hi, step)) = d.xscale.filter(|_| !d.horiz) {
        let span = positive_span(hi - lo);
        let to_x = |v: f64| plot.x0 + (v - lo) / span * plot.width();
        if step > 0.0 && step.is_finite() {
            let n = ((hi - lo) / step).round().clamp(0.0, MAX_LINES) as i64;
            for k in 0..=n * 5 {
                let v = lo + k as f64 * step / 5.0;
                if k % 5 == 0 {
                    line_at(&mut major, to_x(v));
                } else {
                    line_at(&mut minor, to_x(v));
                }
            }
        }
    } else if d.band > 0.0 && d.band.is_finite() {
        // Slot `s` covers `s..s + 1` from the plot's left (or top) edge.
        let at = |slot: f64| if d.horiz { plot.y0 + slot * d.band } else { plot.x0 + slot * d.band };
        let n = d.nspan.round().clamp(0.0, MAX_LINES) as i64;
        match d.date_ticks {
            Some(ticks) => {
                for &t in ticks.iter().take(MAX_LINES as usize) {
                    // The tick's slot, and where its band starts along the axis' direction.
                    let slot = if d.backwards { d.nspan - 1.0 - t } else { t };
                    let pos = if c.cat_cross_mid {
                        slot + 0.5 - d.offset
                    } else if d.backwards {
                        slot + 1.0
                    } else {
                        slot
                    };
                    line_at(&mut major, at(pos));
                }
                if !c.cat_cross_mid {
                    line_at(&mut major, at(if d.backwards { 0.0 } else { d.nspan }));
                }
            }
            // Gridlines follow the tick marks' interval (`c:tickMarkSkip`), counted from the axis' start.
            None => {
                let last = if c.cat_cross_mid { n - 1 } else { n };
                let kept = |k: i64| on_interval(c.cat_mark_skip, usize::try_from(if d.backwards { last - k } else { k }).unwrap_or(0));
                if c.cat_cross_mid {
                    (0..n).filter(|&k| kept(k)).for_each(|k| line_at(&mut major, at(k as f64 + 0.5 - d.offset)));
                } else {
                    (0..=n).filter(|&k| kept(k)).for_each(|k| line_at(&mut major, at(k as f64)));
                }
            }
        }
        // A category axis' minor unit is its major one: the minor lines fall on the major ones.
        minor = major.clone();
    }
    if let Some(l) = minor_line {
        stroke_chart_line(ctx, d.transform, &minor, l);
    }
    if let Some(l) = major_line {
        stroke_chart_line(ctx, d.transform, &major, l);
    }
}

fn draw_value_labels(ctx: &mut dyn Canvas, draw: &GridlineDrawing<'_, '_>) {
    let rctx = draw.rctx;
    let c = draw.chart;
    let m = draw.transform;
    let area = draw.area;
    let plot = draw.plot;
    let horiz = draw.horiz;
    let base = draw.base;
    let text_col = draw.text_color;
    let primary_ticks = draw.primary_ticks;
    let second = draw.second;
    let to_v = draw.to_v;
    let to_axis = draw.to_axis;
    let ticks = axis_ticks;
    // Tick labels sit above the series and axis lines.
    for &v in primary_ticks {
        let pos = to_v(v);
        let text = if c.y_hidden { String::new() } else { c.axis_label(false, v) };
        if horiz {
            label_with_axis(
                ctx,
                rctx,
                m,
                &text,
                Rect::new(pos - 30.0, plot.y1 + draw.under_gap, pos + 30.0, plot.y1 + draw.under_gap + base * 1.5 - 2.0),
                LabelStyle { size: base, align: Align::Center, anchor: Anchor::Top, col: text_col, bold: false },
                &c.val_label_text,
            );
        } else {
            label_with_axis(
                ctx,
                rctx,
                m,
                &text,
                Rect::new(area.x0.min(draw.label_x), pos - base, draw.label_x - draw.label_gap, pos + base),
                LabelStyle { size: base, align: Align::Right, anchor: Anchor::Middle, col: text_col, bold: false },
                &c.val_label_text,
            );
        }
    }
    // The secondary axis' labels, on the right, without gridlines of their own.
    if let Some(sc) = second.filter(|_| !c.y2_hidden) {
        for v in ticks(sc) {
            let pos = to_axis(true, v);
            label_with_axis(
                ctx,
                rctx,
                m,
                &c.axis_label(true, v),
                Rect::new(plot.x1 + draw.label_gap, pos - base, area.x1.max(plot.x1), pos + base),
                LabelStyle { size: base, align: Align::Left, anchor: Anchor::Middle, col: text_col, bold: false },
                &c.val_label_text,
            );
        }
    }
}

struct CategoryLabelDrawing<'a, 'ctx> {
    rctx: &'a Ctx<'ctx>,
    chart: &'a Chart,
    transform: Affine,
    area: Rect,
    plot: Rect,
    horiz: bool,
    band: f64,
    /// Room each label has along the axis: its band, or a date axis' major-tick spacing.
    label_band: f64,
    slot: &'a dyn Fn(usize) -> f64,
    xscale: Option<(f64, f64, f64)>,
    base: f64,
    text_color: Rgba,
    /// The horizontal axis line the labels sit next to, and whether they go above it.
    axis_y: f64,
    above: bool,
    /// PowerPoint's automatic layout (the labels' gap from the axis follows the text size).
    auto: bool,
    /// The category names and their text properties as drawn (see `category_label_text`).
    names: &'a [String],
    label_text: &'a deckcraft_model::chart::AxisLabelText,
    /// A multi-level axis' levels, drawn in place of the plain labels.
    levels: Option<&'a crate::chart_levels::Levels>,
    /// The gap between labels left of a horizontal bar chart's plot and the plot, before `c:lblOffset`.
    side_gap: f64,
}

fn draw_category_labels(ctx: &mut dyn Canvas, draw: &CategoryLabelDrawing<'_, '_>) {
    let rctx = draw.rctx;
    let c = draw.chart;
    // The file hides the category axis' labels.
    if c.x_hidden {
        return;
    }
    let m = draw.transform;
    let area = draw.area;
    let plot = draw.plot;
    let horiz = draw.horiz;
    let band = draw.band;
    let slot = draw.slot;
    let xscale = draw.xscale;
    let base = draw.base;
    let text_col = draw.text_color;
    let ticks = axis_ticks;
    if let Some(lv) = draw.levels.filter(|_| xscale.is_none()) {
        let along = if horiz { plot.y0 } else { plot.x0 };
        let edges = |i: usize| {
            let lo = along + band * slot(i);
            (lo, lo + band)
        };
        let d = crate::chart_levels::LevelDrawing {
            rctx,
            chart: c,
            transform: m,
            base,
            text_color: text_col,
            axis: if horiz { plot.x0 } else { draw.axis_y },
            edges: &edges,
            line: category_axis_line(rctx, c),
        };
        crate::chart_levels::draw(ctx, lv, &d);
        return;
    }
    // The labels' distance from the axis line (`c:lblOffset` moves it).
    let shift = cat_label_shift(c, base);
    let gap = under_plot_label_gap(base, draw.auto, shift);
    // A label box `lines` high next to the axis line.
    let next_to = |x0: f64, x1: f64, lines: f64| {
        if draw.above {
            (Rect::new(x0, draw.axis_y - gap - base * lines + 3.0, x1, draw.axis_y - gap), Anchor::Bottom)
        } else {
            (Rect::new(x0, draw.axis_y + gap, x1, draw.axis_y + gap + base * lines - 3.0), Anchor::Top)
        }
    };
    if let Some(sc) = xscale {
        for v in ticks(sc) {
            let pos = plot.x0 + (v - sc.0) / positive_span(sc.1 - sc.0) * plot.width();
            let (r, anchor) = next_to(pos - 30.0, pos + 30.0, 1.6);
            label_with_axis(
                ctx,
                rctx,
                m,
                &fmt_num(v),
                r,
                LabelStyle { size: base, align: Align::Center, anchor, col: text_col, bold: false },
                &c.cat_label_text,
            );
        }
    }
    // Category labels: slanted when they don't fit their band and the file gives no angle; with
    // an explicit horizontal angle, wrapped onto two lines instead (long date ranges).
    let names = draw.names;
    let axis = draw.label_text;
    let rotated = label_angle(axis) != 0.0;
    let label_band = draw.label_band;
    let wraps = !rotated && !horiz && axis.rotation.is_some() && names.iter().any(|n| n.chars().count() as f64 * base * 0.5 > label_band);
    // A text axis' label interval (`c:tickLblSkip`): only categories 0, n, 2n, ... are labelled.
    let interval = c.cat_label_skip.filter(|_| c.cat_date_axis.is_none());
    for (i, name) in names.iter().enumerate().filter(|&(i, _)| xscale.is_none() && on_interval(interval, i)) {
        let mid = if horiz { plot.y0 + band * (slot(i) + 0.5) } else { plot.x0 + band * (slot(i) + 0.5) };
        if horiz {
            label_with_axis(
                ctx,
                rctx,
                m,
                name,
                Rect::new(area.x0, mid - base, plot.x0 - (draw.side_gap + shift).max(0.0), mid + base),
                LabelStyle { size: base, align: Align::Right, anchor: Anchor::Middle, col: text_col, bold: false },
                axis,
            );
        } else if rotated {
            let (width, height) = axis_label_extent(rctx, name, base, axis);
            let angle = label_angle(axis);
            let x0 = if angle < 0.0 { mid - width } else { mid };
            let y = if draw.above { draw.axis_y - gap - width * angle.to_radians().sin().abs() - height } else { draw.axis_y + gap };
            label_with_axis(
                ctx,
                rctx,
                m,
                name,
                Rect::new(x0, y, x0 + width, y + height),
                LabelStyle {
                    size: base,
                    align: if angle < 0.0 { Align::Right } else { Align::Left },
                    anchor: Anchor::Top,
                    col: text_col,
                    bold: false,
                },
                axis,
            );
        } else {
            let text = if wraps { split_label(name) } else { name.clone() };
            let (r, anchor) = next_to(mid - label_band / 2.0, mid + label_band / 2.0, if wraps { 2.8 } else { 1.6 });
            label_with_axis(ctx, rctx, m, &text, r, LabelStyle { size: base, align: Align::Center, anchor, col: text_col, bold: false }, axis);
        }
    }
}

struct AxisTitleDrawing<'a> {
    chart: &'a Chart,
    transform: Affine,
    base: f64,
    text_color: Rgba,
    horiz: bool,
}

fn draw_axis_titles(ctx: &mut dyn Canvas, rctx: &Ctx, draw: &AxisTitleDrawing<'_>, mut area: Rect) -> Rect {
    let c = draw.chart;
    let m = draw.transform;
    let base = draw.base;
    let text_col = draw.text_color;
    let horiz = draw.horiz;
    // Axis titles: the left one turned to read upwards, the bottom one centred under the axis.
    // On a horizontal bar chart the category axis is the left one.
    let (left_title, bottom_title) =
        if horiz { (c.axis_titles.0.as_deref(), c.axis_titles.1.as_deref()) } else { (c.axis_titles.1.as_deref(), c.axis_titles.0.as_deref()) };
    let band_h = base * 1.6;
    if let Some(t) = bottom_title.filter(|t| !t.is_empty()) {
        let r = Rect::new(area.x0, area.y1 - band_h, area.x1, area.y1);
        label(ctx, rctx, m, t, r, LabelStyle { size: base, align: Align::Center, anchor: Anchor::Bottom, col: text_col, bold: true });
        area.y1 -= band_h + base * 0.3;
    }
    if let Some(t) = left_title.filter(|t| !t.is_empty()) {
        let (cx, cy) = (area.x0 + band_h / 2.0, (area.y0 + area.y1) / 2.0);
        let turned = m * Affine::translate((cx, cy)) * Affine::rotate(-std::f64::consts::FRAC_PI_2);
        let half = area.height() / 2.0;
        label(
            ctx,
            rctx,
            turned,
            t,
            Rect::new(-half, -band_h / 2.0, half, band_h / 2.0),
            LabelStyle { size: base, align: Align::Center, anchor: Anchor::Middle, col: text_col, bold: true },
        );
        area.x0 += band_h + base * 0.3;
    }
    area
}

struct BarDrawing<'a, 'ctx> {
    rctx: &'a Ctx<'ctx>,
    chart: &'a Chart,
    transform: Affine,
    plot: Rect,
    band: f64,
    horiz: bool,
    ncat: usize,
    bar_kind: Option<ChartType>,
    waterfall: bool,
    slot: &'a dyn Fn(usize) -> f64,
    to_v: &'a dyn Fn(f64) -> f64,
    to_axis: &'a dyn Fn(bool, f64) -> f64,
    base: f64,
    text_color: Rgba,
    /// The chart frame's width and height, for labels moved by hand ([`moved_label`]).
    frame: (f64, f64),
}

struct LineDrawing<'a, 'ctx> {
    chart: &'a Chart,
    rctx: &'a Ctx<'ctx>,
    transform: Affine,
    plot: Rect,
    category_count: usize,
    band: f64,
    slot: &'a dyn Fn(usize) -> f64,
    to_x: &'a dyn Fn(f64) -> Option<f64>,
    to_axis: &'a dyn Fn(bool, f64) -> f64,
    zero: f64,
    base: f64,
    text_color: Rgba,
    error_marks: &'a mut Vec<(f64, f64, f64, f64, bool)>,
    /// The chart frame's width and height, for labels moved by hand ([`moved_label`]).
    frame: (f64, f64),
}

/// The width, in points, of a series line that has no `a:ln w` of its own: PowerPoint draws row 2
/// of the style grid (`c:style` 17-24, ECMA-376 §21.2.2.196) 3.75 pt wide and every other style 2.25 pt.
fn default_line_width(c: &Chart) -> f64 {
    if (17..=24).contains(&c.style) { 3.75 } else { 2.25 }
}

fn has_markers(kind: ChartType, s: &deckcraft_model::chart::Series) -> bool {
    matches!(kind, ChartType::LineMarkers | ChartType::RadarMarkers | ChartType::Scatter)
        || (matches!(kind, ChartType::Line | ChartType::StackedLine | ChartType::PercentLine) && s.marker.is_some())
}

/// Value labels above a line series' points (see the body).
#[allow(clippy::too_many_arguments)]
fn line_value_labels(
    ctx: &mut dyn Canvas,
    rctx: &Ctx,
    m: Affine,
    (c, s, kind): (&Chart, &deckcraft_model::chart::Series, ChartType),
    (pts, index): (&[Point], &[usize]),
    values: &[f64],
    (base, frame): (f64, (f64, f64)),
    text_color: Rgba,
) {
    // A line series that asks for value labels (`c:dLbls/c:showVal`) shows each point's value
    // just above it, as bars do theirs (#2066). Area series keep none (theirs sit inside the
    // area); scatter and bubble series place theirs by `c:dLblPos` ([`xy_point_labels`]).
    if matches!(kind, ChartType::Line | ChartType::LineMarkers | ChartType::StackedLine) && c.series_data_labels(s) {
        let gap = base * 0.3 + 3.5;
        let text = data_label_text(s);
        for ((q, i), v) in pts.iter().zip(index).zip(values) {
            let auto = c.data_label(s, *v);
            label_with_axis(
                ctx,
                rctx,
                m,
                &c.own_label_text(s, *i, &auto).unwrap_or(auto),
                moved_label(s, *i, Rect::new(q.x - 40.0, q.y - gap - base * 1.4, q.x + 40.0, q.y - gap), frame),
                LabelStyle { size: base * 0.9, align: Align::Center, anchor: Anchor::Bottom, col: text_color, bold: false },
                &text,
            );
        }
    }
}

/// Data label box `r` of point `i` of series `s`, moved by the point's hand-placed offset
/// (`c:dLbl/c:layout/c:manualLayout`, factor mode, ECMA-376 Part 1 §21.2.2.95): x times the chart
/// frame's width right, y times its height down, from the automatic place. The label may leave
/// the plot area, as in PowerPoint; an offset that is not finite is ignored.
fn moved_label(s: &deckcraft_model::chart::Series, i: usize, r: Rect, (w, h): (f64, f64)) -> Rect {
    let offset = s.point_labels.iter().find(|(k, _)| *k == i).and_then(|(_, l)| l.offset);
    match offset {
        Some([x, y]) if x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite() => {
            r + kurbo::Vec2::new(x.clamp(-1.0, 1.0) * w, y.clamp(-1.0, 1.0) * h)
        }
        _ => r,
    }
}

/// Gap, in points, from a scatter or bubble point's centre to its data label's box when the label
/// sits beside the point (`c:dLblPos` r or l), measured on PowerPoint's PDF export (18 pt labels).
const XY_LABEL_SIDE_GAP: f64 = 11.0;
/// The same gap for a label above or below the point (`c:dLblPos` t or b).
const XY_LABEL_VERTICAL_GAP: f64 = 11.5;

/// The data labels of scatter or bubble series `s` (`c:dLbls`): one per point, the parts its
/// labels show ([`Chart::xy_label_text`]), placed by the point's `c:dLbl` position, else the series' `c:dLblPos`, else to the right
/// (ECMA-376 Part 1 §21.2.2.47-48). A point whose `c:dLbl` is deleted gets none.
fn xy_point_labels(
    c: &Chart,
    s: &deckcraft_model::chart::Series,
    (pts, index): (&[Point], &[usize]),
    values: &[f64],
    base: f64,
    frame: (f64, f64),
) -> Vec<XyLabel> {
    use deckcraft_model::chart::LabelPos;
    if !c.series_data_labels(s) {
        return Vec::new();
    }
    // Wide enough for any number label; the text aligns to the edge facing the point.
    let (w, h) = (base * 20.0, base * 1.4);
    let mut out = Vec::new();
    for ((q, i), v) in pts.iter().zip(index).zip(values) {
        let own = s.point_labels.iter().find(|(k, _)| k == i).map(|(_, l)| l);
        if own.is_some_and(|l| l.deleted) {
            continue;
        }
        let pos = own.and_then(|l| l.pos).or(s.label_pos);
        let (x, y) = (q.x, q.y);
        let (r, align, anchor) = match pos {
            Some(LabelPos::Left) => {
                (Rect::new(x - XY_LABEL_SIDE_GAP - w, y - h / 2.0, x - XY_LABEL_SIDE_GAP, y + h / 2.0), Align::Right, Anchor::Middle)
            }
            Some(LabelPos::Top) => {
                (Rect::new(x - w / 2.0, y - XY_LABEL_VERTICAL_GAP - h, x + w / 2.0, y - XY_LABEL_VERTICAL_GAP), Align::Center, Anchor::Bottom)
            }
            Some(LabelPos::Bottom) => {
                (Rect::new(x - w / 2.0, y + XY_LABEL_VERTICAL_GAP, x + w / 2.0, y + XY_LABEL_VERTICAL_GAP + h), Align::Center, Anchor::Top)
            }
            Some(LabelPos::Center) => (Rect::new(x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0), Align::Center, Anchor::Middle),
            // Right, and the positions scatter and bubble charts do not offer.
            _ => (Rect::new(x + XY_LABEL_SIDE_GAP, y - h / 2.0, x + XY_LABEL_SIDE_GAP + w, y + h / 2.0), Align::Left, Anchor::Middle),
        };
        // The parts the labels show (series name, X value, Y value); the plotted Y value when the
        // series holds none for the point.
        let text = match c.xy_label_text(s, *i) {
            Some(t) => t,
            None if s.values.get(*i).copied().flatten().is_none() => {
                let auto = c.point_data_label(s, *i, *v);
                c.own_label_text(s, *i, &auto).unwrap_or(auto)
            }
            None => continue,
        };
        out.push((text, moved_label(s, *i, r, frame), align, anchor, data_label_text(s)));
    }
    out
}

/// A scatter or bubble data label: its text, box, alignment, anchor and text properties.
type XyLabel = (String, Rect, Align, Anchor, deckcraft_model::chart::AxisLabelText);

fn draw_xy_labels(ctx: &mut dyn Canvas, rctx: &Ctx, m: Affine, labels: Vec<XyLabel>, base: f64, col: Rgba) {
    for (text, r, align, anchor, props) in labels {
        label_with_axis(ctx, rctx, m, &text, r, LabelStyle { size: base * 0.9, align, anchor, col, bold: false }, &props);
    }
}

fn draw_lines(ctx: &mut dyn Canvas, draw: &mut LineDrawing<'_, '_>) {
    let c = draw.chart;
    let rctx = draw.rctx;
    let m = draw.transform;
    let plot = draw.plot;
    let ncat = draw.category_count;
    let band = draw.band;
    let slot = draw.slot;
    let to_x = draw.to_x;
    let to_axis = draw.to_axis;
    let zero = draw.zero;
    let base = draw.base;
    let err_marks = &mut draw.error_marks;
    let mut acc = vec![0.0; ncat];
    let mut labels = Vec::new();
    // Bubble series are drawn once every series' bubbles are known, so a style's shadow goes under
    // all of them first.
    let mut bubbles: Vec<(usize, &deckcraft_model::chart::Series, Vec<(Point, f64, bool)>)> = vec![];
    // Bubble labels go on top of every bubble.
    let mut bubble_labels = Vec::new();
    for (si, s) in c.series.iter().enumerate() {
        let kind = c.series_kind(s);
        if kind.is_bar_like() || kind == ChartType::Stock {
            continue;
        }
        let sec = c.on_secondary(s);
        let stacked = kind.stacked();
        let area_kind = matches!(kind, ChartType::Area | ChartType::StackedArea | ChartType::PercentArea | ChartType::FilledRadar);
        let col = if area_kind { series_fill(rctx, c, si, Some(s)) } else { series_line(rctx, c, si, s) };
        let series_stats = s.error_bars.as_ref().map(|_| deckcraft_model::chart::SeriesStats::of(&s.values));
        let mut pts = vec![];
        let mut pt_index = vec![];
        let mut bottoms = Vec::new();
        // Each point's own value (not the stacked total), for its data label.
        let mut values = vec![];
        // Whether the series has any x value, found once rather than per point.
        let any_x = s.x_values.iter().flatten().next().is_some();
        let blanks = c.blanks_for(kind);
        // Where in `pts` a new run of points starts after a blank one (`gap`).
        let mut breaks: Vec<usize> = vec![];
        let mut blank_before = false;
        for i in 0..ncat {
            let Some(v) = point_value(s, i, blanks) else {
                blank_before = true;
                continue;
            };
            let own = v;
            let v = if kind.percent() {
                let total: f64 = c.series.iter().map(|series| series.values.get(i).copied().flatten().unwrap_or(0.0).abs()).sum();
                if total > 0.0 { v / total } else { 0.0 }
            } else {
                v
            };
            let bottom = acc.get(i).copied().unwrap_or(0.0);
            let v = if stacked {
                let base_v = acc.get(i).copied().unwrap_or(0.0);
                if let Some(a) = acc.get_mut(i) {
                    *a += v;
                }
                base_v + v
            } else {
                v
            };
            let x = match kind {
                ChartType::Scatter | ChartType::Bubble => {
                    match (s.x_values.get(i).copied().flatten().and_then(to_x), any_x) {
                        (Some(x), _) => x,
                        // No x values at all: the points are numbered 1, 2, 3...
                        (None, false) => to_x(i as f64 + 1.0).unwrap_or(plot.x0 + band * (slot(i) + 0.5)),
                        (None, true) => {
                            blank_before = true;
                            continue;
                        }
                    }
                }
                _ => plot.x0 + band * (slot(i) + 0.5),
            };
            if let Some((lo, hi)) = s.error_bars.as_ref().and_then(|e| series_stats.as_ref().and_then(|st| e.range_in(st, i, v))) {
                err_marks.push((x, to_axis(sec, lo), to_axis(sec, hi), base * 0.4, s.error_bars.as_ref().is_some_and(|e| e.end_cap)));
            }
            let y = to_axis(sec, v);
            if std::mem::take(&mut blank_before) && blanks == DispBlanks::Gap && !pts.is_empty() {
                breaks.push(pts.len());
            }
            pts.push(Point::new(x, y));
            pt_index.push(i);
            if matches!(kind, ChartType::StackedArea | ChartType::PercentArea) {
                bottoms.push(Point::new(x, to_axis(sec, bottom)));
            }
            if kind.percent()
                && let Some(text) = bar_data_label(c, kind, s, i)
            {
                labels.push((text, moved_label(s, i, Rect::new(x - band * 0.5, y - base * 1.4, x + band * 0.5, y), draw.frame), data_label_text(s)));
            }
            values.push(own);
        }
        if pts.is_empty() {
            continue;
        }
        if kind == ChartType::Bubble {
            let points: Vec<(Point, usize)> = pts.iter().copied().zip(pt_index.iter().copied()).collect();
            bubbles.push((si, s, bubble_discs(c, s, plot, &points)));
            bubble_labels.extend(xy_point_labels(c, s, (&pts, &pt_index), &values, base, draw.frame));
            continue;
        }
        // `gap`: each run of real points is its own line (or area), so the line breaks at a blank.
        let point_runs = split_runs(&pts, &breaks);
        let p = runs_path(&point_runs, s.smooth && !area_kind);
        ctx.set_transform(m);
        if area_kind {
            // A stacked series fills only down to the top of the series below it, so every series shows.
            let a = if matches!(kind, ChartType::StackedArea | ChartType::PercentArea) {
                let mut a = p.clone();
                for point in bottoms.iter().rev() {
                    a.line_to(*point);
                }
                a.close_path();
                a
            } else {
                area_to_baseline(&point_runs, zero)
            };
            fill_area(ctx, rctx, c, kind, s, col, &a);
        } else if !matches!(s.line.as_ref().and_then(|l| l.fill.as_ref()), Some(Fill::None)) {
            let lw = s.line.as_ref().and_then(|l| l.width).filter(|w| w.is_finite() && *w > 0.0).unwrap_or(default_line_width(c)).clamp(0.25, 20.0);
            ctx.set_paint(color(col, 1.0));
            ctx.set_stroke(series_line_stroke(
                s.line.as_ref(),
                kurbo::Stroke::new(lw).with_join(kurbo::Join::Round).with_caps(kurbo::Cap::Round),
                &p,
            ));
            ctx.stroke_path(&p);
        }
        if has_markers(kind, s) {
            draw_series_markers(ctx, rctx, c, m, kind, (si, s, col), (&pts, &pt_index));
        }
        if kind == ChartType::Scatter {
            let xy = xy_point_labels(c, s, (&pts, &pt_index), &values, base, draw.frame);
            draw_xy_labels(ctx, rctx, m, xy, base, draw.text_color);
        } else {
            line_value_labels(ctx, rctx, m, (c, s, kind), (&pts, &pt_index), &values, (base, draw.frame), draw.text_color);
        }
    }
    draw_bubble_series(ctx, rctx, c, m, bubbles);
    draw_xy_labels(ctx, rctx, m, bubble_labels, base, draw.text_color);
    for (text, rect, props) in labels {
        label_with_axis(
            ctx,
            rctx,
            m,
            &text,
            rect,
            LabelStyle { size: base * 0.85, align: Align::Center, anchor: Anchor::Bottom, col: draw.text_color, bold: false },
            &props,
        );
    }
}

/// The markers of line, scatter or radar series `s` (index `si`, colour `col`) at `pts` (data
/// point indices `pt_index`): in chart styles 17-24 the style's shadow under them first.
fn draw_series_markers(
    ctx: &mut dyn Canvas,
    rctx: &Ctx,
    c: &Chart,
    m: Affine,
    kind: ChartType,
    (si, s, col): (usize, &deckcraft_model::chart::Series, Rgba),
    (pts, pt_index): (&[Point], &[usize]),
) {
    let symbol = s.marker.as_deref().filter(|s| *s != "auto").unwrap_or(automatic_marker_symbol(si));
    let size = s.marker_size.filter(|v| v.is_finite()).unwrap_or(automatic_marker_size(c, kind, s)).clamp(2.0, 72.0);
    let width = s.line.as_ref().and_then(|l| l.width).filter(|w| w.is_finite() && *w > 0.0).unwrap_or(2.25).clamp(0.25, 20.0);
    let markers: Vec<(BezPath, bool, MarkerPaint)> = pts
        .iter()
        .zip(pt_index)
        .filter_map(|(q, i)| {
            let point = s.point_markers.iter().find(|(index, _)| index == i).map(|(_, marker)| marker);
            let symbol = point.and_then(|p| p.symbol.as_deref()).filter(|s| *s != "auto").unwrap_or(symbol);
            let size = point.and_then(|p| p.size).filter(|v| v.is_finite()).unwrap_or(size).clamp(2.0, 72.0);
            let fill = point.and_then(|p| p.fill.as_ref()).or(s.marker_fill.as_ref());
            let line = point.and_then(|p| p.line.as_ref()).or(s.marker_line.as_ref());
            let mut paint = marker_paint(rctx, fill, line, col, width, series_line_hidden(s));
            // Chart styles 17-24 give an automatic marker interior the style's fill, as for bars.
            if fill.is_none() {
                paint.fill = styled_paint(rctx, c, col);
            }
            marker_path(*q, symbol, size).map(|(path, open)| (path, open, paint))
        })
        .collect();
    // The style's shadow under the series' filled markers, before any of them is drawn.
    if let Some(sh) = style_shadow(rctx, c) {
        let items: Vec<(BezPath, Rgba)> =
            markers.iter().filter(|(_, open, _)| !open).filter_map(|(path, _, paint)| Some((path.clone(), paint_color(&paint.fill)?))).collect();
        if !items.is_empty() {
            cast_shadows(ctx, rctx, sh, m, &items);
        }
    }
    for (path, open, paint) in &markers {
        paint_marker(ctx, path, *open, paint, m);
    }
}

/// Fill area series polygon `a` opaque in the series colour `col`, as PowerPoint fills them. A 2-D
/// area series with no fill of its own takes the chart style's fill over the box of the polygon
/// (its top down to the lowest point of its lower edge).
fn fill_area(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, kind: ChartType, s: &deckcraft_model::chart::Series, col: Rgba, a: &BezPath) {
    let styled = matches!(kind, ChartType::Area | ChartType::StackedArea | ChartType::PercentArea) && s.fill.is_none() && c.view3d.is_none();
    match if styled { styled_paint(rctx, c, col) } else { Paint::Color(col) } {
        Paint::Gradient(shape, stops, _) => ctx.set_paint(crate::paint::gradient(&shape, stops, a.bounding_box(), 1.0)),
        _ => ctx.set_paint(color(col, 1.0)),
    }
    ctx.fill_path(a);
}

pub(crate) fn automatic_marker_symbol(series_index: usize) -> &'static str {
    match series_index % 7 {
        0 => "diamond",
        1 => "square",
        2 => "triangle",
        3 => "x",
        4 => "star",
        5 => "circle",
        _ => "plus",
    }
}

/// The largest bubble's diameter as a fraction of the plot area's shorter side at `c:bubbleScale` 100.
/// PowerPoint's PDF exports measure 0.23 to 0.28; the automatic axes it chooses for bubble charts
/// fit circles of 0.25 to 0.266 (see [`xy_axis_scales`]).
const BUBBLE_MAX_DIAMETER: f64 = 0.26;

/// A bubble's diameter in points in a plot area of `plot`: `ratio` (from [`bubble_size_ratio`])
/// of the largest bubble's, scaled by `c:bubbleScale`. The drawing and the automatic axes both use it.
fn bubble_diameter(c: &Chart, plot: Rect, ratio: f64) -> f64 {
    BUBBLE_MAX_DIAMETER * plot.width().min(plot.height()).max(0.0) * bubble_scale(c) * ratio
}

/// A bubble's diameter over the largest bubble's: the square root of its size over the largest
/// size (area represents the size), or the ratio itself with `c:sizeRepresents="w"`.
fn bubble_size_ratio(c: &Chart, size: f64, max_size: f64) -> f64 {
    let ratio = if max_size > 0.0 { (size.abs() / max_size).min(1.0) } else { 0.0 };
    if c.bubble_size_width { ratio } else { ratio.sqrt() }
}

/// Every bubble series of a chart: a style's shadow under all of them first, then the bubbles.
fn draw_bubble_series(
    ctx: &mut dyn Canvas,
    rctx: &Ctx,
    c: &Chart,
    m: Affine,
    bubbles: Vec<(usize, &deckcraft_model::chart::Series, Vec<(Point, f64, bool)>)>,
) {
    if let Some(sh) = style_shadow(rctx, c) {
        let items: Vec<(BezPath, Rgba)> = bubbles
            .iter()
            .flat_map(|(si, s, discs)| {
                let ph = paint_color(&bubble_paint(rctx, c, *si, s));
                discs.iter().filter(|d| d.2).filter_map(move |&(q, d, _)| Some((kurbo::Circle::new(q, d / 2.0).to_path(0.1), ph?)))
            })
            .collect();
        cast_shadows(ctx, rctx, sh, m, &items);
    }
    for (si, s, discs) in bubbles {
        draw_bubbles(ctx, rctx, c, si, s, m, discs);
    }
}

/// The largest bubble size magnitude of every bubble series in the chart; zero without bubbles.
fn largest_bubble_size(c: &Chart) -> f64 {
    c.series
        .iter()
        .filter(|s| c.series_kind(s) == ChartType::Bubble)
        .flat_map(|s| s.sizes.iter().copied().flatten())
        .filter(|v| v.is_finite())
        .map(f64::abs)
        .fold(0.0, f64::max)
}

/// `c:bubbleScale` as a factor: 1 by default, at most 3.
fn bubble_scale(c: &Chart) -> f64 {
    c.bubble_scale.filter(|v| v.is_finite()).unwrap_or(100.0).clamp(0.0, 300.0) / 100.0
}

/// One bubble series' discs, largest first so smaller bubbles stay visible on top: centre (x, y),
/// diameter and whether the size is positive. The area (or with `c:sizeRepresents="w"` the
/// diameter) is proportional to the point's bubble size against the largest size of every bubble
/// series in the chart.
fn bubble_discs(c: &Chart, s: &deckcraft_model::chart::Series, plot: Rect, pts: &[(Point, usize)]) -> Vec<(Point, f64, bool)> {
    let max_size = largest_bubble_size(c);
    if max_size <= 0.0 {
        return vec![];
    }
    let mut bubbles: Vec<(Point, f64, bool)> = pts
        .iter()
        .filter_map(|(q, i)| {
            let size = s.sizes.get(*i).copied().flatten().filter(|v| v.is_finite())?;
            let positive = size > 0.0;
            if !positive && !c.show_neg_bubbles {
                return None;
            }
            let d = bubble_diameter(c, plot, bubble_size_ratio(c, size, max_size));
            (d > 0.0).then_some((*q, d, positive))
        })
        .collect();
    bubbles.sort_by(|a, b| b.1.total_cmp(&a.1));
    bubbles
}

/// A bubble series' paint: with no fill of its own a bubble takes the chart style's fill over its
/// own box.
fn bubble_paint(rctx: &Ctx, c: &Chart, si: usize, s: &deckcraft_model::chart::Series) -> Paint {
    match s.fill {
        None => styled_paint(rctx, c, series_color(rctx, c, si)),
        Some(_) => paint_of(rctx, s.fill.as_ref(), series_color(rctx, c, si)),
    }
}

/// One bubble series: a filled circle per disc (see [`bubble_discs`]), a negative one its outline
/// only. No connecting line.
fn draw_bubbles(
    ctx: &mut dyn Canvas,
    rctx: &Ctx,
    c: &Chart,
    si: usize,
    s: &deckcraft_model::chart::Series,
    m: Affine,
    bubbles: Vec<(Point, f64, bool)>,
) {
    let fill = bubble_paint(rctx, c, si, s);
    let outline = bar_outline(rctx, s);
    ctx.set_transform(m);
    for (q, d, positive) in bubbles {
        let circle = kurbo::Circle::new(q, d / 2.0).to_path(0.1);
        if !positive {
            // A negative bubble is its outline only.
            let o = outline.unwrap_or((series_fill(rctx, c, si, Some(s)), 0.75).into());
            ctx.set_paint(color(o.col, 1.0));
            ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(o.width.clamp(0.25, 20.0)), o.dash, &circle));
            ctx.stroke_path(&circle);
            continue;
        }
        match &fill {
            Paint::Color(col) => {
                ctx.set_paint(color(*col, 1.0));
                ctx.fill_path(&circle);
            }
            Paint::Gradient(shape, stops, _) => {
                ctx.set_paint(crate::paint::gradient(shape, stops.clone(), circle.bounding_box(), 1.0));
                ctx.fill_path(&circle);
            }
            Paint::Pattern(name, fg, bg) => {
                crate::pattern::fill_on(ctx, name, *fg, *bg, 1.0, &circle, m);
                ctx.set_transform(m);
            }
            Paint::Nothing => {}
        }
        if let Some(o) = outline {
            ctx.set_paint(color(o.col, 1.0));
            ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(o.width.clamp(0.25, 20.0)), o.dash, &circle));
            ctx.stroke_path(&circle);
        }
    }
}

#[derive(Clone)]
pub(crate) struct MarkerPaint {
    fill: Paint,
    outline: Option<(Paint, f64)>,
    /// The marker's own outline dash (`c:marker/c:spPr/a:ln/a:prstDash`).
    outline_dash: Option<deckcraft_model::style::Dash>,
    automatic_outline: bool,
    round_join: bool,
}

/// Whether a series' own line is `noFill` (markers only).
pub(crate) fn series_line_hidden(s: &deckcraft_model::chart::Series) -> bool {
    matches!(s.line.as_ref().and_then(|l| l.fill.as_ref()), Some(Fill::None))
}

/// An explicit marker outline has its own width; automatic outlines keep the series width, except
/// on a series whose line is `noFill`, where they are 0.75 pt with a round join (as PowerPoint draws them).
pub(crate) fn marker_paint(
    rctx: &Ctx,
    fill: Option<&Fill>,
    line: Option<&deckcraft_model::Line>,
    fallback: Rgba,
    width: f64,
    line_hidden: bool,
) -> MarkerPaint {
    let paint = |fill: Option<&Fill>| match fill {
        Some(Fill::Gradient(g)) => Paint::Gradient(g.shape.clone(), g.stops.iter().map(|s| (s.pos, rctx.color(&s.color, None))).collect(), fallback),
        _ => paint_of(rctx, fill, fallback),
    };
    let outline = match line {
        Some(l) if matches!(l.fill, Some(Fill::None)) => None,
        Some(l) => Some((paint(l.fill.as_ref()), l.width.filter(|w| w.is_finite()).unwrap_or(0.75).clamp(0.0, 20.0))),
        None if line_hidden => Some((Paint::Color(fallback), 0.75)),
        None => Some((Paint::Color(fallback), width)),
    };
    MarkerPaint {
        fill: paint(fill),
        outline,
        outline_dash: line_dash(line).cloned(),
        automatic_outline: line.is_none(),
        round_join: line.is_none() && line_hidden,
    }
}

fn stroke_marker(ctx: &mut dyn Canvas, path: &BezPath, paint: &MarkerPaint, m: Affine, open: bool) {
    if let Some((p, width)) = &paint.outline {
        ctx.set_transform(m);
        match p {
            Paint::Color(c) => ctx.set_paint(color(*c, 1.0)),
            Paint::Gradient(shape, stops, _) => ctx.set_paint(crate::paint::gradient(shape, stops.clone(), path.bounding_box(), 1.0)),
            Paint::Pattern(_, fg, _) => ctx.set_paint(color(*fg, 1.0)),
            Paint::Nothing => return,
        }
        let sk = kurbo::Stroke::new(if open && paint.automatic_outline { 0.75 } else { *width }).with_join(if paint.round_join {
            kurbo::Join::Round
        } else {
            kurbo::Join::Miter
        });
        ctx.set_stroke(dashed_stroke(sk, paint.outline_dash.as_ref(), path));
        ctx.stroke_path(path);
    }
}

/// The marker size of a series with no `c:size`: 7, except that chart styles 17-24 (row 2 of the
/// ECMA-376 §21.2.2.196 grid) draw a markers-only scatter series (line `a:noFill`) at 10, as
/// PowerPoint does (10.75 pt tip to tip with its 0.75 pt outline).
fn automatic_marker_size(c: &Chart, kind: ChartType, s: &deckcraft_model::chart::Series) -> f64 {
    if kind == ChartType::Scatter && (17..=24).contains(&c.style) && series_line_hidden(s) { 10.0 } else { 7.0 }
}

/// Marker geometry in a point-sized box with separate interior and outline paints.
pub(crate) fn draw_marker(ctx: &mut dyn Canvas, q: Point, symbol: &str, size: f64, paint: &MarkerPaint, m: Affine) {
    if let Some((p, open)) = marker_path(q, symbol, size) {
        paint_marker(ctx, &p, open, paint, m);
    }
}

/// Fill (unless `open`, a stroked-only symbol) and outline marker path `p`.
fn paint_marker(ctx: &mut dyn Canvas, p: &BezPath, open: bool, paint: &MarkerPaint, m: Affine) {
    if !open {
        fill_path_with(ctx, &paint.fill, p, m);
    }
    stroke_marker(ctx, p, paint, m, open);
}

/// The path of marker `symbol` of `size` points centred on `q`, and whether it is an open
/// (stroked-only) symbol; `None` for no marker.
fn marker_path(q: Point, symbol: &str, size: f64) -> Option<(BezPath, bool)> {
    if symbol == "none" {
        return None;
    }
    let r = size / 2.0;
    let mut p = BezPath::new();
    let mut polygon = |vertices: &[(f64, f64)]| {
        for (i, (x, y)) in vertices.iter().enumerate() {
            let point = (q.x + x * r, q.y + y * r);
            if i == 0 {
                p.move_to(point);
            } else {
                p.line_to(point);
            }
        }
        p.close_path();
    };
    match symbol {
        "diamond" => polygon(&[(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]),
        "square" => polygon(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]),
        "triangle" => polygon(&[(0.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]),
        "x" | "plus" | "dash" | "star" => {
            if matches!(symbol, "plus" | "dash" | "star") {
                p.move_to((q.x - r, q.y));
                p.line_to((q.x + r, q.y));
            }
            if matches!(symbol, "plus" | "star") {
                p.move_to((q.x, q.y - r));
                p.line_to((q.x, q.y + r));
            }
            if matches!(symbol, "x" | "star") {
                p.move_to((q.x - r, q.y - r));
                p.line_to((q.x + r, q.y + r));
                p.move_to((q.x - r, q.y + r));
                p.line_to((q.x + r, q.y - r));
            }
            return Some((p, true));
        }
        "dot" => p = kurbo::Circle::new(q, r / 2.0).to_path(0.1),
        _ => p = kurbo::Circle::new(q, r).to_path(0.1),
    }
    Some((p, false))
}

/// A style's shadow under every bar in `boxes` (category, bar, value, start, end, box), before any
/// bar is drawn; a waterfall casts none.
fn cast_bar_shadows(
    ctx: &mut dyn Canvas,
    rctx: &Ctx,
    c: &Chart,
    m: Affine,
    bars: &[(usize, &deckcraft_model::chart::Series)],
    boxes: &[(usize, usize, f64, f64, f64, Rect)],
    waterfall: bool,
) {
    let Some(sh) = style_shadow(rctx, c).filter(|_| !waterfall) else { return };
    let items: Vec<(BezPath, Rgba)> = boxes
        .iter()
        .filter_map(|&(i, bi, _, _, _, r)| {
            let (si, s) = bars.get(bi)?;
            Some((r.to_path(0.1), paint_color(&bar_paint(rctx, c, *si, i, s, None))?))
        })
        .collect();
    cast_shadows(ctx, rctx, sh, m, &items);
}

/// A waterfall's connector line colour: `tx1` at lumMod 15 % / lumOff 85 %, which is D9D9D9 on
/// the default theme.
fn waterfall_connector_color(rctx: &Ctx) -> Rgba {
    use deckcraft_color::ColorTransform;
    let col = ColorRef::scheme(SchemeSlot::Tx1).with(ColorTransform::LumMod(15000)).with(ColorTransform::LumOff(85000));
    rctx.color(&col, None)
}

/// A waterfall bar's colour: totals, decreases and increases each take their own series colour.
fn waterfall_paint(rctx: &Ctx, c: &Chart, i: usize, a: f64, b: f64) -> Paint {
    let slot = if c.subtotals.contains(&i) {
        2
    } else if b < a {
        1
    } else {
        0
    };
    Paint::Color(series_color(rctx, c, slot))
}

/// A series' per-point fills by point; the first for a point wins.
fn point_fills_by_index(s: &deckcraft_model::chart::Series) -> HashMap<usize, &Fill> {
    let mut m = HashMap::new();
    for (k, f) in &s.point_fills {
        m.entry(*k).or_insert(f);
    }
    m
}

fn draw_bars(ctx: &mut dyn Canvas, draw: &BarDrawing<'_, '_>) -> Vec<(f64, f64, f64, f64, bool)> {
    let c = draw.chart;
    let rctx = draw.rctx;
    let m = draw.transform;
    let plot = draw.plot;
    let band = draw.band;
    let horiz = draw.horiz;
    let ncat = draw.ncat;
    let bar_kind = draw.bar_kind;
    let waterfall = draw.waterfall;
    let slot = draw.slot;
    let to_v = draw.to_v;
    let to_axis = draw.to_axis;
    let base = draw.base;
    let text_col = draw.text_color;
    let mut err_marks: Vec<(f64, f64, f64, f64, bool)> = vec![];
    if let Some(bk) = bar_kind {
        let bars: Vec<(usize, &deckcraft_model::chart::Series)> =
            c.series.iter().enumerate().filter(|(_, s)| c.series_kind(s).is_bar_like()).collect();
        let ns = bars.len().max(1);
        // Gap width and overlap are fractions of one bar's width: a category's band holds its bars
        // (overlapping by `overlap` of a bar between neighbours) plus one gap.
        let gap = c.gap_width.clamp(0.0, 5.0);
        let stacked = bk.stacked();
        let ov = if stacked { 1.0 } else { c.overlap.clamp(-1.0, 1.0) };
        let n = ns as f64;
        let bar = band / (n - (n - 1.0) * ov + gap);
        let step = bar * (1.0 - ov);
        let group = bar + step * (n - 1.0);
        // A clustered horizontal bar chart places its series like its categories: the first nearest
        // the axis origin, so bottom-up unless the category axis is reversed.
        let upward = horiz && bk == ChartType::Bar && !waterfall && !c.cat_reversed;
        // Error bars need each series' mean and spread: worked out once, not per point.
        let stats: Vec<deckcraft_model::chart::SeriesStats> = bars.iter().map(|(_, s)| deckcraft_model::chart::SeriesStats::of(&s.values)).collect();
        let mut labels: Vec<(String, Rect, Align, Anchor, deckcraft_model::chart::AxisLabelText)> = vec![];
        let size = c.style_text_sizes.data_label.filter(|_| c.text_size.is_none()).unwrap_or(base * 0.9);
        // Every bar's box first (category, bar, value, start and end), so a style's shadow goes
        // under all of them before any bar is drawn.
        let mut boxes: Vec<(usize, usize, f64, f64, f64, Rect)> = vec![];
        // Each series' per-point fills by point (the first for a point wins), not searched per bar.
        let point_fills: Vec<HashMap<usize, &Fill>> = bars.iter().map(|(_, s)| point_fills_by_index(s)).collect();
        // A waterfall's running bars, worked out once for all its categories.
        let waterfall_bars = if waterfall { c.waterfall_bars() } else { Vec::new() };
        for i in 0..ncat {
            let mut pos_acc = 0.0;
            let mut neg_acc = 0.0;
            let total: f64 = if bk.percent() {
                bars.iter().map(|(_, s)| s.values.get(i).copied().flatten().unwrap_or(0.0).abs()).sum::<f64>().max(1e-9)
            } else {
                1.0
            };
            for (bi, (_, s)) in bars.iter().enumerate() {
                let sec = c.on_secondary(s);
                let v = s.values.get(i).copied().flatten().unwrap_or(0.0) / total;
                let start = band * slot(i)
                    + (band - group) / 2.0
                    + if stacked {
                        0.0
                    } else if upward {
                        step * bars.len().saturating_sub(bi + 1) as f64
                    } else {
                        step * bi as f64
                    };
                let (a, b) = if waterfall {
                    waterfall_bars.get(i).copied().unwrap_or_default()
                } else if stacked {
                    if v >= 0.0 {
                        let r = (pos_acc, pos_acc + v);
                        pos_acc += v;
                        r
                    } else {
                        let r = (neg_acc + v, neg_acc);
                        neg_acc += v;
                        r
                    }
                } else {
                    (0.0f64.min(v), 0.0f64.max(v))
                };
                let r = if horiz {
                    Rect::new(to_v(a), plot.y0 + start, to_v(b), plot.y0 + start + bar)
                } else {
                    Rect::new(plot.x0 + start, to_axis(sec, b), plot.x0 + start + bar, to_axis(sec, a))
                }
                .abs();
                boxes.push((i, bi, v, a, b, r));
            }
        }
        cast_bar_shadows(ctx, rctx, c, m, &bars, &boxes, waterfall);
        for (i, bi, v, a, b, r) in boxes {
            let Some((si, s)) = bars.get(bi) else { continue };
            let sec = c.on_secondary(s);
            // A waterfall colours increases, decreases and totals, and with connector lines
            // joins each bar's end to the next bar's start.
            let paint = if waterfall { waterfall_paint(rctx, c, i, a, b) } else { bar_paint(rctx, c, *si, i, s, point_fills.get(bi)) };
            fill_with(ctx, &paint, r.abs(), m);
            if !waterfall && let Some(o) = bar_outline(rctx, s).filter(|o| o.width > 0.0) {
                let edge = r.abs().to_path(0.1);
                ctx.set_transform(m);
                ctx.set_paint(color(o.col, 1.0));
                ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(o.width), o.dash, &edge));
                ctx.stroke_path(&edge);
            }
            if waterfall && c.waterfall_connectors && i + 1 < ncat && !horiz {
                // PowerPoint's connector: `tx1` at lumMod 15 % / lumOff 85 % (D9D9D9 on the
                // default theme, the default gridline colour), 0.75 pt, across the gap.
                let y = to_v(b);
                let mut j = BezPath::new();
                j.move_to((r.x1, y));
                j.line_to((r.x1 + (band - bar), y));
                ctx.set_paint(color(waterfall_connector_color(rctx), 1.0));
                ctx.set_stroke(kurbo::Stroke::new(0.75));
                ctx.stroke_path(&j);
            }
            if let Some(e) = &s.error_bars {
                let (end, mid) = if horiz { (if v >= 0.0 { b } else { a }, r.center().y) } else { (if v >= 0.0 { b } else { a }, r.center().x) };
                if let Some((lo, hi)) = stats.get(bi).and_then(|st| e.range_in(st, i, end)) {
                    let (p0, p1) = if horiz { (to_v(lo), to_v(hi)) } else { (to_axis(sec, lo), to_axis(sec, hi)) };
                    err_marks.push((mid, p0, p1, bar.min(base * 0.8) * 0.5, e.end_cap));
                }
            }
            if let Some(t) = bar_data_label(c, bk, s, i) {
                let props = data_label_text(s);
                // PowerPoint pads an outside-end label's box away from the bar's end by about
                // 0.215 em more than our 2 pt (measured at 18 pt from its PDF export).
                let extra = 0.215 * axis_label_size(&props, size);
                let (t, lr, align, anchor) = if stacked && !waterfall {
                    // Stacked segments carry their label in the middle, drawn once every
                    // segment is down so the next one up doesn't cover it.
                    (t, r, Align::Center, Anchor::Middle)
                } else if horiz && c.y_reversed {
                    // A reversed axis puts the bar's end on the other side.
                    (t, Rect::new(r.x0 - 40.0 - extra, r.y0, r.x0 - 2.0 - extra, r.y1), Align::Right, Anchor::Middle)
                } else if horiz {
                    (t, Rect::new(r.x1 + 2.0 + extra, r.y0, r.x1 + 40.0 + extra, r.y1), Align::Left, Anchor::Middle)
                } else if (if sec { c.y2_reversed } else { c.y_reversed }) != (waterfall && b < a && !c.subtotals.contains(&i)) {
                    // A waterfall's decrease ends at its lower edge: its label goes under it.
                    (t, Rect::new(r.x0 - 10.0, r.y1 + extra, r.x1 + 10.0, r.y1 + extra + base * 1.4), Align::Center, Anchor::Top)
                } else {
                    (t, Rect::new(r.x0 - 10.0, r.y0 - extra - base * 1.4, r.x1 + 10.0, r.y0 - extra), Align::Center, Anchor::Bottom)
                };
                labels.push((t, moved_label(s, i, lr, draw.frame), align, anchor, props));
            }
        }
        for (t, lr, align, anchor, props) in labels {
            label_with_axis(ctx, rctx, m, &t, lr, LabelStyle { size, align, anchor, col: text_col, bold: false }, &props);
        }
    }
    err_marks
}

/// The label of bar `i` of series `s` in a `bk` bar chart. A percent-stacked bar shows the series'
/// own value in its own number format, not the value axis' percentage.
pub(crate) fn bar_data_label(c: &Chart, bk: ChartType, s: &deckcraft_model::chart::Series, i: usize) -> Option<String> {
    if !c.series_data_labels(s) {
        return None;
    }
    let value = s.values.get(i).copied().flatten()?;
    let auto = if bk.percent() {
        let code = s.number_format.as_deref().unwrap_or("General");
        deckcraft_model::numfmt::format(code, value, c.number_lang())
    } else {
        c.point_data_label(s, i, value)
    };
    // The point's own text (`c:dLbl/c:tx`), its value field showing the automatic label.
    Some(c.own_label_text(s, i, &auto).unwrap_or(auto))
}

#[cfg(test)]
mod bar_label_tests {
    use super::bar_data_label;
    use deckcraft_model::chart::{Chart, ChartType, Series};

    #[test]
    fn missing_bar_values_have_no_label_but_explicit_zero_does() {
        let chart = Chart { data_labels: true, ..Default::default() };
        let series = Series { values: [Some(1.0), None, Some(3.0)].into(), ..Default::default() };

        let labels: Vec<_> = (0..series.values.len()).filter_map(|i| bar_data_label(&chart, ChartType::Column, &series, i)).collect();

        assert_eq!(labels, ["1", "3"]);
        let zero = Series { values: [Some(0.0)].into(), ..Default::default() };
        assert_eq!(bar_data_label(&chart, ChartType::Column, &zero, 0).as_deref(), Some("0"));
    }

    #[test]
    fn percent_stacked_labels_show_the_series_value_not_the_axis_percentage() {
        let chart = Chart { data_labels: true, y_format: Some("0%".into()), ..Default::default() };
        let series = Series { values: [Some(26.0)].into(), ..Default::default() };
        assert_eq!(bar_data_label(&chart, ChartType::PercentColumn, &series, 0).as_deref(), Some("26"));
    }
}

/// The line round each flat pie or doughnut slice: the series' own `c:spPr/a:ln` when it has one
/// (`None` for `a:noFill`), else the chart style's. Styles 1-16 (rows 1 and 2 of the ECMA-376
/// §21.2.2.196 grid, 2 being the default) draw slices with no outline, as PowerPoint does; the later
/// styles separate them with a 1 pt white line.
fn pie_slice_border<'a>(rctx: &Ctx, c: &Chart, s: &'a deckcraft_model::chart::Series) -> Option<ChartPen<'a>> {
    match &s.line {
        Some(l) => chart_line(rctx, Some(l), (Rgba::WHITE, 1.0)),
        None if c.style > 16 => Some((Rgba::WHITE, 1.0).into()),
        None => None,
    }
}

fn draw_pie(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, (area, frame): (Rect, (f64, f64)), base: f64, text_col: Rgba) {
    let Some(s) = c.series.first() else { return };
    let vals: Vec<f64> = s.values.iter().map(|v| v.unwrap_or(0.0).max(0.0)).collect();
    let total: f64 = vals.iter().sum();
    if total <= 0.0 {
        return;
    }
    if c.kind == ChartType::Pie && c.view3d.is_some() {
        crate::pie3d::draw(ctx, rctx, c, m, area, base, text_col);
        return;
    }
    let explosion = |i| pie_explosion(s, i);
    let max_e = (0..vals.len()).map(explosion).fold(0.0, f64::max);
    // The pie fills the plot area's shorter side, as PowerPoint lays out a flat pie automatically.
    let r = (area.width().min(area.height()) / 2.0) / (1.0 + max_e);
    let cen = area.center();
    let mut a0 = -std::f64::consts::FRAC_PI_2;
    let mut slices = Vec::with_capacity(vals.len());
    for (i, v) in vals.iter().enumerate() {
        let sweep = v / total * std::f64::consts::TAU;
        let mid = a0 + sweep / 2.0;
        let offset = explosion(i) * r;
        let slice_cen = Point::new(cen.x + offset * mid.cos(), cen.y + offset * mid.sin());
        let at = |radius: f64, angle: f64| Point::new(slice_cen.x + radius * angle.cos(), slice_cen.y + radius * angle.sin());
        let mut p = BezPath::new();
        if c.kind == ChartType::Doughnut {
            p.move_to(at(r, a0));
        } else {
            p.move_to(slice_cen);
            p.line_to(at(r, a0));
        }
        let arc = kurbo::Arc::new(slice_cen, (r, r), a0, sweep, 0.0);
        p.extend(arc.append_iter(0.1));
        if c.kind == ChartType::Doughnut {
            let inner = r * c.hole_size.clamp(0.1, 0.9);
            p.line_to(at(inner, a0 + sweep));
            let arc = kurbo::Arc::new(slice_cen, (inner, inner), a0 + sweep, -sweep, 0.0);
            p.extend(arc.append_iter(0.1));
        }
        p.close_path();
        slices.push((i, *v, mid, slice_cen, p, a0, sweep));
        a0 += sweep;
    }
    // Every slice's shadow first, then the slices: no shadow falls on a neighbouring slice.
    let shadow = style_shadow(rctx, c);
    let border = pie_slice_border(rctx, c, s);
    if let Some(sh) = shadow {
        let items: Vec<(BezPath, Rgba)> = slices.iter().map(|(i, _, _, _, p, ..)| (p.clone(), pie_slice_color(rctx, c, s, *i))).collect();
        cast_shadows(ctx, rctx, sh, m, &items);
    }
    for (i, _, mid, slice_cen, p, a0, sweep) in slices {
        let at = |radius: f64, angle: f64| Point::new(slice_cen.x + radius * angle.cos(), slice_cen.y + radius * angle.sin());
        ctx.set_transform(m);
        let point_fill = s.point_fills.iter().find(|(k, _)| *k == i).map(|(_, f)| f);
        let col = pie_slice_color(rctx, c, s, i);
        // A 2-D pie or doughnut slice with no fill of its own takes the chart style's fill over its
        // own box (the wedge, centre included, or the ring segment).
        match (c.kind, point_fill, &s.fill) {
            (ChartType::Pie | ChartType::Doughnut, None, None) => match styled_paint(rctx, c, col) {
                Paint::Gradient(shape, stops, _) => ctx.set_paint(crate::paint::gradient(&shape, stops, p.bounding_box(), 1.0)),
                _ => ctx.set_paint(color(col, 1.0)),
            },
            _ => ctx.set_paint(color(col, 1.0)),
        }
        ctx.fill_path(&p);
        let inner = if c.kind == ChartType::Doughnut { r * c.hole_size.clamp(0.1, 0.9) } else { 0.0 };
        if shadow.is_some() {
            // The rim (outer arc, and the hole's arc on a doughnut) carries a 0.75 pt line in the
            // slice's own paint, centred on the edge, while the shadow is cast from the fill path:
            // so the visible colour ends 0.375 pt past the path and the shadow's edge sits
            // 1.81 - 0.375 ≈ 1.45 pt below it, as measured on PowerPoint's PDF. Bars draw no such
            // line, so their shadow keeps the plain fill-path geometry.
            let mut rim = BezPath::new();
            rim.move_to(at(r, a0));
            rim.extend(kurbo::Arc::new(slice_cen, (r, r), a0, sweep, 0.0).append_iter(0.1));
            if inner > 0.0 {
                rim.move_to(at(inner, a0));
                rim.extend(kurbo::Arc::new(slice_cen, (inner, inner), a0, sweep, 0.0).append_iter(0.1));
            }
            ctx.set_stroke(kurbo::Stroke::new(0.75).with_caps(kurbo::Cap::Butt));
            ctx.stroke_path(&rim);
        }
        if let Some(ChartPen { col: line_col, width: line_w, dash: line_dash }) = border {
            ctx.set_paint(color(line_col, 1.0));
            ctx.set_stroke(dashed_stroke(kurbo::Stroke::new(line_w), line_dash, &p));
            // Under a shadow only the straight edges between slices are lined, inside the slice: the
            // shadow shows right up to the coloured rim, as PowerPoint draws it.
            if shadow.is_some() {
                let mut edges = BezPath::new();
                for a in [a0, a0 + sweep] {
                    edges.move_to(at(inner, a));
                    edges.line_to(at(r, a));
                }
                ctx.push_clip_layer(&p);
                ctx.stroke_path(&edges);
                ctx.pop_layer();
            } else {
                ctx.stroke_path(&p);
            }
        }
        if let Some(text) = c.pie_label_text(0, i) {
            let lp = at(r * 0.65, mid);
            let props = data_label_text(s);
            let h = pie_label_half_height(&text, axis_label_size(&props, base));
            label_with_axis(
                ctx,
                rctx,
                m,
                &text,
                moved_label(s, i, Rect::new(lp.x - 30.0, lp.y - h, lp.x + 30.0, lp.y + h), frame),
                LabelStyle {
                    size: base,
                    align: Align::Center,
                    anchor: Anchor::Middle,
                    // The chart's text colour (dark on chart styles 1-40), as PowerPoint draws a
                    // label with no colour of its own, on the slice or not.
                    col: text_col,
                    bold: false,
                },
                &props,
            );
        }
    }
}

/// Half the height of a pie label's box: 10 pt (as for one line at most 16 pt) per line, or the
/// line's own height when the text is larger, so every line of a multi-part label fits.
pub(crate) fn pie_label_half_height(text: &str, base: f64) -> f64 {
    let lines = text.split('\n').count().max(1) as f64;
    let line = if base.is_finite() { (base * 0.6).max(10.0) } else { 10.0 };
    lines * line
}

/// How far slice `i` of a pie is pulled out, as a fraction of the radius (`c:explosion`, at most 4).
pub(crate) fn pie_explosion(s: &deckcraft_model::chart::Series, i: usize) -> f64 {
    f64::from(s.point_explosion.iter().find(|(k, _)| *k == i).map(|(_, e)| *e).or(s.explosion).unwrap_or(0).min(400)) / 100.0
}

/// The fill of slice `i` of a pie: its point's solid fill, else the chart's colour for it.
pub(crate) fn pie_slice_color(rctx: &Ctx, c: &Chart, s: &deckcraft_model::chart::Series, i: usize) -> Rgba {
    s.point_fills
        .iter()
        .find(|(k, _)| *k == i)
        .and_then(|(_, f)| if let Fill::Solid { color: cc } = f { Some(rctx.color(cc, None)) } else { None })
        .unwrap_or_else(|| series_color(rctx, c, i))
}

/// `v` kept within `lo..=hi` without `f64::clamp`'s panic when `lo > hi` (a chart smaller than
/// its label font) or a bound is NaN: the upper bound wins.
pub(crate) fn clamp_soft(v: f64, lo: f64, hi: f64) -> f64 {
    let v = if v < lo { lo } else { v };
    if v > hi { hi } else { v }
}

/// A corner of `plot` whose box stays clear of `pts` (the drawn trendline).
fn caption_at(plot: Rect, box_w: f64, box_h: f64, pts: &[Point], n: usize) -> (f64, f64) {
    let pad = 4.0;
    let shift = n as f64 * (box_h + 2.0);
    let x_right = (plot.x1 - box_w - pad).max(plot.x0 + pad);
    let y_bottom = (plot.y1 - box_h - pad - shift).max(plot.y0 + pad);
    let y_top = (plot.y0 + pad + shift).min(y_bottom);
    let corners = [(plot.x0 + pad, y_top), (x_right, y_top), (plot.x0 + pad, y_bottom), (x_right, y_bottom)];
    let mut best = corners[0];
    let mut best_d = -1.0;
    for (x, y) in corners {
        let mut min_d = f64::MAX;
        for p in pts {
            let dx = if p.x < x {
                x - p.x
            } else if p.x > x + box_w {
                p.x - (x + box_w)
            } else {
                0.0
            };
            let dy = if p.y < y {
                y - p.y
            } else if p.y > y + box_h {
                p.y - (y + box_h)
            } else {
                0.0
            };
            min_d = min_d.min((dx * dx + dy * dy).sqrt());
        }
        if pts.is_empty() {
            min_d = 1.0;
        }
        if min_d > best_d {
            best_d = min_d;
            best = (x, y);
        }
    }
    best
}

fn pad_units(v: Option<f64>) -> f64 {
    v.filter(|v| v.is_finite() && *v > 0.0).map(|v| v.min(3.0)).unwrap_or(0.0)
}

/// Empty category slots reserved for a trendline forecast, capped so the data still fills the plot.
fn forecast_pad(c: &Chart) -> (f64, f64) {
    if matches!(c.kind, ChartType::Scatter | ChartType::Bubble) {
        return (0.0, 0.0);
    }
    let mut back = 0.0_f64;
    let mut fwd = 0.0_f64;
    for s in &c.series {
        if matches!(c.series_kind(s), ChartType::Scatter | ChartType::Bubble) {
            continue;
        }
        for t in s.trendlines.iter().take(8) {
            if t.kind == TrendlineType::MovingAvg {
                continue;
            }
            back = back.max(pad_units(t.backward));
            fwd = fwd.max(pad_units(t.forward));
        }
    }
    (back, fwd)
}

const TREND_INK: [Rgba; 4] = [Rgba::rgb(0x22, 0x22, 0x22), Rgba::rgb(0xB0, 0x30, 0x30), Rgba::rgb(0x1A, 0x5C, 0x7A), Rgba::rgb(0xA0, 0x68, 0x00)];

struct XYMapper<'a> {
    plot: Rect,
    band: f64,
    slot: &'a dyn Fn(f64) -> f64,
    horiz: bool,
    scatter: bool,
    scatter_x: (f64, f64),
    secondary: bool,
    to_axis: &'a dyn Fn(bool, f64) -> f64,
}

fn map_xy(mapper: &XYMapper<'_>, x: f64, y: f64) -> Option<Point> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let value = (mapper.to_axis)(mapper.secondary, y);
    if !value.is_finite() {
        return None;
    }
    let along = if mapper.scatter && mapper.scatter_x.1 > mapper.scatter_x.0 {
        mapper.plot.x0 + (x - mapper.scatter_x.0) / (mapper.scatter_x.1 - mapper.scatter_x.0) * mapper.plot.width()
    } else {
        let origin = if mapper.horiz { mapper.plot.y0 } else { mapper.plot.x0 };
        origin + mapper.band * ((mapper.slot)(x - 1.0) + 0.5)
    };
    if !along.is_finite() {
        return None;
    }
    Some(if mapper.horiz && !mapper.scatter { Point::new(value, along) } else { Point::new(along, value) })
}

/// The part of segment `a`–`b` that lies inside `r`.
fn clip_seg(a: Point, b: Point, r: Rect) -> Option<(Point, Point)> {
    let (mut t0, mut t1) = (0.0, 1.0);
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let p = [-dx, dx, -dy, dy];
    let q = [a.x - r.x0, r.x1 - a.x, a.y - r.y0, r.y1 - a.y];
    for i in 0..4 {
        let (pi, qi) = (p[i], q[i]);
        if pi.abs() < 1e-12 {
            if qi < 0.0 {
                return None;
            }
        } else {
            let t = qi / pi;
            if pi < 0.0 {
                if t > t1 {
                    return None;
                } else if t > t0 {
                    t0 = t;
                }
            } else if t < t0 {
                return None;
            } else if t < t1 {
                t1 = t;
            }
        }
    }
    Some((Point::new(a.x + t0 * dx, a.y + t0 * dy), Point::new(a.x + t1 * dx, a.y + t1 * dy)))
}

struct TrendlineLayout<'a> {
    plot: Rect,
    band: f64,
    slot: &'a dyn Fn(f64) -> f64,
    xscale: Option<(f64, f64, f64)>,
    ncat: usize,
    horiz: bool,
    base: f64,
    text_col: Rgba,
    to_axis: &'a dyn Fn(bool, f64) -> f64,
}

fn draw_trendlines(ctx: &mut dyn Canvas, rctx: &Ctx, c: &Chart, m: Affine, layout: TrendlineLayout<'_>) {
    let TrendlineLayout { plot, band, slot, xscale, ncat, horiz, base, text_col, to_axis } = layout;
    let mut label_n = 0usize;
    for s in &c.series {
        if s.trendlines.is_empty() {
            continue;
        }
        let kind = c.series_kind(s);
        let scatter = matches!(kind, ChartType::Scatter | ChartType::Bubble);
        let sec = c.on_secondary(s);
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for i in 0..ncat {
            let Some(y) = s.values.get(i).copied().flatten().filter(|v| v.is_finite()) else { continue };
            let x = if scatter {
                let Some(x) = s.x_values.get(i).copied().flatten().filter(|v| v.is_finite()) else { continue };
                x
            } else {
                (i + 1) as f64
            };
            xs.push(x);
            ys.push(y);
        }
        // The same x extent the scatter marks use, so the fit sits on the points: the chart's
        // value x axis where it has one, else the series' own x values.
        let (sx0, sx1) = if let (true, Some((lo, hi, _))) = (scatter, xscale) {
            (lo, hi)
        } else if scatter {
            let mut lo = f64::MAX;
            let mut hi = f64::MIN;
            for v in s.x_values.iter().copied().flatten().filter(|v| v.is_finite()) {
                lo = lo.min(v);
                hi = hi.max(v);
            }
            (lo, hi)
        } else {
            (0.0, 0.0)
        };
        let mapper = XYMapper { plot, band, slot, horiz, scatter, scatter_x: (sx0, sx1), secondary: sec, to_axis };
        for (ti, t) in s.trendlines.iter().take(8).enumerate() {
            let Some(fit) = t.fit(&xs, &ys) else { continue };
            let (x0, x1) = fit.span(t.forward, t.backward);
            let samples = fit.samples(x0, x1);
            let mut path = BezPath::new();
            let mut prev: Option<Point> = None;
            let mut ink_pts = Vec::new();
            let mut any = false;
            for w in samples.windows(2) {
                let (Some(a), Some(b)) = (map_xy(&mapper, w[0].0, w[0].1), map_xy(&mapper, w[1].0, w[1].1)) else {
                    prev = None;
                    continue;
                };
                let Some((ca, cb)) = clip_seg(a, b, plot) else {
                    prev = None;
                    continue;
                };
                let cont = prev.is_some_and(|p| (p.x - ca.x).abs() < 0.6 && (p.y - ca.y).abs() < 0.6);
                if cont {
                    path.line_to(cb);
                } else {
                    path.move_to(ca);
                    path.line_to(cb);
                }
                prev = Some(cb);
                if ink_pts.len() < 64 {
                    ink_pts.push(ca);
                    ink_pts.push(cb);
                }
                any = true;
            }
            if !any {
                continue;
            }
            ctx.set_transform(m);
            let ink = TREND_INK.get(ti % TREND_INK.len()).copied().unwrap_or(Rgba::rgb(0x22, 0x22, 0x22));
            ctx.set_paint(color(ink, 1.0));
            ctx.set_stroke(kurbo::Stroke::new(1.6).with_dashes(0.0, [6.0, 3.5]).with_caps(kurbo::Cap::Round));
            ctx.stroke_path(&path);
            let caption = t.caption(&fit);
            if caption.is_empty() {
                continue;
            }
            let lines = caption.chars().filter(|ch| *ch == '\n').count() + 1;
            let box_h = base * 1.3 * lines as f64 + 2.0;
            let widest = caption.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
            let box_w = clamp_soft(widest * base * 0.62, 48.0, plot.width() * 0.72);
            let (x, y) = caption_at(plot, box_w, box_h, &ink_pts, label_n);
            ctx.set_transform(m);
            ctx.set_paint(color(Rgba::WHITE, 1.0));
            ctx.fill_rect(&Rect::new(x, y, x + box_w, y + box_h));
            label(
                ctx,
                rctx,
                m,
                &caption,
                Rect::new(x, y, x + box_w, y + box_h),
                LabelStyle { size: (base * 0.9).clamp(8.0, 13.0), align: Align::Left, anchor: Anchor::Top, col: text_col, bold: false },
            );
            label_n += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);

    #[test]
    fn manual_plot_rectangle_is_a_fraction_of_the_frame() {
        let layout = ManualLayout { x: 0.2, y: 0.1, width: 0.6, height: 0.7, target: ManualLayoutTarget::Inner };
        let rect = manual_layout_rect(layout, 400.0, 300.0);
        assert!((rect.x0 - 80.0).abs() < 1e-9 && (rect.y0 - 30.0).abs() < 1e-9);
        assert!((rect.x1 - 320.0).abs() < 1e-9 && (rect.y1 - 240.0).abs() < 1e-9);
        let mut c = Chart::sample(ChartType::Column);
        c.manual_layout = Some(layout);
        assert_eq!(manual_plot_layout(&c, 400.0, 300.0, false), (None, Some(rect)));
        assert_eq!(manual_plot_layout(&c, 400.0, 300.0, true), (Some(rect), None));
        c.manual_layout = Some(ManualLayout { width: f64::NAN, ..layout });
        assert_eq!(manual_plot_layout(&c, 400.0, 300.0, false), (None, None));
    }

    #[test]
    fn manual_plot_axis_title_area_tracks_the_plot_edges() {
        let plot = Rect::new(80.0, 30.0, 320.0, 240.0);
        let area = manual_axis_title_area(plot, 10.0);
        assert_eq!((area.x0, area.y0, area.x1, area.y1), (61.0, 11.0, 320.0, 259.0));
    }
    #[test]
    fn category_by_series_cells_are_budgeted() {
        assert!(!over_cell_budget(&Chart::sample(ChartType::Column)));
        // Excel's maximum chart (255 series x 32,000 points) is within the budget; one more point is not.
        assert_eq!(MAX_CHART_CELLS, 8_160_000);
        assert!(!cells_over_budget(32_000, 255));
        assert!(cells_over_budget(32_001, 255));
        assert!(cells_over_budget(usize::MAX, 2));
    }

    #[test]
    fn tiny_data_gets_several_ticks() {
        let sc = deckcraft_model::chart::axis_scale(1e-13, 5e-13, None, None, None, 8, true);
        assert!(axis_ticks(sc).count() >= 3, "{sc:?}");
    }

    #[test]
    fn scatter_x_is_a_value_scale_over_all_series() {
        let mut c = Chart::sample(ChartType::Scatter);
        c.series[0].x_values = vec![Some(0.5), Some(7.2), None];
        assert_eq!(value_x_scale(&c, 8), Some((0.0, 8.0, 1.0)));
        assert_eq!(value_x_scale(&Chart::sample(ChartType::Column), 8), None);
    }

    #[test]
    fn scatter_sequential_x_has_numeric_axis_headroom() {
        let mut c = Chart::sample(ChartType::Scatter);
        c.series.truncate(1);
        c.series[0].x_values = (1..=4).map(|i| Some(i as f64)).collect();
        c.series[0].values = vec![Some(8.2), Some(3.2), Some(1.4), Some(1.2)];
        let (x, _) = xy_axis_scales(&c, Rect::new(0.0, 0.0, 300.0, 200.0), 18.0).expect("scatter scales");
        assert_eq!(x, (0.0, 5.0, 1.0));
    }

    #[test]
    fn right_legend_is_a_centred_column_and_narrows_the_plot() {
        let (o, plot) = legend_layout("r", (60.0, 100.0), AREA, 5.0, false);
        assert_eq!((o.x, o.y), (340.0, 100.0));
        assert_eq!((plot.x0, plot.x1, plot.y0, plot.y1), (0.0, 335.0, 0.0, 300.0));
    }

    #[test]
    fn left_top_and_corner_positions() {
        let (o, plot) = legend_layout("l", (60.0, 100.0), AREA, 5.0, false);
        assert_eq!((o.x, o.y, plot.x0, plot.x1), (0.0, 100.0, 65.0, 400.0));
        let (o, plot) = legend_layout("t", (100.0, 14.0), AREA, 5.0, false);
        assert_eq!((o.x, o.y, plot.y0, plot.y1), (150.0, 0.0, 19.0, 300.0));
        let (o, plot) = legend_layout("tr", (60.0, 100.0), AREA, 5.0, false);
        assert_eq!((o.x, o.y, plot.x1), (340.0, 0.0, 335.0));
    }

    #[test]
    fn bottom_legend_keeps_the_old_row_layout() {
        let (o, plot) = legend_layout("b", (100.0, 14.0), AREA, 5.0, false);
        assert_eq!((o.x, o.y, plot.y1, plot.x1), (150.0, 286.0, 281.0, 400.0));
    }

    #[test]
    fn overlay_does_not_shrink_the_plot() {
        let (o, plot) = legend_layout("r", (60.0, 100.0), AREA, 5.0, true);
        assert_eq!(plot, AREA);
        assert_eq!(o.x, 340.0);
    }

    #[test]
    fn clip_keeps_the_part_inside_the_plot() {
        let r = Rect::new(0.0, 0.0, 100.0, 50.0);
        let (a, b) = clip_seg(Point::new(-50.0, 25.0), Point::new(150.0, 25.0), r).expect("clipped");
        assert!((a.x - 0.0).abs() < 1e-6 && (b.x - 100.0).abs() < 1e-6);
        assert!((a.y - 25.0).abs() < 1e-6);
        assert!(clip_seg(Point::new(-10.0, -10.0), Point::new(-1.0, -1.0), r).is_none());
        let (a, b) = clip_seg(Point::new(10.0, 10.0), Point::new(40.0, 20.0), r).expect("inside");
        assert!((a.x - 10.0).abs() < 1e-6 && (b.x - 40.0).abs() < 1e-6);
    }

    #[test]
    fn caption_keeps_clear_of_a_line_into_the_top_right() {
        let plot = Rect::new(0.0, 0.0, 200.0, 100.0);
        let pts = [Point::new(20.0, 80.0), Point::new(180.0, 15.0)];
        let (x, y) = caption_at(plot, 60.0, 20.0, &pts, 0);
        assert!(x > 100.0 && y > 40.0, "label on the line at {x} {y}");
    }

    #[test]
    fn forecast_reserves_at_most_three_category_slots() {
        use deckcraft_model::chart::Trendline;
        let mut c = Chart::sample(ChartType::Line);
        c.series[0].trendlines.push(Trendline { forward: Some(10.0), backward: Some(0.5), ..Default::default() });
        assert_eq!(forecast_pad(&c), (0.5, 3.0));
        c.series[0].trendlines[0].kind = TrendlineType::MovingAvg;
        assert_eq!(forecast_pad(&c), (0.0, 0.0));
        c.kind = ChartType::Scatter;
        c.series[0].trendlines[0].kind = TrendlineType::Linear;
        assert_eq!(forecast_pad(&c), (0.0, 0.0));
    }
}
