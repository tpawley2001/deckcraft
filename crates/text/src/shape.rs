use deckcraft_color::SchemeSlot;
use deckcraft_model::style::ColorRef;

use super::autonum;
use super::run::{RunEffects, TextReflection, TextShadow};
use super::style::{Cell, Opts, ParaShaped, PictureBulletShaped, Style, face_chain, make_style, scaled_size};
use super::symbol::{
    SymbolCodes, VectorBullet, covers_symbol, is_symbol_font, map_symbol_bullet, symbol_advance, symbol_bullet_text, symbol_code_char,
    symbol_font_char, symbol_map_char, vector_bullet, webdings_advance, wingdings_advance,
};
use super::{
    Arc, Bullet, Caps, Ctx, Fill, FontDb, FontFace, FontSlot, HashMap, ParaProps, RunKind, RunProps, ScriptTag, Shape, ShapeParams, TextBody,
    UnicodeSegmentation, bidi, resolve, script,
};

/// A followed link is drawn in the theme's followed hyperlink colour instead of its hyperlink
/// colour. A colour the run sets itself is not the hyperlink colour, so it stays.
fn followed_colour(rp: &mut RunProps) {
    let hlink = ColorRef::scheme(SchemeSlot::Hlink);
    if matches!(&rp.fill, Some(Fill::Solid { color }) if *color == hlink) {
        rp.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::FolHlink)));
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn shape_para(
    ctx: &Ctx,
    shape: &Shape,
    body: &TextBody,
    pi: usize,
    scale: f64,
    opts: &Opts,
    number: Option<u32>,
    vertical: Upright,
) -> ParaShaped {
    let db = FontDb::global();
    let Some(para) = body.paragraphs.get(pi) else {
        let face = db.face("Inter", "Regular");
        return ParaShaped {
            cells: vec![],
            styles: vec![],
            faces: vec![],
            props: ParaProps::default(),
            lead_size: 18.0,
            lead_face: face.clone(),
            end_size: 18.0,
            end_face: face,
            bullet: None,
            bullet_advance: None,
            bullet_shape: None,
            bullet_text: None,
            bullet_picture: None,
            level: 0,
            rtl: false,
        };
    };
    let props = resolve::para(ctx, shape, para);
    let cast = shape_text_shadow(ctx, shape);
    let run_props = |rp: &RunProps| with_shape_shadow(resolve::run(ctx, shape, para, rp), cast.as_ref());
    let rtl = props.rtl.unwrap_or(false);
    let mut styles: Vec<Style> = vec![];
    let mut faces: Vec<Arc<FontFace>> = vec![];
    // The logical paragraph: its text and each character's style.
    let mut text = String::new();
    let mut char_style: Vec<usize> = vec![];
    // The first run of the link the current run belongs to, tracked on the way so that a link in
    // many runs is not searched back to its start for every run.
    let mut link_start = 0;
    for (ri, run) in para.runs.iter().enumerate() {
        let mut rp = run_props(&run.props);
        match &run.props.link {
            Some(link) => {
                let continues = ri > 0 && para.runs.get(ri - 1).and_then(|r| r.props.link.as_ref()) == Some(link);
                if !continues {
                    link_start = ri;
                }
                if opts.fields.followed(shape.id, pi, link_start) {
                    followed_colour(&mut rp);
                }
            }
            None => link_start = ri,
        }
        let st = make_style(ctx, &rp, scale, opts.prompt_color);
        let t: String = match &run.kind {
            RunKind::Text => run.text.clone(),
            RunKind::Break => "\u{b}".into(),
            RunKind::Field { field } => opts.fields.field_in(field, rp.lang.as_deref()).unwrap_or_else(|| run.text.clone()),
            RunKind::Math { .. } => run.text.clone(),
        };
        let si = styles.len();
        styles.push(st);
        char_style.extend(std::iter::repeat_n(si, t.chars().count()));
        text.push_str(&t);
    }
    let cells = shape_cells(ctx, &text, &char_style, &styles, &mut faces, rtl, vertical);
    let lead = para.runs.first().map(|r| run_props(&r.props)).unwrap_or_else(|| run_props(&para.end_props));
    let lead_style = make_style(ctx, &lead, scale, opts.prompt_color);
    let lead_size = lead_style.size;
    let lead_face = lead_style.face.clone();
    // The paragraph mark, which ends the last line when no break does.
    let end_style = make_style(ctx, &run_props(&para.end_props), scale, opts.prompt_color);
    let (end_size, end_face) = (end_style.size, end_style.face.clone());
    // Bullet.
    let mut bullet_shape = None;
    let mut bullet_text = None;
    let mut bullet_advance = None;
    let mut bullet_picture = None;
    let bullet = match &props.bullet {
        Some(Bullet::Char { char }) => {
            bullet_advance = wingdings_advance(props.bullet_font.as_deref(), char)
                .or_else(|| webdings_advance(props.bullet_font.as_deref(), char))
                .or_else(|| symbol_advance(props.bullet_font.as_deref(), char));
            bullet_text = symbol_bullet_text(char, props.bullet_font.as_deref(), props.bullet_font_attrs.as_ref().and_then(|a| a.charset));
            let mut rp = lead.clone();
            if let Some(f) = &props.bullet_font {
                rp.font = Some(f.clone());
            }
            rp.bold = Some(false);
            rp.italic = Some(false);
            if let Some(c) = &props.bullet_color {
                rp.fill = Some(Fill::solid(c.clone()));
            }
            rp.size = Some(bullet_size(&props, lead_size, scale));
            rp.underline = None;
            rp.strike = None;
            rp.highlight = None;
            let mut st = make_style(ctx, &rp, scale, opts.prompt_color);
            st.baseline = 0.0;
            if char.chars().next().is_some_and(|c| mapped_marlett(&st, c)) {
                bullet_advance = Some(1.0);
            }
            // Symbol fonts (Wingdings) aren't available: map common private-use bullets.
            let ch = map_symbol_bullet(char, props.bullet_font.as_deref());
            bullet_face(db, &mut st, &ch);

            // A symbol font (Wingdings, Symbol…) that is installed draws its own glyph, found
            // at U+F000 + the character code as such fonts map them; otherwise common symbol
            // bullets are mapped to Unicode look-alikes.
            let ch = match symbol_font_char(&st.face, char, props.bullet_font.as_deref()) {
                Some(c) => c.to_string(),
                None => {
                    bullet_shape = vector_bullet(char, props.bullet_font.as_deref());
                    if let Some(em) = bullet_shape.and_then(VectorBullet::advance) {
                        bullet_advance = Some(em);
                    }
                    map_symbol_bullet(char, props.bullet_font.as_deref())
                }
            };
            bullet_face(db, &mut st, &ch);
            // A face the cascade still picks may lack the bullet: draw the dot rather than .notdef.
            let chars: Vec<char> = ch.chars().collect();
            let ch = if deckcraft_fonts::covers_cluster(&st.face, &chars) { ch } else { "•".into() };
            bullet_face(db, &mut st, &ch);
            Some((ch, st))
        }
        Some(Bullet::AutoNum { scheme, start_at }) => {
            let mut rp = lead.clone();
            if let Some(c) = &props.bullet_color {
                rp.fill = Some(Fill::solid(c.clone()));
            }
            rp.size = Some(bullet_size(&props, lead_size, scale));
            rp.underline = None;
            let mut st = make_style(ctx, &rp, scale, opts.prompt_color);
            let label = autonum(scheme, start_at.saturating_sub(1).saturating_add(number.unwrap_or(1)));
            bullet_face(db, &mut st, &label);
            Some((label, st))
        }
        Some(Bullet::Picture { media }) => {
            // Sized from the bullet size like a character bullet; the bytes travel with the
            // layout so the renderer needs no presentation to draw it.
            let size = scaled_size(bullet_size(&props, lead_size, scale), scale);
            let data = ctx.pres.media(*media).map(|m| m.data.clone());
            bullet_picture = Some(PictureBulletShaped { media: *media, data, size });
            None
        }
        _ => None,
    };
    ParaShaped {
        cells,
        styles,
        faces,
        props,
        lead_size,
        lead_face,
        end_size,
        end_face,
        bullet,
        bullet_advance,
        bullet_shape,
        bullet_text,
        bullet_picture,
        level: para.level,
        rtl,
    }
}

