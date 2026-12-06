//! Custom animation from the PowerPoint 2002+ timing tree: the `ExtTimeNodeContainer`
//! ([MS-PPT] 2.8.15) in a slide's `___PPT10` programmable binary tag, read into
//! [`deckcraft_model::anim::Animation`] for entrance, emphasis, exit and motion-path effects.
//!
//! Text animated by word or letter (`TimeIterateDataAtom`) and "Hide after animation"
//! (a `TimeSubEffectContainer` setting `style.visibility` to `hidden`) are read with the effect.
//! Motion paths retain their stored path; rotation and scale amounts, the colour of colour
//! behaviours (RGB or scheme index) and dim after-effect colours (RGB or scheme index) are read alongside the effect.
//!
//! Media commands (effect type 6: Play, Pause, Stop) are read as media animations, named by
//! their preset or else by their call command. Action verbs, sounds and hide on next click
//! are not read.

use deckcraft_model::anim::{
    AnimClass, AnimStart, Animation, Iterate, IterateDelay, IterateUnit, TextBuild, animation_info, effect_for_preset, fallback_effect,
    option_from_subtype,
};
use deckcraft_model::{ColorRef, Rgba, Shape, ShapeId, find_shape};

use crate::record::{MAX_DEPTH, Rec, Records};

/// `RT_ProgTags`.
const PROG_TAGS: u16 = 0x1388;
/// `RT_ProgBinaryTag`.
const PROG_BINARY_TAG: u16 = 0x138A;
/// `RT_BinaryTagDataBlob`.
const BINARY_TAG_DATA_BLOB: u16 = 0x138B;
/// `RT_CString` (the tag name).
const CSTRING: u16 = 0x0FBA;
/// `RT_TimeExtTimeNodeContainer`.
const EXT_TIME_NODE: u16 = 0xF144;
/// `RT_TimeNode`.
const TIME_NODE: u16 = 0xF127;
/// `RT_TimePropertyList`.
const PROPERTY_LIST: u16 = 0xF13D;
/// `TimeMotionBehaviorContainer` ([MS-PPT] 2.8.41).
const MOTION_BEHAVIOUR: u16 = 0xF12E;
/// Rotation, scale and colour behaviours and their atoms ([MS-PPT] 2.8.52–2.8.61).
const ROTATION_BEHAVIOUR: u16 = 0xF12F;
const ROTATION_ATOM: u16 = 0xF138;
const SCALE_BEHAVIOUR: u16 = 0xF130;
const SCALE_ATOM: u16 = 0xF139;
const COLOR_BEHAVIOUR: u16 = 0xF12C;
const COLOR_ATOM: u16 = 0xF135;
/// `RT_TimeVariant`.
const VARIANT: u16 = 0xF142;
/// `RT_TimeConditionContainer`.
const CONDITION_CONTAINER: u16 = 0xF125;
/// `RT_TimeCondition`.
const CONDITION: u16 = 0xF128;
/// `RT_TimeClientVisualElement`.
const VISUAL_ELEMENT: u16 = 0xF13C;
/// `RT_TimeIterateData`.
const ITERATE: u16 = 0xF140;
/// `RT_TimeSubEffectContainer`.
const SUB_EFFECT: u16 = 0xF145;
/// `RT_TimeSetBehaviorContainer`.
const SET_BEHAVIOR_CONTAINER: u16 = 0xF131;
/// `RT_TimeBehaviorContainer`.
const BEHAVIOR_CONTAINER: u16 = 0xF12A;
/// `TimeCommandBehaviorContainer` (2.8.71) and its `TimeCommandBehaviorAtom` (2.8.72).
const COMMAND_BEHAVIOUR: u16 = 0xF132;
const COMMAND_ATOM: u16 = 0xF13B;
/// `commandBehaviorType` of a call command.
const COMMAND_CALL: u32 = 1;
/// `RT_TimeStringListContainer`.
const STRING_LIST: u16 = 0xF13E;
/// `RT_VisualShapeAtom`.
const VISUAL_SHAPE: u16 = 0x2AFB;

/// Time property ids (`TimePropertyID4TimeNode`).
const EFFECT_ID: u16 = 0x09;
const EFFECT_DIR: u16 = 0x0A;
const EFFECT_TYPE: u16 = 0x0B;
const AFTER_EFFECT: u16 = 0x0D;
const EFFECT_NODE_TYPE: u16 = 0x14;

