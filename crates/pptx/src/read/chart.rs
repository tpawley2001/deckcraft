//! Chart parts (`c:chartSpace`) → [`Chart`]. The original XML is kept in `Chart.raw`, and where
//! each series reads its data in the chart's workbook in `Chart.source`.

use deckcraft_model::chart::{
    AxisCrossing, AxisTicks, BandFormat, BarShape, Chart, ChartSource, ChartType, DateAxis, DispBlanks, ErrorBars, LabelParts, LabelPiece, LabelPos,
    ManualLayout, ManualLayoutTarget, PointLabel, PointMarker, SecondaryXAxis, Series, SeriesSource, SurfaceStyle, TickMark, TimeUnit, TitleRun,
    Trendline, TrendlineType, View3d,
};
use deckcraft_model::style::Fill;

use crate::xml::El;

/// The plot area's `c:manualLayout` (ECMA-376 Part 1, 21.2.2.95) when its position is given from
/// the frame's edges (`xMode`/`yMode` `edge`; the default `factor` offsets the automatic position,
/// which only the renderer knows, so such a layout stays automatic). `w`/`h` are sizes, or in
/// `wMode`/`hMode` `edge` the right and bottom edges. An invalid rectangle gives `None`.
fn manual_layout(layout: &El) -> Option<ManualLayout> {
    let edge = |name: &str| match layout.child_val(name).unwrap_or("factor") {
        "edge" => Some(true),
        "factor" => Some(false),
        _ => None,
    };
    let target = match layout.child_val("layoutTarget").unwrap_or("outer") {
        "inner" => ManualLayoutTarget::Inner,
        "outer" => ManualLayoutTarget::Outer,
        _ => return None,
    };
    if !edge("xMode")? || !edge("yMode")? {
        return None;
    }
    let (w_edge, h_edge) = (edge("wMode")?, edge("hMode")?);
    let x = layout.child("x")?.f64("val")?;
    let y = layout.child("y")?.f64("val")?;
    let w = layout.child("w")?.f64("val")?;
    let h = layout.child("h")?.f64("val")?;
    let manual = ManualLayout { x, y, width: if w_edge { w - x } else { w }, height: if h_edge { h - y } else { h }, target };
    manual.is_valid().then_some(manual)
}

/// A data label's `c:manualLayout` (ECMA-376 Part 1, 21.2.2.95): in `factor` mode (the default)
/// `x`/`y` move the label from its automatic position by a fraction of the chart frame. A missing
/// coordinate is 0; `edge` mode, values outside -1..1 and a zero offset give `None`.
fn label_offset(layout: &El) -> Option<[f64; 2]> {
    for mode in ["xMode", "yMode"] {
        if layout.child_val(mode).is_some_and(|m| m != "factor") {
            return None;
        }
    }
    let coord = |name: &str| match layout.child(name) {
        None => Some(0.0),
        Some(e) => e.f64("val").filter(|v| v.is_finite() && (-1.0..=1.0).contains(v)),
    };
    let (x, y) = (coord("x")?, coord("y")?);
    (x != 0.0 || y != 0.0).then_some([x, y])
}

/// A chart title's `c:layout/c:manualLayout` (ECMA-376 Part 1, 21.2.2.95) when both `xMode` and
/// `yMode` are `edge`: its `x`/`y` as fractions of the frame, clamped to 0..1. Factor mode (the
/// default) offsets the automatic position and is not kept; non-finite values give `None`.
fn title_position(title: &El) -> Option<(f64, f64)> {
    let layout = title.child("layout")?.child("manualLayout")?;
    if layout.child_val("xMode") != Some("edge") || layout.child_val("yMode") != Some("edge") {
        return None;
    }
    let x = layout.child("x")?.f64("val")?;
    let y = layout.child("y")?.f64("val")?;
    (x.is_finite() && y.is_finite()).then(|| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
}

/// The legend's `c:layout/c:manualLayout` (ECMA-376 Part 1, 21.2.2.95) when both `xMode` and
/// `yMode` are `edge` (absent means `factor`, an offset from the automatic place, which stays
/// automatic): its box as fractions of the frame. `w`/`h` are sizes, or the right and bottom edges
/// in `wMode`/`hMode` `edge`. A missing value or an empty or out-of-frame box gives `None`.
fn legend_layout(legend: &El) -> Option<ManualLayout> {
    let layout = legend.child("layout")?.child("manualLayout")?;
    let mode = |name: &str| layout.child_val(name).unwrap_or("factor");
    if mode("xMode") != "edge" || mode("yMode") != "edge" {
        return None;
    }
    let x = layout.child("x")?.f64("val")?;
    let y = layout.child("y")?.f64("val")?;
    let w = layout.child("w")?.f64("val")?;
    let h = layout.child("h")?.f64("val")?;
    let width = if mode("wMode") == "edge" { w - x } else { w };
    let height = if mode("hMode") == "edge" { h - y } else { h };
    let manual = ManualLayout { x, y, width, height, target: ManualLayoutTarget::Outer };
    (manual.is_valid() && width > 0.0 && height > 0.0).then_some(manual)
}

/// Colour, gradient and pattern fills of chart parts. Picture fills need the chart part's
/// relationships and are read by [`area_pictures`].
fn simple_fill(sp: Option<&El>) -> Option<Fill> {
    let sp = sp?;
    for e in sp.elements() {
        match e.local() {
            "noFill" => return Some(Fill::None),
            "solidFill" => return super::dml::color(e).map(|color| Fill::Solid { color }),
            "gradFill" => return Some(Fill::Gradient(super::dml::gradient(e))),
            "pattFill" => return Some(Fill::Pattern(super::dml::pattern(e))),
            _ => {}
        }
    }
    None
}

fn simple_line(sp: Option<&El>) -> Option<deckcraft_model::Line> {
    let ln = sp?.child("ln")?;
    let mut l = deckcraft_model::Line { width: super::dml::pt(ln, "w"), ..Default::default() };
    l.fill = simple_fill(Some(ln));
    l.dash = ln.elements().find_map(super::dml::dash);
    Some(l)
}

pub(crate) fn rich_text(t: &El) -> Option<String> {
    let tx = t.child("tx")?;
    if let Some(r) = tx.child("rich") {
        let s = r.children_named("p").map(|p| p.text()).collect::<Vec<_>>().join("\n");
        return Some(s);
    }
    tx.find("v").map(|v| v.text())
}

/// A chart title's rich-text runs (§21.2.2.156 rich, §21.1.2.3.8 r) with their effective weight,
/// slant and size: the run's own `a:rPr`, else its paragraph's `a:pPr/a:defRPr`. Empty unless 2+
/// runs differ in one of those, so a title with one style keeps the single-style path. An `a:br`
/// inside a paragraph is a line break in the run text before it.
pub(super) fn title_runs(t: &El) -> Vec<TitleRun> {
    let flag = |e: Option<&El>, name: &str| match e?.attr(name)? {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    };
    let size = |e: Option<&El>| {
        e?.attr("sz").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0).map(|v| (v / 100.0).clamp(1.0, 400.0))
    };
    let Some(rich) = t.child("tx").and_then(|x| x.child("rich")) else { return Vec::new() };
    let mut runs: Vec<TitleRun> = Vec::new();
    for (i, p) in rich.children_named("p").enumerate() {
        let def = p.child("pPr").and_then(|p| p.child("defRPr"));
        let mut first = i > 0;
        let mut in_para = false;
        for e in p.elements() {
            if e.is("br") {
                if in_para && let Some(last) = runs.last_mut() {
                    last.text.push('\n');
                }
                continue;
            }
            if !e.is("r") {
                continue;
            }
            let text = e.child("t").map(|t| t.text()).unwrap_or_default();
            if text.is_empty() {
                continue;
            }
            let pr = e.child("rPr");
            runs.push(TitleRun {
                text,
                bold: flag(pr, "b").or_else(|| flag(def, "b")),
                italic: flag(pr, "i").or_else(|| flag(def, "i")),
                size: size(pr).or_else(|| size(def)),
                new_paragraph: std::mem::take(&mut first),
            });
            in_para = true;
        }
    }
    let style = |r: &TitleRun| (r.bold, r.italic, r.size);
    match runs.first() {
        Some(r0) if runs.len() >= 2 && runs.iter().any(|r| style(r) != style(r0)) => runs,
        _ => Vec::new(),
    }
}

/// Most category/value/size slots one chart may decode across all its series and caches, so
/// sparse `ptCount`/`idx` declarations can't expand far beyond the XML they came from.
pub(crate) const MAX_CHART_POINTS: usize = 1_000_000;
/// Data slots (values and categories) the charts of one presentation may hold in all; a chart past
/// it is read as a placeholder frame. Each frame that references a chart decodes its own copy.
pub(crate) const MAX_PRESENTATION_CHART_POINTS: usize = 4_000_000;

/// Chart part bytes all chart frames of a presentation may decode, counting every attempt: a
/// chart that is rejected, or has no data slots, would otherwise be decoded again for each frame
/// that shows it.
pub(crate) const MAX_CHART_DECODE_BYTES: usize = 256 * 1024 * 1024;

/// Slots a decoded chart holds, counting the chart itself as at least one.
pub(crate) fn point_count(c: &Chart) -> usize {
    let series = |s: &deckcraft_model::chart::Series| {
        let bars = s.error_bars.as_ref().map_or(0, |e| e.plus.len().saturating_add(e.minus.len()));
        s.values.len().saturating_add(s.x_values.len()).saturating_add(s.sizes.len()).saturating_add(bars)
    };
    let levels: usize = c.category_levels.iter().map(Vec::len).sum();
    1usize.saturating_add(c.categories.len()).saturating_add(levels).saturating_add(c.series.iter().map(series).fold(0, usize::saturating_add))
}

/// Bytes of the strings a kept relationship owns.
fn part_bytes(p: &deckcraft_model::chart::ChartPart) -> usize {
    p.bytes.len() + p.name.len() + p.content_type.len()
}

fn rel_bytes(r: &deckcraft_model::chart::ChartRel) -> usize {
    r.id.len() + r.rel_type.len() + r.target.len() + r.part.len()
}

/// Most slots one cache may hold.
const MAX_CACHE_POINTS: usize = 100_000;

/// String values from `c:cat`/`c:tx` (str or num refs, caches or literals). Every slot returned
/// is taken from `budget`; once it runs out the values are cut short.
fn strings(e: &El, budget: &mut usize) -> Vec<String> {
    let cap = MAX_CACHE_POINTS.min(*budget);
    let out = strings_capped(e, cap);
    *budget = budget.saturating_sub(out.len());
    out
}

fn strings_capped(e: &El, cap: usize) -> Vec<String> {
    let cache = e.find("strCache").or_else(|| e.find("numCache")).or_else(|| e.find("strLit")).or_else(|| e.find("numLit"));
    if let Some(c) = cache {
        let n = (c.child("ptCount").and_then(|p| p.u32("val")).unwrap_or(0) as usize).min(cap);
        return points(c, n, cap);
    }
    if let Some(ml) = e.find("multiLvlStrCache") {
        // The first level holds the leaves.
        if let Some(l) = ml.child("lvl") {
            return points(l, multi_level_count(ml, cap), cap);
        }
    }
    if cap > 0
        && let Some(v) = e.child("v")
    {
        return vec![v.text()];
    }
    vec![]
}

/// The `c:pt` values of a cache or `c:lvl`, by `idx`: `n` slots, grown to the highest index
/// below `cap`; a missing index is blank.
fn points(c: &El, n: usize, cap: usize) -> Vec<String> {
    let mut out = vec![String::new(); n.min(cap)];
    for pt in c.children_named("pt").take(MAX_CACHE_POINTS) {
        let i = pt.u32("idx").unwrap_or(0) as usize;
        if i >= cap {
            continue;
        }
        let v = pt.child("v").map(|v| v.text()).unwrap_or_default();
        if i >= out.len() {
            out.resize(i + 1, String::new());
        }
        if let Some(s) = out.get_mut(i) {
            *s = v;
        }
    }
    out
}

/// A `c:multiLvlStrCache`'s category count (`c:ptCount`), at most `cap`.
fn multi_level_count(ml: &El, cap: usize) -> usize {
    (ml.child("ptCount").and_then(|p| p.u32("val")).unwrap_or(0) as usize).min(cap)
}

/// Most outer levels read from a multi-level category cache.
const MAX_OUTER_LEVELS: usize = 8;

/// The outer levels of multi-level categories (`c:multiLvlStrRef`, ECMA-376 Part 1 §21.2.2.102):
/// each `c:lvl` after the first, innermost first, `n` labels each (the leaves' count), blank
/// where a group continues. Every slot is taken from `budget`.
fn outer_levels(cat: &El, n: usize, budget: &mut usize) -> Vec<Vec<String>> {
    let Some(ml) = cat.find("multiLvlStrCache") else { return vec![] };
    let mut out = vec![];
    for l in ml.children_named("lvl").skip(1).take(MAX_OUTER_LEVELS) {
        let cap = n.min(*budget);
        if cap == 0 {
            break;
        }
        let mut lv = points(l, cap, cap);
        lv.resize(cap, String::new());
        *budget = budget.saturating_sub(lv.len());
        out.push(lv);
    }
    out
}

fn numbers(e: &El, budget: &mut usize) -> Vec<Option<f64>> {
    strings(e, budget).into_iter().map(|s| s.trim().parse::<f64>().ok().filter(|v| v.is_finite())).collect()
}

/// The workbook formula of `c:tx`, `c:cat`, `c:val`… (`Sheet1!$B$2:$B$5`). Multi-level category
/// references span several columns: they are left out.
fn formula(e: Option<&El>) -> Option<String> {
    let r = e?.elements().find(|r| r.is("strRef") || r.is("numRef"))?;
    let f = r.child("f")?.text();
    let f = f.trim();
    (!f.is_empty()).then(|| f.to_string())
}

/// The formulas of one `c:ser`: name, categories (or X values), values and bubble sizes.
fn series_formulas(s: &El) -> [Option<String>; 4] {
    [
        formula(s.child("tx")),
        formula(s.child("cat").or_else(|| s.child("xVal"))),
        formula(s.child("val").or_else(|| s.child("yVal"))),
        formula(s.child("bubbleSize")),
    ]
}

/// Parse a chart part. Returns `None` for something that isn't a chart we can read.
pub fn read_chart_xml(bytes: &[u8]) -> Option<Chart> {
    let doc = crate::xml::parse(bytes).ok()?;
    let style = chart_style(&doc.root);
    let mut root = doc.root;
    super::resolve_mc(&mut root, 0);
    if !root.is("chartSpace") {
        return None;
    }
    let mut c = chart_from(&root)?;
    c.style = style;
    c.raw = Some(String::from_utf8_lossy(bytes).into_owned());
    Some(c)
}

/// PowerPoint's chart text size when nothing sets one, in points: measured on its axis, legend
/// and data labels.
const DEFAULT_CHART_TEXT_SIZE: f64 = 10.0;

/// A chart part that sets no text size anywhere (`sized` false) and whose style part gives no
/// label size draws its labels, legend and data labels at the application default
/// (ECMA-376 §21.2.2.216, §21.2.2.29), not at a size scaled to the chart frame. The chart space
/// and title sizes stay unset, so the title keeps its own default.
pub(crate) fn default_text_size(c: &mut Chart, sized: bool) {
    if !sized && c.text_size.is_none() && c.style_text_sizes.labels().is_none() {
        c.text_size = Some(DEFAULT_CHART_TEXT_SIZE);
    }
}

