//! Charts for `.odp` export as embedded ODF chart documents (ODF 1.3 Part 3 §11): the chart's
//! class and plot-area properties, title, legend, axes and series, with the data in the chart's
//! own local table so the object stays editable.

use std::fmt::Write as _;

use deckcraft_color::ColorScheme;
use deckcraft_model::chart::{Chart, ChartType, LabelParts};
use deckcraft_model::style::Fill;

use crate::xml::{esc, esc_attr};

const NS: [(&str, &str); 9] = [
    ("xmlns:office", "urn:oasis:names:tc:opendocument:xmlns:office:1.0"),
    ("xmlns:style", "urn:oasis:names:tc:opendocument:xmlns:style:1.0"),
    ("xmlns:text", "urn:oasis:names:tc:opendocument:xmlns:text:1.0"),
    ("xmlns:table", "urn:oasis:names:tc:opendocument:xmlns:table:1.0"),
    ("xmlns:draw", "urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"),
    ("xmlns:fo", "urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0"),
    ("xmlns:xlink", "http://www.w3.org/1999/xlink"),
    ("xmlns:svg", "urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0"),
    ("xmlns:chart", "urn:oasis:names:tc:opendocument:xmlns:chart:1.0"),
];

const TABLE: &str = "local-table";

fn ns() -> String {
    let mut s = String::new();
    for (k, v) in NS {
        let _ = write!(s, " {k}=\"{v}\"");
    }
    s
}

/// `chart:class` and the plot area's `style:chart-properties` attributes for `kind`; `None` for
/// kinds without an ODF chart class (they stay pictures).
fn class(kind: ChartType) -> Option<(&'static str, &'static str)> {
    use ChartType as T;
    Some(match kind {
        T::Column => ("chart:bar", " chart:vertical=\"false\""),
        T::StackedColumn => ("chart:bar", " chart:vertical=\"false\" chart:stacked=\"true\""),
        T::PercentColumn => ("chart:bar", " chart:vertical=\"false\" chart:percentage=\"true\""),
        T::Bar => ("chart:bar", " chart:vertical=\"true\""),
        T::StackedBar => ("chart:bar", " chart:vertical=\"true\" chart:stacked=\"true\""),
        T::PercentBar => ("chart:bar", " chart:vertical=\"true\" chart:percentage=\"true\""),
        T::Line => ("chart:line", " chart:symbol-type=\"none\""),
        T::LineMarkers => ("chart:line", " chart:symbol-type=\"automatic\""),
        T::StackedLine => ("chart:line", " chart:symbol-type=\"none\" chart:stacked=\"true\""),
        T::PercentLine => ("chart:line", " chart:symbol-type=\"none\" chart:percentage=\"true\""),
        T::Area => ("chart:area", ""),
        T::StackedArea => ("chart:area", " chart:stacked=\"true\""),
        T::PercentArea => ("chart:area", " chart:percentage=\"true\""),
        T::Pie => ("chart:circle", ""),
        T::Doughnut => ("chart:ring", ""),
        T::Scatter => ("chart:scatter", ""),
        T::Bubble => ("chart:bubble", ""),
        T::Radar => ("chart:radar", " chart:symbol-type=\"none\""),
        T::RadarMarkers => ("chart:radar", " chart:symbol-type=\"automatic\""),
        T::FilledRadar => ("chart:filled-radar", ""),
        _ => return None,
    })
}

/// Can `kind` be written as a native ODF chart?
pub(crate) fn supported(kind: ChartType) -> bool {
    class(kind).is_some()
}

/// Spreadsheet column letters for a 0-based column (`0` -> `A`, `26` -> `AA`).
fn col(mut c: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (c % 26) as u8);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

fn cell(c: usize, r: usize) -> String {
    format!("{TABLE}.${}${}", col(c), r + 1)
}

fn range(c0: usize, r0: usize, c1: usize, r1: usize) -> String {
    format!("{}:.${}${}", cell(c0, r0), col(c1), r1 + 1)
}

fn num(w: &mut String, v: Option<f64>) {
    match v.filter(|v| v.is_finite()) {
        Some(v) => {
            let _ = write!(w, "<table:table-cell office:value-type=\"float\" office:value=\"{v}\"><text:p>{v}</text:p></table:table-cell>");
        }
        None => w.push_str("<table:table-cell/>"),
    }
}

fn text_cell(w: &mut String, t: &str) {
    let _ = write!(w, "<table:table-cell office:value-type=\"string\"><text:p>{}</text:p></table:table-cell>", esc(t));
}

