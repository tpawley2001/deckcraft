//! Transitions and the animation timing tree.

use deckcraft_model::anim::{
    AnimClass, AnimStart, Animation, BuildRole, ChartTarget, GraphicBuild, GraphicBuildKind, IterateDelay, IterateUnit, ParagraphBuild, TextBuild,
    Transition, TriggerEvent, build_filled, paragraph_build_roles,
};
use deckcraft_model::style::{ColorBase, ColorRef};
use deckcraft_model::{SchemeSlot, Shape, ShapeId, ShapeKind};

use super::shapes::IdMap;
use super::{Exp, Out};
use crate::opc::{NS_A, NS_MC, NS_P, NS_P14, NS_P15, NS_P159, NS_R};
use crate::xml::{A, El, W};

/// Additional namespaces used by a kept layout/master timeline. Standard prefixes are already bound.
pub fn kept_namespaces(raw: Option<&str>) -> Vec<(String, String)> {
    let mut attrs = vec![];
    if let Some(raw) = raw
        && let Ok(doc) = crate::xml::parse(raw.as_bytes())
    {
        for (key, value) in doc.ns_decls() {
            if !matches!(key.as_str(), "xmlns:p" | "xmlns:a" | "xmlns:r" | "xmlns") {
                attrs.push((key, crate::xml::transitional_ns(&value).to_string()));
            }
        }
    }
    attrs
}

/// A deleted shape invalidates the entire opaque timeline, including paragraph/graphic builds.
pub fn kept_timing(w: &mut W, raw: Option<&str>, ids: &IdMap) {
    let Some(raw) = raw else { return };
    let Ok(doc) = crate::xml::parse(raw.as_bytes()) else { return };
    if !doc.root.is("timing") {
        return;
    }
    let present: std::collections::HashSet<u32> = ids.map.values().copied().collect();
    let mut targets = vec![];
    for name in ["spTgt", "bldP", "bldGraphic"] {
        doc.root.find_all(name, &mut targets);
    }
    if targets.iter().any(|t| t.attr("spid").and_then(|id| id.trim().parse::<u32>().ok()).is_none_or(|id| !present.contains(&id))) {
        return;
    }
    w.raw(raw);
}

pub fn transition(w: &mut W, x: &mut Exp, o: &mut Out, t: &Transition) {
    let adv_click = (!t.advance_on_click).then_some("0");
    let adv_tm = t.advance_after_ms.map(|v| v.min(86_400_000));
    let spd = match t.duration_ms {
        0..=600 => "fast",
        601..=900 => "med",
        _ => "slow",
    };
    let sound = t.sound.and_then(|m| x.media_rel(o, m, "audio").map(|r| (r, x.media(m).map(|i| i.name.clone()).unwrap_or_default())));
    let snd = |w: &mut W| {
        if let Some((r, name)) = &sound {
            w.open0("p:sndAc");
            w.open("p:stSnd", A::new().t("loop", t.sound_loop));
            let name = if name.is_empty() { "sound.wav" } else { name.as_str() };
            w.empty("p:snd", A::new().a("r:embed", r).a("name", name));
            w.close("p:stSnd");
            w.close("p:sndAc");
        } else if t.stop_sound {
            w.open0("p:sndAc");
            w.empty0("p:endSnd");
            w.close("p:sndAc");
        }
    };
    let mut effect = W::frag();
    let ns = if t.kind == "none" { Some("p") } else { super::super::maps::transition_to_xml(&mut effect, &t.kind, &t.option) };
    let ns = match ns {
        Some(ns) => ns,
        None => {
            // Unknown kind: write the kept element if there is one, else a fade.
            if let Some(raw) = &t.raw
                && let Ok(d) = crate::xml::parse(raw.as_bytes())
                && let Some(e) = d.root.elements().find(|e| !matches!(e.local(), "sndAc" | "extLst"))
                && !crate::read::has_rel_refs(e)
            {
                let prefix = e.prefix().to_string();
                let mut ns_decl = d.ns_decls();
                ns_decl.retain(|(k, _)| k == &format!("xmlns:{prefix}"));
                let mut e2 = e.clone();
                for (k, v) in ns_decl {
                    e2.attrs.push((k, v));
                }
                effect.raw(&e2.to_xml());
                match prefix.as_str() {
                    "p14" => "p14",
                    "p15" => "p15",
                    "p159" => "p159",
                    "p" => "p",
                    _ => {
                        effect = W::frag();
                        effect.empty0("p:fade");
                        "p"
                    }
                }
            } else {
                effect.empty0("p:fade");
                "p"
            }
        }
    };
    let is_none = t.kind == "none";
    let dur = t.duration_ms.min(60_000);
    w.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
    let mut ch = A::new().a("xmlns:p14", NS_P14);
    let req = match ns {
        "p15" => {
            ch = ch.a("xmlns:p15", NS_P15);
            "p15"
        }
        "p159" => {
            ch = ch.a("xmlns:p159", NS_P159);
            "p159"
        }
        _ => "p14",
    };
    w.open("mc:Choice", ch.a("Requires", req));
    w.open("p:transition", A::new().a("spd", spd).o("p14:dur", (!is_none).then_some(dur)).o("advClick", adv_click).o("advTm", adv_tm));
    if !is_none {
        w.raw(&effect.s);
    }
    snd(w);
    w.close("p:transition");
    w.close("mc:Choice");
    w.open0("mc:Fallback");
    w.open("p:transition", A::new().a("spd", spd).o("advClick", adv_click).o("advTm", adv_tm));
    if !is_none {
        if ns == "p" {
            w.raw(&effect.s);
        } else {
            w.empty0("p:fade");
        }
    }
    snd(w);
    w.close("p:transition");
    w.close("mc:Fallback");
    w.close("mc:AlternateContent");
}

/// One effect to write (an animation, or one paragraph of a by-paragraph build).
struct Eff<'a> {
    a: &'a Animation,
    spid: u32,
    start: AnimStart,
    paragraph: Option<u32>,
    grp: u32,
    /// A by-paragraph build's kept behaviours still match its paragraphs.
    build_kept: bool,
    /// The chart element the effect animates, for an effect of a chart build.
    chart: Option<ChartTarget>,
}

struct Ids(u32);

impl Ids {
    fn next(&mut self) -> u32 {
        self.0 = self.0.saturating_add(1);
        self.0
    }
}

fn tgt(w: &mut W, spid: u32, para: Option<u32>, chart: Option<ChartTarget>) {
    w.open0("p:tgtEl");
    match (chart, para) {
        (Some(c), _) => {
            w.open("p:spTgt", A::new().a("spid", spid));
            w.open0("p:graphicEl");
            w.empty("a:chart", A::new().o("seriesIdx", c.series_index).o("categoryIdx", c.category_index).a("bldStep", c.step.xml()));
            w.close("p:graphicEl");
            w.close("p:spTgt");
        }
        (None, Some(p)) => {
            w.open("p:spTgt", A::new().a("spid", spid));
            w.open0("p:txEl");
            w.empty("p:pRg", A::new().a("st", p).a("end", p));
            w.close("p:txEl");
            w.close("p:spTgt");
        }
        (None, None) => w.empty("p:spTgt", A::new().a("spid", spid)),
    }
    w.close("p:tgtEl");
}

fn cbhvr(w: &mut W, ids: &mut Ids, e: &Eff, dur: u32, delay: Option<u32>, attrs: &[&str], additive: Option<&str>) {
    cbhvr_eased(w, ids, e, Timed { dur, delay, accel: None, decel: None }, attrs, additive);
}

/// A behaviour's own timing: duration and delay in ms, accel / decel in 1/1000 % (`p:cTn`).
#[derive(Clone, Copy)]
struct Timed {
    dur: u32,
    delay: Option<u32>,
    accel: Option<u32>,
    decel: Option<u32>,
}

fn cbhvr_eased(w: &mut W, ids: &mut Ids, e: &Eff, t: Timed, attrs: &[&str], additive: Option<&str>) {
    let Timed { dur, delay, accel, decel } = t;
    w.open("p:cBhvr", A::new().o("additive", additive));
    let a = A::new().a("id", ids.next()).a("dur", dur.max(1)).o("accel", accel).o("decel", decel).a("fill", "hold");
    match delay {
        Some(d) => {
            w.open("p:cTn", a);
            w.open0("p:stCondLst");
            w.empty("p:cond", A::new().a("delay", d));
            w.close("p:stCondLst");
            w.close("p:cTn");
        }
        None => w.empty("p:cTn", a),
    }
    tgt(w, e.spid, e.paragraph, e.chart);
    if !attrs.is_empty() {
        w.open0("p:attrNameLst");
        for n in attrs {
            w.elt("p:attrName", n);
        }
        w.close("p:attrNameLst");
    }
    w.close("p:cBhvr");
}