/// A bullet's size in points before the layout's `scale`: `buSzPts` as it is, or `buSzPct` of the
/// paragraph's drawn (already scaled and rounded) text size.
fn bullet_size(props: &ParaProps, lead_size: f64, scale: f64) -> f64 {
    props.bullet_size_points.unwrap_or(lead_size * props.bullet_size.unwrap_or(1.0) / scale)
}

/// A face that draws the bullet `label` when the bullet's own can't (circled numbers ①, arrows
/// and other symbols missing from the text font), by the usual fallback.
fn bullet_face(db: &FontDb, st: &mut Style, label: &str) {
    let chars: Vec<char> = label.chars().collect();
    if !chars.is_empty() && !deckcraft_fonts::covers_cluster(&st.face, &chars) {
        st.face = db.cascade(&chars, std::slice::from_ref(&st.face), st.style_name);
    }
}

/// Shape a logical paragraph into cells: bidi levels, per-grapheme faces, items of one level,
/// script, face and shaping style, each shaped with the whole paragraph as context.
/// A run's outer shadow, glow and reflection (inner shadows aren't drawn on text), at the
/// layout's `scale`.
/// The outer shadow a shape's text casts as its own: a shape with no visible fill and no visible
/// outline draws its outer shadow (`a:effectLst/a:outerShdw`, after inheritance) under its text,
/// as PowerPoint does. A shape with a fill or an outline keeps the shadow on its geometry.
/// The colour is resolved here, with the style colour of an effect reference.
pub(crate) fn shape_text_shadow(ctx: &Ctx, shape: &Shape) -> Option<deckcraft_model::style::Shadow> {
    let (effects, ph) = resolve::effects(ctx, shape);
    let mut shadow = effects?.outer_shadow.filter(|s| !s.inner)?;
    let (fill, _) = resolve::fill(ctx, shape);
    if fill.as_ref().is_some_and(|f| !f.is_none()) {
        return None;
    }
    let (line, _) = resolve::line(ctx, shape);
    if line.fill.as_ref().is_some_and(|f| !f.is_none()) {
        return None;
    }
    shadow.color = deckcraft_model::ColorRef::rgb(ctx.color(&shadow.color, ph));
    Some(shadow)
}