/// `TimeConditionContainer` instance of a begin condition.
const BEGIN: u16 = 2;
/// `TimeNodeAtom` type of a behaviour node.
const BEHAVIOUR: u32 = 3;
/// `triggerEvent` of a mouse click.
const ON_CLICK: u32 = 5;

/// The properties of a time node the import uses.
#[derive(Default)]
struct Props {
    node_type: Option<i32>,
    class: Option<i32>,
    preset: Option<i32>,
    dir: Option<i32>,
    after_effect: bool,
}

fn props(node: &Rec) -> Props {
    let mut p = Props::default();
    let Some(list) = node.child(PROPERTY_LIST) else { return p };
    for v in list.children_of(VARIANT) {
        let int = || if v.data.len() >= 5 && v.u8(0) == Some(1) { v.i32(1) } else { None };
        match v.instance {
            EFFECT_NODE_TYPE => p.node_type = int(),
            EFFECT_TYPE => p.class = int(),
            EFFECT_ID => p.preset = int(),
            EFFECT_DIR => p.dir = int(),
            AFTER_EFFECT => p.after_effect = v.data.len() >= 2 && v.u8(0) == Some(0) && v.u8(1).is_some_and(|b| b != 0),
            _ => {}
        }
    }
    p
}

/// The timing tree of a slide container, if its `___PPT10` tag holds one.
fn tree<'a>(slide: &Rec<'a>) -> Option<Rec<'a>> {
    slide.children_of(PROG_TAGS).flat_map(|t| t.children().filter(|r| r.kind == PROG_BINARY_TAG)).find_map(|tag| {
        let name = tag.child(CSTRING)?;
        let units: Vec<u16> = name.data.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).take(16).collect();
        if String::from_utf16_lossy(&units) != "___PPT10" {
            return None;
        }
        let blob = tag.child(BINARY_TAG_DATA_BLOB)?;
        Records::new(blob.data).find(|r| r.kind == EXT_TIME_NODE)
    })
}

/// The slide's animations from its timing tree; empty when there is none (or it holds nothing
/// this import reads). `spids` maps OfficeArt shape ids to the converted shapes; `scheme` is the
/// slide's colour scheme, resolving scheme-indexed effect colours.
pub fn animations(slide: &Rec, spids: &[(u32, ShapeId)], shapes: &[Shape], scheme: &[Rgba; 8]) -> Vec<Animation> {
    let mut out = Vec::new();
    if let Some(root) = tree(slide) {
        let cx = Cx { spids, shapes, scheme };
        cx.walk(&root, 0, None, &mut out);
    }
    out
}

struct Cx<'s> {
    spids: &'s [(u32, ShapeId)],
    shapes: &'s [Shape],
    scheme: &'s [Rgba; 8],
}

/// `(sequence found, trigger)` of the sequence a node is in.
type Seq = Option<Option<ShapeId>>;

