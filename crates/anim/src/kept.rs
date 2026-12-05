//! Playback of an effect from the behaviours kept from its file (ECMA-376 Part 1 §19.5), for effects
//! DeckCraft has no native model of. The behaviour list (`Animation::kept`, the effect node's
//! `p:childTnLst`) is parsed once when the timeline is built into [`KeptPlay`]; each frame only
//! evaluates it.

use deckcraft_model::{AnimClass, Rgba};

use crate::AnimState;
use crate::easing::ease;
use crate::effects::EffectSpec;
use crate::kept_fmla::{Base, Expr, Var};
use crate::path::MotionPath;

/// Most XML elements read from one behaviour list.
const MAX_NODES: usize = 4096;
/// Deepest element nesting read.
const MAX_DEPTH: usize = 48;
/// Most keyframes kept for one `p:anim`.
const MAX_KEYS: usize = 256;
/// Longest behaviour time considered (ms): ten minutes.
const MAX_MS: f64 = 600_000.0;

/// A small element tree: local names, attributes and text.
#[derive(Debug, Default)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    text: String,
    kids: Vec<El>,
}

impl El {
    fn attr(&self, n: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str())
    }
    fn kid(&self, n: &str) -> Option<&El> {
        self.kids.iter().find(|k| k.name == n)
    }
    fn path(&self, names: &[&str]) -> Option<&El> {
        names.iter().try_fold(self, |e, n| e.kid(n))
    }
}

fn local(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    match s.rsplit_once(':') {
        Some((_, l)) => l.to_string(),
        None => s.into_owned(),
    }
}

