//! Build (entrance) animations of `.ppt` shapes: the `AnimationInfoAtom` ([MS-PPT] 2.13.4) inside
//! a shape's `AnimationInfoContainer`, mapped onto the flat effect list of
//! [`deckcraft_model::anim::Animation`].
//!
//! PowerPoint 2002 and later also store an extended timing tree, read by [`crate::pp10`]; when it
//! yields effects they replace these builds. Chart element builds are not read.

use std::collections::HashMap;

use deckcraft_color::Rgba;
use deckcraft_model::anim::{
    AnimClass, AnimStart, Animation, BuildRole, Iterate, IterateDelay, IterateUnit, ParagraphBuild, TextBuild, animation_info, paragraph_build_roles,
};
use deckcraft_model::{MediaId, Shape, ShapeId, find_shape};

use crate::record::Rec;

/// `RT_AnimationInfo`.
pub const ANIMATION_INFO: u16 = 0x1014;
/// `RT_AnimationInfoAtom`.
pub const ANIMATION_INFO_ATOM: u16 = 0x0FF1;
/// Most animations read for one slide.
pub const MAX_ANIMATIONS: usize = 1_000;

/// The fields of an `AnimationInfoAtom` the import uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Build {
    pub automatic: bool,
    /// `soundIdRef` when `fSound` requests a nonzero sound id.
    pub sound: Option<u32>,
    /// `fStopSound`: every sound still playing stops when this build starts.
    pub stop_sound: bool,
    pub delay_ms: i32,
    pub order: i16,
    /// `animBuildType`.
    pub build: u8,
    pub effect: u8,
    pub direction: u8,
    /// `animAfterEffect`.
    pub after: u8,
    /// `dimColor`: red, green, blue, index (a ColorIndexStruct).
    pub dim: [u8; 4],
    /// `textBuildSubEffect`: 0 all at once, 1 by word, 2 by character.
    pub sub: u8,
}

/// The build in a shape's client data container, if it holds a complete `AnimationInfoAtom`.
pub fn build(client_data: &Rec) -> Option<Build> {
    let a = client_data.child(ANIMATION_INFO)?.child(ANIMATION_INFO_ATOM)?;
    if a.data.len() < 28 {
        return None;
    }
    let flags = a.u16(4)?;
    Some(Build {
        automatic: (flags >> 2) & 0x3 == 1,
        sound: if (flags >> 4) & 0x3 == 1 { Some(a.u32(8)?).filter(|id| *id != 0) } else { None },
        stop_sound: (flags >> 6) & 0x3 == 1,
        delay_ms: a.i32(12)?,
        order: a.i16(16)?,
        build: a.u8(20)?,
        effect: a.u8(21)?,
        direction: a.u8(22)?,
        after: a.u8(23)?,
        dim: [a.u8(0)?, a.u8(1)?, a.u8(2)?, a.u8(3)?],
        sub: a.u8(24)?,
    })
}

/// `animBuildType` 0xFE: the shape plays its master placeholder's build.
pub const FOLLOW_MASTER: u8 = 0xFE;

/// The master placeholder type ([MS-PPT] 2.13.21) whose build a slide placeholder of type `kind`
/// follows, most specific first.
fn master_kinds(kind: u8) -> &'static [u8] {
    match kind {
        0x0D | 0x11 => &[0x01],
        0x0F => &[0x03, 0x01],
        0x0E | 0x12 | 0x13 => &[0x02],
        0x10 => &[0x04, 0x02],
        _ => &[],
    }
}

/// The build a slide shape plays: its own, or for a "follow master" build on a placeholder of type
/// `kind`, the master placeholder's (from `master`, by master placeholder type) at the slide build's
/// position in the order. `None` when there is nothing to follow.
pub fn resolve(b: Build, kind: Option<u8>, master: &[(u8, Build)]) -> Option<Build> {
    if b.build != FOLLOW_MASTER {
        return Some(b);
    }
    let m = master_kinds(kind?).iter().find_map(|k| master.iter().find(|(mk, _)| mk == k).map(|(_, m)| *m))?;
    (m.build != 0 && m.build != FOLLOW_MASTER).then_some(Build { order: b.order, ..m })
}

/// The colour of a `ColorIndexStruct` ([MS-PPT] 2.12.2): a scheme slot, the explicit red/green/blue
/// bytes, or nothing for an undefined index.
pub(crate) fn color_index(dim: [u8; 4], scheme: &[Rgba; 8]) -> Option<Rgba> {
    match dim[3] {
        0..=7 => scheme.get(usize::from(dim[3])).copied(),
        0xFE => Some(Rgba::rgb(dim[0], dim[1], dim[2])),
        _ => None,
    }
}

