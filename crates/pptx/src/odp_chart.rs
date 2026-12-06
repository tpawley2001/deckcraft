//! OpenDocument chart objects (ODF 1.3 Part 3 §11) read as editable charts.
//!
//! An embedded chart object's `content.xml` holds `office:body/office:chart/chart:chart`: its
//! class, a plot area with series that point at cell ranges, and (for a chart embedded in a
//! presentation) its own local data table. The chart type, data, title, legend position, series
//! and data-point colours, the value axis' fixed scale, bar gap and overlap, and data labels are
//! read; other styling is left at the defaults. Anything we can't convert gives `None`, so the
//! caller keeps the frame's replacement picture.

use deckcraft_color::Rgba;
use deckcraft_model::chart::{ChartType, LabelParts, Series};
use deckcraft_model::style::{Fill, Line};
use deckcraft_model::{Chart, ColorRef};

use crate::xml::El;

/// Most rows, columns and points read from a chart's table.
const MAX_CELLS: usize = 1_000;
const MAX_SERIES: usize = 255;
/// Columns `A` through `ZZZ`.
const MAX_COL_LETTERS: usize = 3;

/// A chart built from an embedded object's `content.xml`, or `None` when it isn't a chart we
/// convert (bad XML, another class, no local table, no series with data).
pub(crate) fn chart_from_object(content: &[u8]) -> Option<Chart> {
    let doc = crate::xml::parse(content).ok()?;
    let ch = doc.root.path(&["body", "chart", "chart"])?;
    let plot = ch.child("plot-area")?;
    let props = plot.attr("style-name").and_then(|n| chart_props(&doc.root, n));
    let kind = chart_type(ch.attr("class")?, props)?;
    let grid = Grid::read(ch.child("table")?);

    let mut series = Vec::new();
    for s in plot.children_named("series").take(MAX_SERIES) {
        let values: Vec<Option<f64>> = s.attr("values-cell-range-address").map(|r| grid.numbers(r)).unwrap_or_default();
        let name = s.attr("label-cell-address").and_then(|r| grid.cells(r).into_iter().next().flatten()).map(text_of).unwrap_or_default();
        let name = if name.is_empty() { format!("Series {}", series.len() + 1) } else { name };
        let x_values = match kind {
            ChartType::Scatter => s.child("domain").and_then(|d| d.attr("cell-range-address")).map(|r| grid.numbers(r)).unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut ser = Series { name, values, x_values, ..Default::default() };
        series_style(&doc.root, s, kind, &mut ser);
        series.push(ser);
    }
    if !series.iter().any(|s| s.values.iter().any(Option::is_some)) {
        return None;
    }

    let categories = plot
        .children_named("axis")
        .find(|a| a.attr("dimension") == Some("x"))
        .and_then(|a| a.child("categories"))
        .and_then(|c| c.attr("cell-range-address"))
        .map(|r| grid.cells(r).into_iter().map(category_text).collect::<Vec<_>>())
        .unwrap_or_else(|| {
            let n = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
            (1..=n).map(|i| i.to_string()).collect()
        });

    let mut chart = Chart {
        kind,
        title: ch.child("title").map(paragraphs).filter(|t| !t.is_empty()),
        legend: ch.child("legend").map(|l| legend_pos(l.attr("legend-position")).to_string()),
        categories,
        series,
        ..Default::default()
    };
    if is_bar(kind)
        && let Some(p) = props
    {
        if let Some(g) = percent(p, "gap-width") {
            chart.gap_width = g.clamp(0.0, 500.0) / 100.0;
        }
        if let Some(o) = percent(p, "overlap") {
            chart.overlap = o.clamp(-100.0, 100.0) / 100.0;
        }
    }
    let y_props = plot
        .children_named("axis")
        .find(|a| a.attr("dimension") == Some("y"))
        .and_then(|a| a.attr("style-name"))
        .and_then(|n| chart_props(&doc.root, n));
    if let Some(p) = y_props {
        chart.y_min = fixed(p, "auto-minimum", "minimum");
        chart.y_max = fixed(p, "auto-maximum", "maximum");
        chart.y_major = fixed(p, "auto-interval-major", "interval-major");
    }
    Some(chart)
}

/// Automatic style `name` in the object's own styles.
fn style<'a>(root: &'a El, name: &str) -> Option<&'a El> {
    root.child("automatic-styles")?.children_named("style").find(|s| s.attr("name") == Some(name))
}

