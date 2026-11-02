//! InkML 1.0 (W3C, namespace `http://www.w3.org/2003/InkML`) → ink strokes in slide points.
//!
//! PowerPoint keeps Draw-tab ink as a `p:contentPart` pointing at an `inkml:ink` part. Each
//! `inkml:trace` is one stroke; its points are written in the channel order of the context's
//! `inkml:traceFormat`, with the difference prefixes of InkML §3.2.1.1.

use deckcraft_model::{InkStroke, Rgba, Xfrm};

use crate::xml::{self, El};

/// Most traces read from one part.
const MAX_TRACES: usize = 100_000;
/// Most points read from one part, over all its traces.
const MAX_POINTS: usize = 2_000_000;
/// EMU per point.
const EMU_PT: f64 = 12_700.0;
/// Points per centimetre.
const PT_CM: f64 = 72.0 / 2.54;

/// The strokes of an InkML part, placed in `frame` (the content part's `p14:xfrm`, in points).
/// `None` when the part is not InkML or has no points.
pub fn strokes(bytes: &[u8], frame: Option<Xfrm>) -> Option<Vec<InkStroke>> {
    let doc = xml::parse(bytes).ok()?;
    let root = &doc.root;
    if !root.is("ink") {
        return None;
    }
    let mut defs = Defs::default();
    collect(root, &mut defs, 0);
    let mut traces = vec![];
    let mut total = 0usize;
    // Tolerance (EMU) when matching the frame: one X unit.
    let mut unit = None;
    for t in &defs.traces {
        if traces.len() >= MAX_TRACES || total >= MAX_POINTS {
            log::warn!("pptx: ink part too large; the rest is left out");
            break;
        }
        let ctx = context(&defs, t.attr("contextRef"));
        let brush = t
            .attr("brushRef")
            .or(ctx.brush_ref.as_deref())
            .and_then(|r| defs.brushes.iter().find(|b| b.attr("id") == Some(r.trim_start_matches('#'))))
            .or_else(|| defs.brushes.first())
            .map(|b| brush(b))
            .unwrap_or_default();
        unit = unit.or_else(|| ctx.channels.iter().find(|c| c.name == "X").map(|c| c.scale).filter(|u| u.is_finite() && *u > 0.0));
        let pts = trace_points(&t.text(), &ctx, &brush, MAX_POINTS - total);
        total += pts.len();
        traces.push((pts, brush));
    }
    // Raw points are in EMU from here; the frame is their bounding box.
    let mut it = traces.iter().flat_map(|(p, _)| p.iter());
    let first = it.next()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
    for p in it {
        x0 = x0.min(p.0);
        y0 = y0.min(p.1);
        x1 = x1.max(p.0);
        y1 = y1.max(p.1);
    }
    let unit = unit.unwrap_or(360.0);
    let (ox, oy, sx, sy) = match frame.filter(|f| f.is_finite()) {
        Some(f) => {
            let fit = |extent_pt: f64, span_emu: f64| {
                if span_emu > 0.0 && (extent_pt * EMU_PT - span_emu).abs() > unit && extent_pt > 0.0 { extent_pt / span_emu } else { 1.0 / EMU_PT }
            };
            (f.x, f.y, fit(f.w, x1 - x0), fit(f.h, y1 - y0))
        }
        None => (x0 / EMU_PT, y0 / EMU_PT, 1.0 / EMU_PT, 1.0 / EMU_PT),
    };
    let out: Vec<InkStroke> = traces
        .into_iter()
        .filter(|(p, _)| !p.is_empty())
        .map(|(p, b)| InkStroke {
            points: p.into_iter().map(|(x, y, f)| (ox + (x - x0) * sx, oy + (y - y0) * sy, f)).collect(),
            color: b.color,
            width: b.width,
            highlighter: b.highlighter,
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

#[derive(Default)]
struct Defs<'a> {
    contexts: Vec<&'a El>,
    sources: Vec<&'a El>,
    formats: Vec<&'a El>,
    brushes: Vec<&'a El>,
    traces: Vec<&'a El>,
}

fn collect<'a>(e: &'a El, d: &mut Defs<'a>, depth: usize) {
    if depth > 32 {
        return;
    }
    for c in e.elements() {
        match c.local() {
            "context" => d.contexts.push(c),
            "inkSource" => d.sources.push(c),
            "traceFormat" => d.formats.push(c),
            "brush" => d.brushes.push(c),
            "trace" => {
                d.traces.push(c);
                continue;
            }
            "annotationXML" | "annotation" => continue,
            _ => {}
        }
        collect(c, d, depth + 1);
    }
}

/// One channel of a trace format.
struct Channel {
    name: String,
    /// EMU per unit (X and Y), or the full-scale value (F).
    scale: f64,
}

#[derive(Default)]
struct Ctx {
    channels: Vec<Channel>,
    brush_ref: Option<String>,
}

fn by_id<'a>(list: &[&'a El], r: Option<&str>) -> Option<&'a El> {
    let r = r?.trim_start_matches('#');
    list.iter().copied().find(|e| e.attr("id") == Some(r))
}