/// Whether any run property in the chart part (`a:defRPr`, `a:rPr`, `a:endParaRPr`) sets a size.
fn has_any_size(e: &El, depth: usize) -> bool {
    if depth > 64 {
        return false;
    }
    if (e.is("defRPr") || e.is("rPr") || e.is("endParaRPr")) && e.attr("sz").is_some() {
        return true;
    }
    e.elements().any(|c| has_any_size(c, depth + 1))
}

/// The chart style of a `c:chartSpace` before its markup compatibility is resolved: a direct
/// `c:style`, else the `c14:style` (100 + the style) of an `mc:AlternateContent` choice or the
/// `c:style` of its fallback, else 2.
pub(crate) fn chart_style(root: &El) -> u32 {
    let plain = |e: Option<&El>| e.and_then(|s| s.attr("val")).and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| (1..=48).contains(v));
    if let Some(s) = plain(root.child("style")) {
        return s;
    }
    root.children_named("AlternateContent")
        .find_map(|ac| {
            let c14 = ac
                .children_named("Choice")
                .filter_map(|ch| ch.child_val("style"))
                .filter_map(|v| v.trim().parse::<u32>().ok())
                .find(|v| (101..=148).contains(v))
                .map(|v| v - 100);
            c14.or_else(|| plain(ac.child("Fallback").and_then(|f| f.child("style"))))
        })
        .unwrap_or(2)
}

/// The chart a graphic frame points at. A chart that would cross the presentation's point or
/// decode limits is not modelled: it is kept as its original part with the relationships it
/// reaches (`verbatim`), so a save writes it back whole instead of dropping it and its workbook.
///
/// `frame` is the graphic frame's size in points, which places shapes drawn on the chart.
pub(crate) fn frame_chart(imp: &mut super::Imp, part: &super::Part, rid: &str, uri: &str, frame: Option<(f64, f64)>) -> Option<Chart> {
    let rel = part.rels.get(rid)?;
    let chartex = uri.ends_with("/chartex");
    let bytes = imp.pkg.xml_bytes(&rel.target)?;
    if imp.chart_decode_bytes.saturating_add(bytes.len()) > MAX_CHART_DECODE_BYTES {
        log::warn!("pptx: chart {} is past the presentation's chart decode limit and is not kept", rel.target);
        return None;
    }
    imp.chart_decode_bytes += bytes.len();
    let parsed = if imp.chart_points < imp.chart_points_cap {
        let c = if chartex { super::read_chartex_xml(bytes) } else { super::read_chart_xml(bytes) }?;
        let n = point_count(&c);
        if imp.chart_points.saturating_add(n) <= imp.chart_points_cap {
            imp.chart_points = imp.chart_points.saturating_add(n);
            let mut c = c;
            c.theme_override = read_theme_override(imp, &rel.target);
            if chartex {
                c.style_text_sizes = style_text_sizes(imp, &rel.target);
                // The title's own weight, else the style part's, else regular: PowerPoint draws an
                // Office 2016 chart's title in regular weight.
                if c.title_bold.is_none() {
                    c.title_bold = style_title_bold(imp, &rel.target).or(Some(false));
                }
            } else {
                area_pictures(imp, &rel.target, bytes, &mut c);
                c.user_shapes = user_shapes(imp, &rel.target, bytes, frame);
            }
            c.kept = capture_kept(imp, &rel.target);
            return Some(c);
        }
        Some(c)
    } else {
        None
    };
    // Past the limit: keep the part itself (charged to the sidecar budget) and show an empty chart.
    if chartex || imp.kept_sidecar_bytes.saturating_add(bytes.len()) > MAX_KEPT_TOTAL_BYTES {
        log::warn!("pptx: chart {} is past the presentation's chart limits and is not kept", rel.target);
        return None;
    }
    imp.kept_sidecar_bytes += bytes.len();
    log::warn!("pptx: chart {} is past the presentation's chart limits; shown empty and written back unchanged", rel.target);
    let mut c = parsed.unwrap_or_default();
    c.series.clear();
    c.categories.clear();
    c.category_levels.clear();
    c.raw = Some(String::from_utf8_lossy(bytes).into_owned());
    c.verbatim = true;
    c.kept = capture_kept(imp, &rel.target);
    Some(c)
}

/// At most this many anchors are read from one chart drawing part.
const MAX_USER_SHAPES: usize = 1000;

/// Shapes drawn on the chart: the chart drawing part `c:userShapes r:id` points at (ECMA-376
/// Part 1 §21.2.2.228, §21.3), each anchor's shape placed by fractions of the chart frame.
fn user_shapes(imp: &mut super::Imp, chart_part: &str, bytes: &[u8], frame: Option<(f64, f64)>) -> Vec<deckcraft_model::chart::ChartUserShape> {
    let mut out = vec![];
    if !bytes.windows(10).any(|w| w == b"userShapes") {
        return out;
    }
    let Ok(doc) = crate::xml::parse(bytes) else { return out };
    let Some(rid) = doc.root.child("userShapes").and_then(|u| u.attr("r:id")) else { return out };
    let rels = imp.pkg.rels(chart_part);
    let Some(target) = rels.get(rid).filter(|r| !r.external && r.kind == "chartUserShapes").map(|r| r.target.clone()) else { return out };
    let Some(mut d) = imp.pkg.xml(&target) else { return out };
    super::resolve_mc(&mut d.root, 0);
    let part = super::Part::new(imp.pkg, &target, &d);
    let mut ctx = super::shapes::IdCtx { fresh: true, ..Default::default() };
    for a in d.root.elements().filter(|a| matches!(a.local(), "relSizeAnchor" | "absSizeAnchor")).take(MAX_USER_SHAPES) {
        let Some(el) = a.elements().find(|e| matches!(e.local(), "sp" | "pic" | "grpSp" | "cxnSp" | "graphicFrame")) else { continue };
        let Some(anchor) = anchor_rect(a, frame) else { continue };
        let Some(shape) = super::shapes::chart_drawing_shape(imp, &part, &mut ctx, el) else { continue };
        // An anchor PowerPoint can't use (reversed, or of no size) falls back to the shape's own
        // transform, relative to the chart frame (MS-OI29500 2.1.1600, 2.1.1604, 2.1.1608).
        let rect = match anchor {
            Anchor::Rect(r) => Some(r),
            Anchor::Fallback => shape
                .xfrm
                .zip(frame)
                .and_then(|(x, (fw, fh))| (fw > 0.0 && fh > 0.0 && x.w > 0.0 && x.h > 0.0).then(|| [x.x / fw, x.y / fh, x.w / fw, x.h / fh])),
        };
        let Some([x, y, width, height]) = rect.filter(|r| r.iter().all(|v| v.is_finite()) && r[2] > 0.0 && r[3] > 0.0) else { continue };
        out.push(deckcraft_model::chart::ChartUserShape { x, y, width, height, shape });
    }
    out
}

enum Anchor {
    /// Left, top, width, height as fractions of the chart frame.
    Rect([f64; 4]),
    /// Placed by the shape's own `a:xfrm`.
    Fallback,
}

/// Where an anchor (`cdr:relSizeAnchor` §21.3.2.21, `cdr:absSizeAnchor` §21.3.2.1) puts its shape;
/// `None` when it is unreadable.
fn anchor_rect(a: &El, frame: Option<(f64, f64)>) -> Option<Anchor> {
    let point = |e: &El| -> Option<(f64, f64)> {
        let n = |k: &str| e.child(k).and_then(|v| v.text().trim().parse::<f64>().ok()).filter(|v| v.is_finite());
        Some((n("x")?, n("y")?))
    };
    let (fx, fy) = point(a.child("from")?)?;
    if a.local() == "relSizeAnchor" {
        let (tx, ty) = point(a.child("to")?)?;
        if fx > tx || fy > ty {
            return Some(Anchor::Fallback);
        }
        return Some(Anchor::Rect([fx, fy, tx - fx, ty - fy]));
    }
    let ext = a.child("ext")?;
    let (cx, cy) = (ext.f64("cx")?, ext.f64("cy")?);
    if !(cx.is_finite() && cy.is_finite()) {
        return None;
    }
    if cx <= 0.0 || cy <= 0.0 {
        return Some(Anchor::Fallback);
    }
    let (fw, fh) = frame.filter(|(w, h)| *w > 0.0 && *h > 0.0)?;
    Some(Anchor::Rect([fx, fy, cx / 12700.0 / fw, cy / 12700.0 / fh]))
}

pub(crate) fn chart_from(root: &El) -> Option<Chart> {
    chart_within(root, MAX_CHART_POINTS)
}

/// [`chart_from`] decoding at most `budget` data slots in all.
fn chart_within(root: &El, mut budget: usize) -> Option<Chart> {
    let ch = root.child("chart")?;
    let pa = ch.child("plotArea")?;
    let mut c =
        Chart { categories: vec![], series: vec![], title: None, legend: None, gridlines: false, implicit_format: true, ..Default::default() };
    c.style = root.child_val("style").and_then(|v| v.parse().ok()).unwrap_or(2);
    // A title without `c:tx` is automatic: the series name of a single-series chart (set below
    // once the series are read), else "Chart Title".
    let mut auto_title = false;
    if let Some(t) = ch.child("title") {
        auto_title = t.child("tx").is_none();
        c.title_position = title_position(t);
        c.title = Some(rich_text(t).unwrap_or_else(|| "Chart Title".into()));
    }
    // `c:dispBlanksAs` without `val` is the schema default, `zero`.
    c.disp_blanks = ch.child("dispBlanksAs").and_then(|d| DispBlanks::parse(d.attr("val").unwrap_or("zero")));
    if flag(ch, "autoTitleDeleted") == Some(true) {
        c.title = None;
    } else if let Some(t) = ch.child("title") {
        c.title_runs = title_runs(t);
    }
    c.legend = ch.child("legend").map(|l| l.child_val("legendPos").unwrap_or("r").to_string());
    c.legend_layout = ch.child("legend").and_then(legend_layout);
    // An explicit `c:overlay` wins; without one, a legend that also has no `c:legendPos` is drawn
    // over the plot (PowerPoint), while a positioned legend makes room.
    c.legend_overlay = ch.child("legend").is_some_and(|l| flag(l, "overlay").unwrap_or_else(|| l.child("legendPos").is_none()));
    // An entry's own text (`c:legendEntry/c:txPr`) over the legend's, as for any text.
    c.legend_entries = ch
        .child("legend")
        .into_iter()
        .flat_map(|l| l.children_named("legendEntry"))
        .take(MAX_LEGEND_ENTRIES)
        .filter_map(|e| {
            // The paragraph's own run properties first, then the list style's defaults
            // (`a:lstStyle` comes before `a:p`, and is the less specific of the two).
            let tx = e.child("txPr");
            let para = tx.and_then(|t| t.child("p"));
            let idx = e.child("idx").and_then(|i| i.u32("val"))?;
            // `c:delete` takes the entry out of the legend; its `val` defaults to true.
            if e.child("delete").is_some_and(|d| d.bool("val").unwrap_or(true)) {
                return Some(deckcraft_model::chart::LegendEntry { idx, deleted: true, ..Default::default() });
            }
            let entry = deckcraft_model::chart::LegendEntry {
                idx,
                deleted: false,
                size: text_size(para).or_else(|| text_size(tx)),
                bold: text_bold(para).or_else(|| text_bold(tx)),
                color: text_color(para).or_else(|| text_color(tx)),
            };
            (entry.size.is_some() || entry.bold.is_some() || entry.color.is_some()).then_some(entry)
        })
        .collect();
    c.chart_fill = simple_fill(root.child("spPr"));
    c.plot_fill = simple_fill(pa.child("spPr"));
    c.manual_layout = pa.child("layout").and_then(|l| l.child("manualLayout")).and_then(manual_layout);
    c.chart_line = simple_line(root.child("spPr"));

    let mut kinds: Vec<ChartType> = vec![];
    // The value axis the first plot group uses is the primary one; a group on another value axis
    // (a combo chart's line on the right) is on the secondary axis.
    let val_map: std::collections::HashMap<&str, bool> =
        pa.children_named("valAx").filter_map(|a| Some((a.child_val("axId")?, matches!(a.child_val("axPos"), Some("l" | "r"))))).collect();
    let primary_val = primary_value_axis(pa, &val_map);
    let mut formulas: Vec<[Option<String>; 4]> = vec![];
    for g in pa.elements() {
        let name = g.local();
        if !name.ends_with("Chart") {
            continue;
        }
        let Some(kind) = group_chart_type(name, g) else { continue };
        if name == "stockChart" {
            c.up_down_bars = g.child("upDownBars").is_some();
        }
        if matches!(name, "bar3DChart" | "pie3DChart" | "area3DChart" | "surface3DChart") && c.view3d.is_none() {
            c.view3d = Some(read_view3d(ch.child("view3D"), g));
        }
        if matches!(name, "surfaceChart" | "surface3DChart") && c.surface.is_none() {
            c.surface = Some(read_surface(g));
        }
        let group_labels = read_group_settings(g, &mut c);
        kinds.push(kind);
        let val_axis = group_value_axis(&val_map, g);
        let secondary = val_axis.is_some() && val_axis != primary_val;
        for s in g.children_named("ser").take(1000) {
            let had_categories = !c.categories.is_empty();
            let ser = read_series(s, g, (kind, secondary, group_labels), &mut c.categories, &mut budget);
            if !had_categories
                && !c.categories.is_empty()
                && let Some(cat) = s.child("cat").filter(|cat| cat.child("multiLvlStrRef").is_some())
            {
                c.category_levels = outer_levels(cat, c.categories.len(), &mut budget);
                c.category_levels_ref = cat.path(&["multiLvlStrRef", "f"]).map(|f| f.text()).filter(|f| !f.is_empty());
            }
            formulas.push(series_formulas(s));
            c.series.push(ser);
        }
    }
    // `autoTitleDeleted val="0"` without `c:title`: PowerPoint and LibreOffice draw the series name as the title of a single-series chart.
    if ch.child("title").is_none() && flag(ch, "autoTitleDeleted") == Some(false) && c.series.len() == 1 {
        c.title = c.series.first().map(|s| s.name.clone()).filter(|n| !n.is_empty());
    }
    // An automatic `c:title` on a single-series chart shows the series name; an unnamed series keeps "Chart Title".
    if auto_title
        && c.title.is_some()
        && c.series.len() == 1
        && let Some(name) = c.series.first().map(|s| s.name.clone()).filter(|n| !n.is_empty())
    {
        c.title = Some(name);
    }
    let first = *kinds.first()?;
    c.kind = if kinds.iter().any(|k| *k != first) { ChartType::Combo } else { first };
    // A 3-D view is drawn and written for a chart of 3-D bars, 3-D areas or a 3-D pie alone.
    if c.kind == ChartType::Combo {
        c.view3d = None;
    }
    if c.kind != ChartType::Combo {
        for s in &mut c.series {
            s.kind = None;
            s.secondary_axis = false;
        }
    }
    c.lang = root.child_val("lang").map(str::to_string);
    c.date1904 = flag(root, "date1904") == Some(true);
    let (val_ax, cat_ax) = read_axes(&mut c, pa, &primary_val);
    let sized = has_any_size(root, 0);
    read_text_styles(&mut c, root, ch, val_ax, cat_ax, sized);
    default_text_size(&mut c, sized);
    c.source = chart_source(&c, formulas);
    Some(c)
}

