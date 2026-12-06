//! Slide transitions (`p:transition`) and animations (`p:timing`).

use deckcraft_model::anim::{
    AnimClass, AnimStart, Animation, BuildRole, ChartBuildStep, ChartTarget, GraphicBuild, GraphicBuildKind, Iterate, IterateDelay, IterateUnit,
    KeptBehaviours, ParagraphBuild, TextBuild, Transition, TriggerEvent, build_filled, paragraph_build_roles,
};
use deckcraft_model::{Shape, ShapeKind, TextBody, find_shape, find_shape_mut};

use super::shapes::IdCtx;
use super::{Imp, Part, dml};
use crate::maps;
use crate::xml::El;

/// Keep layout/master timing separate from slide playback, ignoring the empty tmRoot scaffold.
pub fn kept_timing(part: &Part, root: &El) -> Option<String> {
    let t = root.child("timing")?;
    let empty_root = t.child("tnLst").is_some_and(|list| {
        let mut nodes = list.elements();
        let Some(par) = nodes.next().filter(|e| e.is("par")) else { return false };
        nodes.next().is_none() && par.child("cTn").is_some_and(|c| c.attr("nodeType") == Some("tmRoot") && c.child("childTnLst").is_none())
    });
    if empty_root && t.child("bldLst").is_none() {
        return None;
    }
    Some(part.keep(t))
}

fn ms_attr(e: &El, name: &str) -> Option<u32> {
    let v = e.attr(name)?.trim();
    if v == "indefinite" {
        return None;
    }
    v.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(0.0, 86_400_000.0) as u32)
}

fn iteration(c: &El) -> Option<Iterate> {
    let it = c.child("iterate")?;
    let unit = match it.attr("type") {
        Some("wd") => IterateUnit::Word,
        Some("lt") => IterateUnit::Letter,
        _ => IterateUnit::Element,
    };
    let value = |e: &El, max: f64| {
        let n = e.attr("val").and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(0.0);
        if n.is_nan() { 0.0 } else { n.clamp(0.0, max) }
    };
    let delay = if let Some(e) = it.child("tmPct") {
        IterateDelay::Percent(value(e, 10_000_000.0) / 1000.0)
    } else {
        IterateDelay::Ms(value(it.child("tmAbs")?, 86_400_000.0) as u32)
    };
    Some(Iterate { unit, backwards: it.bool("backwards").unwrap_or(false), delay })
}

pub fn transition(imp: &mut Imp, part: &Part, t: &El) -> Option<Transition> {
    let effect = t.elements().find(|e| !matches!(e.local(), "sndAc" | "extLst"));
    let mut tr = Transition { advance_on_click: t.bool("advClick").unwrap_or(true), advance_after_ms: ms_attr(t, "advTm"), ..Default::default() };
    match effect.and_then(maps::transition_from_xml) {
        Some((k, o)) => {
            tr.kind = k;
            tr.option = o;
        }
        None => match effect {
            Some(e) => {
                tr.kind = e.local().to_string();
                tr.raw = Some(part.keep(t));
            }
            None => tr.kind = "none".into(),
        },
    }
    let default_dur = deckcraft_model::anim::TRANSITIONS.iter().find(|x| x.0 == tr.kind).map(|x| x.3).unwrap_or(1000);
    // `spd` defaults to "fast" in the schema; PowerPoint omits both attributes for 0.5 s.
    tr.duration_ms = ms_attr(t, "dur").unwrap_or(match t.attr("spd") {
        Some("med") => 750,
        Some("slow") => default_dur.max(1000),
        _ => 500,
    });
    if let Some(snd) = t.path(&["sndAc", "stSnd", "snd"]) {
        tr.sound = dml::media_ref(imp, part, snd);
        tr.sound_loop = t.path(&["sndAc", "stSnd"]).and_then(|s| s.attr("loop")).is_some_and(|v| v == "1" || v == "true");
    }
    tr.stop_sound = t.path(&["sndAc", "endSnd"]).is_some();
    if tr.kind == "none" && tr.advance_on_click && tr.advance_after_ms.is_none() && tr.sound.is_none() && !tr.stop_sound {
        return None;
    }
    Some(tr)
}

struct Found<'a> {
    ctn: &'a El,
    trigger: Option<u32>,
    /// The event on `trigger` that starts the effect's interactive sequence.
    trigger_event: TriggerEvent,
    /// With a media-bookmark trigger: the bookmark's name (`p14:bmkTgt@bmkName`).
    trigger_bookmark: Option<&'a str>,
    /// Click group the effect sits in: a new one starts at every time node whose start is `indefinite`.
    group: usize,
    /// Sum of the start delays of the time nodes between the click group and the effect, in ms.
    offset: u32,
    /// Whether any ancestor time node defers start until an event (`onClick`, `onEnd`, targeted `onBegin`) or nonzero delay.
    deferred: bool,
}

/// Where `collect` is in the time tree: the click group and the delay accumulated inside it.
#[derive(Clone, Copy, Default)]
struct At<'a> {
    trigger: Option<u32>,
    trigger_event: TriggerEvent,
    trigger_bookmark: Option<&'a str>,
    main_seq_id: Option<u32>,
    group: usize,
    offset: u32,
    deferred: bool,
}

