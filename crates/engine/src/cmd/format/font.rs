use super::{
    Arc, Caps, ColorRef, ColorTransform, Fill, Result, RunProps, SchemeSlot, Session, Shape, ShapeId, ShapeKind, Strike, Value, bad, bool_or,
    bool_param, color_param, current_run, ed, edit_shapes, f64_param, format_run, format_run_levels, json, ok, on_param, resolve, str_param,
};

pub(super) fn bold(s: &mut Session, p: &Value) -> Result<Value> {
    let v = on_param(p, current_run(s).bold);
    format_run(s, &move |r| r.bold = Some(v))
}

pub(super) fn italic(s: &mut Session, p: &Value) -> Result<Value> {
    let v = on_param(p, current_run(s).italic);
    format_run(s, &move |r| r.italic = Some(v))
}

pub(super) fn underline(s: &mut Session, p: &Value) -> Result<Value> {
    let cur = current_run(s).underline.is_some_and(|u| u != "none");
    let v = on_param(p, Some(cur));
    let style = str_param(p, "style").unwrap_or("sng").to_string();
    format_run(s, &move |r| r.underline = Some(if v { style.clone() } else { "none".into() }))
}

pub(super) fn strike(s: &mut Session, p: &Value) -> Result<Value> {
    let cur = current_run(s).strike.is_some_and(|x| x != Strike::None);
    let v = on_param(p, Some(cur));
    let d = bool_or(p, "double", false);
    format_run(s, &move |r| {
        r.strike = Some(if !v {
            Strike::None
        } else if d {
            Strike::Double
        } else {
            Strike::Single
        })
    })
}

pub(super) fn superscript(s: &mut Session, p: &Value) -> Result<Value> {
    let v = on_param(p, Some(current_run(s).baseline.unwrap_or(0.0) > 0.0));
    format_run(s, &move |r| r.baseline = Some(if v { 0.3 } else { 0.0 }))
}

pub(super) fn subscript(s: &mut Session, p: &Value) -> Result<Value> {
    let v = on_param(p, Some(current_run(s).baseline.unwrap_or(0.0) < 0.0));
    format_run(s, &move |r| r.baseline = Some(if v { -0.25 } else { 0.0 }))
}

/// A typeface name from `key`: trimmed, and the length `format.fontDialog` allows.
///
/// Absent, as `opt_usize_param` and `id_param` read an absent key, so a call that leaves a script
/// out keeps that typeface. Present but not a string is refused: `str_param` answers `None` to
/// both, so `{"family": "Lato", "eastAsia": 42}` used to set the Latin typeface, leave the East
/// Asian one alone and report success -- the one thing the caller asked for silently not done.
fn typeface_param(p: &Value, key: &str) -> Result<Option<String>> {
    let v = match p.get(key) {
        None | Some(Value::Null) => return Ok(None),
        Some(v) => v.as_str().ok_or_else(|| bad("format.font", format!("`{key}` is not a typeface name: {v}")))?,
    };
    let t = v.trim();
    if t.is_empty() || t.chars().count() > 200 {
        return Err(bad("format.font", format!("`{key}` must be 1-200 characters")));
    }
    Ok(Some(t.to_string()))
}

/// The run font and bold/italic flags for `family` in a Font dialog style: Regular, Bold, Italic
/// and Bold Italic set the flags on `family`; any other style (Light, Semibold, Black Italic…)
/// names the face the way Windows does, "Calibri Light", with bold off.
fn resolve_font_and_style(family: &str, style: &str) -> (String, bool, bool) {
    let s = style.to_ascii_lowercase();
    let is_ribbi = matches!(s.as_str(), "regular" | "book" | "roman" | "normal" | "bold" | "italic" | "oblique" | "bold italic" | "bold oblique");
    let named = is_ribbi || family.to_ascii_lowercase().ends_with(&s);
    let font = if named { family.to_string() } else { format!("{family} {style}") };
    let bold = s == "bold" || s == "bold italic" || s == "bold oblique";
    let italic = deckcraft_fonts::style_is_italic(style);
    (font, bold, italic)
}

