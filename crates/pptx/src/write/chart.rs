//! Chart parts: a `c:chartSpace` with cached categories and values, and the workbook that holds
//! the chart data (what PowerPoint opens for Edit Data).
//!
//! - An unchanged chart keeps its original part, its workbook and the other parts it points at.
//! - An imported chart whose data still fits its original ranges ([`source`]) is written from the
//!   model with its original formulas. Its workbook is kept byte for byte when only the
//!   presentation changed (title, type, legend…); when the data changed, only the cells that
//!   changed are rewritten in it.
//! - Otherwise (a new chart, series or points added or removed…) both are written from the model,
//!   the workbook laid out where the part's formulas point.

use std::collections::BTreeMap;

use deckcraft_color::Rgba;
use deckcraft_model::chart::{
    AxisCrossing, AxisTicks, Chart, ChartType, DateAxis, ErrorBars, LabelParts, LabelPiece, LabelPos, Series, Trendline, TrendlineType, View3d,
};
use deckcraft_model::style::Fill;

use super::xlsx::{Edit, Value};
use crate::opc::{NS_A, NS_C, NS_R, PackageOut, RelsOut};

/// The Office 2016 chart namespace.
pub const NS_CX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
use crate::xml::{A, W};

/// Content type of an embedded `.xlsx` workbook.
pub const CT_XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const NS_SSML: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const CT_WORKBOOK: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const CT_WORKSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const CT_STYLES: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml";
/// Rows a worksheet can hold, header row excluded.
const MAX_ROWS: usize = 1_048_575;

/// Column letter for a 0-based index (A, B, … Z, AA…).
fn col(i: usize) -> String {
    let mut n = i + 1;
    let mut s = String::new();
    while n > 0 && s.len() < 4 {
        let r = (n - 1) % 26;
        s.insert(0, (b'A' + r as u8) as char);
        n = (n - 1) / 26;
    }
    s
}

fn fmt_num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 { format!("{}", v as i64) } else { format!("{v}") }
}

/// Columns (0-based) of one series in the data sheet. Data starts on row 2; the series name sits
/// on row 1 above its values.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cols {
    /// Categories (the innermost level), or X values for scatter and bubble charts.
    x: usize,
    /// Values.
    y: usize,
    /// Bubble sizes.
    size: Option<usize>,
}

fn is_xy(k: ChartType) -> bool {
    matches!(k, ChartType::Scatter | ChartType::Bubble)
}

/// X values of a scatter or bubble series (1, 2, 3… when it has none).
fn xs(s: &Series) -> Vec<Option<f64>> {
    if s.x_values.is_empty() { (1..=s.values.len()).map(|v| Some(v as f64)).collect() } else { s.x_values.clone() }
}

/// Bubble sizes (all 1 when the series has none).
fn sizes(s: &Series) -> Vec<Option<f64>> {
    if s.sizes.is_empty() { s.values.iter().map(|_| Some(1.0)).collect() } else { s.sizes.clone() }
}

/// Outer category levels written to the data sheet (columns before the innermost level).
fn outer_levels(c: &Chart) -> usize {
    if is_xy(c.kind) { 0 } else { c.category_levels.len() }
}

/// Where each series sits in the data sheet: categories (or shared X values) first, outer levels
/// of multi-level categories to the left of the innermost one, then one column per series: the
/// layout of a new chart's sheet in PowerPoint. Scatter series with different X values, and bubble
/// series, get columns of their own so no two series share cells.
fn layout(c: &Chart) -> Vec<Cols> {
    let n = c.series.len();
    let shared_x = c.series.windows(2).all(|w| match w {
        [a, b] => xs(a) == xs(b),
        _ => true,
    });
    match c.kind {
        ChartType::Scatter if shared_x => (0..n).map(|i| Cols { x: 0, y: i + 1, size: None }).collect(),
        ChartType::Scatter => (0..n).map(|i| Cols { x: 2 * i, y: 2 * i + 1, size: None }).collect(),
        ChartType::Bubble if shared_x => (0..n).map(|i| Cols { x: 0, y: 2 * i + 1, size: Some(2 * i + 2) }).collect(),
        ChartType::Bubble => (0..n).map(|i| Cols { x: 3 * i, y: 3 * i + 1, size: Some(3 * i + 2) }).collect(),
        _ => {
            let k = outer_levels(c);
            (0..n).map(|i| Cols { x: k, y: k + i + 1, size: None }).collect()
        }
    }
}

/// `Sheet1!$B$2:$B$5`: rows 2 to `last` of column `c`.
fn range(c: usize, last: usize) -> String {
    format!("Sheet1!${0}$2:${0}${last}", col(c))
}

/// The workbook formulas of one series in the chart part.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Refs {
    name: String,
    /// Categories, or X values.
    x: String,
    y: String,
    size: String,
}

/// Formulas into the workbook [`workbook_xlsx`] writes.
fn generated_refs(c: &Chart) -> Vec<Refs> {
    let outer = outer_levels(c);
    c.series
        .iter()
        .zip(layout(c))
        .map(|(s, k)| {
            let last = c.categories.len().max(s.values.len()).min(MAX_CACHE_POINTS) + 1;
            // Multi-level categories: every level, outermost first.
            let x = if outer > 0 { format!("Sheet1!$A$2:${}${last}", col(k.x)) } else { range(k.x, last) };
            Refs { name: format!("Sheet1!${}$1", col(k.y)), x, y: range(k.y, last), size: range(k.size.unwrap_or(k.y + 1), last) }
        })
        .collect()
}

/// The numbers of date categories (written as dates, see `cat_cache`); `None` for text ones.
fn date_categories(c: &Chart) -> Option<Vec<f64>> {
    c.category_format.as_deref().filter(|f| deckcraft_model::numfmt::is_date_format(f))?;
    c.categories.iter().map(|v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite())).collect()
}

/// An edited chart whose data still fits where its workbook holds it: the formulas of the
/// imported chart part, and the cells to update for the data that changed since (none when only
/// the title, type, legend or other options changed).
pub(crate) struct Source {
    pub refs: Vec<Refs>,
    pub edits: Vec<Edit>,
}

/// Cells of `formula` whose number changed.
fn number_edits(edits: &mut Vec<Edit>, formula: &str, now: &[Option<f64>], was: &[Option<f64>]) {
    for (index, (a, b)) in now.iter().zip(was).enumerate() {
        if a != b {
            let value = a.filter(|v| v.is_finite()).map_or(Value::Blank, Value::Number);
            edits.push(Edit { formula: formula.to_string(), index, value });
        }
    }
}

/// [`Source`] of a chart read from a PPTX. `None` when the data no longer fits the original
/// ranges: series or points added or removed, a category chart turned into a scatter or bubble
/// chart (or back), data the chart part held as literals rather than formulas, multi-level
/// categories. The chart then gets a workbook of its own, as a new chart does.
pub(crate) fn source(c: &Chart) -> Option<Source> {
    let src = c.source.as_ref()?;
    let xy = is_xy(c.kind);
    if src.xy != xy || src.series.len() != c.series.len() || (!xy && c.categories.len() != src.categories.len()) {
        return None;
    }
    let mut refs = vec![];
    let mut edits = vec![];
    for (s, o) in c.series.iter().zip(&src.series) {
        let r = Refs {
            name: o.name_ref.clone()?,
            x: o.categories_ref.clone()?,
            y: o.values_ref.clone()?,
            size: if c.kind == ChartType::Bubble { o.sizes_ref.clone()? } else { o.sizes_ref.clone().unwrap_or_default() },
        };
        if s.values.len() != o.values.len() {
            return None;
        }
        if s.name != o.name {
            edits.push(Edit { formula: r.name.clone(), index: 0, value: Value::Text(s.name.clone()) });
        }
        number_edits(&mut edits, &r.y, &s.values, &o.values);
        if xy {
            if s.x_values.len() != o.x_values.len() {
                return None;
            }
            number_edits(&mut edits, &r.x, &s.x_values, &o.x_values);
        }
        if c.kind == ChartType::Bubble {
            if s.sizes.len() != o.sizes.len() {
                return None;
            }
            number_edits(&mut edits, &r.size, &s.sizes, &o.sizes);
        }
        refs.push(r);
    }
    if !xy {
        let mut ranges: Vec<&str> = refs.iter().map(|r| r.x.as_str()).collect();
        ranges.sort_unstable();
        ranges.dedup();
        let dates = date_categories(c);
        for (index, (a, b)) in c.categories.iter().zip(&src.categories).enumerate() {
            if a != b {
                let value = match dates.as_ref().and_then(|d| d.get(index)) {
                    Some(v) => Value::Number(*v),
                    None => Value::Text(a.clone()),
                };
                for f in &ranges {
                    edits.push(Edit { formula: f.to_string(), index, value: value.clone() });
                }
            }
        }
    }
    Some(Source { refs, edits })
}

/// A date axis' time units (`c:baseTimeUnit` .. `c:minorTimeUnit`, CT_DateAx order); automatic ones
/// are left out.
fn date_units(w: &mut W, d: &DateAxis) {
    if let Some(u) = d.base_time_unit {
        w.val("c:baseTimeUnit", u.as_ooxml());
    }
    if let Some(v) = d.major_unit.filter(|v| v.is_finite() && *v > 0.0) {
        w.val("c:majorUnit", fmt_num(v));
    }
    if let Some(u) = d.major_time_unit {
        w.val("c:majorTimeUnit", u.as_ooxml());
    }
    if let Some(v) = d.minor_unit.filter(|v| v.is_finite() && *v > 0.0) {
        w.val("c:minorUnit", fmt_num(v));
    }
    if let Some(u) = d.minor_time_unit {
        w.val("c:minorTimeUnit", u.as_ooxml());
    }
}

fn simple_fill(w: &mut W, f: &Fill) {
    match f {
        Fill::None => w.empty0("a:noFill"),
        Fill::Solid { color } => super::dml::solid(w, color),
        Fill::Pattern(p) => {
            w.open("a:pattFill", A::new().a("prst", if p.preset.is_empty() { "pct5" } else { &p.preset }));
            w.open0("a:fgClr");
            super::dml::color(w, &p.fg);
            w.close("a:fgClr");
            w.open0("a:bgClr");
            super::dml::color(w, &p.bg);
            w.close("a:bgClr");
            w.close("a:pattFill");
        }
        Fill::Gradient(_) | Fill::Picture(_) | Fill::Group | Fill::Background => {
            if let Fill::Gradient(g) = f
                && let Some(s) = g.stops.first()
            {
                super::dml::solid(w, &s.color);
            }
        }
    }
}

fn sp_pr(w: &mut W, fill: Option<&Fill>, line: Option<&deckcraft_model::Line>) {
    if fill.is_none() && line.is_none() {
        return;
    }
    w.open0("c:spPr");
    if let Some(f) = fill {
        simple_fill(w, f);
    }
    if let Some(l) = line {
        w.open("a:ln", A::new().o("w", l.width.map(super::dml::emu_pos)));
        if let Some(f) = &l.fill {
            simple_fill(w, f);
        }
        super::dml::dash(w, l);
        w.close("a:ln");
    }
    w.close("c:spPr");
}

