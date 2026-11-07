//! Slide and master names: the `SlideNameAtom` ([MS-PPT] 2.5.17), a `CString` with instance 3.

use crate::record::Rec;

/// The name a slide or main master container gives itself, if any.
pub(crate) fn slide_name(container: &Rec) -> Option<String> {
    let _ = container;
    None // stub: the task implements this
}

#[cfg(test)]
#[path = "tests_names.rs"]
mod tests;
