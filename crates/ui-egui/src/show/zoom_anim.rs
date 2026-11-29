//! The zoom transition of a zoom tile (Insert ▸ Zoom) in the slide show: clicking the tile grows
//! it until its target slide fills the screen, over the zoom's transition duration; with Return
//! to Zoom, coming back shrinks the slide into its tile on the zoom slide.

use deckcraft_anim::{Click, ShowAction};
use deckcraft_model::{Presentation, ShapeId, ShapeKind};
use egui::{Color32, Rect, TextureHandle, pos2};

use super::Show;

/// The rectangle drawn at `t` (0..=1, clamped) of a zoom from `tile` to `full`: each edge moves
/// along an ease-in-out curve (smoothstep), from `tile` at 0 to `full` at 1.
pub(crate) fn zoom_rect(tile: Rect, full: Rect, t: f32) -> Rect {
    let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 1.0 };
    let e = t * t * (3.0 - 2.0 * t);
    let mix = |a: f32, b: f32| a + (b - a) * e;
    Rect::from_min_max(pos2(mix(tile.min.x, full.min.x), mix(tile.min.y, full.min.y)), pos2(mix(tile.max.x, full.max.x), mix(tile.max.y, full.max.y)))
}

/// A zoom tile on slide `slide`: where it is (slide points) and how long its zoom takes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tile {
    slide: usize,
    rect: (f32, f32, f32, f32),
    /// The slide's size in points.
    size: (f32, f32),
    secs: f64,
}

/// A zoom playing: from the tile on `tile.slide` into slide `other`, or back out of it.
struct Flight {
    tile: Tile,
    other: usize,
    back: bool,
    start: f64,
    /// The slide change made when the zoom ends.
    held: ShowAction,
}

/// The show's zoom transitions: one armed by a click on a tile, the one playing, the way back
/// (Return to Zoom), and the pictures they draw.
#[derive(Default)]
pub(super) struct ZoomFly {
    armed: Option<(Tile, usize, bool)>,
    flight: Option<Flight>,
    back: Option<Tile>,
    /// The slide the show last changed to.
    shown: Option<usize>,
    /// Full-size pictures of slides, for the zoom playing.
    pics: Vec<(usize, TextureHandle)>,
}

impl Show {
    /// After a click on slide `from` hit `shape` and did `click`: when that is a zoom tile jumping
    /// to its slide, the jump plays as a zoom.
    pub(super) fn arm_zoom(&mut self, doc: &Presentation, from: usize, shape: Option<ShapeId>, click: &Click) {
        self.zoom_fly.armed = None;
        let (Some(id), Click::Show(ShowAction::Slide(to))) = (shape, click) else { return };
        let Some(slide) = doc.slides.get(from) else { return };
        let mut found = None;
        deckcraft_model::walk(&slide.shapes, &mut |s, _| {
            if s.id == id && matches!(s.kind, ShapeKind::Picture { .. }) {
                found = s.zoom.as_ref().map(|z| (z.clone(), s.xfrm, s.click.as_ref().is_some_and(|l| l.zoom_return.is_some())));
            }
        });
        let Some((z, Some(x), returns)) = found else { return };
        if z.transition_ms == 0 || doc.show.without_animation || doc.slides.get(*to).is_none_or(|t| t.id != z.target) {
            return;
        }
        // Where the click areas put the tile (inside a group too), else its own frame.
        let placed =
            self.links.as_ref().filter(|(i, ..)| *i == from).and_then(|(_, _, shapes, _)| shapes.iter().find(|p| p.id == id)).map(|p| p.rect);
        let rect =
            placed.map_or((x.x as f32, x.y as f32, x.w as f32, x.h as f32), |r| (r.x0 as f32, r.y0 as f32, r.width() as f32, r.height() as f32));
        let size = (doc.slide_size.width as f32, doc.slide_size.height as f32);
        let tile = Tile { slide: from, rect, size, secs: f64::from(z.transition_ms) / 1000.0 };
        self.zoom_fly.armed = Some((tile, *to, returns));
    }

    /// Called as the show changes to slide `to`: true when the change waits for a zoom to play.
    pub(super) fn hold_for_zoom(&mut self, to: usize, now: f64) -> bool {
        let fly = &mut self.zoom_fly;
        let armed = fly.armed.take();
        fly.flight = None;
        let start = if now.is_finite() { now } else { 0.0 };
        let held = ShowAction::Slide(to);
        if let Some((tile, target, returns)) = armed.filter(|(_, t, _)| *t == to) {
            fly.back = returns.then_some(tile);
            fly.pics.clear();
            fly.flight = Some(Flight { tile, other: target, back: false, start, held });
            return true;
        }
        if let Some(tile) = fly.back.filter(|b| b.slide == to)
            && let Some(other) = fly.shown.filter(|s| *s != to)
        {
            fly.back = None;
            fly.pics.clear();
            fly.flight = Some(Flight { tile, other, back: true, start, held });
            return true;
        }
        fly.shown = Some(to);
        false
    }