/// An optional `style` parameter, trimmed; None when absent or blank.
fn style_param(p: &Value, cmd: &str) -> Result<Option<String>> {
    match p.get("style") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(v)) => {
            let t = v.trim();
            if t.chars().count() > 100 {
                return Err(bad(cmd, "`style` must be at most 100 characters"));
            }
            Ok((!t.is_empty()).then(|| t.to_string()))
        }
        Some(_) => Err(bad(cmd, "`style` must be a string")),
    }
}

pub(super) fn font(s: &mut Session, p: &Value) -> Result<Value> {
    let f = typeface_param(p, "family")?.ok_or_else(|| bad("format.font", "missing `family`"))?;
    let style = style_param(p, "format.font")?;
    // A run carries a typeface per script (ECMA-376 §21.1.2.3): `a:latin`, `a:ea` and `a:cs`.
    // Setting only the Latin one leaves a CJK run drawing -- and saving -- in whatever `a:ea`
    // named before, so the two are settable (#786). Left out, they keep their value, which is
    // what `format.font` has always done.
    let ea = typeface_param(p, "eastAsia")?;
    let cs = typeface_param(p, "complexScript")?;
    if nothing_selected(s) {
        // The font new text boxes start with, for this session (on every slide).
        s.text_default.font = Some(f);
        return ok();
    }
    format_run(s, &move |r| {
        match &style {
            None => r.font = Some(f.clone()),
            Some(st) => {
                let (font_name, bold, italic) = resolve_font_and_style(&f, st);
                r.font = Some(font_name);
                r.bold = Some(bold);
                r.italic = Some(italic);
            }
        }
        if let Some(a) = &mut r.font_attrs {
            a.latin = None;
        }
        if let Some(v) = &ea {
            r.font_ea = Some(v.clone());
        }
        if let Some(v) = &cs {
            r.font_cs = Some(v.clone());
        }
    })
}

pub(super) fn size(s: &mut Session, p: &Value) -> Result<Value> {
    let v = f64_param(p, "size").ok_or_else(|| bad("format.size", "missing `size`"))?.clamp(1.0, 4000.0);
    if nothing_selected(s) {
        s.text_default.size = Some(v);
        return ok();
    }
    format_run(s, &move |r| r.size = Some(v))
}

/// No text and no shapes selected: a font or size picked then sets up the next text box.
fn nothing_selected(s: &Session) -> bool {
    s.active().is_none_or(|d| d.selection.text.is_none() && d.selection.shapes.is_empty())
}

/// Give a new text box's text the font and size picked with nothing selected; existing text
/// keeps its own.
pub(crate) fn apply_text_default(s: &Session, body: &mut deckcraft_model::text::TextBody) {
    let d = s.text_default.clone();
    if d.font.is_none() && d.size.is_none() {
        return;
    }
    ed::format_all(body, &move |r| {
        if d.font.is_some() {
            r.font.clone_from(&d.font);
        }
        if d.size.is_some() {
            r.size = d.size;
        }
    });
}

/// PowerPoint's font size list, as the Font Size box lists it (grow/shrink steps through it).
pub const SIZES: [f64; 24] =
    [8.0, 9.0, 10.0, 10.5, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 32.0, 36.0, 40.0, 44.0, 48.0, 54.0, 60.0, 66.0, 72.0, 80.0, 88.0, 96.0];

/// Grow steps up the list, then 8 points at a time past its top; shrink steps back down the same
/// way. A size past the top used to shrink straight to 66 (#2059).
fn step(cur: f64, up: bool) -> f64 {
    let top = SIZES[SIZES.len() - 1];
    if up {
        SIZES.iter().copied().find(|v| *v > cur + 0.01).unwrap_or((cur + 8.0).min(4000.0))
    } else if cur - 0.01 > top {
        (cur - 8.0).max(top)
    } else {
        SIZES.iter().rev().copied().find(|v| *v < cur - 0.01).unwrap_or((cur - 1.0).max(1.0))
    }
}

fn grow_shrink(s: &mut Session, up: bool) -> Result<Value> {
    // Each run steps from its own size, like PowerPoint.
    let st = s.doc()?;
    let ctx_sizes = current_run(s).size.unwrap_or(18.0);
    let _ = st;
    let base = ctx_sizes;
    // A layout/master level steps from its own effective size, not the first run's.
    format_run_levels(
        s,
        &move |r| {
            let cur = r.size.unwrap_or(base);
            r.size = Some(step(cur, up));
        },
        &move |r, eff| {
            let cur = r.size.or(eff.size).unwrap_or(18.0);
            r.size = Some(step(cur, up));
        },
    )
}