fn legend_pos(l: &str) -> &'static str {
    match l {
        "l" => "start",
        "t" => "top",
        "b" => "bottom",
        "tr" => "top-end",
        _ => "end",
    }
}

/// The chart document (`Object N/content.xml`) for `c` in a frame `w` x `h` (cm strings), or
/// `None` when its kind has no ODF chart class.
pub(crate) fn content(c: &Chart, width: &str, height: &str, scheme: &ColorScheme) -> Option<String> {
    let (class, props) = class(c.kind)?;
    let xy = matches!(c.kind, ChartType::Scatter | ChartType::Bubble);
    let bubble = c.kind == ChartType::Bubble;
    let longest = c.series.iter().map(|s| s.values.len().max(s.x_values.len()).max(s.sizes.len())).max().unwrap_or(0);
    let rows = if xy { longest } else { c.categories.len().max(longest) };
    // Columns: A = categories (or shared x values); per series its values, and for bubbles also
    // its sizes.
    let per = if bubble { 2 } else { 1 };
    let ncols = 1 + c.series.len() * per;
    let xs = c.series.iter().find(|s| !s.x_values.is_empty()).map(|s| s.x_values.as_slice()).unwrap_or(&[]);

    let mut w = String::new();
    let _ = write!(w, "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content{} office:version=\"1.3\">", ns());
    w.push_str("<office:automatic-styles>");
    let _ = write!(w, "<style:style style:name=\"ch1\" style:family=\"chart\"><style:chart-properties{props}{}/></style:style>", gap_overlap(c));
    let ser_styles: Vec<bool> = c.series.iter().enumerate().map(|(i, s)| series_style(&mut w, c, i, s, scheme)).collect();
    let axis_style = y_axis_style(&mut w, c);
    w.push_str("</office:automatic-styles><office:body><office:chart>");
    let _ = write!(w, "<chart:chart svg:width=\"{width}\" svg:height=\"{height}\" chart:class=\"{class}\">");
    if let Some(t) = c.title.as_deref().filter(|t| !t.is_empty()) {
        let _ = write!(w, "<chart:title><text:p>{}</text:p></chart:title>", esc(t));
    }
    if let Some(l) = &c.legend {
        let _ = write!(w, "<chart:legend chart:legend-position=\"{}\"/>", legend_pos(l));
    }
    let _ = write!(
        w,
        "<chart:plot-area chart:style-name=\"ch1\" table:cell-range-address=\"{}\" chart:data-source-has-labels=\"both\">",
        esc_attr(&range(0, 0, ncols - 1, rows))
    );
    if !matches!(c.kind, ChartType::Pie | ChartType::Doughnut) {
        w.push_str("<chart:axis chart:dimension=\"x\" chart:name=\"primary-x\">");
        if !xy && rows > 0 {
            let _ = write!(w, "<chart:categories table:cell-range-address=\"{}\"/>", esc_attr(&range(0, 1, 0, rows)));
        }
        let style = if axis_style { " chart:style-name=\"axy\"" } else { "" };
        let _ = write!(w, "</chart:axis><chart:axis chart:dimension=\"y\" chart:name=\"primary-y\"{style}/>");
    }
    for i in 0..c.series.len() {
        let vc = 1 + i * per;
        let style = if ser_styles.get(i).copied().unwrap_or(false) { format!(" chart:style-name=\"ser{}\"", i + 1) } else { String::new() };
        // Bubbles: the values are the sizes, the first domain the y values and the second the x
        // values (§11.11); scatter: the values are y and the domain x.
        let values_col = if bubble { vc + 1 } else { vc };
        w.push_str("<chart:series");
        if rows > 0 {
            let _ = write!(w, " chart:values-cell-range-address=\"{}\"", esc_attr(&range(values_col, 1, values_col, rows)));
        }
        let _ = write!(w, " chart:label-cell-address=\"{}\"{style}>", esc_attr(&cell(vc, 0)));
        if xy && rows > 0 {
            if bubble {
                let _ = write!(w, "<chart:domain table:cell-range-address=\"{}\"/>", esc_attr(&range(vc, 1, vc, rows)));
            }
            let _ = write!(w, "<chart:domain table:cell-range-address=\"{}\"/>", esc_attr(&range(0, 1, 0, rows)));
        }
        if let Some(s) = c.series.get(i) {
            data_points(&mut w, i, s);
        }
        w.push_str("</chart:series>");
    }
    w.push_str("</chart:plot-area>");

    // The local table (a child of `chart:chart`, §11.1).
    let _ = write!(w, "<table:table table:name=\"{TABLE}\">");
    w.push_str("<table:table-header-columns><table:table-column/></table:table-header-columns>");
    if ncols > 1 {
        let _ = write!(w, "<table:table-columns><table:table-column table:number-columns-repeated=\"{}\"/></table:table-columns>", ncols - 1);
    }
    w.push_str("<table:table-header-rows><table:table-row><table:table-cell/>");
    for s in &c.series {
        for _ in 0..per {
            text_cell(&mut w, &s.name);
        }
    }
    w.push_str("</table:table-row></table:table-header-rows><table:table-rows>");
    for r in 0..rows {
        w.push_str("<table:table-row>");
        if xy {
            num(&mut w, xs.get(r).copied().flatten().or(if xs.is_empty() { Some((r + 1) as f64) } else { None }));
        } else {
            text_cell(&mut w, c.categories.get(r).map(String::as_str).unwrap_or(""));
        }
        for s in &c.series {
            num(&mut w, s.values.get(r).copied().flatten());
            if bubble {
                num(&mut w, s.sizes.get(r).copied().flatten());
            }
        }
        w.push_str("</table:table-row>");
    }
    w.push_str("</table:table-rows></table:table></chart:chart></office:chart></office:body></office:document-content>");
    Some(w)
}