/// Where a rebuilt chart part registers the images of its picture fills: the exporter and the
/// chart part's relationships.
pub(crate) type Pictures<'a, 'b> = Option<(&'a mut super::Exp<'b>, &'a mut super::Out)>;

/// `c:spPr` of the chart or plot area: a picture fill is written as `a:blipFill` with an image
/// relationship of the chart part when `pics` can take one, as a shape's.
fn area_sp_pr(w: &mut W, fill: Option<&Fill>, line: Option<&deckcraft_model::Line>, pics: &mut Pictures<'_, '_>) {
    match (fill, pics.as_mut()) {
        (Some(Fill::Picture(pf)), Some((x, o))) => {
            w.open0("c:spPr");
            super::dml::blip_fill(w, x, o, "a:blipFill", pf);
            if let Some(l) = line {
                w.open("a:ln", A::new().o("w", l.width.map(super::dml::emu_pos)));
                if let Some(f) = &l.fill {
                    simple_fill(w, f);
                }
                super::dml::dash(w, l);
                w.close("a:ln");
            }
            w.close("c:spPr");
        }
        _ => sp_pr(w, fill, line),
    }
}

/// `a:defRPr` carrying the chart's text colour, where PowerPoint keeps it: the paragraph
/// defaults of a title's rich text and of every `c:txPr`. `a` holds its size and weight, if any.
fn def_rpr(w: &mut W, color: Option<&deckcraft_model::ColorRef>, a: A) {
    match color {
        Some(c) => {
            w.open("a:defRPr", a);
            super::dml::solid(w, c);
            w.close("a:defRPr");
        }
        None => w.empty("a:defRPr", a),
    }
}

/// The `sz` (hundredths of a point) and `b` of run properties.
fn run_attrs(a: A, size: Option<f64>, bold: Option<bool>) -> A {
    let sz = size.filter(|s| s.is_finite() && *s > 0.0).map(|s| (s.clamp(1.0, 400.0) * 100.0).round() as i64);
    a.o("sz", sz).b("b", bold)
}

/// The text colour to write: the chart's own, else for a chart without PowerPoint's implicit
/// defaults (`Chart::implicit_format` false) the colour it is drawn with, `tx1` at 65 % / +35 %,
/// so the saved file reads back and opens in PowerPoint with the text the user saw.
fn text_color(c: &Chart) -> Option<deckcraft_model::ColorRef> {
    use deckcraft_color::ColorTransform;
    c.text_color.clone().or_else(|| {
        (!c.implicit_format).then(|| {
            deckcraft_model::ColorRef::scheme(deckcraft_model::SchemeSlot::Tx1)
                .with(ColorTransform::LumMod(65000))
                .with(ColorTransform::LumOff(35000))
        })
    })
}

/// A gridline or axis line to write: the chart's own, else for a chart without PowerPoint's
/// implicit defaults the line it is drawn with (`modern`), so the saved file does not fall back
/// to those defaults on reading or in PowerPoint.
fn chart_line(c: &Chart, own: Option<&deckcraft_model::Line>, modern: Option<Rgba>) -> Option<deckcraft_model::Line> {
    use deckcraft_model::{ColorRef, Line};
    own.cloned().or_else(|| (!c.implicit_format).then(|| modern.map_or_else(Line::none, |col| Line::solid(ColorRef::rgb(col), 0.75))))
}

/// `c:txPr` with the chart's text colour (`text_color`) as the default run properties, on
/// the axes, the legend, the data labels and the chart itself, as PowerPoint writes it. Nothing
/// without a colour: the theme's default then applies on reading.
fn tx_pr(w: &mut W, c: &Chart) {
    tx_pr_sized(w, c, None);
}

/// [`tx_pr`] with a text size, written even without a colour (the whole chart's `c:txPr`).
fn tx_pr_sized(w: &mut W, c: &Chart, size: Option<f64>) {
    let color = text_color(c);
    if color.is_none() && size.is_none() {
        return;
    }
    w.open0("c:txPr");
    w.empty0("a:bodyPr");
    w.empty0("a:lstStyle");
    w.open0("a:p");
    w.open0("a:pPr");
    def_rpr(w, color.as_ref(), run_attrs(A::new(), size, None));
    w.close("a:pPr");
    w.empty("a:endParaRPr", A::new().a("lang", "en-US"));
    w.close("a:p");
    w.close("c:txPr");
}

/// The label size to write for a chart made here (`Chart::implicit_format` false): its own
/// `text_size`, which [`fill_drawn_text_sizes`] sets to the size it is drawn at. `None` for an
/// imported chart, whose text keeps the sizes its file gave (or none).
fn own_text_size(c: &Chart) -> Option<f64> {
    c.text_size.filter(|_| !c.implicit_format)
}

/// Gives a chart made here (`Chart::implicit_format` false) the text sizes it is drawn at in a
/// `w` × `h` pt frame where it sets none, as `render::chart` picks them: labels at the frame's
/// shorter side / 22 (7 to 18 pt), the title at 1.2 times the whole chart's text size, else
/// 18 pt. Without them PowerPoint draws the chart's text at 10 pt. A chart read from a file is
/// left as it is.
pub(crate) fn fill_drawn_text_sizes(c: &mut Chart, w: f64, h: f64) {
    if c.implicit_format {
        return;
    }
    if c.text_size.is_none() && c.style_text_sizes.labels().is_none() {
        let base = (h.min(w) / 22.0).clamp(7.0, 18.0);
        c.text_size = base.is_finite().then_some(base);
    }
    if c.title_size.is_none() && c.style_text_sizes.title.is_none() {
        c.title_size = Some(c.chart_text_size.filter(|s| s.is_finite()).map_or(18.0, |s| s * 1.2));
    }
}

fn axis_tx_pr(w: &mut W, c: &Chart, text: &deckcraft_model::chart::AxisLabelText) {
    if text == &deckcraft_model::chart::AxisLabelText::default() {
        tx_pr_sized(w, c, own_text_size(c));
        return;
    }
    text_tx_pr(w, c, text, c.text_size);
}

/// `c:txPr` from `text`, with `base_size` (points) when `text` has no size and the chart's text
/// colour when it has no colour.
fn text_tx_pr(w: &mut W, c: &Chart, text: &deckcraft_model::chart::AxisLabelText, base_size: Option<f64>) {
    w.open0("c:txPr");
    let mut a = A::new();
    if let Some(rot) = text.rotation.filter(|v| v.is_finite()) {
        a = a.a("rot", (rot.clamp(-90.0, 90.0) * 60_000.0).round() as i32);
    }
    w.empty("a:bodyPr", a);
    w.empty0("a:lstStyle");
    w.open0("a:p");
    w.open0("a:pPr");
    let mut a = A::new();
    if let Some(v) = text.bold {
        a = a.a("b", u8::from(v));
    }
    if let Some(v) = text.italic {
        a = a.a("i", u8::from(v));
    }
    if let Some(v) = text.size.or(base_size).filter(|v| v.is_finite()) {
        a = a.a("sz", (v.clamp(1.0, 400.0) * 100.0).round() as u32);
    }
    w.open("a:defRPr", a);
    if let Some(color) = text.color.clone().or_else(|| text_color(c)) {
        super::dml::solid(w, &color);
    }
    if let Some(face) = &text.typeface {
        w.empty("a:latin", A::new().a("typeface", face));
    }
    w.close("a:defRPr");
    w.close("a:pPr");
    w.empty0("a:endParaRPr");
    w.close("a:p");
    w.close("c:txPr");
}

/// `c:legendEntry` with the entry's own text size, weight and colour, or its deletion (the
/// schema takes `c:delete` or `c:txPr`, not both: a deleted entry has no text).
fn legend_entry(w: &mut W, e: &deckcraft_model::chart::LegendEntry) {
    w.open0("c:legendEntry");
    w.val("c:idx", e.idx);
    if e.deleted {
        w.val("c:delete", 1);
        w.close("c:legendEntry");
        return;
    }
    w.open0("c:txPr");
    w.empty0("a:bodyPr");
    w.empty0("a:lstStyle");
    w.open0("a:p");
    w.open0("a:pPr");
    let mut a = A::new();
    if let Some(sz) = e.size.filter(|v| v.is_finite() && *v > 0.0) {
        // 1 to 400 pt, as the reader takes it, so a size reads back as written.
        a = a.a("sz", ((sz * 100.0).round().clamp(100.0, 40_000.0) as u32).to_string());
    }
    if let Some(b) = e.bold {
        a = a.a("b", if b { "1" } else { "0" });
    }
    match &e.color {
        Some(c) => {
            w.open("a:defRPr", a);
            super::dml::solid(w, c);
            w.close("a:defRPr");
        }
        None => w.empty("a:defRPr", a),
    }
    w.close("a:pPr");
    w.empty("a:endParaRPr", A::new().a("lang", "en-US"));
    w.close("a:p");
    w.close("c:txPr");
    w.close("c:legendEntry");
}

/// Rich text in `color`, its runs and paragraph defaults at `size` and weight `bold` when set.
fn rich(w: &mut W, text: &str, color: Option<&deckcraft_model::ColorRef>, size: Option<f64>, (bold, italic): (Option<bool>, Option<bool>)) {
    w.open0("c:tx");
    w.open0("c:rich");
    w.empty0("a:bodyPr");
    w.empty0("a:lstStyle");
    let props = color.is_some() || size.is_some() || bold.is_some() || italic.is_some();
    for line in text.split('\n') {
        w.open0("a:p");
        if props {
            w.open0("a:pPr");
            def_rpr(w, color, run_attrs(A::new(), size, bold).b("i", italic));
            w.close("a:pPr");
        }
        w.open0("a:r");
        if props {
            w.open("a:rPr", run_attrs(A::new().a("lang", "en-US"), size, bold).b("i", italic));
            if let Some(c) = color {
                super::dml::solid(w, c);
            }
            w.close("a:rPr");
        }
        w.elt("a:t", line);
        w.close("a:r");
        w.close("a:p");
    }
    w.close("c:rich");
    w.close("c:tx");
}

/// An axis title in the chart's text colour.
fn title(w: &mut W, text: &str, c: &Chart) {
    title_sized(w, text, text_color(c).as_ref(), None, (None, None), None);
}

/// A title in `color`, at `size` and weight `bold` when set, placed at `position` when given (the
/// chart's own title).
fn title_sized(
    w: &mut W,
    text: &str,
    color: Option<&deckcraft_model::ColorRef>,
    size: Option<f64>,
    style: (Option<bool>, Option<bool>),
    position: Option<(f64, f64)>,
) {
    w.open0("c:title");
    rich(w, text, color, size, style);
    title_layout_xml(w, position);
    w.val("c:overlay", 0);
    w.close("c:title");
}

/// A chart title whose runs differ in style (`Chart::title_runs`): one `a:p` per paragraph and one
/// `a:r` per run with its own `b`, `i` and `sz`, all in `color`. The title's own size and weight go
/// in its `c:txPr`, for runs that set none.
fn title_runs(w: &mut W, c: &Chart, color: Option<&deckcraft_model::ColorRef>) {
    w.open0("c:title");
    w.open0("c:tx");
    w.open0("c:rich");
    w.empty0("a:bodyPr");
    w.empty0("a:lstStyle");
    let mut open = false;
    for (i, r) in c.title_runs.iter().enumerate() {
        if i == 0 || r.new_paragraph {
            if open {
                w.close("a:p");
            }
            w.open0("a:p");
            if color.is_some() {
                w.open0("a:pPr");
                def_rpr(w, color, A::new());
                w.close("a:pPr");
            }
            open = true;
        }
        for (j, part) in r.text.split('\n').enumerate() {
            if j > 0 {
                w.empty0("a:br");
            }
            if part.is_empty() {
                continue;
            }
            w.open0("a:r");
            w.open("a:rPr", run_attrs(A::new().a("lang", "en-US"), r.size, r.bold).b("i", r.italic));
            if let Some(c) = color {
                super::dml::solid(w, c);
            }
            w.close("a:rPr");
            w.elt("a:t", part);
            w.close("a:r");
        }
    }
    if open {
        w.close("a:p");
    }
    w.close("c:rich");
    w.close("c:tx");
    title_layout_xml(w, c.title_position);
    w.val("c:overlay", 0);
    if c.title_size.is_some() || c.title_bold.is_some() || c.title_italic.is_some() {
        w.open0("c:txPr");
        w.empty0("a:bodyPr");
        w.empty0("a:lstStyle");
        w.open0("a:p");
        w.open0("a:pPr");
        def_rpr(w, None, run_attrs(A::new(), c.title_size, c.title_bold).b("i", c.title_italic));
        w.close("a:pPr");
        w.empty("a:endParaRPr", A::new().a("lang", "en-US"));
        w.close("a:p");
        w.close("c:txPr");
    }
    w.close("c:title");
}

/// A chart title's `c:layout` when it is placed by hand: its left and top in edge mode as fractions
/// of the chart frame (ECMA-376 Part 1, 21.2.2.95); nothing for an automatic title.
fn title_layout_xml(w: &mut W, position: Option<(f64, f64)>) {
    let Some((x, y)) = position.filter(|(x, y)| x.is_finite() && y.is_finite()) else { return };
    w.open0("c:layout");
    w.open0("c:manualLayout");
    w.val("c:xMode", "edge");
    w.val("c:yMode", "edge");
    w.val("c:x", fmt_num(x.clamp(0.0, 1.0)));
    w.val("c:y", fmt_num(y.clamp(0.0, 1.0)));
    w.close("c:manualLayout");
    w.close("c:layout");
}

/// Points one cache writes. Excel and PowerPoint hold 32,000 points per series, so this is far
/// above any chart they make; a longer vector is cut here with a warning, not refused.
const MAX_CACHE_POINTS: usize = 1_000_000;

/// `vals` cut to [`MAX_CACHE_POINTS`].
fn capped<T>(vals: &[T]) -> &[T] {
    if vals.len() > MAX_CACHE_POINTS {
        log::warn!("pptx: chart data cache cut from {} to {MAX_CACHE_POINTS} points", vals.len());
    }
    &vals[..vals.len().min(MAX_CACHE_POINTS)]
}

fn str_cache(w: &mut W, f: &str, vals: &[String]) {
    let vals = capped(vals);
    w.open0("c:strRef");
    w.elt("c:f", f);
    w.open0("c:strCache");
    w.val("c:ptCount", vals.len());
    for (i, v) in vals.iter().enumerate() {
        w.open("c:pt", A::new().a("idx", i));
        w.elt("c:v", v);
        w.close("c:pt");
    }
    w.close("c:strCache");
    w.close("c:strRef");
}

/// The categories: every level when there are outer levels, else numbers with their date
/// format when they are dates, else text.
fn cat_cache(w: &mut W, f: &str, c: &Chart) {
    if !c.category_levels.is_empty() {
        multi_level_cache(w, f, c);
        return;
    }
    let code = c.category_format.as_deref().filter(|f| deckcraft_model::numfmt::is_date_format(f));
    let nums: Option<Vec<f64>> = c.categories.iter().map(|v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite())).collect();
    let (Some(code), Some(nums)) = (code, nums) else {
        str_cache(w, f, &c.categories);
        return;
    };
    w.open0("c:numRef");
    w.elt("c:f", f);
    w.open0("c:numCache");
    w.elt("c:formatCode", code);
    w.val("c:ptCount", nums.len());
    for (i, v) in nums.iter().enumerate() {
        w.open("c:pt", A::new().a("idx", i));
        w.elt("c:v", &fmt_num(*v));
        w.close("c:pt");
    }
    w.close("c:numCache");
    w.close("c:numRef");
}

/// Multi-level categories (`c:multiLvlStrRef`, ECMA-376 Part 1 §21.2.2.102): one `c:lvl` per
/// level, the leaves first, then each outer level with a point only where a group starts.
fn multi_level_cache(w: &mut W, f: &str, c: &Chart) {
    let n = c.categories.len();
    w.open0("c:multiLvlStrRef");
    w.elt("c:f", f);
    w.open0("c:multiLvlStrCache");
    w.val("c:ptCount", n);
    w.open0("c:lvl");
    for (i, v) in c.categories.iter().enumerate() {
        w.open("c:pt", A::new().a("idx", i));
        w.elt("c:v", v);
        w.close("c:pt");
    }
    w.close("c:lvl");
    for lv in &c.category_levels {
        w.open0("c:lvl");
        for (i, v) in lv.iter().enumerate().take(n).filter(|(_, v)| !v.trim().is_empty()) {
            w.open("c:pt", A::new().a("idx", i));
            w.elt("c:v", v);
            w.close("c:pt");
        }
        w.close("c:lvl");
    }
    w.close("c:multiLvlStrCache");
    w.close("c:multiLvlStrRef");
}

/// A number cache; `formats` are points' own number formats (`c:pt/@formatCode`) by index.
fn num_cache(w: &mut W, f: &str, vals: &[Option<f64>], formats: &[(usize, String)]) {
    let vals = capped(vals);
    w.open0("c:numRef");
    w.elt("c:f", f);
    w.open0("c:numCache");
    w.elt("c:formatCode", "General");
    w.val("c:ptCount", vals.len());
    for (i, v) in vals.iter().enumerate() {
        if let Some(v) = v.filter(|v| v.is_finite()) {
            let mut a = A::new().a("idx", i);
            if let Some((_, code)) = formats.iter().find(|(p, code)| *p == i && !code.is_empty()) {
                a = a.a("formatCode", code);
            }
            w.open("c:pt", a);
            w.elt("c:v", &fmt_num(v));
            w.close("c:pt");
        }
    }
    w.close("c:numCache");
    w.close("c:numRef");
}

/// Numbers written into the chart itself (`c:numLit`), with no worksheet range behind them.
fn num_lit(w: &mut W, vals: &[Option<f64>]) {
    let vals = capped(vals);
    w.open0("c:numLit");
    w.val("c:ptCount", vals.len());
    for (i, v) in vals.iter().enumerate() {
        if let Some(v) = v.filter(|v| v.is_finite()) {
            w.open("c:pt", A::new().a("idx", i));
            w.elt("c:v", &fmt_num(v));
            w.close("c:pt");
        }
    }
    w.close("c:numLit");
}

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Bar,
    Line,
    Area,
    Pie,
    Doughnut,
    Scatter,
    Radar,
    Bubble,
    Stock,
    Surface,
}

fn group_of(k: ChartType) -> Group {
    match k {
        ChartType::Line | ChartType::LineMarkers | ChartType::StackedLine | ChartType::PercentLine => Group::Line,
        ChartType::Stock => Group::Stock,
        ChartType::Area | ChartType::StackedArea | ChartType::PercentArea => Group::Area,
        ChartType::Surface => Group::Surface,
        ChartType::Pie => Group::Pie,
        ChartType::Doughnut | ChartType::Sunburst => Group::Doughnut,
        ChartType::Scatter => Group::Scatter,
        ChartType::Bubble => Group::Bubble,
        ChartType::Radar | ChartType::RadarMarkers | ChartType::FilledRadar => Group::Radar,
        _ => Group::Bar,
    }
}

fn error_bars(w: &mut W, e: &ErrorBars, g: Group) {
    let word = |v: &str, ok: &[&'static str], d: &'static str| ok.iter().copied().find(|o| *o == v).unwrap_or(d);
    w.open0("c:errBars");
    if matches!(g, Group::Scatter | Group::Bubble) {
        w.val("c:errDir", "y");
    }
    w.val("c:errBarType", word(&e.bar_type, &["both", "plus", "minus"], "both"));
    let vt = word(&e.val_type, &["fixedVal", "percentage", "stdDev", "stdErr", "cust"], "fixedVal");
    w.val("c:errValType", vt);
    w.val("c:noEndCap", if e.end_cap { 0 } else { 1 });
    if vt == "cust" {
        w.open0("c:plus");
        num_lit(w, &e.plus);
        w.close("c:plus");
        w.open0("c:minus");
        num_lit(w, &e.minus);
        w.close("c:minus");
    } else if e.value.is_finite() {
        w.val("c:val", fmt_num(e.value));
    }
    w.close("c:errBars");
}

/// Write marker children in CT_Marker order.
fn marker(w: &mut W, symbol: Option<&str>, size: Option<f64>, fill: Option<&Fill>, line: Option<&deckcraft_model::Line>) {
    w.open0("c:marker");
    if let Some(symbol) = symbol.filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric())) {
        w.val("c:symbol", symbol);
    }
    if let Some(size) = size.filter(|v| v.is_finite()) {
        w.val("c:size", size.clamp(2.0, 72.0).round() as u8);
    }
    sp_pr(w, fill, line);
    w.close("c:marker");
}

/// Per-point markers, fills and slice offsets share one `c:dPt`, in CT_DPt order.
fn point_fills(w: &mut W, s: &Series, g: Group) {
    let pie = matches!(g, Group::Pie | Group::Doughnut);
    let mut indices: std::collections::BTreeSet<usize> = s.point_fills.iter().take(1000).map(|(i, _)| *i).collect();
    indices.extend(s.point_markers.iter().take(1000).map(|(i, _)| *i));
    if pie {
        indices.extend(s.point_explosion.iter().take(1000).map(|(i, _)| *i));
    }
    for idx in indices.into_iter().take(1000) {
        w.open0("c:dPt");
        w.val("c:idx", idx);
        if g == Group::Bar {
            w.val("c:invertIfNegative", 0);
        }
        if let Some((_, m)) = s.point_markers.iter().find(|(i, _)| *i == idx) {
            marker(w, m.symbol.as_deref(), m.size, m.fill.as_ref(), m.line.as_ref());
        }
        if pie {
            w.val("c:bubble3D", 0);
            if let Some((_, e)) = s.point_explosion.iter().find(|(i, _)| *i == idx) {
                w.val("c:explosion", (*e).min(400));
            }
        }
        let fill = s.point_fills.iter().find(|(i, _)| *i == idx).map(|(_, f)| f);
        sp_pr(w, fill, None);
        w.close("c:dPt");
    }
}

/// Data points (categories and values counted per series) one chart group writes to its caches.
const MAX_EXPORT_POINTS: usize = 4_000_000;

/// The chart group a series is written into: its kind, element (`c:barChart`, ...) and whether it stacks.
#[derive(Clone, Copy)]
struct GroupTag<'a> {
    g: Group,
    tag: &'a str,
    stacked: bool,
}

/// `trend`: the group allows `c:trendline` (see `trendlines_allowed`).
fn series(w: &mut W, c: &Chart, s: &Series, (i, r): (usize, &Refs), kind: ChartType, gt: GroupTag, trend: bool) {
    let g = gt.g;
    w.open0("c:ser");
    w.val("c:idx", i);
    w.val("c:order", i);
    w.open0("c:tx");
    str_cache(w, &r.name, std::slice::from_ref(&s.name));
    w.close("c:tx");
    if g == Group::Stock && s.line.is_none() {
        // A stock chart's series are points joined by the high-low lines, not lines of their own.
        w.open0("c:spPr");
        w.open("a:ln", A::new().a("w", 19050));
        w.empty0("a:noFill");
        w.close("a:ln");
        w.close("c:spPr");
    } else {
        sp_pr(w, s.fill.as_ref(), s.line.as_ref());
    }
    if g == Group::Stock {
        // High-low-close: the close is a dash on the high-low line; with up/down bars (or a set
        // marker) the series keep their own.
        let close = !c.up_down_bars && i + 1 == c.series.len() && c.series.len() == 3;
        let sym = s.marker.as_deref().filter(|m| !m.is_empty() && m.chars().all(|ch| ch.is_ascii_alphanumeric())).unwrap_or(if close {
            "dash"
        } else {
            "none"
        });
        w.open0("c:marker");
        w.val("c:symbol", sym);
        if let Some(size) = s.marker_size.filter(|v| v.is_finite()) {
            w.val("c:size", size.clamp(2.0, 72.0).round() as u8);
        } else if sym != "none" {
            w.val("c:size", 7);
        }
        w.close("c:marker");
    }
    if g == Group::Bar {
        w.val("c:invertIfNegative", 0);
    }
    if matches!(g, Group::Line | Group::Scatter | Group::Radar) {
        let sym = match (&s.marker, kind) {
            (Some(m), _) if !m.is_empty() => Some(m.as_str()),
            (_, ChartType::LineMarkers | ChartType::RadarMarkers) => None,
            (_, ChartType::Scatter) => None,
            _ => Some("none"),
        };
        let sym = sym.filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric()));
        let size = s.marker_size.filter(|v| v.is_finite());
        if sym.is_some() || size.is_some() || s.marker_fill.is_some() || s.marker_line.is_some() {
            marker(w, sym, size, s.marker_fill.as_ref(), s.marker_line.as_ref());
        }
    }
    if matches!(g, Group::Pie | Group::Doughnut)
        && let Some(e) = s.explosion
    {
        w.val("c:explosion", e.min(400));
    }
    // CT_SurfaceSer has no points, labels, trendlines or error bars: tx, spPr, cat and val.
    let surface = g == Group::Surface;
    if !surface {
        point_fills(w, s, g);
        if let Some(d) = s.data_labels {
            data_labels(w, c, d, s.label_parts.as_ref(), Some((s, gt)));
        } else if (s.label_parts.is_some() && s.label_parts != c.label_parts)
            || s.label_pos.is_some()
            || !s.point_labels.is_empty()
            || s.label_text != deckcraft_model::chart::AxisLabelText::default()
        {
            data_labels(w, c, c.series_data_labels(s), s.label_parts.as_ref(), Some((s, gt)));
        }
    }
    // After labels, before the category and value caches (ECMA-376 series content order).
    if trend {
        for t in s.trendlines.iter().take(16) {
            trendline(w, t);
        }
    }
    if let Some(e) = s.error_bars.as_ref().filter(|_| !surface) {
        error_bars(w, e, g);
    }
    if matches!(g, Group::Scatter | Group::Bubble) {
        w.open0("c:xVal");
        num_cache(w, &r.x, &xs(s), &[]);
        w.close("c:xVal");
        w.open0("c:yVal");
        num_cache(w, &r.y, &s.values, &s.point_formats);
        w.close("c:yVal");
        if g == Group::Bubble {
            w.open0("c:bubbleSize");
            num_cache(w, &r.size, &sizes(s), &[]);
            w.close("c:bubbleSize");
            w.val("c:bubble3D", 0);
        } else {
            w.val("c:smooth", if s.smooth { 1 } else { 0 });
        }
    } else {
        w.open0("c:cat");
        cat_cache(w, &r.x, c);
        w.close("c:cat");
        w.open0("c:val");
        num_cache(w, &r.y, &s.values, &s.point_formats);
        w.close("c:val");
        if g == Group::Line {
            w.val("c:smooth", if s.smooth { 1 } else { 0 });
        }
    }
    w.close("c:ser");
}