fn context(d: &Defs, r: Option<&str>) -> Ctx {
    let ctx = by_id(&d.contexts, r).or_else(|| if r.is_none() { d.contexts.first().copied() } else { None });
    let source = ctx.and_then(|c| c.child("inkSource").or_else(|| by_id(&d.sources, c.attr("inkSourceRef"))));
    let format = ctx
        .and_then(|c| c.child("traceFormat").or_else(|| by_id(&d.formats, c.attr("traceFormatRef"))))
        .or_else(|| source.and_then(|s| s.child("traceFormat")))
        .or_else(|| d.formats.first().copied());
    let props: Vec<&El> =
        source.and_then(|s| s.child("channelProperties")).map(|p| p.children_named("channelProperty").collect()).unwrap_or_default();
    let mut channels = vec![];
    if let Some(f) = format {
        for c in f.children_named("channel").take(64) {
            let name = c.attr("name").unwrap_or("").to_string();
            let scale = if name == "F" {
                c.f64("max").filter(|m| m.is_finite() && *m > 0.0).unwrap_or(32_767.0)
            } else {
                let res = props.iter().find(|p| p.attr("channel") == Some(name.as_str()) && p.attr("name") == Some("resolution"));
                let value = res.and_then(|p| p.f64("value")).filter(|v| v.is_finite() && *v > 0.0);
                let units =
                    res.and_then(|p| p.attr("units")).map(|u| u.trim_start_matches("1/").to_string()).or_else(|| c.attr("units").map(str::to_string));
                match (value, emu_per(units.as_deref().unwrap_or("cm"))) {
                    (Some(v), Some(e)) => e / v,
                    _ => 360.0,
                }
            };
            channels.push(Channel { name, scale });
        }
    }
    if !channels.iter().any(|c| c.name == "X") || !channels.iter().any(|c| c.name == "Y") {
        channels = vec![Channel { name: "X".into(), scale: 360.0 }, Channel { name: "Y".into(), scale: 360.0 }];
    }
    Ctx { channels, brush_ref: ctx.and_then(|c| c.attr("brushRef")).map(str::to_string) }
}

fn emu_per(units: &str) -> Option<f64> {
    match units {
        "cm" => Some(360_000.0),
        "mm" => Some(36_000.0),
        "in" => Some(914_400.0),
        "pt" => Some(EMU_PT),
        "m" => Some(36_000_000.0),
        _ => None,
    }
}

struct Brush {
    width: f64,
    color: Rgba,
    highlighter: bool,
    ignore_pressure: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Brush { width: 0.0353 * PT_CM, color: Rgba::BLACK, highlighter: false, ignore_pressure: false }
    }
}