/// A run without an outer shadow of its own takes the shape's text shadow (an empty run effect
/// list included); a run's own outer shadow wins.
pub(crate) fn with_shape_shadow(mut rp: RunProps, cast: Option<&deckcraft_model::style::Shadow>) -> RunProps {
    if let Some(c) = cast
        && rp.shadow.as_ref().is_none_or(|s| s.inner)
    {
        rp.shadow = Some(c.clone());
    }
    rp
}

pub(crate) fn run_effects(ctx: &Ctx, r: &RunProps, scale: f64) -> Option<RunEffects> {
    let shadow = r.shadow.as_ref().filter(|s| !s.inner).map(|s| {
        let a = s.dir.to_radians();
        TextShadow { color: ctx.color(&s.color, None), blur: s.blur.max(0.0) * scale, dx: a.cos() * s.dist * scale, dy: a.sin() * s.dist * scale }
    });
    let glow = r.glow.as_ref().filter(|g| g.radius > 0.0).map(|g| (ctx.color(&g.color, None), g.radius * scale));
    let reflection = r.reflection.as_ref().map(|f| TextReflection {
        blur: f.blur.max(0.0) * scale,
        start_alpha: f.start_alpha.clamp(0.0, 1.0),
        end_alpha: f.end_alpha.clamp(0.0, 1.0),
        end_pos: f.end_pos.clamp(0.0, 1.0),
        dist: f.dist.max(0.0) * scale,
    });
    (shadow.is_some() || glow.is_some() || reflection.is_some()).then_some(RunEffects { shadow, glow, reflection })
}