    /// Whether a zoom is playing.
    pub(super) fn zooming(&self) -> bool {
        self.zoom_fly.flight.is_some()
    }

    /// The slide on screen: the zoom slide while a zoom plays, else the show's slide.
    #[cfg(test)]
    pub(super) fn shown_slide(&self) -> usize {
        self.zoom_fly.flight.as_ref().map_or(self.state.slide, |f| if f.back { f.other } else { f.tile.slide })
    }

    /// End the zoom playing at `now` if its time is up, or at once with `force` (a click or key
    /// during the zoom), and make its slide change. False when the show should close.
    pub(super) fn land_zoom(&mut self, doc: &Presentation, now: f64, force: bool) -> bool {
        let due = self.zoom_fly.flight.as_ref().is_some_and(|f| force || (now - f.start).partial_cmp(&f.tile.secs) != Some(std::cmp::Ordering::Less));
        if !due {
            return true;
        }
        let Some(f) = self.zoom_fly.flight.take() else { return true };
        self.zoom_fly.pics.clear();
        let keep = self.apply(f.held, doc, now);
        // The zoom was the way in: the slide's own transition does not play as well.
        self.trans = None;
        keep
    }

    /// Draw the zoom playing at `now` over `srect` (the slide on screen). False when none plays.
    pub(super) fn paint_zoom(&mut self, ctx: &egui::Context, doc: &Presentation, painter: &egui::Painter, srect: Rect, now: f64) -> bool {
        let Some((zoom_slide, other)) = self.zoom_fly.flight.as_ref().map(|f| (f.tile.slide, f.other)) else { return false };
        for i in [zoom_slide, other] {
            if !self.zoom_fly.pics.iter().any(|(k, _)| *k == i) {
                let tex = match &self.tex {
                    Some((k, t)) if k.slide == i => t.clone(),
                    _ => slide_picture(ctx, doc, i, srect),
                };
                self.zoom_fly.pics.push((i, tex));
            }
        }
        self.paint_zoom_in(painter, srect, now);
        ctx.request_repaint();
        true
    }

    /// Draw the zoom playing into `srect` with the pictures already made (the Presenter View's
    /// slide shows the same zoom).
    pub(super) fn paint_zoom_in(&self, painter: &egui::Painter, srect: Rect, now: f64) {
        let Some(f) = &self.zoom_fly.flight else { return };
        let pic = |i: usize| self.zoom_fly.pics.iter().find(|(k, _)| *k == i).map(|(_, t)| t.id());
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        if let Some(t) = pic(f.tile.slide) {
            painter.image(t, srect, uv, Color32::WHITE);
        }
        let t = ((now - f.start) / f.tile.secs.max(1e-3)) as f32;
        let t = if f.back { 1.0 - t } else { t };
        if let Some(tex) = pic(f.other) {
            painter.image(tex, zoom_rect(tile_on_screen(f.tile, srect), srect, t), uv, Color32::WHITE);
        }
    }
}

/// The tile's rectangle on screen, its slide drawn in `srect`.
fn tile_on_screen(tile: Tile, srect: Rect) -> Rect {
    let (sw, sh) = (tile.size.0.max(1.0), tile.size.1.max(1.0));
    let (x, y, w, h) = tile.rect;
    let sx = srect.width() / sw;
    let sy = srect.height() / sh;
    Rect::from_min_max(pos2(srect.min.x + x * sx, srect.min.y + y * sy), pos2(srect.min.x + (x + w) * sx, srect.min.y + (y + h) * sy))
}

/// Slide `i` rendered at the size it takes on screen.
fn slide_picture(ctx: &egui::Context, doc: &Presentation, i: usize, srect: Rect) -> TextureHandle {
    let ppp = ctx.pixels_per_point();
    let size = crate::textures::fit_size(
        ((srect.width() * ppp).round().clamp(1.0, 8192.0) as u32, (srect.height() * ppp).round().clamp(1.0, 8192.0) as u32),
        crate::textures::max_side(ctx),
    );
    let scale = size.0 as f64 / doc.slide_size.width.max(1.0);
    let img = deckcraft_render::render_slide(doc, i, &deckcraft_render::RenderOpts { scale, size: Some(size), ..Default::default() });
    crate::textures::upload(ctx, format!("show-zoom-{i}"), crate::textures::to_color_image(&img, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    #[test]
    fn the_rectangle_runs_from_the_tile_to_the_full_slide_with_an_eased_curve() {
        let tile = r(100.0, 100.0, 200.0, 156.0);
        let full = r(0.0, 0.0, 1000.0, 562.5);
        assert_eq!(zoom_rect(tile, full, 0.0), tile);
        assert_eq!(zoom_rect(tile, full, 1.0), full);
        assert_eq!(zoom_rect(tile, full, 0.5), r(50.0, 50.0, 600.0, 359.25));
        assert_eq!(zoom_rect(tile, full, -1.0), tile);
        assert_eq!(zoom_rect(tile, full, 2.0), full);
        assert!((zoom_rect(tile, full, 0.25).min.x - 84.375).abs() < 1e-4);
    }
}