/// The chart data as read, with the formulas that place it in the workbook; `None` when no
/// series reads its data from one.
fn chart_source(c: &Chart, formulas: Vec<[Option<String>; 4]>) -> Option<ChartSource> {
    if !formulas.iter().any(|[name, cat, val, _]| name.is_some() || cat.is_some() || val.is_some()) {
        return None;
    }
    let series = c
        .series
        .iter()
        .zip(formulas)
        .map(|(s, [name_ref, categories_ref, values_ref, sizes_ref])| SeriesSource {
            name: s.name.clone(),
            values: s.values.clone(),
            x_values: s.x_values.clone(),
            sizes: s.sizes.clone(),
            name_ref,
            categories_ref,
            values_ref,
            sizes_ref,
        })
        .collect();
    Some(ChartSource { xy: matches!(c.kind, ChartType::Scatter | ChartType::Bubble), categories: c.categories.clone(), series })
}

/// A group's value axis: its vertical one when it has two (scatter), else its one.
fn group_value_axis(val_map: &std::collections::HashMap<&str, bool>, g: &El) -> Option<String> {
    let ids: Vec<(&str, bool)> =
        g.children_named("axId").filter_map(|a| a.attr("val")).filter_map(|id| val_map.get(id).copied().map(|v| (id, v))).collect();
    ids.iter().find(|(_, vertical)| *vertical).or(ids.first()).map(|(id, _)| id.to_string())
}

/// The primary value axis is the one on the left (bottom for bar charts); the secondary one
/// sits on the right or top, or crosses the category axis at its maximum.
fn primary_value_axis(pa: &El, val_map: &std::collections::HashMap<&str, bool>) -> Option<String> {
    let secondary_placed = |a: &El| a.child_val("crosses") == Some("max") || matches!(a.child_val("axPos"), Some("r" | "t"));
    let val_axes_by_id: std::collections::HashMap<&str, &El> = pa.children_named("valAx").filter_map(|a| Some((a.child_val("axId")?, a))).collect();
    let used: Vec<String> = pa.elements().filter(|g| g.local().ends_with("Chart")).filter_map(|g| group_value_axis(val_map, g)).collect();
    used.iter().find(|id| val_axes_by_id.get(id.as_str()).is_some_and(|a| !secondary_placed(a))).or(used.first()).cloned()
}

/// The chart type of a plot group (`name` is its element name), or `None` for an unknown group.
fn group_chart_type(name: &str, g: &El) -> Option<ChartType> {
    let grouping = g.child_val("grouping").unwrap_or("clustered");
    Some(match name {
        "barChart" | "bar3DChart" => {
            let bar = g.child_val("barDir") == Some("bar");
            match (bar, grouping) {
                (false, "stacked") => ChartType::StackedColumn,
                (false, "percentStacked") => ChartType::PercentColumn,
                (false, _) => ChartType::Column,
                (true, "stacked") => ChartType::StackedBar,
                (true, "percentStacked") => ChartType::PercentBar,
                (true, _) => ChartType::Bar,
            }
        }
        "lineChart" | "line3DChart" => {
            let markers = flag(g, "marker") == Some(true)
                && g.children_named("ser").all(|s| s.path(&["marker", "symbol"]).and_then(|m| m.attr("val")) != Some("none"));
            match grouping {
                "stacked" => ChartType::StackedLine,
                "percentStacked" => ChartType::PercentLine,
                _ if markers => ChartType::LineMarkers,
                _ => ChartType::Line,
            }
        }
        "areaChart" | "area3DChart" => match grouping {
            "stacked" => ChartType::StackedArea,
            "percentStacked" => ChartType::PercentArea,
            _ => ChartType::Area,
        },
        "pieChart" | "pie3DChart" | "ofPieChart" => ChartType::Pie,
        "doughnutChart" => ChartType::Doughnut,
        "scatterChart" => ChartType::Scatter,
        "bubbleChart" => ChartType::Bubble,
        "radarChart" => match g.child_val("radarStyle") {
            Some("filled") => ChartType::FilledRadar,
            // "marker" is lines with markers, each series' automatic marker at every point unless
            // it says `c:symbol val="none"`.
            Some("marker") => ChartType::RadarMarkers,
            _ => ChartType::Radar,
        },
        "stockChart" => ChartType::Stock,
        "surfaceChart" | "surface3DChart" => ChartType::Surface,
        _ => return None,
    })
}

/// A `CT_Boolean` flag (ECMA-376 Part 1 §21.2.2): `None` when the child element is absent, else its
/// `val`, which defaults to true when missing (`<c:delete/>` means deleted) or unparsable.
fn flag(parent: &El, name: &str) -> Option<bool> {
    parent.child(name).map(|e| e.bool("val").unwrap_or(true))
}

/// The 3-D view of a `c:bar3DChart`, `c:area3DChart` or `c:pie3DChart` group: `c:view3D` (§21.2.2.228) and the group's
/// `c:gapDepth`, `c:shape` and grouping. PowerPoint draws a view without `c:rotX`/`c:rotY` at
/// 15 and 20 degrees.
fn read_view3d(v: Option<&El>, g: &El) -> View3d {
    let num = |e: Option<&El>, k: &str| e.and_then(|e| e.child_val(k)).and_then(|x| x.parse::<f64>().ok()).filter(|x| x.is_finite());
    let d = View3d::default();
    View3d {
        rot_x: num(v, "rotX").map_or(d.rot_x, |x| x.clamp(-90.0, 90.0)),
        rot_y: num(v, "rotY").map_or(d.rot_y, |x| x.clamp(0.0, 360.0)),
        perspective: num(v, "perspective").map_or(d.perspective, |x| x.clamp(0.0, 240.0)),
        right_angle_axes: v.and_then(|v| v.child("rAngAx")).is_some_and(|a| a.bool("val").unwrap_or(true)),
        depth_percent: num(v, "depthPercent").map_or(d.depth_percent, |x| x.clamp(20.0, 2000.0)),
        gap_depth: num(Some(g), "gapDepth").map_or(d.gap_depth, |x| x.clamp(0.0, 500.0)),
        bar_shape: g.child_val("shape").and_then(BarShape::from_xml).unwrap_or_default(),
        series_rows: g.child_val("grouping") == Some("standard"),
    }
}

/// A surface group's `c:wireframe` (§21.2.2.227: `val` defaults to true) and `c:bandFmts` (§21.2.2.14).
fn read_surface(g: &El) -> SurfaceStyle {
    let bands = g
        .child("bandFmts")
        .map(|b| {
            b.children_named("bandFmt")
                .take(1000)
                .filter_map(|f| {
                    let idx = f.child("idx").and_then(|i| i.u32("val"))?;
                    Some(BandFormat { idx, fill: simple_fill(f.child("spPr")), line: simple_line(f.child("spPr")) })
                })
                .collect()
        })
        .unwrap_or_default();
    SurfaceStyle { wireframe: g.child("wireframe").is_some_and(|w| w.bool("val").unwrap_or(true)), bands }
}

/// Chart-wide settings a plot group carries (vary colours, gap, overlap, hole, data labels).
/// Returns the group's own data-label setting.
fn read_group_settings(g: &El, c: &mut Chart) -> Option<bool> {
    // <c:varyColors/> without val takes the schema default (true). A missing element is not that
    // default: PowerPoint draws a bar, line, area, scatter, radar, bubble or surface group without one
    // in one colour per series; pie-family groups still vary by point.
    let pie_group = g.is("pieChart") || g.is("pie3DChart") || g.is("doughnutChart") || g.is("ofPieChart");
    c.vary_colors = match g.child("varyColors") {
        Some(v) => v.attr("val").is_none_or(|v| v == "1" || v == "true"),
        None => pie_group,
    };
    // A bar group without c:gapWidth / c:overlap takes the schema's defaults (150 %, 0 %),
    // not the 219 % / -27 % PowerPoint writes into its new charts.
    let bar_group = g.is("barChart") || g.is("bar3DChart");
    if let Some(v) = g.child_val("gapWidth").and_then(|v| v.parse::<f64>().ok()) {
        c.gap_width = (v / 100.0).clamp(0.0, 5.0);
    } else if bar_group {
        c.gap_width = 1.5;
    }
    if let Some(v) = g.child_val("overlap").and_then(|v| v.parse::<f64>().ok()) {
        c.overlap = (v / 100.0).clamp(-1.0, 1.0);
    } else if bar_group {
        c.overlap = 0.0;
    }
    if let Some(v) = g.child_val("holeSize").and_then(|v| v.parse::<f64>().ok()) {
        c.hole_size = (v / 100.0).clamp(0.0, 0.9);
    }
    if g.is("bubbleChart") {
        c.bubble_scale = g
            .child_val("bubbleScale")
            .and_then(|v| v.trim_end_matches('%').parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 300.0));
        c.bubble_size_width = g.child_val("sizeRepresents") == Some("w");
        c.show_neg_bubbles = g.child("showNegBubbles").is_some_and(|e| e.bool("val").unwrap_or(true));
    }
    // `<c:showVal/>` without a val attribute means true, as in the schema's default.
    // The setting belongs to this plot group: a group that asks for no labels keeps them
    // off, even when another group of a combo chart asks for them (#868).
    // Labels are shown when any part is (value, category, series name or percentage).
    let parts = g.child("dLbls").and_then(read_label_parts);
    let group_labels = parts.as_ref().map(LabelParts::any);
    if group_labels == Some(true) {
        c.data_labels = true;
        if c.label_parts.is_none() {
            c.label_parts = parts.and_then(stored_parts);
        }
    }
    group_labels
}

/// Longest `c:separator` kept, in characters.
const MAX_SEPARATOR: usize = 64;

/// Per-point label overrides kept for one series; more are ignored.
const MAX_POINT_LABELS: usize = 4096;
/// Bounds a point label's own text: pieces and characters.
const MAX_LABEL_PIECES: usize = 64;
const MAX_LABEL_CHARS: usize = 1024;

/// A point label's `c:tx/c:rich` body as pieces: runs and line breaks as text, `a:fld` as fields,
/// `"\n"` between paragraphs. Empty when no piece has any text.
fn label_rich_text(rich: &El) -> Vec<LabelPiece> {
    let mut out = Vec::new();
    let mut chars = 0usize;
    let mut push = |out: &mut Vec<LabelPiece>, piece: LabelPiece| {
        let n = match &piece {
            LabelPiece::Text(t) if t.is_empty() => return,
            LabelPiece::Text(t) => t.chars().count(),
            LabelPiece::Field { cached, .. } => cached.chars().count(),
        };
        if out.len() < MAX_LABEL_PIECES && chars + n <= MAX_LABEL_CHARS {
            chars += n;
            out.push(piece);
        }
    };
    for (pi, para) in rich.children_named("p").enumerate() {
        if pi > 0 {
            push(&mut out, LabelPiece::Text("\n".into()));
        }
        for e in para.elements() {
            match e.local() {
                "r" => push(&mut out, LabelPiece::Text(e.child("t").map(El::text).unwrap_or_default())),
                "br" => push(&mut out, LabelPiece::Text("\n".into())),
                "fld" => push(
                    &mut out,
                    LabelPiece::Field {
                        kind: e.attr("type").unwrap_or_default().to_string(),
                        cached: e.child("t").map(El::text).unwrap_or_default(),
                    },
                ),
                _ => {}
            }
        }
    }
    let has_text = out.iter().any(|p| match p {
        LabelPiece::Text(t) => !t.trim_matches('\n').is_empty(),
        LabelPiece::Field { .. } => true,
    });
    if has_text { out } else { Vec::new() }
}

/// `ST_DLblPos` (ECMA-376 Part 1 §21.2.3.11); None for a value outside it.
fn label_pos(v: &str) -> Option<LabelPos> {
    Some(match v {
        "bestFit" => LabelPos::BestFit,
        "b" => LabelPos::Bottom,
        "ctr" => LabelPos::Center,
        "inBase" => LabelPos::InBase,
        "inEnd" => LabelPos::InEnd,
        "l" => LabelPos::Left,
        "outEnd" => LabelPos::OutEnd,
        "r" => LabelPos::Right,
        "t" => LabelPos::Top,
        _ => return None,
    })
}

/// The parts a `c:dLbls` shows (ECMA-376 Part 1 §21.2.2: `c:showSerName`, `c:showCatName`,
/// `c:showVal`, `c:showPercent`, `c:separator`); `None` when it names none of the four flags.
/// A bare flag means true; a missing one false.
fn read_label_parts(d: &El) -> Option<LabelParts> {
    let flag = |k: &str| d.child(k).map(|v| v.bool("val").unwrap_or(true));
    let flags = [flag("showSerName"), flag("showCatName"), flag("showVal"), flag("showPercent")];
    if flags.iter().all(Option::is_none) {
        return None;
    }
    let [series_name, category, value, percent] = flags.map(|f| f.unwrap_or(false));
    let separator = d.child("separator").map(|e| e.text().chars().take(MAX_SEPARATOR).collect());
    Some(LabelParts { series_name, category, value, percent, separator })
}

/// Parts worth keeping in the model: anything but the plain value, which is the default.
fn stored_parts(p: LabelParts) -> Option<LabelParts> {
    (p != LabelParts { value: true, ..Default::default() }).then_some(p)
}

/// Data labels' number format: the series' labels', the group's, else the source data's; and
/// whether it is the labels' own (not linked to the source).
fn label_number_format(s: &El, g: &El) -> (Option<String>, bool) {
    let label_fmt = |d: Option<&El>| {
        d.and_then(|d| d.child("numFmt"))
            .filter(|n| n.attr("sourceLinked") != Some("1"))
            .and_then(|n| n.attr("formatCode"))
            .filter(|f| !f.is_empty())
            .map(str::to_string)
    };
    if let Some(f) = label_fmt(s.child("dLbls")).or_else(|| label_fmt(g.child("dLbls"))) {
        return (Some(f), true);
    }
    let source = s.child("val").or_else(|| s.child("yVal")).and_then(|v| v.find("numCache")).and_then(|c| c.child("formatCode")).map(|f| f.text());
    (source.filter(|f| !f.is_empty()), false)
}

/// The value cache's points' own number formats (`c:pt/@formatCode`, ECMA-376 Part 1
/// §21.2.2.150), by point index, for the first `n` points.
fn point_formats(s: &El, n: usize) -> Vec<(usize, String)> {
    let Some(cache) = s.child("val").or_else(|| s.child("yVal")).and_then(|v| v.find("numCache")) else {
        return vec![];
    };
    cache
        .children_named("pt")
        .take(MAX_CACHE_POINTS)
        .filter_map(|pt| {
            let i = pt.u32("idx")? as usize;
            let code = pt.attr("formatCode").filter(|f| !f.trim().is_empty())?;
            (i < n).then(|| (i, code.to_string()))
        })
        .collect()
}

/// Error bars on the values: a scatter chart's y bars, any other chart's only ones.
fn read_error_bars(s: &El, kind: ChartType, budget: &mut usize) -> Option<ErrorBars> {
    let e = s
        .children_named("errBars")
        .find(|e| e.child_val("errDir").is_none_or(|d| d == "y" || !matches!(kind, ChartType::Scatter | ChartType::Bubble)))?;
    let d = ErrorBars::default();
    Some(ErrorBars {
        bar_type: e.child_val("errBarType").unwrap_or("both").to_string(),
        val_type: e.child_val("errValType").unwrap_or("fixedVal").to_string(),
        value: e.child_val("val").and_then(|v| v.parse().ok()).filter(|v: &f64| v.is_finite()).unwrap_or(d.value),
        plus: e.child("plus").map(|p| numbers(p, budget)).unwrap_or_default(),
        minus: e.child("minus").map(|p| numbers(p, budget)).unwrap_or_default(),
        end_cap: flag(e, "noEndCap") != Some(true),
    })
}

