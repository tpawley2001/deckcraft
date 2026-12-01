//! Entrance motion of Stretch, Crawl, Spiral, Ease In, Boomerang and Basic Zoom, following the
//! `p:anim` timing PowerPoint writes for these presets (ECMA-376 Part 1 §19.5.4 on `ppt_x` /
//! `ppt_y` / `ppt_w` / `ppt_h` / `style.rotation`: the shape centre and size as fractions of the
//! slide; `p:cTn` accel / decel eased as in [`ease`]).

use std::f64::consts::PI;

use deckcraft_model::Xfrm;

use crate::AnimState;
use crate::easing::ease;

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
        "boomerang" => {
            // First half (decel 0.5): turns in from -90 deg, narrows to 5 % width and swings in
            // from the right and above; second half (accel 0.5): widens back and drops into place.
            // The whole effect fades in (decel 0.5).
            let first = ease(p * 2.0, 0.0, 0.5, 0.0);
            let second = ease(p * 2.0 - 1.0, 0.5, 0.0, 0.0);
            st.rotate = -90.0 * (1.0 - first);
            st.offset_x = 0.4 * sw * (1.0 - first);
            if p < 0.5 {
                st.scale_x = 1.0 - 0.95 * first;
                st.offset_y = (-0.2 + 0.3 * first) * sh;
            } else {
                st.scale_x = 0.05 + 0.95 * second;
                st.offset_y = 0.1 * (1.0 - second) * sh;
            }
            st.opacity = ease(p, 0.0, 0.5, 0.0);
        }
        "basicZoom" => {
            // Width and height grow linearly about the centre; no fade. Out was not measured
            // and keeps the fallback.
            let from = match option {
                "" | "in" => 0.0,
                "inSlightly" => 2.0 / 3.0,
                _ => return None,
            };
            st.scale_x = from + (1.0 - from) * p;
            st.scale_y = st.scale_x;
        }
        _ => return None,
    }
    Some(st)
}

/// Whether `option` of the captured `effect` plays natively: Basic Zoom Out was not measured and
/// keeps playing from its kept behaviours (or the fallback fade).
pub(crate) fn captured_option_plays(effect: &str, option: &str) -> bool {
    !(effect == "basicZoom" && !matches!(option, "" | "in" | "inSlightly"))
}

/// Captured presets measured as entrances only: their exit ids stay without native playback.
pub(crate) fn entrance_only(effect: &str) -> bool {
    matches!(effect, "boomerang" | "basicZoom")
}