pub(super) fn grow(s: &mut Session, _p: &Value) -> Result<Value> {
    grow_shrink(s, true)
}

pub(super) fn shrink(s: &mut Session, _p: &Value) -> Result<Value> {
    grow_shrink(s, false)
}

pub(super) fn color(s: &mut Session, p: &Value) -> Result<Value> {
    let c = color_param(p, "color").ok_or_else(|| bad("format.color", "missing or invalid `color`"))?;
    // A selected chart has no runs: Font Color colours its text (title, axes, legend, labels),
    // which used to answer and change nothing.
    let st = s.doc()?;
    if st.selection.text.is_none() {
        let charts: Vec<ShapeId> =
            st.selection.shapes.iter().copied().filter(|id| matches!(st.shape(*id).map(|sh| &sh.kind), Some(ShapeKind::Chart(_)))).collect();
        let only_charts = charts.len() == st.selection.shapes.len();
        if !charts.is_empty() {
            let tc = c.clone();
            edit_shapes(s, &json!({"ids": charts}), "format.color", |sh| {
                if let ShapeKind::Chart(ch) = &mut sh.kind {
                    ch.text_color = Some(tc.clone());
                    ch.legend_entries.iter_mut().for_each(|e| e.color = None);
                    ch.raw = None;
                }
                Ok(())
            })?;
            if only_charts {
                return ok();
            }
        }
    }
    format_run(s, &move |r| {
        r.fill = Some(Fill::solid(c.clone()));
        // A new text colour makes a retained gradient or pattern underline fill stale.
        r.underline_fill = None;
    })
}

/// `a:alpha` for `transparency` (0–1) on `c`, replacing any alpha it had; fully opaque drops it.
fn with_transparency(c: &mut ColorRef, transparency: f64) {
    c.mods.retain(|m| !matches!(m, ColorTransform::Alpha(_)));
    if transparency > 0.0 {
        c.mods.push(ColorTransform::Alpha(((1.0 - transparency) * 100_000.0).round() as i32));
    }
}

/// Text Fill › Transparency: the text keeps its colour and gets an alpha. A run without its own
/// fill takes the colour it shows now (from the placeholder, master or theme) so only its
/// opacity changes.
pub(super) fn text_transparency(s: &mut Session, p: &Value) -> Result<Value> {
    let v = f64_param(p, "value").ok_or_else(|| bad("format.textTransparency", "missing `value` (0–1)"))?;
    if !v.is_finite() {
        return Err(bad("format.textTransparency", "`value` must be a number from 0 to 1"));
    }
    let v = v.clamp(0.0, 1.0);
    let shown = match current_run(s).fill {
        Some(f @ (Fill::Solid { .. } | Fill::Gradient(_))) => f,
        _ => Fill::solid(ColorRef::scheme(SchemeSlot::Tx1)),
    };
    format_run(s, &move |r| {
        let mut f = match &r.fill {
            Some(f @ (Fill::Solid { .. } | Fill::Gradient(_))) => f.clone(),
            Some(Fill::None) => return,
            _ => shown.clone(),
        };
        match &mut f {
            Fill::Solid { color } => with_transparency(color, v),
            Fill::Gradient(g) => g.stops.iter_mut().for_each(|st| with_transparency(&mut st.color, v)),
            _ => {}
        }
        r.fill = Some(f);
    })
}

/// The colour a run shows for a fill that keeps it (solid, or a gradient's start); `fallback`, the
/// colour the selection shows now, for a run that has none of its own.
fn kept_color(r: &RunProps, fallback: &ColorRef) -> ColorRef {
    match &r.fill {
        Some(Fill::Solid { color }) => color.clone(),
        Some(Fill::Gradient(g)) => g.stops.first().map_or_else(|| fallback.clone(), |st| st.color.clone()),
        _ => fallback.clone(),
    }
}