#[allow(clippy::too_many_arguments)]
fn shape_cells(
    ctx: &Ctx,
    text: &str,
    char_style: &[usize],
    styles: &[Style],
    faces: &mut Vec<Arc<FontFace>>,
    rtl: bool,
    vertical: Upright,
) -> Vec<Cell> {
    let db = FontDb::global();
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    // Byte offset of each character (and of the end).
    let mut byte_of: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    byte_of.push(text.len());
    let char_at_byte: HashMap<usize, usize> = byte_of.iter().enumerate().map(|(i, b)| (*b, i)).collect();
    let style_rtl: Vec<bool> = styles.iter().map(|st| st.lang.as_deref().is_some_and(bidi::is_rtl_lang)).collect();
    let rtl_lang: Vec<bool> = char_style.iter().map(|&si| style_rtl.get(si).copied().unwrap_or(false)).collect();
    let levels = bidi::levels_lang(text, &chars, rtl, &rtl_lang);
    let scripts = script::resolve(&chars);
    // The characters as drawn: a run in an absent Symbol font draws its codes as their Unicode
    // equivalents, so faces are chosen for those (the paragraph's text is unchanged).
    let drawn: Vec<char> = chars
        .iter()
        .enumerate()
        .map(|(i, &c)| match styles.get(char_style.get(i).copied().unwrap_or(0)).and_then(|st| st.codes_for(c)) {
            Some(sc) => symbol_code_char(c, sc),
            None => c,
        })
        .collect();
    let mut boundary = vec![false; n];
    let mut graphemes: Vec<(usize, usize)> = Vec::new();
    for (b, g) in text.grapheme_indices(true) {
        let Some(&i) = char_at_byte.get(&b) else { continue };
        if let Some(x) = boundary.get_mut(i) {
            *x = true;
        }
        graphemes.push((i, i + g.chars().count()));
    }
    let face_index = |faces: &mut Vec<Arc<FontFace>>, f: &Arc<FontFace>| -> usize {
        if let Some(i) = faces.iter().position(|x| Arc::ptr_eq(x, f)) {
            return i;
        }
        faces.push(f.clone());
        faces.len() - 1
    };
    // A face per grapheme cluster (never split between faces).
    let mut char_face = vec![0usize; n];
    let mut chains: HashMap<(usize, FontSlot, Option<ScriptTag>), Vec<Arc<FontFace>>> = HashMap::new();
    let mut prev: Option<Arc<FontFace>> = None;
    for &(a, b) in &graphemes {
        let Some(cluster) = drawn.get(a..b) else { continue };
        let si = char_style.get(a).copied().unwrap_or(0);
        let Some(st) = styles.get(si) else { continue };
        let (sc, slot) = scripts.get(a).copied().unwrap_or((None, FontSlot::Latin));
        // Spaces, digits and punctuation stay in the face of the text before them when it can
        // draw them, so a phrase isn't cut into items at every space; not in a symbol font
        // (`a:sym`), which PowerPoint uses for the symbol codes alone (Wingdings' space is about
        // four times a text font's).
        // Emoji, and pictographs asked to look like text (U+FE0E), pick their own face.
        let neutral =
            cluster.iter().all(|c| script::script_of(*c).is_none()) && !deckcraft_fonts::is_emoji_cluster(cluster) && !cluster.contains(&'\u{FE0E}');
        // A symbol-font character (U+F0xx) with an `a:sym` font draws in that font when it's there.
        // Some installed Symbol faces (Apple's on macOS) have no private-use mapping: they map the
        // glyphs to real Unicode, so the PUA code is remapped to that character when shaping.
        let sym_face = st
            .sym
            .as_deref()
            .filter(|_| cluster.first().is_some_and(|c| ('\u{F000}'..='\u{F0FF}').contains(c)))
            .filter(|f| db.has_family(f))
            .map(|f| db.face(f, st.style_name))
            .filter(|f| covers_symbol(f, cluster.first().copied().unwrap_or(' ')));
        let chain = chains.entry((si, slot, sc)).or_insert_with(|| face_chain(ctx, st, slot, sc));
        // After a character the run's fonts lack (a ♥ in Book Antiqua drawn from a fallback face),
        // the spaces and punctuation the run's fonts draw go back to them: PowerPoint switches face
        // for the missing character alone.
        // A missing family's design look-alike does not supply the symbols `symbol_fallback` takes
        // (the original family lacks them): it counts as not covering them.
        let look_alike_symbol = st.look_alike && cluster.first().is_some_and(|c| db.symbol_fallback(*c, st.style_name).is_some());
        let covers =
            |f: &Arc<FontFace>| deckcraft_fonts::covers_cluster(f, cluster) && !(look_alike_symbol && f.family.eq_ignore_ascii_case(&st.face.family));
        let after_fallback = |p: &Arc<FontFace>| !chain.iter().any(|f| Arc::ptr_eq(f, p)) && chain.iter().any(covers);
        let face = match (sym_face, prev.as_ref()) {
            (Some(f), _) => f,
            (None, Some(p))
                if neutral
                    && !p.is_color()
                    && !is_symbol_font(&p.family)
                    && covers(p)
                    && char_style.get(a.wrapping_sub(1)) == Some(&si)
                    && !after_fallback(p) =>
            {
                p.clone()
            }
            // A symbol (♥ ▲ ▪ ●) the run's fonts lack: Arial's glyph, as PowerPoint draws it.
            // Bullets and emoji keep their own cascade.
            (None, _) => cluster
                .first()
                .filter(|_| !deckcraft_fonts::is_emoji_cluster(cluster) && !chain.iter().any(covers))
                .and_then(|c| db.symbol_fallback(*c, st.style_name))
                .filter(|f| deckcraft_fonts::covers_cluster(f, cluster))
                .unwrap_or_else(|| db.cascade(cluster, chain, st.style_name)),
        };
        let fi = face_index(faces, &face);
        for f in char_face.get_mut(a..b).into_iter().flatten() {
            *f = fi;
        }
        prev = Some(face);
    }
    let mut cells: Vec<Cell> = (0..n)
        .map(|i| Cell {
            ch: chars.get(i).copied().unwrap_or(' '),
            style: char_style.get(i).copied().unwrap_or(0),
            face: char_face.get(i).copied().unwrap_or(0),
            level: levels.get(i).copied().unwrap_or(0),
            glyphs: vec![],
            adv: 0.0,
            head: i,
            boundary: boundary.get(i).copied().unwrap_or(true),
            upright: false,
        })
        .collect();
    // In East Asian vertical text, ideographs, kana, Hangul, full-width forms and the like stand
    // upright (a whole grapheme at a time); other text lies on its side.
    if vertical != Upright::None {
        for &(a, b) in &graphemes {
            let up = chars.get(a).is_some_and(|c| if vertical == Upright::All { !c.is_whitespace() } else { is_upright(*c) });
            for c in cells.get_mut(a..b).into_iter().flatten() {
                c.upright = up;
            }
        }
    }
    // Items: maximal ranges of one level, face, script and shaping style (case mapping, language, a:sym symbol font).
    let upper = |i: usize| styles.get(char_style.get(i).copied().unwrap_or(0)).is_some_and(|st| st.caps != Caps::None);
    let lang = |i: usize| styles.get(char_style.get(i).copied().unwrap_or(0)).and_then(|st| st.lang.as_deref());
    let kern = |i: usize| styles.get(char_style.get(i).copied().unwrap_or(0)).is_some_and(|st| st.kern);
    let up = |i: usize| cells.get(i).is_some_and(|c| c.upright);
    let codes = |i: usize| {
        let c = chars.get(i).copied().unwrap_or(' ');
        styles.get(char_style.get(i).copied().unwrap_or(0)).and_then(|st| st.codes_for(c))
    };
    // Lowercase drawn as the stand-in's capitals (a missing family with small capitals by design).
    let design = |i: usize| {
        let st = styles.get(char_style.get(i).copied().unwrap_or(0));
        let face = char_face.get(i).and_then(|&f| faces.get(f));
        st.zip(face).is_some_and(|(st, f)| st.design_small_face(f))
    };
    let key = |i: usize| {
        (levels.get(i).copied(), char_face.get(i).copied(), scripts.get(i).map(|s| s.0), upper(i), lang(i), kern(i), up(i), codes(i), design(i))
    };
    let mut items: Vec<(usize, usize)> = Vec::new();
    let mut a = 0;
    while a < n {
        let mut b = a + 1;
        while b < n && key(b) == key(a) {
            b += 1;
        }
        items.push((a, b));
        a = b;
    }
    // Upright glyphs keep their horizontal forms: PowerPoint turns "、", "。" and "「" as they are
    // (no `vert` alternates).
    for (a, b) in items {
        shape_item(&mut cells, styles, faces, text, &byte_of, &char_at_byte, a..b, scripts.get(a).and_then(|s| s.0), lang(a), upper(a));
    }
    // Stacked text: each character takes one em down the line, centred across it (PowerPoint
    // stacks 18 pt Latin letters about 18 pt apart, a space only its own width).
    if vertical == Upright::All {
        for i in 0..n {
            let Some(c) = cells.get(i) else { continue };
            if !c.upright || c.head != i || c.glyphs.is_empty() {
                continue;
            }
            let size = styles.get(c.style).map(|st| st.size).unwrap_or(18.0);
            let width: f64 = (i..n).take_while(|&j| cells.get(j).is_some_and(|d| d.head == i)).filter_map(|j| cells.get(j)).map(|d| d.adv).sum();
            let pad = (size - width) / 2.0;
            if let Some(c) = cells.get_mut(i) {
                for g in &mut c.glyphs {
                    g.1 += pad;
                }
            }
            for j in i..n {
                match cells.get_mut(j) {
                    Some(d) if d.head == i => d.adv = if j == i { size } else { 0.0 },
                    _ => break,
                }
            }
        }
    }
    cells
}