fn brush(b: &El) -> Brush {
    let mut out = Brush::default();
    let mut transparency = 0u8;
    let mut rect = false;
    for p in b.children_named("brushProperty") {
        let v = p.attr("value").unwrap_or("").trim();
        match p.attr("name").unwrap_or("") {
            "width" => {
                let per_pt = match p.attr("units").unwrap_or("cm") {
                    "mm" => PT_CM / 10.0,
                    "in" => 72.0,
                    "pt" => 1.0,
                    _ => PT_CM,
                };
                if let Some(w) = v.parse::<f64>().ok().filter(|w| w.is_finite() && *w >= 0.0) {
                    out.width = (w * per_pt).min(1_000.0);
                }
            }
            "color" => {
                if let Some(c) = hex(v) {
                    out.color = c;
                }
            }
            "transparency" => transparency = v.parse::<f64>().ok().filter(|t| t.is_finite()).map(|t| t.clamp(0.0, 255.0) as u8).unwrap_or(0),
            "tip" => rect = v.eq_ignore_ascii_case("rectangle"),
            "ignorePressure" => out.ignore_pressure = v == "1" || v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    out.color.a = 255 - transparency;
    out.highlighter = rect && transparency > 0;
    out
}

fn hex(v: &str) -> Option<Rgba> {
    let h = v.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some(Rgba::rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Explicit,
    First,
    Second,
}

/// One value of a point, with the difference prefix written before it, if any.
enum Tok {
    Value(Option<Mode>, f64),
    /// `?` or `*`: the channel keeps its last value.
    Same(Option<Mode>),
    Comma,
}

fn tokens(s: &str) -> Vec<Tok> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut mode = None;
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        match c {
            b',' => {
                out.push(Tok::Comma);
                mode = None;
                i += 1;
            }
            b'!' => {
                mode = Some(Mode::Explicit);
                i += 1;
            }
            b'\'' => {
                mode = Some(Mode::First);
                i += 1;
            }
            b'"' => {
                mode = Some(Mode::Second);
                i += 1;
            }
            b'?' | b'*' => {
                out.push(Tok::Same(mode.take()));
                i += 1;
            }
            b'T' | b'F' => {
                out.push(Tok::Value(mode.take(), if c == b'T' { 1.0 } else { 0.0 }));
                i += 1;
            }
            b'-' | b'.' | b'0'..=b'9' => {
                let start = i;
                let mut dot = false;
                if c == b'-' {
                    i += 1;
                }
                while let Some(&d) = b.get(i) {
                    match d {
                        b'0'..=b'9' => i += 1,
                        b'.' if !dot => {
                            dot = true;
                            i += 1;
                        }
                        b'e' | b'E' if i > start => {
                            i += 1;
                            if matches!(b.get(i), Some(b'-' | b'+')) {
                                i += 1;
                            }
                        }
                        _ => break,
                    }
                }
                let v = s.get(start..i).and_then(|t| t.parse::<f64>().ok()).filter(|v| v.is_finite());
                match v {
                    Some(v) => out.push(Tok::Value(mode.take(), v)),
                    None => mode = None,
                }
                if i == start {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// Per-channel decoding state.
#[derive(Clone, Copy)]
struct Chan {
    mode: Mode,
    value: Option<f64>,
    velocity: f64,
}

/// Points of one trace: (X, Y in EMU, pressure 0..=1).
fn trace_points(text: &str, ctx: &Ctx, brush: &Brush, limit: usize) -> Vec<(f64, f64, f32)> {
    let n = ctx.channels.len();
    let xi = ctx.channels.iter().position(|c| c.name == "X").unwrap_or(0);
    let yi = ctx.channels.iter().position(|c| c.name == "Y").unwrap_or(1);
    let fi = ctx.channels.iter().position(|c| c.name == "F");
    let mut st = vec![Chan { mode: Mode::Explicit, value: None, velocity: 0.0 }; n];
    let mut out = vec![];
    let mut k = 0usize;
    let point = |st: &[Chan], out: &mut Vec<(f64, f64, f32)>| {
        let get = |i: usize| st.get(i).and_then(|c| c.value);
        let scale = |i: usize| ctx.channels.get(i).map(|c| c.scale).unwrap_or(360.0);
        let (Some(x), Some(y)) = (get(xi), get(yi)) else { return };
        let f = match fi {
            Some(i) if !brush.ignore_pressure => get(i).map(|v| (v / scale(i)).clamp(0.0, 1.0) as f32).unwrap_or(1.0),
            _ => 1.0,
        };
        let p = (x * scale(xi), y * scale(yi), f);
        if p.0.is_finite() && p.1.is_finite() {
            out.push(p);
        }
    };
    for t in tokens(text) {
        if out.len() >= limit {
            break;
        }
        let (m, v) = match t {
            Tok::Comma => {
                if k > 0 {
                    point(&st, &mut out);
                }
                k = 0;
                continue;
            }
            Tok::Value(m, v) => (m, Some(v)),
            Tok::Same(m) => (m, None),
        };
        if let Some(c) = st.get_mut(k) {
            if let Some(m) = m {
                c.mode = m;
            }
            let prev = c.value;
            let next = match (v, c.mode, prev) {
                (None, ..) => prev,
                (Some(v), Mode::Explicit, _) | (Some(v), _, None) => Some(v),
                (Some(v), Mode::First, Some(p)) => Some(p + v),
                (Some(v), Mode::Second, Some(p)) => Some(p + c.velocity + v),
            };
            c.velocity = match (prev, next) {
                (Some(p), Some(n)) => n - p,
                _ => 0.0,
            };
            c.value = next;
        }
        k += 1;
    }
    if k > 0 && out.len() < limit {
        point(&st, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xy(text: &str) -> Vec<(f64, f64)> {
        let ctx = Ctx { channels: vec![Channel { name: "X".into(), scale: 1.0 }, Channel { name: "Y".into(), scale: 1.0 }], brush_ref: None };
        trace_points(text, &ctx, &Brush::default(), usize::MAX).into_iter().map(|p| (p.0, p.1)).collect()
    }

    #[test]
    fn explicit_points() {
        assert_eq!(xy("10 20, 30 40"), vec![(10.0, 20.0), (30.0, 40.0)]);
    }

    #[test]
    fn first_and_second_differences_persist_per_channel() {
        // 100,200 → '5 '-3 → 105,197 → "1 "0 → velocity 6,-3 → 111,194 → (still second) 0 0 → 117,191.
        assert_eq!(xy("100 200,'5'-3,\"1\"0,0 0"), vec![(100.0, 200.0), (105.0, 197.0), (111.0, 194.0), (117.0, 191.0)]);
        // `!` returns that channel (only) to explicit values.
        assert_eq!(xy("1 1,'1'1,!7 8,!7!8"), vec![(1.0, 1.0), (2.0, 2.0), (7.0, 10.0), (7.0, 8.0)]);
    }

    #[test]
    fn abbreviated_numbers() {
        // `-` and a second `.` start a new number.
        assert_eq!(xy("1.5.5,3-4"), vec![(1.5, 0.5), (3.0, -4.0)]);
    }

    #[test]
    fn garbage_does_not_crash() {
        let _ = xy("'''\"\"!!,,,--..e-e+ ?*?* 1e999 -");
        assert!(strokes(b"<inkml:ink xmlns:inkml='http://www.w3.org/2003/InkML'/>", None).is_none());
        assert!(strokes(b"not xml", None).is_none());
    }

    #[test]
    fn pressure_and_highlighter() {
        let ink = br##"<ink><definitions><context xml:id="c"><inkSource><traceFormat><channel name="X"/><channel name="Y"/><channel name="F" max="100"/></traceFormat></inkSource></context><brush xml:id="b"><brushProperty name="color" value="#FFFF00"/><brushProperty name="tip" value="rectangle"/><brushProperty name="transparency" value="127"/></brush></definitions><trace contextRef="#c">0 0 50, 1000 0 100</trace></ink>"##;
        let s = strokes(ink, None).unwrap_or_default();
        assert_eq!(s.len(), 1);
        assert!(s[0].highlighter);
        assert_eq!(s[0].color, Rgba { r: 255, g: 255, b: 0, a: 128 });
        assert!((s[0].points[0].2 - 0.5).abs() < 1e-6 && (s[0].points[1].2 - 1.0).abs() < 1e-6);
        // 1000 units of 0.01 mm = 1 cm.
        assert!((s[0].points[1].0 - s[0].points[0].0 - PT_CM).abs() < 1e-6);
    }
}