/// A solid fill's colour as `#rrggbb`.
fn solid_hex(f: &Fill, scheme: &ColorScheme) -> Option<String> {
    match f {
        Fill::Solid { color } => {
            let rgb = color.resolve(scheme, None);
            Some(format!("#{:02x}{:02x}{:02x}", rgb.r, rgb.g, rgb.b))
        }
        _ => None,
    }
}

/// `draw:fill` / `draw:fill-color` for a fill we can write (solid or none), else "".
fn fill_attrs(f: Option<&Fill>, scheme: &ColorScheme) -> String {
    match f {
        Some(Fill::None) => " draw:fill=\"none\"".into(),
        Some(f) => solid_hex(f, scheme).map(|h| format!(" draw:fill=\"solid\" draw:fill-color=\"{h}\"")).unwrap_or_default(),
        None => String::new(),
    }
}

/// Kinds whose series draw a line (`svg:stroke-color` is the series line).
fn has_series_line(kind: ChartType) -> bool {
    use ChartType as T;
    matches!(kind, T::Line | T::LineMarkers | T::StackedLine | T::PercentLine | T::Scatter | T::Radar | T::RadarMarkers)
}

fn is_bar(kind: ChartType) -> bool {
    use ChartType as T;
    matches!(kind, T::Column | T::StackedColumn | T::PercentColumn | T::Bar | T::StackedBar | T::PercentBar)
}

/// The plot area's `chart:gap-width` / `chart:overlap` (percent) when they differ from the
/// defaults; bar and column charts only.
fn gap_overlap(c: &Chart) -> String {
    let d = Chart::default();
    let mut s = String::new();
    if !is_bar(c.kind) {
        return s;
    }
    let pct = |v: f64| (v * 100.0).round() as i64;
    if c.gap_width.is_finite() && pct(c.gap_width) != pct(d.gap_width) {
        let _ = write!(s, " chart:gap-width=\"{}\"", pct(c.gap_width).clamp(0, 500));
    }
    if c.overlap.is_finite() && pct(c.overlap) != pct(d.overlap) {
        let _ = write!(s, " chart:overlap=\"{}\"", pct(c.overlap).clamp(-100, 100));
    }
    s
}

/// The value axis' style `axy` when the chart fixes any of its scale; whether one was written.
fn y_axis_style(w: &mut String, c: &Chart) -> bool {
    let mut props = String::new();
    for (v, auto, key) in
        [(c.y_min, "auto-minimum", "minimum"), (c.y_max, "auto-maximum", "maximum"), (c.y_major, "auto-interval-major", "interval-major")]
    {
        if let Some(v) = v.filter(|v| v.is_finite()) {
            let _ = write!(props, " chart:{auto}=\"false\" chart:{key}=\"{v}\"");
        }
    }
    if props.is_empty() || matches!(c.kind, ChartType::Pie | ChartType::Doughnut) {
        return false;
    }
    let _ = write!(w, "<style:style style:name=\"axy\" style:family=\"chart\"><style:chart-properties{props}/></style:style>");
    true
}