/// Returns whether `st` (`p:stCondLst`) is PowerPoint's automatic main-sequence step wrapper:
/// `<p:cond delay="indefinite"/>` paired only with `<p:cond evt="onBegin" delay="0"><p:tn val="{main_seq_id}"/></p:cond>`
/// referencing the immediate enclosing `mainSeq` `<p:cTn>`.
fn is_main_seq_auto(st: &El, main_seq_id: Option<u32>) -> bool {
    let Some(ms_id) = main_seq_id else {
        return false;
    };
    let is_indefinite = |d: &El| {
        d.attr("evt").is_none()
            && d.attr("delay").map(str::trim) == Some("indefinite")
            && d.child("tgtEl").is_none()
            && d.child("tn").is_none()
            && d.child("rtn").is_none()
    };
    let is_main_seq_on_begin = |d: &El| {
        d.attr("evt") == Some("onBegin")
            && d.attr("delay").map(str::trim) == Some("0")
            && d.child("tgtEl").is_none()
            && d.child("rtn").is_none()
            && d.child("tn").and_then(|tn| tn.u32("val")) == Some(ms_id)
    };
    st.children_named("cond").any(is_indefinite)
        && st.children_named("cond").any(is_main_seq_on_begin)
        && st.children_named("cond").all(|d| is_indefinite(d) || is_main_seq_on_begin(d))
}

fn collect<'a>(e: &'a El, at: At<'a>, groups: &mut usize, out: &mut Vec<Found<'a>>, depth: usize) {
    if depth > 64 || out.len() > 10_000 {
        return;
    }
    for c in e.elements() {
        if c.is("cTn") && c.has_attr("presetClass") {
            let deferred = at.deferred || c.child("stCondLst").is_some_and(defers_start);
            out.push(Found {
                ctn: c,
                trigger: at.trigger,
                trigger_event: at.trigger_event,
                trigger_bookmark: at.trigger_bookmark,
                group: at.group,
                offset: at.offset,
                deferred,
            });
            continue;
        }
        let mut at = at;
        if c.is("seq")
            && let Some(ctn) = c.child("cTn")
            && ctn.attr("nodeType") == Some("interactiveSeq")
        {
            // The sequence starts on an event of the shape named by the first condition with a
            // shape target; an unknown or missing event is a click.
            let cond = ctn.child("stCondLst").and_then(|st| st.children_named("cond").find(|d| d.path(&["tgtEl", "spTgt"]).is_some()));
            at.trigger = cond.and_then(|d| d.path(&["tgtEl", "spTgt"])).and_then(|s| s.u32("spid"));
            at.trigger_event = cond.and_then(|d| d.attr("evt")).and_then(TriggerEvent::from_evt).unwrap_or_default();
            at.trigger_bookmark = None;
            // Without a shape target, a clip's bookmark ([MS-PPTX] `p14:bmkTgt`) may start it.
            if cond.is_none()
                && let Some(bmk) = ctn.child("stCondLst").and_then(|st| st.children_named("cond").find_map(|d| d.path(&["tgtEl", "bmkTgt"])))
                && let (Some(spid), Some(name)) = (bmk.u32("spid"), bmk.attr("bmkName"))
            {
                at.trigger = Some(spid);
                at.trigger_event = TriggerEvent::MediaBookmark;
                at.trigger_bookmark = Some(name);
            }
            at.main_seq_id = None;
        }
        if c.is("cTn") {
            let is_main_seq = c.attr("nodeType") == Some("mainSeq");
            if let Some(st) = c.child("stCondLst") {
                if !(!is_main_seq && !at.deferred && is_main_seq_auto(st, at.main_seq_id)) && defers_start(st) {
                    at.deferred = true;
                }
                if let Some(cond) = st.child("cond") {
                    if cond.attr("delay").map(str::trim) == Some("indefinite") {
                        *groups += 1;
                        at.group = *groups;
                        at.offset = 0;
                    } else {
                        at.offset = at.offset.saturating_add(ms_attr(cond, "delay").unwrap_or(0));
                    }
                }
            }
            at.main_seq_id = if is_main_seq && !at.deferred { c.u32("id") } else { None };
        }
        collect(c, at, groups, out, depth + 1);
    }
}

/// How long an effect holds back an After Previous one, as the show timeline counts it.
fn span_ms(a: &Animation) -> u32 {
    let iterations = if a.repeat == u32::MAX || a.repeat <= 1 { 1 } else { a.repeat.min(1_000) };
    a.duration_ms.saturating_mul(if a.auto_reverse { 2 } else { 1 }).saturating_mul(iterations)
}

/// Start times (ms after the click) that the flat effect list plays at, effect after effect.
fn flat_starts(anims: &[&Animation]) -> Vec<u32> {
    let (mut begin, mut end) = (0u32, 0u32);
    anims
        .iter()
        .map(|a| {
            if a.start == AnimStart::AfterPrevious {
                begin = end;
            }
            let start = begin.saturating_add(a.delay_ms);
            end = end.max(start.saturating_add(span_ms(a)));
            start
        })
        .collect()
}