/// ECMA-376 slice displacement, bounded before it reaches layout.
fn read_explosion(el: &El) -> Option<u32> {
    el.child_val("explosion").and_then(|v| v.parse::<i64>().ok()).map(|v| v.clamp(0, 400) as u32)
}

/// Marker properties share the series and per-point representation.
fn read_marker(m: &El) -> PointMarker {
    PointMarker {
        symbol: m.child_val("symbol").map(String::from),
        size: m.child_val("size").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).map(|v| v.clamp(2.0, 72.0)),
        fill: simple_fill(m.child("spPr")),
        line: simple_line(m.child("spPr")),
    }
}

/// One `c:ser` of group `g`. `group` is (chart type, on the secondary axis, the group's data-label
/// setting); the first series with categories sets `categories`.
fn read_series(s: &El, g: &El, group: (ChartType, bool, Option<bool>), categories: &mut Vec<String>, budget: &mut usize) -> Series {
    let (kind, secondary, group_labels) = group;
    let mut ser = Series {
        name: s.child("tx").map(|t| strings(t, budget)).and_then(|v| v.into_iter().next()).unwrap_or_default(),
        fill: simple_fill(s.child("spPr")),
        line: simple_line(s.child("spPr")),
        explosion: if matches!(kind, ChartType::Pie | ChartType::Doughnut) { read_explosion(s) } else { None },
        smooth: flag(s, "smooth").unwrap_or(false),
        marker: s
            .path(&["marker", "symbol"])
            .and_then(|m| m.attr("val"))
            .filter(|m| matches!(kind, ChartType::Scatter | ChartType::Radar | ChartType::RadarMarkers | ChartType::FilledRadar) || *m != "none")
            .map(String::from),
        marker_size: s
            .path(&["marker", "size"])
            .and_then(|m| m.attr("val"))
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(2.0, 72.0)),
        marker_fill: simple_fill(s.path(&["marker", "spPr"])),
        marker_line: simple_line(s.path(&["marker", "spPr"])),
        kind: Some(kind),
        secondary_axis: secondary,
        ..Default::default()
    };
    // Marker-only scatter styles supply a no-line default; an explicit series line wins.
    if kind == ChartType::Scatter && ser.line.is_none() && matches!(g.child_val("scatterStyle"), Some("marker" | "none")) {
        ser.line = Some(deckcraft_model::Line { fill: Some(Fill::None), ..Default::default() });
    }
    // `<c:dLbls><c:delete val="1"/>` hides every label of the series, whatever the group says.
    if s.path(&["dLbls", "delete"]).map(|v| v.bool("val").unwrap_or(true)) == Some(true) {
        ser.data_labels = Some(false);
    // `<c:showVal/>` without a val attribute means true, as in the schema's default.
    // The series' own `c:dLbls` replaces the group's.
    } else if let Some(p) = s.child("dLbls").and_then(read_label_parts) {
        ser.data_labels = Some(p.any());
        ser.label_parts = stored_parts(p);
    } else if let Some(false) = group_labels {
        // The group asks for no labels and the series does not say otherwise.
        ser.data_labels = Some(false);
    } else if let Some(p) = g.child("dLbls").and_then(read_label_parts) {
        // The group's parts, kept on the series so another group of a combo chart can't change them.
        ser.label_parts = stored_parts(p);
    }
    // The series' own label text properties, else the group's (ECMA-376 Part 1 §21.2.2.216).
    if let Some(tx) = s.child("dLbls").and_then(|d| d.child("txPr")).or_else(|| g.child("dLbls").and_then(|d| d.child("txPr"))) {
        ser.label_text = axis_label_text(Some(tx));
    }
    if let Some(d) = s.child("dLbls") {
        ser.label_pos = d.child_val("dLblPos").and_then(label_pos);
        for l in d.children_named("dLbl").take(MAX_POINT_LABELS) {
            let Some(i) = l.child("idx").and_then(|i| i.u32("val")) else { continue };
            let deleted = l.child("delete").map(|v| v.bool("val").unwrap_or(true)) == Some(true);
            let pos = l.child_val("dLblPos").and_then(label_pos);
            let text = l.path(&["tx", "rich"]).map(label_rich_text).unwrap_or_default();
            let offset = l.child("layout").and_then(|v| v.child("manualLayout")).and_then(label_offset);
            ser.point_labels.push((i as usize, PointLabel { pos, deleted, offset, text }));
        }
    }
    for t in s.children_named("trendline").take(16) {
        if let Some(t) = trendline(t) {
            ser.trendlines.push(t);
        }
    }
    (ser.number_format, ser.label_format_explicit) = label_number_format(s, g);
    for dp in s.children_named("dPt") {
        if let (Some(i), Some(m)) = (dp.child("idx").and_then(|i| i.u32("val")), dp.child("marker")) {
            ser.point_markers.push((i as usize, read_marker(m)));
        }
        if matches!(kind, ChartType::Pie | ChartType::Doughnut)
            && let (Some(i), Some(e)) = (dp.child("idx").and_then(|i| i.u32("val")), read_explosion(dp))
        {
            ser.point_explosion.push((i as usize, e));
        }
        if let (Some(i), Some(f)) = (dp.child("idx").and_then(|i| i.u32("val")), simple_fill(dp.child("spPr"))) {
            ser.point_fills.push((i as usize, f));
        }
    }
    let xy = matches!(kind, ChartType::Scatter | ChartType::Bubble);
    let x_cells = s.child("xVal").filter(|_| xy || s.child("cat").is_none()).map(|x| strings(x, budget));
    let mut sequential_x = xy && x_cells.as_ref().is_none_or(Vec::is_empty);
    if xy && let Some(cells) = &x_cells {
        ser.x_values = cells.iter().map(|v| v.trim().parse::<f64>().ok().filter(|x| x.is_finite())).collect();
        sequential_x |= cells.iter().zip(&ser.x_values).any(|(cell, x)| !cell.trim().is_empty() && x.is_none());
    }
    let cats = s.child("cat").map(|cat| strings(cat, budget)).or(x_cells);
    if categories.is_empty()
        && let Some(cats) = cats
    {
        *categories = cats;
    }
    if let Some(v) = s.child("val").or_else(|| s.child("yVal")) {
        ser.values = numbers(v, budget);
    }
    ser.point_formats = point_formats(s, ser.values.len());
    if sequential_x {
        // Text X cells use point positions on a value axis, never category labels. Both counts
        // already passed the cache limits; prefer the Y count so every plotted point has an X.
        let n = if ser.values.is_empty() { ser.x_values.len() } else { ser.values.len() };
        ser.x_values = (1..=n).map(|i| Some(i as f64)).collect();
    }
    ser.error_bars = read_error_bars(s, kind, budget);
    if let Some(b) = s.child("bubbleSize") {
        ser.sizes = numbers(b, budget);
    }
    ser
}

/// Axis scaling, titles, number formats and visibility. Returns the primary value axis and the
/// category axis.
fn read_axes<'a>(c: &mut Chart, pa: &'a El, primary_val: &Option<String>) -> (Option<&'a El>, Option<&'a El>) {
    let vertical = |a: &&El| matches!(a.child_val("axPos"), Some("l" | "r"));
    let by_id = |id: &Option<String>| pa.children_named("valAx").find(|a| id.is_some() && a.child_val("axId") == id.as_deref());
    let val_ax = by_id(primary_val).or_else(|| pa.children_named("valAx").find(vertical)).or_else(|| pa.children_named("valAx").last());
    let num = |a: &El, k: &str| a.child_val(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite());
    // An axis' number format: its own unless linked to the source (`sourceLinked="1"`, or no
    // c:numFmt at all), in which case the data's format of the first series plotted on it.
    let source_format = |ax: &El| {
        let id = ax.child_val("axId");
        pa.elements()
            .filter(|g| g.children_named("axId").any(|a| a.attr("val") == id))
            .flat_map(|g| g.children_named("ser"))
            .find_map(|s| {
                s.child("val").or_else(|| s.child("yVal")).and_then(|v| v.find("numCache")).and_then(|c| c.child("formatCode")).map(|f| f.text())
            })
            .filter(|f| !f.is_empty() && f != "General")
    };
    let format_code = |a: &El| match a.child("numFmt") {
        Some(n) if n.attr("sourceLinked") != Some("1") => n.attr("formatCode").map(str::to_string),
        n => source_format(a).or_else(|| n.and_then(|n| n.attr("formatCode")).map(str::to_string)),
    };
    // `c:tickLblPos val="none"` hides the labels just as `c:delete` does.
    let deleted = |a: &El| flag(a, "delete") == Some(true) || a.child_val("tickLblPos") == Some("none");
    // A gridline whose `c:spPr/a:ln` has `a:noFill` is not drawn, though the element is there.
    let grid =
        |a: &El, k: &str| a.child(k).is_some_and(|g| !g.child("spPr").and_then(|p| p.child("ln")).is_some_and(|l| l.child("noFill").is_some()));
    let reversed = |a: &El| a.child("scaling").and_then(|s| s.child_val("orientation")) == Some("maxMin");
    // An element without `val` takes the attribute's schema default, `cross`. A missing element
    // draws as PowerPoint does: major ticks outside, no minor ticks.
    let tick_marks = |a: &El| {
        let kind = |k: &str, absent: TickMark| match a.child(k) {
            Some(e) => e.attr("val").and_then(TickMark::from_ooxml).unwrap_or_default(),
            None => absent,
        };
        AxisTicks { major: kind("majorTickMark", TickMark::Out), minor: kind("minorTickMark", TickMark::None) }
    };
    let crossing = |a: &El| AxisCrossing::from_xml(a.child_val("crosses"), a.child_val("crossesAt").and_then(|v| v.parse().ok()));
    if c.kind == ChartType::Combo && c.series.iter().any(|s| s.secondary_axis) {
        let primary_id = val_ax.and_then(|a| a.child_val("axId"));
        // The other vertical value axis is the secondary one.
        if let Some(a) = pa.children_named("valAx").find(|a| a.child_val("axId") != primary_id && vertical(a)) {
            let sc = a.child("scaling");
            c.y2_min = sc.and_then(|s| num(s, "min"));
            c.y2_max = sc.and_then(|s| num(s, "max"));
            c.y2_major = num(a, "majorUnit");
            c.y2_format = format_code(a);
            c.y2_hidden = deleted(a);
            c.y2_reversed = reversed(a);
        }
    }
    // A scatter group on the secondary axes has its own horizontal value axis (on top, say).
    if c.kind == ChartType::Combo && c.series.iter().any(|s| s.secondary_axis && matches!(s.kind, Some(ChartType::Scatter | ChartType::Bubble))) {
        let primary_id = val_ax.and_then(|a| a.child_val("axId"));
        let ids = |g: &'a El| g.children_named("axId").filter_map(|a| a.attr("val"));
        let x2 = pa
            .elements()
            .filter(|g| matches!(g.local(), "scatterChart" | "bubbleChart"))
            .filter(|g| ids(g).all(|id| Some(id) != primary_id))
            .flat_map(ids)
            .find_map(|id| pa.children_named("valAx").find(|a| a.child_val("axId") == Some(id) && !vertical(a)));
        c.x2_axis = x2.map(|a| {
            let sc = a.child("scaling");
            SecondaryXAxis {
                min: sc.and_then(|s| num(s, "min")),
                max: sc.and_then(|s| num(s, "max")),
                major: num(a, "majorUnit").filter(|v| *v > 0.0),
                hidden: deleted(a),
                top: a.child_val("axPos") == Some("t"),
            }
        });
    }
    c.series_axis_hidden = pa.child("serAx").is_some_and(deleted);
    let cat_ax = pa.child("catAx").or_else(|| pa.child("dateAx")).or_else(|| pa.children_named("valAx").find(|a| !vertical(a)));
    if let Some(v) = val_ax {
        c.gridlines = grid(v, "majorGridlines");
        c.minor_gridlines = grid(v, "minorGridlines");
        c.gridline_line = v.child("majorGridlines").and_then(|g| simple_line(g.child("spPr")));
        c.minor_gridline_line = v.child("minorGridlines").and_then(|g| simple_line(g.child("spPr")));
        c.val_axis_line = simple_line(v.child("spPr"));
        c.val_ticks = Some(tick_marks(v));
        c.cat_ticks_mid = v.child_val("crossBetween") == Some("midCat");
        let sc = v.child("scaling");
        c.y_min = sc.and_then(|s| s.child_val("min")).and_then(|v| v.parse().ok()).filter(|v: &f64| v.is_finite());
        c.y_max = sc.and_then(|s| s.child_val("max")).and_then(|v| v.parse().ok()).filter(|v: &f64| v.is_finite());
        c.axis_titles.1 = v.child("title").map(|t| rich_text(t).unwrap_or_else(|| "Axis Title".into()));
        c.y_major = num(v, "majorUnit");
        c.y_log_base = sc.and_then(|s| s.child_val("logBase")).and_then(|v| v.parse().ok()).filter(|b: &f64| b.is_finite() && *b >= 2.0);
        c.y_format = format_code(v);
        c.y_hidden = deleted(v);
        c.y_reversed = reversed(v);
        c.val_crosses = crossing(v);
    }
    if let Some(a) = cat_ax {
        // Scatter and bubble charts plot X on a value axis (§21.2.2.226), which can be deleted too.
        let xy = pa.child("scatterChart").is_some() || pa.child("bubbleChart").is_some();
        c.x_hidden = (xy || a.is("catAx") || a.is("dateAx")) && deleted(a);
        c.cat_reversed = reversed(a);
        c.cat_crosses = crossing(a);
        c.axis_titles.0 = a.child("title").map(|t| rich_text(t).unwrap_or_else(|| "Axis Title".into()));
        c.cat_axis_line = simple_line(a.child("spPr"));
        c.cat_gridlines = grid(a, "majorGridlines");
        c.cat_minor_gridlines = grid(a, "minorGridlines");
        c.cat_gridline_line = a.child("majorGridlines").and_then(|g| simple_line(g.child("spPr")));
        c.cat_minor_gridline_line = a.child("minorGridlines").and_then(|g| simple_line(g.child("spPr")));
        // A category chart whose value axis crosses at the category centres (`midCat`).
        c.cat_cross_mid = (a.is("catAx") || a.is("dateAx")) && val_ax.and_then(|v| v.child_val("crossBetween")) == Some("midCat");
        c.cat_ticks = Some(tick_marks(a));
        c.no_multi_level_labels = flag(a, "noMultiLvlLbl") == Some(true);
        if a.is("catAx") || a.is("dateAx") {
            c.cat_label_offset = a.child_val("lblOffset").and_then(|v| v.trim().parse::<u32>().ok()).map(|v| v.min(1000));
        }
        if a.is("catAx") {
            // ST_Skip (§21.2.2.208/209): the interval, 1..=31999; 0 or garbage means automatic.
            let skip = |k: &str| a.child_val(k).and_then(|v| v.trim().parse::<u32>().ok()).filter(|v| *v > 0).map(|v| v.min(31999));
            c.cat_label_skip = skip("tickLblSkip");
            c.cat_mark_skip = skip("tickMarkSkip");
        }
        if a.is("dateAx") {
            let unit = |k: &str| a.child_val(k).and_then(|v| TimeUnit::from_ooxml(v.trim()));
            let step = |k: &str| num(a, k).filter(|v| *v > 0.0);
            c.cat_date_axis = Some(DateAxis {
                base_time_unit: unit("baseTimeUnit"),
                major_unit: step("majorUnit"),
                major_time_unit: unit("majorTimeUnit"),
                minor_unit: step("minorUnit"),
                minor_time_unit: unit("minorTimeUnit"),
                auto: flag(a, "auto"),
                lbl_offset: a.child_val("lblOffset").and_then(|v| v.trim().parse().ok()),
            });
        }
    }
    c.category_format = category_format(pa, cat_ax);
    (val_ax, cat_ax)
}