/// Text Fill: No fill, Solid fill (the colour each run shows now) or Gradient fill (that colour
/// fading into the theme's accent 1, or accent 2 when it already is that, at `angle` degrees
/// clockwise from left to right). A tint of the colour would not do: white or black text hardly
/// changes. A run that already has a gradient keeps its stops and takes only a given `angle`.
pub(super) fn text_fill(s: &mut Session, p: &Value) -> Result<Value> {
    use deckcraft_model::style::{Gradient, GradientShape, GradientStop};
    const CMD: &str = "format.textFill";
    let shown = match current_run(s).fill {
        Some(Fill::Solid { color }) => color,
        Some(Fill::Gradient(g)) => g.stops.first().map_or_else(|| ColorRef::scheme(SchemeSlot::Tx1), |st| st.color.clone()),
        _ => ColorRef::scheme(SchemeSlot::Tx1),
    };
    let mode = match str_param(p, "mode") {
        Some(m @ ("none" | "solid" | "gradient")) => m,
        _ => return Err(bad(CMD, "`mode` is none, solid or gradient")),
    };
    let angle = match p.get("angle") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_f64().filter(|a| a.is_finite()).ok_or_else(|| bad(CMD, "`angle` must be a number of degrees"))?.rem_euclid(360.0)),
    };
    format_run(s, &move |r| {
        r.fill = Some(match mode {
            "none" => Fill::None,
            "solid" => Fill::solid(kept_color(r, &shown)),
            _ => {
                if let Some(Fill::Gradient(g)) = &r.fill {
                    let mut g = g.clone();
                    if let (Some(a), GradientShape::Linear { angle, .. }) = (angle, &mut g.shape) {
                        *angle = a;
                    } else if let Some(a) = angle {
                        g.shape = GradientShape::Linear { angle: a, scaled: false };
                    }
                    return r.fill = Some(Fill::Gradient(g));
                }
                let base = kept_color(r, &shown);
                let accent = ColorRef::scheme(if base == ColorRef::scheme(SchemeSlot::Accent1) { SchemeSlot::Accent2 } else { SchemeSlot::Accent1 });
                Fill::Gradient(Gradient {
                    stops: vec![GradientStop { pos: 0.0, color: base }, GradientStop { pos: 1.0, color: accent }],
                    shape: GradientShape::Linear { angle: angle.unwrap_or(0.0), scaled: false },
                    rotate_with_shape: true,
                    flip: None,
                    tile: [0.0; 4],
                })
            }
        });
    })
}

/// The `lang` and `noProof` params of the language commands, checked: a run-props setter.
fn language_edit(id: &str, p: &Value) -> Result<impl Fn(&mut RunProps) + Send + Sync + 'static> {
    let lang = str_param(p, "lang").map(str::to_string);
    let no_proof = bool_param(p, "noProof");
    if lang.is_none() && no_proof.is_none() {
        return Err(bad(id, "give `lang` or `noProof`"));
    }
    if lang.as_deref().is_some_and(|l| l.is_empty() || l.len() > 35 || !l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        return Err(bad(id, "`lang` is a language tag such as en-US"));
    }
    Ok(move |r: &mut RunProps| {
        if let Some(l) = &lang {
            r.lang = Some(l.clone());
        }
        if let Some(n) = no_proof {
            r.no_proof = n.then_some(true);
        }
    })
}

/// Review › Language on the selected text (or the selected shapes' text).
pub(super) fn language(s: &mut Session, p: &Value) -> Result<Value> {
    let f = language_edit("format.language", p)?;
    format_run(s, &f)
}