fn set_vis(w: &mut W, ids: &mut Ids, e: &Eff, delay: u32, visible: bool) {
    w.open0("p:set");
    cbhvr(w, ids, e, 1, Some(delay), &["style.visibility"], None);
    w.open0("p:to");
    w.val("p:strVal", if visible { "visible" } else { "hidden" });
    w.close("p:to");
    w.close("p:set");
}

fn anim_effect(w: &mut W, ids: &mut Ids, e: &Eff, dur: u32, filter: &str, out: bool) {
    w.open("p:animEffect", A::new().a("transition", if out { "out" } else { "in" }).a("filter", filter));
    cbhvr(w, ids, e, dur, None, &[], None);
    w.close("p:animEffect");
}

fn anim_prop(w: &mut W, ids: &mut Ids, e: &Eff, dur: u32, attr: &str, from: &str, to: &str) {
    w.open("p:anim", A::new().a("calcmode", "lin").a("valueType", "num"));
    cbhvr(w, ids, e, dur, None, &[attr], Some("base"));
    w.open0("p:tavLst");
    for (tm, v) in [(0, from), (100_000, to)] {
        w.open("p:tav", A::new().a("tm", tm));
        w.open0("p:val");
        w.val("p:strVal", v);
        w.close("p:val");
        w.close("p:tav");
    }
    w.close("p:tavLst");
    w.close("p:anim");
}

/// A keyframe value: a literal number (`p:fltVal`) or an expression (`p:strVal`).
#[derive(Clone, Copy)]
enum V<'a> {
    F(f64),
    S(&'a str),
}

/// A two-keyframe `p:anim` whose values may be literal numbers, with an optional `fmla` on the first
/// keyframe (ECMA-376 Part 1 §19.5.79).
fn anim_vals(w: &mut W, ids: &mut Ids, e: &Eff, dur: u32, attr: &str, (from, to): (V, V), fmla: Option<&str>) {
    w.open("p:anim", A::new().a("calcmode", "lin").a("valueType", "num"));
    cbhvr(w, ids, e, dur, None, &[attr], Some("base"));
    w.open0("p:tavLst");
    for (tm, v, f) in [(0, from, fmla), (100_000, to, None)] {
        w.open("p:tav", A::new().a("tm", tm).o("fmla", f));
        w.open0("p:val");
        match v {
            V::F(n) => w.val("p:fltVal", n),
            V::S(s) => w.val("p:strVal", s),
        }
        w.close("p:val");
        w.close("p:tav");
    }
    w.close("p:tavLst");
    w.close("p:anim");
}

/// A two-keyframe `p:anim` with its own timing (Boomerang's eased halves).
fn anim_timed(w: &mut W, ids: &mut Ids, e: &Eff, t: Timed, attr: &str, (from, to): (V, V)) {
    w.open("p:anim", A::new().a("calcmode", "lin").a("valueType", "num"));
    cbhvr_eased(w, ids, e, t, &[attr], Some("base"));
    w.open0("p:tavLst");
    for (tm, v) in [(0, from), (100_000, to)] {
        w.open("p:tav", A::new().a("tm", tm));
        w.open0("p:val");
        match v {
            V::F(n) => w.val("p:fltVal", n),
            V::S(s) => w.val("p:strVal", s),
        }
        w.close("p:val");
        w.close("p:tav");
    }
    w.close("p:tavLst");
    w.close("p:anim");
}

/// Boomerang and Basic Zoom entrances as PowerPoint writes them. `false` when `effect` is neither
/// (or is a Basic Zoom option that was not measured).
fn captured_entrance(w: &mut W, ids: &mut Ids, e: &Eff, dur: u32, effect: &str, option: &str) -> bool {
    match (effect, option) {
        ("boomerang", _) => {
            let half = (dur / 2).max(1);
            let rest = dur.saturating_sub(half).max(1);
            let first = Timed { dur: half, delay: None, accel: None, decel: Some(50_000) };
            let second = Timed { dur: rest, delay: Some(half), accel: Some(50_000), decel: None };
            let whole = Timed { dur, delay: None, accel: None, decel: None };
            anim_timed(w, ids, e, first, "style.rotation", (V::F(-90.0), V::F(0.0)));
            anim_timed(w, ids, e, first, "ppt_w", (V::S("#ppt_w"), V::S("#ppt_w*.05")));
            anim_timed(w, ids, e, second, "ppt_w", (V::S("#ppt_w*.05"), V::S("#ppt_w")));
            anim_timed(w, ids, e, whole, "ppt_h", (V::S("#ppt_h"), V::S("#ppt_h")));
            anim_timed(w, ids, e, first, "ppt_x", (V::S("#ppt_x+.4"), V::S("#ppt_x")));
            anim_timed(w, ids, e, first, "ppt_y", (V::S("#ppt_y-.2"), V::S("#ppt_y+.1")));
            anim_timed(w, ids, e, second, "ppt_y", (V::S("#ppt_y+.1"), V::S("#ppt_y")));
            w.open("p:animEffect", A::new().a("transition", "in").a("filter", "fade"));
            cbhvr_eased(w, ids, e, Timed { decel: Some(50_000), ..whole }, &[], None);
            w.close("p:animEffect");
        }
        ("basicZoom", "" | "in") => {
            anim_vals(w, ids, e, dur, "ppt_w", (V::F(0.0), V::S("#ppt_w")), None);
            anim_vals(w, ids, e, dur, "ppt_h", (V::F(0.0), V::S("#ppt_h")), None);
        }
        ("basicZoom", "inSlightly") => {
            anim_vals(w, ids, e, dur, "ppt_w", (V::S("2/3*#ppt_w"), V::S("#ppt_w")), None);
            anim_vals(w, ids, e, dur, "ppt_h", (V::S("2/3*#ppt_h"), V::S("#ppt_h")), None);
        }
        _ => return false,
    }
    true
}

/// Stretch, Crawl, Ease In, Spiral and Spinner as PowerPoint writes them; an exit (`out`) runs the
/// same behaviours with the keyframes swapped. `false` when `effect` is none of them.
fn moving_entrance(w: &mut W, ids: &mut Ids, e: &Eff, dur: u32, effect: &str, option: &str, out: bool) -> bool {
    let p = |w: &mut W, ids: &mut Ids, attr: &str, from: V, to: V| {
        let (a, b) = if out { (to, from) } else { (from, to) };
        anim_vals(w, ids, e, dur, attr, (a, b), None);
    };
    match effect {
        "stretch" | "stretchOut" => {
            let (fw, fh) = if option == "vert" { (V::S("#ppt_w"), V::F(0.0)) } else { (V::F(0.0), V::S("#ppt_h")) };
            p(w, ids, "ppt_w", fw, V::S("#ppt_w"));
            p(w, ids, "ppt_h", fh, V::S("#ppt_h"));
        }
        "crawl" | "crawlOut" => {
            let (fx, fy) = fly_from(option);
            p(w, ids, "ppt_x", V::S(fx), V::S("#ppt_x"));
            p(w, ids, "ppt_y", V::S(fy), V::S("#ppt_y"));
        }
        "easeIn" | "easeInOut" => {
            p(w, ids, "ppt_x", V::S("#ppt_x-.2"), V::S("#ppt_x"));
            p(w, ids, "ppt_y", V::S("#ppt_y"), V::S("#ppt_y"));
            w.open(
                "p:animEffect",
                A::new().a("transition", if out { "out" } else { "in" }).a("filter", "wipe(right)").a("prLst", "gradientSize: 0.1"),
            );
            cbhvr(w, ids, e, dur, None, &[], None);
            w.close("p:animEffect");
        }
        "spiral" | "spiralOut" => {
            p(w, ids, "ppt_w", V::F(0.0), V::S("#ppt_w"));
            p(w, ids, "ppt_h", V::F(0.0), V::S("#ppt_h"));
            // The centre turns once around the slide's bottom-left corner (0,1) while it moves in:
            // with b = 2*pi*(1-$), it is offset by (cos b*(-x) + sin b*(1-y), cos b*(1-y) + sin b*x)*(1-$).
            let fx = "#ppt_x+(cos(2*pi*(1-$))*(0-#ppt_x)+sin(2*pi*(1-$))*(1-#ppt_y))*(1-$)";
            let fy = "#ppt_y+(cos(2*pi*(1-$))*(1-#ppt_y)+sin(2*pi*(1-$))*#ppt_x)*(1-$)";
            for (attr, f) in [("ppt_x", fx), ("ppt_y", fy)] {
                let (a, b) = if out { (V::F(1.0), V::F(0.0)) } else { (V::F(0.0), V::F(1.0)) };
                anim_vals(w, ids, e, dur, attr, (a, b), Some(f));
            }
        }
        "spinner" => {
            p(w, ids, "ppt_w", V::F(0.0), V::S("#ppt_w"));
            p(w, ids, "ppt_h", V::F(0.0), V::S("#ppt_h"));
            p(w, ids, "style.rotation", V::F(360.0), V::F(0.0));
            anim_effect(w, ids, e, dur, "fade", out);
        }
        _ => return false,
    }
    true
}

