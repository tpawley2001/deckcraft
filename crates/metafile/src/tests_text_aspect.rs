//! Text under a non-uniform window-to-device mapping keeps the font's own aspect in GDI's
//! compatible graphics mode (every WMF, EMF text records with iGraphicsMode 1): glyphs scale by the
//! y scale on both axes, while dx advances and the reference point follow the mapping.
//!
//! Stub: replace with the six cases in the task spec (window 1000 x 1000 into 200 x 100, Arial
//! lfHeight -100): lfWidth 0 with and without dx, lfWidth 50 unchanged, uniform map unchanged,
//! EMF GM_ADVANCED unchanged, escapement 900 unstretched.

#[test]
fn text_aspect_cases_are_written() {
    panic!("replace this stub with the spec's text-aspect cases");
}
