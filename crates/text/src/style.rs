use super::run::{RunEffects, Underline};
use super::shape::run_effects;
use super::{Arc, Caps, Ctx, Fill, FontDb, FontFace, FontSlot, ParaProps, Rect, Rgba, RunProps, ScriptTag, Spacing, Strike, resolve};

/// Values for fields (`slidenum`, `datetime…`, `footer`). `None` keeps the field's saved text.
pub trait Fields {
    fn field(&self, kind: &str) -> Option<String>;
    /// The value of field `kind` in a run of language `lang` (BCP 47, e.g. `en-US`): dates are
    /// written the language's way.
    fn field_in(&self, kind: &str, lang: Option<&str>) -> Option<String> {
        let _ = lang;
        self.field(kind)
    }
    /// Has the slide show followed this link? Followed links are drawn in the theme's followed
    /// hyperlink colour. Only a show knows; everything else draws every link as not followed.
    /// `shape` holds the text; `para` is the paragraph and `run` the first run of the link.
    fn followed(&self, shape: deckcraft_model::ShapeId, para: usize, run: usize) -> bool {
        let _ = (shape, para, run);
        false
    }
    /// The fields to lay out the text of cell (`row`, `col`) of table `table` with, when links in
    /// a cell are told apart from the table's other cells. `None`: the same fields.
    fn in_cell(&self, table: deckcraft_model::ShapeId, row: usize, col: usize) -> Option<Box<dyn Fields + '_>> {
        let _ = (table, row, col);
        None
    }
}

/// Whether paragraph `para` draws any text: a field run whose saved text is empty still draws
/// the value `fields` gives it (ECMA-376 Part 1 §21.1.2.2.4: `.ppt` imports save automatic dates
/// with no text, and PowerPoint shows the date anyway).
pub fn para_draws_text(para: &deckcraft_model::text::Paragraph, fields: &dyn Fields) -> bool {
    !para.is_empty()
        || para.runs.iter().any(|r| match &r.kind {
            deckcraft_model::text::RunKind::Field { field } => fields.field(field).is_some_and(|v| !v.is_empty()),
            _ => false,
        })
}

/// Whether `body` draws any text, counting field values as [`para_draws_text`] does.
pub fn body_draws_text(body: &deckcraft_model::text::TextBody, fields: &dyn Fields) -> bool {
    body.paragraphs.iter().any(|p| para_draws_text(p, fields))
}

pub struct NoFields;

impl Fields for NoFields {
    fn field(&self, kind: &str) -> Option<String> {
        if kind == "slidenum" { Some("1".into()) } else { None }
    }
}

pub struct Opts<'a> {
    /// The text box: the preset's text rectangle in shape-local space.
    pub rect: Rect,
    pub fields: &'a dyn Fields,
    /// Draw this text instead of the body (placeholder prompts), in this colour.
    pub prompt_color: Option<Rgba>,
    /// Ignore autofit shrinking (used to measure natural height).
    pub no_shrink: bool,
}

