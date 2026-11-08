//! Connectors: the drawing's `OfficeArtSolverContainer` (0xF005) and its `OfficeArtFConnectorRule`
//! records (0xF012, [MS-ODRAW] 2.2.36) glue each connector to the shapes it joins.
#![allow(clippy::unwrap_used)]

use deckcraft_model::{Presentation, Shape, ShapeKind};

use super::{MASTER_ID, anchor, fsp, le32, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::record::build::{atom, container};

const SOLVER_CONTAINER: u16 = 0xF005;
const CONNECTOR_RULE: u16 = 0xF012;

fn rect(spid: u32, l: i16) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(1, spid, 0xA00), anchor(800, l, l + 600, 1400)])
}

fn connector(spid: u32) -> Vec<u8> {
    container(rt::SP_CONTAINER, 0, &[fsp(32, spid, 0xA00), anchor(1100, 1400, 2200, 1100)])
}

/// One rule: ruid, spidA (start), spidB (end), spidC (connector), cptiA, cptiB.
fn rule(a: u32, b: u32, c: u32, cpti_a: u32, cpti_b: u32) -> Vec<u8> {
    atom(CONNECTOR_RULE, 0, &le32(&[1, a, b, c, cpti_a, cpti_b]))
}

/// A slide drawing with `shapes` in the top group, then a solver container holding `rules`.
fn import(shapes: &[Vec<u8>], rules: &[Vec<u8>]) -> Presentation {
    let patriarch = container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &[0; 16]), fsp(0, 1024, 0x5)]);
    let mut tree = vec![patriarch];
    tree.extend_from_slice(shapes);
    let mut dg = vec![container(rt::SPGR_CONTAINER, 0, &tree)];
    if !rules.is_empty() {
        dg.push(container(SOLVER_CONTAINER, rules.len() as u16, rules));
    }
    let drawing = container(rt::DRAWING, 0, &[container(rt::DG_CONTAINER, 0, &dg)]);
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x7), drawing]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn ends(s: &Shape) -> (Option<(deckcraft_model::ShapeId, u32)>, Option<(deckcraft_model::ShapeId, u32)>) {
    let ShapeKind::Connector { start, end } = &s.kind else { panic!("not a connector: {:?}", s.kind) };
    (*start, *end)
}

#[test]
fn a_connector_is_glued_to_both_shapes() {
    let p = import(&[rect(2050, 800), rect(2051, 2200), connector(2052)], &[rule(2050, 2051, 2052, 3, 1)]);
    let s = &p.slides[0].shapes;
    assert_eq!(s.len(), 3);
    assert_eq!(ends(&s[2]), (Some((s[0].id, 3)), Some((s[1].id, 1))));
}

#[test]
fn an_unattached_side_stays_free() {
    let p = import(&[rect(2050, 800), rect(2051, 2200), connector(2052)], &[rule(0, 2051, 2052, 0, 1)]);
    let s = &p.slides[0].shapes;
    assert_eq!(ends(&s[2]), (None, Some((s[1].id, 1))));
}

#[test]
fn no_rule_or_unknown_shapes_leave_the_connector_free() {
    let p = import(&[rect(2050, 800), connector(2052)], &[]);
    assert_eq!(ends(&p.slides[0].shapes[1]), (None, None));
    let p = import(&[rect(2050, 800), connector(2052)], &[rule(9999, 8888, 2052, 2, 0)]);
    assert_eq!(ends(&p.slides[0].shapes[1]), (None, None));
}

#[test]
fn a_rule_for_a_non_connector_is_ignored() {
    let p = import(&[rect(2050, 800), rect(2051, 2200)], &[rule(2050, 2050, 2051, 0, 0)]);
    let s = &p.slides[0].shapes;
    assert!(s.iter().all(|s| !matches!(s.kind, ShapeKind::Connector { .. })));
}

#[test]
fn shapes_inside_a_group_can_be_joined() {
    let group_head =
        container(rt::SP_CONTAINER, 0, &[atom(rt::FSPGR, 1, &le32(&[800, 800, 3000, 1400])), fsp(0, 2060, 0x201), anchor(800, 800, 3000, 1400)]);
    let group = container(rt::SPGR_CONTAINER, 0, &[group_head, rect(2050, 800), rect(2051, 2200)]);
    let p = import(&[group, connector(2052)], &[rule(2050, 2051, 2052, 2, 0)]);
    let s = &p.slides[0].shapes;
    let ShapeKind::Group { children, .. } = &s[0].kind else { panic!("not a group: {:?}", s[0].kind) };
    assert_eq!(ends(&s[1]), (Some((children[0].id, 2)), Some((children[1].id, 0))));
}

#[test]
fn short_rules_never_panic() {
    let short = atom(CONNECTOR_RULE, 0, &le32(&[1, 2050, 2051]));
    let p = import(&[rect(2050, 800), rect(2051, 2200), connector(2052)], &[short]);
    assert_eq!(ends(&p.slides[0].shapes[2]), (None, None));
}