/// PowerPoint places each effect at the delays of all its enclosing time nodes, so a file may list
/// effects out of time order (a countdown written first, then effects at 5 s placed only by their
/// parent's delay). The flat list only knows "after/with previous" plus the effect's own delay, so
/// a click group listed out of time order, whose flat reading disagrees with the file, is sorted by
/// start time and its starts and delays rewritten to land every effect where PowerPoint plays it.
/// Every other group is left untouched.
fn place_by_parent_delays(out: &mut [(Animation, u32, String, bool, usize, u32)], at: &[(Option<u32>, usize, u32)]) {
    let mut groups: Vec<Vec<usize>> = vec![];
    let mut slot: std::collections::HashMap<(Option<u32>, usize), usize> = std::collections::HashMap::new();
    for (i, &(t, g, _)) in at.iter().enumerate() {
        let n = *slot.entry((t, g)).or_insert_with(|| {
            groups.push(vec![]);
            groups.len() - 1
        });
        groups[n].push(i);
    }
    for idx in groups {
        // More than one click in a group means the tree isn't one click per group: leave it.
        if idx.iter().skip(1).any(|&i| out[i].0.start == AnimStart::OnClick) {
            continue;
        }
        let abs: Vec<u32> = idx.iter().map(|&i| at[i].2.saturating_add(out[i].0.delay_ms)).collect();
        // Only a file that lists effects out of time order needs this: files PowerPoint or DeckCraft
        // save are in order, and their reading stays exactly as before.
        if abs.is_sorted() {
            continue;
        }
        let flat = flat_starts(&idx.iter().map(|&i| &out[i].0).collect::<Vec<_>>());
        if flat == abs {
            continue;
        }
        // The group's click stays on whichever effect now plays first.
        let had_click = out[idx[0]].0.start == AnimStart::OnClick;
        let mut order: Vec<usize> = (0..idx.len()).collect();
        order.sort_by_key(|&k| abs[k]);
        let mut sorted: Vec<(Animation, u32, String, bool, usize, u32)> = order.iter().map(|&k| out[idx[k]].clone()).collect();
        let (mut begin, mut end) = (0u32, 0u32);
        for (n, (&k, item)) in order.iter().zip(sorted.iter_mut()).enumerate() {
            let a = &mut item.0;
            let t = abs[k];
            if n == 0 && had_click {
                a.start = AnimStart::OnClick;
                a.delay_ms = t;
            } else if a.start == AnimStart::AfterPrevious && t >= end {
                begin = end;
                a.delay_ms = t - end;
            } else {
                a.start = AnimStart::WithPrevious;
                a.delay_ms = t.saturating_sub(begin);
            }
            item.5 = 0;
            end = end.max(t.saturating_add(span_ms(a)));
        }
        for (&i, item) in idx.iter().zip(sorted) {
            out[i] = item;
        }
    }
}

fn max_dur(e: &El, depth: usize) -> Option<u32> {
    if depth > 64 {
        return None;
    }
    let mut best: Option<u32> = None;
    for c in e.elements() {
        if c.is("cTn")
            && let Some(d) = ms_attr(c, "dur")
            && d > 1
        {
            best = Some(best.map_or(d, |b: u32| b.max(d)));
        }
        if let Some(d) = max_dur(c, depth + 1) {
            best = Some(best.map_or(d, |b| b.max(d)));
        }
    }
    best
}

/// Does every behaviour time node (`p:cBhvr/p:cTn`) under the effect node `c` carry `autoRev`?
fn behaviour_auto_reverses(c: &El) -> bool {
    let mut behaviours = vec![];
    c.find_all("cBhvr", &mut behaviours);
    !behaviours.is_empty() && behaviours.iter().all(|b| b.child("cTn").and_then(|t| t.bool("autoRev")).unwrap_or(false))
}

/// Volume, mute, Loop until Stopped, Hide While Not Playing and Play Full Screen live in the timing tree
/// (`p:video`/`p:audio` > `p:cMediaNode`), not on the picture: copy them onto the target's `MediaClip`.
/// Returns whether `st` (`p:stCondLst`) defers playback instead of starting immediately on slide entry.
fn defers_start(st: &El) -> bool {
    let is_auto_begin = |c: &El| {
        c.attr("evt") == Some("onBegin")
            && c.attr("delay").map(str::trim) == Some("0")
            && c.child("tgtEl").is_none()
            && c.child("tn").is_none()
            && c.child("rtn").is_none()
    };
    let has_on_begin = st.children_named("cond").any(is_auto_begin);
    st.children_named("cond")
        .any(|c| (c.attr("evt").is_some() && !is_auto_begin(c)) || (!has_on_begin && c.attr("delay").map(str::trim) != Some("0")))
}

