//! A laid-out SmartArt connector has no line width of its own: the renderer's line resolution takes
//! width and colour from the theme line style its quick style names (`lnStyleLst`, idx 2 here).

use deckcraft_geom::Xfrm;
use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::{Diagram, DiagramNode, Presentation, Shape, ShapeKind};

fn node(text: &str, level: u8) -> DiagramNode {
    DiagramNode { text: text.into(), level, picture: None, assistant: false, title: String::new(), hier_branch: None }
}

fn first_connector(shapes: &[Shape]) -> Option<Shape> {
    shapes.iter().find_map(|s| {
        if s.name == "Diagram connector" {
            return Some(s.clone());
        }
        match &s.kind {
            ShapeKind::Group { children, .. } => first_connector(children),
            _ => None,
        }
    })
}

#[test]
fn connector_line_resolves_to_the_theme_line_width() {
    let d = Diagram { kind: "orgChart".into(), nodes: vec![node("Top", 0), node("Left", 1), node("Right", 1)], ..Default::default() };
    let shapes = deckcraft_engine::cmd::smartart::layout(&d, Xfrm::new(36.0, 126.0, 648.0, 356.375));
    let conn = first_connector(&shapes).expect("an org chart has connectors");
    let p = Presentation::default();
    let ctx = Ctx::for_slide(&p, &p.slides[0]).expect("default slide has a master");
    let (line, ph) = resolve::line(&ctx, &conn);
    let theme_line = p.masters[0].theme.format.lines.get(1).expect("theme has a second line style");
    assert!(theme_line.width.is_some());
    assert_eq!(line.width, theme_line.width, "width comes from the theme's line style 2");
    assert!(ph.is_some(), "the style's colour fills the theme line's placeholder colour");
}