/// The `style:chart-properties` of automatic style `name`.
fn chart_props<'a>(root: &'a El, name: &str) -> Option<&'a El> {
    style(root, name)?.child("chart-properties")
}

/// The `style:graphic-properties` of automatic style `name`.
fn graphic_props<'a>(root: &'a El, name: &str) -> Option<&'a El> {
    style(root, name)?.child("graphic-properties")
}

fn is_bar(kind: ChartType) -> bool {
    use ChartType as T;
    matches!(kind, T::Column | T::StackedColumn | T::PercentColumn | T::Bar | T::StackedBar | T::PercentBar)
}

/// An integer-percent chart property (`chart:gap-width`, `chart:overlap`).
fn percent(p: &El, key: &str) -> Option<f64> {
    p.attr(key).and_then(|v| v.trim().trim_end_matches('%').parse::<f64>().ok()).filter(|v| v.is_finite())
}

/// An axis scale value the chart fixes: `key` unless `auto` is "true" (§20.x `chart:auto-*`).
fn fixed(p: &El, auto: &str, key: &str) -> Option<f64> {
    if p.attr(auto) == Some("true") {
        return None;
    }
    p.attr(key).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite())
}

fn rgb(v: &str) -> Option<ColorRef> {
    Rgba::from_hex(v.trim().trim_start_matches('#')).map(ColorRef::rgb)
}

/// A graphic style's area fill: `draw:fill="none"`, or a solid `draw:fill-color` (`draw:fill`
/// solid or absent).
fn area_fill(g: &El) -> Option<Fill> {
    match g.attr("fill") {
        Some("none") => Some(Fill::None),
        Some("solid") | None => g.attr("fill-color").and_then(rgb).map(Fill::solid),
        _ => None,
    }
}

/// A series' own style (fill, line colour, data labels) and its data points' fills.
fn series_style(root: &El, s: &El, kind: ChartType, ser: &mut Series) {
    if let Some(name) = s.attr("style-name") {
        if let Some(g) = graphic_props(root, name) {
            ser.fill = area_fill(g);
            if has_series_line(kind) {
                if g.attr("stroke") == Some("none") {
                    ser.line = Some(Line::none());
                } else if let Some(c) = g.attr("stroke-color").and_then(rgb) {
                    ser.line = Some(Line { fill: Some(Fill::solid(c)), ..Default::default() });
                }
            }
        }
        if let Some(p) = chart_props(root, name) {
            labels(p, ser);
        }
    }
    let mut idx = 0usize;
    for dp in s.children_named("data-point") {
        if idx >= MAX_CELLS {
            break;
        }
        let n = repeat(dp, "repeated").min(MAX_CELLS - idx);
        if let Some(f) = dp.attr("style-name").and_then(|name| graphic_props(root, name)).and_then(area_fill) {
            ser.point_fills.extend((idx..idx + n).map(|i| (i, f.clone())));
        }
        idx += n;
    }
}

/// Kinds whose series draw a line, so a series style's stroke is the series line.
fn has_series_line(kind: ChartType) -> bool {
    use ChartType as T;
    matches!(kind, T::Line | T::LineMarkers | T::StackedLine | T::PercentLine | T::Scatter | T::Radar | T::RadarMarkers)
}