/// Applies `p:video`/`p:audio` timing node settings and main-sequence autoplay triggers to media shapes.
pub fn media_settings(timing: &El, ctx: &IdCtx, shapes: &mut [Shape]) {
    fn collect_media<'a>(e: &'a El, deferred: bool, out: &mut Vec<(&'a El, bool)>, depth: usize) {
        if depth > 64 || out.len() >= 10_000 {
            return;
        }
        let mut deferred = deferred;
        if e.is("cTn")
            && let Some(st) = e.child("stCondLst")
            && defers_start(st)
        {
            deferred = true;
        }
        if e.is("video") || e.is("audio") {
            out.push((e, deferred));
            return;
        }
        for c in e.elements() {
            collect_media(c, deferred, out, depth + 1);
        }
    }
    let mut nodes = vec![];
    collect_media(timing, false, &mut nodes, 0);
    for (node, deferred) in nodes {
        let Some(cm) = node.child("cMediaNode") else { continue };
        let Some(id) = cm.path(&["tgtEl", "spTgt"]).and_then(|t| t.u32("spid")).and_then(|f| ctx.lookup(f)) else { continue };
        let Some(ShapeKind::Media(clip)) = find_shape_mut(shapes, id).map(|s| &mut s.kind) else { continue };
        if let Some(v) = cm.attr("vol").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()) {
            clip.volume = (v / 100_000.0).clamp(0.0, 1.0);
        }
        if cm.bool("mute") == Some(true) {
            clip.volume = 0.0;
        }
        if cm.bool("showWhenStopped") == Some(false) {
            clip.hide_while_not_playing = true;
        }
        if cm.child("cTn").and_then(|c| c.attr("repeatCount")) == Some("indefinite") {
            clip.loop_play = true;
        }
        if cm.child("cTn").and_then(|c| c.attr("fill")) == Some("remove") {
            clip.rewind = true;
        }
        if cm.u32("numSld").is_some_and(|n| n > 1) {
            clip.play_across_slides = true;
        }
        if !deferred && cm.path(&["cTn", "stCondLst", "cond"]).is_some_and(|c| c.attr("evt").is_none() && c.attr("delay").map(str::trim) == Some("0"))
        {
            clip.autoplay = true;
        }
        if node.bool("fullScrn") == Some(true) {
            clip.full_screen = true;
        }
        if cm
            .path(&["cTn", "endCondLst"])
            .is_some_and(|l| l.elements().any(|c| c.is("cond") && c.attr("evt") == Some("onNext") && c.path(&["tgtEl", "sldTgt"]).is_some()))
        {
            clip.end_on_slide_change = true;
        }
    }
    let root_deferred = timing.path(&["tnLst", "par", "cTn", "stCondLst"]).is_some_and(defers_start);
    if !root_deferred && let Some(tn) = timing.child("tnLst") {
        let mut found = vec![];
        collect(tn, At::default(), &mut 0, &mut found, 0);
        for f in found.into_iter().filter(|f| f.trigger.is_none()) {
            let c = f.ctn;
            if c.attr("nodeType") == Some("clickEffect") || f.deferred {
                break;
            }
            let class = AnimClass::from_xml(c.attr("presetClass").unwrap_or("entr"));
            let preset = c.u32("presetID").unwrap_or(0);
            let effect = maps::effect_for_preset(class, preset).unwrap_or_else(|| maps::fallback_effect(class));
            let delay = c.path(&["stCondLst", "cond"]).and_then(|d| ms_attr(d, "delay")).unwrap_or(0);
            if class == AnimClass::Media
                && effect == "play"
                && f.offset == 0
                && delay == 0
                && let Some(id) = c.find("spTgt").and_then(|t| t.u32("spid")).and_then(|s| ctx.lookup(s))
                && let Some(ShapeKind::Media(clip)) = find_shape_mut(shapes, id).map(|s| &mut s.kind)
            {
                clip.autoplay = true;
            }
        }
    }
}