/// Whether a missing Marlett face maps this code to a Unicode substitute.
fn mapped_marlett(st: &Style, ch: char) -> bool {
    st.codes_for(ch) == Some(SymbolCodes::Marlett) && symbol_code_char(ch, SymbolCodes::Marlett) != ch
}

/// Keep Marlett's one-em cells, and measured symbol-font advances, independent of substitute
/// glyph widths.
fn set_marlett_widths(cells: &[Cell], styles: &[Style], heads: &[usize], width: &mut HashMap<usize, f64>, em: impl Fn(&Cell) -> f64) {
    for &h in heads {
        let Some(cell) = cells.get(h) else { continue };
        let Some(st) = styles.get(cell.style) else { continue };
        if mapped_marlett(st, cell.ch) {
            width.insert(h, em(cell));
        } else if let Some(SymbolCodes::Dingbats(font)) = st.codes_for(cell.ch)
            && let Some(adv) = wingdings_advance(Some(font.family()), &cell.ch.to_string())
        {
            // The look-alike of an absent Wingdings code advances by Wingdings' own glyph, as bullets do.
            width.insert(h, em(cell) * adv);
        } else if st.codes_for(cell.ch) == Some(SymbolCodes::Symbol)
            && let Some(adv) = symbol_advance(Some("Symbol"), &cell.ch.to_string())
        {
            // The look-alike of an absent Symbol code advances by Symbol's own measured glyph.
            width.insert(h, em(cell) * adv);
        }
    }
}

/// A character in capitals (`cap="all"`/`"small"`): its uppercase when that is one character.
/// PowerPoint leaves characters whose capital is a sequence as they are: "ß" stays "ß" (not "SS"),
/// "ﬁ" and "ŉ" stay.
pub(crate) fn caps_char(ch: char) -> char {
    let mut up = ch.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => ch,
    }
}

/// Does `c` stand upright in East Asian vertical text? Ideographs, kana, Hangul, Bopomofo, CJK
/// symbols and punctuation, full-width forms, enclosed and compatibility CJK, circled numbers
/// and emoji (Unicode's Vertical_Orientation U and T, roughly); Latin, digits and the rest of the
/// half-width text lie on their side as in `vert`.
pub(crate) fn is_upright(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF
            | 0x2460..=0x24FF
            | 0x2E80..=0x2FFF
            | 0x3000..=0x303F
            | 0x3040..=0x30FF
            | 0x3100..=0x312F
            | 0x3130..=0x318F
            | 0x3190..=0x31FF
            | 0x3200..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA960..=0xA97F
            | 0xAC00..=0xD7FF
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE1F
            | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F000..=0x1FAFF
            | 0x20000..=0x3FFFF
    )
}