impl Cx<'_> {
    fn shape(&self, spid: u32) -> Option<ShapeId> {
        self.spids.iter().find(|(s, _)| *s == spid).map(|(_, id)| *id)
    }

    fn walk(&self, node: &Rec, depth: usize, seq: Seq, out: &mut Vec<Animation>) {
        if depth > MAX_DEPTH || out.len() >= crate::anim::MAX_ANIMATIONS {
            return;
        }
        let p = props(node);
        let seq = match p.node_type {
            Some(1..=3) => {
                if let Some(trigger) = seq
                    && let Some(a) = self.effect(node, &p, trigger)
                {
                    out.push(a);
                }
                return;
            }
            Some(4) => Some(None),
            Some(5) => Some(begin_conditions(node).find(|c| c.child(CONDITION).and_then(|a| a.u32(4)) == Some(ON_CLICK)).and_then(|c| {
                let spid = visual_shape(&c.child(VISUAL_ELEMENT)?)?.u32(8)?;
                self.shape(spid)
            })),
            _ => seq,
        };
        for child in node.children_of(EXT_TIME_NODE) {
            self.walk(&child, depth + 1, seq, out);
        }
    }

    fn effect(&self, node: &Rec, p: &Props, trigger: Option<ShapeId>) -> Option<Animation> {
        if p.after_effect {
            return None;
        }
        let class = match p.class? {
            1 => AnimClass::Entrance,
            2 => AnimClass::Exit,
            3 => AnimClass::Emphasis,
            4 => AnimClass::Path,
            6 => AnimClass::Media,
            _ => return None,
        };
        let preset_id = p.preset.and_then(|v| u32::try_from(v).ok());
        let media = if class == AnimClass::Media {
            match preset_id.and_then(|id| effect_for_preset(class, id)) {
                Some(e) => Some(e),
                None => Some(media_call(node, 0)?),
            }
        } else {
            None
        };
        let path = if class == AnimClass::Path { Some(motion_path(node)?) } else { None };
        let start = match p.node_type? {
            2 => AnimStart::WithPrevious,
            3 => AnimStart::AfterPrevious,
            _ => AnimStart::OnClick,
        };
        let target = target(node, 0)?;
        let shape = self.shape(target.u32(8)?)?;
        let effect = media.or_else(|| preset_id.and_then(|id| effect_for_preset(class, id))).unwrap_or_else(|| fallback_effect(class));
        let preset_subtype = p.dir.and_then(|v| u32::try_from(v).ok());
        let paragraph = if target.u32(0) == Some(2) { target.i32(12).and_then(|c| self.paragraph(shape, c)) } else { None };
        let duration_ms = behaviour_end(node, 0).unwrap_or_else(|| animation_info(effect, class).map_or(500, |i| i.4));
        let has_text = find_shape(self.shapes, shape).is_some_and(|s| s.text.is_some());
        let iterate = node.child(ITERATE).and_then(|a| iterate(&a)).filter(|_| has_text);
        // Like the down-level builds: one paragraph's effect iterates inside it, a whole shape's
        // effect builds its text by word or letter.
        let text_build = match iterate.map(|i| i.unit) {
            Some(IterateUnit::Word) if paragraph.is_none() => TextBuild::ByWord,
            Some(IterateUnit::Letter) if paragraph.is_none() => TextBuild::ByLetter,
            _ => TextBuild::AsOne,
        };
        let after = if node.children_of(SUB_EFFECT).any(|s| hides_after(&s)) {
            Some("hide".to_string())
        } else {
            node.children_of(SUB_EFFECT).find_map(|s| dim_after(&s, self.scheme))
        };
        let amount = behaviour_amount(node, 0, ROTATION_BEHAVIOUR, ROTATION_ATOM, 20)
            .or_else(|| behaviour_amount(node, 0, SCALE_BEHAVIOUR, SCALE_ATOM, 32).map(|v| v / 100.0));
        let color = behaviour_color(node, 0, self.scheme).map(ColorRef::rgb);
        let mut option = preset_subtype.map(|s| option_from_subtype(effect, s)).unwrap_or_default();
        if effect == "spin" && amount.is_some_and(|v| v < 0.0) {
            option = "counterClockwise".into();
        }
        Some(Animation {
            shape,
            class,
            effect: effect.to_string(),
            option,
            amount,
            color,
            start,
            duration_ms,
            delay_ms: begin_delay(node),
            paragraph,
            trigger,
            preset_id,
            preset_subtype,
            iterate,
            text_build,
            after,
            path,
            ..Default::default()
        })
    }

    /// The index of the paragraph of `shape`'s text holding character `at`.
    fn paragraph(&self, shape: ShapeId, at: i32) -> Option<u32> {
        let at = usize::try_from(at).ok()?;
        let text = find_shape(self.shapes, shape)?.text.as_ref()?;
        let mut start = 0usize;
        for (i, para) in text.paragraphs.iter().enumerate() {
            let end = start.saturating_add(para.text().encode_utf16().count()).saturating_add(1);
            if at < end {
                return u32::try_from(i).ok();
            }
            start = end;
        }
        None
    }
}