pub(crate) struct Style {
    pub(crate) face: Arc<FontFace>,
    pub(crate) size: f64,
    pub(crate) color: Rgba,
    pub(crate) alpha: f64,
    pub(crate) fake_bold: bool,
    pub(crate) fake_italic: bool,
    pub(crate) baseline: f64,
    pub(crate) spacing: f64,
    pub(crate) caps: Caps,
    pub(crate) underline: Option<(Rgba, Underline)>,
    pub(crate) strike: Option<Strike>,
    pub(crate) highlight: Option<Rgba>,
    pub(crate) outline: Option<(Rgba, f64)>,
    pub(crate) outline_dash: Vec<f64>,
    pub(crate) link: bool,
    pub(crate) gradient: Option<std::sync::Arc<deckcraft_model::style::Gradient>>,
    pub(crate) picture: Option<std::sync::Arc<crate::TextPicture>>,
    pub(crate) effects: Option<RunEffects>,
    /// "Regular", "Bold"… for the slot and fallback faces.
    pub(crate) style_name: &'static str,
    /// BCP 47 language (`a:rPr/@lang`), for shaping.
    pub(crate) lang: Option<String>,
    /// The `a:ea` and `a:cs` families (theme references resolved), if the document names one.
    pub(crate) ea: Option<String>,
    pub(crate) cs: Option<String>,
    /// The `a:sym` family: private-use characters (U+F000–U+F0FF, as PowerPoint stores symbol-font
    /// characters) are drawn in it.
    pub(crate) sym: Option<String>,
    /// The run's font is "Symbol" (or "Zapf Dingbats") and no face of that name is installed: its
    /// characters U+0020–U+00FF are that font's codes and draw as their Unicode equivalents ("a" as
    /// α in Symbol, "u" as ◆ in Zapf Dingbats).
    pub(crate) symbol_codes: Option<crate::symbol::SymbolCodes>,
    /// The `a:sym` font has a legacy code table ("Symbol", "Zapf Dingbats", "Marlett", or the
    /// look-alikes of "Wingdings", "Wingdings 2", "Wingdings 3" and "Webdings") and is not
    /// installed: the run's private-use codes U+F020–U+F0FF draw as the Unicode characters they
    /// stand for in it (U+F06C as λ for "Symbol", U+F0E0 as → for "Wingdings"); its other
    /// characters are not remapped. A run with no `a:sym` font uses its Latin font's table here.
    pub(crate) sym_codes: Option<crate::symbol::SymbolCodes>,
    /// The run's font is "Symbol" (installed or not): its Latin letters are Greek letters.
    pub(crate) symbol_font: bool,
    /// The run's Latin typeface is a symbol font (Symbol, Wingdings, ...), installed or not: its
    /// line height takes the ascent/descent split of the line's ordinary text.
    pub(crate) symbol_typeface: bool,
    /// The run's family is missing and drawn by its design look-alike (Book Antiqua in Domitian):
    /// the symbols the original family lacks (arrows, shapes, ♥) are not taken from the
    /// look-alike but from the Arial-metric fallback, as PowerPoint draws them.
    pub(crate) look_alike: bool,
    /// Heading font (`+mj-…`): the theme's major font set applies.
    major: bool,
    /// Pair kerning on: `a:rPr/@kern` is set and the size reaches it.
    pub(crate) kern: bool,
    /// PowerPoint's measured advances for a Windows core family drawn with a substitute face
    /// (Comic Sans MS in Carlito): the substitute's outlines, PowerPoint's widths.
    pub(crate) measured: Option<deckcraft_fonts::MeasuredWidths>,
    /// The complex-script family (`a:cs`, else the Latin family) and bold/italic, when PowerPoint's
    /// measured complex-script widths exist for it (Hebrew in Arial): those characters advance by
    /// them whichever face draws them.
    pub(crate) cs_measured: Option<(String, bool, bool)>,
    /// The run's family has small capitals for lowercase by design (Copperplate Gothic) and is
    /// not installed: its stand-in draws lowercase letters as capitals at
    /// [`deckcraft_fonts::DESIGN_SMALL_CAP_SCALE`].
    pub(crate) design_small: bool,
}

impl Style {
    /// Does `ch`, drawn in `face`, take the stand-in's small capital (see `design_small`)? Only in
    /// the style's own face and only when the run has no capitals setting of its own (`cap="small"`
    /// and `"all"` win).
    pub(crate) fn design_small_cap(&self, face: &FontFace, ch: char) -> bool {
        self.design_small_face(face) && ch.is_lowercase() && super::shape::caps_char(ch) != ch
    }

    /// Does text of this style drawn in `face` map its lowercase letters to small capitals?
    pub(crate) fn design_small_face(&self, face: &FontFace) -> bool {
        self.design_small && self.caps == Caps::None && std::ptr::eq(Arc::as_ptr(&self.face), face)
    }
}

/// One character of a paragraph after shaping.
#[derive(Clone)]
pub(crate) struct Cell {
    pub(crate) ch: char,
    pub(crate) style: usize,
    pub(crate) face: usize,
    /// Resolved bidi embedding level (before the line rules).
    pub(crate) level: u8,
    /// Glyphs of the shaping cluster this cell heads, from the cluster's visual left edge (gid,
    /// x, y). Empty for the other cells of a cluster.
    pub(crate) glyphs: Vec<(u32, f64, f64)>,
    /// This character's advance: its share of the cluster (ligature carets); 0 inside a grapheme.
    pub(crate) adv: f64,
    /// Index of the cell heading this character's shaping cluster.
    pub(crate) head: usize,
    /// A grapheme starts here: carets stand and lines break only before such cells.
    pub(crate) boundary: bool,
    /// Drawn upright in East Asian vertical text.
    pub(crate) upright: bool,
}