fn filter_for(effect: &str, option: &str) -> &'static str {
    match effect {
        // The filter names the side the wipe comes from (From Right = `wipe(right)`).
        "wipe" | "wipeOut" => match option {
            "t" => "wipe(up)",
            "l" => "wipe(left)",
            "r" => "wipe(right)",
            _ => "wipe(down)",
        },
        "split" | "splitOut" => match option {
            "horzOut" => "barn(outHorizontal)",
            "vertIn" => "barn(inVertical)",
            "vertOut" => "barn(outVertical)",
            _ => "barn(inHorizontal)",
        },
        "randomBars" | "randomBarsOut" => {
            if option == "vert" {
                "randombar(vertical)"
            } else {
                "randombar(horizontal)"
            }
        }
        "blinds" | "blindsOut" => {
            if option == "vert" {
                "blinds(vertical)"
            } else {
                "blinds(horizontal)"
            }
        }
        "box" | "boxOut" => {
            if option == "out" {
                "box(out)"
            } else {
                "box(in)"
            }
        }
        "circle" => {
            if option == "out" {
                "circle(out)"
            } else {
                "circle(in)"
            }
        }
        "diamond" | "diamondOut" => {
            if option == "out" {
                "diamond(out)"
            } else {
                "diamond(in)"
            }
        }
        "shape" | "shapeOut" => match option {
            "circleOut" => "circle(out)",
            "boxIn" => "box(in)",
            "boxOut" => "box(out)",
            "diamondIn" => "diamond(in)",
            "diamondOut" => "diamond(out)",
            "plusIn" => "plus(in)",
            "plusOut" => "plus(out)",
            _ => "circle(in)",
        },
        "checkerboard" | "checkerboardOut" => {
            if option == "down" {
                "checkerboard(down)"
            } else {
                "checkerboard(across)"
            }
        }
        "dissolve" | "dissolveOut" => "dissolve",
        "wheel" | "wheelOut" => match option {
            "2" => "wheel(2)",
            "3" => "wheel(3)",
            "4" => "wheel(4)",
            "8" => "wheel(8)",
            _ => "wheel(1)",
        },
        "strips" | "stripsOut" => match option {
            "ru" => "strips(upRight)",
            "ld" => "strips(downLeft)",
            "rd" => "strips(downRight)",
            _ => "strips(upLeft)",
        },
        "peek" | "peekOut" => match option {
            "t" => "slide(fromTop)",
            "l" => "slide(fromLeft)",
            "r" => "slide(fromRight)",
            _ => "slide(fromBottom)",
        },
        _ => "fade",
    }
}

fn fly_from(option: &str) -> (&'static str, &'static str) {
    let x = if option.contains('l') {
        "0-#ppt_w/2"
    } else if option.contains('r') {
        "1+#ppt_w/2"
    } else {
        "#ppt_x"
    };
    let y = if option.contains('t') {
        "0-#ppt_h/2"
    } else if option.contains('b') || option.is_empty() {
        "1+#ppt_h/2"
    } else {
        "#ppt_y"
    };
    (x, y)
}

/// The theme colours PowerPoint accepts as an `a:schemeClr` inside a timing `p:from`/`p:to`
/// (Office's implementation notes to ECMA-376 Part 1 §19.5.43 and §19.5.90).
fn anim_scheme_allowed(slot: SchemeSlot) -> bool {
    matches!(
        slot,
        SchemeSlot::Accent1
            | SchemeSlot::Accent2
            | SchemeSlot::Bg1
            | SchemeSlot::Tx1
            | SchemeSlot::Bg2
            | SchemeSlot::Tx2
            | SchemeSlot::Hlink
            | SchemeSlot::FolHlink
    )
}

/// An animation's target colour. A theme colour PowerPoint rejects there is written as the RGB it
/// resolves to through the slide's colour scheme (its transforms applied); others are written as kept.
fn anim_color(w: &mut W, x: &Exp, c: &ColorRef) {
    let ColorBase::Scheme { slot } = c.base else {
        super::dml::color(w, c);
        return;
    };
    if anim_scheme_allowed(slot) {
        super::dml::color(w, c);
        return;
    }
    let scheme =
        x.slide_scheme.clone().or_else(|| x.p.masters.first().map(|m| m.scheme())).unwrap_or_else(|| deckcraft_model::Theme::default().colors);
    super::dml::color(w, &ColorRef::rgb(c.resolve(&scheme, None)));
}