/// The categories' number format: the category axis' own (`sourceLinked="0"`), else the first
/// series' category cache's `c:formatCode`, else the axis' code.
fn category_format(pa: &El, cat_ax: Option<&El>) -> Option<String> {
    let ax = cat_ax.and_then(|a| a.child("numFmt"));
    if let Some(f) = ax.filter(|n| n.attr("sourceLinked") == Some("0")).and_then(|n| n.attr("formatCode")) {
        return Some(f.to_string());
    }
    pa.elements()
        .filter(|g| g.local().ends_with("Chart"))
        .flat_map(|g| g.children_named("ser"))
        .find_map(|s| s.child("cat"))
        .and_then(|cat| cat.find("numCache").or_else(|| cat.find("numLit")))
        .and_then(|c| c.child("formatCode"))
        .map(|f| f.text())
        .filter(|f| !f.is_empty())
        .or_else(|| ax.and_then(|n| n.attr("formatCode")).map(str::to_string))
}

/// Text sizes and colours as the file sets them.
fn read_text_styles(c: &mut Chart, root: &El, ch: &El, val_ax: Option<&El>, cat_ax: Option<&El>, sized: bool) {
    // Text sizes as the file sets them (PowerPoint draws chart text at these sizes, not scaled to
    // the chart): the axes' and legend's, else the whole chart's; the title's own.
    let chart_size = text_size(root.child("txPr"));
    // An axis's c:txPr is its own (§21.2.2.216); one without a size takes the chart space's
    // (§21.2.2.29), never another axis's.
    c.cat_label_text = axis_label_text(cat_ax.and_then(|a| a.child("txPr")));
    c.cat_label_text.size = c.cat_label_text.size.or(chart_size);
    c.val_label_text = axis_label_text(val_ax.and_then(|a| a.child("txPr")));
    c.val_label_text.size = c.val_label_text.size.or(chart_size);
    c.text_size = [val_ax, cat_ax, ch.child("legend")].into_iter().flatten().find_map(|e| text_size(e.child("txPr"))).or(chart_size);
    // An axis with neither its own size nor the chart space's is drawn at the chart style's label
    // size, else at PowerPoint's 10 pt default: never at another axis's, the legend's or the
    // title's size (measured). It stays unset when the chart's text size already gives that, and
    // in a part with no size at all (`default_text_size` covers it).
    if sized {
        let fallback = c.style_text_sizes.labels().unwrap_or(DEFAULT_CHART_TEXT_SIZE);
        if c.text_size != Some(fallback) {
            for axis in [&mut c.cat_label_text, &mut c.val_label_text] {
                axis.size = axis.size.or(Some(fallback));
            }
        }
    }
    // Text colour likewise: the axes' and legend's, else the whole chart's.
    c.text_color = [val_ax, cat_ax, ch.child("legend"), Some(root)].into_iter().flatten().find_map(|e| text_color(e.child("txPr")));
    c.title_size = ch.child("title").and_then(|t| text_size(t.child("tx").and_then(|x| x.child("rich"))).or_else(|| text_size(t.child("txPr"))));
    c.chart_text_size = chart_size;
    c.title_bold = title_bold(ch.child("title"));
    c.title_italic = title_italic(ch.child("title"));
    c.title_color = title_color(ch.child("title"));
    // The legend's own size (§21.2.2.93), kept apart from `text_size`, which the axes use.
    c.legend_text_size = ch.child("legend").and_then(|l| text_size(l.child("txPr")));
}

/// Whether a chart title is bold as the file says: its rich text's first run, else its paragraph
/// defaults, else its own `c:txPr`. `None`: the file says nothing.
pub(super) fn title_bold(t: Option<&El>) -> Option<bool> {
    title_flag(t, "b")
}

/// Whether a chart title is italic, read as [`title_bold`] reads its weight. `None`: the file says
/// nothing.
pub(super) fn title_italic(t: Option<&El>) -> Option<bool> {
    title_flag(t, "i")
}

/// A run property flag (`b`, `i`) of a chart title: its rich text's first run, else its paragraph
/// defaults, else its own `c:txPr`.
fn title_flag(t: Option<&El>, name: &str) -> Option<bool> {
    fn first<'a>(e: &'a El, tag: &str, depth: usize) -> Option<&'a El> {
        if depth > 8 {
            return None;
        }
        e.elements().find_map(|c| if c.is(tag) { Some(c) } else { first(c, tag, depth + 1) })
    }
    let flag = |e: Option<&El>| match e?.attr(name)? {
        "1" | "true" => Some(true),
        "0" | "false" => Some(false),
        _ => None,
    };
    let t = t?;
    let rich = t.child("tx").and_then(|x| x.child("rich"));
    let tx_pr = t.child("txPr");
    flag(rich.and_then(|r| first(r, "rPr", 0)))
        .or_else(|| flag(rich.and_then(|r| first(r, "defRPr", 0))))
        .or_else(|| flag(tx_pr.and_then(|r| first(r, "defRPr", 0))))
}

/// A chart title's own text colour (§21.2.2.210): its rich text's first run (`a:rPr`), else that
/// run's paragraph defaults (`a:pPr/a:defRPr`; the first paragraph's when there is no run), else
/// the title's own `c:txPr` (an automatic title has no `c:tx`). `None`: the title sets none.
pub(super) fn title_color(t: Option<&El>) -> Option<deckcraft_model::ColorRef> {
    let solid = |e: Option<&El>| match simple_fill(Some(e?)) {
        Some(Fill::Solid { color }) => Some(color),
        _ => None,
    };
    let t = t?;
    let rich = t.child("tx").and_then(|x| x.child("rich"));
    let paras = || rich.into_iter().flat_map(|r| r.elements().filter(|p| p.is("p")));
    let run = paras().find_map(|p| p.elements().find(|e| e.is("r")).map(|r| (p, r)));
    let para = run.map(|(p, _)| p).or_else(|| paras().next());
    solid(run.and_then(|(_, r)| r.child("rPr")))
        .or_else(|| solid(para.and_then(|p| p.child("pPr")).and_then(|p| p.child("defRPr"))))
        .or_else(|| text_color(t.child("txPr")))
}

fn axis_label_text(tx: Option<&El>) -> deckcraft_model::chart::AxisLabelText {
    let props = tx.and_then(|t| t.find("defRPr"));
    let flag = |name| {
        props.and_then(|p| p.attr(name)).and_then(|v| match v {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        })
    };
    deckcraft_model::chart::AxisLabelText {
        rotation: tx
            .and_then(|t| t.child("bodyPr"))
            .and_then(|b| b.attr("rot"))
            .and_then(|v| v.parse::<f64>().ok())
            // PowerPoint's automatic angle marker has the same meaning as an absent rotation.
            .filter(|v| v.is_finite() && *v != -60_000_000.0)
            .map(|v| (v / 60_000.0).clamp(-90.0, 90.0)),
        bold: flag("b"),
        italic: flag("i"),
        typeface: props.and_then(|p| p.child("latin")).and_then(|l| l.attr("typeface")).map(str::to_owned),
        size: text_size(tx),
        color: text_color(tx),
    }
}

fn trend_num(e: &El, k: &str) -> Option<f64> {
    e.child_val(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && v.abs() <= 1.0e12)
}

fn trend_name(s: &str) -> Option<String> {
    let cleaned: String =
        s.chars().filter(|c| matches!(c, '\t' | '\n' | '\r') || (*c >= ' ' && *c != '\u{FFFE}' && *c != '\u{FFFF}')).take(255).collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() { None } else { Some(cleaned.to_string()) }
}

/// One `c:trendline`. Unknown types are skipped.
fn trendline(e: &El) -> Option<Trendline> {
    let kind = TrendlineType::from_xml(e.child_val("trendlineType")?)?;
    Some(Trendline {
        kind,
        name: e.child("name").map(|n| n.text()).as_deref().and_then(trend_name),
        order: if kind == TrendlineType::Poly { e.child("order").and_then(|o| o.u32("val")).map(|v| v.clamp(2, 6)) } else { None },
        period: if kind == TrendlineType::MovingAvg { e.child("period").and_then(|o| o.u32("val")).map(|v| v.clamp(2, 255)) } else { None },
        forward: trend_num(e, "forward"),
        backward: trend_num(e, "backward"),
        intercept: trend_num(e, "intercept"),
        disp_eq: flag(e, "dispEq").unwrap_or(false),
        disp_r_sqr: flag(e, "dispRSqr").unwrap_or(false),
    })
}

/// The colour of the first `a:defRPr` or `a:rPr` with a solid fill under `e`.
fn text_color(e: Option<&El>) -> Option<deckcraft_model::ColorRef> {
    fn rec(e: &El, depth: usize) -> Option<deckcraft_model::ColorRef> {
        if depth > 8 {
            return None;
        }
        for c in e.elements() {
            if (c.is("defRPr") || c.is("rPr"))
                && let Some(Fill::Solid { color }) = simple_fill(Some(c))
            {
                return Some(color);
            }
            if let Some(v) = rec(c, depth + 1) {
                return Some(v);
            }
        }
        None
    }
    rec(e?, 0)
}

/// The `a:blipFill` of a chart or plot area's `c:spPr`, if that is its fill.
pub(crate) fn area_blip(sp: Option<&El>) -> Option<&El> {
    sp?.elements().find(|e| matches!(e.local(), "noFill" | "solidFill" | "gradFill" | "blipFill" | "pattFill")).filter(|e| e.is("blipFill"))
}

/// Picture and texture fills of the chart area and the plot area (`a:blipFill` in their
/// `c:spPr`), with the image resolved through the chart part's own relationships and registered
/// as media, as for shapes.
pub(crate) fn area_pictures(imp: &mut super::Imp, chart_part: &str, bytes: &[u8], c: &mut Chart) {
    if !bytes.windows(8).any(|w| w == b"blipFill") {
        return;
    }
    let Ok(doc) = crate::xml::parse(bytes) else { return };
    let part = super::Part::new(imp.pkg, chart_part, &doc);
    let mut root = doc.root;
    super::resolve_mc(&mut root, 0);
    if let Some(b) = area_blip(root.child("spPr"))
        && let Some(f @ Fill::Picture(_)) = super::dml::fill_el(imp, &part, b)
    {
        c.chart_fill = Some(f);
    }
    if let Some(b) = area_blip(root.path(&["chart", "plotArea", "spPr"]))
        && let Some(f @ Fill::Picture(_)) = super::dml::fill_el(imp, &part, b)
    {
        c.plot_fill = Some(f);
    }
}

const MAX_KEPT_PARTS: usize = 256;
const MAX_KEPT_DEPTH: usize = 8;
pub const MAX_KEPT_TOTAL_BYTES: usize = 32 * 1024 * 1024;

/// Relationships and parts a chart points at, so a later save can write them back.
pub(crate) fn capture_kept(imp: &mut super::Imp, chart_part: &str) -> deckcraft_model::chart::ChartKept {
    use deckcraft_model::chart::{ChartKept, ChartRel};

    let key = crate::opc::norm(chart_part);
    if let Some(cached) = imp.kept_charts.get(&key) {
        // Every frame that shows this chart gets its own copy, so each copy is charged like the first.
        let bytes: usize = cached.parts.iter().map(part_bytes).sum::<usize>() + cached.rels.iter().map(rel_bytes).sum::<usize>();
        if imp.kept_sidecar_bytes.saturating_add(bytes) > MAX_KEPT_TOTAL_BYTES {
            log::warn!("pptx: chart sidecar retained byte budget exceeded for {chart_part}");
            return ChartKept::default();
        }
        imp.kept_sidecar_bytes += bytes;
        return cached.clone();
    }

    let charged_before = imp.kept_sidecar_bytes;
    if imp.rejected_kept.get(&key) == Some(&charged_before) {
        return ChartKept::default();
    }
    let mut kept = ChartKept::default();
    // The chart document itself is rewritten; don't store a second copy of it.
    let mut seen = std::collections::HashMap::from([(key.clone(), true)]);
    for r in imp.pkg.rels(chart_part).items {
        if r.ty == crate::opc::THEME_OVERRIDE_REL {
            continue;
        }
        if !safe_rel(&r.id, &r.ty, &r.target_raw) {
            log::warn!("pptx: skipping chart relationship {}", r.id);
            continue;
        }
        if r.external {
            kept.rels.push(ChartRel { id: r.id, rel_type: r.ty, target: r.target_raw, part: String::new(), external: true });
            continue;
        }
        if copy_part(imp.pkg, &r.target, &mut kept.parts, &mut seen, &mut imp.kept_sidecar_bytes, 0) {
            kept.rels.push(ChartRel { id: r.id, rel_type: r.ty, target: r.target_raw, part: r.target, external: false });
        }
    }
    // The first capture's relationship strings and the parts' names and content types are retained
    // too (the part bytes were charged as copied).
    let rel_total: usize =
        kept.rels.iter().map(rel_bytes).sum::<usize>() + kept.parts.iter().map(|p| p.name.len() + p.content_type.len()).sum::<usize>();
    if imp.kept_sidecar_bytes.saturating_add(rel_total) > MAX_KEPT_TOTAL_BYTES {
        log::warn!("pptx: chart sidecar retained byte budget exceeded for {chart_part}");
        // The dropped parts must not stay charged against later charts.
        imp.kept_sidecar_bytes = charged_before;
        imp.rejected_kept.insert(key, charged_before);
        return ChartKept::default();
    }
    imp.kept_sidecar_bytes += rel_total;
    imp.kept_chart_keys.push(key.clone());
    imp.kept_charts.insert(key, kept.clone());
    kept
}

pub(crate) fn safe_rel(id: &str, ty: &str, target: &str) -> bool {
    [id, ty, target].iter().all(|s| !s.is_empty() && s.len() <= 4096 && !s.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '\'')))
}

/// `true` when `part` is stored (now or from an earlier relationship).
fn copy_part(
    pkg: &crate::opc::Package,
    part: &str,
    out: &mut Vec<deckcraft_model::chart::ChartPart>,
    seen: &mut std::collections::HashMap<String, bool>,
    retained_bytes: &mut usize,
    depth: usize,
) -> bool {
    use deckcraft_model::chart::ChartPart;

    if depth > MAX_KEPT_DEPTH || out.len() >= MAX_KEPT_PARTS {
        log::warn!("pptx: chart part closure stopped at {part}");
        return false;
    }
    let key = crate::opc::norm(part);
    if let Some(ok) = seen.get(&key) {
        return *ok;
    }
    if !crate::opc::sidecar_part(part) {
        log::warn!("pptx: chart relationship target {part} is not kept");
        seen.insert(key, false);
        return false;
    }
    let Some(bytes) = pkg.get(part) else {
        log::warn!("pptx: chart relationship target {part} is missing");
        seen.insert(key, false);
        return false;
    };
    let name = pkg.original_name(part).unwrap_or(part).trim_start_matches('/').to_string();
    if !crate::opc::sidecar_part(&name) {
        log::warn!("pptx: chart part name {name} is not kept");
        seen.insert(key, false);
        return false;
    }
    let content_type = pkg.content_type(part).unwrap_or_default();
    let stored_bytes = if *retained_bytes + bytes.len() <= MAX_KEPT_TOTAL_BYTES {
        *retained_bytes += bytes.len();
        bytes.to_vec()
    } else {
        log::warn!("pptx: chart sidecar retained byte budget exceeded for {part}");
        Vec::new()
    };
    out.push(ChartPart { name, content_type, bytes: stored_bytes, native_entry: None });
    seen.insert(key, true);
    let rels_name = crate::opc::rels_path(part);
    if crate::opc::sidecar_part(&rels_name)
        && seen.get(&crate::opc::norm(&rels_name)).is_none()
        && let Some(rels_bytes) = pkg.get(&rels_name)
    {
        seen.insert(crate::opc::norm(&rels_name), true);
        let name = pkg.original_name(&rels_name).unwrap_or(&rels_name).trim_start_matches('/').to_string();
        let stored_rels = if *retained_bytes + rels_bytes.len() <= MAX_KEPT_TOTAL_BYTES {
            *retained_bytes += rels_bytes.len();
            rels_bytes.to_vec()
        } else {
            Vec::new()
        };
        out.push(ChartPart {
            name,
            content_type: "application/vnd.openxmlformats-package.relationships+xml".into(),
            bytes: stored_rels,
            native_entry: None,
        });
        let targets: Vec<String> = pkg.rels(part).items.into_iter().filter(|r| !r.external).map(|r| r.target).collect();
        for target in targets {
            copy_part(pkg, &target, out, seen, retained_bytes, depth + 1);
        }
    }
    true
}