impl Cell {
    /// A line may start before this cell: a grapheme that starts a shaping cluster.
    pub(crate) fn breakable(&self, i: usize) -> bool {
        self.boundary && self.head == i
    }
}

/// A paragraph's picture bullet before placement.
pub(crate) struct PictureBulletShaped {
    pub(crate) media: deckcraft_model::MediaId,
    /// The picture's bytes; `None` when the presentation lacks the media.
    pub(crate) data: Option<Arc<Vec<u8>>>,
    /// The bullet size (text size x `buSzPct`, or `buSzPts`), in layout points.
    pub(crate) size: f64,
}

pub(crate) struct ParaShaped {
    pub(crate) cells: Vec<Cell>,
    pub(crate) styles: Vec<Style>,
    pub(crate) faces: Vec<Arc<FontFace>>,
    pub(crate) props: ParaProps,
    /// Size of the paragraph's first run (spacing percentages, empty lines).
    pub(crate) lead_size: f64,
    pub(crate) lead_face: Arc<FontFace>,
    /// Size of the paragraph mark (`a:endParaRPr`): what an empty last line is sized by.
    pub(crate) end_size: f64,
    pub(crate) end_face: Arc<FontFace>,
    pub(crate) bullet: Option<(String, Style)>,
    /// The bullet's advance width in em of its own font (Wingdings' glyph, not the look-alike
    /// drawn when the font isn't installed), when known.
    pub(crate) bullet_advance: Option<f64>,
    /// The bullet is drawn as a shape (Wingdings 3's arrowhead, a Wingdings square, with the
    /// font not installed) rather than its look-alike glyph, which still sets its width.
    pub(crate) bullet_shape: Option<crate::symbol::VectorBullet>,
    /// The text the bullet stands for in exported text, when it differs from the character drawn
    /// (Wingdings codes PowerPoint writes as a Unicode symbol).
    pub(crate) bullet_text: Option<String>,
    /// A picture bullet (`a:buBlip`), in place of `bullet`.
    pub(crate) bullet_picture: Option<PictureBulletShaped>,
    #[allow(dead_code)]
    pub(crate) level: u8,
    /// Right-to-left paragraph (`a:pPr/@rtl`).
    pub(crate) rtl: bool,
}

fn style_name(bold: bool, italic: bool) -> &'static str {
    match (bold, italic) {
        (true, true) => "Bold Italic",
        (true, false) => "Bold",
        (false, true) => "Italic",
        (false, false) => "Regular",
    }
}

impl Style {
    /// The legacy code table character `c` of this run is drawn through when its font is absent:
    /// the Latin font's for every character, else the `a:sym` font's for its private-use codes.
    pub(crate) fn codes_for(&self, c: char) -> Option<crate::symbol::SymbolCodes> {
        self.symbol_codes.or_else(|| self.sym_codes.filter(|_| ('\u{F020}'..='\u{F0FF}').contains(&c)))
    }
}

/// The legacy encoding a run in `family` stores its codes in, when that font is not installed:
/// "Symbol", "Zapf Dingbats" and "Marlett" draw their codes as the Unicode characters they stand for.
fn symbol_codes(family: &str) -> Option<crate::symbol::SymbolCodes> {
    use crate::symbol::{SymbolCodes, is_marlett_font, is_zapf_font};
    let codes = if family.trim().eq_ignore_ascii_case("symbol") {
        SymbolCodes::Symbol
    } else if is_zapf_font(family) {
        SymbolCodes::Zapf
    } else if is_marlett_font(family) {
        SymbolCodes::Marlett
    } else {
        return None;
    };
    (!FontDb::global().has_family(family)).then_some(codes)
}

/// The code table of an `a:sym` font that is not installed: [`symbol_codes`], or the bullet
/// look-alikes of Wingdings, Wingdings 2, Wingdings 3 and Webdings.
fn sym_codes(family: &str) -> Option<crate::symbol::SymbolCodes> {
    use crate::symbol::{DingbatFont, SymbolCodes};
    symbol_codes(family).or_else(|| {
        let font = DingbatFont::of(family)?;
        (!FontDb::global().has_family(family)).then_some(SymbolCodes::Dingbats(font))
    })
}

