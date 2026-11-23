//! A dotted cosmetic pen (PS_DOT / PS_ALTERNATE) in a placeable WMF that is drawn smaller than its
//! natural size keeps at least 0.14 pt on the page on a vector canvas, with dashes as long as the
//! width, so the line still renders as a light dotted line. Solid pens, EMF cosmetic pens and dotted
//! pens already wider than 0.14 pt are unchanged. Cases: see the task spec table (P02-1261).

#[test]
#[ignore = "acceptance test stub: the worker fills in the spec's table (P02-1261)"]
fn dotted_cosmetic_pen_in_shrunk_placeable_wmf_keeps_minimum_page_width() {
    // Expected (from the spec): IDENTITY -> width 0.14, dashes [0.14, 0.14]; Affine::scale(2.0) -> 0.07.
}
