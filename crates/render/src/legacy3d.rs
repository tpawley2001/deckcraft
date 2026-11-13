//! Legacy 3-D perspective (`a:camera prst="legacyPerspective…"` with its own `a:rot`, as .ppt
//! 3-D shapes and WordArt import) drawn with a true perspective divide.
//!
//! The shape's plane is turned as [`camera::project3`] turns it, about the centre of its frame,
//! then seen from an eye [`EYE`] points in front of that centre: the nearer end of a turned shape
//! is drawn larger than the farther one, which an affine map can't show. The front face is the
//! shape's outline with every point projected (its fill is laid out over the frame as usual); the
//! extrusion's sides are quads between the projected front and back outlines, lit for their own
//! normals and drawn farthest first, behind the face.
//!
//! The eye distance was fitted to PowerPoint's PDF export of a 1990s deck's WordArt title turned
//! 18° about both axes in perspective: about 610 × 95 pt of text, its near end 1.6 times as tall
//! as its far end.

use deckcraft_color::Rgba;
use deckcraft_model::ColorRef;
use kurbo::{Affine, BezPath, Point, Rect};

use crate::camera::{self, Camera};
use crate::canvas::Canvas;
use crate::light::Lighting;

/// The eye's distance in front of the frame's centre, in points.
pub const EYE: f64 = 350.0;

/// Outlines with more edges than this (after flattening) are not extruded.
const MAX_EDGES: usize = 20_000;

/// A legacy perspective camera and the extrusion seen through it.
#[derive(Clone, Debug, PartialEq)]
pub struct Perspective {
    cam: Camera,
    /// Extrusion depth in points (0 when none).
    pub depth: f64,
    /// The extrusion's own colour, if set.
    pub color: Option<ColorRef>,
    pub lit: Lighting,
}

/// The legacy perspective camera of 3-D XML kept from the file, if it has one that turns.
pub fn from_raw(raw: &str) -> Option<Perspective> {
    let cam = camera::legacy_perspective(raw)?;
    let ex = crate::extrude::from_raw(raw);
    Some(Perspective { cam, depth: ex.as_ref().map_or(0.0, |e| e.depth), color: ex.and_then(|e| e.color), lit: Lighting::from_raw(raw) })
}

/// The projection of one frame: points in the frame's space (`pt` units per point) to the same
/// space, seen through the camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    cam: Camera,
    centre: Point,
    size: f64,
    /// Frame units per point.
    pub pt: f64,
}

/// Text seen through a legacy perspective camera: its frame's projection, the extrusion depth in
/// frame units, the sides' colour (each run's own when unset) and the lighting.
#[derive(Clone, Debug)]
pub struct TextPerspective {
    pub frame: Frame,
    pub depth: f64,
    pub side: Option<Rgba>,
    pub lit: Lighting,
}

impl Perspective {
    /// This camera over text in rect `tr` (frame units `pt` per point), the extrusion colour
    /// resolved by `rctx`.
    pub fn text(&self, rctx: &deckcraft_model::resolve::Ctx, tr: Rect, pt: f64) -> Option<TextPerspective> {
        let frame = self.frame(tr, pt)?;
        let side = self.color.as_ref().map(|c| rctx.color(c, None));
        Some(TextPerspective { frame, depth: self.depth * pt, side, lit: self.lit.clone() })
    }

    /// The projection of frame `r` whose units are `pt` per point; `None` for a degenerate frame.
    pub fn frame(&self, r: Rect, pt: f64) -> Option<Frame> {
        let size = r.width().max(r.height());
        if !(size.is_finite() && size > 1e-9 && pt.is_finite() && pt > 1e-12) {
            return None;
        }
        let dist = EYE * pt / size;
        dist.is_finite().then_some(Frame { cam: Camera { dist, ..self.cam }, centre: r.center(), size, pt })
    }
}

impl Frame {
    /// Where point `p` of the frame, `z` units in front of its plane, is drawn.
    pub fn map3(&self, p: Point, z: f64) -> Point {
        let q = camera::project3(&self.cam, p.x - self.centre.x, p.y - self.centre.y, z, self.size);
        let q = Point::new(q.x + self.centre.x, q.y + self.centre.y);
        if q.x.is_finite() && q.y.is_finite() { q } else { p }
    }

    /// Where point `p` of the front face is drawn.
    pub fn map(&self, p: Point) -> Point {
        self.map3(p, 0.0)
    }

    /// Where the camera sees direction `v` (x right, y down, z to the viewer).
    fn turn(&self, v: [f64; 3]) -> [f64; 3] {
        camera::rotate(&self.cam, v)
    }

    /// The eye, in the turned space relative to the centre.
    fn eye(&self) -> [f64; 3] {
        [0.0, 0.0, self.cam.dist * self.size]
    }
}