/// Every run in the deck, and the text styles new text inherits from, in one language.
pub(super) fn language_all(s: &mut Session, p: &Value) -> Result<Value> {
    let f = language_edit("format.languageAll", p)?;
    /// Runs, end marks and the body's own list style levels (never creating one).
    fn body(t: &mut deckcraft_model::text::TextBody, f: &dyn Fn(&mut RunProps)) {
        ed::format_all(t, f);
        t.list_style.levels.iter_mut().flatten().for_each(|lv| f(&mut lv.run));
    }
    /// Every text body in `list`: shapes, table cells and groups (nested at most 64 deep).
    fn shapes(list: &mut [Shape], f: &dyn Fn(&mut RunProps), depth: usize) {
        if depth > 64 {
            return;
        }
        for sh in list {
            if let Some(t) = &mut sh.text {
                body(t, f);
            }
            match &mut sh.kind {
                deckcraft_model::ShapeKind::Table(t) => t.rows.iter_mut().flat_map(|r| &mut r.cells).for_each(|c| body(&mut c.text, f)),
                deckcraft_model::ShapeKind::Group { children, .. } => shapes(children, f, depth + 1),
                _ => {}
            }
        }
    }
    /// A master or presentation text style's levels: what new text inherits.
    fn styles(l: &mut deckcraft_model::text::ListStyle, f: &dyn Fn(&mut RunProps)) {
        // Level 1 always, so a deck without a default text style gets one.
        if l.level(0).is_none() {
            l.set(0, Default::default());
        }
        l.levels.iter_mut().flatten().for_each(|lv| f(&mut lv.run));
    }
    s.edit(|doc, _| {
        for sl in &mut doc.slides {
            let sl = Arc::make_mut(sl);
            shapes(&mut sl.shapes, &f, 0);
            body(&mut sl.notes, &f);
        }
        let extra = [doc.notes_master.as_mut(), doc.handout_master.as_mut()];
        for m in doc.masters.iter_mut().chain(extra.into_iter().flatten()) {
            let m = Arc::make_mut(m);
            shapes(&mut m.shapes, &f, 0);
            m.layouts.iter_mut().for_each(|l| shapes(&mut l.shapes, &f, 0));
            [&mut m.title_style, &mut m.body_style, &mut m.other_style].into_iter().for_each(|l| styles(l, &f));
        }
        styles(&mut doc.default_text_style, &f);
        Ok(())
    })?;
    ok()
}

pub(super) fn highlight(s: &mut Session, p: &Value) -> Result<Value> {
    let c = color_param(p, "color");
    if c.is_none() && p.get("color").is_some_and(|v| !v.is_null()) {
        return Err(bad("format.highlight", "`color` is not a valid colour"));
    }
    format_run(s, &move |r| r.highlight = c.clone())
}

pub(super) fn caps(s: &mut Session, p: &Value) -> Result<Value> {
    let c = match str_param(p, "caps").unwrap_or("none") {
        "small" => Caps::Small,
        "all" => Caps::All,
        _ => Caps::None,
    };
    format_run(s, &move |r| r.caps = Some(c))
}

pub(super) fn spacing(s: &mut Session, p: &Value) -> Result<Value> {
    let v = f64_param(p, "pt").unwrap_or(0.0).clamp(-100.0, 400.0);
    format_run(s, &move |r| r.spacing = Some(v))
}

/// Character formatting applied together, so the Font dialog is one undo step.
struct FontEdits {
    family: Option<String>,
    /// A style of `family` (Light, Semibold…); `bold` and `italic`, when given, win over it.
    style: Option<String>,
    size: Option<f64>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<String>,
    color: Option<deckcraft_model::ColorRef>,
    strike: Option<Strike>,
    baseline: Option<f64>,
    caps: Option<Caps>,
    spacing: Option<f64>,
}

impl FontEdits {
    fn is_empty(&self) -> bool {
        self.family.is_none()
            && self.size.is_none()
            && self.bold.is_none()
            && self.italic.is_none()
            && self.underline.is_none()
            && self.color.is_none()
            && self.strike.is_none()
            && self.baseline.is_none()
            && self.caps.is_none()
            && self.spacing.is_none()
    }

    fn write(&self, r: &mut RunProps) {
        if let Some(f) = &self.family {
            match &self.style {
                Some(st) => {
                    let (font_name, bold, italic) = resolve_font_and_style(f, st);
                    r.font = Some(font_name);
                    r.bold = Some(bold);
                    r.italic = Some(italic);
                }
                None => r.font = Some(f.clone()),
            }
            if let Some(a) = &mut r.font_attrs {
                a.latin = None;
            }
        }
        if let Some(v) = self.size {
            r.size = Some(v);
        }
        if let Some(v) = self.bold {
            r.bold = Some(v);
        }
        if let Some(v) = self.italic {
            r.italic = Some(v);
        }
        if let Some(u) = &self.underline {
            r.underline = Some(u.clone());
        }
        if let Some(c) = &self.color {
            r.fill = Some(Fill::solid(c.clone()));
            // A new text colour makes a retained gradient or pattern underline fill stale.
            r.underline_fill = None;
        }
        if let Some(v) = self.strike {
            r.strike = Some(v);
        }
        if let Some(v) = self.baseline {
            r.baseline = Some(v);
        }
        if let Some(v) = self.caps {
            r.caps = Some(v);
        }
        if let Some(v) = self.spacing {
            r.spacing = Some(v);
        }
    }
}