/// `chart:data-label-number` / `-text` / `-series` as the series' own data labels.
fn labels(p: &El, ser: &mut Series) {
    let (value, percent) = match p.attr("data-label-number") {
        Some("value") => (true, false),
        Some("percentage") => (false, true),
        Some("value-and-percentage") => (true, true),
        _ => (false, false),
    };
    let parts = LabelParts {
        value,
        percent,
        category: p.attr("data-label-text") == Some("true"),
        series_name: p.attr("data-label-series") == Some("true"),
        ..Default::default()
    };
    if parts.any() {
        ser.data_labels = Some(true);
        ser.label_parts = Some(parts);
    }
}

fn chart_type(class: &str, props: Option<&El>) -> Option<ChartType> {
    let flag = |k: &str| props.and_then(|p| p.attr(k)) == Some("true");
    let (stacked, percent) = (flag("stacked"), flag("percentage"));
    let pick = |plain, st, pc| {
        if percent {
            pc
        } else if stacked {
            st
        } else {
            plain
        }
    };
    let class = class.strip_prefix("chart:").unwrap_or(class);
    Some(match class {
        // `chart:vertical`: the category axis runs vertically, so the bars are horizontal.
        "bar" if flag("vertical") => pick(ChartType::Bar, ChartType::StackedBar, ChartType::PercentBar),
        "bar" => pick(ChartType::Column, ChartType::StackedColumn, ChartType::PercentColumn),
        "line" if !stacked && !percent => {
            let markers = props.and_then(|p| p.attr("symbol-type")).is_some_and(|v| v != "none");
            if markers { ChartType::LineMarkers } else { ChartType::Line }
        }
        "line" => pick(ChartType::Line, ChartType::StackedLine, ChartType::PercentLine),
        "area" => pick(ChartType::Area, ChartType::StackedArea, ChartType::PercentArea),
        "circle" => ChartType::Pie,
        "ring" => ChartType::Doughnut,
        "scatter" => ChartType::Scatter,
        "radar" => ChartType::Radar,
        "filled-radar" => ChartType::FilledRadar,
        _ => return None,
    })
}

fn legend_pos(v: Option<&str>) -> &'static str {
    match v {
        Some("start") => "l",
        Some("top") => "t",
        Some("bottom") => "b",
        _ => "r",
    }
}

/// The `text:p` paragraphs of an element, joined by line breaks.
fn paragraphs(el: &El) -> String {
    el.children_named("p").map(El::text).collect::<Vec<_>>().join("\n")
}

/// A cell's number (`office:value`), if it has a finite one.
fn number_of(cell: &El) -> Option<f64> {
    cell.attr("office:value").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite())
}

fn text_of(cell: &El) -> String {
    paragraphs(cell)
}

fn category_text(cell: Option<&El>) -> String {
    match cell {
        Some(c) => match number_of(c) {
            Some(v) => format!("{v}"),
            None => text_of(c),
        },
        None => String::new(),
    }
}

/// The local table's cells by row and column, repeats expanded (bounded).
struct Grid<'a> {
    rows: Vec<Vec<&'a El>>,
}

impl<'a> Grid<'a> {
    fn read(t: &'a El) -> Self {
        let mut rows = Vec::new();
        let row_els = t.elements().flat_map(|e| {
            let inner: Vec<&El> = if e.is("table-row") {
                vec![e]
            } else if e.is("table-header-rows") || e.is("table-rows") {
                e.children_named("table-row").collect()
            } else {
                Vec::new()
            };
            inner
        });
        for r in row_els {
            if rows.len() >= MAX_CELLS {
                break;
            }
            let mut cells = Vec::new();
            for c in r.elements().filter(|e| e.is("table-cell") || e.is("covered-table-cell")) {
                let n = repeat(c, "number-columns-repeated").min(MAX_CELLS - cells.len());
                cells.extend(std::iter::repeat_n(c, n));
                if cells.len() >= MAX_CELLS {
                    break;
                }
            }
            let n = repeat(r, "number-rows-repeated").min(MAX_CELLS - rows.len());
            for _ in 1..n {
                rows.push(cells.clone());
            }
            rows.push(cells);
        }
        Grid { rows }
    }