/// A run's drawn size under shrink on overflow: its size times `fontScale`, rounded to the
/// nearest whole point (halves up, never below 1 pt) when the scale is below 100 %, as PowerPoint
/// draws it. At 100 % the size is kept as it is (10.5 pt stays 10.5 pt).
pub(crate) fn scaled_size(size: f64, scale: f64) -> f64 {
    let size = size * scale;
    if scale < 1.0 && size.is_finite() { (size + 0.5).floor().max(1.0) } else { size.clamp(0.5, 4000.0) }
}

pub(crate) fn make_style(ctx: &Ctx, r: &RunProps, scale: f64, prompt: Option<Rgba>) -> Style {
    let family = resolve::font_family(ctx, r);
    let bold = r.bold.unwrap_or(false);
    let italic = r.italic.unwrap_or(false);
    let face = FontDb::global().document_face(&family, style_name(bold, italic));
    let fake_bold = bold && face.weight < 550.0;
    let look_alike = deckcraft_fonts::design_look_alike(&family).is_some_and(|name| face.family.eq_ignore_ascii_case(name))
        && !FontDb::global().has_family(&family);
    let measured = deckcraft_fonts::MeasuredWidths::for_face_styled(&family, bold, italic, &face);
    let fake_italic = italic && !face.italic;
    let base = r.size.unwrap_or(18.0);
    let size = scaled_size(base, scale);
    // Effects shrink with the drawn size, so they follow the rounded one too.
    let size_scale = if base > 0.0 { size / base } else { scale };
    let (mut color, alpha, gradient) = match &r.fill {
        // The resolved colour carries the fill's transparency (`a:alpha`): it is applied once.
        Some(Fill::Solid { color }) => (ctx.color(color, None), 1.0, None),
        Some(Fill::Gradient(g)) => {
            // Colours resolved here (theme, colour map), so the renderer needs no colour scheme.
            let mut g = g.clone();
            for s in &mut g.stops {
                s.color = deckcraft_model::ColorRef::rgb(ctx.color(&s.color, None));
            }
            (g.stops.first().map(|s| ctx.color(&s.color, None)).unwrap_or(Rgba::BLACK), 1.0, Some(std::sync::Arc::new(g)))
        }
        Some(Fill::None) => (Rgba::TRANSPARENT, 0.0, None),
        // No pattern text fill in PowerPoint's UI: drawn in the pattern's foreground colour.
        Some(Fill::Pattern(p)) => (ctx.color(&p.fg, None), 1.0, None),
        _ => (resolve::text_color(ctx, r), 1.0, None),
    };
    let picture = match &r.fill {
        Some(Fill::Picture(pf)) => ctx.pres.media(pf.media).map(|item| {
            // Duotone colours resolved here, so the renderer needs no colour scheme.
            let mut fill = pf.clone();
            if let Some((d, l)) = &pf.adjust.duotone {
                fill.adjust.duotone = Some((deckcraft_model::ColorRef::rgb(ctx.color(d, None)), deckcraft_model::ColorRef::rgb(ctx.color(l, None))));
            }
            std::sync::Arc::new(crate::TextPicture { fill, data: item.data.clone() })
        }),
        _ => None,
    };
    if let Some(p) = prompt {
        color = p;
    }
    let major = r.font.as_deref().is_some_and(|f| f.starts_with("+mj"));
    let theme = &ctx.master.theme;
    let slot_family = |explicit: &Option<String>, theme_ref: &str| {
        let name = theme.font(explicit.as_deref().unwrap_or(theme_ref));
        (!name.trim().is_empty()).then_some(name)
    };
    let ea = slot_family(&r.font_ea, if major { "+mj-ea" } else { "+mn-ea" });
    let cs = slot_family(&r.font_cs, if major { "+mj-cs" } else { "+mn-cs" });
    let sym = r.font_sym.as_deref().map(|f| ctx.master.theme.font(f)).filter(|f| !f.trim().is_empty());
    let cs_family = cs.as_deref().unwrap_or(&family);
    let cs_measured = deckcraft_fonts::has_measured_cs_widths(cs_family).then(|| (cs_family.trim().to_string(), bold, italic));
    // `a:uFillTx` (follow the text colour) wins over an inherited `a:uFill`.
    let underline_color = r.underline_color.as_ref().filter(|_| r.underline_fill_follows_text != Some(true));
    let underline = r.underline.as_deref().and_then(Underline::from_xml).map(|u| (underline_color.map(|c| ctx.color(c, None)).unwrap_or(color), u));
    let outline = r.outline.as_ref().and_then(|l| match &l.fill {
        Some(Fill::Solid { color: c }) => Some((ctx.color(c, None), l.width.unwrap_or(0.75))),
        _ => None,
    });
    let outline_dash = r.outline.as_ref().and_then(|l| l.dash.as_ref()).map(|d| d.pattern()).unwrap_or_default();
    Style {
        face,
        size,
        color,
        alpha,
        fake_bold,
        fake_italic,
        baseline: r.baseline.unwrap_or(0.0),
        spacing: r.spacing.unwrap_or(0.0) * scale,
        caps: r.caps.unwrap_or(Caps::None),
        underline,
        strike: r.strike.filter(|s| *s != Strike::None),
        highlight: r.highlight.as_ref().map(|c| ctx.color(c, None)),
        outline,
        outline_dash,
        link: r.link.is_some(),
        gradient,
        picture,
        effects: run_effects(ctx, r, size_scale),
        style_name: style_name(bold, italic),
        lang: r.lang.clone().filter(|l| !l.is_empty()),
        ea,
        cs,
        // With no `a:sym` font, an absent symbol Latin font (Wingdings) maps its private-use codes.
        sym_codes: sym.as_deref().map_or_else(|| sym_codes(&family), sym_codes),
        sym,
        symbol_codes: symbol_codes(&family),
        symbol_font: family.trim().eq_ignore_ascii_case("symbol"),
        symbol_typeface: crate::symbol::is_symbol_font(family.trim()),
        look_alike,
        major,
        kern: r.kern.is_some_and(|k| k > 0.0 && size + 1e-6 >= scaled_size(k, scale)),
        measured,
        cs_measured,
        design_small: deckcraft_fonts::design_small_cap(&family, 'a').is_some(),
    }
}