fn read_tree(xml: &str) -> Option<El> {
    use quick_xml::events::{BytesStart, Event};
    let mut reader = quick_xml::Reader::from_str(xml);
    {
        let c = reader.config_mut();
        c.check_end_names = false;
        c.allow_unmatched_ends = true;
    }
    let start = |b: &BytesStart, reader: &quick_xml::Reader<&[u8]>| -> El {
        let mut attrs = vec![];
        for a in b.attributes().with_checks(false).flatten() {
            let v = a
                .decoded_and_normalized_value(quick_xml::XmlVersion::Implicit1_0, reader.decoder())
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| String::from_utf8_lossy(&a.value).into_owned());
            attrs.push((local(a.key.as_ref()), v));
        }
        El { name: local(b.name().as_ref()), attrs, ..Default::default() }
    };
    let mut stack: Vec<El> = vec![];
    let mut nodes = 0usize;
    loop {
        match reader.read_event() {
            Ok(Event::Start(b)) => {
                nodes += 1;
                if nodes > MAX_NODES || stack.len() >= MAX_DEPTH {
                    return None;
                }
                stack.push(start(&b, &reader));
            }
            Ok(Event::Empty(b)) => {
                nodes += 1;
                if nodes > MAX_NODES {
                    return None;
                }
                let el = start(&b, &reader);
                match stack.last_mut() {
                    Some(p) => p.kids.push(el),
                    None => return Some(el),
                }
            }
            Ok(Event::End(_)) => {
                let el = stack.pop()?;
                match stack.last_mut() {
                    Some(p) => p.kids.push(el),
                    None => return Some(el),
                }
            }
            Ok(Event::Text(t)) => {
                if let Some(p) = stack.last_mut() {
                    p.text.push_str(&t.decode().map(|c| c.into_owned()).unwrap_or_default());
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

/// When one behaviour plays inside its effect (ms from the effect's start, natural length).
#[derive(Clone, Copy, Debug)]
struct Timing {
    begin: f64,
    dur: f64,
    repeat: f64,
    auto_rev: bool,
    accel: f64,
    decel: f64,
    hold: bool,
}

impl Timing {
    fn read(ctn: Option<&El>, offset: f64) -> Timing {
        let num = |n: &str| ctn.and_then(|c| c.attr(n)).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite());
        let delay = ctn
            .and_then(|c| c.kid("stCondLst"))
            .and_then(|l| l.kids.iter().filter(|c| c.name == "cond").find_map(|c| c.attr("delay")?.trim().parse::<f64>().ok()))
            .filter(|v| v.is_finite())
            .unwrap_or(0.0);
        let flag = |n: &str| ctn.and_then(|c| c.attr(n)).is_some_and(|v| v == "1" || v == "true");
        Timing {
            begin: (offset + delay).clamp(0.0, MAX_MS),
            dur: num("dur").unwrap_or(0.0).clamp(0.0, MAX_MS),
            repeat: num("repeatCount").map_or(1.0, |r| r / 1000.0).clamp(0.0, 1000.0),
            auto_rev: flag("autoRev"),
            accel: num("accel").map_or(0.0, |a| a / 100_000.0),
            decel: num("decel").map_or(0.0, |a| a / 100_000.0),
            hold: ctn.and_then(|c| c.attr("fill")) == Some("hold"),
        }
    }

    fn one(&self) -> f64 {
        self.dur * if self.auto_rev { 2.0 } else { 1.0 }
    }

    fn end(&self) -> f64 {
        (self.begin + self.one() * self.repeat).min(MAX_MS)
    }

    /// Eased progress at effect time `t` (ms): `None` before the behaviour begins, and after it ends
    /// unless it holds.
    fn progress(&self, t: f64) -> Option<f64> {
        if t.is_nan() || t < self.begin {
            return None;
        }
        let local = t - self.begin;
        let raw = if self.dur <= 0.0 || local >= self.one() * self.repeat {
            if !self.hold {
                return None;
            }
            match (self.auto_rev, self.repeat.fract()) {
                (true, _) => 0.0,
                (false, f) if f > 0.0 => f,
                _ => 1.0,
            }
        } else {
            let c = local % self.one();
            if c > self.dur { 2.0 - c / self.dur } else { c / self.dur }
        };
        Some(ease(raw, self.accel, self.decel, 0.0))
    }
}

/// An animated property of `p:anim`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attr {
    Prop(Var),
    Opacity,
}

#[derive(Clone, Debug)]
struct Key {
    tm: f64,
    val: Expr,
    fmla: Option<Expr>,
}

#[derive(Clone, Debug)]
enum Kind {
    Visible(bool),
    /// An `animEffect` filter played through the native reveal of `spec`.
    Filter {
        spec: Box<EffectSpec>,
        out: bool,
    },
    Anim {
        attr: Attr,
        keys: Vec<Key>,
        discrete: bool,
        sum: bool,
    },
    Scale {
        from: (f64, f64),
        to: (f64, f64),
    },
    Rot {
        from: f64,
        to: f64,
    },
    Motion(MotionPath),
    Color(Rgba),
}

#[derive(Clone, Debug)]
struct Behaviour {
    timing: Timing,
    kind: Kind,
}

/// A parsed kept behaviour list.
#[derive(Clone, Debug)]
pub(crate) struct KeptPlay {
    items: Vec<Behaviour>,
    /// Natural length of the effect (ms): the latest behaviour end.
    length: f64,
    /// An entrance that sets its shape visible starts hidden.
    starts_hidden: bool,
    base: Base,
}

/// The native effect (id, option) that draws `filter` (ECMA-376 §19.5.29 `filter` values).
fn filter_effect(filter: &str) -> (&'static str, String) {
    let f = filter.trim();
    let (name, arg) = match f.split_once('(') {
        Some((n, a)) => (n.trim(), a.trim_end_matches(')').trim()),
        None => (f, ""),
    };
    let dir = |s: &str| s.to_string();
    match (name, arg) {
        ("dissolve", _) => ("dissolve", String::new()),
        ("wipe", "down") => ("wipe", dir("t")),
        ("wipe", "up") => ("wipe", dir("b")),
        ("wipe", "right") => ("wipe", dir("l")),
        ("wipe", "left") => ("wipe", dir("r")),
        ("barn", a) => {
            let axis = if a.ends_with("Horizontal") { "horz" } else { "vert" };
            let io = if a.starts_with("out") { "Out" } else { "In" };
            ("split", format!("{axis}{io}"))
        }
        ("box", a) => ("box", dir(a)),
        ("circle", a) => ("circle", dir(a)),
        ("diamond", a) => ("diamond", dir(a)),
        ("plus", a) => ("shape", format!("plus{}", if a == "in" { "In" } else { "Out" })),
        ("wheel", a) => ("wheel", dir(a)),
        ("blinds", a) => ("blinds", dir(if a == "vertical" { "vert" } else { "horz" })),
        ("checkerboard", a) => ("checkerboard", dir(if a == "down" { "down" } else { "across" })),
        ("randombar", a) => ("randomBars", dir(if a == "vertical" { "vert" } else { "horz" })),
        ("strips", a) => (
            "strips",
            dir(match a {
                "upLeft" => "lu",
                "upRight" => "ru",
                "downLeft" => "ld",
                _ => "rd",
            }),
        ),
        ("slide", a) => (
            "peek",
            dir(match a {
                "fromTop" => "t",
                "fromLeft" => "l",
                "fromRight" => "r",
                _ => "b",
            }),
        ),
        // Fade, Wedge and anything else: a fade.
        _ => ("fade", String::new()),
    }
}

fn attr_names(cbhvr: Option<&El>) -> Vec<&str> {
    cbhvr
        .and_then(|c| c.kid("attrNameLst"))
        .map(|l| l.kids.iter().filter(|k| k.name == "attrName").map(|k| k.text.trim()).collect())
        .unwrap_or_default()
}

/// A value element (`p:val`, `p:to`, `p:from`…): its string formula or number.
fn value(el: &El) -> Option<Expr> {
    el.kids.iter().find_map(|k| match k.name.as_str() {
        "strVal" => Expr::parse(k.attr("val")?),
        "fltVal" | "intVal" => k.attr("val")?.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map(Expr::Num),
        _ => None,
    })
}

fn pct(el: Option<&El>, n: &str) -> Option<f64> {
    el?.attr(n)?.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v / 100_000.0)
}

impl KeptPlay {
    /// Parse a kept behaviour list for the effect `spec`; `None` when nothing in it can be played.
    pub fn parse(xml: &str, spec: &EffectSpec) -> Option<KeptPlay> {
        let root = read_tree(xml)?;
        let (sw, sh) = (spec.slide_w, spec.slide_h);
        let xf = spec.xf;
        let frac = |v: f64, d: f64| if d > 0.0 { v / d } else { 0.0 };
        let base = Base { x: frac(xf.x + xf.w / 2.0, sw), y: frac(xf.y + xf.h / 2.0, sh), w: frac(xf.w, sw), h: frac(xf.h, sh), r: xf.rot };
        let mut items = vec![];
        collect(&root, 0.0, spec, &mut items, 0);
        items.sort_by(|a, b| a.timing.begin.total_cmp(&b.timing.begin));
        if !items.iter().any(|b| !matches!(b.kind, Kind::Visible(_))) {
            return None;
        }
        let length = items.iter().map(|b| b.timing.end()).fold(0.0, f64::max);
        let starts_hidden = spec.class == AnimClass::Entrance && items.iter().any(|b| matches!(b.kind, Kind::Visible(true)));
        Some(KeptPlay { items, length, starts_hidden, base })
    }

    /// The state at (eased) effect progress `p` (0..1); `cur` is the shape's current colour.
    pub fn state(&self, spec: &EffectSpec, p: f64, cur: Rgba) -> AnimState {
        let t = crate::clampf(p, 0.0, 1.0, 0.0) * self.length;
        let base = &self.base;
        let mut st = AnimState::default();
        let mut visible = !self.starts_hidden;
        // Property values set by `p:anim`: x, y, w, h, r, opacity. A later behaviour replaces an
        // earlier one's value unless it is additive.
        let mut vals: [Option<f64>; 6] = [None; 6];
        for b in &self.items {
            if let Kind::Visible(v) = b.kind {
                // A set holds from its begin time.
                if t >= b.timing.begin {
                    visible = v;
                }
                continue;
            }
            let Some(e) = b.timing.progress(t) else { continue };
            match &b.kind {
                Kind::Visible(_) => {}
                Kind::Filter { spec, out } => {
                    let f = if *out { spec.entrance(1.0 - e, true) } else { spec.entrance(e, false) };
                    st = st.compose(&f);
                }
                Kind::Anim { attr, keys, discrete, sum } => {
                    let (i, own) = match attr {
                        Attr::Prop(Var::X) => (0, base.x),
                        Attr::Prop(Var::Y) => (1, base.y),
                        Attr::Prop(Var::W) => (2, base.w),
                        Attr::Prop(Var::H) => (3, base.h),
                        Attr::Prop(Var::R) => (4, base.r),
                        Attr::Opacity => (5, 1.0),
                    };
                    let v = keyframes(keys, *discrete, e, base);
                    if let Some(slot) = vals.get_mut(i) {
                        *slot = Some(if *sum { slot.unwrap_or(own) + v } else { v });
                    }
                }
                Kind::Scale { from, to } => {
                    st.scale_x *= from.0 + (to.0 - from.0) * e;
                    st.scale_y *= from.1 + (to.1 - from.1) * e;
                }
                Kind::Rot { from, to } => st.rotate += from + (to - from) * e,
                Kind::Motion(mp) => {
                    let (fx, fy) = mp.at(e);
                    st.offset_x += fx * spec.slide_w;
                    st.offset_y += fy * spec.slide_h;
                }
                Kind::Color(c) => st.tint = Some(cur.lerp(*c, e)),
            }
        }
        let ratio = |v: f64, b: f64| if b > 0.0 { v / b } else { 1.0 };
        let [x, y, w, h, r, o] = vals;
        if let Some(x) = x {
            st.offset_x += (x - base.x) * spec.slide_w;
        }
        if let Some(y) = y {
            st.offset_y += (y - base.y) * spec.slide_h;
        }
        if let Some(w) = w {
            st.scale_x *= ratio(w, base.w);
        }
        if let Some(h) = h {
            st.scale_y *= ratio(h, base.h);
        }
        if let Some(r) = r {
            st.rotate += r - base.r;
        }
        if let Some(o) = o {
            st.opacity *= o;
        }
        st.visible = st.visible && visible;
        st
    }
}

/// The value of keyframes `keys` at progress `e`.
fn keyframes(keys: &[Key], discrete: bool, e: f64, base: &Base) -> f64 {
    let n = keys.len();
    let i = keys.iter().rposition(|k| k.tm <= e).unwrap_or(0);
    let Some(k) = keys.get(i) else { return 0.0 };
    let v = k.val.eval(base, 0.0);
    let dollar = match keys.get(i + 1) {
        Some(next) if !discrete && i + 1 < n && e >= k.tm && next.tm > k.tm => {
            let f = ((e - k.tm) / (next.tm - k.tm)).clamp(0.0, 1.0);
            v + (next.val.eval(base, 0.0) - v) * f
        }
        _ => v,
    };
    match &k.fmla {
        Some(f) => f.eval(base, dollar),
        None => dollar,
    }
}

fn collect(el: &El, offset: f64, spec: &EffectSpec, out: &mut Vec<Behaviour>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    for k in &el.kids {
        match k.name.as_str() {
            "par" | "seq" => {
                let ctn = k.kid("cTn");
                let t = Timing::read(ctn, offset);
                if let Some(list) = ctn.and_then(|c| c.kid("childTnLst")) {
                    collect(list, t.begin, spec, out, depth + 1);
                }
            }
            "childTnLst" => collect(k, offset, spec, out, depth + 1),
            _ => {
                if let Some(b) = behaviour(k, offset, spec) {
                    out.push(b);
                }
            }
        }
    }
}

/// One behaviour element, or `None` when it is not one this player supports.
fn behaviour(el: &El, offset: f64, spec: &EffectSpec) -> Option<Behaviour> {
    let cbhvr = el.kid("cBhvr");
    let timing = Timing::read(cbhvr.and_then(|c| c.kid("cTn")), offset);
    let names = attr_names(cbhvr);
    let kind = match el.name.as_str() {
        "set" => {
            if !names.iter().any(|n| crate::attr_name_is(n, "style.visibility")) {
                return None;
            }
            let v = el.path(&["to", "strVal"])?.attr("val")?;
            Kind::Visible(v == "visible")
        }
        "animEffect" => {
            let (effect, option) = filter_effect(el.attr("filter").unwrap_or("fade"));
            let fspec = EffectSpec {
                effect: effect.to_string(),
                option,
                accel: 0.0,
                decel: 0.0,
                bounce: 0.0,
                path: None,
                kept: None,
                class: AnimClass::Entrance,
                ..spec.clone()
            };
            Kind::Filter { spec: Box::new(fspec), out: el.attr("transition") == Some("out") }
        }
        "anim" => {
            let attr = names.iter().find_map(|n| {
                let is = |c: &str| crate::attr_name_is(n, c);
                if is("ppt_x") {
                    Some(Attr::Prop(Var::X))
                } else if is("ppt_y") {
                    Some(Attr::Prop(Var::Y))
                } else if is("ppt_w") {
                    Some(Attr::Prop(Var::W))
                } else if is("ppt_h") {
                    Some(Attr::Prop(Var::H))
                } else if is("r") || is("style.rotation") {
                    Some(Attr::Prop(Var::R))
                } else if is("style.opacity") {
                    Some(Attr::Opacity)
                } else {
                    None
                }
            })?;
            let own = match attr {
                Attr::Prop(v) => Expr::Var(v),
                Attr::Opacity => Expr::Num(1.0),
            };
            let mut keys = anim_keys(el);
            if keys.is_empty() {
                let parse = |n: &str| el.attr(n).and_then(Expr::parse);
                let from = parse("from").unwrap_or(own);
                let to = match (parse("to"), parse("by")) {
                    (Some(to), _) => to,
                    (None, Some(by)) => Expr::add(from.clone(), by),
                    (None, None) => return None,
                };
                keys = vec![Key { tm: 0.0, val: from, fmla: None }, Key { tm: 1.0, val: to, fmla: None }];
            }
            let discrete = el.attr("calcmode") == Some("discrete");
            let sum = cbhvr.and_then(|c| c.attr("additive")) == Some("sum");
            Kind::Anim { attr, keys, discrete, sum }
        }
        "animScale" => {
            let get = |n: &str| el.kid(n);
            let xy = |e: Option<&El>| Some((pct(e, "x")?, pct(e, "y")?));
            let from = xy(get("from")).unwrap_or((1.0, 1.0));
            let to = match (xy(get("to")), xy(get("by"))) {
                (Some(to), _) => to,
                (None, Some(by)) => (from.0 * by.0, from.1 * by.1),
                (None, None) => return None,
            };
            Kind::Scale { from, to }
        }
        "animRot" => {
            let deg = |n: &str| el.attr(n)?.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v / 60_000.0);
            let from = deg("from").map_or(0.0, |f| f - spec.xf.rot);
            let to = match (deg("to"), deg("by")) {
                (Some(to), _) => to - spec.xf.rot,
                (None, Some(by)) => from + by,
                (None, None) => return None,
            };
            Kind::Rot { from, to }
        }
        "animMotion" => {
            let path = el.attr("path")?;
            if path.trim().is_empty() {
                return None;
            }
            Kind::Motion(MotionPath::parse(path))
        }
        "animClr" => {
            let to = el.kid("to");
            let srgb = to.and_then(|t| t.kid("srgbClr")).and_then(|c| c.attr("val")).and_then(Rgba::from_hex);
            Kind::Color(srgb.or(spec.color)?)
        }
        _ => return None,
    };
    Some(Behaviour { timing, kind })
}