fn behaviors(w: &mut W, x: &mut Exp, ids: &mut Ids, e: &Eff) {
    let a = e.a;
    let dur = a.duration_ms.clamp(1, 3_600_000);
    match a.class {
        AnimClass::Entrance => {
            set_vis(w, ids, e, 0, true);
            match a.effect.as_str() {
                "appear" => {}
                "fly" => {
                    let (fx, fy) = fly_from(&a.option);
                    anim_prop(w, ids, e, dur, "ppt_x", fx, "#ppt_x");
                    anim_prop(w, ids, e, dur, "ppt_y", fy, "#ppt_y");
                }
                "stretch" | "crawl" | "easeIn" | "spiral" | "spinner" => {
                    moving_entrance(w, ids, e, dur, &a.effect, &a.option, false);
                }
                "boomerang" | "basicZoom" => {
                    if !captured_entrance(w, ids, e, dur, &a.effect, &a.option) {
                        anim_effect(w, ids, e, dur, filter_for(&a.effect, &a.option), false);
                    }
                }
                "zoom" | "grow" | "expand" => {
                    anim_prop(w, ids, e, dur, "ppt_w", "0", "#ppt_w");
                    anim_prop(w, ids, e, dur, "ppt_h", "0", "#ppt_h");
                    anim_effect(w, ids, e, dur, "fade", false);
                }
                "float" | "rise" => {
                    anim_prop(w, ids, e, dur, "ppt_y", if a.option == "d" { "#ppt_y-.1" } else { "#ppt_y+.1" }, "#ppt_y");
                    anim_effect(w, ids, e, dur, "fade", false);
                }
                other => anim_effect(w, ids, e, dur, filter_for(other, &a.option), false),
            }
        }
        AnimClass::Exit => {
            match a.effect.as_str() {
                "disappear" => {}
                "flyOut" => {
                    let (fx, fy) = fly_from(&a.option);
                    anim_prop(w, ids, e, dur, "ppt_x", "#ppt_x", fx);
                    anim_prop(w, ids, e, dur, "ppt_y", "#ppt_y", fy);
                }
                "floatOut" | "sinkDown" => {
                    let to = if a.effect == "sinkDown" || a.option == "d" { "#ppt_y+.1" } else { "#ppt_y-.1" };
                    anim_prop(w, ids, e, dur, "ppt_y", "#ppt_y", to);
                    anim_effect(w, ids, e, dur, "fade", true);
                }
                "zoomOut" | "shrinkTurn" | "spinnerOut" | "contract" => {
                    anim_prop(w, ids, e, dur, "ppt_w", "#ppt_w", "0");
                    anim_prop(w, ids, e, dur, "ppt_h", "#ppt_h", "0");
                    anim_effect(w, ids, e, dur, "fade", true);
                }
                "stretchOut" | "crawlOut" | "easeInOut" | "spiralOut" => {
                    moving_entrance(w, ids, e, dur, &a.effect, &a.option, true);
                }
                other => anim_effect(w, ids, e, dur, filter_for(other, &a.option), true),
            }
            set_vis(w, ids, e, if a.effect == "disappear" { 0 } else { dur.saturating_sub(1) }, false);
        }
        AnimClass::Emphasis => match a.effect.as_str() {
            "spin" | "teeter" => {
                let deg = a.amount.unwrap_or(if a.effect == "teeter" { 4.0 } else { 360.0 });
                let deg = if a.option == "counterClockwise" { -deg.abs() } else { deg };
                let by = (deg.clamp(-36_000.0, 36_000.0) * 60_000.0).round() as i64;
                w.open("p:animRot", A::new().a("by", by));
                cbhvr(w, ids, e, dur, None, &["r"], None);
                w.close("p:animRot");
            }
            "transparency" => {
                w.open0("p:set");
                cbhvr(w, ids, e, dur, None, &["style.opacity"], None);
                w.open0("p:to");
                w.val("p:strVal", format!("{:.2}", (1.0 - a.amount.unwrap_or(0.5)).clamp(0.0, 1.0)));
                w.close("p:to");
                w.close("p:set");
            }
            "colorPulse" => {
                // As PowerPoint writes it: text and fill go to the colour and back (autoRev). The behaviour
                // duration is the one import reads as the effect duration.
                let c = a.color.clone().unwrap_or(deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::rgb(0xC0, 0x00, 0x00)));
                for (attr, child) in [("style.color", true), ("fillcolor", false)] {
                    w.open("p:animClr", A::new().a("clrSpc", "rgb").a("dir", "cw"));
                    w.open("p:cBhvr", A::new().o("override", child.then_some("childStyle")));
                    w.empty("p:cTn", A::new().a("id", ids.next()).a("dur", dur.max(1)).a("autoRev", "1").a("fill", "remove"));
                    tgt(w, e.spid, e.paragraph, e.chart);
                    w.open0("p:attrNameLst");
                    w.elt("p:attrName", attr);
                    w.close("p:attrNameLst");
                    w.close("p:cBhvr");
                    w.open0("p:to");
                    anim_color(w, x, &c);
                    w.close("p:to");
                    w.close("p:animClr");
                }
            }
            // As PowerPoint writes them: a relative HSL shift of text, fill and line colour.
            "darken" | "desaturate" => {
                let (s, l) = if a.effect == "darken" { (0, -25_098) } else { (-70_588, 0) };
                for attr in ["style.color", "fillcolor", "stroke.color"] {
                    w.open("p:animClr", A::new().a("clrSpc", "hsl").a("dir", "cw"));
                    cbhvr(w, ids, e, dur, None, &[attr], None);
                    w.open0("p:by");
                    w.empty("p:hsl", A::new().a("h", 0).a("s", s).a("l", l));
                    w.close("p:by");
                    w.close("p:animClr");
                }
            }
            "fillColor" | "objectColor" | "fontColor" | "lineColor" | "complementaryColor" | "lighten" => {
                let attr = match a.effect.as_str() {
                    "fontColor" => "style.color",
                    "lineColor" => "stroke.color",
                    _ => "fillcolor",
                };
                let c = a.color.clone().unwrap_or(deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Accent2));
                w.open("p:animClr", A::new().a("clrSpc", "rgb").a("dir", "cw"));
                cbhvr(w, ids, e, dur, None, &[attr], None);
                w.open0("p:to");
                anim_color(w, x, &c);
                w.close("p:to");
                w.close("p:animClr");
            }
            // Pulse and Wave grow and come back to size (`autoRev`), so the shape ends where it started.
            "pulse" | "wave" => {
                let s = a.amount.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(if a.effect == "pulse" { 1.05 } else { 1.1 });
                let by = (s.clamp(0.01, 100.0) * 100_000.0).round() as i64;
                w.open0("p:animScale");
                w.open0("p:cBhvr");
                w.empty("p:cTn", A::new().a("id", ids.next()).a("dur", dur.max(1)).a("autoRev", "1").a("fill", "hold"));
                tgt(w, e.spid, e.paragraph, e.chart);
                w.close("p:cBhvr");
                w.empty("p:by", A::new().a("x", by).a("y", by));
                w.close("p:animScale");
            }
            // Underline and Bold Flash change the text style (ECMA-376 Part 1 §19.5.66 `p:set`, attribute
            // names §19.5.4): the underline stays; the bold lasts the effect's duration, then goes back.
            "underline" | "boldFlash" => {
                let (attr, val, fill) = match a.effect.as_str() {
                    "underline" => ("style.textDecorationUnderline", "true", "hold"),
                    _ => ("style.fontWeight", "bold", "remove"),
                };
                w.open0("p:set");
                w.open("p:cBhvr", A::new().a("override", "childStyle"));
                w.empty("p:cTn", A::new().a("id", ids.next()).a("dur", dur.max(1)).a("fill", fill));
                tgt(w, e.spid, e.paragraph, e.chart);
                w.open0("p:attrNameLst");
                w.elt("p:attrName", attr);
                w.close("p:attrNameLst");
                w.close("p:cBhvr");
                w.open0("p:to");
                w.val("p:strVal", val);
                w.close("p:to");
                w.close("p:set");
            }
            // Change Font Size animates the text's font size, relative to its current size (ECMA-376 Part 1
            // §19.5.1 `p:anim`, attribute names §19.5.4), not a scale of the whole shape; the text keeps it.
            "changeFontSize" => {
                let f = a.amount.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(if a.option == "decrease" { 0.5 } else { 1.5 });
                let to = (f.clamp(0.01, 100.0) * 1000.0).round() / 1000.0;
                w.open("p:anim", A::new().a("to", to).a("calcmode", "lin").a("valueType", "num"));
                w.open("p:cBhvr", A::new().a("override", "childStyle"));
                w.empty("p:cTn", A::new().a("id", ids.next()).a("dur", dur.max(1)).a("fill", "hold"));
                tgt(w, e.spid, e.paragraph, e.chart);
                w.open0("p:attrNameLst");
                w.elt("p:attrName", "style.fontSize");
                w.close("p:attrNameLst");
                w.close("p:cBhvr");
                w.close("p:anim");
            }
            _ => {
                let s = a.amount.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(if a.effect == "growShrink" { 1.5 } else { 1.1 });
                let (sx, sy) = match a.option.as_str() {
                    "horz" => (s, 1.0),
                    "vert" => (1.0, s),
                    _ => (s, s),
                };
                w.open0("p:animScale");
                cbhvr(w, ids, e, dur, None, &[], None);
                w.empty(
                    "p:by",
                    A::new().a("x", (sx.clamp(0.01, 100.0) * 100_000.0).round() as i64).a("y", (sy.clamp(0.01, 100.0) * 100_000.0).round() as i64),
                );
                w.close("p:animScale");
            }
        },
        AnimClass::Path => {
            let path = a
                .path
                .clone()
                .filter(|p| !p.trim().is_empty() && p.chars().all(|c| c.is_ascii() && c != '"' && c != '<' && c != '&'))
                .unwrap_or_else(|| {
                    match a.option.as_str() {
                        "up" => "M 0 0 L 0 -0.25 E",
                        "right" => "M 0 0 L 0.25 0 E",
                        "left" => "M 0 0 L -0.25 0 E",
                        _ => "M 0 0 L 0 0.25 E",
                    }
                    .to_string()
                });
            w.open("p:animMotion", A::new().a("origin", "layout").a("path", path).a("pathEditMode", "relative").a("ptsTypes", ""));
            cbhvr(w, ids, e, dur, None, &["ppt_x", "ppt_y"], None);
            w.close("p:animMotion");
        }
        AnimClass::Media => {
            let cmd = match a.effect.as_str() {
                "pause" => "togglePause",
                "stop" => "stop",
                _ => "playFrom(0.0)",
            };
            w.open("p:cmd", A::new().a("type", "call").a("cmd", cmd));
            cbhvr(w, ids, e, 1, None, &[], None);
            w.close("p:cmd");
        }
    }
    let _ = x;
}

/// Write the behaviours read from the file for an unedited animation, their time node ids
/// renumbered into this tree's sequence, their targets the shape's written id and their sound
/// the written relationship. `None`, with nothing written, when they don't apply; otherwise
/// whether they wrote the animation's sound.
fn kept_behaviours(w: &mut W, x: &mut Exp, o: &mut Out, ids: &mut Ids, e: &Eff) -> Option<bool> {
    let a = e.a;
    // A by-paragraph build's behaviours, kept from its first paragraph, are aimed at each paragraph.
    let build_para = match a.kept.as_ref().is_some_and(|k| !k.paragraphs.is_empty()) {
        true if e.build_kept => Some(e.paragraph?),
        true => return None,
        false if e.paragraph != a.paragraph => return None,
        false => None,
    };
    let xml = a.unedited_behaviours()?;
    let doc = crate::xml::parse(xml.as_bytes()).ok()?;
    let mut root = doc.root;
    let mut snds = vec![];
    root.find_all("sndTgt", &mut snds);
    // A sound read from the effect's `p:subTnLst` is written there again, not in these.
    let sound = match (snds.len(), a.sound) {
        (0, _) => None,
        (1, Some(m)) => Some(x.media_rel(o, m, "audio")?),
        _ => return None,
    };
    let mut ctns = vec![];
    root.find_all("cTn", &mut ctns);
    let old: Vec<String> = ctns.iter().map(|t| t.attr("id").unwrap_or_default().to_string()).collect();
    let new: Vec<u32> = old.iter().map(|_| ids.next()).collect();
    let mut next = 0;
    renumber(&mut root, &old, &new, &mut next, e.spid, sound.as_deref(), 0);
    if let Some(p) = build_para {
        set_paragraph(&mut root, &p.to_string(), 0);
    }
    // The slide root binds `p`, `a` and `r`; other prefixes keep their declarations.
    let decls: Vec<(String, String)> = root
        .attrs
        .iter()
        .filter(|(k, v)| match k.strip_prefix("xmlns:") {
            Some("p") => v != NS_P,
            Some("a") => v != NS_A,
            Some("r") => v != NS_R,
            Some(_) => true,
            None => k == "xmlns",
        })
        .cloned()
        .collect();
    for c in root.elements() {
        let mut c = c.clone();
        c.attrs.retain(|(k, _)| !decls.iter().any(|(d, _)| d == k));
        c.attrs.extend(decls.iter().cloned());
        w.raw(&c.to_xml());
    }
    Some(sound.is_some())
}