/// A `TimeIterateDataAtom`: interval (f32), type, direction, interval type and the flags saying
/// which of them are used. All at once (type 0) and unused types iterate nothing.
fn iterate(a: &Rec) -> Option<Iterate> {
    if a.data.len() < 20 {
        return None;
    }
    let flags = a.u32(16)?;
    if flags & 0x02 == 0 {
        return None;
    }
    let unit = match a.u32(4)? {
        1 => IterateUnit::Word,
        2 => IterateUnit::Letter,
        _ => return None,
    };
    let backwards = flags & 0x01 != 0 && a.u32(8)? == 1;
    let interval = f64::from(f32::from_bits(a.u32(0)?));
    let delay = if flags & 0x0C == 0x0C && interval.is_finite() && interval >= 0.0 {
        match a.u32(12)? {
            0 => IterateDelay::Ms(seconds_to_ms(interval)),
            1 => IterateDelay::Percent(interval),
            _ => IterateDelay::Percent(10.0),
        }
    } else {
        IterateDelay::Percent(10.0)
    };
    Some(Iterate { unit, backwards, delay })
}

/// Whole milliseconds of a finite, non-negative number of seconds, capped at an hour.
fn seconds_to_ms(s: f64) -> u32 {
    let ms = (s * 1000.0).round().clamp(0.0, 3_600_000.0);
    // In range after the clamp: the cast cannot truncate.
    ms as u32
}

/// Whether a `TimeSubEffectContainer` is "Hide after animation": an after-effect setting
/// `style.visibility` to `hidden`.
fn hides_after(sub: &Rec) -> bool {
    if !props(sub).after_effect {
        return false;
    }
    sub.children_of(SET_BEHAVIOR_CONTAINER).any(|set| {
        let to = set.children_of(VARIANT).find(|v| v.instance == 1).and_then(|v| string_variant(&v));
        let lists =
            set.children_of(STRING_LIST).chain(set.children_of(BEHAVIOR_CONTAINER).flat_map(|b| b.children_of(STRING_LIST).collect::<Vec<_>>()));
        let names: Vec<String> =
            lists.filter(|l| l.instance == 1).flat_map(|l| l.children_of(VARIANT).filter_map(|v| string_variant(&v)).collect::<Vec<_>>()).collect();
        to.as_deref() == Some("hidden")
            && names.len() == 1
            && names.iter().all(|n| {
                // Attribute names match case-insensitively, as in PowerPoint ([MS-OI29500] 2.1.1144).
                n.trim().eq_ignore_ascii_case("style.visibility")
            })
    })
}

/// First usable "by" value in depth-first behaviour order. Only time nodes are traversed:
/// sub-effects must never supply the parent effect's amount.
fn behaviour_amount(node: &Rec, depth: usize, container: u16, atom: u16, min_len: usize) -> Option<f64> {
    if depth > MAX_DEPTH {
        return None;
    }
    for child in node.children() {
        if child.kind == container {
            let value = child.child(atom).filter(|a| a.data.len() >= min_len).and_then(|a| {
                if a.u32(0)? & 1 == 0 {
                    return None;
                }
                let by = f64::from(f32::from_bits(a.u32(4)?));
                by.is_finite().then_some(by)
            });
            if value.is_some() {
                return value;
            }
        } else if child.kind == EXT_TIME_NODE
            && let Some(value) = behaviour_amount(&child, depth + 1, container, atom, min_len)
        {
            return Some(value);
        }
    }
    None
}

