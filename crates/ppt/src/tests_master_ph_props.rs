//! A .ppt main master placeholder overrides only the text-box properties its own FOPT stores;
//! the layouts' footers follow the master's stored footer properties.
#![allow(clippy::unwrap_used)]

use deckcraft_model::text::{Anchor, BodyProps};
use deckcraft_model::{PhType, Presentation};

use super::{anchor, fopt, fsp, master_with, placeholder, slide, streams_with_master, text_box};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::container;

fn master_ph(spid: u32, kind: u8, a: (i16, i16, i16, i16), own: &[(u16, u32)]) -> Vec<u8> {
    let kids = vec![fsp(1, spid, 0xA00), fopt(own), anchor(a.0, a.1, a.2, a.3), placeholder(kind), text_box(4, "*", &[])];
    container(rt::SP_CONTAINER, 0, &kids)
}

fn import() -> Presentation {
    let master = master_with(&[
        master_ph(1029, 0x02, (1200, 432, 5328, 3600), &[(prop::WRAP_TEXT, 2)]),
        master_ph(1031, 0x09, (3792, 1968, 3792, 4080), &[(prop::TEXT_BOTTOM, 0)]),
    ]);
    let (cu, doc, pics) = streams_with_master(0xE391_C05F, master, slide(), &[]);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn master_body(p: &Presentation, kind: PhType) -> BodyProps {
    p.masters[0].shapes.iter().find(|s| s.ph_type() == Some(kind)).unwrap().text.as_ref().unwrap().body.clone()
}

#[test]
fn a_stored_wrap_mode_reaches_the_master_body() {
    assert_eq!(master_body(&import(), PhType::Body).wrap, Some(false));
}

#[test]
fn only_stored_properties_override_the_template() {
    let p = import();
    let footer = master_body(&p, PhType::Footer);
    assert_eq!(footer.inset_b, Some(0.0));
    // No stored AnchorText: the property's default, top ([MS-ODRAW] 2.3.21.2), on the master and its
    // layouts, as PowerPoint draws it.
    assert_eq!(footer.anchor, Some(Anchor::Top));
    for layout in &p.masters[0].layouts {
        for s in layout.shapes.iter().filter(|s| s.ph_type() == Some(PhType::Footer)) {
            let b = &s.text.as_ref().unwrap().body;
            assert_eq!((b.anchor, b.inset_b), (Some(Anchor::Top), Some(0.0)), "{}", layout.name);
        }
    }
}
