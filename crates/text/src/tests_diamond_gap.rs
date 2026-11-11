//! The Wingdings 0x76 bullet (the four-diamond ornament) draws four separate diamonds with a gap
//! between them. Measured from PowerPoint's PDF export at 600 dpi (28 pt bullet, box 168 x 167 px):
//! through the centre row the left and right diamonds span 68 px each with 32 px between them, and
//! through the centre column the top and bottom ones span 67 px each with 33 px between them.
use super::*;

/// The diamonds decoration of a Wingdings `v` bullet at 100% of a 40 pt paragraph.
fn diamonds_deco() -> Deco {
    let (p, mut sh) = setup("One", 600.0, 300.0);
    let para = &mut sh.text.as_mut().unwrap().paragraphs[0];
    para.props.bullet = Some(Bullet::Char { char: "v".into() });
    para.props.bullet_font = Some("Wingdings".into());
    let l = lay(&p, &sh, 600.0, 300.0);
    l.decos.iter().find(|d| d.line == DecoLine::Diamonds).expect("diamonds bullet").clone()
}

/// (min x, max x, min y, max y) of one diamond's corners.
fn extent(q: &[Point; 4]) -> (f64, f64, f64, f64) {
    let xs = q.iter().map(|p| p.x);
    let ys = q.iter().map(|p| p.y);
    (xs.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max), ys.clone().fold(f64::MAX, f64::min), ys.fold(f64::MIN, f64::max))
}

#[test]
fn each_diamond_is_about_four_tenths_of_the_box() {
    let d = diamonds_deco();
    let (w, h) = (d.rect.width(), d.rect.height());
    for q in d.diamonds().unwrap() {
        let (x0, x1, y0, y1) = extent(&q);
        assert!(((x1 - x0) / w - 68.0 / 168.0).abs() < 0.01, "diamond width {} of box {w}", x1 - x0);
        assert!(((y1 - y0) / h - 68.0 / 168.0).abs() < 0.01, "diamond height {} of box {h}", y1 - y0);
    }
}

#[test]
fn opposite_diamonds_leave_a_gap_across_the_centre() {
    let d = diamonds_deco();
    let (w, h) = (d.rect.width(), d.rect.height());
    let [left, top, right, bottom] = d.diamonds().unwrap();
    // Left diamond's right corner to right diamond's left corner: 32 px of 168.
    let gap_x = extent(&right).0 - extent(&left).1;
    assert!((gap_x / w - 32.0 / 168.0).abs() < 0.01, "horizontal gap {gap_x} of box {w}");
    // Top diamond's bottom corner to bottom diamond's top corner: 33 px of 167.
    let gap_y = extent(&bottom).2 - extent(&top).3;
    assert!((gap_y / h - 33.0 / 167.0).abs() < 0.015, "vertical gap {gap_y} of box {h}");
}

#[test]
fn the_ornament_still_fills_its_box() {
    let d = diamonds_deco();
    let ds = d.diamonds().unwrap();
    let all = ds.iter().flatten();
    let min_x = all.clone().map(|p| p.x).fold(f64::MAX, f64::min);
    let max_x = all.clone().map(|p| p.x).fold(f64::MIN, f64::max);
    let min_y = all.clone().map(|p| p.y).fold(f64::MAX, f64::min);
    let max_y = all.map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((min_x - d.rect.x0).abs() < 1e-6 && (max_x - d.rect.x1).abs() < 1e-6);
    assert!((min_y - d.rect.y0).abs() < 1e-6 && (max_y - d.rect.y1).abs() < 1e-6);
    // Each diamond's centre is on an axis of the box, not at its centre.
    let c = d.rect.center();
    for q in ds {
        let (x0, x1, y0, y1) = extent(&q);
        let qc = Point::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        assert!((qc - c).hypot() > 0.2 * d.rect.width().min(d.rect.height()), "diamond centred too near the middle");
    }
}