    fn cell(&self, col: u32, row: u32) -> Option<&'a El> {
        self.rows.get(usize::try_from(row).ok()?)?.get(usize::try_from(col).ok()?).copied()
    }

    /// The cells of a range, row by row (a missing cell is `None`); empty for a range we don't read.
    fn cells(&self, range: &str) -> Vec<Option<&'a El>> {
        let Some(((c0, r0), (c1, r1))) = parse_range(range) else { return Vec::new() };
        (r0..=r1).flat_map(move |r| (c0..=c1).map(move |c| (c, r))).take(MAX_CELLS).map(|(c, r)| self.cell(c, r)).collect()
    }

    fn numbers(&self, range: &str) -> Vec<Option<f64>> {
        self.cells(range).into_iter().map(|c| c.and_then(number_of)).collect()
    }
}

fn repeat(el: &El, key: &str) -> usize {
    el.attr(key).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).clamp(1, MAX_CELLS)
}

/// A cell range address (ODF 1.3 Part 3 §19.618): `[table.]COLROW[:[table.]COLROW]`, `$`
/// ignored, as zero-based (column, row) of its top-left and bottom-right cells. Both ends must
/// name the same table when both name one; anything else is `None`.
fn parse_range(s: &str) -> Option<((u32, u32), (u32, u32))> {
    let s: String = s.trim().chars().filter(|&c| c != '$').collect();
    let (a, b) = s.split_once(':').unwrap_or((&s, &s));
    let (ta, a) = split_table(a);
    let (tb, b) = split_table(b);
    if let (Some(x), Some(y)) = (ta, tb)
        && !x.is_empty()
        && !y.is_empty()
        && x != y
    {
        return None;
    }
    let (ca, ra) = parse_cell(a)?;
    let (cb, rb) = parse_cell(b)?;
    Some(((ca.min(cb), ra.min(rb)), (ca.max(cb), ra.max(rb))))
}

/// `table.B2` -> (Some("table"), "B2"); `.B2` -> (Some(""), "B2"); `B2` -> (None, "B2").
fn split_table(s: &str) -> (Option<&str>, &str) {
    match s.rsplit_once('.') {
        Some((t, c)) => (Some(t.trim_matches('\'')), c),
        None => (None, s),
    }
}

/// `B2` -> (1, 1).
fn parse_cell(s: &str) -> Option<(u32, u32)> {
    let digits = s.find(|c: char| c.is_ascii_digit())?;
    let (letters, row) = s.split_at(digits);
    if letters.is_empty() || letters.len() > MAX_COL_LETTERS || !letters.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let col = letters.chars().try_fold(0u32, |acc, c| Some(acc * 26 + (c.to_ascii_uppercase() as u32 - 'A' as u32 + 1)))?;
    let row: u32 = row.parse().ok()?;
    Some((col.checked_sub(1)?, row.checked_sub(1)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("local-table.B2:B4"), Some(((1, 1), (1, 3))));
        assert_eq!(parse_range("local-table.$C$2:.$C$4"), Some(((2, 1), (2, 3))));
        assert_eq!(parse_range("local-table.B1"), Some(((1, 0), (1, 0))));
        assert_eq!(parse_range("AA10:A1"), Some(((0, 0), (26, 9))));
        assert_eq!(parse_range("ZZZ1"), Some(((18_277, 0), (18_277, 0))));
        assert_eq!(parse_range("one.A1:two.A3"), None);
        for bad in ["", "A", "1", "AAAA1", "A0", "A1:", "A-1", "a.b.c", "A1 B2", "Ä1"] {
            assert_eq!(parse_range(bad), None, "{bad}");
        }
    }
}