/// Legend entries read from one chart; a legend lists at most one per series or category.
const MAX_LEGEND_ENTRIES: usize = 1024;

/// The weight (`b`) of the first `a:defRPr` or `a:rPr` that sets one under `e`.
fn text_bold(e: Option<&El>) -> Option<bool> {
    fn rec(e: &El, depth: usize) -> Option<bool> {
        if depth > 8 {
            return None;
        }
        for c in e.elements() {
            if (c.is("defRPr") || c.is("rPr"))
                && let Some(b) = c.bool("b")
            {
                return Some(b);
            }
            if let Some(v) = rec(c, depth + 1) {
                return Some(v);
            }
        }
        None
    }
    rec(e?, 0)
}

/// The size in points (`sz` is in hundredths) of the first run under `e` that sets one, else of the
/// first paragraph default (`a:defRPr`). The run is what is drawn: LibreOffice writes a title as a
/// 13 pt paragraph default around an 18 pt run, and the title came out at 13 pt.
pub(super) fn text_size(e: Option<&El>) -> Option<f64> {
    fn rec(e: &El, tag: &str, depth: usize) -> Option<f64> {
        if depth > 8 {
            return None;
        }
        for c in e.elements() {
            if c.is(tag)
                && let Some(v) = c.attr("sz").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0)
            {
                return Some((v / 100.0).clamp(1.0, 400.0));
            }
            if let Some(v) = rec(c, tag, depth + 1) {
                return Some(v);
            }
        }
        None
    }
    let e = e?;
    rec(e, "rPr", 0).or_else(|| rec(e, "defRPr", 0))
}

/// The default text sizes of the chart's style part (its `chartStyle` relationship), if any.
pub(crate) fn style_text_sizes(imp: &mut super::Imp, chart_part: &str) -> deckcraft_model::chart::StyleTextSizes {
    style_part(imp, chart_part).map(super::chartex::read_style_text_sizes).unwrap_or_default()
}

/// The title weight the chart's style part sets (`cs:title/cs:defRPr@b`), if any.
pub(crate) fn style_title_bold(imp: &mut super::Imp, chart_part: &str) -> Option<bool> {
    style_part(imp, chart_part).and_then(super::chartex::read_style_title_bold)
}

/// The bytes of the chart's style part (its `chartStyle` relationship), if any.
fn style_part<'a>(imp: &'a mut super::Imp, chart_part: &str) -> Option<&'a [u8]> {
    let rel = imp.pkg.rels(chart_part).items.into_iter().find(|r| !r.external && r.ty.ends_with("/chartStyle"))?;
    imp.pkg.xml_bytes(&rel.target)
}

/// Follow the chart-local theme relationship without treating it as slide theme state.
pub(crate) fn read_theme_override(imp: &mut super::Imp, chart_part: &str) -> Option<deckcraft_model::chart::ChartThemeOverride> {
    let rel = imp.pkg.rels(chart_part).items.into_iter().find(|r| !r.external && r.ty == crate::opc::THEME_OVERRIDE_REL)?;
    let bytes = imp.pkg.xml_bytes(&rel.target)?;
    let doc = crate::xml::parse(bytes).ok()?;
    if !doc.root.is("themeOverride") || bytes.len() > MAX_KEPT_TOTAL_BYTES.saturating_sub(imp.kept_sidecar_bytes) {
        return None;
    }
    imp.kept_sidecar_bytes += bytes.len();
    Some(deckcraft_model::chart::ChartThemeOverride { colors: doc.root.child("clrScheme").map(super::theme::read_color_scheme), raw: bytes.to_vec() })
}

#[cfg(test)]
#[path = "chart_title_runs_tests.rs"]
mod chart_title_runs_tests;

#[cfg(test)]
#[path = "chart_text_inherit_tests.rs"]
mod chart_text_inherit_tests;

#[cfg(test)]
#[path = "chart_unsized_text_tests.rs"]
mod chart_unsized_text_tests;

#[cfg(test)]
#[path = "chart_deleted_value_axis_tests.rs"]
mod chart_deleted_value_axis_tests;
#[cfg(test)]
#[path = "chart_label_pos_tests.rs"]
mod chart_label_pos_tests;

#[cfg(test)]
#[path = "pie_label_parts_tests.rs"]
mod pie_label_parts_tests;