fn font_bool(p: &Value, key: &str) -> Result<Option<bool>> {
    match p.get(key) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(bad("format.fontDialog", format!("`{key}` must be a bool"))),
    }
}

fn font_str<'a>(p: &'a Value, key: &str) -> Result<Option<&'a str>> {
    match p.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(bad("format.fontDialog", format!("`{key}` must be a string"))),
    }
}

fn font_edits(p: &Value) -> Result<FontEdits> {
    let family = match font_str(p, "family")? {
        None => None,
        Some(s) => {
            let t = s.trim();
            if t.is_empty() || t.chars().count() > 200 {
                return Err(bad("format.fontDialog", "`family` must be 1–200 characters"));
            }
            Some(t.to_string())
        }
    };
    let size = match p.get("size") {
        None => None,
        Some(v) => {
            let n = v.as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad("format.fontDialog", "`size` must be a finite number"))?;
            Some(n.clamp(1.0, 4000.0))
        }
    };
    let underline = match font_str(p, "underline")? {
        None => None,
        Some(s) => {
            if !matches!(s, "none" | "sng" | "dbl" | "heavy" | "dotted" | "dash" | "wavy") {
                return Err(bad("format.fontDialog", "`underline` must be none, sng, dbl, heavy, dotted, dash or wavy"));
            }
            Some(s.to_string())
        }
    };
    let color =
        if p.get("color").is_some() { Some(color_param(p, "color").ok_or_else(|| bad("format.fontDialog", "invalid `color`"))?) } else { None };
    let strike = match font_str(p, "strike")? {
        None => None,
        Some("none") => Some(Strike::None),
        Some("sng" | "single") => Some(Strike::Single),
        Some("dbl" | "double") => Some(Strike::Double),
        Some(_) => return Err(bad("format.fontDialog", "`strike` must be none, sng or dbl")),
    };
    let baseline = match p.get("baseline") {
        None => None,
        Some(Value::String(s)) => match s.as_str() {
            "none" => Some(0.0),
            "super" | "superscript" => Some(0.3),
            "sub" | "subscript" => Some(-0.25),
            _ => return Err(bad("format.fontDialog", "`baseline` must be none, super, sub or a fraction")),
        },
        Some(Value::Number(n)) => {
            let f = n.as_f64().filter(|v| v.is_finite()).ok_or_else(|| bad("format.fontDialog", "`baseline` must be finite"))?;
            Some(f.clamp(-1.0, 1.0))
        }
        Some(_) => return Err(bad("format.fontDialog", "`baseline` must be none, super, sub or a fraction")),
    };
    let caps = match font_str(p, "caps")? {
        None => None,
        Some("none") => Some(Caps::None),
        Some("small") => Some(Caps::Small),
        Some("all") => Some(Caps::All),
        Some(_) => return Err(bad("format.fontDialog", "`caps` must be none, small or all")),
    };
    let spacing = match p.get("spacing") {
        None => None,
        Some(v) => {
            let n = v.as_f64().filter(|n| n.is_finite()).ok_or_else(|| bad("format.fontDialog", "`spacing` must be a finite number"))?;
            Some(n.clamp(-100.0, 400.0))
        }
    };
    let style = style_param(p, "format.fontDialog")?;
    if style.is_some() && family.is_none() {
        return Err(bad("format.fontDialog", "`style` requires `family`"));
    }
    Ok(FontEdits {
        family,
        style,
        size,
        bold: font_bool(p, "bold")?,
        italic: font_bool(p, "italic")?,
        underline,
        color,
        strike,
        baseline,
        caps,
        spacing,
    })
}

