//! Media commands read from the PowerPoint 2002+ timing tree: an effect node of effect type 6
//! ("media command", [MS-PPT] 2.8.24) whose behaviour is a `TimeCommandBehaviorContainer`
//! (0xF132, 2.8.71) holding a `TimeCommandBehaviorAtom` (0xF13B, 2.8.72) and the command string
//! in a `TimeVariantString` (0xF142 instance 1, type 3, 2.8.82). They become `AnimClass::Media`
//! animations (Play / Pause / Stop), like a `.pptx` `p:cmd` media call.
//! Child module of `tests_pp10`: reuses its record builders.
#![allow(clippy::unwrap_used)]

use super::*;

const COMMAND_CONTAINER: u16 = 0xF132;
const COMMAND: u16 = 0xF13B;
// EffectType
const ACTION_VERB: i32 = 5;
const MEDIA_COMMAND: i32 = 6;
// TimeCommandBehaviorTypeEnum
const EVENT: u32 = 0;
const CALL: u32 = 1;
const OLE_VERB: u32 = 2;

/// A behaviour time node holding a command behaviour of `kind` running `command` on shape `spid`.
fn command(spid: u32, kind: u32, cmd: &str) -> Vec<u8> {
    // fTypePropertyUsed | fCommandPropertyUsed, then commandBehaviorType.
    let mut a = 0x3u32.to_le_bytes().to_vec();
    a.extend_from_slice(&kind.to_le_bytes());
    let mut s = vec![3u8];
    s.extend(utf16(cmd));
    let common = container(BEHAVIOR_CONTAINER, 0, &[atom(BEHAVIOR, 0, &[0; 16]), target(0, spid, (0, 0))]);
    let behaviour = container(COMMAND_CONTAINER, 0, &[atom(COMMAND, 0, &a), atom(VARIANT, 1, &s), common]);
    container(EXT_TIME_NODE, 0, &[node_atom(BEHAVIOUR, Some(1)), begin(0), behaviour])
}

fn media(f: Fx, kind: u32, cmd: &str) -> Vec<u8> {
    effect_with(f, vec![command(f.spid, kind, cmd)])
}

/// PowerPoint's media presets: 1 Play (`playFrom(0.0)`), 2 Pause (`togglePause`), 3 Stop.
#[test]
fn play_pause_and_stop_commands_become_media_animations() {
    let tree = root(vec![main_sequence(vec![
        click(vec![(0, vec![media(fx(CLICK, MEDIA_COMMAND, 1, 3101), CALL, "playFrom(0.0)")])]),
        click(vec![(0, vec![media(fx(CLICK, MEDIA_COMMAND, 2, 3101), CALL, "togglePause")])]),
        click(vec![(0, vec![media(fx(CLICK, MEDIA_COMMAND, 3, 3101), CALL, "stop")])]),
    ])]);
    let p = import_with(&[plain(3101)], Some(ppt10(&[tree])));
    let s = &p.slides[0];
    let a = &s.animations;
    assert_eq!(a.len(), 3, "{a:?}");
    for (x, (effect, preset)) in a.iter().zip([("play", 1), ("pause", 2), ("stop", 3)]) {
        assert_eq!((x.shape, x.class, x.effect.as_str()), (s.shapes[0].id, AnimClass::Media, effect));
        assert_eq!((x.start, x.preset_id, x.trigger), (AnimStart::OnClick, Some(preset), None));
    }
}

/// Without a known preset id the command string decides: `play`, `playFrom(s)` and `resume`
/// play, `pause` and `togglePause` pause, `stop` stops. With / after previous starts are kept.
#[test]
fn the_command_string_decides_without_a_known_preset() {
    let cases = [
        (WITH, "play", "play", AnimStart::WithPrevious),
        (AFTER, "playFrom(2.5)", "play", AnimStart::AfterPrevious),
        (WITH, "resume", "play", AnimStart::WithPrevious),
        (WITH, "pause", "pause", AnimStart::WithPrevious),
        (AFTER, "togglePause", "pause", AnimStart::AfterPrevious),
        (WITH, "stop", "stop", AnimStart::WithPrevious),
    ];
    let effects = cases.iter().map(|(node, cmd, ..)| media(fx(*node, MEDIA_COMMAND, 0, 3111), CALL, cmd)).collect();
    let tree = root(vec![main_sequence(vec![click(vec![(0, effects)])])]);
    let p = import_with(&[plain(3111)], Some(ppt10(&[tree])));
    let a = &p.slides[0].animations;
    assert_eq!(a.len(), cases.len(), "{a:?}");
    for (i, (x, (_, cmd, effect, start))) in a.iter().zip(cases).enumerate() {
        assert_eq!((x.class, x.effect.as_str(), x.start), (AnimClass::Media, effect, start), "#{i} {cmd}");
    }
}