#[cfg(test)]
#[path = "chart_short_bool_tests.rs"]
mod chart_short_bool_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xy_x_literals_use_finite_numbers_or_series_positions() {
        for kind in [ChartType::Scatter, ChartType::Bubble] {
            for literal in ["strLit", "numLit"] {
                for (cell, expected) in [
                    ("text", vec![Some(1.0), Some(2.0)]),
                    ("NaN", vec![Some(1.0), Some(2.0)]),
                    ("inf", vec![Some(1.0), Some(2.0)]),
                    ("-inf", vec![Some(1.0), Some(2.0)]),
                    ("1e999", vec![Some(1.0), Some(2.0)]),
                    ("", vec![Some(3.0), None, None]),
                    ("  ", vec![Some(3.0), None, None]),
                    (" 4.5 ", vec![Some(3.0), Some(4.5), None]),
                ] {
                    let xml = format!(
                        r#"<ser><xVal><{literal}><ptCount val="3"/><pt idx="0"><v>3</v></pt><pt idx="1"><v>{cell}</v></pt></{literal}></xVal><yVal><numLit><ptCount val="2"/><pt idx="0"><v>8.2</v></pt><pt idx="1"><v>3.2</v></pt></numLit></yVal></ser>"#
                    );
                    let doc = crate::xml::parse(xml.as_bytes()).unwrap();
                    let mut categories = vec![];
                    let mut budget = MAX_CHART_POINTS;
                    let ser = read_series(&doc.root, &doc.root, (kind, false, None), &mut categories, &mut budget);
                    assert_eq!(ser.x_values, expected, "{kind:?} {literal} {cell:?}");
                    assert_eq!(categories, vec!["3", cell, ""]);
                }
            }
        }
    }

    #[test]
    fn text_x_without_y_uses_x_count_and_fallback_is_per_series() {
        let doc = crate::xml::parse(
            br#"<scatterChart><ser><xVal><strLit><ptCount val="3"/><pt idx="0"><v>text</v></pt></strLit></xVal></ser><ser><xVal><numLit><ptCount val="1"/><pt idx="0"><v>42</v></pt></numLit></xVal></ser></scatterChart>"#,
        ).unwrap();
        let mut categories = vec![];
        let mut budget = MAX_CHART_POINTS;
        let series: Vec<_> = doc
            .root
            .children_named("ser")
            .map(|s| read_series(s, &doc.root, (ChartType::Scatter, false, None), &mut categories, &mut budget))
            .collect();
        assert_eq!(series[0].x_values, vec![Some(1.0), Some(2.0), Some(3.0)]);
        assert_eq!(series[1].x_values, vec![Some(42.0)]);
        assert_eq!(categories, vec!["text", "", ""]);
    }

    #[test]
    fn point_marker_and_fill_share_one_ordered_dpt() {
        let xml = br#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:lineChart><c:ser><c:marker><c:symbol val="circle"/><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr></c:marker><c:dPt><c:idx val="2"/><c:marker><c:symbol val="diamond"/><c:size val="11"/><c:spPr><a:solidFill><a:schemeClr val="accent4"><a:lumMod val="50000"/></a:schemeClr></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:marker><c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr></c:dPt></c:ser><c:marker val="1"/></c:lineChart></c:plotArea></c:chart></c:chartSpace>"#;
        let mut chart = read_chart_xml(xml).unwrap();
        chart.raw = None;
        let bytes = crate::write::chart::chart_xml(&chart).0;
        let doc = crate::xml::parse(&bytes).unwrap();
        let series = doc.root.find("ser").unwrap();
        let names: Vec<_> = series.elements().map(|e| e.local()).collect();
        assert!(names.iter().position(|n| *n == "marker") < names.iter().position(|n| *n == "dPt"));
        assert!(names.iter().position(|n| *n == "dPt") < names.iter().position(|n| *n == "cat"));
        assert_eq!(series.children_named("dPt").count(), 1);
        let point = series.child("dPt").unwrap();
        assert_eq!(point.elements().map(|e| e.local()).collect::<Vec<_>>(), ["idx", "marker", "spPr"]);
        assert_eq!(point.child("marker").unwrap().elements().map(|e| e.local()).collect::<Vec<_>>(), ["symbol", "size", "spPr"]);
        let rebuilt = read_chart_xml(&bytes).unwrap();
        assert_eq!(chart.series[0].marker_fill, rebuilt.series[0].marker_fill);
        assert_eq!(chart.series[0].marker_line, rebuilt.series[0].marker_line);
        assert_eq!(chart.series[0].point_markers, rebuilt.series[0].point_markers);
        assert_eq!(chart.series[0].point_fills, rebuilt.series[0].point_fills);
    }

    #[test]
    fn marker_sizes_without_symbols_are_bounded_and_rebuilt() {
        for (value, read, saved) in [
            ("1", Some(2.0), Some(2.0)),
            ("90", Some(72.0), Some(72.0)),
            ("12.6", Some(12.6), Some(13.0)),
            ("NaN", None, None),
            ("inf", None, None),
            ("invalid", None, None),
        ] {
            let xml = format!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:lineChart><c:ser><c:marker><c:size val="{value}"/></c:marker></c:ser><c:marker val="1"/></c:lineChart></c:plotArea></c:chart></c:chartSpace>"#
            );
            let mut chart = read_chart_xml(xml.as_bytes()).unwrap();
            assert_eq!(chart.series[0].marker_size, read, "{value}");
            assert_eq!(chart.series[0].marker, None);
            chart.raw = None;
            let rebuilt = read_chart_xml(&crate::write::chart::chart_xml(&chart).0).unwrap();
            assert_eq!(rebuilt.series[0].marker_size, saved, "{value}");
            assert_eq!(rebuilt.series[0].marker, None);
        }
    }

    #[test]
    fn scatter_line_defaults_and_hidden_markers_survive_rebuild() {
        for style in ["lineMarker", "smoothMarker", "line", "smooth", "marker", "none"] {
            for explicit_line in [false, true] {
                let line = if explicit_line { r#"<c:spPr><a:ln w="38100"/></c:spPr>"# } else { "" };
                let xml = format!(
                    r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:scatterChart><c:scatterStyle val="{style}"/><c:ser><c:idx val="0"/>{line}<c:marker><c:symbol val="none"/></c:marker><c:smooth val="1"/></c:ser></c:scatterChart></c:plotArea></c:chart></c:chartSpace>"#
                );
                let mut chart = read_chart_xml(xml.as_bytes()).unwrap();
                let series = &chart.series[0];
                let hidden_line = !explicit_line && matches!(style, "marker" | "none");
                assert_eq!(series.line.as_ref().and_then(|l| l.fill.as_ref()), hidden_line.then_some(&Fill::None));
                assert_eq!(series.line.as_ref().and_then(|l| l.width), explicit_line.then_some(3.0));
                assert_eq!(series.marker.as_deref(), Some("none"));
                assert!(series.smooth);
                chart.raw = None;
                let rebuilt = read_chart_xml(&crate::write::chart::chart_xml(&chart).0).unwrap();
                assert_eq!(rebuilt.series[0].line, chart.series[0].line);
                assert_eq!(rebuilt.series[0].marker.as_deref(), Some("none"));
                assert!(rebuilt.series[0].smooth);
            }
        }
    }

    #[test]
    fn point_count_charges_every_retained_vector() {
        let mut c = Chart { categories: vec!["a".into()], category_levels: vec![vec!["x".into(); 2], vec!["y".into(); 3]], ..Default::default() };
        let mut s =
            deckcraft_model::chart::Series { values: vec![Some(1.0); 4], x_values: vec![None; 5], sizes: vec![None; 6], ..Default::default() };
        s.error_bars = Some(deckcraft_model::chart::ErrorBars { plus: vec![None; 7], minus: vec![None; 8], ..Default::default() });
        c.series = vec![s];
        assert_eq!(point_count(&c), 1 + 1 + 5 + 4 + 5 + 6 + 15);
    }

    #[test]
    fn sparse_caches_share_one_chart_wide_budget() {
        // Every series declares 100000 points but writes one: without a chart-wide budget each
        // would expand to the full count.
        let ser = |n: usize| {
            format!(
                r#"<c:ser><c:idx val="{n}"/><c:val><c:numRef><c:numCache><c:ptCount val="100000"/><c:pt idx="0"><c:v>{n}</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser>"#
            )
        };
        let sers: String = (0..5).map(ser).collect();
        let xml = format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/>{sers}</c:barChart></c:plotArea></c:chart></c:chartSpace>"#
        );
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        let c = chart_within(&doc.root, 250_000).unwrap();
        let total: usize = c.series.iter().map(|s| s.values.len()).sum();
        assert!(total <= 250_000, "{total}");
        assert_eq!(c.series.len(), 5);
        assert_eq!(c.series[0].values.len(), 100_000);
        assert_eq!(c.series[0].values[0], Some(0.0));
        assert!(c.series[4].values.is_empty(), "the budget ran out before the last series");
        // A small chart is untouched by the default budget.
        let c = chart_from(&doc.root).unwrap();
        assert!(c.series.iter().all(|s| s.values.len() == 100_000));
    }

    #[test]
    fn minor_gridlines_are_read_and_written_back() {
        let mut c = Chart::sample(ChartType::Line);
        c.minor_gridlines = true;
        let back = read_chart_xml(&crate::write::chart::chart_xml(&c).0).unwrap();
        assert!(back.gridlines && back.minor_gridlines);
        c.minor_gridlines = false;
        assert!(!read_chart_xml(&crate::write::chart::chart_xml(&c).0).unwrap().minor_gridlines);
    }

    #[test]
    fn series_pattern_fills_are_read_and_written_back() {
        // A pattern-filled series and an empty one with an outline, as PowerPoint writes them.
        let xml = br#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:spPr><a:pattFill prst="openDmnd"><a:fgClr><a:schemeClr val="accent4"/></a:fgClr><a:bgClr><a:schemeClr val="bg1"/></a:bgClr></a:pattFill></c:spPr><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>5</c:v></c:pt></c:numLit></c:val></c:ser><c:ser><c:idx val="1"/><c:spPr><a:noFill/><a:ln w="19050"><a:solidFill><a:schemeClr val="accent4"/></a:solidFill></a:ln></c:spPr><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>3</c:v></c:pt></c:numLit></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#;
        let c = read_chart_xml(xml).unwrap();
        let accent4 = deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Accent4);
        let pattern = deckcraft_model::style::PatternFill {
            preset: "openDmnd".into(),
            fg: accent4.clone(),
            bg: deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Bg1),
        };
        assert_eq!(c.series[0].fill, Some(Fill::Pattern(pattern.clone())));
        assert_eq!(c.series[1].fill, Some(Fill::None));
        assert_eq!(c.series[1].line.as_ref().and_then(|l| l.fill.clone()), Some(Fill::solid(accent4)));
        // Written out from the model (an edited chart), the pattern survives.
        let mut edited = c.clone();
        edited.raw = None;
        edited.title = Some("Edited".into());
        let back = read_chart_xml(&crate::write::chart::chart_xml(&edited).0).unwrap();
        assert_eq!(back.series[0].fill, Some(Fill::Pattern(pattern)));
        assert_eq!(back.series[1].fill, Some(Fill::None));
    }

    #[test]
    fn log_base_is_read() {
        let xml = br#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:lineChart><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:logBase val="10"/><c:orientation val="minMax"/></c:scaling></c:valAx></c:plotArea></c:chart></c:chartSpace>"#;
        assert_eq!(read_chart_xml(xml).unwrap().y_log_base, Some(10.0));
    }

    #[test]
    fn error_bars_are_read() {
        let xml = br#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:errBars><c:errBarType val="plus"/><c:errValType val="percentage"/><c:noEndCap val="1"/><c:val val="20"/></c:errBars><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>5</c:v></c:pt></c:numLit></c:val></c:ser></c:barChart></c:plotArea></c:chart></c:chartSpace>"#;
        let c = read_chart_xml(xml).unwrap();
        let e = c.series[0].error_bars.clone().unwrap();
        assert_eq!((e.bar_type.as_str(), e.val_type.as_str(), e.value, e.end_cap), ("plus", "percentage", 20.0, false));
    }

    #[test]
    fn legend_position_and_overlay_are_read() {
        let legend = r#"<c:legend><c:legendPos val="r"/><c:overlay val="1"/></c:legend>"#;
        let xml = format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/></c:barChart></c:plotArea>{legend}</c:chart></c:chartSpace>"#
        );
        let c = read_chart_xml(xml.as_bytes()).unwrap();
        assert_eq!(c.legend.as_deref(), Some("r"));
        assert!(c.legend_overlay);
        let xml = br#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/></c:barChart></c:plotArea><c:legend/></c:chart></c:chartSpace>"#;
        let c = read_chart_xml(xml).unwrap();
        assert_eq!(c.legend.as_deref(), Some("r"));
        // No `c:legendPos` and no `c:overlay`: PowerPoint draws the legend over the plot.
        assert!(c.legend_overlay);
    }

    #[test]
    fn legend_without_position_overlays_unless_told() {
        let read = |legend: &str| {
            let xml = format!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/></c:barChart></c:plotArea>{legend}</c:chart></c:chartSpace>"#
            );
            let c = read_chart_xml(xml.as_bytes()).unwrap();
            (c.legend.unwrap_or_default(), c.legend_overlay)
        };
        // Measured in PowerPoint: no position -> drawn over the plot at the right.
        assert_eq!(read("<c:legend><c:layout/></c:legend>"), ("r".to_string(), true));
        // A position without c:overlay makes room (PowerPoint), as does an explicit overlay of 0.
        assert_eq!(read(r#"<c:legend><c:legendPos val="r"/><c:layout/></c:legend>"#), ("r".to_string(), false));
        assert_eq!(read(r#"<c:legend><c:legendPos val="b"/></c:legend>"#), ("b".to_string(), false));
        assert_eq!(read(r#"<c:legend><c:layout/><c:overlay val="0"/></c:legend>"#), ("r".to_string(), false));
        assert_eq!(read(r#"<c:legend><c:legendPos val="t"/><c:overlay val="1"/></c:legend>"#), ("t".to_string(), true));
    }

    #[test]
    fn combo_chart_with_a_secondary_axis() {
        // Columns on axes 1/2, a line on axes 3/4 whose value axis is on the right.
        let xml = br##"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:lang val="ru-RU"/><c:chart><c:plotArea>
<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:ser><c:idx val="0"/><c:tx><c:v>Spend</c:v></c:tx><c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>W1</c:v></c:pt><c:pt idx="1"><c:v>W2</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>200000</c:v></c:pt><c:pt idx="1"><c:v>310000</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart>
<c:lineChart><c:grouping val="standard"/><c:ser><c:idx val="1"/><c:tx><c:v>Clicks</c:v></c:tx><c:spPr><a:ln w="28575"><a:solidFill><a:srgbClr val="00B050"/></a:solidFill></a:ln></c:spPr><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>6000</c:v></c:pt><c:pt idx="1"><c:v>7400</c:v></c:pt></c:numLit></c:val></c:ser><c:marker val="1"/><c:axId val="3"/><c:axId val="4"/></c:lineChart>
<c:catAx><c:axId val="1"/><c:axPos val="b"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:axPos val="l"/><c:numFmt formatCode="#,##0" sourceLinked="1"/><c:crossAx val="1"/><c:majorUnit val="100000"/></c:valAx>
<c:valAx><c:axId val="4"/><c:scaling><c:max val="8000"/></c:scaling><c:axPos val="r"/><c:numFmt formatCode="0.0" sourceLinked="0"/><c:crossAx val="3"/></c:valAx><c:catAx><c:axId val="3"/><c:delete val="1"/><c:axPos val="b"/><c:crossAx val="4"/></c:catAx>
</c:plotArea></c:chart></c:chartSpace>"##;
        let c = read_chart_xml(xml).unwrap();
        assert_eq!(c.kind, ChartType::Combo);
        assert_eq!(c.series.len(), 2);
        assert!(!c.series[0].secondary_axis);
        assert!(c.series[1].secondary_axis);
        assert_eq!(c.series[1].kind, Some(ChartType::LineMarkers));
        assert!(c.series[1].line.as_ref().is_some_and(|l| l.width.is_some_and(|w| (w - 2.25).abs() < 0.01)));
        // Each value axis' number format, bounds and unit; the chart's language.
        assert_eq!(c.y_format.as_deref(), Some("#,##0"));
        assert_eq!((c.y_major, c.y2_max, c.y2_format.as_deref()), (Some(100000.0), Some(8000.0), Some("0.0")));
        assert_eq!(c.lang.as_deref(), Some("ru-RU"));
        // Group order doesn't decide: columns on the right-hand axis are the secondary series even
        // when their group comes first, and the line on the left is primary.
        let swapped = String::from_utf8_lossy(xml)
            .replace(
                "<c:axPos val=\"l\"/><c:numFmt formatCode=\"#,##0\"",
                "<c:axPos val=\"r\"/><c:crosses val=\"max\"/><c:numFmt formatCode=\"#,##0\"",
            )
            .replace("<c:axPos val=\"r\"/><c:numFmt formatCode=\"0.0\"", "<c:axPos val=\"l\"/><c:numFmt formatCode=\"0.0\"");
        let c2 = read_chart_xml(swapped.as_bytes()).unwrap();
        assert!(c2.series[0].secondary_axis && !c2.series[1].secondary_axis);
        assert_eq!((c2.y_format.as_deref(), c2.y2_format.as_deref()), (Some("0.0"), Some("#,##0")));
        // A chart of one type on one axis has no secondary series.
        let single = String::from_utf8_lossy(xml)
            .replace("<c:axId val=\"3\"/><c:axId val=\"4\"/></c:lineChart>", "<c:axId val=\"1\"/><c:axId val=\"2\"/></c:lineChart>");
        let c = read_chart_xml(single.as_bytes()).unwrap();
        assert!(c.series.iter().all(|s| !s.secondary_axis));
    }

    #[test]
    fn linked_axis_formats_come_from_the_data() {
        // No c:numFmt on the value axis, or a source-linked one: the series' own format.
        let xml = |ax_fmt: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:val><c:numRef><c:numCache><c:formatCode>#,##0</c:formatCode><c:ptCount val="1"/><c:pt idx="0"><c:v>1200</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/>{ax_fmt}<c:axPos val="l"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
            )
        };
        let fmt = |x: &str| read_chart_xml(xml(x).as_bytes()).unwrap().y_format;
        assert_eq!(fmt("").as_deref(), Some("#,##0"));
        assert_eq!(fmt(r#"<c:numFmt formatCode="General" sourceLinked="1"/>"#).as_deref(), Some("#,##0"));
        assert_eq!(fmt(r#"<c:numFmt formatCode="0.0" sourceLinked="0"/>"#).as_deref(), Some("0.0"));
    }

    fn title_colour_xml(title: &str) -> String {
        format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart>{title}<c:autoTitleDeleted val="0"/><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:delete val="1"/></c:catAx><c:valAx><c:axId val="2"/><c:delete val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
        )
    }

    fn rgb(r: u8, g: u8, b: u8) -> Option<deckcraft_model::ColorRef> {
        Some(deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(r, g, b)))
    }

    #[test]
    fn title_colour_comes_from_the_rich_paragraph_defaults() {
        let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1862"><a:solidFill><a:srgbClr val="595959"/></a:solidFill></a:defRPr></a:pPr><a:r><a:rPr lang="en-US"/><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
        let c = read_chart_xml(title_colour_xml(t).as_bytes()).unwrap();
        assert_eq!(c.title_color, rgb(0x59, 0x59, 0x59));
        assert_eq!(c.text_color, None);
    }

    #[test]
    fn title_colour_prefers_the_first_run() {
        let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr><a:solidFill><a:srgbClr val="595959"/></a:solidFill></a:defRPr></a:pPr><a:r><a:rPr lang="en-US"><a:solidFill><a:srgbClr val="C00000"/></a:solidFill></a:rPr><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx></c:title>"#;
        let c = read_chart_xml(title_colour_xml(t).as_bytes()).unwrap();
        assert_eq!(c.title_color, rgb(0xC0, 0, 0));
    }

    #[test]
    fn title_colour_of_an_automatic_title_comes_from_its_txpr() {
        let t = r#"<c:title><c:overlay val="0"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr><a:solidFill><a:srgbClr val="1F4E79"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:title>"#;
        let c = read_chart_xml(title_colour_xml(t).as_bytes()).unwrap();
        assert_eq!(c.title_color, rgb(0x1F, 0x4E, 0x79));
    }

    #[test]
    fn title_colour_is_none_when_the_title_sets_none() {
        let t = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Sales</a:t></a:r></a:p></c:rich></c:tx></c:title>"#;
        let c = read_chart_xml(title_colour_xml(t).as_bytes()).unwrap();
        assert_eq!(c.title_color, None);
    }

    #[test]
    fn text_colour_is_read_from_the_axes() {
        // LibreOffice's templates set light axis text for dark slides on the axes' c:txPr.
        let xml = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1000"><a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill></a:defRPr></a:pPr></a:p></c:txPr></c:catAx><c:valAx><c:axId val="2"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#;
        let c = read_chart_xml(xml.as_bytes()).unwrap();
        assert_eq!(c.text_color, Some(deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(255, 255, 255))));
        assert!(!c.cat_reversed);
        let rev = read_chart_xml(
            xml.replace("<c:catAx><c:axId val=\"1\"/>", "<c:catAx><c:axId val=\"1\"/><c:scaling><c:orientation val=\"maxMin\"/></c:scaling>")
                .as_bytes(),
        )
        .unwrap();
        assert!(rev.cat_reversed, "maxMin reverses the category axis");
        // No c:gapWidth / c:overlap: the schema's 150 % and 0 %.
        assert_eq!((c.gap_width, c.overlap), (1.5, 0.0));
    }

    #[test]
    fn title_weight_and_chart_text_size_are_read() {
        // The whole chart's size is the root c:txPr's, not the axes' (which `text_size` prefers).
        let xml = |title: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart>{title}<c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1197"/></a:pPr></a:p></c:txPr></c:catAx><c:valAx><c:axId val="2"/></c:valAx></c:plotArea></c:chart><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr></a:p></c:txPr></c:chartSpace>"#
            )
        };
        let rich =
            |def: &str, runs: &str| format!(r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr>{def}</a:pPr>{runs}</a:p></c:rich></c:tx></c:title>"#);
        let read = |t: &str| {
            let c = read_chart_xml(xml(t).as_bytes()).unwrap();
            (c.chart_text_size, c.title_size, c.title_bold)
        };
        // A bare title: no size or weight of its own.
        assert_eq!(read(&rich("<a:defRPr/>", r#"<a:r><a:rPr lang="en-US"/><a:t>T</a:t></a:r>"#)), (Some(18.0), None, None));
        // Runs that differ: the first run's weight.
        let runs = r#"<a:r><a:rPr sz="1862" b="0"/><a:t>A</a:t></a:r><a:r><a:rPr sz="1862" b="1"/><a:t>B</a:t></a:r>"#;
        assert_eq!(read(&rich("<a:defRPr/>", runs)), (Some(18.0), Some(18.62), Some(false)));
        // A run without a weight: the paragraph defaults'.
        assert_eq!(read(&rich(r#"<a:defRPr b="0"/>"#, "<a:r><a:rPr/><a:t>T</a:t></a:r>")).2, Some(false));
        // The title's own c:txPr.
        let own = r#"<c:title><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr b="1"/></a:pPr></a:p></c:txPr></c:title>"#;
        assert_eq!(read(own).2, Some(true));
        assert_eq!(read("").2, None);
    }

    #[test]
    fn text_sizes_are_read_from_the_file() {
        // PowerPoint's new charts set the axes' and legend's text to 11.97 pt and the title's to
        // 18.62 pt; a chart that only sets its overall text size uses it everywhere.
        let ns =
            r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
        let tx = |sz: u32| format!(r#"<c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="{sz}"/></a:pPr></a:p></c:txPr>"#);
        let xml = format!(
            r#"<c:chartSpace {ns}><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1862"/></a:pPr><a:r><a:t>T</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/>{}</c:catAx><c:valAx><c:axId val="2"/>{}</c:valAx></c:plotArea></c:chart></c:chartSpace>"#,
            tx(1197),
            tx(1197)
        );
        let c = read_chart_xml(xml.as_bytes()).unwrap();
        assert_eq!((c.text_size, c.title_size), (Some(11.97), Some(18.62)));
        let xml = format!(
            r#"<c:chartSpace {ns}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/></c:barChart></c:plotArea></c:chart>{}</c:chartSpace>"#,
            tx(1400)
        );
        let c = read_chart_xml(xml.as_bytes()).unwrap();
        assert_eq!((c.text_size, c.title_size), (Some(14.0), None));
        let xml = format!(
            r#"<c:chartSpace {ns}><c:chart><c:plotArea><c:barChart><c:barDir val="col"/></c:barChart></c:plotArea></c:chart></c:chartSpace>"#
        );
        assert_eq!(read_chart_xml(xml.as_bytes()).unwrap().text_size, Some(10.0), "no sizes: PowerPoint's 10 pt default");
    }

    #[test]
    fn hidden_labels_and_unfilled_gridlines_are_read() {
        let xml = |ax: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="{NS_C}" xmlns:a="{NS_A}"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/>{ax}</c:valAx></c:plotArea></c:chart></c:chartSpace>"#
            )
        };
        let no_fill = r#"<c:spPr><a:ln w="9525"><a:noFill/></a:ln></c:spPr>"#;
        let c = read_chart_xml(xml(r#"<c:majorGridlines/><c:minorGridlines/><c:tickLblPos val="nextTo"/>"#).as_bytes()).unwrap();
        assert!(c.gridlines && c.minor_gridlines && !c.y_hidden);
        let c = read_chart_xml(
            xml(&format!(
                r#"<c:majorGridlines>{no_fill}</c:majorGridlines><c:minorGridlines>{no_fill}</c:minorGridlines><c:tickLblPos val="none"/>"#
            ))
            .as_bytes(),
        )
        .unwrap();
        assert!(!c.gridlines && !c.minor_gridlines && c.y_hidden);
    }

    #[test]
    fn hidden_category_axis_labels_are_read() {
        let xml = |ax: &str, cat: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="{NS_C}" xmlns:a="{NS_A}"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:{ax}><c:axId val="1"/>{cat}</c:{ax}><c:valAx><c:axId val="2"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
            )
        };
        let hidden = |ax: &str, cat: &str| read_chart_xml(xml(ax, cat).as_bytes()).is_some_and(|c| c.x_hidden);
        assert!(!hidden("catAx", r#"<c:tickLblPos val="nextTo"/>"#));
        assert!(hidden("catAx", r#"<c:tickLblPos val="none"/>"#));
        assert!(hidden("catAx", r#"<c:delete val="1"/>"#));
        assert!(hidden("dateAx", r#"<c:delete val="1"/>"#));
        assert!(!hidden("dateAx", r#"<c:delete val="0"/>"#));
    }

    #[test]
    fn hidden_series_axis_labels_are_read() {
        for (axis, expected) in [
            (r#"<c:tickLblPos val="none"/>"#, true),
            (r#"<c:delete val="1"/>"#, true),
            (r#"<c:tickLblPos val="nextTo"/>"#, false),
            (r#"<c:delete val="0"/>"#, false),
            ("", false),
        ] {
            let xml = format!(
                r#"<c:chartSpace xmlns:c="{NS_C}"><c:chart><c:plotArea><c:bar3DChart><c:barDir val="col"/><c:grouping val="standard"/></c:bar3DChart><c:serAx>{axis}</c:serAx></c:plotArea></c:chart></c:chartSpace>"#
            );
            let c = read_chart_xml(xml.as_bytes()).unwrap();
            assert_eq!(c.series_axis_hidden, expected, "{axis}");
            assert!(!c.x_hidden && !c.y_hidden);
        }
    }

    #[test]
    fn gridline_and_axis_lines_are_read() {
        use deckcraft_model::{ColorRef, Line};
        let xml = |grid: &str, ax: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="{NS_C}" xmlns:a="{NS_A}"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/>{ax}</c:catAx><c:valAx><c:axId val="2"/><c:majorGridlines>{grid}</c:majorGridlines>{ax}</c:valAx></c:plotArea></c:chart></c:chartSpace>"#
            )
        };
        // Nothing of their own: no lines, and the chart takes PowerPoint's implicit look.
        let c = read_chart_xml(xml("", "").as_bytes()).unwrap();
        assert!(c.implicit_format && c.gridlines);
        assert_eq!((c.gridline_line, c.cat_axis_line, c.val_axis_line), (None, None, None));
        let red = r#"<c:spPr><a:ln w="12700"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln></c:spPr>"#;
        let none = r#"<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>"#;
        let c = read_chart_xml(xml(red, none).as_bytes()).unwrap();
        assert_eq!(c.gridline_line, Some(Line::solid(ColorRef::rgb(deckcraft_color::Rgba::rgb(255, 0, 0)), 1.0)));
        assert_eq!(c.cat_axis_line, Some(Line::none()));
        assert_eq!(c.val_axis_line, Some(Line::none()));
        // A shape fill without `a:ln` gives no line.
        let c = read_chart_xml(xml("", r#"<c:spPr><a:noFill/></c:spPr>"#).as_bytes()).unwrap();
        assert_eq!(c.val_axis_line, None);
        // Written back when the chart is rebuilt.
        let mut c = read_chart_xml(xml(red, none).as_bytes()).unwrap();
        c.raw = None;
        let back = read_chart_xml(&crate::write::chart::chart_xml(&c).0).unwrap();
        assert_eq!((back.gridline_line, back.cat_axis_line, back.val_axis_line), (c.gridline_line, c.cat_axis_line, c.val_axis_line));
    }

    #[test]
    fn tick_marks_are_read_and_written_back() {
        let xml = |cat: &str, val: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="{NS_C}" xmlns:a="{NS_A}"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/>{cat}</c:catAx><c:valAx><c:axId val="2"/>{val}<c:crossBetween val="midCat"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
            )
        };
        // Absent elements draw as PowerPoint does: major ticks outside, no minor ticks.
        let c = read_chart_xml(xml("", "").as_bytes()).unwrap();
        let absent = AxisTicks { major: TickMark::Out, minor: TickMark::None };
        assert_eq!((c.cat_ticks, c.val_ticks, c.cat_ticks_mid), (Some(absent), Some(absent), true));
        // Present without `val`: the attribute's schema default, `cross`.
        let c = read_chart_xml(xml("<c:majorTickMark/><c:minorTickMark/>", "<c:majorTickMark/>").as_bytes()).unwrap();
        let cross = AxisTicks { major: TickMark::Cross, minor: TickMark::Cross };
        assert_eq!((c.cat_ticks, c.val_ticks), (Some(cross), Some(AxisTicks { major: TickMark::Cross, minor: TickMark::None })));
        let mut c = read_chart_xml(
            xml(r#"<c:majorTickMark val="out"/><c:minorTickMark val="none"/>"#, r#"<c:majorTickMark val="in"/><c:minorTickMark val="out"/>"#)
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(c.cat_ticks, Some(AxisTicks { major: TickMark::Out, minor: TickMark::None }));
        assert_eq!(c.val_ticks, Some(AxisTicks { major: TickMark::In, minor: TickMark::Out }));
        c.raw = None;
        let back = read_chart_xml(&crate::write::chart::chart_xml(&c).0).unwrap();
        assert_eq!((back.cat_ticks, back.val_ticks), (c.cat_ticks, c.val_ticks));
    }

    #[test]
    fn trendlines_are_read() {
        let xml = br#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:plotArea><c:lineChart><c:grouping val="standard"/><c:ser><c:idx val="0"/><c:tx><c:v>Spend</c:v></c:tx>
<c:trendline><c:name>Fit &amp; forecast</c:name><c:trendlineType val="linear"/><c:forward val="1"/><c:backward val="0.5"/><c:intercept val="0"/><c:dispRSqr val="1"/><c:dispEq val="1"/></c:trendline>
<c:trendline><c:trendlineType val="poly"/><c:order val="9"/></c:trendline>
<c:trendline><c:trendlineType val="movingAvg"/><c:period val="3"/></c:trendline>
<c:trendline><c:trendlineType val="notAType"/></c:trendline>
<c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numLit></c:val></c:ser></c:lineChart></c:plotArea></c:chart></c:chartSpace>"#;
        let c = read_chart_xml(xml).unwrap();
        let t = &c.series[0].trendlines;
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].name.as_deref(), Some("Fit & forecast"));
        assert_eq!(t[0].kind, TrendlineType::Linear);
        assert_eq!((t[0].forward, t[0].backward, t[0].intercept), (Some(1.0), Some(0.5), Some(0.0)));
        assert!(t[0].disp_eq && t[0].disp_r_sqr);
        assert_eq!((t[1].kind, t[1].order), (TrendlineType::Poly, Some(6)));
        assert_eq!((t[2].kind, t[2].period), (TrendlineType::MovingAvg, Some(3)));
    }

    const NS_C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
    const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";

    /// A title's run size wins over its paragraph default (LibreOffice writes both).
    #[test]
    fn a_title_run_size_beats_the_paragraph_default() {
        let ns =
            r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
        let title = |inner: &str| {
            format!(
                r#"<c:chartSpace {ns}><c:chart><c:title><c:tx><c:rich><a:bodyPr/><a:p>{inner}</a:p></c:rich></c:tx></c:title><c:plotArea><c:barChart><c:barDir val="col"/><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
            )
        };
        let size = |xml: &str| read_chart_xml(xml.as_bytes()).expect("chart").title_size;
        assert_eq!(size(&title(r#"<a:pPr><a:defRPr sz="1300"/></a:pPr><a:r><a:rPr sz="1800" b="1"/><a:t>T</a:t></a:r>"#)), Some(18.0));
        assert_eq!(
            size(&title(r#"<a:pPr><a:defRPr sz="1300"/></a:pPr><a:r><a:rPr b="1"/><a:t>T</a:t></a:r>"#)),
            Some(13.0),
            "a run without a size inherits"
        );
        assert_eq!(size(&title(r#"<a:r><a:t>T</a:t></a:r>"#)), None);
    }

    fn chart(auto_deleted: &str, title: &str, series: usize) -> Chart {
        let val = r#"<c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numLit></c:val>"#;
        let ser: String = (0..series).map(|i| format!(r#"<c:ser><c:idx val="{i}"/><c:tx><c:v>S{i}</c:v></c:tx>{val}</c:ser>"#)).collect();
        let plot = format!(r#"<c:plotArea><c:barChart><c:barDir val="col"/>{ser}</c:barChart></c:plotArea>"#);
        let xml = format!(r#"<c:chartSpace xmlns:c="{NS_C}" xmlns:a="{NS_A}"><c:chart>{title}{auto_deleted}{plot}</c:chart></c:chartSpace>"#);
        read_chart_xml(xml.as_bytes()).unwrap()
    }

    #[test]
    fn single_series_gets_automatic_title() {
        assert_eq!(chart(r#"<c:autoTitleDeleted val="0"/>"#, "", 1).title.as_deref(), Some("S0"));
    }

    #[test]
    fn no_automatic_title_when_deleted_or_multi_series() {
        assert_eq!(chart(r#"<c:autoTitleDeleted val="1"/>"#, "", 1).title, None);
        assert_eq!(chart("", "", 1).title, None);
        assert_eq!(chart(r#"<c:autoTitleDeleted val="0"/>"#, "", 2).title, None);
    }

    #[test]
    fn explicit_title_wins() {
        let t = "<c:title><c:tx><c:rich><a:p><a:r><a:t>Mine</a:t></a:r></a:p></c:rich></c:tx></c:title>";
        assert_eq!(chart(r#"<c:autoTitleDeleted val="0"/>"#, t, 1).title.as_deref(), Some("Mine"));
    }

    const NS_CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

    fn vary_xml(vary: &str) -> String {
        let ser = r#"<c:ser><c:idx val="0"/><c:order val="0"/></c:ser>"#;
        let bar = format!(r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{vary}{ser}</c:barChart>"#);
        format!(r#"<c:chartSpace xmlns:c="{NS_CHART}"><c:chart><c:plotArea>{bar}</c:plotArea></c:chart></c:chartSpace>"#)
    }

    #[test]
    fn bubble_scale_size_represents_and_negative_bubbles_round_trip() {
        let ser = r#"<c:ser><c:idx val="0"/><c:order val="0"/></c:ser>"#;
        let g = format!(
            r#"<c:bubbleChart><c:varyColors val="0"/>{ser}<c:bubbleScale val="150"/><c:showNegBubbles val="1"/><c:sizeRepresents val="w"/></c:bubbleChart>"#
        );
        let xml = format!(r#"<c:chartSpace xmlns:c="{NS_CHART}"><c:chart><c:plotArea>{g}</c:plotArea></c:chart></c:chartSpace>"#);
        let Some(c) = read_chart_xml(xml.as_bytes()) else { panic!("chart not read") };
        assert_eq!((c.bubble_scale, c.bubble_size_width, c.show_neg_bubbles), (Some(150.0), true, true));
        let out = String::from_utf8(crate::write::chart::chart_xml(&c).0).unwrap_or_default();
        assert!(
            out.contains(r#"<c:bubbleScale val="150"/>"#)
                && out.contains(r#"<c:showNegBubbles val="1"/>"#)
                && out.contains(r#"<c:sizeRepresents val="w"/>"#),
            "{out}"
        );
    }

    #[test]
    fn missing_vary_colors_on_a_bar_group_means_one_colour_per_series() {
        assert!(read_chart_xml(vary_xml("").as_bytes()).is_some_and(|c| !c.vary_colors));
    }

    #[test]
    fn explicit_vary_colors_is_respected() {
        assert!(read_chart_xml(vary_xml(r#"<c:varyColors val="0"/>"#).as_bytes()).is_some_and(|c| !c.vary_colors));
        assert!(read_chart_xml(vary_xml(r#"<c:varyColors val="1"/>"#).as_bytes()).is_some_and(|c| c.vary_colors));
    }

    #[test]
    fn plot_area_manual_layout_is_read_only_when_valid() {
        let xml = |manual: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="{NS_CHART}"><c:chart><c:plotArea><c:layout>{manual}</c:layout><c:barChart><c:barDir val="col"/></c:barChart></c:plotArea></c:chart></c:chartSpace>"#
            )
        };
        let read = |manual: &str| read_chart_xml(xml(manual).as_bytes()).and_then(|c| c.manual_layout);
        let inner = r#"<c:manualLayout><c:layoutTarget val="inner"/><c:xMode val="edge"/><c:yMode val="edge"/><c:wMode val="edge"/><c:hMode val="edge"/><c:x val="0.1"/><c:y val="0.2"/><c:w val="0.7"/><c:h val="0.9"/></c:manualLayout>"#;
        let got = read(inner).unwrap();
        assert_eq!(got.target, ManualLayoutTarget::Inner);
        assert!((got.x - 0.1).abs() < 1e-12 && (got.y - 0.2).abs() < 1e-12);
        assert!((got.width - 0.6).abs() < 1e-12 && (got.height - 0.7).abs() < 1e-12);
        let sizes = r#"<c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.1108"/><c:y val="0.3284"/><c:w val="0.8824"/><c:h val="0.5071"/></c:manualLayout>"#;
        assert_eq!(read(sizes), Some(ManualLayout { x: 0.1108, y: 0.3284, width: 0.8824, height: 0.5071, target: ManualLayoutTarget::Outer }));
        let factor = r#"<c:manualLayout><c:x val="0.1"/><c:y val="0.2"/><c:w val="0.6"/><c:h val="0.7"/></c:manualLayout>"#;
        assert_eq!(read(factor), None);
        for invalid in [
            r#"<c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="-0.1"/><c:y val="0"/><c:w val="0.5"/><c:h val="0.5"/></c:manualLayout>"#,
            r#"<c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="0.8"/><c:y val="0"/><c:w val="0.5"/><c:h val="0.5"/></c:manualLayout>"#,
            r#"<c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="NaN"/><c:y val="0"/><c:w val="0.5"/><c:h val="0.5"/></c:manualLayout>"#,
            r#"<c:manualLayout><c:xMode val="unknown"/><c:yMode val="edge"/><c:x val="0"/><c:y val="0"/><c:w val="0.5"/><c:h val="0.5"/></c:manualLayout>"#,
            r#"<c:manualLayout><c:xMode val="edge"/><c:yMode val="edge"/><c:wMode val="edge"/><c:hMode val="edge"/><c:x val="0.2"/><c:y val="0.1"/><c:w val="0.1"/><c:h val="0.05"/></c:manualLayout>"#,
        ] {
            assert_eq!(read(invalid), None, "{invalid}");
        }
    }
}
