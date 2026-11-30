//! Merge spans that reach past the table edge are cut to the grid on load: Office requires a
//! cell in row i of R rows to span at most R - i rows, and in column j of C columns at most
//! C - j columns ([MS-OI29500] 2.1.1426 a/b), so a save must never carry a longer span.

use deckcraft_model::table::{Cell, Row, Table};

fn grid(spans: &[(usize, usize, u32, u32)]) -> Table {
    let mut t = Table {
        cols: vec![100.0; 3],
        rows: (0..2).map(|_| Row { height: 30.0, cells: (0..3).map(|_| Cell::new("x")).collect(), id: None }).collect(),
        ..Default::default()
    };
    for &(r, c, gs, rs) in spans {
        t.rows[r].cells[c].grid_span = gs;
        t.rows[r].cells[c].row_span = rs;
    }
    t
}

fn spans(t: &Table, r: usize, c: usize) -> (u32, u32) {
    let cell = &t.rows[r].cells[c];
    (cell.grid_span, cell.row_span)
}

#[test]
fn grid_span_past_the_right_edge_is_cut() {
    let mut t = grid(&[(0, 0, 5, 1)]);
    t.normalize();
    assert_eq!(spans(&t, 0, 0), (3, 1));
    let mut t = grid(&[(0, 2, 2, 1)]);
    t.normalize();
    assert_eq!(spans(&t, 0, 2), (1, 1));
}

#[test]
fn row_span_past_the_bottom_edge_is_cut() {
    let mut t = grid(&[(1, 0, 1, 4)]);
    t.normalize();
    assert_eq!(spans(&t, 1, 0), (1, 1));
}

#[test]
fn spans_that_fit_are_unchanged() {
    let mut t = grid(&[(0, 1, 1, 2), (1, 0, 3, 1)]);
    t.normalize();
    assert_eq!(spans(&t, 0, 1), (1, 2));
    assert_eq!(spans(&t, 1, 0), (3, 1));
    let mut t = Table::new(4, 4, 400.0, 30.0);
    let before = t.clone();
    t.normalize();
    assert_eq!(t, before);
}

#[test]
fn normalized_matches_normalize() {
    let t = grid(&[(0, 0, 5, 1), (1, 2, 1, 3), (0, 1, 1, 2)]);
    let mut n = t.clone();
    n.normalize();
    let out = t.normalized();
    assert_eq!(out, n);
    assert_eq!(spans(&out, 0, 0), (3, 1));
    assert_eq!(spans(&out, 1, 2), (1, 1));
}
