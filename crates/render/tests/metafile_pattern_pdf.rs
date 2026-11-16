//! PDF export of metafile pattern-brush fills (EMF DIB pattern brush + PATCOPY blits): they must be
//! written as tiling patterns, not as the tile's average colour. See the task spec for the cases.

#[test]
#[ignore = "stub: the worker replaces this with the cases in the spec"]
fn metafile_checker_pattern_brush_exports_as_tiling_pattern() {
    unimplemented!("build the EMF in code, export to PDF, assert /PatternType 1 and no average-grey fill");
}
