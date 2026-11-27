//! Entrance motion of Stretch, Crawl, Spiral and Ease In, following the linear `p:anim` timing
//! PowerPoint writes for these presets (ECMA-376 Part 1 §19.5.4 on `ppt_x` / `ppt_y` / `ppt_w` /
//! `ppt_h`: the shape centre and size as fractions of the slide).

use std::f64::consts::PI;

use deckcraft_model::Xfrm;

use crate::AnimState;

/// The entrance state of `effect` at progress `p` (0..1), or `None` when `effect` is not one of
/// these presets. `xf` is the shape frame and `sw` x `sh` the slide size, in points.
pub(crate) fn captured_entrance(effect: &str, option: &str, p: f64, xf: Xfrm, sw: f64, sh: f64) -> Option<AnimState> {
    let q = 1.0 - p;
    let Xfrm { x, y, w, h, .. } = xf;
    let mut st = AnimState::default();
    match effect {
        "stretch" => {
            if option == "vert" {
                st.scale_y = p;
            } else {
                st.scale_x = p;
            }
        }
        "crawl" => match option {
            "t" => st.offset_y = -(y + h) * q,
            "l" => st.offset_x = -(x + w) * q,
            "r" => st.offset_x = (sw - x) * q,
            _ => st.offset_y = (sh - y) * q,
        },
        "spiral" => {
            // Centre as a slide fraction; the preset turns it once around the slide's
            // bottom-left corner while it grows from nothing.
            let cx = if sw > 0.0 { (x + w / 2.0) / sw } else { 0.0 };
            let cy = if sh > 0.0 { (y + h / 2.0) / sh } else { 0.0 };
            let a = -2.0 * PI * q;
            let (sin, cos) = a.sin_cos();
            let dx = (cos * -cx - sin * (1.0 - cy)) * q;
            let dy = (sin * -cx + cos * (1.0 - cy)) * q;
            st.scale_x = p;
            st.scale_y = p;
            st.offset_x = dx * sw;
            st.offset_y = dy * sh;
        }
        "easeIn" => {
            st.offset_x = -0.2 * sw * q;
            st.clip = Some([q, 0.0, 1.0, 1.0]);
        }
        _ => return None,
    }
    Some(st)
}
