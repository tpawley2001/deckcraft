//! Table text set in Cambria (drawn with metric-compatible Caladea): word widths PowerPoint
//! produced for 12 pt runs in a table cell with no `kern` attribute, measured from its PDF export.
//! Calibri text in the same deck already matches; these do not yet.

/// (word, bold, PowerPoint width in points)
pub const POWERPOINT_WIDTHS: &[(&str, bool, f64)] = &[
    ("Participating", false, 66.12),
    ("presenting", false, 55.20),
    ("Public", false, 31.91),
    ("institutional", false, 62.94),
    ("Institutionalizing", true, 95.70),
    ("Disseminating", true, 79.18),
];

#[test]
fn measured_table_is_well_formed() {
    // Worker: replace with real assertions - lay each word out at 12 pt in Cambria in the style
    // context of a table cell and assert its advance within ±0.4 pt of the PowerPoint width.
    assert!(POWERPOINT_WIDTHS.iter().all(|(w, _, pt)| !w.is_empty() && *pt > 0.0));
}
