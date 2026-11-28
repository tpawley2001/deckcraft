//! In-canvas animation preview: the current slide's effects played on the editor canvas
//! (Animations ▸ Preview, Animation Pane ▸ Play All). The slide show uses the same mapping.

use deckcraft_anim::{AnimState, Timeline};
use deckcraft_geom::Vec2;
use deckcraft_model::ShapeId;
use deckcraft_render::{ParaState, ShapeState};

/// How long the finished sequence stays on the canvas before the editor draws the slide at rest.
pub const HOLD_SECS: f64 = 0.45;

/// Shape and paragraph state when `step` main steps are done and the current step has played `t` seconds.
pub fn shape_state(tl: &Timeline, id: ShapeId, step: usize, t: f64) -> ShapeState {
    let a = tl.state(id, None, step, t);
    ShapeState {
        visible: a.visible,
        opacity: a.opacity,
        offset: Vec2::new(a.offset_x, a.offset_y),
        scale: (a.scale_x, a.scale_y),
        rotate: a.rotate,
        clip: a.clip,
        reveal: a.reveal,
        tint: a.tint,
        paras: tl
            .paragraph_targets(id)
            .into_iter()
            .map(|p| {
                let a = tl.state(id, Some(p), step, t);
                (p, ParaState { visible: a.visible, opacity: a.opacity, offset: Vec2::new(a.offset_x, a.offset_y) })
            })
            .collect(),
        units: unit_states(tl, id, step, t, &a),
    }
}

/// States of the text units (words, letters) of `id` animated one after another, relative to the
/// shape's own state `shape` as the renderer composes them.
pub(crate) fn unit_states(tl: &Timeline, id: ShapeId, step: usize, t: f64, shape: &AnimState) -> Vec<((usize, usize, usize), ParaState)> {
    tl.unit_targets(id)
        .into_iter()
        .map(|u| {
            let a = tl.unit_state(id, u, step, t);
            // The renderer draws the text inside the shape's own state: take that back out.
            let opacity = if shape.opacity > 1e-3 { (a.opacity / shape.opacity).clamp(0.0, 1.0) } else { a.opacity };
            let offset = Vec2::new(a.offset_x - shape.offset_x, a.offset_y - shape.offset_y);
            ((u.para, u.start, u.end), ParaState { visible: a.visible, opacity, offset })
        })
        .collect()
}

/// State on the play-everything clock (preview and Play All).
pub fn shape_state_at(tl: &Timeline, id: ShapeId, time: f64) -> ShapeState {
    let (step, t) = tl.locate(time);
    shape_state(tl, id, step, t)
}