/// A media command in an interactive sequence keeps the shape that triggers it.
#[test]
fn a_triggered_media_command_keeps_its_trigger() {
    let trigger = cond(BEGIN, 1, 5, 0, 0, Some(target(0, 3121, (0, 0))));
    let interactive = container(
        EXT_TIME_NODE,
        0,
        &[
            node_atom(SEQUENTIAL, None),
            props(&[int(EFFECT_NODE_TYPE, INTERACTIVE_SEQUENCE)]),
            trigger,
            click(vec![(0, vec![media(fx(CLICK, MEDIA_COMMAND, 1, 3122), CALL, "playFrom(0.0)")])]),
        ],
    );
    let p = import_with(&[plain(3121), plain(3122)], Some(ppt10(&[root(vec![interactive])])));
    let s = &p.slides[0];
    let a = &s.animations;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].shape, a[0].class, a[0].effect.as_str()), (s.shapes[1].id, AnimClass::Media, "play"));
    assert_eq!(a[0].trigger, Some(s.shapes[0].id));
}

/// Not media commands: action verbs (effect type 5, OLE verbs), a type-6 node whose only command
/// is the `onstopaudio` event or an OLE verb, and a type-6 node with no command behaviour and no
/// known preset. None of them become animations, and none stops the effects around it.
#[test]
fn verbs_events_and_empty_commands_are_skipped() {
    let tree = root(vec![main_sequence(vec![click(vec![(
        0,
        vec![
            effect(fx(CLICK, ENTRANCE, 10, 3131)),
            media(fx(WITH, ACTION_VERB, 0, 3132), OLE_VERB, "0"),
            media(fx(WITH, MEDIA_COMMAND, 0, 3132), EVENT, "onstopaudio"),
            media(fx(WITH, MEDIA_COMMAND, 0, 3132), OLE_VERB, "1"),
            effect_with(fx(WITH, MEDIA_COMMAND, 0, 3132), vec![]),
            effect(fx(WITH, EXIT, 10, 3131)),
        ],
    )])])]);
    let p = import_with(&[plain(3131), plain(3132)], Some(ppt10(&[tree])));
    let a = &p.slides[0].animations;
    let got: Vec<(AnimClass, &str)> = a.iter().map(|x| (x.class, x.effect.as_str())).collect();
    assert_eq!(got, vec![(AnimClass::Entrance, "fade"), (AnimClass::Exit, "fadeOut")], "{a:?}");
}

/// The imported commands are saved as `.pptx` media calls and read back the same.
#[test]
fn media_commands_survive_a_pptx_round_trip() {
    let tree = root(vec![main_sequence(vec![
        click(vec![(0, vec![media(fx(CLICK, MEDIA_COMMAND, 1, 3141), CALL, "playFrom(0.0)")])]),
        click(vec![(0, vec![media(fx(CLICK, MEDIA_COMMAND, 2, 3141), CALL, "togglePause")])]),
        click(vec![(0, vec![media(fx(CLICK, MEDIA_COMMAND, 3, 3141), CALL, "stop")])]),
    ])]);
    let p = import_with(&[plain(3141)], Some(ppt10(&[tree])));
    let bytes = deckcraft_engine::cmd::file::save_bytes(&p, "pptx").unwrap();
    let back = deckcraft_engine::cmd::file::open_presentation("Media.pptx", &bytes).unwrap();
    let got: Vec<(AnimClass, &str)> = back.slides[0].animations.iter().map(|x| (x.class, x.effect.as_str())).collect();
    assert_eq!(got, vec![(AnimClass::Media, "play"), (AnimClass::Media, "pause"), (AnimClass::Media, "stop")]);
}