fn trend_num(v: Option<f64>) -> Option<f64> {
    v.filter(|v| v.is_finite() && v.abs() <= 1.0e12)
}

fn trend_name(s: &str) -> Option<String> {
    let cleaned: String =
        s.chars().filter(|c| matches!(c, '\t' | '\n' | '\r') || (*c >= ' ' && *c != '\u{FFFE}' && *c != '\u{FFFF}')).take(255).collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() { None } else { Some(cleaned.to_string()) }
}

fn trendline(w: &mut W, t: &Trendline) {
    w.open0("c:trendline");
    if let Some(name) = t.name.as_deref().and_then(trend_name) {
        w.elt("c:name", &name);
    }
    w.val("c:trendlineType", t.kind.xml());
    // PowerPoint requires `c:order` on a polynomial trendline and `c:period` on a moving average
    // ([MS-OI29500] 2.1.1510 b, 2.1.1515 b); a missing one is written as 2, the value drawn.
    if t.kind == TrendlineType::Poly {
        w.val("c:order", t.order.unwrap_or(2).clamp(2, 6));
    }
    if t.kind == TrendlineType::MovingAvg {
        w.val("c:period", t.period.unwrap_or(2).clamp(2, 255));
    }
    if let Some(v) = trend_num(t.forward) {
        w.val("c:forward", fmt_num(v));
    }
    if let Some(v) = trend_num(t.backward) {
        w.val("c:backward", fmt_num(v));
    }
    if let Some(v) = trend_num(t.intercept) {
        w.val("c:intercept", fmt_num(v));
    }
    if t.disp_r_sqr {
        w.val("c:dispRSqr", 1);
    }
    if t.disp_eq {
        w.val("c:dispEq", 1);
    }
    w.close("c:trendline");
}

/// `c:dLbls`: the value alone, or the parts `parts` names (with its separator), when `show`; with
/// the series' label position (`c:dLblPos`) and per-point overrides (`c:dLbl`) when `ser` has them.
/// A position the series' chart group does not accept is left out ([`label_pos_allowed`]).
fn data_labels(w: &mut W, c: &Chart, show: bool, parts: Option<&LabelParts>, ser: Option<(&Series, GroupTag)>) {
    let gt = ser.map(|(_, gt)| gt);
    let ser = ser.map(|(s, _)| s);
    let pos_ok = |pos: LabelPos| gt.is_some_and(|gt| label_pos_allowed(gt.tag, gt.stacked, pos));
    let value_only = LabelParts { value: true, ..Default::default() };
    let p = parts.unwrap_or(&value_only);
    w.open0("c:dLbls");
    if let Some(ser) = ser {
        let mut seen = std::collections::HashSet::new();
        for (i, l) in &ser.point_labels {
            if !seen.insert(*i) {
                continue;
            }
            w.open0("c:dLbl");
            w.val("c:idx", i);
            if l.deleted {
                w.val("c:delete", 1);
            } else {
                if let Some([x, y]) = l.offset.filter(|o| o.iter().all(|v| v.is_finite())) {
                    w.open0("c:layout");
                    w.open0("c:manualLayout");
                    w.val("c:x", fmt_num(x));
                    w.val("c:y", fmt_num(y));
                    w.close("c:manualLayout");
                    w.close("c:layout");
                }
                label_own_text(w, *i, &l.text);
                if let Some(pos) = l.pos.filter(|p| pos_ok(*p)) {
                    w.val("c:dLblPos", label_pos_val(pos));
                }
                label_flags(w, show, p);
            }
            w.close("c:dLbl");
        }
    }
    match ser.map(|s| &s.label_text).filter(|t| **t != deckcraft_model::chart::AxisLabelText::default()) {
        // The labels' own text properties, before the position and flags (CT_DLbls order).
        Some(text) => text_tx_pr(w, c, text, None),
        None => tx_pr(w, c),
    }
    if let Some(pos) = ser.and_then(|s| s.label_pos).filter(|p| pos_ok(*p)) {
        w.val("c:dLblPos", label_pos_val(pos));
    }
    label_flags(w, show, p);
    w.close("c:dLbls");
}

/// A point label's own text, `c:tx/c:rich` (ECMA-376 Part 1 §21.2.2.215): one `a:p` per
/// paragraph, `a:r` per text piece and `a:fld` per field. Nothing when `text` is empty.
fn label_own_text(w: &mut W, point: usize, text: &[LabelPiece]) {
    if text.is_empty() {
        return;
    }
    w.open0("c:tx");
    w.open0("c:rich");
    w.empty0("a:bodyPr");
    w.empty0("a:lstStyle");
    w.open0("a:p");
    for (n, piece) in text.iter().enumerate() {
        match piece {
            LabelPiece::Text(t) => {
                for (k, line) in t.split('\n').enumerate() {
                    if k > 0 {
                        w.close("a:p");
                        w.open0("a:p");
                    }
                    if !line.is_empty() {
                        w.open0("a:r");
                        w.elt("a:t", line);
                        w.close("a:r");
                    }
                }
            }
            LabelPiece::Field { kind, cached } => {
                // A stable id per field, from the point and piece index.
                let id = format!("{{6C1D0B2A-{:04X}-4000-8000-{:012X}}}", n & 0xFFFF, point as u64 & 0xFFFF_FFFF_FFFF);
                w.open("a:fld", A::new().a("id", id).a("type", kind));
                w.elt("a:t", cached);
                w.close("a:fld");
            }
        }
    }
    w.close("a:p");
    w.close("c:rich");
    w.close("c:tx");
}

/// The show flags of a `c:dLbls` or `c:dLbl`, then its separator.
fn label_flags(w: &mut W, show: bool, p: &LabelParts) {
    for (n, v) in [
        ("c:showLegendKey", false),
        ("c:showVal", show && p.value),
        ("c:showCatName", show && p.category),
        ("c:showSerName", show && p.series_name),
        ("c:showPercent", show && p.percent),
        ("c:showBubbleSize", false),
    ] {
        w.val(n, if v { 1 } else { 0 });
    }
    if show && let Some(sep) = &p.separator {
        w.elt("c:separator", sep);
    }
}

/// Whether PowerPoint accepts `c:dLblPos` value `pos` on a series' labels in chart group element
/// `tag` (`stacked`: the bar grouping is stacked or percent-stacked), per [MS-OI29500] 2.1.1456 a.
/// Area, 3-D area, 3-D bar, doughnut, 3-D line and radar groups take no position at all.
fn label_pos_allowed(tag: &str, stacked: bool, pos: LabelPos) -> bool {
    use LabelPos as P;
    match tag {
        "c:pieChart" | "c:pie3DChart" | "c:ofPieChart" => matches!(pos, P::BestFit | P::OutEnd | P::InEnd | P::Center),
        "c:barChart" if stacked => matches!(pos, P::InBase | P::InEnd | P::Center),
        "c:barChart" => matches!(pos, P::InBase | P::InEnd | P::OutEnd | P::Center),
        "c:lineChart" | "c:scatterChart" | "c:bubbleChart" | "c:stockChart" => matches!(pos, P::Left | P::Right | P::Bottom | P::Top | P::Center),
        _ => false,
    }
}

/// `ST_DLblPos` (ECMA-376 Part 1 §21.2.3.11).
fn label_pos_val(p: LabelPos) -> &'static str {
    match p {
        LabelPos::BestFit => "bestFit",
        LabelPos::Bottom => "b",
        LabelPos::Center => "ctr",
        LabelPos::InBase => "inBase",
        LabelPos::InEnd => "inEnd",
        LabelPos::Left => "l",
        LabelPos::OutEnd => "outEnd",
        LabelPos::Right => "r",
        LabelPos::Top => "t",
    }
}

/// `c:majorGridlines` or `c:minorGridlines` when shown, with the file's own line if it had one.
fn gridlines(w: &mut W, tag: &str, shown: bool, line: Option<&deckcraft_model::Line>) {
    if !shown {
        return;
    }
    match line {
        Some(l) => {
            w.open0(tag);
            sp_pr(w, None, Some(l));
            w.close(tag);
        }
        None => w.empty0(tag),
    }
}

/// The category (or X value) axis' own gridlines, right after its `c:axPos` (CT_CatAx, CT_ValAx).
fn cat_gridlines(w: &mut W, c: &Chart) {
    let grid = chart_line(c, c.cat_gridline_line.as_ref(), Some(Rgba::rgb(0xD9, 0xD9, 0xD9)));
    gridlines(w, "c:majorGridlines", c.cat_gridlines, grid.as_ref());
    let minor = chart_line(c, c.cat_minor_gridline_line.as_ref(), Some(Rgba::rgb(0xF2, 0xF2, 0xF2)));
    gridlines(w, "c:minorGridlines", c.cat_minor_gridlines, minor.as_ref());
}

const AX_CAT: u32 = 50_001;
const AX_VAL: u32 = 50_002;
const AX_SER: u32 = 50_003;
/// The secondary axis pair of a combo chart.
const AX_CAT2: u32 = 50_004;
const AX_VAL2: u32 = 50_005;

/// The 3-D view the chart is written with: a chart of column, bar or area series alone, or a pie,
/// that has one.
fn view3d(c: &Chart) -> Option<&View3d> {
    c.view3d.as_ref().filter(|_| is_bars(c.kind) || is_areas(c.kind) || c.kind == ChartType::Pie)
}

fn is_bars(k: ChartType) -> bool {
    matches!(
        k,
        ChartType::Column | ChartType::StackedColumn | ChartType::PercentColumn | ChartType::Bar | ChartType::StackedBar | ChartType::PercentBar
    )
}

fn is_areas(k: ChartType) -> bool {
    matches!(k, ChartType::Area | ChartType::StackedArea | ChartType::PercentArea)
}

/// The 3-D view of a chart of column or bar series alone.
fn bar_view3d(c: &Chart) -> Option<&View3d> {
    view3d(c).filter(|_| is_bars(c.kind))
}

/// The 3-D view of a chart of area series alone (`c:area3DChart`).
fn area_view3d(c: &Chart) -> Option<&View3d> {
    view3d(c).filter(|_| is_areas(c.kind))
}

/// Whether a 3-D chart puts each series in its own depth row (`c:grouping val="standard"`).
fn series_rows(c: &Chart) -> bool {
    (bar_view3d(c).is_some_and(|v| v.series_rows) || area_view3d(c).is_some()) && !c.kind.stacked()
}

/// `c:view3D` (ECMA-376 §21.2.2.228).
fn view3d_xml(w: &mut W, v: &View3d) {
    let int = |x: f64, lo: f64, hi: f64| if x.is_finite() { x.clamp(lo, hi).round() as i64 } else { lo as i64 };
    w.open0("c:view3D");
    w.val("c:rotX", int(v.rot_x, -90.0, 90.0));
    w.val("c:rotY", int(v.rot_y, 0.0, 360.0));
    w.val("c:depthPercent", int(v.depth_percent, 20.0, 2000.0));
    w.val("c:rAngAx", u8::from(v.right_angle_axes));
    w.val("c:perspective", int(v.perspective, 0.0, 240.0));
    w.close("c:view3D");
}

/// A 3-D chart's series axis (`c:serAx`, §21.2.2.175), labelling its depth rows.
fn series_axis(w: &mut W, c: &Chart) {
    w.open0("c:serAx");
    w.val("c:axId", AX_SER);
    w.open0("c:scaling");
    w.val("c:orientation", "minMax");
    w.close("c:scaling");
    w.val("c:delete", 0);
    w.val("c:axPos", "b");
    w.val("c:majorTickMark", "none");
    w.val("c:minorTickMark", "none");
    w.val("c:tickLblPos", if c.series_axis_hidden { "none" } else { "nextTo" });
    tx_pr(w, c);
    w.val("c:crossAx", AX_VAL);
    w.val("c:crosses", "autoZero");
    w.close("c:serAx");
}

/// `c:crosses` (§21.2.2.33) or `c:crossesAt` (§21.2.2.34): where an axis meets its `c:crossAx`.
fn crosses(w: &mut W, x: AxisCrossing) {
    match x {
        AxisCrossing::At(v) if v.is_finite() => w.val("c:crossesAt", fmt_num(v)),
        AxisCrossing::Min => w.val("c:crosses", "min"),
        AxisCrossing::Max => w.val("c:crosses", "max"),
        _ => w.val("c:crosses", "autoZero"),
    }
}

/// An axis' `c:majorTickMark` and `c:minorTickMark` (after `c:numFmt`, before `c:tickLblPos`):
/// the chart's own when it has them, else `major` and no minor ticks.
fn tick_marks(w: &mut W, ticks: Option<AxisTicks>, major: &str) {
    match ticks {
        Some(t) => {
            w.val("c:majorTickMark", t.major.to_ooxml());
            w.val("c:minorTickMark", t.minor.to_ooxml());
        }
        None => {
            w.val("c:majorTickMark", major);
            w.val("c:minorTickMark", "none");
        }
    }
}

/// The primary axis pair for group `g`. With `bare_format`, a value axis without a number format of
/// its own writes no `c:numFmt` (it is optional in CT_ValAx), so that it reads back without one.
fn axes(w: &mut W, c: &Chart, g: Group, bare_format: bool) {
    let horizontal = c.kind.horizontal() && g == Group::Bar;
    let (cat_pos, val_pos) = if horizontal { ("l", "b") } else { ("b", "l") };
    if g == Group::Scatter || g == Group::Bubble {
        w.open0("c:valAx");
        w.val("c:axId", AX_CAT);
        w.open0("c:scaling");
        w.val("c:orientation", "minMax");
        w.close("c:scaling");
        w.val("c:delete", u8::from(c.x_hidden));
        w.val("c:axPos", "b");
        cat_gridlines(w, c);
        if let Some(t) = &c.axis_titles.0 {
            title(w, t, c);
        }
        w.empty("c:numFmt", A::new().a("formatCode", "General").a("sourceLinked", 1));
        tick_marks(w, c.cat_ticks, "out");
        w.val("c:tickLblPos", if c.x_hidden { "none" } else { "nextTo" });
        sp_pr(w, None, chart_line(c, c.cat_axis_line.as_ref(), Some(Rgba::rgb(0xBF, 0xBF, 0xBF))).as_ref());
        axis_tx_pr(w, c, &c.cat_label_text);
        w.val("c:crossAx", AX_VAL);
        crosses(w, c.cat_crosses);
        w.val("c:crossBetween", "midCat");
        w.close("c:valAx");
    } else {
        // A date axis (CT_DateAx) shares the category axis' leading children but has no `c:lblAlgn`
        // or `c:noMultiLvlLbl`, and ends with its time units.
        let tag = if c.cat_date_axis.is_some() { "c:dateAx" } else { "c:catAx" };
        w.open0(tag);
        w.val("c:axId", AX_CAT);
        w.open0("c:scaling");
        w.val("c:orientation", if c.cat_reversed { "maxMin" } else { "minMax" });
        w.close("c:scaling");
        w.val("c:delete", 0);
        w.val("c:axPos", cat_pos);
        cat_gridlines(w, c);
        if let Some(t) = &c.axis_titles.0 {
            title(w, t, c);
        }
        w.empty("c:numFmt", A::new().a("formatCode", "General").a("sourceLinked", 1));
        tick_marks(w, c.cat_ticks, "none");
        w.val("c:tickLblPos", if c.x_hidden { "none" } else { "nextTo" });
        sp_pr(w, None, chart_line(c, c.cat_axis_line.as_ref(), Some(Rgba::rgb(0xBF, 0xBF, 0xBF))).as_ref());
        axis_tx_pr(w, c, &c.cat_label_text);
        w.val("c:crossAx", AX_VAL);
        crosses(w, c.cat_crosses);
        if let Some(d) = &c.cat_date_axis {
            w.val("c:auto", u8::from(d.auto.unwrap_or(true)));
            w.val("c:lblOffset", d.lbl_offset.unwrap_or(100));
            date_units(w, d);
        } else {
            w.val("c:auto", 1);
            w.val("c:lblAlgn", "ctr");
            w.val("c:lblOffset", c.cat_label_offset.unwrap_or(100));
            if let Some(n) = c.cat_label_skip {
                w.val("c:tickLblSkip", n.clamp(1, 31999));
            }
            if let Some(n) = c.cat_mark_skip {
                w.val("c:tickMarkSkip", n.clamp(1, 31999));
            }
            w.val("c:noMultiLvlLbl", u8::from(c.no_multi_level_labels));
        }
        w.close(tag);
    }
    w.open0("c:valAx");
    w.val("c:axId", AX_VAL);
    w.open0("c:scaling");
    if let Some(b) = c.y_log_base {
        w.val("c:logBase", fmt_num(b));
    }
    w.val("c:orientation", if c.y_reversed { "maxMin" } else { "minMax" });
    if let Some(m) = c.y_max.filter(|v| v.is_finite()) {
        w.val("c:max", fmt_num(m));
    }
    if let Some(m) = c.y_min.filter(|v| v.is_finite()) {
        w.val("c:min", fmt_num(m));
    }
    w.close("c:scaling");
    w.val("c:delete", u8::from(c.y_hidden));
    w.val("c:axPos", val_pos);
    let grid = chart_line(c, c.gridline_line.as_ref(), Some(Rgba::rgb(0xD9, 0xD9, 0xD9)));
    gridlines(w, "c:majorGridlines", c.gridlines, grid.as_ref());
    let minor = chart_line(c, c.minor_gridline_line.as_ref(), Some(Rgba::rgb(0xF2, 0xF2, 0xF2)));
    gridlines(w, "c:minorGridlines", c.minor_gridlines, minor.as_ref());
    if let Some(t) = &c.axis_titles.1 {
        title(w, t, c);
    }
    match c.y_format.as_deref().filter(|f| !f.is_empty()) {
        Some(f) => w.empty("c:numFmt", A::new().a("formatCode", f).a("sourceLinked", 0)),
        None if bare_format => {}
        None => w.empty("c:numFmt", A::new().a("formatCode", if c.kind.percent() { "0%" } else { "General" }).a("sourceLinked", 1)),
    }
    tick_marks(w, c.val_ticks, "none");
    w.val("c:tickLblPos", "nextTo");
    sp_pr(w, None, chart_line(c, c.val_axis_line.as_ref(), None).as_ref());
    axis_tx_pr(w, c, &c.val_label_text);
    w.val("c:crossAx", AX_CAT);
    crosses(w, c.val_crosses);
    let mid = matches!(g, Group::Area | Group::Scatter | Group::Surface) || (c.cat_cross_mid && g != Group::Bubble);
    w.val("c:crossBetween", if mid { "midCat" } else { "between" });
    w.close("c:valAx");
}