/// Stop Previous Sound: a command behaviour firing the slide's stop-audio event, which stops every
/// sound still playing (ECMA-376 Part 1 §19.5.17 `p:cmd`, type `evt`; [MS-PPT] names the event
/// "onstopaudio").
fn stop_audio(w: &mut W, ids: &mut Ids) {
    w.open("p:cmd", A::new().a("type", "evt").a("cmd", "onstopaudio"));
    w.open0("p:cBhvr");
    w.empty("p:cTn", A::new().a("id", ids.next()).a("dur", 1).a("fill", "hold"));
    w.open0("p:tgtEl");
    w.empty0("p:sldTgt");
    w.close("p:tgtEl");
    w.close("p:cBhvr");
    w.close("p:cmd");
}

/// The effect's sound in its sub-time-node list (ECMA-376 Part 1 §19.5.83), as PowerPoint writes
/// it: one `p:audio` whose media node starts with the effect node `effect_id` and stops on the
/// slide's stop-audio event, targeting the sound's audio relationship.
fn sub_sound(w: &mut W, x: &mut Exp, o: &mut Out, ids: &mut Ids, effect_id: u32, m: deckcraft_model::MediaId) {
    let Some(r) = x.media_rel(o, m, "audio") else { return };
    let name = x.p.media(m).map(|i| i.name.clone()).unwrap_or_default();
    let name = if name.is_empty() { "sound.wav".to_string() } else { name };
    w.open0("p:subTnLst");
    w.open0("p:audio");
    w.open0("p:cMediaNode");
    w.open("p:cTn", A::new().a("id", ids.next()).a("display", 0).a("masterRel", "sameClick"));
    w.open0("p:stCondLst");
    w.open("p:cond", A::new().a("evt", "begin").a("delay", 0));
    w.val("p:tn", effect_id);
    w.close("p:cond");
    w.close("p:stCondLst");
    w.open0("p:endCondLst");
    w.open("p:cond", A::new().a("evt", "onStopAudio").a("delay", 0));
    w.open0("p:tgtEl");
    w.empty0("p:sldTgt");
    w.close("p:tgtEl");
    w.close("p:cond");
    w.close("p:endCondLst");
    w.close("p:cTn");
    w.open0("p:tgtEl");
    w.empty("p:sndTgt", A::new().a("r:embed", r).a("name", name));
    w.close("p:tgtEl");
    w.close("p:cMediaNode");
    w.close("p:audio");
    w.close("p:subTnLst");
}

/// Aim every paragraph range (`p:pRg`, ECMA-376 Part 1 §19.5.63) in `e` at paragraph `p` alone.
fn set_paragraph(e: &mut El, p: &str, depth: usize) {
    if depth > crate::xml::MAX_DEPTH {
        return;
    }
    if e.local() == "pRg" {
        e.set_attr("st", p);
        e.set_attr("end", p);
    }
    for c in e.elements_mut() {
        set_paragraph(c, p, depth + 1);
    }
}

fn renumber(e: &mut El, old: &[String], new: &[u32], next: &mut usize, spid: u32, sound: Option<&str>, depth: usize) {
    if depth > crate::xml::MAX_DEPTH {
        return;
    }
    match e.local() {
        "cTn" => {
            if let Some(n) = new.get(*next) {
                e.set_attr("id", &n.to_string());
            }
            *next += 1;
        }
        "tn" => {
            if let Some(n) = e.attr("val").and_then(|v| old.iter().position(|o| o == v)).and_then(|i| new.get(i)) {
                e.set_attr("val", &n.to_string());
            }
        }
        "spTgt" => e.set_attr("spid", &spid.to_string()),
        "sndTgt" => {
            if let Some(r) = sound {
                for (k, v) in e.attrs.iter_mut() {
                    if crate::read::is_rel_attr(k, v) {
                        *v = r.to_string();
                    }
                }
            }
        }
        _ => {}
    }
    for c in e.elements_mut() {
        renumber(c, old, new, next, spid, sound, depth + 1);
    }
}

fn effect_par(w: &mut W, x: &mut Exp, o: &mut Out, ids: &mut Ids, e: &Eff, first_in_click: bool) {
    let a = e.a;
    let node = match e.start {
        AnimStart::OnClick => "clickEffect",
        AnimStart::WithPrevious => "withEffect",
        AnimStart::AfterPrevious => "afterEffect",
    };
    let _ = first_in_click;
    let preset = crate::maps::preset_for(a);
    let sub = if preset == 47 {
        0
    } else {
        crate::maps::subtype_from_option(&a.effect, &a.option).or(a.preset_subtype.filter(|_| a.preset_id == Some(preset))).unwrap_or(0)
    };
    let repeat = match a.repeat {
        u32::MAX => Some("indefinite".to_string()),
        0 | 1 => None,
        n => Some((n.min(10_000) * 1000).to_string()),
    };
    let accel = (a.smooth_start > 0.0).then(|| (a.smooth_start.clamp(0.0, 1.0) * 100_000.0).round() as i64);
    let decel = (a.smooth_end > 0.0).then(|| (a.smooth_end.clamp(0.0, 1.0) * 100_000.0).round() as i64);
    // Spinner's preset decelerates to its end as PowerPoint writes it.
    let decel = decel.or((a.class == AnimClass::Entrance && a.effect == "spinner").then_some(100_000));
    // `bounceEnd` is a positive percentage (100000 = 100%), same scale as accel/decel. The model stores 0–1.
    let bounce =
        (a.bounce_end.is_finite() && a.bounce_end > 0.0).then(|| (a.bounce_end.clamp(0.0, 1.0) * 100_000.0).round() as i64).filter(|n| *n > 0);
    let effect_id = ids.next();
    w.open0("p:par");
    w.open(
        "p:cTn",
        A::new()
            .a("id", effect_id)
            .a("presetID", preset)
            .a("presetClass", a.class.xml())
            .a("presetSubtype", sub)
            .o("repeatCount", repeat)
            .o("accel", accel)
            .o("decel", decel)
            .o("bounceEnd", bounce)
            .t("autoRev", a.auto_reverse)
            .a("fill", if a.rewind { "remove" } else { "hold" })
            .a("grpId", e.grp)
            .a("nodeType", node),
    );
    w.open0("p:stCondLst");
    w.empty("p:cond", A::new().a("delay", a.delay_ms.min(3_600_000)));
    w.close("p:stCondLst");
    if let Some(it) = a.iterate {
        let kind = match it.unit {
            IterateUnit::Element => None,
            IterateUnit::Word => Some("wd"),
            IterateUnit::Letter => Some("lt"),
        };
        w.open("p:iterate", A::new().o("type", kind).t("backwards", it.backwards));
        match it.delay {
            IterateDelay::Percent(pct) => {
                let pct = if pct.is_nan() { 0.0 } else { pct.clamp(0.0, 10_000.0) };
                w.empty("p:tmPct", A::new().a("val", (pct * 1000.0).round() as u32));
            }
            IterateDelay::Ms(ms) => w.empty("p:tmAbs", A::new().a("val", ms.min(86_400_000))),
        }
        w.close("p:iterate");
    }
    w.open0("p:childTnLst");
    if a.stop_sound && a.sound.is_none() {
        stop_audio(w, ids);
    }
    let kept_sound = match kept_behaviours(w, x, o, ids, e) {
        Some(wrote_sound) => wrote_sound,
        None => {
            behaviors(w, x, ids, e);
            false
        }
    };
    w.close("p:childTnLst");
    if let Some(m) = a.sound.filter(|_| !kept_sound) {
        sub_sound(w, x, o, ids, effect_id, m);
    }
    w.close("p:cTn");
    w.close("p:par");
}