/// First usable "to" colour of a colour behaviour in depth-first order, searched like
/// [`behaviour_amount`]: sub-effects (the dim colour) never supply the effect's colour.
fn behaviour_color(node: &Rec, depth: usize, scheme: &[Rgba; 8]) -> Option<Rgba> {
    if depth > MAX_DEPTH {
        return None;
    }
    for child in node.children() {
        let found = if child.kind == COLOR_BEHAVIOUR {
            child.child(COLOR_ATOM).and_then(|a| color_to(&a, scheme))
        } else if child.kind == EXT_TIME_NODE {
            behaviour_color(&child, depth + 1, scheme)
        } else {
            None
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The colour of a `TimeColorBehaviorAtom`. When its to-flag is set, `colorTo`: RGB (model 0) or a
/// colour-scheme index (model 2) resolved against `scheme`. Otherwise, when its by-flag is set and
/// `colorBy` is a scheme index, that scheme colour ([MS-PPT] 2.8.55): RGB and HSL `colorBy` values
/// are offsets, not colours, and are not read.
fn color_to(a: &Rec, scheme: &[Rgba; 8]) -> Option<Rgba> {
    if a.data.len() < 60 {
        return None;
    }
    let flags = a.u32(0)?;
    if flags & 4 != 0 {
        return colour_at(a, 44, scheme);
    }
    if flags & 1 != 0 && a.u32(12)? == 2 {
        return colour_at(a, 12, scheme);
    }
    None
}

/// The 16-byte colour at `at` (model, then three components): RGB (model 0) or a colour-scheme
/// index (model 2) into `scheme`. Other models, out-of-range components or indices give `None`.
fn colour_at(a: &Rec, at: usize, scheme: &[Rgba; 8]) -> Option<Rgba> {
    match a.u32(at)? {
        0 => {
            let r = u8::try_from(a.i32(at + 4)?).ok()?;
            let g = u8::try_from(a.i32(at + 8)?).ok()?;
            let b = u8::try_from(a.i32(at + 12)?).ok()?;
            Some(Rgba::rgb(r, g, b))
        }
        2 => scheme.get(usize::try_from(a.u32(at + 4)?).ok()?).copied(),
        _ => None,
    }
}

/// "To" colour of an after-effect (the dim colour) as `RRGGBB`: RGB or a colour-scheme index
/// resolved against `scheme`. Other colour models are left unset rather than inventing a value.
fn dim_after(sub: &Rec, scheme: &[Rgba; 8]) -> Option<String> {
    if !props(sub).after_effect {
        return None;
    }
    sub.children_of(COLOR_BEHAVIOUR).find_map(|color| {
        let a = color.child(COLOR_ATOM)?;
        if a.data.len() < 60 || a.u32(0)? & 4 == 0 {
            return None;
        }
        let c = colour_at(&a, 44, scheme)?;
        Some(format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b))
    })
}

/// The text of a string `TimeVariant` (type 3, UTF-16 up to a terminator), at most 64 units.
fn string_variant(v: &Rec) -> Option<String> {
    if v.u8(0)? != 3 {
        return None;
    }
    let body = v.data.get(1..)?;
    let units: Vec<u16> = body.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&u| u != 0).take(64).collect();
    Some(String::from_utf16_lossy(&units))
}

/// A node's begin conditions, in order.
fn begin_conditions<'a>(node: &Rec<'a>) -> impl Iterator<Item = Rec<'a>> + use<'a> {
    node.children().filter(|c| c.kind == CONDITION_CONTAINER && c.instance == BEGIN)
}

/// The delay of a node's first begin condition; 0 when it has none or waits indefinitely.
fn begin_delay(node: &Rec) -> u32 {
    begin_conditions(node)
        .next()
        .and_then(|c| c.child(CONDITION))
        .filter(|a| a.data.len() >= 16)
        .and_then(|a| a.i32(12))
        .and_then(|d| u32::try_from(d).ok())
        .unwrap_or(0)
}

/// The `VisualShapeAtom` of a visual element, when complete enough to name a shape.
fn visual_shape<'a>(element: &Rec<'a>) -> Option<Rec<'a>> {
    element.child(VISUAL_SHAPE).filter(|v| v.data.len() >= 12)
}

/// The first shape target under a node's behaviours, depth first (conditions are not targets).
fn target<'a>(node: &Rec<'a>, depth: usize) -> Option<Rec<'a>> {
    if depth > MAX_DEPTH {
        return None;
    }
    for child in node.children() {
        if child.kind == CONDITION_CONTAINER || child.kind == SUB_EFFECT {
            continue;
        }
        if child.kind == VISUAL_ELEMENT {
            if let Some(v) = visual_shape(&child) {
                return Some(v);
            }
            continue;
        }
        if child.is_container()
            && let Some(v) = target(&child, depth + 1)
        {
            return Some(v);
        }
    }
    None
}

/// The latest end (begin delay + duration) of the timed behaviour nodes under `node`; behaviours
/// of 1 ms or less (visibility sets) do not count.
fn behaviour_end(node: &Rec, depth: usize) -> Option<u32> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut end: Option<u32> = None;
    for child in node.children_of(EXT_TIME_NODE) {
        let own = child.child(TIME_NODE).filter(|a| a.data.len() >= 32).and_then(|a| {
            let flags = a.u32(28)?;
            let kind = if flags & 0x08 != 0 { a.u32(8)? } else { 0 };
            let dur = a.i32(24)?;
            (kind == BEHAVIOUR && flags & 0x10 != 0 && dur > 1).then(|| u32::try_from(dur).ok()).flatten()
        });
        let own = own.map(|d| begin_delay(&child).saturating_add(d));
        for e in [own, behaviour_end(&child, depth + 1)].into_iter().flatten() {
            end = Some(end.map_or(e, |x| x.max(e)));
        }
    }
    end
}