/// The `p:tavLst` keyframes of a `p:anim` (`tm` in 1/1000 %; missing times spread evenly).
fn anim_keys(el: &El) -> Vec<Key> {
    let Some(list) = el.kid("tavLst") else { return vec![] };
    let tavs: Vec<&El> = list.kids.iter().filter(|k| k.name == "tav").take(MAX_KEYS).collect();
    let n = tavs.len();
    let mut keys = vec![];
    for (i, tav) in tavs.into_iter().enumerate() {
        let even = if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 };
        let tm = tav.attr("tm").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).map_or(even, |v| v / 100_000.0);
        let Some(val) = tav.kid("val").and_then(value) else { return vec![] };
        let fmla = tav.attr("fmla").filter(|f| !f.trim().is_empty()).and_then(Expr::parse);
        keys.push(Key { tm: tm.clamp(0.0, 1.0), val, fmla });
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> EffectSpec {
        EffectSpec {
            class: AnimClass::Entrance,
            effect: "x".into(),
            option: String::new(),
            accel: 0.0,
            decel: 0.0,
            bounce: 0.0,
            amount: None,
            color: None,
            path: None,
            kept: None,
            has_text: false,
            grays_own_fill: false,
            xf: deckcraft_model::Xfrm::new(100.0, 100.0, 200.0, 100.0),
            slide_w: 960.0,
            slide_h: 540.0,
        }
    }

    #[test]
    fn hostile_lists_never_panic() {
        let deep = format!("{}{}", "<p:par><p:cTn><p:childTnLst>".repeat(200), "</p:childTnLst></p:cTn></p:par>".repeat(200));
        let cases = [
            String::new(),
            "<".into(),
            "<a><b></a>".into(),
            deep,
            r#"<l><anim><cBhvr><cTn dur="NaN" repeatCount="1e308" accel="-5"/><attrNameLst><attrName>ppt_x</attrName></attrNameLst></cBhvr><tavLst><tav tm="x"><val><strVal val="1/0"/></val></tav></tavLst></anim></l>"#.into(),
            r#"<l><animScale><cBhvr><cTn dur="99999999999"/></cBhvr><by x="inf" y="1"/></animScale><animEffect filter="wheel(" /></l>"#.into(),
        ];
        for xml in &cases {
            if let Some(k) = KeptPlay::parse(xml, &spec()) {
                for p in [0.0, 0.3, 1.0, f64::NAN] {
                    let _ = k.state(&spec(), p, Rgba::rgb(0, 0, 0)).sanitized();
                }
            }
        }
    }

    #[test]
    fn a_held_anim_is_replaced_by_a_later_one() {
        let anim = |delay: u32, from: &str, to: &str| {
            format!(
                r#"<anim><cBhvr><cTn dur="500" fill="hold"><stCondLst><cond delay="{delay}"/></stCondLst></cTn><attrNameLst><attrName>ppt_y</attrName></attrNameLst></cBhvr><tavLst><tav tm="0"><val><strVal val="{from}"/></val></tav><tav tm="100000"><val><strVal val="{to}"/></val></tav></tavLst></anim>"#
            )
        };
        let xml = format!("<l>{}{}</l>", anim(0, "#ppt_y", "#ppt_y-0.1"), anim(500, "#ppt_y-0.1", "#ppt_y"));
        let k = KeptPlay::parse(&xml, &spec()).expect("parses");
        let s = k.state(&spec(), 1.0, Rgba::rgb(0, 0, 0));
        assert!(s.offset_y.abs() < 1e-9, "the second anim brings it back: {}", s.offset_y);
        let mid = k.state(&spec(), 0.5, Rgba::rgb(0, 0, 0));
        assert!(mid.offset_y < -50.0, "up at the half-way point: {}", mid.offset_y);
    }
}

#[cfg(test)]
#[path = "tests_attr_case.rs"]
mod tests_attr_case;