/// The faces to try for a cluster of `slot`/`script` in style `st`, in order: the slot's
/// typeface, the theme's font for the script (`a:font[@script]`), then the run's Latin face.
pub(crate) fn face_chain(ctx: &Ctx, st: &Style, slot: FontSlot, script: Option<ScriptTag>) -> Vec<Arc<FontFace>> {
    let db = FontDb::global();
    let mut chain: Vec<Arc<FontFace>> = Vec::with_capacity(3);
    let mut push = |family: &str| {
        // Only families that exist: `FontDb::face` would substitute the default face. A missing
        // Chinese or Japanese sans or Kai family takes a loaded face of its class, so its Han
        // text is not drawn in whichever loaded face covers it first (a Mincho).
        let f = if db.has_family(family) { Some(db.face(family, st.style_name)) } else { db.cjk_stand_in(family, st.style_name) };
        if let Some(f) = f
            && !chain.iter().any(|c| Arc::ptr_eq(c, &f))
        {
            chain.push(f);
        }
    };
    match slot {
        FontSlot::EastAsian => st.ea.as_deref().into_iter().for_each(&mut push),
        FontSlot::ComplexScript => st.cs.as_deref().into_iter().for_each(&mut push),
        FontSlot::Latin => {}
    }
    if let Some(sc) = script.and_then(|t| std::str::from_utf8(&t).ok().map(String::from)) {
        let set = if st.major { &ctx.master.theme.fonts.major } else { &ctx.master.theme.fonts.minor };
        if let Some(f) = set.script(&sc) {
            push(f);
        }
    }
    if !chain.iter().any(|c| Arc::ptr_eq(c, &st.face)) {
        chain.push(st.face.clone());
    }
    chain
}

/// Space before or after a paragraph, points. Shrink-on-overflow's line spacing reduction
/// doesn't apply to it (PowerPoint keeps it).
pub(crate) fn spacing_pts(s: Option<Spacing>, size: f64) -> f64 {
    match s {
        Some(Spacing::Pct(p)) => p * size * 1.2,
        Some(Spacing::Pts(v)) => v,
        None => 0.0,
    }
}