/// Flatten the timing tree into the Animation Pane list.
pub fn animations(imp: &mut Imp, part: &Part, ctx: &IdCtx, timing: &El, shapes: &[Shape]) -> Vec<Animation> {
    let Some(tn) = timing.child("tnLst") else { return vec![] };
    let mut found = vec![];
    collect(tn, At::default(), &mut 0, &mut found, 0);
    // Keep each build independently by shape and file group, even without paragraph targets.
    let paragraph_builds: Vec<(u32, ParagraphBuild)> = timing
        .child("bldLst")
        .map(|b| {
            b.children_named("bldP")
                .filter_map(|p| {
                    Some((
                        p.u32("spid")?,
                        ParagraphBuild {
                            group: p.attr("grpId").unwrap_or("0").to_string(),
                            build: p.attr("build").map(String::from),
                            anim_bg: p.bool("animBg"),
                            build_level: p.u32("bldLvl"),
                            reverse: p.bool("rev"),
                            ui_expand: p.bool("uiExpand"),
                            auto_update_anim_bg: p.bool("autoUpdateAnimBg"),
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let graphic: Vec<(u32, GraphicBuild)> =
        timing.child("bldLst").map(|b| b.children_named("bldGraphic").filter_map(graphic_build).collect()).unwrap_or_default();
    // Paragraph builds (`bldP`) by (spid, grpId) -> whether `build="p"`.
    let bld_p: std::collections::HashMap<(u32, String), bool> = timing
        .child("bldLst")
        .map(|b| {
            b.children_named("bldP")
                .filter_map(|p| Some(((p.u32("spid")?, p.attr("grpId").unwrap_or("0").to_string()), p.attr("build") == Some("p"))))
                .fold(std::collections::HashMap::new(), |mut m, (k, v)| {
                    m.entry(k).and_modify(|e| *e |= v).or_insert(v);
                    m
                })
        })
        .unwrap_or_default();
    let mut out: Vec<(Animation, u32, String, bool, usize, u32)> = vec![];
    let mut at: Vec<(Option<u32>, usize, u32)> = vec![];
    for f in found {
        let c = f.ctn;
        let class = AnimClass::from_xml(c.attr("presetClass").unwrap_or("entr"));
        let preset = c.u32("presetID").unwrap_or(0);
        let sub = c.u32("presetSubtype").unwrap_or(0);
        let Some(tgt) = c.find("spTgt") else { continue };
        let Some(file_id) = tgt.u32("spid") else { continue };
        let Some(shape) = ctx.lookup(file_id) else { continue };
        let paragraph = tgt.path(&["txEl", "pRg"]).and_then(|p| p.u32("st"));
        let chart_target = chart_target(tgt);
        let effect = maps::effect_for_preset(class, preset).unwrap_or_else(|| maps::fallback_effect(class));
        // PowerPoint writes Float Down as its own preset (47), not as Float with a direction.
        let (effect, option) = match (class, preset) {
            (AnimClass::Entrance, 47) => ("float", "d".to_string()),
            (AnimClass::Exit, 47) => ("floatOut", "d".to_string()),
            _ => (effect, maps::option_from_subtype(effect, sub)),
        };
        let start = match c.attr("nodeType") {
            Some("clickEffect") => AnimStart::OnClick,
            Some("afterEffect") => AnimStart::AfterPrevious,
            _ => AnimStart::WithPrevious,
        };
        let mut a = Animation {
            shape,
            class,
            effect: effect.to_string(),
            option,
            start,
            duration_ms: max_dur(c, 0).unwrap_or(0),
            delay_ms: c.path(&["stCondLst", "cond"]).and_then(|d| ms_attr(d, "delay")).unwrap_or(0),
            paragraph,
            chart_target,
            iterate: iteration(c),
            trigger: f.trigger.and_then(|t| ctx.lookup(t)),
            trigger_event: f.trigger_event,
            trigger_bookmark: f.trigger_bookmark.map(str::to_string),
            preset_id: Some(preset),
            preset_subtype: Some(sub),
            // PowerPoint's "Auto-reverse" is `autoRev` on the behaviour nodes (`p:cBhvr/p:cTn`); Color Pulse,
            // Pulse and Wave always write it there and play back and forth on their own, so it isn't read as
            // the option.
            auto_reverse: c.bool("autoRev").unwrap_or(false) || (!matches!(effect, "colorPulse" | "pulse" | "wave") && behaviour_auto_reverses(c)),
            // PowerPoint's "Rewind when done playing" is `fill="remove"` on the effect node.
            rewind: c.attr("fill") == Some("remove"),
            smooth_start: c.f64("accel").map(|v| v / 100_000.0).unwrap_or(0.0),
            smooth_end: c.f64("decel").map(|v| v / 100_000.0).unwrap_or(0.0),
            bounce_end: c.f64("bounceEnd").map(|v| (v / 100_000.0).clamp(0.0, 1.0)).unwrap_or(0.0),
            ..Default::default()
        };
        a.repeat = match c.attr("repeatCount") {
            Some("indefinite") => u32::MAX,
            Some(v) => v.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| (v / 1000.0).round().clamp(1.0, 10_000.0) as u32).unwrap_or(1),
            None => 1,
        };
        if let Some(m) = c.find("animMotion") {
            a.path = m.attr("path").map(String::from);
        }
        if let Some(r) = c.find("animRot") {
            a.amount = r.f64("by").map(|v| v / 60_000.0);
            if a.effect == "spin" && a.amount.is_some_and(|v| v < 0.0) {
                a.option = "counterClockwise".into();
            }
        } else if let Some(s) = c.find("animScale").and_then(|s| s.child("by")) {
            a.amount = s.f64("x").map(|v| v / 100_000.0);
        }
        // Change Font Size: the `p:anim` factor on `style.fontSize`; the option's own size stays unset.
        if a.effect == "changeFontSize" {
            let mut found = Vec::new();
            c.find_all("anim", &mut found);
            let to = found
                .into_iter()
                // Attribute names match case-insensitively, as in PowerPoint ([MS-OI29500] 2.1.1144).
                .filter(|x| x.find("attrName").is_some_and(|n| n.text().trim().eq_ignore_ascii_case("style.fontSize")))
                .find_map(|x| x.f64("to"))
                .filter(|v| v.is_finite() && *v > 0.0);
            if let Some(to) = to {
                let default = if a.option == "decrease" { 0.5 } else { 1.5 };
                a.amount = ((to - default).abs() > 1e-9).then_some(to);
            }
        }
        if let Some(clr) = c.find("animClr").and_then(|x| x.child("to")) {
            a.color = dml::color(clr);
        }
        let grp = c.attr("grpId").unwrap_or("0").to_string();
        a.paragraph_build = paragraph_builds.iter().find(|(s, b)| *s == file_id && b.group == grp).map(|(_, b)| b.clone());
        a.graphic_build = graphic.iter().find(|(s, g)| *s == file_id && g.group == grp).map(|(_, g)| g.clone());
        a.sound = sub_sound(imp, part, c);
        a.stop_sound = c.child("childTnLst").is_some_and(|l| l.elements().any(is_stop_audio));
        if let Some((xml, sound)) = kept_behaviours(imp, part, c, file_id) {
            a.sound = sound.or(a.sound);
            a.kept = Some(KeptBehaviours { xml, read: Box::new(a.behaviour_settings()), paragraphs: vec![] });
        }
        let build = paragraph.is_some() && bld_p.get(&(file_id, grp.clone())) != Some(&false);
        out.push((a, file_id, grp, build, f.group, f.offset));
        at.push((f.trigger, f.group, f.offset));
    }
    place_by_parent_delays(&mut out, &at);
    // A paragraph build's effects, one per paragraph, become one by-paragraph animation only when
    // the timeline plays that back exactly: PowerPoint lets each paragraph keep its own start and
    // effect, and other shapes' effects can sit between them (#844).
    let same_build = |x: &(Animation, u32, String, bool, usize, u32), y: &(Animation, u32, String, bool, usize, u32)| {
        x.3 && y.3
            && x.1 == y.1
            && x.2 == y.2
            && x.0.trigger == y.0.trigger
            && x.0.trigger_event == y.0.trigger_event
            && x.0.trigger_bookmark == y.0.trigger_bookmark
    };
    let mut anims = Vec::with_capacity(out.len());
    for run in out.chunk_by(same_build) {
        let effects: Vec<&Animation> = run.iter().map(|(a, ..)| a).collect();
        let offsets: Vec<u32> = run.iter().map(|r| r.5).collect();
        let build = run.first().is_some_and(|r| r.3);
        let explicit_bld = run.first().is_some_and(|r| bld_p.get(&(r.1, r.2.clone())) == Some(&true));
        let same_click_group = run.first().is_some_and(|first| first.0.start == AnimStart::OnClick || run.iter().all(|r| r.4 == first.4));
        let text = effects.first().and_then(|a| find_shape(shapes, a.shape)).and_then(|s| s.text.as_ref());
        let folded = match (effects.first(), text) {
            (Some(first), Some(text)) if build && (explicit_bld || same_click_group) && plays_as_build(&effects, &offsets, text, explicit_bld) => {
                let mut folded = Animation { text_build: TextBuild::ByParagraph, paragraph: None, kept: None, ..(*first).clone() };
                // Effects whose kept behaviours differ beyond their paragraph stay separate, so none is lost.
                build_kept(&effects, &folded).map(|kept| {
                    folded.kept = kept;
                    folded
                })
            }
            _ => None,
        };
        match folded {
            Some(f) => anims.push(f),
            None => anims.extend(effects.into_iter().cloned()),
        }
    }
    anims
}

/// The chart element a target names (`p:spTgt/p:graphicEl/a:chart`); `None` for a whole shape.
fn chart_target(tgt: &El) -> Option<ChartTarget> {
    let chart = tgt.path(&["graphicEl", "chart"])?;
    Some(ChartTarget {
        step: ChartBuildStep::from_xml(chart.attr("bldStep")?)?,
        series_index: chart.attr("seriesIdx").and_then(|s| s.trim().parse().ok()),
        category_index: chart.attr("categoryIdx").and_then(|s| s.trim().parse().ok()),
    })
}

/// A `p:bldGraphic` entry (ECMA-376 Part 1 §19.5.15) and its shape's file id; `None` when it holds
/// neither `p:bldAsOne` nor a `p:bldSub` with `a:bldChart`/`a:bldDgm`.
fn graphic_build(b: &El) -> Option<(u32, GraphicBuild)> {
    let spid = b.u32("spid")?;
    let kind = if b.child("bldAsOne").is_some() {
        GraphicBuildKind::AsOne
    } else {
        let sub = b.child("bldSub")?;
        if let Some(c) = sub.child("bldChart") {
            GraphicBuildKind::Chart { bld: c.attr("bld").unwrap_or("allAtOnce").to_string(), anim_bg: c.bool("animBg").unwrap_or(true) }
        } else {
            let d = sub.child("bldDgm")?;
            GraphicBuildKind::Diagram { bld: d.attr("bld").unwrap_or("whole").to_string(), rev: d.bool("rev").unwrap_or(false) }
        }
    };
    let group = b.attr("grpId").unwrap_or("0").to_string();
    Some((spid, GraphicBuild { group, kind, ui_expand: b.bool("uiExpand").unwrap_or(false) }))
}

/// The sound the effect node `c` plays (Effect Options > Sound): PowerPoint writes it in the
/// node's sub-time-node list (ECMA-376 Part 1 §19.5.83) as one `p:audio` (§19.5.2) whose
/// `p:cMediaNode` targets a `p:sndTgt` (§19.5.73). Anything else there is ignored.
fn sub_sound(imp: &mut Imp, part: &Part, c: &El) -> Option<deckcraft_model::MediaId> {
    let mut items = c.child("subTnLst")?.elements();
    let audio = items.next().filter(|e| e.local() == "audio")?;
    if items.next().is_some() {
        return None;
    }
    let snd = audio.path(&["cMediaNode", "tgtEl", "sndTgt"])?;
    let m = dml::media_ref(imp, part, snd)?;
    // The part is named `mediaN`; the sound's own name (as the dialog shows it) is `name`.
    if let Some(name) = snd.attr("name").map(crate::opc::file_of).filter(|n| !n.trim().is_empty())
        && let Some(item) = imp.media.iter_mut().find(|i| i.id == m && i.link.is_none())
    {
        item.name = name.to_string();
    }
    Some(m)
}

/// Is `e` the command behaviour that fires the slide's stop-audio event (Stop Previous Sound):
/// `p:cmd type="evt" cmd="onstopaudio"` on `p:sldTgt` (ECMA-376 Part 1 §19.5.17; [MS-PPT] names the
/// event "onstopaudio")?
fn is_stop_audio(e: &El) -> bool {
    e.local() == "cmd"
        && e.attr("type") == Some("evt")
        && e.attr("cmd").is_some_and(|v| v.eq_ignore_ascii_case("onstopaudio"))
        && e.path(&["cBhvr", "tgtEl", "sldTgt"]).is_some()
}

/// The behaviour list of the effect node `c` as kept XML, when the writer can put it back as it
/// is: every target is the effect's shape (`file_id`), every time node reference (`p:tn`) points
/// inside the list, and the only relationship is one sound (`p:audio`'s `p:sndTgt`), returned too.
fn kept_behaviours(imp: &mut Imp, part: &Part, c: &El, file_id: u32) -> Option<(String, Option<deckcraft_model::MediaId>)> {
    let full = c.child("childTnLst")?;
    // Stop Previous Sound is carried by `Animation::stop_sound` and written again from it.
    let mut lst = full.clone();
    lst.children.retain(|n| !matches!(n, crate::xml::Node::El(e) if is_stop_audio(e)));
    lst.elements().next()?;
    let lst = &lst;
    let mut tgts = vec![];
    lst.find_all("spTgt", &mut tgts);
    if tgts.iter().any(|t| t.u32("spid") != Some(file_id)) {
        return None;
    }
    let mut ctns = vec![];
    lst.find_all("cTn", &mut ctns);
    let ids: Vec<&str> = ctns.iter().filter_map(|t| t.attr("id")).collect();
    if ids.len() != ctns.len() {
        return None;
    }
    let mut tns = vec![];
    lst.find_all("tn", &mut tns);
    if tns.iter().any(|t| t.attr("val").is_none_or(|v| !ids.contains(&v))) {
        return None;
    }
    let mut snds = vec![];
    lst.find_all("sndTgt", &mut snds);
    let sound = match snds.as_slice() {
        [] => None,
        [snd] => Some(dml::media_ref(imp, part, snd)?),
        _ => return None,
    };
    let refs = crate::read::rel_refs(lst);
    let sound_refs = snds.first().map(|s| crate::read::rel_refs(s)).unwrap_or_default();
    if refs != sound_refs {
        return None;
    }
    Some((part.keep(lst), sound))
}

/// The kept behaviours of `folded`, the by-paragraph build of `effects`: `Some(None)` when none of
/// them kept any, the first one's (applied to every paragraph by the writer) when they're all the
/// same apart from their paragraph range and time node ids, and `None` otherwise.
fn build_kept(effects: &[&Animation], folded: &Animation) -> Option<Option<KeptBehaviours>> {
    if effects.iter().all(|a| a.kept.is_none()) {
        return Some(None);
    }
    let mut template = None;
    let mut paragraphs = Vec::with_capacity(effects.len());
    for a in effects {
        let p = a.paragraph?;
        let t = paragraph_template(a.unedited_behaviours()?, p)?;
        match &template {
            None => template = Some(t),
            Some(first) if *first == t => {}
            Some(_) => return None,
        }
        paragraphs.push(p);
    }
    let xml = effects.first()?.kept.as_ref()?.xml.clone();
    Some(Some(KeptBehaviours { xml, read: Box::new(folded.behaviour_settings()), paragraphs }))
}

/// The behaviour list `xml` of paragraph `para`'s effect with the paragraph and the time node ids
/// taken out: `None` when it targets a paragraph range other than `para` alone (ECMA-376 Part 1
/// §19.5.63 `p:pRg`) or doesn't parse.
fn paragraph_template(xml: &str, para: u32) -> Option<String> {
    fn walk(e: &mut El, ids: &[String], next: &mut usize, para: &str, depth: usize) -> Option<()> {
        if depth > crate::xml::MAX_DEPTH {
            return None;
        }
        match e.local() {
            "cTn" => {
                e.set_attr("id", &next.to_string());
                *next += 1;
            }
            "tn" => {
                let i = e.attr("val").and_then(|v| ids.iter().position(|o| o == v))?;
                e.set_attr("val", &i.to_string());
            }
            "pRg" => {
                if e.attr("st") != Some(para) || e.attr("end") != Some(para) {
                    return None;
                }
                e.set_attr("st", "");
                e.set_attr("end", "");
            }
            _ => {}
        }
        for c in e.elements_mut() {
            walk(c, ids, next, para, depth + 1)?;
        }
        Some(())
    }
    let mut root = crate::xml::parse(xml.as_bytes()).ok()?.root;
    let mut ctns = vec![];
    root.find_all("cTn", &mut ctns);
    let ids: Vec<String> = ctns.iter().map(|t| t.attr("id").unwrap_or_default().to_string()).collect();
    walk(&mut root, &ids, &mut 0, &para.to_string(), 0)?;
    Some(root.to_xml())
}

/// Are `effects` (paragraph effects of one shape, in file order) what a by-paragraph build of the
/// first one plays: one effect per paragraph the build animates, in paragraph order, later top
/// paragraphs on click (after previous when the build doesn't start on click), deeper ones with
/// their parent, all with the same settings?
fn plays_as_build(effects: &[&Animation], offsets: &[u32], text: &TextBody, explicit_bld: bool) -> bool {
    let roles = paragraph_build_roles(text);
    let expected = roles.iter().enumerate().filter(|(i, r)| match r {
        BuildRole::Top => true,
        BuildRole::Member(_) => text.paragraphs.get(*i).is_some_and(build_filled),
        BuildRole::Unowned => false,
    });
    let Some(first) = effects.first() else { return false };
    let off0 = offsets.first().copied().unwrap_or(0);
    let flat = flat_starts(effects);
    let parent_starts_match = offsets
        .iter()
        .zip(effects.iter())
        .zip(flat.iter())
        .all(|((&off, a), &ft)| off == off0 || off.saturating_add(a.delay_ms) == off0.saturating_add(ft));
    if !explicit_bld && (!parent_starts_match || (first.start != AnimStart::OnClick && (span_ms(first) != 500 || first.delay_ms != 0 || off0 != 0))) {
        return false;
    }
    let settings = |a: &Animation| Animation { start: AnimStart::OnClick, paragraph: None, kept: None, iterate: None, ..a.clone() };
    let base = settings(first);
    let mut matched = 0;
    for (k, (i, role)) in expected.enumerate() {
        let Some(a) = effects.get(k) else { return false };
        let start_ok = match role {
            BuildRole::Top if k == 0 => true,
            BuildRole::Top if first.start == AnimStart::OnClick => a.start == AnimStart::OnClick,
            BuildRole::Top => a.start == AnimStart::AfterPrevious,
            _ => a.start == AnimStart::WithPrevious,
        };
        if a.paragraph != u32::try_from(i).ok() || !start_ok || settings(a) != base {
            return false;
        }
        matched = k + 1;
    }
    matched == effects.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraph_templates_ignore_only_the_paragraph_and_ids() {
        let list = |id: u32, st: u32, end: u32, attr: &str| {
            format!(
                r#"<p:childTnLst xmlns:p="p"><p:set><p:cBhvr><p:cTn id="{id}"/><p:tgtEl><p:spTgt spid="4"><p:txEl><p:pRg st="{st}" end="{end}"/></p:txEl></p:spTgt></p:tgtEl><p:attrNameLst><p:attrName>{attr}</p:attrName></p:attrNameLst></p:cBhvr></p:set></p:childTnLst>"#
            )
        };
        let t = |x: String, p| paragraph_template(&x, p);
        assert!(t(list(7, 0, 0, "ppt_x"), 0).is_some());
        assert_eq!(t(list(7, 0, 0, "ppt_x"), 0), t(list(12, 1, 1, "ppt_x"), 1));
        assert_ne!(t(list(7, 0, 0, "ppt_x"), 0), t(list(12, 1, 1, "ppt_y"), 1));
        assert_eq!(t(list(7, 0, 1, "ppt_x"), 0), None, "a range of paragraphs isn't one paragraph's");
    }

    fn read(xml: &str) -> Option<(u32, GraphicBuild)> {
        let d = crate::xml::parse(xml.as_bytes()).expect("xml");
        graphic_build(&d.root)
    }

    #[test]
    fn iteration_values_are_bounded() {
        for (tag, val, expected) in [
            ("tmPct", "10000", IterateDelay::Percent(10.0)),
            ("tmPct", "-1", IterateDelay::Percent(0.0)),
            ("tmPct", "NaN", IterateDelay::Percent(0.0)),
            ("tmPct", "inf", IterateDelay::Percent(10_000.0)),
            ("tmPct", "999999999", IterateDelay::Percent(10_000.0)),
            ("tmAbs", "999999999", IterateDelay::Ms(86_400_000)),
            ("tmAbs", "-inf", IterateDelay::Ms(0)),
        ] {
            let xml = format!(
                r#"<p:cTn xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:iterate type="unknown"><p:{tag} val="{val}"/></p:iterate></p:cTn>"#
            );
            let d = crate::xml::parse(xml.as_bytes()).unwrap();
            assert_eq!(iteration(&d.root), Some(Iterate { unit: IterateUnit::Element, backwards: false, delay: expected }));
        }
        let old: Animation = serde_json::from_str("{}").unwrap();
        assert_eq!(old.iterate, None);
    }

    #[test]
    fn diagram_build_read() {
        let xml = r#"<p:bldGraphic xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" spid="4" grpId="2" uiExpand="1"><p:bldSub><a:bldDgm bld="lvlOne" rev="1"/></p:bldSub></p:bldGraphic>"#;
        let (spid, g) = read(xml).expect("build");
        assert_eq!(spid, 4);
        assert_eq!(g.group, "2");
        assert!(g.ui_expand);
        assert_eq!(g.kind, GraphicBuildKind::Diagram { bld: "lvlOne".into(), rev: true });
    }

    #[test]
    fn unknown_sub_build_skipped() {
        let xml =
            r#"<p:bldGraphic xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" spid="4" grpId="0"><p:bldSub/></p:bldGraphic>"#;
        assert!(read(xml).is_none());
    }
}