/// A colour as a `format.fontDialog` / `format.color` parameter, including transforms.
fn color_command_value(c: &deckcraft_model::ColorRef) -> Value {
    use deckcraft_model::ColorBase;
    let mut o = serde_json::Map::new();
    // An ordered list, so the order of the transforms and repeated ones such as `[inv, inv]` are kept.
    if !c.mods.is_empty() {
        o.insert("mods".into(), json!(c.mods));
    }
    // `#RRGGBB`, or `#RRGGBBAA` for a color that is not opaque.
    let hex = |c: &deckcraft_color::Rgba| if c.a == 255 { format!("#{}", c.hex()) } else { format!("#{}{:02X}", c.hex(), c.a) };
    // A preset or system name that `color_value` does not know (kept from an opened file) is given as
    // the color it is drawn with, so a caller that sends this `color` back gets a valid color. The
    // Font dialog sends no `color` when its Color field is untouched, so the run keeps the stored name.
    let base = match &c.base {
        ColorBase::Preset { name } if !deckcraft_color::is_preset_name(name) => ColorBase::Rgb { rgb: deckcraft_color::Rgba::BLACK },
        ColorBase::System { name, last } if !deckcraft_color::is_system_name(name) => ColorBase::Rgb { rgb: *last },
        b => b.clone(),
    };
    match &base {
        ColorBase::ScRgb { .. } | ColorBase::Hsl { .. } => serde_json::to_value(c).unwrap_or(Value::Null),
        ColorBase::Rgb { rgb } if o.is_empty() => json!(hex(rgb)),
        ColorBase::Rgb { rgb } => {
            o.insert("rgb".into(), json!(hex(rgb)));
            Value::Object(o)
        }
        ColorBase::Scheme { slot } => {
            o.insert("scheme".into(), json!(slot.xml_name()));
            Value::Object(o)
        }
        ColorBase::Preset { name } => {
            o.insert("preset".into(), json!(name));
            Value::Object(o)
        }
        ColorBase::System { name, last } => {
            o.insert("system".into(), json!(name));
            o.insert("last".into(), json!(hex(last)));
            Value::Object(o)
        }
    }
}

/// The Font dialog's family and style for a run font: "Calibri Light" is Calibri in its Light
/// style when the installed Calibri lists a Light style; any other name is the family itself, in
/// the style its bold and italic flags make.
fn dialog_family_style(raw_family: &str, bold: bool, italic: bool) -> (String, String) {
    if let Some((base, qualifier, _, _)) = deckcraft_fonts::split_family_style(raw_family) {
        let db = deckcraft_fonts::FontDb::global();
        let wanted: String = qualifier.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        let listed = db
            .styles(base)
            .into_iter()
            .find(|st| st.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>() == wanted);
        if let Some(style) = listed {
            return (base.to_string(), style);
        }
    }
    (raw_family.to_string(), deckcraft_fonts::style_from_flags(bold, italic).to_string())
}

fn font_dialog_params(s: &Session) -> Value {
    let r = current_run(s);
    let raw_family =
        s.doc().ok().and_then(|st| crate::cmd::text::ctx_for(&st.doc, &st.selection).map(|c| resolve::font_family(&c, &r))).unwrap_or_default();
    let (family, style) = dialog_family_style(&raw_family, r.bold.unwrap_or(false), r.italic.unwrap_or(false));
    let baseline = r.baseline.unwrap_or(0.0);
    let mut v = json!({
        "family": family,
        "style": style,
        "size": r.size.unwrap_or(18.0),
        "bold": r.bold.unwrap_or(false),
        "italic": r.italic.unwrap_or(false),
        "underline": r.underline.as_deref().filter(|u| *u != "none").unwrap_or("none"),
        "strike": match r.strike {
            Some(Strike::Double) => "dbl",
            Some(Strike::Single) => "sng",
            _ => "none",
        },
        "baseline": if baseline > 0.0 { "super" } else if baseline < 0.0 { "sub" } else { "none" },
        "caps": match r.caps {
            Some(Caps::Small) => "small",
            Some(Caps::All) => "all",
            _ => "none",
        },
        "spacing": r.spacing.unwrap_or(0.0),
    });
    if let Some(Fill::Solid { color }) = &r.fill {
        v["color"] = color_command_value(color);
    }
    v
}

pub(super) fn font_dialog(s: &mut Session, p: &Value) -> Result<Value> {
    let edits = font_edits(p)?;
    if edits.is_empty() {
        s.ui_requests.push(crate::UiRequest::Dialog { id: "font".into(), params: font_dialog_params(s) });
        return ok();
    }
    format_run(s, &|r| edits.write(r))
}

pub(super) fn clear(s: &mut Session, _p: &Value) -> Result<Value> {
    format_run(s, &|r| *r = RunProps { lang: r.lang.clone(), link: r.link.clone(), ..Default::default() })
}