/// A combo chart's secondary axes: a value axis on the right crossing at the maximum, and the
/// deleted category axis it crosses (CT_ValAx §21.2.2.226, CT_CatAx §21.2.2.25).
fn secondary_axes(w: &mut W, c: &Chart) {
    w.open0("c:valAx");
    w.val("c:axId", AX_VAL2);
    w.open0("c:scaling");
    w.val("c:orientation", if c.y2_reversed { "maxMin" } else { "minMax" });
    if let Some(m) = c.y2_max.filter(|v| v.is_finite()) {
        w.val("c:max", fmt_num(m));
    }
    if let Some(m) = c.y2_min.filter(|v| v.is_finite()) {
        w.val("c:min", fmt_num(m));
    }
    w.close("c:scaling");
    w.val("c:delete", u8::from(c.y2_hidden));
    w.val("c:axPos", "r");
    match c.y2_format.as_deref().filter(|f| !f.is_empty()) {
        Some(f) => w.empty("c:numFmt", A::new().a("formatCode", f).a("sourceLinked", 0)),
        None => w.empty("c:numFmt", A::new().a("formatCode", "General").a("sourceLinked", 1)),
    }
    tick_marks(w, None, "out");
    w.val("c:tickLblPos", if c.y2_hidden { "none" } else { "nextTo" });
    sp_pr(w, None, chart_line(c, c.val_axis_line.as_ref(), None).as_ref());
    axis_tx_pr(w, c, &c.val_label_text);
    w.val("c:crossAx", AX_CAT2);
    crosses(w, AxisCrossing::Max);
    w.val("c:crossBetween", "between");
    if let Some(m) = c.y2_major.filter(|v| v.is_finite() && *v > 0.0) {
        w.val("c:majorUnit", fmt_num(m));
    }
    w.close("c:valAx");
    w.open0("c:catAx");
    w.val("c:axId", AX_CAT2);
    w.open0("c:scaling");
    w.val("c:orientation", "minMax");
    w.close("c:scaling");
    w.val("c:delete", 1);
    w.val("c:axPos", "b");
    tick_marks(w, None, "out");
    w.val("c:tickLblPos", "nextTo");
    w.val("c:crossAx", AX_VAL2);
    w.val("c:crosses", "autoZero");
    w.val("c:auto", 1);
    w.val("c:lblAlgn", "ctr");
    w.val("c:lblOffset", 100);
    w.val("c:noMultiLvlLbl", 0);
    w.close("c:catAx");
}

/// Points `series` writes into its caches for group `g`, synthesized vectors included.
fn series_points(c: &Chart, s: &Series, g: Group) -> usize {
    let v = s.values.len();
    if matches!(g, Group::Scatter | Group::Bubble) {
        let xs = if s.x_values.is_empty() { v } else { s.x_values.len() };
        let sizes = if g != Group::Bubble {
            0
        } else if s.sizes.is_empty() {
            v
        } else {
            s.sizes.len()
        };
        xs.saturating_add(v).saturating_add(sizes)
    } else {
        c.categories.len().saturating_add(v)
    }
}

/// Whether PowerPoint accepts `c:trendline` in a `tag` group with `grouping` ([MS-OI29500] 2.1.1562 a):
/// standard line or area, clustered 2-D bar, scatter. (Bubble and stock also allow it, but trendlines
/// are not written there.) The model keeps the trendlines either way.
fn trendlines_allowed(g: Group, tag: &str, grouping: &str) -> bool {
    match g {
        Group::Line => tag == "c:lineChart" && grouping == "standard",
        Group::Area => tag == "c:areaChart" && grouping == "standard",
        Group::Bar => tag == "c:barChart" && grouping == "clustered",
        Group::Scatter => true,
        _ => false,
    }
}

/// A plot group of `list`'s series of type `kind`, on the axis pair `ax` (category, value).
fn plot_group(w: &mut W, c: &Chart, kind: ChartType, list: &[(usize, &Series)], ax: (u32, u32), refs: &[Refs]) {
    let g = group_of(kind);
    let v3 = match g {
        _ if c.kind == ChartType::Combo => None,
        Group::Bar => bar_view3d(c),
        Group::Area => area_view3d(c),
        Group::Surface => c.view3d.as_ref(),
        _ => None,
    };
    let grouping = if kind.percent() {
        "percentStacked"
    } else if kind.stacked() {
        "stacked"
    } else if matches!(g, Group::Bar) && !series_rows(c) {
        "clustered"
    } else {
        "standard"
    };
    let vary = if c.vary_colors { 1 } else { 0 };
    let tag = match g {
        Group::Bar if v3.is_some() => "c:bar3DChart",
        Group::Bar => "c:barChart",
        Group::Line => "c:lineChart",
        Group::Area if v3.is_some() => "c:area3DChart",
        Group::Area => "c:areaChart",
        Group::Pie if view3d(c).is_some() => "c:pie3DChart",
        Group::Pie => "c:pieChart",
        Group::Doughnut => "c:doughnutChart",
        Group::Scatter => "c:scatterChart",
        Group::Radar => "c:radarChart",
        Group::Bubble => "c:bubbleChart",
        Group::Stock => "c:stockChart",
        Group::Surface if v3.is_some() => "c:surface3DChart",
        Group::Surface => "c:surfaceChart",
    };
    let trend = trendlines_allowed(g, tag, grouping);
    w.open0(tag);
    match g {
        Group::Bar => {
            w.val("c:barDir", if kind.horizontal() { "bar" } else { "col" });
            w.val("c:grouping", grouping);
        }
        Group::Line | Group::Area => w.val("c:grouping", grouping),
        Group::Scatter => w.val("c:scatterStyle", "lineMarker"),
        Group::Surface => surface_wireframe(w, c),
        Group::Radar => w.val(
            "c:radarStyle",
            match kind {
                ChartType::Radar => "standard",
                ChartType::FilledRadar => "filled",
                _ => "marker",
            },
        ),
        _ => {}
    }
    // `c:stockChart` and the surface groups have no `c:varyColors`.
    if !matches!(g, Group::Stock | Group::Surface) {
        w.val("c:varyColors", vary);
    }
    // Each series repeats the categories in its own cache, so the output grows with series times
    // categories: stop adding series once a group's caches pass the budget (the first is always written).
    // The first series is always written; each of its caches is cut at MAX_CACHE_POINTS.
    let mut left = MAX_EXPORT_POINTS;
    for (n, (i, s)) in list.iter().enumerate() {
        let cost = series_points(c, s, g);
        if n > 0 && cost > left {
            log::warn!("pptx: chart export stopped after {n} series; the data caches passed {MAX_EXPORT_POINTS} points");
            break;
        }
        left = left.saturating_sub(cost);
        let gt = GroupTag { g, tag, stacked: matches!(grouping, "stacked" | "percentStacked") };
        let none = Refs::default();
        series(w, c, s, (*i, refs.get(*i).unwrap_or(&none)), kind, gt, trend);
    }
    if c.data_labels && g != Group::Surface {
        data_labels(w, c, true, c.label_parts.as_ref(), None);
    }
    group_settings(w, c, kind, g, v3);
    if !matches!(g, Group::Pie | Group::Doughnut) {
        w.val("c:axId", ax.0);
        w.val("c:axId", ax.1);
        // A surface chart always has its series axis (§21.2.2.175).
        if g == Group::Surface || (v3.is_some() && series_rows(c)) {
            w.val("c:axId", AX_SER);
        }
    }
    w.close(tag);
}

/// A surface group's `c:wireframe` (§21.2.2.227), first in CT_SurfaceChart / CT_Surface3DChart.
fn surface_wireframe(w: &mut W, c: &Chart) {
    w.val("c:wireframe", u8::from(c.surface.as_ref().is_some_and(|s| s.wireframe)));
}

/// A surface group's `c:bandFmts` (§21.2.2.14): only the bands with their own formatting, by
/// index, lowest value band first.
fn surface_bands(w: &mut W, c: &Chart) {
    let mut bands: Vec<&deckcraft_model::chart::BandFormat> =
        c.surface.iter().flat_map(|s| s.bands.iter()).filter(|b| b.fill.is_some() || b.line.is_some()).take(1000).collect();
    if bands.is_empty() {
        return;
    }
    bands.sort_by_key(|b| b.idx);
    bands.dedup_by_key(|b| b.idx);
    w.open0("c:bandFmts");
    for b in bands {
        w.open0("c:bandFmt");
        w.val("c:idx", b.idx);
        sp_pr(w, b.fill.as_ref(), b.line.as_ref());
        w.close("c:bandFmt");
    }
    w.close("c:bandFmts");
}

/// The top view PowerPoint writes for a contour (`c:surfaceChart`) chart ([MS-OI29500] 2.1.1572).
fn contour_view3d_xml(w: &mut W) {
    w.open0("c:view3D");
    w.val("c:rotX", 90);
    w.val("c:rotY", 0);
    w.val("c:rAngAx", 0);
    w.val("c:perspective", 0);
    w.close("c:view3D");
}

/// A plot group's settings after its series and data labels, before its axis ids; `v3` is the
/// 3-D view of a `c:bar3DChart` or `c:area3DChart`.
fn group_settings(w: &mut W, c: &Chart, kind: ChartType, g: Group, v3: Option<&View3d>) {
    match g {
        Group::Bar if v3.is_some() => {
            // `c:bar3DChart` has no `c:overlap`.
            w.val("c:gapWidth", (c.gap_width.clamp(0.0, 5.0) * 100.0).round() as i64);
            if let Some(v) = v3 {
                w.val("c:gapDepth", if v.gap_depth.is_finite() { v.gap_depth.clamp(0.0, 500.0).round() as i64 } else { 150 });
                w.val("c:shape", v.bar_shape.to_xml());
            }
        }
        Group::Bar => {
            w.val("c:gapWidth", (c.gap_width.clamp(0.0, 5.0) * 100.0).round() as i64);
            let ov = if kind.stacked() { 100 } else { (c.overlap.clamp(-1.0, 1.0) * 100.0).round() as i64 };
            if ov != 0 {
                w.val("c:overlap", ov);
            }
        }
        Group::Line => w.val("c:marker", 1),
        Group::Area => {
            if let Some(v) = v3 {
                let depth = if v.gap_depth.is_finite() { v.gap_depth.clamp(0.0, 500.0).round() as i64 } else { 150 };
                if depth != 150 {
                    w.val("c:gapDepth", depth);
                }
            }
        }
        Group::Stock => {
            w.open0("c:hiLowLines");
            w.open0("c:spPr");
            w.open("a:ln", A::new().a("w", 9525));
            w.open0("a:solidFill");
            w.empty("a:schemeClr", A::new().a("val", "tx1"));
            w.close("a:solidFill");
            w.close("a:ln");
            w.close("c:spPr");
            w.close("c:hiLowLines");
            if c.up_down_bars {
                w.open0("c:upDownBars");
                w.val("c:gapWidth", 150);
                w.empty0("c:upBars");
                w.empty0("c:downBars");
                w.close("c:upDownBars");
            }
        }
        Group::Surface => surface_bands(w, c),
        Group::Pie => w.val("c:firstSliceAng", 0),
        Group::Doughnut => {
            w.val("c:firstSliceAng", 0);
            w.val("c:holeSize", (c.hole_size.clamp(0.1, 0.9) * 100.0).round() as i64);
        }
        Group::Bubble => {
            if let Some(v) = c.bubble_scale.filter(|v| v.is_finite()) {
                w.val("c:bubbleScale", v.clamp(0.0, 300.0).round() as i64);
            }
            if c.show_neg_bubbles {
                w.val("c:showNegBubbles", 1);
            }
            if c.bubble_size_width {
                w.val("c:sizeRepresents", "w");
            }
        }
        _ => {}
    }
}

/// The `chartEx` part of an Office 2016 chart (waterfall, funnel…): the kept part when the chart
/// is unchanged since it was read, else one written from the model. `None` for other chart types.
#[cfg(test)]
pub fn chartex_xml(c: &Chart) -> Option<Vec<u8>> {
    chartex_part(c).map(|(x, _)| x)
}

/// [`chartex_xml`], and whether it is the original part (so its kept relationships still apply).
pub fn chartex_part(c: &Chart) -> Option<(Vec<u8>, bool)> {
    kept_chartex(c).map(|x| (x, true)).or_else(|| c.kind.is_chartex().then(|| (build_chartex(c), false)))
}

fn kept_chartex(c: &Chart) -> Option<Vec<u8>> {
    let raw = c.raw.as_ref()?;
    let doc = crate::xml::parse(raw.as_bytes()).ok()?;
    let mut root = doc.root.clone();
    crate::read::resolve_mc(&mut root, 0);
    let mut back = crate::read::chartex_from(&root)?;
    back.raw = c.raw.clone();
    // The sidecar is not modelled chart state.
    back.kept = c.kept.clone();
    back.source = c.source.clone();
    back.theme_override = c.theme_override.clone();
    // Read from the style part, not this one.
    back.style_text_sizes = c.style_text_sizes;
    back.title_bold = c.title_bold;
    if &back != c {
        return None;
    }
    let mut keep = doc.root;
    // The workbook link stays only when its part is written back.
    drop_unkept_refs(&mut keep, c);
    let mut w = W::new();
    w.raw(&keep.to_xml());
    Some(w.finish())
}

/// A rebuilt Office 2016 chart's style part, when the chart's title weight came from the style
/// part: the kept style part with `cs:title/cs:defRPr@b` set to the title's weight, so the title
/// reads back the same, and the original part name. `None` when the chart has no style part or
/// the title sets its own weight.
pub fn chartex_style_part(c: &Chart) -> Option<(String, Vec<u8>)> {
    let rel = c.kept.rels.iter().find(|r| !r.external && r.rel_type.ends_with("/chartStyle"))?;
    let part = c.kept.parts.iter().find(|p| crate::opc::norm(&p.name) == crate::opc::norm(&rel.part))?;
    let doc = crate::xml::parse(&part.bytes).ok()?;
    if !doc.root.is("chartStyle") {
        return None;
    }
    let mut root = doc.root;
    let bold = if c.title_bold? { "1" } else { "0" };
    let title = root.elements_mut().find(|e| e.is("title"))?;
    let prefix = title.prefix().to_string();
    let def_name = format!("{prefix}{}defRPr", if prefix.is_empty() { "" } else { ":" });
    // `defRPr` follows the style's references (`lnRef`, `fillRef`, `effectRef`, `fontRef`).
    let at = title.elements().position(|e| e.is("defRPr"));
    let at = match at {
        Some(i) => i,
        None => {
            let at = title.elements().position(|e| e.is("fontRef")).map_or(title.children.len(), |i| i + 1);
            title.children.insert(at, crate::xml::Node::El(crate::xml::El { name: def_name.clone(), attrs: vec![], children: vec![] }));
            at
        }
    };
    if let Some(crate::xml::Node::El(def)) = title.children.get_mut(at) {
        def.set_attr("b", bold);
    }
    let mut w = W::new();
    w.raw(&root.to_xml());
    Some((part.name.clone(), w.finish()))
}

/// The plot area's `c:layout`: empty (automatic), or the chart's manual rectangle written in edge
/// mode with its width and height as sizes (ECMA-376 Part 1, 21.2.2.95).
fn plot_layout_xml(w: &mut W, c: &Chart) {
    let Some(layout) = c.manual_layout.filter(|l| l.is_valid()) else {
        w.empty0("c:layout");
        return;
    };
    w.open0("c:layout");
    w.open0("c:manualLayout");
    w.val(
        "c:layoutTarget",
        match layout.target {
            deckcraft_model::chart::ManualLayoutTarget::Inner => "inner",
            deckcraft_model::chart::ManualLayoutTarget::Outer => "outer",
        },
    );
    w.val("c:xMode", "edge");
    w.val("c:yMode", "edge");
    for (tag, value) in [("c:x", layout.x), ("c:y", layout.y), ("c:w", layout.width), ("c:h", layout.height)] {
        w.val(tag, fmt_num(value));
    }
    w.close("c:manualLayout");
    w.close("c:layout");
}