/// `chart:data-label-*` attributes for a series' labels, or "" when it shows none.
fn label_attrs(c: &Chart, s: &deckcraft_model::chart::Series) -> String {
    if !s.data_labels.unwrap_or(c.data_labels) {
        return String::new();
    }
    let parts = s.label_parts.clone().or_else(|| c.label_parts.clone()).unwrap_or(LabelParts { value: true, ..Default::default() });
    let number = match (parts.value, parts.percent) {
        (true, true) => "value-and-percentage",
        (false, true) => "percentage",
        (true, false) => "value",
        (false, false) => "none",
    };
    let mut a = format!(" chart:data-label-number=\"{number}\"");
    if parts.category {
        a.push_str(" chart:data-label-text=\"true\"");
    }
    if parts.series_name {
        a.push_str(" chart:data-label-series=\"true\"");
    }
    a
}

/// Series `i`'s style `ser{i+1}` (fill, line colour, data labels) and its data points' styles
/// `ser{i+1}p{idx}`; whether the series style was written.
fn series_style(w: &mut String, c: &Chart, i: usize, s: &deckcraft_model::chart::Series, scheme: &ColorScheme) -> bool {
    let mut graphic = fill_attrs(s.fill.as_ref(), scheme);
    if has_series_line(c.kind)
        && let Some(f) = s.line.as_ref().and_then(|l| l.fill.as_ref())
    {
        match f {
            Fill::None => graphic.push_str(" draw:stroke=\"none\""),
            f => {
                if let Some(h) = solid_hex(f, scheme) {
                    let _ = write!(graphic, " draw:stroke=\"solid\" svg:stroke-color=\"{h}\"");
                }
            }
        }
    }
    let labels = label_attrs(c, s);
    let n = i + 1;
    for (idx, f) in &s.point_fills {
        let a = fill_attrs(Some(f), scheme);
        if !a.is_empty() {
            let _ = write!(w, "<style:style style:name=\"ser{n}p{idx}\" style:family=\"chart\"><style:graphic-properties{a}/></style:style>");
        }
    }
    if graphic.is_empty() && labels.is_empty() {
        return false;
    }
    let _ = write!(w, "<style:style style:name=\"ser{n}\" style:family=\"chart\">");
    if !labels.is_empty() {
        let _ = write!(w, "<style:chart-properties{labels}/>");
    }
    if !graphic.is_empty() {
        let _ = write!(w, "<style:graphic-properties{graphic}/>");
    }
    w.push_str("</style:style>");
    true
}

/// Series `i`'s `chart:data-point` elements, in point order, for its point fills (§11.18); runs of
/// points without their own fill are one `chart:repeated` element.
fn data_points(w: &mut String, i: usize, s: &deckcraft_model::chart::Series) {
    let mut idxs: Vec<usize> = s.point_fills.iter().filter(|(_, f)| matches!(f, Fill::Solid { .. } | Fill::None)).map(|(i, _)| *i).collect();
    idxs.sort_unstable();
    idxs.dedup();
    let mut next = 0usize;
    for idx in idxs {
        if idx > next {
            let _ = write!(w, "<chart:data-point chart:repeated=\"{}\"/>", idx - next);
        }
        let _ = write!(w, "<chart:data-point chart:style-name=\"ser{}p{idx}\"/>", i + 1);
        next = idx.saturating_add(1);
    }
}

/// A minimal `Object N/styles.xml`.
pub(crate) fn styles() -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-styles{} office:version=\"1.3\"><office:styles/></office:document-styles>",
        ns()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_letters_roll_over() {
        assert_eq!(col(0), "A");
        assert_eq!(col(25), "Z");
        assert_eq!(col(26), "AA");
        assert_eq!(col(27 * 26), "AAA");
    }

    #[test]
    fn empty_and_bubble_charts_are_well_formed() {
        use deckcraft_model::chart::Series;
        let scheme = ColorScheme { name: String::new(), colors: [deckcraft_color::Rgba::BLACK; 12], system_colors: Default::default() };
        let empty = Chart { kind: ChartType::Pie, ..Default::default() };
        let bubble = Chart {
            kind: ChartType::Bubble,
            series: vec![Series {
                name: "a<b".into(),
                values: vec![Some(1.0)],
                x_values: vec![Some(2.0)],
                sizes: vec![Some(3.0)],
                ..Default::default()
            }],
            ..Default::default()
        };
        for c in [empty, bubble] {
            let Some(xml) = content(&c, "1cm", "1cm", &scheme) else { panic!("{:?} written", c.kind) };
            assert!(crate::xml::parse(xml.as_bytes()).is_ok(), "{xml}");
        }
        assert!(crate::xml::parse(styles().as_bytes()).is_ok());
    }
}