/// (animEffect, animEffectDirection or `None` for any, effect id, option).
const EFFECTS: &[(u8, Option<u8>, &str, &str)] = &[
    (0x00, None, "appear", ""),
    (0x02, Some(0), "blinds", "vert"),
    (0x02, Some(1), "blinds", "horz"),
    (0x03, Some(0), "checkerboard", "across"),
    (0x03, Some(1), "checkerboard", "down"),
    (0x05, None, "dissolve", ""),
    (0x06, None, "fade", ""),
    (0x08, Some(0), "randomBars", "horz"),
    (0x08, Some(1), "randomBars", "vert"),
    (0x09, Some(4), "strips", "lu"),
    (0x09, Some(5), "strips", "ru"),
    (0x09, Some(6), "strips", "ld"),
    (0x09, Some(7), "strips", "rd"),
    (0x0A, Some(0), "wipe", "r"),
    (0x0A, Some(1), "wipe", "b"),
    (0x0A, Some(2), "wipe", "l"),
    (0x0A, Some(3), "wipe", "t"),
    (0x0B, Some(0), "box", "out"),
    (0x0B, Some(1), "box", "in"),
    (0x0C, Some(0), "fly", "l"),
    (0x0C, Some(1), "fly", "t"),
    (0x0C, Some(2), "fly", "r"),
    (0x0C, Some(3), "fly", "b"),
    (0x0C, Some(4), "fly", "lt"),
    (0x0C, Some(5), "fly", "rt"),
    (0x0C, Some(6), "fly", "lb"),
    (0x0C, Some(7), "fly", "rb"),
    (0x0C, Some(8), "peek", "l"),
    (0x0C, Some(9), "peek", "b"),
    (0x0C, Some(10), "peek", "r"),
    (0x0C, Some(11), "peek", "t"),
    (0x0D, Some(0), "split", "horzOut"),
    (0x0D, Some(1), "split", "horzIn"),
    (0x0D, Some(2), "split", "vertOut"),
    (0x0D, Some(3), "split", "vertIn"),
    (0x11, None, "diamond", "out"),
    (0x1A, Some(1), "wheel", "1"),
    (0x1A, Some(2), "wheel", "2"),
    (0x1A, Some(3), "wheel", "3"),
    (0x1A, Some(4), "wheel", "4"),
    (0x1A, Some(8), "wheel", "8"),
    (0x1B, None, "circle", "out"),
];

/// The model effect and option for an `animEffect` and direction; Appear for the rest.
pub fn effect(effect: u8, direction: u8) -> (&'static str, &'static str) {
    EFFECTS.iter().find(|(e, d, ..)| *e == effect && d.is_none_or(|d| d == direction)).map_or(("appear", ""), |&(_, _, id, option)| (id, option))
}

/// The slide's animations from the builds of its shapes (in drawing order, with the ids the
/// shapes got), ordered by `orderID`; shapes without an explicit order play after, in drawing order.
pub fn animations(mut builds: Vec<(Build, ShapeId)>, shapes: &[Shape], scheme: &[Rgba; 8], sounds: &HashMap<u32, MediaId>) -> Vec<Animation> {
    builds.retain(|(b, _)| b.build != 0);
    builds.truncate(MAX_ANIMATIONS);
    builds.sort_by_key(|(b, _)| if b.order < 0 { (true, 0) } else { (false, b.order) });
    builds.into_iter().map(|(b, shape)| animation(&b, shape, shapes, scheme, sounds)).collect()
}

fn animation(b: &Build, shape: ShapeId, shapes: &[Shape], scheme: &[Rgba; 8], sounds: &HashMap<u32, MediaId>) -> Animation {
    let (id, option) = effect(b.effect, b.direction);
    let info = animation_info(id, AnimClass::Entrance);
    let sound = b.sound.and_then(|id| sounds.get(&id).copied());
    let mut a = Animation {
        shape,
        sound,
        // The Sound list is one choice: a sound to play wins over Stop Previous Sound.
        stop_sound: b.stop_sound && sound.is_none(),
        class: AnimClass::Entrance,
        effect: id.to_string(),
        option: option.to_string(),
        duration_ms: info.map_or(500, |i| i.4),
        preset_id: info.map(|i| i.3),
        after: match b.after {
            1 => color_index(b.dim, scheme).map(|c| c.hex()),
            2 => Some("hideOnNextClick".to_string()),
            3 => Some("hide".to_string()),
            _ => None,
        },
        ..Default::default()
    };
    if b.automatic {
        a.start = AnimStart::AfterPrevious;
        a.delay_ms = u32::try_from(b.delay_ms).unwrap_or(0);
    } else {
        a.start = AnimStart::OnClick;
        a.delay_ms = 0;
    }
    let text = find_shape(shapes, shape).and_then(|s| s.text.as_ref());
    // 2..=6: by paragraph down to outline level 1..5, when the shape has a paragraph to build.
    let by_paragraph = (2..=6).contains(&b.build) && text.is_some_and(|t| paragraph_build_roles(t).contains(&BuildRole::Top));
    if by_paragraph {
        a.text_build = TextBuild::ByParagraph;
        a.paragraph_build = Some(ParagraphBuild {
            group: "0".to_string(),
            build: Some("p".to_string()),
            build_level: Some(u32::from(b.build) - 1),
            ..Default::default()
        });
    }
    // 1: by word, 2: by character. A by-paragraph build keeps its paragraphs and iterates inside
    // each of them.
    if text.is_some() {
        let unit = match b.sub {
            1 => Some(IterateUnit::Word),
            2 => Some(IterateUnit::Letter),
            _ => None,
        };
        if let Some(unit) = unit {
            a.iterate = Some(Iterate { unit, backwards: false, delay: IterateDelay::Percent(10.0) });
            if !by_paragraph {
                a.text_build = if unit == IterateUnit::Word { TextBuild::ByWord } else { TextBuild::ByLetter };
            }
        }
    }
    a
}