/// The legend's hand-placed box as `c:layout/c:manualLayout` in edge mode, its width and height
/// as sizes (ECMA-376 Part 1, 21.2.2.95); nothing for an automatically placed legend.
fn legend_layout_xml(w: &mut W, c: &Chart) {
    let Some(layout) = c.legend_layout.filter(|l| l.is_valid()) else { return };
    w.open0("c:layout");
    w.open0("c:manualLayout");
    w.val("c:xMode", "edge");
    w.val("c:yMode", "edge");
    for (tag, value) in [("c:x", layout.x), ("c:y", layout.y), ("c:w", layout.width), ("c:h", layout.height)] {
        w.val(tag, fmt_num(value));
    }
    w.close("c:manualLayout");
    w.close("c:layout");
}

/// Whether `root` is in the chartex namespace (a `cx:chartSpace` part). Judged from the namespace
/// the root's own prefix binds to, so a plain chart that merely declares the chartex namespace is
/// not mistaken for one.
pub(crate) fn is_chartex_root(root: &crate::xml::El) -> bool {
    let key = match root.prefix() {
        "" => "xmlns".to_string(),
        p => format!("xmlns:{p}"),
    };
    root.attrs.iter().any(|(k, v)| *k == key && v == NS_CX)
}

/// Whether the raw chart XML `raw` is a chartex part (see [`is_chartex_root`]).
pub(crate) fn is_chartex_xml(raw: &str) -> bool {
    crate::xml::parse(raw.as_bytes()).is_ok_and(|d| is_chartex_root(&d.root))
}

/// The chart part XML, and whether it is the original part (so its relationships still apply).
#[cfg(test)]
pub fn chart_xml(c: &Chart) -> (Vec<u8>, bool) {
    chart_xml_in(c, None)
}

/// [`chart_xml`], registering the images of a rebuilt chart's picture fills through `pics`. A
/// part written from the model points at no workbook.
#[cfg(test)]
pub(crate) fn chart_xml_in(c: &Chart, pics: Pictures<'_, '_>) -> (Vec<u8>, bool) {
    match kept_chart_xml(c) {
        Some(x) => (x, true),
        None => (build_chart_xml(c, pics, None, None), false),
    }
}

/// The original chart part when the chart is unchanged since it was read (or too large to
/// model): its formulas, unmodelled options and kept parts (see [`write_kept`]) all still apply.
pub(crate) fn kept_chart_xml(c: &Chart) -> Option<Vec<u8>> {
    // A chart too large to model is written back as it was read.
    if c.verbatim
        && let Some(raw) = &c.raw
        && let Ok(doc) = crate::xml::parse(raw.as_bytes())
        && doc.root.is("chartSpace")
    {
        let mut keep = doc.root;
        drop_unkept_refs(&mut keep, c);
        let mut w = W::new();
        w.raw(&keep.to_xml());
        return Some(w.finish());
    }
    // Reuse the kept part when the chart is unchanged since it was read.
    if let Some(raw) = &c.raw
        && let Ok(doc) = crate::xml::parse(raw.as_bytes())
        && doc.root.is("chartSpace")
        && !is_chartex_root(&doc.root)
    {
        let mut root = doc.root.clone();
        crate::read::resolve_mc(&mut root, 0);
        if let Some(mut back) = crate::read::chart_from_el(&root) {
            back.style = crate::read::chart::chart_style(&doc.root);
            let mut me = c.clone();
            me.raw = None;
            // The sidecar is not modelled chart state. Comparing it would throw away an unchanged chart.
            me.kept = Default::default();
            me.theme_override = None;
            // Shapes drawn on the chart come from its kept drawing part, not from this XML.
            me.user_shapes = vec![];
            // Where the data sits in the workbook is read from this part, not modelled state.
            me.source = back.source.clone();
            // Picture fills of the chart and plot areas need the chart part's relationships, which
            // reading the XML alone can't resolve; the kept part still carries them.
            if crate::read::chart::area_blip(root.child("spPr")).is_some()
                && back.chart_fill.is_none()
                && matches!(me.chart_fill, Some(Fill::Picture(_)))
            {
                me.chart_fill = None;
            }
            if crate::read::chart::area_blip(root.path(&["chart", "plotArea", "spPr"])).is_some()
                && back.plot_fill.is_none()
                && matches!(me.plot_fill, Some(Fill::Picture(_)))
            {
                me.plot_fill = None;
            }
            if back == me {
                let mut keep = doc.root;
                // Without the parts those elements point at, PowerPoint repairs the file.
                drop_unkept_refs(&mut keep, c);
                let mut w = W::new();
                w.raw(&keep.to_xml());
                return Some(w.finish());
            }
        }
    }
    None
}

/// The chart part written from the model, registering the images of picture fills through
/// `pics`. `workbook` is the id of the relationship to the data workbook, when one is written;
/// `refs` are the series formulas into it, those of [`source`] or, when `None`, those of the
/// workbook [`workbook_xlsx`] writes.
pub(crate) fn build_chart_xml(c: &Chart, mut pics: Pictures<'_, '_>, workbook: Option<&str>, refs: Option<&[Refs]>) -> Vec<u8> {
    let refs = refs.map(<[Refs]>::to_vec).unwrap_or_else(|| generated_refs(c));
    let mut w = W::new();
    w.open("c:chartSpace", A::new().a("xmlns:c", NS_C).a("xmlns:a", NS_A).a("xmlns:r", NS_R));
    w.val("c:date1904", if c.date1904 { 1 } else { 0 });
    w.val("c:roundedCorners", 0);
    w.val("c:style", c.style.clamp(1, 48));
    w.open0("c:chart");
    match &c.title {
        Some(t) => {
            // The title's own colour, else the chart's text colour.
            let color = c.title_color.clone().or_else(|| text_color(c));
            if c.title_runs.is_empty() {
                title_sized(&mut w, t, color.as_ref(), c.title_size, (c.title_bold, c.title_italic), c.title_position);
            } else {
                title_runs(&mut w, c, color.as_ref());
            }
            w.val("c:autoTitleDeleted", 0);
        }
        None => w.val("c:autoTitleDeleted", 1),
    }
    if let Some(v) = view3d(c) {
        view3d_xml(&mut w, v);
    } else if c.kind == ChartType::Surface {
        match &c.view3d {
            Some(v) => view3d_xml(&mut w, v),
            None => contour_view3d_xml(&mut w),
        }
    }
    w.open0("c:plotArea");
    plot_layout_xml(&mut w, c);
    let indexed: Vec<(usize, &Series)> = c.series.iter().enumerate().collect();
    let main = match c.kind {
        ChartType::Combo => c.series.first().and_then(|s| s.kind).unwrap_or(ChartType::Column),
        k => k,
    };
    if c.kind == ChartType::Combo {
        // One plot group per series type and axis pair; the primary groups share the primary axes.
        let combo_kind = |s: &Series| {
            let k = s.kind.unwrap_or(main);
            if matches!(group_of(k), Group::Pie | Group::Doughnut | Group::Scatter | Group::Bubble) { ChartType::Column } else { k }
        };
        let mut groups: Vec<(ChartType, bool)> = vec![];
        for s in &c.series {
            let key = (combo_kind(s), s.secondary_axis);
            if !groups.contains(&key) {
                groups.push(key);
            }
        }
        for (k, secondary) in groups.iter().copied() {
            let list: Vec<(usize, &Series)> = indexed.iter().filter(|(_, s)| combo_kind(s) == k && s.secondary_axis == secondary).copied().collect();
            let ax = if secondary { (AX_CAT2, AX_VAL2) } else { (AX_CAT, AX_VAL) };
            plot_group(&mut w, c, k, &list, ax, &refs);
        }
        // With a secondary axis, an unformatted primary axis writes no number format, so that it
        // reads back unformatted rather than as `General`.
        let has_secondary = groups.iter().any(|(_, secondary)| *secondary);
        axes(&mut w, c, Group::Bar, has_secondary);
        if has_secondary {
            secondary_axes(&mut w, c);
        }
    } else {
        if !matches!(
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
                | ChartType::Pie
                | ChartType::Doughnut
                | ChartType::Scatter
                | ChartType::Bubble
                | ChartType::Radar
                | ChartType::RadarMarkers
                | ChartType::FilledRadar
                | ChartType::Stock
                | ChartType::Surface
        ) {
            log::warn!("pptx: {} chart written as a column chart", c.kind.label());
        }
        plot_group(&mut w, c, main, &indexed, (AX_CAT, AX_VAL), &refs);
        let g = group_of(main);
        if !matches!(g, Group::Pie | Group::Doughnut) {
            axes(&mut w, c, g, false);
        }
        if series_rows(c) || g == Group::Surface {
            series_axis(&mut w, c);
        }
    }
    if let Some(f) = &c.plot_fill {
        area_sp_pr(&mut w, Some(f), None, &mut pics);
    }
    w.close("c:plotArea");
    if let Some(pos) = &c.legend {
        let p = match pos.as_str() {
            "b" | "t" | "l" | "r" | "tr" => pos.as_str(),
            _ => "r",
        };
        w.open0("c:legend");
        w.val("c:legendPos", p);
        for e in &c.legend_entries {
            legend_entry(&mut w, e);
        }
        legend_layout_xml(&mut w, c);
        w.val("c:overlay", u8::from(c.legend_overlay));
        tx_pr_sized(&mut w, c, c.legend_text_size.or_else(|| own_text_size(c)));
        w.close("c:legend");
    }
    w.val("c:plotVisOnly", 1);
    w.val("c:dispBlanksAs", c.disp_blanks.map_or("gap", deckcraft_model::chart::DispBlanks::as_str));
    w.close("c:chart");
    area_sp_pr(&mut w, c.chart_fill.as_ref(), c.chart_line.as_ref(), &mut pics);
    tx_pr_sized(&mut w, c, c.chart_text_size);
    // After `c:txPr`, before `c:userShapes` (CT_ChartSpace); ECMA-376 Part 1 §21.2.2.63.
    if let Some(rid) = workbook {
        w.open("c:externalData", A::new().a("r:id", rid));
        w.val("c:autoUpdate", 0);
        w.close("c:externalData");
    }
    w.close("c:chartSpace");
    w.finish()
}

enum Cell {
    Text(String),
    Num(f64),
}

fn put_numbers(cells: &mut BTreeMap<(usize, usize), Cell>, column: usize, values: &[Option<f64>]) {
    for (r, v) in values.iter().enumerate().take(MAX_ROWS) {
        if let Some(v) = v.filter(|v| v.is_finite()) {
            cells.insert((r + 2, column), Cell::Num(v));
        }
    }
}

fn put_texts(cells: &mut BTreeMap<(usize, usize), Cell>, column: usize, values: &[String]) {
    for (r, v) in values.iter().enumerate().take(MAX_ROWS) {
        if !v.is_empty() {
            cells.insert((r + 2, column), Cell::Text(v.clone()));
        }
    }
}

/// The smallest style sheet a workbook needs: one font, the two reserved fills, one border and
/// the `Normal` cell style (ECMA-376 Part 1, §18.8). The XML declaration comes from [`W::new`].
const STYLES_XML: &str = concat!(
    "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
    "<fonts count=\"1\"><font><sz val=\"11\"/></font></fonts>",
    "<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>",
    "<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>",
    "<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>",
    "<cellXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/></cellXfs>",
    "<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>",
    "</styleSheet>"
);

/// A workbook holding the chart data on `Sheet1`, where the formulas of [`build_chart_xml`]
/// point (see [`layout`]), so PowerPoint's Edit Data opens the chart's own numbers. `None` for a
/// chart without series.
pub(crate) fn workbook_xlsx(c: &Chart) -> Option<Vec<u8>> {
    if c.series.is_empty() {
        return None;
    }
    let xy = is_xy(c.kind);
    let mut cells: BTreeMap<(usize, usize), Cell> = BTreeMap::new();
    let cols = layout(c);
    for (s, k) in c.series.iter().zip(&cols) {
        if !s.name.is_empty() {
            cells.insert((1, k.y), Cell::Text(s.name.clone()));
        }
        put_numbers(&mut cells, k.y, &s.values);
        if xy {
            put_numbers(&mut cells, k.x, &xs(s));
        }
        if let Some(column) = k.size {
            put_numbers(&mut cells, column, &sizes(s));
        }
    }
    if !xy {
        let leaf = cols.first().map_or(0, |k| k.x);
        match date_categories(c) {
            Some(dates) => put_numbers(&mut cells, leaf, &dates.into_iter().map(Some).collect::<Vec<_>>()),
            None => put_texts(&mut cells, leaf, &c.categories),
        }
        // Outer levels to the left of the innermost one, the outermost in column A.
        let n = c.categories.len();
        for (j, level) in c.category_levels.iter().enumerate() {
            if let Some(column) = leaf.checked_sub(j + 1) {
                put_texts(&mut cells, column, level.get(..n.min(level.len())).unwrap_or_default());
            }
        }
    }

    // Rows in order, cells in column order within a row, as SpreadsheetML requires.
    let mut sheet = W::new();
    sheet.open("worksheet", A::new().a("xmlns", NS_SSML));
    sheet.open0("sheetData");
    let mut row = 0;
    for ((r, column), cell) in &cells {
        if *r != row {
            if row != 0 {
                sheet.close("row");
            }
            sheet.open("row", A::new().a("r", r));
            row = *r;
        }
        let at = format!("{}{r}", col(*column));
        match cell {
            Cell::Text(t) => {
                sheet.open("c", A::new().a("r", at).a("t", "inlineStr"));
                sheet.open0("is");
                sheet.open("t", A::new().a("xml:space", "preserve"));
                sheet.text(t);
                sheet.close("t");
                sheet.close("is");
                sheet.close("c");
            }
            Cell::Num(v) => {
                sheet.open("c", A::new().a("r", at));
                sheet.elt("v", &fmt_num(*v));
                sheet.close("c");
            }
        }
    }
    if row != 0 {
        sheet.close("row");
    }
    sheet.close("sheetData");
    sheet.close("worksheet");

    let mut rels = RelsOut::default();
    let sheet_rid = rels.add("worksheet", "worksheets/sheet1.xml", false);
    rels.add("styles", "styles.xml", false);
    let mut book = W::new();
    book.open("workbook", A::new().a("xmlns", NS_SSML).a("xmlns:r", NS_R));
    book.open0("sheets");
    book.empty("sheet", A::new().a("name", "Sheet1").a("sheetId", 1).a("r:id", sheet_rid));
    book.close("sheets");
    book.close("workbook");

    let mut pkg = PackageOut::default();
    pkg.xml_part("xl/workbook.xml", CT_WORKBOOK, book.finish());
    pkg.rels("xl/workbook.xml", &rels);
    pkg.xml_part("xl/worksheets/sheet1.xml", CT_WORKSHEET, sheet.finish());
    let mut styles = W::new();
    styles.raw(STYLES_XML);
    pkg.xml_part("xl/styles.xml", CT_STYLES, styles.finish());
    let mut root = RelsOut::default();
    root.add("officeDocument", "xl/workbook.xml", false);
    pkg.rels("", &root);
    pkg.finish().ok()
}

/// The relationship ids of an unchanged chart that [`write_kept`] writes back: external ones, and
/// internal ones whose part was kept.
fn kept_rel_ids(c: &Chart) -> std::collections::HashSet<&str> {
    let parts: std::collections::HashSet<String> = c.kept.parts.iter().filter(|p| kept_payload(&p.name)).map(|p| crate::opc::norm(&p.name)).collect();
    c.kept.rels.iter().filter(|r| r.external || parts.contains(&crate::opc::norm(&r.part))).map(|r| r.id.as_str()).collect()
}

/// A kept part that is written as a part of its own (rels parts are rewritten instead).
fn kept_payload(name: &str) -> bool {
    !name.to_ascii_lowercase().ends_with(".rels") && crate::opc::sidecar_part(name)
}

/// Drop `c:externalData` / `c:userShapes` (and the `cx:` ones) that point at a relationship that
/// is not written back: without the part PowerPoint repairs the file.
fn drop_unkept_refs(root: &mut crate::xml::El, c: &Chart) {
    let ids = kept_rel_ids(c);
    fn rec(e: &mut crate::xml::El, ids: &std::collections::HashSet<&str>, depth: usize) {
        if depth > crate::xml::MAX_DEPTH {
            return;
        }
        e.children.retain(|n| match n {
            crate::xml::Node::El(x) if x.is("externalData") || x.is("userShapes") => x.attr("r:id").is_some_and(|id| ids.contains(id)),
            _ => true,
        });
        for ch in e.elements_mut() {
            rec(ch, ids, depth + 1);
        }
    }
    rec(root, &ids, 0);
}

/// A fresh name for a kept part: `ppt/<folder>/keptN.<ext>`. The writer generates no `kept…`
/// names and `n` is unique within the package, so a kept part never lands on (or duplicates) a
/// part the writer makes, whatever the source file called it.
pub(crate) fn kept_name(original: &str, n: u32) -> String {
    let norm = crate::opc::norm(original);
    let area = norm.split('/').nth(1).unwrap_or("embeddings");
    let area = if matches!(area, "embeddings" | "charts" | "drawings" | "media") { area } else { "embeddings" };
    let file = crate::opc::file_of(&norm);
    let ext = file
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or("bin");
    format!("ppt/{area}/kept{n}.{ext}")
}

