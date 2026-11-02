//! Cell overflow metadata is editable model state, without a stale XML sidecar.
use std::sync::Arc;

use deckcraft_model::table::{HorizontalOverflow, Table};
use deckcraft_model::{LayoutType, Shape, ShapeKind, TextBody, defaults};

#[test]
fn editing_and_clearing_cell_metadata_keeps_neighboring_content() {
    let mut p = defaults::new_presentation(None);
    let layout = defaults::layout_of_kind(&p, LayoutType::Blank).expect("blank layout");
    let mut slide = defaults::new_slide(&mut p, layout).expect("slide");
    let mut table = Table::new(2, 2, 200.0, 30.0);
    let cell = table.cell_mut(0, 0).expect("cell");
    cell.text = TextBody::from_text("Edited cell");
    cell.horz_overflow = Some(HorizontalOverflow::Overflow);
    cell.anchor_ctr = Some(true);
    cell.margins = Some([1.0, 2.0, 3.0, 4.0]);
    let neighbor = table.cell_mut(0, 1).expect("neighbor");
    neighbor.text = TextBody::from_text("Neighbor");
    neighbor.horz_overflow = Some(HorizontalOverflow::Clip);
    neighbor.anchor_ctr = Some(false);
    assert!(table.merge(1, 0, 1, 1));
    slide.shapes.push(Shape { kind: ShapeKind::Table(table), ..Default::default() });
    slide.shapes.push(Shape { text: Some(TextBody::from_text("Other shape")), ..Default::default() });
    p.slides = vec![Arc::new(slide)];
    let bytes = deckcraft_pptx::export(&p).expect("export");
    let mut p = deckcraft_pptx::import(&bytes).expect("import");
    for (overflow, centered) in [(Some(HorizontalOverflow::Clip), Some(false)), (None, None)] {
        let slide = Arc::make_mut(&mut p.slides[0]);
        let ShapeKind::Table(table) = &mut slide.shapes[0].kind else { panic!("table") };
        let cell = table.cell_mut(0, 0).expect("edited cell");
        cell.horz_overflow = overflow;
        cell.anchor_ctr = centered;
        let bytes = deckcraft_pptx::export(&p).expect("save edits");
        p = deckcraft_pptx::import(&bytes).expect("reopen edits");
        assert_eq!(p.slides.len(), 1);
        assert_eq!(p.slides[0].shapes.len(), 2);
        assert_eq!(p.slides[0].shapes[1].text.as_ref().expect("other text").text(), "Other shape");
        let ShapeKind::Table(table) = &p.slides[0].shapes[0].kind else { panic!("table") };
        assert_eq!((table.n_rows(), table.n_cols()), (2, 2));
        let cell = table.cell(0, 0).expect("edited cell");
        assert_eq!(cell.horz_overflow, overflow);
        assert_eq!(cell.anchor_ctr, centered);
        assert_eq!(cell.text.text(), "Edited cell");
        assert_eq!(cell.margins, Some([1.0, 2.0, 3.0, 4.0]));
        let neighbor = table.cell(0, 1).expect("neighbor");
        assert_eq!(neighbor.text.text(), "Neighbor");
        assert_eq!(neighbor.horz_overflow, Some(HorizontalOverflow::Clip));
        assert_eq!(neighbor.anchor_ctr, Some(false));
        assert_eq!(table.cell(1, 0).expect("merge anchor").grid_span, 2);
        assert!(table.cell(1, 1).expect("covered cell").h_merge);
    }
}
