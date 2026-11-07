//! Shape click / hover actions read from `MouseClickInteractiveInfoContainer` /
//! `MouseOverInteractiveInfoContainer` ([MS-PPT] 2.6.10 InteractiveInfoAtom) and the document's
//! `ExObjListContainer` hyperlinks (2.10.1). The deck is the one `super::streams` builds.
#![allow(clippy::unwrap_used)]

use super::streams;

fn plain() -> deckcraft_model::Presentation {
    let (cu, doc, pics) = streams(0xE391_C05F);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

/// Guard: shapes without InteractiveInfo records get no actions.
#[test]
fn shapes_without_actions_have_none() {
    let p = plain();
    for sh in &p.slides[0].shapes {
        assert!(sh.click.is_none() && sh.hover.is_none());
    }
}

/// Stub: replace with the fixture tests the spec's mapping table lists (one per row, hover, dangling id,
/// truncated atom).
#[test]
fn click_actions_map_to_hyperlinks() {
    panic!("not implemented yet: build the InteractiveInfo / ExObjList fixture and assert the mapping table");
}