/// Write an unchanged chart's own relationships and the parts they reach. Each kept part is
/// written under a fresh name ([`kept_name`]) and the relationships between kept parts are
/// rewritten to those names; a relationship to anything that was not kept is dropped.
/// Theme overrides are also written when `preserved` is false: data edits do not change the theme.
/// `n_kept` numbers kept parts across the package.
///
/// `extra` holds relationships the chart part needs besides the kept ones (a rebuilt chart's
/// picture fills); they are written into the same relationships part.
pub fn write_kept(pkg: &mut crate::opc::PackageOut, chart_name: &str, c: &Chart, n_kept: &mut u32, preserved: bool, extra: crate::opc::RelsOut) {
    use std::collections::HashMap;

    use crate::opc::{RelsOut, norm, relative, rels_path};

    if (!preserved || c.kept.rels.is_empty()) && c.theme_override.is_none() && extra.items.is_empty() {
        return;
    }
    // Original part name (normalized) → the name written.
    let mut names: HashMap<String, String> = HashMap::new();
    for p in c.kept.parts.iter().filter(|p| preserved && kept_payload(&p.name)) {
        let key = norm(&p.name);
        if names.contains_key(&key) {
            continue;
        }
        *n_kept += 1;
        let new = kept_name(&p.name, *n_kept);
        let ct = if !p.content_type.is_empty() { p.content_type.clone() } else { crate::mime_for(&p.name).to_string() };
        // An override per part: a kept part never sets the package-wide default for its extension.
        pkg.xml_part(&new, &ct, p.bytes.clone());
        names.insert(key, new);
    }
    let mut rels = RelsOut::default();
    for r in c.kept.rels.iter().filter(|_| preserved) {
        if r.external {
            rels.items.push((r.id.clone(), r.rel_type.clone(), r.target.clone(), true));
        } else if let Some(new) = names.get(&norm(&r.part)) {
            rels.items.push((r.id.clone(), r.rel_type.clone(), relative(chart_name, new), false));
        } else {
            log::warn!("pptx: chart relationship {} has no kept part; dropped", r.id);
        }
    }
    for item in extra.items {
        if rels.items.iter().any(|r| r.0 == item.0) {
            log::warn!("pptx: chart relationship {} is already in use; dropped", item.0);
        } else {
            rels.items.push(item);
        }
    }
    if let Some(theme) = &c.theme_override {
        *n_kept += 1;
        let name = format!("ppt/theme/themeOverride{n_kept}.xml");
        pkg.xml_part(&name, "application/vnd.openxmlformats-officedocument.themeOverride+xml", theme.raw.clone());
        if let Some(id) = (0..=rels.items.len()).map(|i| format!("rIdThemeOverride{i}")).find(|id| !rels.items.iter().any(|r| &r.0 == id)) {
            rels.items.push((id, crate::opc::THEME_OVERRIDE_REL.into(), relative(chart_name, &name), false));
        }
    }
    pkg.rels(chart_name, &rels);
    let mut parts_by_norm = std::collections::HashMap::new();
    for p in &c.kept.parts {
        parts_by_norm.entry(norm(&p.name)).or_insert(p);
    }
    let mut seen_payloads = std::collections::HashSet::new();
    // The kept parts' own relationships, pointed at the new names.
    for p in c.kept.parts.iter().filter(|p| preserved && kept_payload(&p.name)) {
        let norm_name = norm(&p.name);
        if !seen_payloads.insert(norm_name.clone()) {
            continue;
        }
        let Some(new_source) = names.get(&norm_name) else { continue };
        let rp = norm(&rels_path(&p.name));
        let Some(rels_part) = parts_by_norm.get(&rp) else { continue };
        let mut out = RelsOut::default();
        for r in crate::opc::rels_from_bytes(&rels_part.bytes, &p.name).items {
            if r.external {
                out.items.push((r.id, r.ty, r.target_raw, true));
            } else if let Some(new) = names.get(&norm(&r.target)) {
                out.items.push((r.id, r.ty, relative(new_source, new), false));
            } else {
                log::warn!("pptx: relationship {} of kept chart part {} has no kept target; dropped", r.id, p.name);
            }
        }
        pkg.rels(new_source, &out);
    }
}

/// A `cx:tx` holding plain text.
fn cx_text(w: &mut W, t: &str) {
    w.open0("cx:tx");
    w.open0("cx:txData");
    w.open0("cx:v");
    w.text(t);
    w.close("cx:v");
    w.close("cx:txData");
    w.close("cx:tx");
}

/// One `cx:data` of a rebuilt Office 2016 chart: the categories (and outer levels) and the
/// series' values.
fn cx_data(w: &mut W, c: &Chart, s: &Series, i: usize) {
    w.open("cx:data", A::new().a("id", i));
    if !c.categories.is_empty() {
        w.open("cx:strDim", A::new().a("type", "cat"));
        cx_level(w, &c.categories, None);
        for lv in &c.category_levels {
            cx_level(w, lv, None);
        }
        w.close("cx:strDim");
    }
    let ty = match c.kind {
        ChartType::Treemap | ChartType::Sunburst => "size",
        ChartType::RegionMap => "colorVal",
        _ => "val",
    };
    w.open("cx:numDim", A::new().a("type", ty));
    let vals: Vec<String> = s.values.iter().map(|v| v.map(fmt_num).unwrap_or_default()).collect();
    cx_level(w, &vals, Some(s.number_format.as_deref().unwrap_or("General")));
    w.close("cx:numDim");
    w.close("cx:data");
}

/// A `cx:title`'s text properties: its weight (`cx:txPr` paragraph defaults).
fn cx_title_weight(w: &mut W, bold: bool) {
    w.open0("cx:txPr");
    w.empty0("a:bodyPr");
    w.empty0("a:lstStyle");
    w.open0("a:p");
    w.open0("a:pPr");
    w.empty("a:defRPr", run_attrs(A::new(), None, Some(bold)));
    w.close("a:pPr");
    w.close("a:p");
    w.close("cx:txPr");
}

/// A `cx:lvl` of points.
fn cx_level(w: &mut W, pts: &[String], format: Option<&str>) {
    let pts = capped(pts);
    let mut a = A::new().a("ptCount", pts.len());
    if let Some(f) = format {
        a = a.a("formatCode", f);
    }
    w.open("cx:lvl", a);
    for (i, p) in pts.iter().enumerate() {
        w.open("cx:pt", A::new().a("idx", i));
        w.text(p);
        w.close("cx:pt");
    }
    w.close("cx:lvl");
}

/// The `cx:layoutPr` of the region map series in a kept `chartEx` part.
fn kept_region_layout(raw: &str) -> Option<String> {
    let doc = crate::xml::parse(raw.as_bytes()).ok()?;
    let mut root = doc.root;
    crate::read::resolve_mc(&mut root, 0);
    let region = root.child("chart")?.child("plotArea")?.child("plotAreaRegion")?;
    let s = region.children_named("series").find(|s| s.attr("layoutId") == Some("regionMap"))?;
    let lp = s.child("layoutPr")?;
    // Written under our `cx` prefix; a part that bound chartex to another prefix is not copied.
    lp.name.starts_with("cx:").then(|| lp.to_xml())
}

/// Points one `chartEx` part may carry in all, categories repeated for every series: Excel's 255
/// series x 32,000 points. Series past it are left out with a warning (the first is always written).
const MAX_CHARTEX_POINTS: usize = 255 * 32_000;

/// How many of `c`'s series fit [`MAX_CHARTEX_POINTS`] (at least one).
fn chartex_series_within_budget(c: &Chart) -> usize {
    let level = |v: &Vec<String>| v.len().min(MAX_CACHE_POINTS);
    let cats = if c.categories.is_empty() {
        0
    } else {
        level(&c.categories).saturating_add(c.category_levels.iter().map(level).fold(0usize, usize::saturating_add))
    };
    let mut left = MAX_CHARTEX_POINTS;
    for (n, s) in c.series.iter().enumerate() {
        let cost = cats.saturating_add(s.values.len().min(MAX_CACHE_POINTS));
        if n > 0 && cost > left {
            log::warn!("pptx: chart part stopped after {n} series; its data passed {MAX_CHARTEX_POINTS} points");
            return n;
        }
        left = left.saturating_sub(cost);
    }
    c.series.len()
}

/// Writes an Office 2016 chart from the model, as PowerPoint lays the part out: one `cx:data`
/// per series (categories and values), then the plot area with each series' layout, the axes
/// the layout uses, the title and the legend.
pub fn build_chartex(c: &Chart) -> Vec<u8> {
    let n_series = chartex_series_within_budget(c);
    let mut w = W::new();
    w.open("cx:chartSpace", A::new().a("xmlns:a", NS_A).a("xmlns:r", NS_R).a("xmlns:cx", NS_CX));
    w.open0("cx:chartData");
    for (i, s) in c.series.iter().enumerate().take(n_series) {
        cx_data(&mut w, c, s, i);
    }
    w.close("cx:chartData");
    w.open0("cx:chart");
    if let Some(t) = &c.title {
        w.open("cx:title", A::new().a("pos", "t").a("align", "ctr").a("overlay", "0"));
        cx_text(&mut w, t);
        // The title's weight, so a bold title stays bold when the part is rebuilt. Regular is the
        // default (the style part's `cs:title/cs:defRPr` has no `b`), so it is not written.
        if c.title_bold == Some(true) {
            cx_title_weight(&mut w, true);
        }
        w.close("cx:title");
    }
    w.open0("cx:plotArea");
    w.open0("cx:plotAreaRegion");
    let layout = match c.kind {
        ChartType::Waterfall => "waterfall",
        ChartType::Funnel => "funnel",
        ChartType::Treemap => "treemap",
        ChartType::Sunburst => "sunburst",
        ChartType::BoxWhisker => "boxWhisker",
        ChartType::RegionMap => "regionMap",
        _ => "clusteredColumn",
    };
    let one = !matches!(c.kind, ChartType::BoxWhisker);
    for (i, s) in c.series.iter().enumerate().take(if one { 1 } else { n_series }) {
        w.open("cx:series", A::new().a("layoutId", layout).a("uniqueId", format!("{{DC00000{i}-0000-4000-8000-000000000000}}")));
        cx_text(&mut w, &s.name);
        if c.series_data_labels(s) {
            w.open("cx:dataLabels", A::new().a("pos", if c.kind == ChartType::Funnel { "ctr" } else { "outEnd" }));
            w.empty("cx:visibility", A::new().a("seriesName", "0").a("categoryName", "0").a("value", "1"));
            w.close("cx:dataLabels");
        }
        w.empty("cx:dataId", A::new().a("val", i));
        match c.kind {
            ChartType::Waterfall => {
                w.open0("cx:layoutPr");
                if !c.subtotals.is_empty() {
                    w.open0("cx:subtotals");
                    for t in &c.subtotals {
                        w.empty("cx:idx", A::new().a("val", t));
                    }
                    w.close("cx:subtotals");
                }
                // `cx:visibility` follows `cx:subtotals` in the schema.
                w.empty("cx:visibility", A::new().a("connectorLines", if c.waterfall_connectors { "1" } else { "0" }));
                w.close("cx:layoutPr");
            }
            ChartType::Histogram | ChartType::Pareto => {
                w.open0("cx:layoutPr");
                w.open("cx:binning", A::new().a("intervalClosed", "r"));
                if let Some(size) = c.bin_size {
                    w.empty("cx:binSize", A::new().a("val", fmt_num(size)));
                } else if let Some(n) = c.bin_count {
                    w.empty("cx:binCount", A::new().a("val", n));
                }
                w.close("cx:binning");
                w.close("cx:layoutPr");
            }
            ChartType::BoxWhisker => {
                w.open0("cx:layoutPr");
                w.empty("cx:visibility", A::new().a("meanLine", "0").a("meanMarker", "1").a("nonoutliers", "0").a("outliers", "1"));
                w.empty("cx:statistics", A::new().a("quartileMethod", if c.inclusive_quartiles { "inclusive" } else { "exclusive" }));
                w.close("cx:layoutPr");
            }
            ChartType::RegionMap => {
                // The map's geography (projection, region level and the cached boundaries
                // PowerPoint downloaded) is not modelled: carry it over from the part we read.
                if let Some(lp) = c.raw.as_deref().and_then(kept_region_layout) {
                    w.raw(&lp);
                }
            }
            _ => {}
        }
        w.close("cx:series");
    }
    if c.kind == ChartType::Pareto {
        w.open("cx:series", A::new().a("layoutId", "paretoLine").a("ownerIdx", "0").a("uniqueId", "{DC0000FF-0000-4000-8000-000000000000}"));
        w.empty("cx:axisId", A::new().a("val", "2"));
        w.close("cx:series");
    }
    w.close("cx:plotAreaRegion");
    if !matches!(c.kind, ChartType::Treemap | ChartType::Sunburst | ChartType::RegionMap) {
        w.open("cx:axis", A::new().a("id", "0"));
        let gap = match c.kind {
            ChartType::Histogram | ChartType::Pareto => "0".to_string(),
            ChartType::Waterfall => fmt_num(c.gap_width),
            _ => "0.5".to_string(),
        };
        w.empty("cx:catScaling", A::new().a("gapWidth", gap));
        if !(c.kind == ChartType::Waterfall && c.categories.is_empty() && !c.index_categories) {
            w.empty0("cx:tickLabels");
        }
        w.close("cx:axis");
        if c.kind != ChartType::Funnel {
            w.open("cx:axis", A::new().a("id", "1"));
            w.empty0("cx:valScaling");
            if c.gridlines {
                w.empty0("cx:majorGridlines");
            }
            w.empty0("cx:tickLabels");
            w.close("cx:axis");
        }
        if c.kind == ChartType::Pareto {
            w.open("cx:axis", A::new().a("id", "2"));
            w.empty("cx:valScaling", A::new().a("max", "1").a("min", "0"));
            w.empty0("cx:units");
            w.empty0("cx:tickLabels");
            w.close("cx:axis");
        }
    }
    w.close("cx:plotArea");
    if let Some(pos) = &c.legend {
        w.empty("cx:legend", A::new().a("pos", pos.as_str()).a("align", "ctr").a("overlay", "0"));
    }
    w.close("cx:chart");
    w.close("cx:chartSpace");
    w.finish()
}

#[cfg(test)]
mod region_map_tests {
    use super::*;

    /// A region map part as PowerPoint writes it (our own numbers; the cached geography is a
    /// stand-in blob).
    const MAP: &str = r#"<cx:chartSpace xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:cx="http://schemas.microsoft.com/office/drawing/2014/chartex"><cx:chartData><cx:data id="0"><cx:strDim type="cat"><cx:f>Sheet1!$A$2:$A$4</cx:f><cx:lvl ptCount="3"><cx:pt idx="0">Minsk</cx:pt><cx:pt idx="1">Brest</cx:pt><cx:pt idx="2">Gomel</cx:pt></cx:lvl></cx:strDim><cx:numDim type="colorVal"><cx:f>Sheet1!$B$2:$B$4</cx:f><cx:lvl ptCount="3" formatCode="General"><cx:pt idx="0">12</cx:pt><cx:pt idx="1">5</cx:pt><cx:pt idx="2">8</cx:pt></cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart><cx:title pos="t" align="ctr" overlay="0"/><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="regionMap" uniqueId="{00000000-0000-4000-8000-000000000001}"><cx:tx><cx:txData><cx:f>Sheet1!$B$1</cx:f><cx:v>Sales</cx:v></cx:txData></cx:tx><cx:dataId val="0"/><cx:layoutPr><cx:geography cultureLanguage="en-US" cultureRegion="BY" attribution="Powered by Bing"><cx:geoCache provider="{E9337A44-BEBE-4D9F-B70C-5C5E7DAFC167}"><cx:binary>ZGVja2NyYWZ0LXRlc3Q=</cx:binary></cx:geoCache></cx:geography></cx:layoutPr></cx:series></cx:plotAreaRegion></cx:plotArea><cx:legend pos="r" align="min" overlay="0"/></cx:chart></cx:chartSpace>"#;

    #[test]
    fn region_maps_keep_their_geography_through_save_and_edit() {
        let c = crate::read::read_chartex_xml(MAP.as_bytes()).expect("a region map is read");
        assert_eq!(c.kind, ChartType::RegionMap);
        assert_eq!(c.categories, ["Minsk", "Brest", "Gomel"]);
        assert_eq!(c.series.first().map(|s| s.values.clone()), Some(vec![Some(12.0), Some(5.0), Some(8.0)]));
        // Unchanged: written back as read.
        let kept = String::from_utf8(chartex_xml(&c).unwrap_or_default()).unwrap_or_default();
        assert!(kept.contains("ZGVja2NyYWZ0LXRlc3Q=") && kept.contains("cultureRegion=\"BY\""), "{kept}");
        // Edited: rebuilt from the model, with the geography carried over.
        let mut e = c.clone();
        if let Some(s) = e.series.first_mut() {
            s.values[1] = Some(20.0);
        }
        let built = String::from_utf8(chartex_xml(&e).unwrap_or_default()).unwrap_or_default();
        assert!(built.contains("<cx:geoCache") && built.contains("ZGVja2NyYWZ0LXRlc3Q=") && built.contains("colorVal"), "{built}");
        assert!(!built.contains("<cx:axis"), "{built}");
        let back = crate::read::read_chartex_xml(built.as_bytes()).expect("the rebuilt part reads");
        assert_eq!(back.kind, ChartType::RegionMap);
        assert_eq!(back.series.first().and_then(|s| s.values.get(1).copied().flatten()), Some(20.0));
    }
}

#[cfg(test)]
mod tests {
    use deckcraft_color::{ColorTransform, Rgba};
    use deckcraft_model::ColorRef;
    use deckcraft_model::chart::{Chart, ChartType, Series};