/// Which characters stand upright in vertical text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Upright {
    /// None (horizontal text, vert, vert270, mongolianVert).
    None,
    /// Ideographs, kana and the like (eaVert).
    Cjk,
    /// Every character, one under the other (wordArtVert).
    All,
}

/// Size of superscript and subscript text relative to the run's size.
pub(crate) const SUB_SUPER: f64 = 0.66;

/// Size, relative to the run's size, that sets the height of a line of superscript or subscript
/// text. PowerPoint spaces lines of 24 pt text at baseline -25 % 19.2 pt apart, as plain 16 pt
/// text: the line is as tall as two thirds of the nominal size, and the shift moves the glyphs
/// within it without adding height.
pub(crate) const SUB_SUPER_LINE: f64 = 2.0 / 3.0;

/// The OpenType features to change from the shaper's defaults for an item, as PowerPoint draws
/// it: kerning only where the run asks for it (`kern`), and no standard or contextual ligatures or
/// contextual alternates (`calt`) in Latin, Greek and Cyrillic ("fi", "ffi" and Calibri's "ti"
/// stay apart, "--" stays two hyphens and "->" is not an arrow). Other scripts need their
/// ligatures and alternates (Arabic lam-alef), and emoji sequences are joined by them. Text with
/// no script of its own (punctuation and symbols only, such as "<-->") takes no contextual
/// alternates either.
pub(crate) fn shaping_features(cells: &[Cell], styles: &[Style], script: Option<ScriptTag>) -> Vec<deckcraft_fonts::Feature> {
    let mut f = vec![];
    if !cells.first().and_then(|c| styles.get(c.style)).is_some_and(|st| st.kern) {
        f.extend(deckcraft_fonts::feature("-kern"));
    }
    let alphabetic = matches!(script.as_ref(), Some(b"Latn" | b"Grek" | b"Cyrl"));
    let emoji = cells.iter().any(|c| matches!(c.ch as u32, 0x200D | 0x20E3 | 0xFE0F | 0x2600..=0x27BF | 0x1F000..=0x1FAFF | 0xE0020..=0xE007F));
    if alphabetic && !emoji {
        f.extend(deckcraft_fonts::feature("-liga"));
        f.extend(deckcraft_fonts::feature("-clig"));
    }
    if (alphabetic || script.is_none()) && !emoji {
        f.extend(deckcraft_fonts::feature("-calt"));
    }
    f
}

/// Pair kerning of a kerned run in a measured family: the substitute's own kerning was replaced by
/// the table widths, so the family's measured pairs are added back as space after the left letter
/// (its glyphs stay put). Pairs stay within one item (cluster `heads`, the item ending at `end`),
/// one measured table and one character per cluster, and never end in whitespace (a line ending
/// there must not widen). The caller skips RTL items: the tables are Latin.
#[allow(clippy::too_many_arguments)]
fn add_measured_kern(
    cells: &[Cell],
    styles: &[Style],
    face: &Arc<FontFace>,
    heads: &[usize],
    end: usize,
    upper: bool,
    width: &mut HashMap<usize, f64>,
    scale_of: impl Fn(&Cell) -> f64,
) {
    for (hi, pair) in heads.windows(2).enumerate() {
        let &[h, n] = pair else { continue };
        let n_end = heads.get(hi + 2).copied().unwrap_or(end).min(end);
        if n != h + 1 || n_end != n + 1 {
            continue;
        }
        let (Some(a), Some(b)) = (cells.get(h), cells.get(n)) else { continue };
        let Some(st) = styles.get(a.style).filter(|st| st.kern && Arc::ptr_eq(&st.face, face)) else { continue };
        let Some(m) = st.measured else { continue };
        let same =
            styles.get(b.style).filter(|sb| Arc::ptr_eq(&sb.face, face)).and_then(|sb| sb.measured).is_some_and(|mb| mb.table_id() == m.table_id());
        let (ca, cb) = if upper { (caps_char(a.ch), caps_char(b.ch)) } else { (a.ch, b.ch) };
        if !same || cb.is_whitespace() {
            continue;
        }
        let k = m.kern(ca, cb) * scale_of(a);
        if k == 0.0 || !k.is_finite() {
            continue;
        }
        if let Some(w) = width.get_mut(&h) {
            *w = (*w + k).max(0.0);
        }
    }
}