/// The box `r` (frame space) and its extrusion `depth` units deep cover once projected by `fr`.
pub fn reach(fr: &Frame, r: Rect, depth: f64) -> Rect {
    let depth = if depth.is_finite() { depth.max(0.0) } else { 0.0 };
    let corners = [Point::new(r.x0, r.y0), Point::new(r.x1, r.y0), Point::new(r.x1, r.y1), Point::new(r.x0, r.y1)];
    corners.iter().flat_map(|&c| [fr.map3(c, 0.0), fr.map3(c, -depth)]).fold(r, |b, p| b.union_pt(p))
}

/// The front face of `path` (frame space) projected by `fr`.
pub fn project(path: &BezPath, fr: &Frame) -> BezPath {
    let tol = (0.1 * fr.pt).max(1e-4);
    crate::warp::warp_path(path, tol, 4.0 * fr.pt, &|p| fr.map(p))
}

/// Draw the extrusion sides of `outline` (frame space, not projected), `depth` frame units deep,
/// under `m` (frame space to the output): one quad per flattened edge between the projected front
/// and back outlines, each facing the eye lit by `lit` for its own normal, farthest first.
pub fn draw_sides(ctx: &mut dyn Canvas, outline: &BezPath, fr: &Frame, depth: f64, m: Affine, side: Rgba, lit: &Lighting) {
    if !(depth.is_finite() && depth > 0.0) {
        return;
    }
    let lit = lit.turned(|l| fr.turn(l));
    let eye = fr.eye();
    let mut quads: Vec<(f64, BezPath, Rgba)> = vec![];
    for poly in &crate::pathgrad::polygons(outline) {
        if poly.len() > MAX_EDGES {
            continue;
        }
        let area: f64 = poly.windows(2).map(|q| q[0].x * q[1].y - q[1].x * q[0].y).sum::<f64>() / 2.0;
        for e in poly.windows(2) {
            let (a, b) = (e[0], e[1]);
            let d = b - a;
            let len = d.hypot();
            if len < 1e-9 {
                continue;
            }
            let n = kurbo::Vec2::new(d.y, -d.x) / len;
            let n = if area > 0.0 { n } else { -n };
            let vn = fr.turn([n.x, n.y, 0.0]);
            let mid = a.midpoint(b);
            let c = fr.turn([mid.x - fr.centre.x, mid.y - fr.centre.y, -depth / 2.0]);
            // Seen from the eye: the side faces it when the eye is on its outer side.
            let to_eye = [eye[0] - c[0], eye[1] - c[1], eye[2] - c[2]];
            if to_eye[0] * vn[0] + to_eye[1] * vn[1] + to_eye[2] * vn[2] < 0.0 {
                continue;
            }
            let mut q = BezPath::new();
            q.move_to(fr.map3(a, 0.0));
            q.line_to(fr.map3(b, 0.0));
            q.line_to(fr.map3(b, -depth));
            q.line_to(fr.map3(a, -depth));
            q.close_path();
            quads.push((c[2], q, lit.shade_side(side, vn)));
        }
    }
    quads.sort_by(|a, b| a.0.total_cmp(&b.0));
    ctx.set_transform(m);
    let seam = 0.6 / crate::scale_of(m).max(1e-6);
    for (_, q, c) in &quads {
        ctx.set_paint(crate::color(*c, 1.0));
        ctx.fill_path(q);
        // Close the hairline seams between neighbouring quads.
        ctx.set_stroke(kurbo::Stroke::new(seam));
        ctx.stroke_path(q);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = r#"<a:scene3d><a:camera prst="legacyPerspectiveFront"><a:rot lat="1080000" lon="20520000" rev="0"/></a:camera><a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d><a:sp3d extrusionH="457200"/>"#;

    #[test]
    fn reads_the_camera_and_depth() {
        let p = from_raw(RAW).unwrap();
        assert!((p.depth - 36.0).abs() < 1e-9);
        assert!(camera::from_raw(RAW).is_none(), "the affine approximation leaves it alone");
        assert!(from_raw(r#"<a:scene3d><a:camera prst="legacyPerspectiveFront"/></a:scene3d>"#).is_none(), "no turn: drawn flat");
        assert!(
            from_raw(r#"<a:scene3d><a:camera prst="legacyObliqueFront"><a:rot lat="1080000" lon="0" rev="0"/></a:camera></a:scene3d>"#).is_none()
        );
    }

    #[test]
    fn the_near_end_is_drawn_larger() {
        let p = from_raw(RAW).unwrap();
        let fr = p.frame(Rect::new(0.0, 0.0, 200.0, 100.0), 1.0).unwrap();
        let (tl, bl, tr, br) = (fr.map((0.0, 0.0).into()), fr.map((0.0, 100.0).into()), fr.map((200.0, 0.0).into()), fr.map((200.0, 100.0).into()));
        let (left, right) = ((bl - tl).hypot(), (br - tr).hypot());
        assert!(left > right * 1.1, "{left} vs {right}");
        // The centre stays where it was.
        assert!((fr.map((100.0, 50.0).into()) - Point::new(100.0, 50.0)).hypot() < 1e-9);
    }
}
