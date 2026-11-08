//! Custom shows (`NamedShowsContainer`, [MS-PPT] 2.6.2) and the Set Up Slide Show settings
//! (`SlideShowDocInfoAtom`, 2.6.1) of the document container.

use std::collections::{HashMap, HashSet};

use deckcraft_color::Rgba;
use deckcraft_model::{CustomShow, ShowSettings, SlideId};

use crate::doc::rt;
use crate::record::Rec;

/// Upper bound on the custom shows read from one file.
const MAX_SHOWS: usize = 4096;
/// Upper bound on the slide references of one custom show.
const MAX_SHOW_SLIDES: usize = 1 << 16;

const AUTO_ADVANCE: u16 = 1 << 0;
const SKIP_BUILDS: u16 = 1 << 1;
const USE_SLIDE_RANGE: u16 = 1 << 2;
const USE_NAMED_SHOW: u16 = 1 << 3;
const BROWSE_MODE: u16 = 1 << 4;
const KIOSK_MODE: u16 = 1 << 5;
const SKIP_NARRATION: u16 = 1 << 6;
const LOOP: u16 = 1 << 7;
const HIDE_SCROLL_BAR: u16 = 1 << 8;

/// The custom shows of the document. `slides` maps a `SlidePersistAtom` slide id to the slide it
/// became; references to anything else are dropped. Of shows sharing a name the first is kept.
pub fn custom_shows(document: &Rec, slides: &HashMap<u32, SlideId>) -> Vec<CustomShow> {
    let mut out: Vec<CustomShow> = Vec::new();
    let Some(list) = document.child(rt::NAMED_SHOWS) else { return out };
    for show in list.children_of(rt::NAMED_SHOW) {
        if out.len() >= MAX_SHOWS {
            break;
        }
        let Some(name) = show.child(rt::CSTRING).map(|s| crate::action::cstring(&s)) else { continue };
        if out.iter().any(|s| s.name == name) {
            continue;
        }
        let ids = show.child(rt::NAMED_SHOW_SLIDES).map_or_else(Vec::new, |a| {
            a.data.as_chunks::<4>().0.iter().take(MAX_SHOW_SLIDES).filter_map(|b| slides.get(&u32::from_le_bytes(*b)).copied()).collect()
        });
        out.push(CustomShow { name, slides: ids });
    }
    out
}

/// Drop the references of custom shows to slides not in `kept`.
pub fn keep_slides(shows: &mut [CustomShow], kept: &HashSet<SlideId>) {
    for show in shows {
        show.slides.retain(|id| kept.contains(id));
    }
}

/// The Set Up Slide Show settings of the document, or `None` when it has no usable
/// `SlideShowDocInfoAtom`. Scheme pen colours use the first main master's scheme.
pub fn settings(document: &Rec, scheme: &[Rgba; 8]) -> Option<ShowSettings> {
    let atom = document.child(rt::SLIDE_SHOW_DOC_INFO)?;
    let flags = atom.u16(76)?;
    let restart = atom.i32(4).unwrap_or(0);
    let start = atom.i16(8).unwrap_or(0);
    let end = atom.i16(10).unwrap_or(0);
    let units: Vec<u16> = (0..32).map_while(|i| atom.u16(12 + i * 2)).take_while(|&u| u != 0).collect();
    let named = String::from_utf16_lossy(&units);

    let has = |bit: u16| flags & bit != 0;
    let mut s = ShowSettings {
        use_timings: has(AUTO_ADVANCE),
        without_animation: has(SKIP_BUILDS),
        without_narration: has(SKIP_NARRATION),
        loop_until_esc: has(LOOP),
        ..ShowSettings::default()
    };
    if let Some(color) = crate::anim::color_index([atom.u8(0)?, atom.u8(1)?, atom.u8(2)?, atom.u8(3)?], scheme) {
        s.pen_color = color;
    }
    s.show_type = if has(KIOSK_MODE) {
        "kiosk"
    } else if has(BROWSE_MODE) {
        "browsed"
    } else {
        "speaker"
    }
    .into();
    if has(KIOSK_MODE) && restart > 0 {
        s.kiosk_restart_ms = u32::try_from(restart).ok();
    }
    if has(HIDE_SCROLL_BAR) && s.show_type == "browsed" {
        s.browse_scrollbar = Some(false);
    }
    if has(USE_SLIDE_RANGE) {
        if start >= 1 && start <= end {
            s.range = Some((u32::from(start.unsigned_abs()), u32::from(end.unsigned_abs())));
        }
    } else if has(USE_NAMED_SHOW) && !named.is_empty() {
        s.custom_show = Some(named);
    }
    Some(s)
}