/// Shape cells `range` (one item) and hang each cluster's glyphs on its first cell, sharing the
/// cluster's advance among its graphemes (by the ligature's GDEF carets when it has them).
#[allow(clippy::too_many_arguments)]
fn shape_item(
    cells: &mut [Cell],
    styles: &[Style],
    faces: &[Arc<FontFace>],
    text: &str,
    byte_of: &[usize],
    char_at_byte: &HashMap<usize, usize>,
    range: std::ops::Range<usize>,
    script: Option<ScriptTag>,
    lang: Option<&str>,
    upper: bool,
) {
    let Some(first) = cells.get(range.start) else { return };
    let (fi, level) = (first.face, first.level);
    let Some(face) = faces.get(fi) else { return };
    let rtl = level % 2 == 1;
    let (Some(&b0), Some(&b1)) = (byte_of.get(range.start), byte_of.get(range.end)) else { return };
    let features = shaping_features(cells.get(range.clone()).unwrap_or(&[]), styles, script);
    let params = ShapeParams { features: &features, rtl, script, language: lang };
    let sym = styles.get(first.style).and_then(|st| st.sym.as_deref());
    let st = styles.get(first.style);
    let design = st.is_some_and(|st| st.design_small_face(face));
    let glyphs = deckcraft_fonts::shape_range(face, text, b0..b1, &params, |ch| {
        let ch = if upper || design { caps_char(ch) } else { ch };
        let ch = st.and_then(|st| st.codes_for(ch)).map_or(ch, |sc| symbol_code_char(ch, sc));
        symbol_map_char(face, ch, sym).unwrap_or(ch)
    });
    let upem = face.upem.max(1.0);
    // The scale of a cell's glyphs before a design small capital is made smaller (see below).
    let full_scale_of = |cell: &Cell| {
        let st = styles.get(cell.style);
        let size = st.map(|s| s.size).unwrap_or(18.0);
        let small = st.is_some_and(|s| s.caps == Caps::Small) && cell.ch.is_lowercase();
        let size = if small { size * 0.8 } else { size };
        // Superscript and subscript glyphs are drawn at two thirds of the size, so they advance by
        // two thirds too.
        let size = if st.is_some_and(|s| s.baseline != 0.0) { size * SUB_SUPER } else { size };
        size / upem
    };
    // A design small capital (lowercase in a missing Copperplate Gothic) is the stand-in's capital
    // drawn at `DESIGN_SMALL_CAP_SCALE`, and advances by that capital at the same scale unless
    // the family's measured widths have the letter.
    let design_small = |cell: &Cell| styles.get(cell.style).is_some_and(|st| st.design_small_cap(face, cell.ch));
    let scale_of = |cell: &Cell| {
        let s = full_scale_of(cell);
        if design_small(cell) { s * deckcraft_fonts::DESIGN_SMALL_CAP_SCALE } else { s }
    };
    // Cluster heads in this item, ascending; each cluster spans to the next head.
    let mut heads: Vec<usize> = glyphs.iter().filter_map(|g| char_at_byte.get(&g.cluster).copied()).filter(|h| range.contains(h)).collect();
    heads.sort_unstable();
    heads.dedup();
    let mut width: HashMap<usize, f64> = HashMap::new();
    let mut lig: HashMap<usize, (u32, usize)> = HashMap::new();
    for g in &glyphs {
        let Some(&h) = char_at_byte.get(&g.cluster) else { continue };
        let Some(cell) = cells.get_mut(h) else { continue };
        if matches!(cell.ch, '\t'..='\u{b}') {
            continue;
        }
        let s = scale_of(cell);
        let w = width.entry(h).or_insert(0.0);
        cell.glyphs.push((g.gid, *w + g.x_offset as f64 * s, -(g.y_offset as f64) * s));
        *w += g.x_advance as f64 * s;
        let e = lig.entry(h).or_insert((g.gid, 0));
        e.1 += 1;
    }
    // A family PowerPoint always has but we draw with a substitute (Comic Sans MS or Verdana in a substitute)
    // advances by PowerPoint's measured widths. Each glyph is centred in its wider (or narrower)
    // cell: unlike scaling, that keeps the substitute's letter shapes, and unlike drawing at the
    // cell's start, the gaps between letters stay even. A kerned run then adds the pairs of the
    // family's measured kern table (below); unkerned runs advance by the plain sums.
    for (hi, &h) in heads.iter().enumerate() {
        let end = heads.get(hi + 1).copied().unwrap_or(range.end).min(range.end);
        let Some(cell) = cells.get(h) else { continue };
        let Some(m) = styles.get(cell.style).filter(|st| Arc::ptr_eq(&st.face, face)).and_then(|st| st.measured) else { continue };
        let Some(&old) = width.get(&h) else { continue };
        let s = scale_of(cell);
        if s <= 0.0 || !s.is_finite() {
            continue;
        }
        let chars: Vec<char> = cells.get(h..end).unwrap_or(&[]).iter().map(|c| if upper { caps_char(c.ch) } else { c.ch }).collect();
        // A design small capital's measured width is its full-size width (PowerPoint's font has
        // the small capital at that width); without one it keeps its scaled capital's advance.
        let s = if design_small(cell) { full_scale_of(cell) } else { s };
        if s <= 0.0 || !s.is_finite() {
            continue;
        }
        let new = m.cluster_advance(&chars, old / s) * s;
        if !new.is_finite() || new < 0.0 {
            continue;
        }
        // A stand-in narrowed to the family's widths is centred as it would be unnarrowed, so the
        // narrowing changes only how wide each outline is drawn, not where it starts.
        let narrowing = face.stand_in_narrowing();
        let unnarrowed = if narrowing.is_finite() && narrowing > 0.0 { old / narrowing } else { old };
        let shift = (new - unnarrowed) / 2.0;
        if let Some(cell) = cells.get_mut(h) {
            for g in &mut cell.glyphs {
                g.1 += shift;
            }
        }
        width.insert(h, new);
    }
    // Pair kerning of a kerned run in a measured family (see `add_measured_kern`).
    if !rtl {
        add_measured_kern(cells, styles, face, &heads, range.end, upper, &mut width, scale_of);
    }
    // Complex-script letters of a family with measured widths for them (Hebrew in Arial) advance
    // by those widths whichever face draws them: the run's family has no such letters in its
    // substitute, so a fallback face draws them. Centred in the new cell like the pass above.
    for (hi, &h) in heads.iter().enumerate() {
        let end = heads.get(hi + 1).copied().unwrap_or(range.end).min(range.end);
        let Some(cell) = cells.get(h) else { continue };
        let Some((family, bold, italic)) = styles.get(cell.style).and_then(|st| st.cs_measured.as_ref()) else { continue };
        let Some(&old) = width.get(&h) else { continue };
        let Some(head) = deckcraft_fonts::measured_cs_advance(family, *bold, *italic, cell.ch) else { continue };
        // The rest of the cluster may only be marks (points), which add no advance.
        let mut milli = u32::from(head);
        let mut ok = true;
        for c in cells.get(h + 1..end).unwrap_or(&[]) {
            match deckcraft_fonts::measured_cs_advance(family, *bold, *italic, c.ch) {
                Some(w) => milli = milli.saturating_add(u32::from(w)),
                None if is_hebrew_mark(c.ch) => {}
                None => ok = false,
            }
        }
        let s = scale_of(cell);
        if !ok || s <= 0.0 || !s.is_finite() {
            continue;
        }
        let new = f64::from(milli) / 1000.0 * s * upem;
        if !new.is_finite() {
            continue;
        }
        let shift = (new - old) / 2.0;
        if let Some(cell) = cells.get_mut(h) {
            for g in &mut cell.glyphs {
                g.1 += shift;
            }
        }
        width.insert(h, new);
    }
    set_marlett_widths(cells, styles, &heads, &mut width, |cell| full_scale_of(cell) * upem);
    for (hi, &h) in heads.iter().enumerate() {
        let end = heads.get(hi + 1).copied().unwrap_or(range.end).min(range.end);
        let w = width.get(&h).copied().unwrap_or(0.0);
        for c in cells.get_mut(h..end).into_iter().flatten() {
            c.head = h;
        }
        let stops: Vec<usize> = (h..end).filter(|&i| i == h || cells.get(i).is_some_and(|c| c.boundary)).collect();
        let m = stops.len().max(1);
        // Visual widths of the cluster's graphemes, left to right.
        let mut bounds = vec![0.0];
        if m > 1
            && let Some(&(gid, 1)) = lig.get(&h)
        {
            let s = cells.get(h).map(scale_of).unwrap_or(0.0);
            let carets = deckcraft_fonts::ligature_carets(face, gid);
            if carets.len() + 1 >= m {
                bounds.extend(carets.iter().take(m - 1).map(|c| (*c as f64 * s).clamp(0.0, w)));
            }
        }
        if bounds.len() != m {
            bounds = (0..m).map(|j| w * j as f64 / m as f64).collect();
        }
        bounds.push(w);
        for (j, &i) in stops.iter().enumerate() {
            let vj = if rtl { m - 1 - j } else { j };
            let share = bounds.get(vj + 1).copied().unwrap_or(w) - bounds.get(vj).copied().unwrap_or(0.0);
            if let Some(c) = cells.get_mut(i) {
                c.adv = share.max(0.0);
            }
        }
    }
    // Tracking (character spacing) after every drawn grapheme and space.
    for i in range {
        let Some(c) = cells.get(i) else { continue };
        let drawn = cells.get(c.head).is_some_and(|hd| !hd.glyphs.is_empty());
        if c.boundary
            && (drawn || c.ch == ' ')
            && let Some(sp) = styles.get(c.style).map(|s| s.spacing)
            && let Some(c) = cells.get_mut(i)
        {
            c.adv += sp;
        }
    }
}

/// A Hebrew point or cantillation mark (combining, no advance of its own), not a punctuation sign
/// of the block (maqaf, paseq, sof pasuq, nun hafukha).
fn is_hebrew_mark(c: char) -> bool {
    matches!(c, '\u{0591}'..='\u{05C7}') && !matches!(c, '\u{05BE}' | '\u{05C0}' | '\u{05C3}' | '\u{05C6}')
}