    /// Gridlines and the category axis are written as they are drawn; the value axis has no line.
    #[test]
    fn gridlines_and_axis_lines_are_styled() {
        let mut c = Chart::sample(ChartType::Column);
        c.gridlines = true;
        c.minor_gridlines = true;
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        assert!(xml.contains(r#"<c:majorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="D9D9D9"/>"#), "{xml}");
        assert!(xml.contains(r#"<c:minorGridlines><c:spPr><a:ln w="9525"><a:solidFill><a:srgbClr val="F2F2F2"/>"#), "{xml}");
        assert_eq!(xml.matches("<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>").count(), 1, "{xml}");
    }

    #[test]
    fn scatter_x_axis_is_styled_and_value_axis_is_hidden() {
        let xml = String::from_utf8(super::chart_xml(&Chart::sample(ChartType::Scatter)).0).unwrap();
        assert_eq!(xml.matches("<a:noFill/>").count(), 1, "{xml}");
        let x_axis = xml.split("<c:valAx>").nth(1).unwrap_or_default();
        assert!(!x_axis.split("</c:valAx>").next().unwrap_or_default().contains("<a:noFill/>"), "the X axis keeps its line: {xml}");
    }

    /// A chart made here gets the sizes it is drawn at, scaled to its frame, where it sets none;
    /// its own sizes and an imported chart's are kept.
    #[test]
    fn drawn_text_sizes_fill_only_the_gaps() {
        let mut c = Chart::sample(ChartType::Column);
        super::fill_drawn_text_sizes(&mut c, 440.0, 220.0);
        assert_eq!((c.text_size, c.title_size), (Some(10.0), Some(18.0)));
        let mut big = Chart::sample(ChartType::Column);
        super::fill_drawn_text_sizes(&mut big, 880.0, 440.0);
        assert!(big.text_size > c.text_size, "a larger frame draws larger labels");
        let mut c = Chart::sample(ChartType::Column);
        c.text_size = Some(12.0);
        c.chart_text_size = Some(15.0);
        super::fill_drawn_text_sizes(&mut c, 440.0, 220.0);
        assert_eq!((c.text_size, c.title_size), (Some(12.0), Some(18.0)), "15 pt chart text: title at 1.2 times");
        let mut c = Chart { implicit_format: true, ..Chart::sample(ChartType::Column) };
        super::fill_drawn_text_sizes(&mut c, 440.0, 220.0);
        assert_eq!((c.text_size, c.title_size), (None, None));
        let mut c = Chart::sample(ChartType::Column);
        super::fill_drawn_text_sizes(&mut c, f64::NAN, f64::NAN);
        assert!(c.text_size.is_none_or(f64::is_finite));
    }

    /// The label size goes in the axes' and legend's `c:txPr` and the title size in its runs, and
    /// both read back as written.
    #[test]
    fn chart_text_sizes_are_written_and_read_back() {
        let mut c = Chart::sample(ChartType::Column);
        c.title = Some("Chart title".into());
        c.legend = Some("r".into());
        c.title_size = Some(24.0);
        c.text_size = Some(11.0);
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        let title = xml.split("<c:title>").nth(1).and_then(|t| t.split("</c:title>").next()).unwrap_or_default();
        assert!(title.contains(r#"sz="2400""#), "{xml}");
        for tag in ["c:catAx", "c:valAx", "c:legend"] {
            let part = xml.split(&format!("<{tag}>")).nth(1).and_then(|t| t.split(&format!("</{tag}>")).next()).unwrap_or_default();
            assert!(part.contains(r#"sz="1100""#), "{tag}: {xml}");
        }
        let back = crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap();
        assert_eq!((back.text_size, back.title_size), (c.text_size, c.title_size));
    }

    /// Pie data labels keep the colour they are drawn in, the chart's text colour.
    #[test]
    fn pie_data_labels_keep_their_drawn_colour() {
        let mut c = Chart::sample(ChartType::Pie);
        c.data_labels = true;
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        let labels = xml.split("<c:dLbls>").nth(1).and_then(|t| t.split("</c:dLbls>").next()).unwrap_or_default();
        assert!(labels.contains(r#"<a:schemeClr val="tx1"><a:lumMod val="65000"/>"#), "{labels}");
    }

    #[test]
    fn manual_plot_layout_round_trips() {
        let mut chart = Chart::sample(ChartType::Column);
        chart.manual_layout = Some(deckcraft_model::chart::ManualLayout {
            x: 0.1108,
            y: 0.3284,
            width: 0.8824,
            height: 0.5071,
            target: deckcraft_model::chart::ManualLayoutTarget::Inner,
        });
        let xml = super::chart_xml(&chart).0;
        let text = String::from_utf8(xml.clone()).unwrap();
        assert!(text.contains("<c:layoutTarget val=\"inner\"/>"));
        assert_eq!(crate::read::chart::read_chart_xml(&xml).unwrap().manual_layout, chart.manual_layout);

        if let Some(layout) = chart.manual_layout.as_mut() {
            layout.width = f64::NAN;
        }
        let text = String::from_utf8(super::chart_xml(&chart).0).unwrap();
        assert!(!text.contains("manualLayout") && text.contains("<c:layout/>"));
    }
    #[test]
    fn export_cost_counts_the_caches_each_group_writes() {
        let s = Series { values: vec![Some(1.0); 600], ..Default::default() };
        let mut c = Chart::sample(ChartType::Column);
        c.categories = vec!["a".into(); 1000];
        // Category and value caches: 1,000 + 600, however the series is stored.
        assert_eq!(super::series_points(&c, &s, super::Group::Bar), 1600);
        // A bubble series without x values or sizes still writes three value-length caches.
        assert_eq!(super::series_points(&c, &s, super::Group::Bubble), 1800);
        assert_eq!(super::series_points(&c, &s, super::Group::Scatter), 1200);
        let s = Series { values: vec![Some(1.0); 600], x_values: vec![Some(1.0); 5], sizes: vec![Some(1.0); 7], ..Default::default() };
        assert_eq!(super::series_points(&c, &s, super::Group::Bubble), 612);
    }

    /// Pie label parts (category name and percentage, a separator) survive a save and reopen.
    #[test]
    fn pie_label_parts_round_trip() {
        let mut c = Chart::sample(ChartType::Pie);
        c.data_labels = true;
        c.label_parts =
            Some(deckcraft_model::chart::LabelParts { category: true, percent: true, separator: Some("; ".into()), ..Default::default() });
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        assert!(xml.contains(r#"<c:showCatName val="1"/>"#) && xml.contains("<c:separator>; </c:separator>"), "{xml}");
        let back = crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap();
        let want = c.pie_label_text(0, 0);
        assert!(want.as_deref().is_some_and(|t| t.contains("; ") && t.ends_with('%')), "{want:?}");
        assert_eq!(back.pie_label_text(0, 0), want);
    }

    /// The chart's text colour is written where PowerPoint keeps it (`c:txPr` on the axes, legend,
    /// data labels and chart, the title's run defaults) and read back as the same colour.
    #[test]
    fn chart_text_colour_round_trips() {
        let mut c = Chart::sample(ChartType::Column);
        c.title = Some("Revenue".into());
        c.legend = Some("b".into());
        c.data_labels = true;
        c.axis_titles = (Some("Quarter".into()), Some("EUR".into()));
        let tinted = ColorRef::scheme(deckcraft_model::SchemeSlot::Accent2).with(ColorTransform::LumMod(75000));
        c.text_color = Some(tinted.clone());
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        // Axes (2), legend, data labels and the chart root; a title keeps it in its rich text.
        assert!(xml.matches("<c:txPr>").count() >= 5, "{xml}");
        assert!(xml.contains(r#"<a:schemeClr val="accent2"><a:lumMod val="75000"/></a:schemeClr>"#), "{xml}");
        assert!(xml.contains("<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr><a:solidFill>"), "{xml}");
        assert_eq!(crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap().text_color, Some(tinted));
        // An RGB colour and no colour at all round-trip too.
        c.text_color = Some(ColorRef::rgb(Rgba::rgb(255, 255, 255)));
        let xml = super::chart_xml(&c).0;
        assert_eq!(crate::read::chart::read_chart_xml(&xml).unwrap().text_color, c.text_color);
        // No colour on a chart made here: the colour it is drawn with is written.
        c.text_color = None;
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        let grey = ColorRef::scheme(deckcraft_model::SchemeSlot::Tx1).with(ColorTransform::LumMod(65000)).with(ColorTransform::LumOff(35000));
        assert_eq!(crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap().text_color, Some(grey));
        // No colour on an imported chart (PowerPoint's implicit defaults): nothing is written.
        c.implicit_format = true;
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        assert!(!xml.contains("<c:txPr>"), "{xml}");
        assert_eq!(crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap().text_color, None);
    }

    /// An imported chart's `c:txPr` colour survives an edit that rebuilds the part from the model
    /// (the colour used to be read but never written, so a save after any edit lost it).
    #[test]
    fn imported_text_colour_survives_an_edit_and_a_save() {
        let xml = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:ser><c:idx val="0"/><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr><a:solidFill><a:schemeClr val="tx1"><a:lumMod val="65000"/><a:lumOff val="35000"/></a:schemeClr></a:solidFill></a:defRPr></a:pPr></a:p></c:txPr><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:crossAx val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#;
        let c = crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap();
        let grey = ColorRef::scheme(deckcraft_model::SchemeSlot::Tx1).with(ColorTransform::LumMod(65000)).with(ColorTransform::LumOff(35000));
        assert_eq!(c.text_color, Some(grey.clone()));
        // Unchanged: the part is written back as read.
        assert!(super::chart_xml(&c).1);
        // Edited (a title; the editor drops `raw` on any edit): rebuilt with the colour.
        let mut e = c.clone();
        e.title = Some("Units".into());
        e.raw = None;
        let (out, kept) = super::chart_xml(&e);
        assert!(!kept);
        let back = crate::read::chart::read_chart_xml(&out).unwrap();
        assert_eq!(back.text_color, Some(grey));
        assert_eq!(back.title.as_deref(), Some("Units"));
    }

    /// A legend entry the file deletes (`c:legendEntry/c:delete`, ECMA-376 Part 1 §21.2.2.40: a
    /// bare element means true) is read, and a rebuilt part writes it back deleted, with no `c:txPr`
    /// (the schema takes one or the other). `val="0"` with no text of its own is not kept.
    #[test]
    fn a_deleted_legend_entry_is_read_and_written_back() {
        let xml = |entries: &str| {
            format!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:lineChart><c:grouping val="standard"/><c:ser><c:idx val="0"/><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:ser><c:idx val="1"/><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>2</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/>{entries}<c:overlay val="0"/></c:legend></c:chart></c:chartSpace>"#
            )
        };
        let deleted = |idx: u32| deckcraft_model::chart::LegendEntry { idx, deleted: true, ..Default::default() };
        let read = |entries: &str| crate::read::chart::read_chart_xml(xml(entries).as_bytes()).unwrap().legend_entries;
        assert_eq!(read(r#"<c:legendEntry><c:idx val="1"/><c:delete val="1"/></c:legendEntry>"#), vec![deleted(1)]);
        assert_eq!(read(r#"<c:legendEntry><c:idx val="1"/><c:delete val="true"/></c:legendEntry>"#), vec![deleted(1)]);
        assert_eq!(read(r#"<c:legendEntry><c:idx val="1"/><c:delete/></c:legendEntry>"#), vec![deleted(1)], "a bare c:delete");
        assert!(read(r#"<c:legendEntry><c:idx val="1"/><c:delete val="0"/></c:legendEntry>"#).iter().all(|e| !e.deleted));
        let both = r#"<c:legendEntry><c:idx val="0"/><c:delete val="1"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="2000"/></a:pPr></a:p></c:txPr></c:legendEntry><c:legendEntry><c:idx val="1"/><c:delete val="1"/></c:legendEntry>"#;
        let c = crate::read::chart::read_chart_xml(xml(both).as_bytes()).unwrap();
        assert_eq!(c.legend_entries, vec![deleted(0), deleted(1)], "an entry's own text does not undo its deletion");

        // A rebuilt part writes each deleted entry as idx then delete, with no text.
        let mut e = c.clone();
        e.title = Some("Units".into());
        e.raw = None;
        let (out, kept) = super::chart_xml(&e);
        assert!(!kept);
        let s = String::from_utf8(out.clone()).unwrap();
        for idx in [0, 1] {
            assert!(s.contains(&format!(r#"<c:legendEntry><c:idx val="{idx}"/><c:delete val="1"/></c:legendEntry>"#)), "{s}");
        }
        assert_eq!(crate::read::chart::read_chart_xml(&out).unwrap().legend_entries, c.legend_entries, "and reads back deleted");

        // The model's JSON gains no key for an entry that is not deleted.
        let json = serde_json::to_string(&deckcraft_model::chart::LegendEntry { idx: 0, size: Some(12.0), ..Default::default() }).unwrap();
        assert!(!json.contains("deleted"), "{json}");
        assert!(serde_json::to_string(&deleted(1)).unwrap().contains(r#""deleted":true"#));
    }

    /// #2067: a legend entry's own text (`c:legendEntry/c:txPr`: size, bold, colour) is read, and
    /// an edit that rebuilds the part writes it back, in schema order before `c:overlay`.
    #[test]
    fn legend_entry_text_is_read_and_survives_an_edit() {
        let entry = |idx: u32, rgb: &str| {
            format!(
                r#"<c:legendEntry><c:idx val="{idx}"/><c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz="2000" b="1"><a:solidFill><a:srgbClr val="{rgb}"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang="en-US"/></a:p></c:txPr></c:legendEntry>"#
            )
        };
        let xml = format!(
            r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:lineChart><c:grouping val="standard"/><c:ser><c:idx val="0"/><c:val><c:numRef><c:numCache><c:ptCount val="1"/><c:pt idx="0"><c:v>1</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:lineChart><c:catAx><c:axId val="1"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:crossAx val="1"/></c:valAx></c:plotArea><c:legend><c:legendPos val="r"/>{}{}<c:legendEntry><c:idx val="2"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr/></a:pPr></a:p></c:txPr></c:legendEntry><c:overlay val="0"/><c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1200"><a:solidFill><a:srgbClr val="7F7F7F"/></a:solidFill></a:defRPr></a:pPr></a:p></c:txPr></c:legend></c:chart></c:chartSpace>"#,
            entry(0, "C00000"),
            entry(1, "00B050")
        );
        let c = crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap();
        let want = |idx: u32, rgb: (u8, u8, u8)| deckcraft_model::chart::LegendEntry {
            idx,
            deleted: false,
            size: Some(20.0),
            bold: Some(true),
            color: Some(ColorRef::rgb(Rgba::rgb(rgb.0, rgb.1, rgb.2))),
        };
        // The third entry sets nothing of its own and is not kept.
        assert_eq!(c.legend_entries, vec![want(0, (0xC0, 0, 0)), want(1, (0, 0xB0, 0x50))]);
        assert_eq!(c.text_size, Some(12.0), "the legend's own size stays the legend's");
        let mut e = c.clone();
        e.title = Some("Units".into());
        e.raw = None;
        let (out, kept) = super::chart_xml(&e);
        assert!(!kept);
        let s = String::from_utf8(out.clone()).unwrap();
        let legend = &s[s.find("<c:legend>").unwrap()..];
        let (pos, entry0, overlay) =
            (legend.find("<c:legendPos").unwrap(), legend.find("<c:legendEntry>").unwrap(), legend.find("<c:overlay").unwrap());
        assert!(pos < entry0 && entry0 < overlay, "{s}");
        assert_eq!(crate::read::chart::read_chart_xml(&out).unwrap().legend_entries, c.legend_entries);
        // None: nothing written.
        e.legend_entries.clear();
        assert!(!String::from_utf8(super::chart_xml(&e).0).unwrap().contains("legendEntry"));
        // The paragraph's own properties win over the list style's, which come first in the XML.
        let listed = xml.replacen(
            r#"<c:legendEntry><c:idx val="0"/><c:txPr><a:bodyPr/><a:lstStyle/>"#,
            r#"<c:legendEntry><c:idx val="0"/><c:txPr><a:bodyPr/><a:lstStyle><a:lvl1pPr><a:defRPr sz="1200" b="0"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:defRPr></a:lvl1pPr></a:lstStyle>"#,
            1,
        );
        assert_ne!(listed, xml, "the list style was put in");
        let c = crate::read::chart::read_chart_xml(listed.as_bytes()).unwrap();
        assert_eq!(c.legend_entries[0], want(0, (0xC0, 0, 0)), "the paragraph's 20 pt, bold, C00000");
        // A size reads back as it was written, within the reader's 1-400 pt.
        for (size, back) in [(20.5, 20.5), (400.0, 400.0), (500.0, 400.0)] {
            let mut e = c.clone();
            e.raw = None;
            e.legend_entries = vec![deckcraft_model::chart::LegendEntry { idx: 0, deleted: false, size: Some(size), bold: None, color: None }];
            let written = super::chart_xml(&e).0;
            let sz = format!(r#"sz="{}""#, (back * 100.0) as u32);
            assert!(String::from_utf8_lossy(&written).contains(&sz), "{size} pt is written as {sz}");
            let back_size = crate::read::chart::read_chart_xml(&written).unwrap().legend_entries[0].size;
            assert_eq!(back_size, Some(back), "{size} pt");
        }
    }

    #[test]
    fn rebuilt_chart_keeps_each_axis_text_size() {
        // As read from a chart space at 18 pt whose category axis alone says 10 pt.
        let mut c = Chart::sample(ChartType::Column);
        c.text_size = Some(10.0);
        c.chart_text_size = Some(18.0);
        c.cat_label_text.size = Some(10.0);
        c.val_label_text.size = Some(18.0);
        c.raw = None;
        let back = crate::read::chart::read_chart_xml(&super::chart_xml(&c).0).unwrap();
        assert_eq!((back.val_label_text.size, back.cat_label_text.size), (Some(18.0), Some(10.0)));
        assert_eq!(back.chart_text_size, Some(18.0));
    }

    #[test]
    fn rebuilt_chart_keeps_label_positions_and_point_overrides() {
        use deckcraft_model::chart::{LabelPos, PointLabel};
        let mut c = Chart::sample(ChartType::Scatter);
        c.raw = None;
        c.series[0].data_labels = Some(true);
        c.series[0].label_pos = Some(LabelPos::Left);
        let labels = vec![
            (0, PointLabel { pos: Some(LabelPos::Top), deleted: false, ..Default::default() }),
            (1, PointLabel { pos: None, deleted: true, ..Default::default() }),
        ];
        c.series[0].point_labels = labels.clone();
        let back = crate::read::chart::read_chart_xml(&super::chart_xml(&c).0).unwrap();
        assert_eq!(back.series[0].label_pos, Some(LabelPos::Left));
        assert_eq!(back.series[0].point_labels, labels);
        assert_eq!(back.series[0].data_labels, Some(true));
    }

    #[test]
    fn rebuilt_chart_keeps_date_categories() {
        let mut c = Chart::sample(ChartType::Line);
        c.categories = vec!["35799".into(), "35800".into()];
        c.category_format = Some("m/d/yy".into());
        c.date1904 = true;
        c.raw = None;
        let back = crate::read::chart::read_chart_xml(&super::chart_xml(&c).0).unwrap();
        assert!(back.date1904);
        assert_eq!(back.category_format.as_deref(), Some("m/d/yy"));
        assert_eq!(back.category_label(0), "1/5/02");
        // Text categories under a date format stay text.
        c.categories = vec!["North".into(), "35800".into()];
        let back = crate::read::chart::read_chart_xml(&super::chart_xml(&c).0).unwrap();
        assert_eq!(back.categories, ["North", "35800"]);
        assert_eq!(back.category_label(0), "North");
    }

    #[test]
    fn reversed_category_axis_round_trips() {
        let mut c = Chart::sample(ChartType::Bar);
        c.cat_reversed = true;
        let xml = super::chart_xml(&c).0;
        assert!(String::from_utf8_lossy(&xml).contains(r#"<c:orientation val="maxMin"/>"#));
        assert!(crate::read::chart::read_chart_xml(&xml).unwrap().cat_reversed);
        c.cat_reversed = false;
        assert!(!crate::read::chart::read_chart_xml(&super::chart_xml(&c).0).unwrap().cat_reversed);
    }

    #[test]
    fn value_axis_reversal_and_crossings_round_trip() {
        use deckcraft_model::chart::AxisCrossing;
        let mut c = Chart::sample(ChartType::Column);
        let plain = String::from_utf8_lossy(&super::chart_xml(&c).0).into_owned();
        assert!(!plain.contains("crossesAt") && !plain.contains("maxMin"), "defaults write today's XML");
        c.y_reversed = true;
        c.cat_crosses = AxisCrossing::At(2.75);
        c.val_crosses = AxisCrossing::Max;
        let back = crate::read::chart::read_chart_xml(&super::chart_xml(&c).0).unwrap();
        assert!(back.y_reversed);
        assert_eq!(back.cat_crosses, AxisCrossing::At(2.75));
        assert_eq!(back.val_crosses, AxisCrossing::Max);
        c.cat_crosses = AxisCrossing::At(f64::NAN);
        assert_eq!(crate::read::chart::read_chart_xml(&super::chart_xml(&c).0).unwrap().cat_crosses, AxisCrossing::AutoZero);
    }

    const BAR3D: &str = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart><c:autoTitleDeleted val="1"/><c:view3D>VIEW</c:view3D><c:plotArea><c:bar3DChart><c:barDir val="col"/><c:grouping val="standard"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:tx><c:v>A</c:v></c:tx><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>2</c:v></c:pt></c:numLit></c:val></c:ser><c:ser><c:idx val="1"/><c:tx><c:v>B</c:v></c:tx><c:val><c:numLit><c:ptCount val="1"/><c:pt idx="0"><c:v>3</c:v></c:pt></c:numLit></c:val></c:ser>GAP<c:axId val="1"/><c:axId val="2"/><c:axId val="3"/></c:bar3DChart><c:catAx><c:axId val="1"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:crossAx val="1"/></c:valAx><c:serAx><c:axId val="3"/><c:crossAx val="2"/></c:serAx></c:plotArea></c:chart></c:chartSpace>"#;

    fn bar3d(view: &str, gap: &str) -> Chart {
        crate::read::chart::read_chart_xml(BAR3D.replace("VIEW", view).replace("GAP", gap).as_bytes()).unwrap()
    }

    #[test]
    fn a_3d_view_without_rotation_is_powerpoints_default() {
        let v = bar3d(r#"<c:perspective val="30"/>"#, "").view3d.unwrap();
        assert_eq!((v.rot_x, v.rot_y, v.perspective, v.depth_percent, v.gap_depth), (15.0, 20.0, 30.0, 100.0, 150.0));
        assert!(!v.right_angle_axes);
        assert!(v.series_rows, "grouping=standard puts each series in its own row");
        assert_eq!(v.bar_shape, deckcraft_model::chart::BarShape::Box);
    }

    #[test]
    fn a_3d_view_is_read() {
        let c = bar3d(
            r#"<c:rotX val="30"/><c:rotY val="40"/><c:depthPercent val="200"/><c:rAngAx val="1"/>"#,
            r#"<c:gapDepth val="50"/><c:shape val="cylinder"/>"#,
        );
        assert_eq!(c.kind, ChartType::Column);
        let v = c.view3d.unwrap();
        assert_eq!((v.rot_x, v.rot_y, v.depth_percent, v.gap_depth), (30.0, 40.0, 200.0, 50.0));
        assert!(v.right_angle_axes);
        assert_eq!(v.bar_shape, deckcraft_model::chart::BarShape::Cylinder);
    }

    #[test]
    fn a_2d_bar_chart_has_no_3d_view() {
        let c = Chart::sample(ChartType::Column);
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        assert!(!xml.contains("view3D") && !xml.contains("bar3DChart") && !xml.contains("serAx") && !xml.contains("gapDepth"), "{xml}");
        assert_eq!(crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap().view3d, None);
    }

    #[test]
    fn an_edited_3d_chart_stays_3d() {
        let mut c = bar3d(r#"<c:rotX val="30"/><c:rotY val="40"/><c:depthPercent val="200"/><c:rAngAx val="1"/>"#, r#"<c:gapDepth val="50"/>"#);
        let view = c.view3d.clone();
        if let Some(v) = c.series[0].values.get_mut(0) {
            *v = Some(7.0);
        }
        let (bytes, kept) = super::chart_xml(&c);
        assert!(!kept, "an edited chart is rebuilt");
        let xml = String::from_utf8(bytes).unwrap();
        for tag in
            ["<c:view3D>", "<c:bar3DChart>", "<c:gapDepth val=\"50\"/>", "<c:shape val=\"box\"/>", "<c:serAx>", "<c:grouping val=\"standard\"/>"]
        {
            assert!(xml.contains(tag), "{tag} in {xml}");
        }
        assert!(!xml.contains("<c:overlap"), "c:bar3DChart has no c:overlap");
        let back = crate::read::chart::read_chart_xml(xml.as_bytes()).unwrap();
        assert_eq!(back.view3d, view);
        assert_eq!(back.series[0].values[0], Some(7.0));
        // Clustered: one row, no series axis.
        let mut c = back;
        if let Some(v) = c.view3d.as_mut() {
            v.series_rows = false;
        }
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        assert!(xml.contains("<c:bar3DChart>") && xml.contains(r#"<c:grouping val="clustered"/>"#) && !xml.contains("serAx"), "{xml}");
    }

    #[test]
    fn clustered_3d_column_saves_no_trendline() {
        let mut c = bar3d(r#"<c:rotX val="15"/><c:rotY val="20"/>"#, "");
        if let Some(v) = c.view3d.as_mut() {
            v.series_rows = false;
        }
        c.series[0].trendlines = vec![deckcraft_model::chart::Trendline::default()];
        let xml = String::from_utf8(super::chart_xml(&c).0).unwrap();
        assert!(xml.contains("<c:bar3DChart>") && xml.contains(r#"<c:grouping val="clustered"/>"#), "{xml}");
        assert!(!xml.contains("<c:trendline"), "{xml}");
        assert_eq!(c.series[0].trendlines.len(), 1, "the model keeps it");
    }
}

#[cfg(test)]
mod explosion_tests {
    use super::*;

    #[test]
    fn explosion_is_bounded_and_rebuilt_with_or_without_point_fills() {
        for group in ["pieChart", "pie3DChart", "doughnutChart", "ofPieChart"] {
            let xml = format!(
                r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart><c:plotArea><c:{group}><c:ser><c:idx val="0"/><c:order val="0"/><c:explosion val="9999"/><c:dPt><c:idx val="0"/><c:explosion val="-20"/><c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr></c:dPt><c:dPt><c:idx val="1"/><c:explosion val="30"/></c:dPt><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>1</c:v></c:pt><c:pt idx="1"><c:v>1</c:v></c:pt></c:numLit></c:val></c:ser></c:{group}></c:plotArea></c:chart></c:chartSpace>"#
            );
            let mut c = crate::read::chart::read_chart_xml(xml.as_bytes()).expect("synthetic chart");
            let s = c.series.first().expect("series");
            assert_eq!(s.explosion, Some(400));
            assert_eq!(s.point_explosion, [(0, 0), (1, 30)]);
            // Force the model writer instead of the unchanged XML passthrough.
            c.raw = None;
            let out = chart_xml(&c).0;
            let text = std::str::from_utf8(&out).expect("XML");
            assert!(text.contains(r#"<c:explosion val="400"/><c:dPt>"#));
            assert!(text.contains(r#"<c:explosion val="0"/><c:spPr>"#));
            let back = crate::read::chart::read_chart_xml(&out).expect("rebuilt chart");
            let s = back.series.first().expect("series");
            assert_eq!(s.explosion, Some(400));
            assert_eq!(s.point_explosion, [(0, 0), (1, 30)]);
            assert_eq!(s.point_fills.len(), 1);
        }
    }
}

#[cfg(test)]
mod chartex_title_tests {
    use super::*;

    /// A rebuilt Office 2016 chart writes the title's weight only when it is bold (regular is the
    /// default), and keeps a style-part weight in the style part.
    #[test]
    fn chartex_title_weight_is_written() {
        let mut c = Chart::sample(ChartType::Waterfall);
        c.title = Some("Flow".into());
        c.title_bold = Some(true);
        let xml = String::from_utf8(super::build_chartex(&c)).unwrap_or_default();
        assert!(xml.contains(r#"<a:defRPr b="1"/>"#), "{xml}");
        c.title_bold = Some(false);
        let xml = String::from_utf8(super::build_chartex(&c)).unwrap_or_default();
        assert!(!xml.contains("cx:txPr"), "{xml}");
        // The style part's title weight is set to the title's, so the rebuilt part reads it back.
        let style = r#"<cs:chartStyle xmlns:cs="http://schemas.microsoft.com/office/drawing/2012/chartStyle"><cs:title><cs:lnRef idx="0"/><cs:defRPr sz="1862"/></cs:title></cs:chartStyle>"#;
        c.kept.rels.push(deckcraft_model::chart::ChartRel {
            id: "rId2".into(),
            rel_type: "http://schemas.microsoft.com/office/2011/relationships/chartStyle".into(),
            target: "style1.xml".into(),
            part: "ppt/charts/style1.xml".into(),
            external: false,
        });
        c.kept.parts.push(deckcraft_model::chart::ChartPart {
            name: "ppt/charts/style1.xml".into(),
            content_type: "application/vnd.ms-office.chartstyle+xml".into(),
            bytes: style.as_bytes().to_vec(),
            native_entry: None,
        });
        let out = String::from_utf8(super::chartex_style_part(&c).map(|(_, x)| x).unwrap_or_default()).unwrap_or_default();
        assert!(out.contains(r#"<cs:defRPr sz="1862" b="0"/>"#), "{out}");
        c.title_bold = Some(true);
        let out = String::from_utf8(super::chartex_style_part(&c).map(|(_, x)| x).unwrap_or_default()).unwrap_or_default();
        assert!(out.contains(r#"<cs:defRPr sz="1862" b="1"/>"#), "{out}");
    }
}

#[cfg(test)]
mod cache_cap_tests {
    use super::*;

    #[test]
    fn a_chartex_part_stops_adding_series_past_excels_point_count() {
        const { assert!(MAX_CHARTEX_POINTS >= 255 * 32_000) };
        let mut c = Chart::sample(ChartType::Waterfall);
        c.categories = vec![String::new(); 32_000];
        let mut s = c.series[0].clone();
        s.values = Vec::new();
        c.series = vec![s; 300];
        // 32,000 categories per series: 255 fit exactly, the 256th does not.
        assert_eq!(chartex_series_within_budget(&c), 255);
        c.series.truncate(3);
        assert_eq!(chartex_series_within_budget(&c), 3);
    }

    /// A cache longer than the cap is cut, never refused; anything a real chart holds (32,000
    /// points per series) is far under it. Zero-sized elements, so the test allocates nothing.
    #[test]
    fn caches_are_cut_at_the_cap_not_refused() {
        const { assert!(MAX_CACHE_POINTS >= 32_000) };
        let over = vec![(); MAX_CACHE_POINTS + 1];
        assert_eq!(capped(&over).len(), MAX_CACHE_POINTS);
        let real = vec![(); 32_000];
        assert_eq!(capped(&real).len(), 32_000);
    }
}

#[cfg(test)]
mod workbook_tests {
    use super::*;

    /// Cells of the workbook's first sheet by reference (`B2`), as written (number or text).
    fn sheet_cells(xlsx: &[u8]) -> BTreeMap<String, String> {
        let pkg = crate::opc::Package::open(xlsx).unwrap();
        let book = pkg.rels("").first_of("officeDocument").unwrap().target.clone();
        let sheet = pkg.rels(&book).first_of("worksheet").unwrap().target.clone();
        let doc = pkg.xml(&sheet).unwrap();
        let mut found = vec![];
        doc.root.find_all("c", &mut found);
        found
            .into_iter()
            .map(|c| {
                let v = c.child("v").map(|v| v.text()).or_else(|| c.find("t").map(|t| t.text())).unwrap_or_default();
                (c.attr("r").unwrap().to_string(), v)
            })
            .collect()
    }

    /// The cells a one-column formula covers: `Sheet1!$B$2:$B$5` → B2, B3, B4, B5.
    fn formula_cells(f: &str) -> Vec<String> {
        let refs = f.strip_prefix("Sheet1!").unwrap();
        let cell = |r: &str| {
            let r = r.replace('$', "");
            let split = r.find(|ch: char| ch.is_ascii_digit()).unwrap();
            (r[..split].to_string(), r[split..].parse::<usize>().unwrap())
        };
        let (a, b) = refs.split_once(':').unwrap_or((refs, refs));
        let ((ca, ra), (cb, rb)) = (cell(a), cell(b));
        assert_eq!(ca, cb, "{f}");
        (ra..=rb).map(|r| format!("{ca}{r}")).collect()
    }

    /// Every cached value of the chart part is in the workbook cell its formula points to.
    fn assert_formulas_match(c: &Chart) {
        let xml = build_chart_xml(c, None, Some("rId1"), None);
        let book = sheet_cells(&workbook_xlsx(c).unwrap());
        let doc = crate::xml::parse(&xml).unwrap();
        assert!(doc.root.child("externalData").and_then(|e| e.attr("r:id")) == Some("rId1"));
        let mut refs = vec![];
        doc.root.find_all("strRef", &mut refs);
        doc.root.find_all("numRef", &mut refs);
        assert!(!refs.is_empty());
        for r in refs {
            let cells = formula_cells(&r.child("f").unwrap().text());
            let mut pts = vec![];
            r.find_all("pt", &mut pts);
            for pt in pts {
                let i = pt.u32("idx").unwrap() as usize;
                let cached = pt.child("v").unwrap().text();
                let at = &cells[i];
                assert_eq!(book.get(at).map(String::as_str).unwrap_or(""), cached, "{:?}: {at}", c.kind);
            }
        }
    }

    #[test]
    fn workbook_holds_the_cached_data() {
        for kind in
            [ChartType::Column, ChartType::StackedBar, ChartType::Line, ChartType::Pie, ChartType::Scatter, ChartType::Bubble, ChartType::Radar]
        {
            assert_formulas_match(&Chart::sample(kind));
        }
        let mut combo = Chart::sample(ChartType::Column);
        combo.kind = ChartType::Combo;
        combo.series[1].kind = Some(ChartType::Line);
        assert_formulas_match(&combo);
        // Scatter series with their own X values, and several bubble series, never share cells.
        let mut scatter = Chart::sample(ChartType::Scatter);
        scatter.series[1].x_values = vec![Some(10.0), Some(20.0), Some(30.0), Some(40.0)];
        assert_formulas_match(&scatter);
        let mut bubbles = Chart::sample(ChartType::Bubble);
        bubbles.series = Chart::sample(ChartType::Column).series;
        bubbles.series[0].sizes = vec![Some(3.0), Some(1.0), Some(2.0), Some(5.0)];
        assert_formulas_match(&bubbles);
        bubbles.series[2].x_values = vec![Some(0.5), Some(1.5), Some(2.5), Some(3.5)];
        assert_formulas_match(&bubbles);
    }

    #[test]
    fn workbook_layout_is_the_familiar_one() {
        let c = Chart::sample(ChartType::Column);
        let book = sheet_cells(&workbook_xlsx(&c).unwrap());
        assert_eq!(book.get("A2").map(String::as_str), Some("Q1"));
        assert_eq!(book.get("B1").map(String::as_str), Some("Series 1"));
        assert_eq!(book.get("D5").map(String::as_str), Some("5.1"));
        assert!(!book.contains_key("A1"));
        assert!(workbook_xlsx(&Chart::default()).is_none());
    }

    #[test]
    fn multi_level_categories_sit_left_of_the_series() {
        let mut c = Chart::sample(ChartType::Column);
        c.category_levels = vec![vec!["H1".into(), String::new(), "H2".into(), String::new()]];
        let book = sheet_cells(&workbook_xlsx(&c).unwrap());
        assert_eq!(book.get("A2").map(String::as_str), Some("H1"));
        assert_eq!(book.get("A4").map(String::as_str), Some("H2"));
        assert_eq!(book.get("B2").map(String::as_str), Some("Q1"));
        assert_eq!(book.get("C1").map(String::as_str), Some("Series 1"));
        let xml = String::from_utf8(build_chart_xml(&c, None, Some("rId1"), None)).unwrap();
        assert!(xml.contains("<c:f>Sheet1!$A$2:$B$5</c:f>") && xml.contains("<c:f>Sheet1!$C$2:$C$5</c:f>"), "{xml}");
    }

    #[test]
    fn unchanged_chart_keeps_its_part() {
        let first = build_chart_xml(&Chart::sample(ChartType::Column), None, Some("rId7"), None);
        // The chart as an import leaves it: read back from the part, which it keeps.
        let doc = crate::xml::parse(&first).unwrap();
        let mut read = crate::read::chart_from_el(&doc.root).unwrap();
        read.raw = Some(String::from_utf8(first.clone()).unwrap());
        assert!(read.source.is_some());
        assert!(kept_chart_xml(&read).is_some());
        // Edited data: the part is rewritten from the model.
        let mut edited = read.clone();
        edited.series[0].values[0] = Some(99.0);
        assert!(kept_chart_xml(&edited).is_none());
        // It still fits the original ranges: one cell to update.
        let src = source(&edited).unwrap();
        assert_eq!(src.edits, vec![Edit { formula: "Sheet1!$B$2:$B$5".into(), index: 0, value: Value::Number(99.0) }]);
    }
}
