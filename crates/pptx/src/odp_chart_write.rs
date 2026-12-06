//! Charts for `.odp` export as embedded ODF chart documents (ODF 1.3 Part 3 §11): the chart's
//! class and plot-area properties, title, legend, axes and series, with the data in the chart's
//! own local table so the object stays editable.

use std::fmt::Write as _;

use deckcraft_color::ColorScheme;
use deckcraft_model::chart::{Chart, ChartType};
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
    let _ = write!(w, "<style:style style:name=\"ch1\" style:family=\"chart\"><style:chart-properties{props}/></style:style>");
    let fills: Vec<Option<String>> = c
        .series
        .iter()
        .map(|s| match &s.fill {
            Some(Fill::Solid { color }) => {
                let rgb = color.resolve(scheme, None);
                Some(format!("#{:02x}{:02x}{:02x}", rgb.r, rgb.g, rgb.b))
            }
            _ => None,
        })
        .collect();
    for (i, f) in fills.iter().enumerate() {
        if let Some(f) = f {
            let _ = write!(
                w,
                "<style:style style:name=\"ser{}\" style:family=\"chart\"><style:graphic-properties draw:fill=\"solid\" draw:fill-color=\"{f}\"/></style:style>",
                i + 1
            );
        }
    }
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
        w.push_str("</chart:axis><chart:axis chart:dimension=\"y\" chart:name=\"primary-y\"/>");
    }
    for i in 0..c.series.len() {
        let vc = 1 + i * per;
        let style = if fills.get(i).is_some_and(Option::is_some) { format!(" chart:style-name=\"ser{}\"", i + 1) } else { String::new() };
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
        w.push_str("</chart:series>");
    }
    w.push_str("</chart:plot-area></chart:chart>");

    // The local table.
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
    w.push_str("</table:table-rows></table:table></office:chart></office:body></office:document-content>");
    Some(w)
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