fn end_time(e: &Eff) -> u32 {
    let rep = match e.a.repeat {
        0 | 1 => 1,
        u32::MAX => 1,
        n => n.min(100),
    };
    e.a.delay_ms.saturating_add(e.a.duration_ms.saturating_mul(rep)).min(3_600_000)
}

/// click groups → after-groups → effects
type Groups<'a> = Vec<(bool, Vec<Vec<Eff<'a>>>)>;

fn group<'a>(effects: Vec<Eff<'a>>) -> Groups<'a> {
    let mut clicks: Groups = vec![];
    for e in effects {
        match e.start {
            AnimStart::OnClick => clicks.push((false, vec![vec![e]])),
            AnimStart::WithPrevious => match clicks.last_mut().and_then(|c| c.1.last_mut()) {
                Some(g) => g.push(e),
                None => clicks.push((true, vec![vec![e]])),
            },
            AnimStart::AfterPrevious => match clicks.last_mut() {
                Some(c) => c.1.push(vec![e]),
                None => clicks.push((true, vec![vec![e]])),
            },
        }
    }
    clicks
}

fn click_pars(w: &mut W, x: &mut Exp, o: &mut Out, ids: &mut Ids, clicks: &Groups, interactive: bool) {
    for (ci, (auto, afters)) in clicks.iter().enumerate() {
        w.open0("p:par");
        w.open("p:cTn", A::new().a("id", ids.next()).a("fill", "hold"));
        w.open0("p:stCondLst");
        if interactive && ci == 0 {
            w.empty("p:cond", A::new().a("delay", 0));
        } else {
            w.empty("p:cond", A::new().a("delay", "indefinite"));
            if *auto {
                w.open("p:cond", A::new().a("evt", "onBegin").a("delay", 0));
                w.val("p:tn", 2);
                w.close("p:cond");
            }
        }
        w.close("p:stCondLst");
        w.open0("p:childTnLst");
        let mut t = 0u32;
        for g in afters {
            w.open0("p:par");
            w.open("p:cTn", A::new().a("id", ids.next()).a("fill", "hold"));
            w.open0("p:stCondLst");
            w.empty("p:cond", A::new().a("delay", t));
            w.close("p:stCondLst");
            w.open0("p:childTnLst");
            for (i, e) in g.iter().enumerate() {
                effect_par(w, x, o, ids, e, i == 0);
            }
            w.close("p:childTnLst");
            w.close("p:cTn");
            w.close("p:par");
            t = t.saturating_add(g.iter().map(end_time).max().unwrap_or(0));
        }
        w.close("p:childTnLst");
        w.close("p:cTn");
        w.close("p:par");
    }
}

/// One `p:bldLst` entry: a text build (`p:bldP`, `build="p"` when by paragraph) or a graphic build.
enum Bld<'a> {
    Text(bool, Option<&'a ParagraphBuild>),
    Graphic(&'a GraphicBuild),
}

/// Most effects one slide's timing writes; animations past it are left out.
const MAX_EFFECTS: usize = 100_000;

/// The shapes of the tree by id, the first in document order for a repeated id (as `find_shape`
/// finds it), so each animation resolves its shape without a tree walk.
fn shape_index<'a>(shapes: &'a [Shape], depth: usize, out: &mut std::collections::HashMap<ShapeId, &'a Shape>) {
    if depth > 64 {
        return;
    }
    for s in shapes {
        out.entry(s.id).or_insert(s);
        shape_index(s.children(), depth + 1, out);
    }
}

/// Whether `count` effects reach `MAX_EFFECTS`, warning the first time.
fn effects_full(count: usize, warned: &mut bool) -> bool {
    if count < MAX_EFFECTS {
        return false;
    }
    if !*warned {
        log::warn!("pptx: more than {MAX_EFFECTS} animation effects; the rest are left out");
        *warned = true;
    }
    true
}

/// The chart element `a` animates: only on a chart (the Animation Painter can copy an effect
/// elsewhere, where it animates the whole shape) and not for a paragraph effect.
fn chart_target(a: &Animation, shape: &Shape) -> Option<ChartTarget> {
    a.chart_target.filter(|_| matches!(shape.kind, ShapeKind::Chart(_)) && a.paragraph.is_none() && a.text_build != TextBuild::ByParagraph)
}

/// The graphic build `a` belongs to; a chart build only on a chart.
fn graphic_build<'a>(a: &'a Animation, shape: &Shape) -> Option<&'a GraphicBuild> {
    a.graphic_build.as_ref().filter(|g| matches!(shape.kind, ShapeKind::Chart(_)) || !matches!(g.kind, GraphicBuildKind::Chart { .. }))
}

/// For an effect of graphic build `g` on shape `spid`: the `grpId` already written for its build,
/// else the `grpId` it was read with when no other build of the shape took it.
fn graphic_group(written: &std::collections::HashMap<(u32, &str), u32>, spid: u32, g: Option<&GraphicBuild>) -> (Option<u32>, Option<u32>) {
    let Some(g) = g else { return (None, None) };
    if let Some(&w) = written.get(&(spid, g.group.as_str())) {
        return (Some(w), None);
    }
    let read = g.group.trim().parse::<u32>().ok().filter(|r| !written.iter().any(|((s, _), w)| *s == spid && w == r));
    (None, read)
}

/// The next `grpId` for a new build on shape `spid`, skipping those graphic builds keep.
fn new_group(spid: u32, next: &mut std::collections::HashMap<u32, u32>, reserved: &std::collections::HashSet<(u32, u32)>) -> u32 {
    let n = next.entry(spid).or_insert(0);
    while reserved.contains(&(spid, *n)) && *n < u32::MAX {
        *n += 1;
    }
    let group = *n;
    *n = n.saturating_add(1);
    group
}

/// Write `p:timing` for a slide's animations and media playback options; nothing when it has neither.
/// Whether `a`'s sequence starts at a bookmark of a clip that is written ([MS-PPTX] `p14:bmkTgt`).
fn bookmark_triggered(a: &Animation, idmap: &IdMap) -> bool {
    a.trigger_event == TriggerEvent::MediaBookmark && a.trigger_bookmark.is_some() && a.trigger.and_then(|t| idmap.get(t)).is_some()
}

/// The slide's `p:timing`. Sequences started by a clip's bookmark need the Office 2010 `p14`
/// extension, so a slide with any is written as `mc:AlternateContent`: the full timing under
/// `mc:Choice Requires="p14"`, and a fallback that leaves those sequences (and their builds) out
/// for readers that don't know `p14`. Other slides are written as before.
pub fn timing(w: &mut W, x: &mut Exp, o: &mut Out, anims: &[Animation], shapes: &[Shape], idmap: &IdMap) {
    if !anims.iter().any(|a| a.trigger_event == TriggerEvent::MediaBookmark) {
        timing_tree(w, x, o, anims, shapes, idmap);
        return;
    }
    // A bookmark effect whose clip is gone has nothing to start it: it is left out.
    let kept: Vec<Animation> = anims
        .iter()
        .filter(|a| a.trigger_event != TriggerEvent::MediaBookmark || a.trigger.is_none() || bookmark_triggered(a, idmap))
        .cloned()
        .collect();
    if !kept.iter().any(|a| bookmark_triggered(a, idmap)) {
        timing_tree(w, x, o, &kept, shapes, idmap);
        return;
    }
    let mut choice = W::frag();
    timing_tree(&mut choice, x, o, &kept, shapes, idmap);
    let plain: Vec<Animation> = kept.iter().filter(|a| !bookmark_triggered(a, idmap)).cloned().collect();
    let mut fallback = W::frag();
    timing_tree(&mut fallback, x, o, &plain, shapes, idmap);
    w.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
    w.open("mc:Choice", A::new().a("xmlns:p14", NS_P14).a("Requires", "p14"));
    w.raw(&choice.s);
    w.close("mc:Choice");
    w.open0("mc:Fallback");
    w.raw(&fallback.s);
    w.close("mc:Fallback");
    w.close("mc:AlternateContent");
}

/// The event and bookmark of `a`'s interactive sequence: a bookmark sequence is one per clip and
/// bookmark; without a bookmark name there is no bookmark to start it, and it is written as the
/// clip's click sequence.
fn sequence_key(a: &Animation) -> (TriggerEvent, Option<&str>) {
    match (a.trigger_event, a.trigger_bookmark.as_deref()) {
        (TriggerEvent::MediaBookmark, Some(b)) => (TriggerEvent::MediaBookmark, Some(b)),
        (TriggerEvent::MediaBookmark, None) => (TriggerEvent::Click, None),
        (e, _) => (e, None),
    }
}