/// The media effect of the first call command under a node's behaviours, depth first:
/// `play`, `playFrom(...)` and `resume` play, `pause` and `togglePause` pause, `stop` stops.
/// Events and OLE verbs name no media effect.
fn media_call(node: &Rec, depth: usize) -> Option<&'static str> {
    if depth > MAX_DEPTH {
        return None;
    }
    for child in node.children() {
        if child.kind == COMMAND_BEHAVIOUR && child.is_container() {
            let Some(a) = child.child(COMMAND_ATOM).filter(|a| a.data.len() >= 8) else { continue };
            let flags = a.u32(0).unwrap_or(0);
            let kind = if flags & 1 != 0 { a.u32(4).unwrap_or(COMMAND_CALL) } else { COMMAND_CALL };
            if kind != COMMAND_CALL || flags & 2 == 0 {
                continue;
            }
            let Some(cmd) = child.children_of(VARIANT).find(|v| v.instance == 1).and_then(|v| string_variant(&v)) else { continue };
            let name = cmd.trim();
            let name = name.split('(').next().unwrap_or(name).trim();
            let effect = match name {
                "play" | "playFrom" | "resume" => Some("play"),
                "pause" | "togglePause" => Some("pause"),
                "stop" => Some("stop"),
                _ => None,
            };
            if effect.is_some() {
                return effect;
            }
        } else if child.kind == EXT_TIME_NODE
            && let Some(effect) = media_call(&child, depth + 1)
        {
            return Some(effect);
        }
    }
    None
}

/// Read varPath from the first motion behaviour, without changing its path syntax.
fn motion_path(node: &Rec) -> Option<String> {
    fn first_motion<'a>(node: &Rec<'a>, depth: usize) -> Option<Rec<'a>> {
        if depth > MAX_DEPTH {
            return None;
        }
        for child in node.children() {
            if child.kind == MOTION_BEHAVIOUR && child.is_container() {
                return Some(child);
            }
            if child.kind == EXT_TIME_NODE
                && let Some(motion) = first_motion(&child, depth + 1)
            {
                return Some(motion);
            }
        }
        None
    }

    let motion = first_motion(node, 0)?;
    let variant = motion.children_of(VARIANT).find(|v| v.instance == 1)?;
    if variant.u8(0) != Some(3) {
        return None;
    }
    let bytes = variant.data.get(1..)?;
    // Bound allocation before decoding hostile input; reject incomplete UTF-16 units.
    if bytes.len() > 65_536 * 2 || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    let mut path = String::from_utf16(&units).ok()?;
    path.truncate(path.trim_end_matches('\0').len());
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::{EXT_TIME_NODE, MAX_DEPTH, ROTATION_ATOM, ROTATION_BEHAVIOUR, Rec, SUB_EFFECT, behaviour_amount};
    use crate::record::build::{atom, container};

    #[test]
    fn amount_search_is_depth_first_and_bounded() {
        let rotation = |value: f32| {
            let mut bytes = 1u32.to_le_bytes().to_vec();
            bytes.extend_from_slice(&value.to_le_bytes());
            bytes.resize(20, 0);
            container(ROTATION_BEHAVIOUR, 0, &[atom(ROTATION_ATOM, 0, &bytes)])
        };
        let read = |bytes: &[u8]| Rec::at(bytes, 0).and_then(|r| behaviour_amount(&r, 0, ROTATION_BEHAVIOUR, ROTATION_ATOM, 20));
        let bytes = container(
            EXT_TIME_NODE,
            0,
            &[container(SUB_EFFECT, 0, &[rotation(10.0)]), container(EXT_TIME_NODE, 0, &[rotation(f32::INFINITY), rotation(90.0)]), rotation(180.0)],
        );
        assert_eq!(read(&bytes), Some(90.0));
        let mut nested = rotation(45.0);
        for _ in 0..MAX_DEPTH + 2 {
            nested = container(EXT_TIME_NODE, 0, &[nested]);
        }
        assert_eq!(read(&nested), None);
    }
}
