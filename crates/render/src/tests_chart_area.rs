//! A chart area filled with a picture (`a:blipFill` in `c:chartSpace/c:spPr`) is drawn with the
//! picture stretched over it, and its outline (`a:ln`) is stroked centred on its edge.

use std::sync::Arc;

use deckcraft_color::Rgba;
use deckcraft_model::chart::ChartType;
use deckcraft_model::style::{ColorRef, Fill, Line, PictureFill, PictureMode};
use deckcraft_model::{Chart, Presentation, Shape, ShapeId, ShapeKind, Xfrm};

use crate::{RenderOpts, render_slide};

fn red_png() -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 4, image::Rgb([255, 0, 0]))).write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

fn deck(mode: PictureMode) -> Presentation {
    let mut p = Presentation::default();
    let media = p.add_media("image1.png", "image/png", red_png()).unwrap();
    let mut c = Chart::sample(ChartType::Column);
    c.title = None;
    c.legend = None;
    c.chart_fill = Some(Fill::Picture(PictureFill { media, mode, ..Default::default() }));
    c.chart_line = Some(Line::solid(ColorRef::rgb(Rgba::rgb(0, 0, 255)), 2.25));
    let sh = Shape { id: ShapeId(900), xfrm: Some(Xfrm::new(100.0, 100.0, 600.0, 300.0)), kind: ShapeKind::Chart(Box::new(c)), ..Default::default() };
    Arc::make_mut(&mut p.slides[0]).shapes = vec![sh];
    p
}

#[test]
fn picture_fills_the_chart_area_inside_its_outline() {
    for mode in [
        PictureMode::Stretch { fill_rect: [0.0; 4] },
        PictureMode::Tile { tx: 0.0, ty: 0.0, sx: 1.0, sy: 1.0, flip: "none".into(), align: "tl".into() },
    ] {
        let img = render_slide(&deck(mode.clone()), 0, &RenderOpts { scale: 1.0, ..Default::default() });
        // In the chart area's left margin, clear of the bars, the axis labels and the outline.
        let px = img.pixel(108, 250);
        assert_eq!(&px[..3], &[255, 0, 0], "{mode:?}: {px:?}");
        // On the edge: the outline, half inside the area.
        let edge = img.pixel(100, 250);
        assert!(edge[2] > 150 && edge[0] < 100, "{mode:?}: no outline: {edge:?}");
        // Outside the chart the slide stays white.
        assert_eq!(&img.pixel(90, 250)[..3], &[255, 255, 255]);
    }
}