/// The target of an interactive sequence's condition: the trigger shape, or its clip's bookmark
/// (`p14` is declared on the enclosing `mc:Choice`).
fn trigger_target(w: &mut W, spid: u32, bookmark: Option<&str>) {
    match bookmark {
        Some(b) => w.empty("p14:bmkTgt", A::new().a("spid", spid).a("bmkName", b)),
        None => w.empty("p:spTgt", A::new().a("spid", spid)),
    }
}

fn timing_tree(w: &mut W, x: &mut Exp, o: &mut Out, anims: &[Animation], shapes: &[Shape], idmap: &IdMap) {
    let mut grp_count: std::collections::HashMap<u32, u32> = Default::default();
    let mut main: Vec<Eff> = vec![];
    let mut triggered: Vec<((u32, TriggerEvent, Option<&str>), Vec<Eff>)> = vec![];
    let mut bld: Vec<(u32, u32, Bld)> = vec![];
    // Graphic builds written so far: (shape, file group key) to the written `grpId`.
    let mut graphic_grp: std::collections::HashMap<(u32, &str), u32> = Default::default();
    // Graphic builds keep the `grpId` they were read with, so new shape and paragraph builds
    // number around them instead of joining one.
    let reserved: std::collections::HashSet<(u32, u32)> =
        anims.iter().take(10_000).filter_map(|a| Some((idmap.get(a.shape)?, a.graphic_build.as_ref()?.group.trim().parse::<u32>().ok()?))).collect();
    // The last paragraph effect written: (shape, class, trigger, grpId, imported group).
    let mut prev_para: Option<(ShapeId, AnimClass, Option<ShapeId>, u32, Option<&str>)> = None;
    let mut by_id = std::collections::HashMap::new();
    shape_index(shapes, 0, &mut by_id);
    let mut roles_of: std::collections::HashMap<ShapeId, Vec<BuildRole>> = Default::default();
    let mut effect_count = 0usize;
    let mut warned = false;
    for a in anims.iter().take(10_000) {
        if effects_full(effect_count, &mut warned) {
            break;
        }
        let Some(spid) = idmap.get(a.shape) else {
            log::warn!("pptx: animation on missing shape {} skipped", a.shape);
            continue;
        };
        let Some(&shape) = by_id.get(&a.shape) else { continue };
        let text_sp = matches!(shape.kind, ShapeKind::Shape) && shape.text.is_some();
        let is_text_sp = matches!(shape.kind, ShapeKind::Shape) && shape.text.as_ref().is_some_and(|t| !t.is_empty());
        let chart_target = chart_target(a, shape);
        let text = shape.text.as_ref().filter(|_| a.text_build == TextBuild::ByParagraph && is_text_sp);
        let no_roles = Vec::new();
        let roles = match text {
            Some(t) => roles_of.entry(a.shape).or_insert_with(|| paragraph_build_roles(t)),
            None => &no_roles,
        };
        let by_para = roles.contains(&BuildRole::Top);
        // A paragraph range must name a paragraph the shape has (MS-OI29500 2.1.1169: st == end <
        // paragraph count, empty paragraphs included); a dangling one animates the whole shape.
        let paragraph = a.paragraph.filter(|&i| {
            let ok = shape.text.as_ref().is_some_and(|t| usize::try_from(i).is_ok_and(|i| i < t.paragraphs.len()));
            if !ok && !by_para {
                log::warn!("pptx: animation of paragraph {i} on shape {}, which has no such paragraph, written on the whole shape", a.shape);
            }
            ok
        });
        // PowerPoint keeps a shape's consecutive paragraph effects in one build (`grpId`) marked
        // `build="p"`; the reader turns them back into a by-paragraph build only if that plays them
        // the same way.
        let para_effect = !by_para && text_sp && paragraph.is_some();
        // A paragraph build read from the file no longer applies once its paragraph is gone.
        let dangling = a.paragraph.is_some() && paragraph.is_none();
        let paragraph_build = a.paragraph_build.as_ref().filter(|_| text_sp && !dangling);
        let source_group = paragraph_build.map(|b| b.group.as_str());
        let joins = para_effect && prev_para.is_some_and(|(s, c, t, _, g)| s == a.shape && c == a.class && t == a.trigger && g == source_group);
        // Every effect of a chart or diagram build shares the build's one `grpId`.
        let graphic = graphic_build(a, shape).filter(|_| !para_effect && !by_para);
        let (shared, read_grp) = graphic_group(&graphic_grp, spid, graphic);
        let grp = match (prev_para, shared.or(read_grp)) {
            (Some((_, _, _, g, _)), _) if joins => g,
            (_, Some(g)) => g,
            _ => new_group(spid, &mut grp_count, &reserved),
        };
        if let Some(g) = graphic
            && shared.is_none()
        {
            graphic_grp.insert((spid, g.group.as_str()), grp);
            bld.push((spid, grp, Bld::Graphic(g)));
        }
        prev_para = para_effect.then_some((a.shape, a.class, a.trigger, grp, source_group));
        let mut effs = vec![];
        if by_para {
            // One effect per paragraph the build animates on its own, deeper ones with their
            // parent; indices in the file count empty paragraphs too.
            let mut tops = 0;
            for (i, role) in roles.iter().enumerate() {
                let start = match role {
                    BuildRole::Top => {
                        tops += 1;
                        if tops == 1 {
                            a.start
                        } else if a.start == AnimStart::OnClick {
                            AnimStart::OnClick
                        } else {
                            AnimStart::AfterPrevious
                        }
                    }
                    BuildRole::Member(_) if text.and_then(|t| t.paragraphs.get(i)).is_some_and(build_filled) => AnimStart::WithPrevious,
                    _ => continue,
                };
                let Ok(pi) = u32::try_from(i) else { break };
                if effects_full(effect_count + effs.len(), &mut warned) {
                    break;
                }
                effs.push(Eff { a, spid, start, paragraph: Some(pi), grp, build_kept: false, chart: None });
            }
            // A build read with kept behaviours keeps them while it animates the same paragraphs.
            let same =
                a.kept.as_ref().is_some_and(|k| !k.paragraphs.is_empty() && k.paragraphs.iter().copied().eq(effs.iter().filter_map(|e| e.paragraph)));
            for e in &mut effs {
                e.build_kept = same;
            }
        } else {
            effs.push(Eff { a, spid, start: a.start, paragraph, grp, build_kept: false, chart: chart_target });
        }
        effect_count += effs.len();
        if text_sp && !joins && graphic.is_none() {
            bld.push((spid, grp, Bld::Text(by_para || para_effect, paragraph_build)));
        }
        let key = sequence_key(a);
        match a.trigger.and_then(|t| idmap.get(t)) {
            Some(t) => match triggered.iter_mut().find(|(s, _)| *s == (t, key.0, key.1)) {
                Some((_, v)) => v.extend(effs),
                None => triggered.push(((t, key.0, key.1), effs)),
            },
            None => main.extend(effs),
        }
    }
    // Media shapes' playback options live in one `p:video`/`p:audio` node each, in shape order.
    let mut media: Vec<(u32, &deckcraft_model::MediaClip)> = vec![];
    let mut seen = std::collections::HashSet::new();
    deckcraft_model::walk(shapes, &mut |s, _| {
        if let ShapeKind::Media(clip) = &s.kind
            && let Some(spid) = idmap.get(s.id)
            && seen.insert(spid)
        {
            media.push((spid, clip));
        }
    });
    if main.is_empty() && triggered.is_empty() && media.is_empty() {
        return;
    }
    let mut ids = Ids(0);
    w.open0("p:timing");
    w.open0("p:tnLst");
    w.open0("p:par");
    w.open("p:cTn", A::new().a("id", ids.next()).a("dur", "indefinite").a("restart", "never").a("nodeType", "tmRoot"));
    w.open0("p:childTnLst");
    if !main.is_empty() {
        let clicks = group(main);
        w.open("p:seq", A::new().a("concurrent", 1).a("nextAc", "seek"));
        w.open("p:cTn", A::new().a("id", ids.next()).a("dur", "indefinite").a("nodeType", "mainSeq"));
        w.open0("p:childTnLst");
        click_pars(w, x, o, &mut ids, &clicks, false);
        w.close("p:childTnLst");
        w.close("p:cTn");
        w.open0("p:prevCondLst");
        w.open("p:cond", A::new().a("evt", "onPrev").a("delay", 0));
        w.open0("p:tgtEl");
        w.empty0("p:sldTgt");
        w.close("p:tgtEl");
        w.close("p:cond");
        w.close("p:prevCondLst");
        w.open0("p:nextCondLst");
        w.open("p:cond", A::new().a("evt", "onNext").a("delay", 0));
        w.open0("p:tgtEl");
        w.empty0("p:sldTgt");
        w.close("p:tgtEl");
        w.close("p:cond");
        w.close("p:nextCondLst");
        w.close("p:seq");
    }
    for (spid, clip) in &media {
        write_media_node(w, &mut ids, *spid, clip);
    }
    for ((trig, event, bookmark), effs) in triggered {
        // The first step starts with the button's click. Later On Click effects must remain
        // separate steps; With/After Previous effects still belong to their preceding step.
        let effs: Vec<Eff> =
            effs.into_iter().enumerate().map(|(i, e)| Eff { start: if i == 0 { AnimStart::OnClick } else { e.start }, ..e }).collect();
        let clicks = group(effs);
        let steps = clicks.len();
        let trig_cond = |w: &mut W| {
            w.open("p:cond", A::new().a("evt", event.evt()).a("delay", 0));
            w.open0("p:tgtEl");
            trigger_target(w, trig, bookmark);
            w.close("p:tgtEl");
            w.close("p:cond");
        };
        w.open("p:seq", A::new().a("concurrent", 1).a("nextAc", "seek"));
        w.open(
            "p:cTn",
            A::new()
                .a("id", ids.next())
                .a("restart", "whenNotActive")
                .a("fill", "hold")
                .a("evtFilter", "cancelBubble")
                .a("nodeType", "interactiveSeq"),
        );
        w.open0("p:stCondLst");
        trig_cond(w);
        w.close("p:stCondLst");
        w.open("p:endSync", A::new().a("evt", "end").a("delay", 0));
        w.empty("p:rtn", A::new().a("val", "all"));
        w.close("p:endSync");
        w.open0("p:childTnLst");
        click_pars(w, x, o, &mut ids, &clicks, true);
        w.close("p:childTnLst");
        w.close("p:cTn");
        // The event again moves the sequence on to its next step; a one-step sequence starts over
        // by its start condition (`restart="whenNotActive"`) and needs no next condition.
        if steps > 1 {
            w.open0("p:nextCondLst");
            trig_cond(w);
            w.close("p:nextCondLst");
        }
        w.close("p:seq");
    }
    w.close("p:childTnLst");
    w.close("p:cTn");
    w.close("p:par");
    w.close("p:tnLst");
    if !bld.is_empty() {
        w.open0("p:bldLst");
        for (spid, grp, b) in bld {
            match b {
                Bld::Text(build_p, kept) => {
                    let attrs = A::new().a("spid", spid).a("grpId", grp);
                    let attrs = if let Some(b) = kept {
                        attrs
                            .o("build", b.build.as_deref())
                            .b("animBg", b.anim_bg)
                            .o("bldLvl", b.build_level)
                            .b("rev", b.reverse)
                            .b("uiExpand", b.ui_expand)
                            .b("autoUpdateAnimBg", b.auto_update_anim_bg)
                    } else {
                        attrs.o("build", build_p.then_some("p")).t("animBg", !build_p)
                    };
                    w.empty("p:bldP", attrs);
                }
                Bld::Graphic(g) => bld_graphic(w, spid, grp, g),
            }
        }
        w.close("p:bldLst");
    }
    w.close("p:timing");
}

