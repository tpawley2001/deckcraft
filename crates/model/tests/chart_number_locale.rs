//! Chart numbers (value-axis labels, data labels) are formatted in the app's locale, not the
//! chart's `c:lang`: PowerPoint on an en-US system draws a `ru-RU` chart's 15.0 as `15.0`, not
//! `15,0`. `c:lang` itself is kept as read.

use deckcraft_model::Chart;
use deckcraft_model::chart::ChartType;

const LANGS: [Option<&str>; 3] = [Some("ru-RU"), Some("de-DE"), None];

const CASES: [(&str, f64, &str); 6] = [
    ("General", 15.0, "15"),
    ("General", 1234.5, "1234.5"),
    ("0.0", 15.0, "15.0"),
    ("0.0", 1234.5, "1234.5"),
    ("#,##0.00", 15.0, "15.00"),
    ("#,##0.00", 1234.5, "1,234.50"),
];

#[test]
fn axis_labels_ignore_chart_language() {
    for lang in LANGS {
        for (code, v, want) in CASES {
            let mut c = Chart::sample(ChartType::Column);
            c.lang = lang.map(str::to_string);
            c.y_format = Some(code.to_string());
            assert_eq!(c.axis_label(false, v), want, "lang {lang:?} format {code} value {v}");
            assert_eq!(c.lang.as_deref(), lang, "c:lang is kept");
        }
    }
}

#[test]
fn data_labels_ignore_chart_language() {
    let mut c = Chart::sample(ChartType::Column);
    c.lang = Some("ru-RU".into());
    c.series[0].number_format = Some("0.0".into());
    assert_eq!(c.data_label(&c.series[0], 15.0), "15.0");
    assert_eq!(c.point_data_label(&c.series[0], 0, 15.0), "15.0");
}

#[test]
fn number_formats_still_take_an_explicit_language() {
    // Guard: numfmt itself is unchanged.
    assert_eq!(deckcraft_model::numfmt::format("#,##0.00", 1234.5, Some("de-DE")), "1.234,50");
    assert_eq!(deckcraft_model::numfmt::format("0.0", 15.0, Some("ru-RU")), "15,0");
}