/// Writes a `p:video` or `p:audio` media timing node (`p:cMediaNode`) for a media shape.
fn write_media_node(w: &mut W, ids: &mut Ids, spid: u32, clip: &deckcraft_model::MediaClip) {
    let tag = if clip.video { "p:video" } else { "p:audio" };
    w.open(tag, A::new().t("fullScrn", clip.video && clip.full_screen));
    let mut cm = A::new().a("vol", (clip.volume.clamp(0.0, 1.0) * 100_000.0).round() as u32);
    if clip.volume <= 1e-6 {
        cm = cm.t("mute", true);
    }
    if clip.hide_while_not_playing {
        cm = cm.a("showWhenStopped", 0);
    }
    if clip.play_across_slides {
        cm = cm.a("numSld", 999);
    }
    w.open("p:cMediaNode", cm);
    w.open(
        "p:cTn",
        A::new()
            .a("id", ids.next())
            .a("fill", if clip.rewind { "remove" } else { "hold" })
            .a("display", 0)
            .o("repeatCount", clip.loop_play.then_some("indefinite")),
    );
    w.open0("p:stCondLst");
    w.empty("p:cond", A::new().a("delay", if clip.autoplay { "0" } else { "indefinite" }));
    w.close("p:stCondLst");
    // End conditions (ECMA-376 Part 1 §19.5.36) as PowerPoint writes them: a clip that stops on slide
    // change ends on onNext/onPrev; every sound also ends on onStopAudio. Each targets the slide.
    let mut ends: Vec<&str> = vec![];
    if clip.end_on_slide_change {
        ends.extend(["onNext", "onPrev"]);
    }
    if !clip.video {
        ends.push("onStopAudio");
    }
    if !ends.is_empty() {
        w.open0("p:endCondLst");
        for evt in ends {
            w.open("p:cond", A::new().a("evt", evt).a("delay", "0"));
            w.open0("p:tgtEl");
            w.empty0("p:sldTgt");
            w.close("p:tgtEl");
            w.close("p:cond");
        }
        w.close("p:endCondLst");
    }
    w.close("p:cTn");
    w.open0("p:tgtEl");
    w.empty("p:spTgt", A::new().a("spid", spid));
    w.close("p:tgtEl");
    w.close("p:cMediaNode");
    w.close(tag);
}

/// `p:bldGraphic` (ECMA-376 Part 1 §19.5.15): attributes at their schema defaults are left out.
fn bld_graphic(w: &mut W, spid: u32, grp: u32, g: &GraphicBuild) {
    w.open("p:bldGraphic", A::new().a("spid", spid).a("grpId", grp).t("uiExpand", g.ui_expand));
    match &g.kind {
        GraphicBuildKind::AsOne => w.empty0("p:bldAsOne"),
        GraphicBuildKind::Chart { bld, anim_bg } => {
            w.open0("p:bldSub");
            w.empty("a:bldChart", A::new().o("bld", (bld != "allAtOnce").then_some(bld.as_str())).o("animBg", (!anim_bg).then_some("0")));
            w.close("p:bldSub");
        }
        GraphicBuildKind::Diagram { bld, rev } => {
            w.open0("p:bldSub");
            w.empty("a:bldDgm", A::new().o("bld", (bld != "whole").then_some(bld.as_str())).t("rev", *rev));
            w.close("p:bldSub");
        }
    }
    w.close("p:bldGraphic");
}

#[cfg(test)]
mod kept_timing_tests {
    use super::*;

    #[test]
    fn missing_build_target_drops_whole_timeline() {
        let ids = IdMap::build(&[Shape { id: ShapeId(42), ..Default::default() }]);
        for build in ["bldP", "bldGraphic"] {
            for target in ["42", "99", "invalid"] {
                let raw = format!(
                    r#"<p:timing xmlns:p="{NS_P}"><p:tnLst><p:spTgt spid="42"/></p:tnLst><p:bldLst><p:{build} spid="{target}"/></p:bldLst></p:timing>"#
                );
                let mut w = W::new();
                kept_timing(&mut w, Some(&raw), &ids);
                let out = String::from_utf8(w.finish()).expect("XML");
                assert_eq!(out.contains("<p:timing"), target == "42", "{build}: {target}");
                if target == "42" {
                    assert!(out.ends_with(&raw), "kept XML must be unchanged");
                }
            }
        }
    }

    #[test]
    fn extension_namespaces_are_available_on_the_part_root() {
        let raw = format!(
            r#"<p:timing xmlns:p="{NS_P}" xmlns:mc="{NS_MC}" xmlns:p14="{NS_P14}"><mc:AlternateContent><mc:Choice Requires="p14"><p14:test/></mc:Choice></mc:AlternateContent></p:timing>"#
        );
        let attrs = kept_namespaces(Some(&raw));
        let mut w = W::new();
        w.empty_attrs("p:sldLayout", &attrs);
        let doc = crate::xml::parse(&w.finish()).expect("XML");
        let ns = doc.ns_decls();
        assert!(ns.contains(&("xmlns:p14".into(), NS_P14.into())));
        assert!(ns.contains(&("xmlns:mc".into(), NS_MC.into())));
        assert!(!ns.iter().any(|(k, _)| k == "xmlns:p"));
    }
}
