use super::geometry::{blur, color, pre_translate, scale_of};
use super::opts::{ParaState, ShapeState, TextStates};
use super::slide::color_glyph;
use super::*;

/// The prompt shown in an empty placeholder, formatted like its content would be.
pub(crate) fn prompt_body(rctx: &Ctx, s: &Shape, kind: PhType) -> TextBody {
    // Layout/master prompt text when the layout supplies a custom one.
    let (lp, _) = resolve::parents(rctx, s);
    let custom = lp.and_then(|l| l.ph.as_ref().filter(|p| p.has_custom_prompt).and(l.text.as_ref())).filter(|t| !t.is_empty());
    if let Some(t) = custom {
        return t.clone();
    }
    if matches!(rctx.owner, resolve::Owner::Layout | resolve::Owner::Master) {
        return TextBody::default();
    }
    let txt = kind.prompt();
    if txt.is_empty() || kind.is_footer_kind() {
        return TextBody::default();
    }
    let mut t = TextBody::from_text(txt);
    if matches!(kind, PhType::Picture | PhType::Chart | PhType::Table | PhType::Media | PhType::Diagram | PhType::ClipArt) {
        t.body.anchor = Some(deckcraft_model::text::Anchor::Bottom);
        if let Some(p) = t.paragraphs.first_mut() {
            p.props.align = Some(deckcraft_model::text::Align::Center);
            p.props.bullet = Some(deckcraft_model::text::Bullet::None);
            p.props.margin_left = Some(0.0);
            p.props.indent = Some(0.0);
            for r in &mut p.runs {
                r.props.size = Some(14.0);
            }
        }
    }
    t
}

/// Most path elements this thread's glyph cache retains. Its entries are shared with the font
/// cache, but they stay alive here after that cache evicts them, so they are bounded by elements.
const GLYPH_CACHE_MAX_ELEMENTS: usize = 1 << 22;

thread_local! {
    /// The cached outlines, and the path elements they hold.
    static GLYPH_CACHE: std::cell::RefCell<(HashMap<(u32, u32), Arc<BezPath>>, usize)> = std::cell::RefCell::new((HashMap::new(), 0));
}

pub(crate) fn glyph(face: &deckcraft_fonts::FontFace, gid: u32) -> Arc<BezPath> {
    let key = (face.id(), gid);
    if let Some(p) = GLYPH_CACHE.with(|c| c.borrow().0.get(&key).cloned()) {
        return p;
    }
    let p = FontDb::global().outline(face, gid);
    GLYPH_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let n = p.elements().len();
        if c.0.len() > 200_000 || c.1.saturating_add(n) > GLYPH_CACHE_MAX_ELEMENTS {
            c.0.clear();
            c.1 = 0;
        }
        c.1 += n;
        c.0.insert(key, p.clone());
    });
    p
}

/// Draw a text body into shape space `m` within the text rect.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(ctx: &mut dyn Canvas, rctx: &Ctx, s: &Shape, body: &TextBody, tr: Rect, m: Affine, fields: &dyn Fields, prompt: Option<Rgba>) {
    let l = deckcraft_text::layout(rctx, s, body, &Opts { rect: tr, fields, prompt_color: prompt, no_shrink: false });
    draw_layout(ctx, &l, tr, m);
}

/// Add transient list markers to an editor layout, using the document's own bullet glyphs.
pub(crate) fn preview_empty_bullets(l: &mut deckcraft_text::TextLayout) {
    for mut run in l.empty_bullets.drain(..) {
        run.color = Rgba::rgb(0xB3, 0xB3, 0xB3);
        run.alpha = 1.0;
        l.runs.push(run);
    }
}

/// The stroke of a text outline `width` wide (in the units of the path it is drawn on) with the
/// dash pattern `dash` (multiples of the width; empty = solid).
pub(crate) fn outline_stroke(path: &BezPath, width: f64, dash: &[f64]) -> kurbo::Stroke {
    let mut sk = kurbo::Stroke::new(width.max(0.0)).with_join(kurbo::Join::Round);
    let pat: Vec<f64> = dash.iter().map(|v| v * width).collect();
    let pat = crate::stroke::limit_dash_count(path, pat);
    if !pat.is_empty() && pat.iter().all(|v| v.is_finite() && *v > 0.0) {
        sk = sk.with_dashes(0.0, pat);
    }
    sk
}

/// Where text laid out in text rect `tr` is drawn, for a shape drawn with `m` (shape-local →
/// output): `m`, without mirroring, then the layout's `rotation` about the rect's centre.
///
/// Flips mirror a shape's geometry, never its text. When `m` reflects (flipH or flipV, the shape's
/// own or a group's) the text rect keeps its mirrored place and the text is mirrored back about
/// the rect's centre: a flipH shape's text stays readable and a flipV shape's text is turned 180°
/// (both flips: 180°), as in PowerPoint. Rendering, hit testing and the caret all use this.
pub fn text_transform(m: Affine, tr: Rect, rotation: f64) -> Affine {
    let c = tr.center().to_vec2();
    let mut t = m;
    if m.determinant() < 0.0 && c.is_finite() {
        t = t * Affine::translate(c) * Affine::scale_non_uniform(-1.0, 1.0) * Affine::translate(-c);
    }
    if rotation != 0.0 && rotation.is_finite() && c.is_finite() {
        t = t * Affine::translate(c) * Affine::rotate(rotation.to_radians()) * Affine::translate(-c);
    }
    t
}

/// The WordArt warp of `s`'s text over its text rectangle `tr`, if it has one DeckCraft draws.
pub fn text_warp(rctx: &Ctx, s: &Shape, tr: Rect) -> Option<deckcraft_geom::warp::Warp> {
    let bp = resolve::body(rctx, s);
    let name = bp.warp.as_deref()?;
    deckcraft_geom::warp::warp(name, &bp.warp_adj, tr)
}

/// Draw an already laid-out text block.
pub fn draw_layout(ctx: &mut dyn Canvas, l: &deckcraft_text::TextLayout, tr: Rect, m: Affine) {
    draw_layout_with(ctx, l, tr, m, &[]);
}

/// Apply Desaturate after layout, where every run already has its own resolved colours.
pub(crate) fn desaturate_layout(layout: &mut deckcraft_text::TextLayout, state: &ShapeState, ctx: &Ctx) {
    use deckcraft_anim::desaturate_color;

    if state.text_desaturation <= 0.0 && state.paras.iter().all(|(_, p)| p.text_desaturation <= 0.0) {
        return;
    }
    let amount = |para| {
        let extra = state.paras.iter().find(|(i, _)| *i == para).map_or(0.0, |(_, p)| p.text_desaturation);
        combined_desaturation(state.text_desaturation, extra)
    };
    for run in &mut layout.runs {
        let amount = amount(run.para);
        if amount <= 0.0 {
            continue;
        }
        run.color = desaturate_color(run.color, amount);
        if let Some((color, _)) = &mut run.outline {
            *color = desaturate_color(*color, amount);
        }
        if let Some(gradient) = &mut run.gradient {
            for stop in &mut Arc::make_mut(gradient).stops {
                stop.color = deckcraft_model::ColorRef::rgb(desaturate_color(ctx.color(&stop.color, None), amount));
            }
        }
    }
    for deco in layout.decos.iter_mut().filter(|d| !d.behind) {
        deco.color = desaturate_color(deco.color, amount(deco.para));
    }
}

fn combined_desaturation(shape: f64, paragraph: f64) -> f64 {
    shape + (1.0 - shape) * paragraph
}

/// Draw a laid-out text block with per-paragraph animation states.
pub fn draw_layout_with(ctx: &mut dyn Canvas, l: &deckcraft_text::TextLayout, tr: Rect, m: Affine, paras: &[(usize, ParaState)]) {
    draw_layout_states(ctx, l, tr, m, TextStates { paras, units: &[] });
}

/// Draw a laid-out text block with per-paragraph and per-unit (word or letter) animation states.
/// A glyph's state never moves the others: hiding a letter leaves the line as it is.
pub fn draw_layout_states(ctx: &mut dyn Canvas, l: &deckcraft_text::TextLayout, tr: Rect, m: Affine, states: TextStates) {
    draw_animated_layout(ctx, l, tr, m, states, 0.0);
}

/// [`draw_layout_states`] for a layout that already carries animated text colours; pass the same
/// amount to any glyph's own palette.
pub(crate) fn draw_animated_layout(
    ctx: &mut dyn Canvas,
    l: &deckcraft_text::TextLayout,
    tr: Rect,
    m: Affine,
    states: TextStates,
    text_desaturation: f64,
) {
    let para = |i: usize| states.para(i);
    let m = text_transform(m, tr, l.rotation);
    let lines_of = LineIndex::new(l);
    let deco = |ctx: &mut dyn Canvas, d: &deckcraft_text::Deco| {
        let ps = para(d.para);
        if !ps.visible || ps.opacity <= 0.001 {
            return;
        }
        ctx.set_transform(m * Affine::translate(ps.offset));
        ctx.set_paint(color(d.color, ps.opacity));
        fill_deco(ctx, d);
    };
    for d in l.decos.iter().filter(|d| d.behind) {
        deco(ctx, d);
    }
    // Text shadows, then glows, under all the text.
    for pass in [TextEffect::Shadow, TextEffect::Glow] {
        for run in &l.runs {
            let ps = para(run.para);
            if ps.visible && ps.opacity > 0.001 {
                let place = |gi: usize| {
                    let g = states.glyph(run, gi);
                    (g.visible && g.opacity > 0.001).then(|| g.offset - ps.offset)
                };
                text_effect(ctx, run, pass, m * Affine::translate(ps.offset), ps.opacity, &place);
            }
        }
        if pass == TextEffect::Shadow {
            for d in l.decos.iter().filter(|d| d.shadow.is_some()) {
                let ps = para(d.para);
                if ps.visible && ps.opacity > 0.001 {
                    deco_shadow(ctx, d, m * Affine::translate(ps.offset), ps.opacity);
                }
            }
        }
    }
    // Reflections over those, still under the text.
    for run in l.runs.iter().filter(|r| r.effects.is_some_and(|fx| fx.reflection.is_some())) {
        let ps = para(run.para);
        if ps.visible && ps.opacity > 0.001 {
            text_reflection(ctx, l, run, m * Affine::translate(ps.offset), ps.opacity, tr);
        }
    }
    for pb in &l.picture_bullets {
        let ps = para(pb.para);
        if ps.visible && ps.opacity > 0.001 {
            picture_bullet(ctx, pb, m * Affine::translate(ps.offset), ps.opacity);
        }
    }
    // Bullets drawn as shapes: vector canvases write their text, invisibly; pixels show nothing.
    for run in &l.bullet_text {
        let ps = para(run.para);
        if ps.visible && ps.opacity > 0.001 {
            let text = l.texts.get(run.para).map_or("", String::as_str);
            ctx.glyph_run(run, text, m * Affine::translate(ps.offset), ps.opacity);
        }
    }
    for run in &l.runs {
        if (run.alpha <= 0.0 || run.color.a == 0) && run.outline.is_none() {
            continue;
        }
        if states.units.is_empty() {
            let ps = para(run.para);
            if !ps.visible || ps.opacity <= 0.001 {
                continue;
            }
            // Vector canvases draw plain runs as real text; gradient and picture fills and colour
            // glyphs (emoji) are drawn below, glyph by glyph.
            let text = l.texts.get(run.para).map_or("", String::as_str);
            if run.gradient.is_none()
                && run.picture.is_none()
                && !run.face.is_color()
                && ctx.glyph_run(run, text, m * Affine::translate(ps.offset), ps.opacity)
            {
                continue;
            }
        }
        if let Some(pic) = run.picture.as_deref()
            && picture_run(ctx, l, &lines_of, run, pic, tr, m, &states)
        {
            continue;
        }
        // A gradient fill starts over on every line and spans that line's text (from its top to
        // its bottom, from its first to its last character), as in PowerPoint.
        let mut grads: Vec<((usize, u64), Paint)> = Vec::new();
        for (gi, (gid, x, y)) in run.glyphs.iter().enumerate() {
            let ps = states.glyph(run, gi);
            if !ps.visible || ps.opacity <= 0.001 {
                continue;
            }
            let at = m * Affine::translate(ps.offset) * glyph_place(run, *gid, *x, *y);
            let desaturation = combined_desaturation(text_desaturation, ps.text_desaturation);
            let Some(g) = run.gradient.as_ref().filter(|g| !g.stops.is_empty()) else {
                draw_glyph_with(ctx, run, *gid, at, ps.opacity, None, desaturation);
                continue;
            };
            let key = (lines_of.line_at(run.para, *y), ps.opacity.to_bits());
            if !grads.iter().any(|(k, _)| *k == key) {
                let bounds = l.lines.get(key.0).and_then(line_bounds).unwrap_or(tr);
                grads.push((key, text_gradient(g, bounds, run.alpha * ps.opacity)));
            }
            let fill = grads.iter().find(|(k, _)| *k == key).map(|(_, g)| (g, Affine::translate((-*x, -*y))));
            draw_glyph_with(ctx, run, *gid, at, ps.opacity, fill, desaturation);
        }
    }
    for d in l.decos.iter().filter(|d| !d.behind) {
        deco(ctx, d);
    }
}

/// Draw `run` filled with its picture `pic`, laid out over each line's text box as a gradient
/// fill is (see `text_gradient`): the glyph outlines of a line clip the picture drawn over that
/// box. `false` (nothing drawn) when the picture can't be read, so the run's colour stands in.
#[allow(clippy::too_many_arguments)]
fn picture_run(
    ctx: &mut dyn Canvas,
    l: &deckcraft_text::TextLayout,
    lines_of: &LineIndex,
    run: &deckcraft_text::GlyphRun,
    pic: &deckcraft_text::TextPicture,
    tr: Rect,
    m: Affine,
    states: &TextStates,
) -> bool {
    if !(crate::metafile::is_metafile(&pic.data) || crate::images::natural_size(&pic.data).is_some()) {
        return false;
    }
    if run.alpha > 0.0 {
        let k = run.size / run.face.upem.max(1.0);
        let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
        // The glyph outlines in text space, one path per line and animation state.
        let mut groups: Vec<((usize, u64, u64, u64), BezPath)> = Vec::new();
        for (gi, (gid, x, y)) in run.glyphs.iter().enumerate() {
            let ps = states.glyph(run, gi);
            if !ps.visible || ps.opacity <= 0.001 {
                continue;
            }
            let outline = glyph(&run.face, *gid);
            if outline.elements().is_empty() {
                continue;
            }
            let mut placed = (*outline).clone();
            placed.apply_affine(glyph_place(run, *gid, *x, *y) * skew * Affine::scale(k));
            let key = (lines_of.line_at(run.para, *y), ps.opacity.to_bits(), ps.offset.x.to_bits(), ps.offset.y.to_bits());
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, path)) => path.extend(placed),
                None => groups.push((key, placed)),
            }
        }
        for ((line, opacity, ox, oy), path) in &groups {
            let alpha = (run.alpha * f64::from_bits(*opacity)).clamp(0.0, 1.0);
            let at = m * Affine::translate((f64::from_bits(*ox), f64::from_bits(*oy)));
            let bounds = l.lines.get(*line).and_then(line_bounds).unwrap_or(tr);
            ctx.set_transform(at);
            ctx.push_layer(Some(path), (alpha < 0.999).then_some(alpha as f32));
            paint::picture_bytes(ctx, &pic.data, &pic.fill, bounds, at, None);
            ctx.pop_layer();
        }
    }
    // The text outline on top, as on any run.
    if run.outline.is_some() {
        let bare = deckcraft_text::GlyphRun { alpha: 0.0, picture: None, gradient: None, ..run.clone() };
        for (gi, (gid, x, y)) in run.glyphs.iter().enumerate() {
            let ps = states.glyph(run, gi);
            if ps.visible && ps.opacity > 0.001 {
                draw_glyph(ctx, &bare, *gid, m * Affine::translate(ps.offset) * glyph_place(run, *gid, *x, *y), ps.opacity);
            }
        }
    }
    true
}

/// Draws a picture bullet at its height, its width following the picture's aspect ratio from
/// the paragraph's start edge. Missing or undecodable pictures draw nothing.
fn picture_bullet(ctx: &mut dyn Canvas, pb: &deckcraft_text::PictureBullet, m: Affine, opacity: f64) {
    let Some(data) = pb.data.as_ref() else { return };
    let h = pb.rect.height();
    if !(h > 0.0 && h.is_finite()) {
        return;
    }
    let want = (h * crate::scale_of(m)).clamp(1.0, 4096.0);
    let Some(pm) = crate::images::decode_for(data, want, &deckcraft_model::style::PictureAdjust::default()) else { return };
    let (iw, ih) = (f64::from(pm.width()), f64::from(pm.height()));
    if iw < 1.0 || ih < 1.0 {
        return;
    }
    let w = h * iw / ih;
    let x0 = if pb.rtl { pb.rect.x1 - w } else { pb.rect.x0 };
    let t = m * Affine::translate((x0, pb.rect.y0)) * Affine::scale_non_uniform(w / iw, h / ih);
    ctx.set_transform(t);
    ctx.draw_image(&CanvasImage { width: iw, height: ih, pixmap: Some(pm), encoded: None }, opacity.clamp(0.0, 1.0));
}

/// The frame a text body's own camera turns: the laid-out lines' block (top of the first line to
/// the bottom of the last) across the text rect `tr`'s width, in unrotated text space; `tr` when
/// nothing is laid out. PowerPoint turns 3-D body text about its own centre, so top-anchored text
/// stays near the top.
pub(crate) fn text_block_rect(l: &deckcraft_text::TextLayout, tr: Rect) -> Rect {
    let (y0, y1) = l.lines.iter().filter_map(line_bounds).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), r| (a.min(r.y0), b.max(r.y1)));
    let r = Rect::new(tr.x0, y0, tr.x1, y1);
    if r.is_finite() && r.width() > 0.0 && r.height() > 0.0 { r } else { tr }
}

/// `m` with the text body's own camera (`bodyPr` `scene3d`, kept as `raw`) turning the text in its
/// block `frame` (`text_block_rect`) about the frame's centre, as `camera::affine` turns a shape (an
/// orthographic tilt of `lat`: the text's height times cos(lat), as PowerPoint draws it); `m` when
/// the camera faces the text. The shape's own camera, if any, is already in `m`.
pub(crate) fn body_camera(m: Affine, frame: Rect, raw: Option<&str>) -> Affine {
    let turn = raw.and_then(crate::camera::from_raw).and_then(|c| crate::camera::affine(&c, frame.width(), frame.height()));
    match turn {
        Some(t) => m * Affine::translate(frame.origin().to_vec2()) * t * Affine::translate(-frame.origin().to_vec2()),
        None => m,
    }
}

/// The extrusion sides of 3-D text (`bodyPr` `scene3d` + `sp3d`, kept as `raw`), drawn behind
/// the glyphs: each run's glyph outlines, turned by the camera as the faces are (`body_camera`),
/// swept towards the back face the camera's view of the depth away (10 pt under a 30° tilt: 5 pt
/// above), the text block `frame` (`text_block_rect`) as the frame, inside the text rect `tr`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_extrusion(
    ctx: &mut dyn Canvas,
    rctx: &Ctx,
    l: &deckcraft_text::TextLayout,
    tr: Rect,
    frame: Rect,
    m: Affine,
    raw: &str,
    paras: &[(usize, ParaState)],
) {
    let Some(ex) = crate::extrude::from_raw(raw) else { return };
    let (w, h) = (frame.width(), frame.height());
    let turned =
        crate::camera::from_raw(raw).and_then(|cam| crate::camera::affine(&cam, w, h).filter(|t| t.determinant().abs() > 1e-9).map(|t| (cam, t)));
    let turn = turned.map(|(_, t)| t);
    let oblique = if turn.is_none() { crate::camera::legacy_oblique(raw) } else { None };
    if turn.is_none() && oblique.is_none() {
        return;
    }
    let lit = match oblique {
        Some(_) => crate::light::Lighting::legacy_oblique(raw).unwrap_or_else(|| crate::light::Lighting::from_raw(raw)),
        None => crate::light::Lighting::from_raw(raw),
    };
    let m = text_transform(m, tr, l.rotation);
    let origin = Affine::translate(-frame.origin().to_vec2());
    for run in &l.runs {
        let filled = run.alpha > 0.0 && run.color.a != 0;
        // Under a legacy oblique camera an unfilled run still sweeps its outline's colour.
        if !filled && (oblique.is_none() || run.outline.is_none()) {
            continue;
        }
        let ps = paras.iter().find(|(p, _)| *p == run.para).map(|(_, s)| *s).unwrap_or_default();
        if !ps.visible || ps.opacity <= 0.001 {
            continue;
        }
        let k = run.size / run.face.upem.max(1.0);
        let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
        let mut outline = BezPath::new();
        for (gid, x, y) in &run.glyphs {
            let at = origin * Affine::translate(ps.offset) * glyph_place(run, *gid, *x, *y) * skew * Affine::scale(k);
            for el in glyph(&run.face, *gid).elements() {
                outline.push(at * *el);
            }
        }
        if outline.elements().is_empty() {
            continue;
        }
        let pre = m * Affine::translate(frame.origin().to_vec2());
        match (turned, oblique) {
            (Some((cam, turn)), _) => {
                let side = crate::extrude::side_color(rctx, &ex, Some(run.color));
                crate::extrude::draw(ctx, &outline, w, h, &cam, ex.depth, pre, turn, side, &lit);
            }
            (None, Some(dir)) => {
                // The back face moves along the preset's direction on the page, whatever the
                // shape's rotation or flips: map the page offset back into text space.
                let c = pre.as_coeffs();
                let lin = Affine::new([c[0], c[1], c[2], c[3], 0.0, 0.0]);
                if lin.determinant().abs() <= 1e-12 {
                    continue;
                }
                let out = dir * (ex.depth * crate::camera::LEGACY_OBLIQUE_SKEW * crate::scale_of(pre));
                let offset = (lin.inverse() * out.to_point()).to_vec2();
                let face = (filled && run.gradient.is_none()).then_some(run.color);
                let line = run.outline.map(|(c, _)| c);
                if let Some(side) = crate::extrude::oblique_side_color(rctx, &ex, face, face.is_none(), line) {
                    crate::extrude::draw_oblique(ctx, &outline, pre, offset, side, &lit);
                }
            }
            (None, None) => {}
        }
    }
}

/// Where glyph `gid` of `run` with its pen at (`x`, `y`) is drawn, in text space: there, turned a
/// quarter turn back about its em box's centre when it stands upright in vertical text.
pub(crate) fn glyph_place(run: &deckcraft_text::GlyphRun, gid: u32, x: f64, y: f64) -> Affine {
    let at = Affine::translate((x, y));
    match run.upright_centre(gid, x, y) {
        Some((cx, cy)) => Affine::translate((cx, cy)) * Affine::rotate(-std::f64::consts::FRAC_PI_2) * Affine::translate((-cx, -cy)) * at,
        None => at,
    }
}

/// Fill an underline, strikethrough or highlight with the current paint and transform: its box,
/// its dashes, or its zigzag stroked.
pub(crate) fn fill_deco(ctx: &mut dyn Canvas, d: &deckcraft_text::Deco) {
    if let Some(path) = shape_path(d) {
        ctx.fill_path(&path);
        return;
    }
    if let Some((pts, w)) = d.wave() {
        let mut path = BezPath::new();
        for (i, p) in pts.iter().enumerate() {
            if i == 0 {
                path.move_to(*p);
            } else {
                path.line_to(*p);
            }
        }
        ctx.set_stroke(kurbo::Stroke::new(w.max(0.01)));
        ctx.stroke_path(&path);
        return;
    }
    for r in d.pieces() {
        ctx.fill_rect(&r);
    }
}

/// The outline of a triangle, disc, diamond, diamonds, pentagon or 3-D arrowhead decoration (a bullet drawn as a shape); None for
/// lines.
pub(crate) fn shape_path(d: &deckcraft_text::Deco) -> Option<BezPath> {
    if let Some((c, r)) = d.disc() {
        return Some(kurbo::Shape::to_path(&kurbo::Circle::new(c, r), 0.01));
    }
    if let Some([a, b, c, e]) = d.diamond() {
        let mut path = BezPath::new();
        path.move_to(a);
        path.line_to(b);
        path.line_to(c);
        path.line_to(e);
        path.close_path();
        return Some(path);
    }
    if let Some(ds) = d.diamonds() {
        let mut path = BezPath::new();
        for [a, b, c, e] in ds {
            path.move_to(a);
            path.line_to(b);
            path.line_to(c);
            path.line_to(e);
            path.close_path();
        }
        return Some(path);
    }
    if let Some(polys) = d.arrowhead() {
        let mut path = BezPath::new();
        for poly in polys {
            for (i, p) in poly.into_iter().enumerate() {
                if i == 0 {
                    path.move_to(p);
                } else {
                    path.line_to(p);
                }
            }
            path.close_path();
        }
        return Some(path);
    }
    if let Some(pts) = d.pentagon() {
        let mut path = BezPath::new();
        for (i, p) in pts.into_iter().enumerate() {
            if i == 0 {
                path.move_to(p);
            } else {
                path.line_to(p);
            }
        }
        path.close_path();
        return Some(path);
    }
    let [a, b, c] = d.triangle()?;
    let mut path = BezPath::new();
    path.move_to(a);
    path.line_to(b);
    path.line_to(c);
    path.close_path();
    Some(path)
}

/// Finds the line of a paragraph holding a glyph on baseline `y` without scanning the paragraph's
/// lines for every glyph. A paragraph whose lines are ordered top to bottom (every layout the text
/// crate produces) is searched by bisection; any other falls back to a scan with the same answer.
pub(crate) struct LineIndex<'a> {
    l: &'a deckcraft_text::TextLayout,
    /// Per paragraph: its lines' tops, bottoms and baselines all rise with the line index.
    ordered: Vec<bool>,
}

impl<'a> LineIndex<'a> {
    pub(crate) fn new(l: &'a deckcraft_text::TextLayout) -> Self {
        let ordered = l
            .para_lines
            .iter()
            .map(|&(first, count)| {
                let end = first.saturating_add(count).min(l.lines.len());
                l.lines.get(first..end).is_some_and(|ls| {
                    ls.iter().all(|a| a.top <= a.bottom)
                        && ls.windows(2).all(|w| w[0].top <= w[1].top && w[0].bottom <= w[1].bottom && w[0].baseline <= w[1].baseline)
                })
            })
            .collect();
        LineIndex { l, ordered }
    }

    /// The nearest line baseline to `y` among `lines` (the first of equals), as an index into `lines`.
    fn nearest(lines: &[deckcraft_text::LineInfo], y: f64) -> Option<usize> {
        let i = lines.partition_point(|li| li.baseline < y);
        let best = match (i.checked_sub(1), lines.get(i)) {
            (Some(p), Some(n)) => {
                if (lines[p].baseline - y).abs() <= (n.baseline - y).abs() {
                    p
                } else {
                    i
                }
            }
            (Some(p), None) => p,
            (None, Some(_)) => i,
            (None, None) => return None,
        };
        let b = lines[best].baseline;
        Some(lines.partition_point(|li| li.baseline < b))
    }

    /// The paragraph's lines when they are ordered, with the index of the first.
    fn ordered_lines(&self, para: usize) -> Option<(usize, &[deckcraft_text::LineInfo])> {
        let &(first, count) = self.l.para_lines.get(para)?;
        let end = first.saturating_add(count).min(self.l.lines.len());
        (self.ordered[para] && first < end).then(|| (first, &self.l.lines[first..end]))
    }

    /// The line of paragraph `para` holding a glyph on baseline `y` (the nearest baseline).
    pub(crate) fn line_at(&self, para: usize, y: f64) -> usize {
        if let Some((first, ls)) = self.ordered_lines(para) {
            return Self::nearest(ls, y).map_or(0, |i| first + i);
        }
        line_at_scan(self.l, para, y)
    }

    /// The first line of paragraph `para` whose box holds `y`, else the nearest baseline's line.
    pub(crate) fn line_of(&self, para: usize, y: f64) -> Option<usize> {
        let Some((first, ls)) = self.ordered_lines(para) else { return crate::warp::line_of_scan(self.l, para, y) };
        let i = ls.partition_point(|li| li.bottom + 0.01 < y);
        if ls.get(i).is_some_and(|li| y >= li.top - 0.01) {
            return Some(first + i);
        }
        Self::nearest(ls, y).map(|i| first + i)
    }
}

/// The line of paragraph `para` holding a glyph on baseline `y` (the nearest baseline), by scanning.
fn line_at_scan(l: &deckcraft_text::TextLayout, para: usize, y: f64) -> usize {
    if let Some(&(first, count)) = l.para_lines.get(para) {
        if count == 0 {
            return 0;
        }
        let end = (first + count).min(l.lines.len());
        if first < end {
            return l.lines[first..end]
                .iter()
                .enumerate()
                .min_by(|a, b| (a.1.baseline - y).abs().total_cmp(&(b.1.baseline - y).abs()))
                .map(|(i, _)| first + i)
                .unwrap_or(0);
        }
    }
    l.lines
        .iter()
        .enumerate()
        .filter(|(_, li)| li.para == para)
        .min_by(|a, b| (a.1.baseline - y).abs().total_cmp(&(b.1.baseline - y).abs()))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// A run's gradient fill laid out over `bounds` (a line's text box), faded by `alpha`.
pub(crate) fn text_gradient(g: &deckcraft_model::style::Gradient, bounds: Rect, alpha: f64) -> Paint {
    let scheme = deckcraft_color::ColorScheme { name: String::new(), colors: [Rgba::BLACK; 12], system_colors: Default::default() };
    let stops = g.stops.iter().map(|s| (s.pos, s.color.resolve(&scheme, None))).collect();
    paint::gradient(&g.shape, stops, bounds, alpha)
}

/// The box a line's text covers: its top and bottom, its first and last caret.
pub(crate) fn line_bounds(li: &deckcraft_text::LineInfo) -> Option<Rect> {
    let (x0, x1) = li.caret_x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)));
    let r = Rect::new(x0, li.top, x1, li.bottom);
    (r.is_finite() && r.width() > 0.0 && r.height() > 0.0).then_some(r)
}

#[derive(Clone, Copy, PartialEq)]
enum TextEffect {
    Shadow,
    Glow,
}

/// Draw `run`'s shadow or glow (if it has one) under its glyphs, placed by `m`.
/// `place` gives each glyph's extra offset (shape-local points), `None` for a glyph not drawn.
/// Blurs need pixels: vector canvases get the effect rasterized over the run's area.
fn text_effect(
    ctx: &mut dyn Canvas,
    run: &deckcraft_text::GlyphRun,
    which: TextEffect,
    m: Affine,
    opacity: f64,
    place: &dyn Fn(usize) -> Option<Vec2>,
) {
    let Some(fx) = run.effects else { return };
    let reach = match (which, fx.shadow, fx.glow) {
        (TextEffect::Shadow, Some(s), _) => s.dx.abs() + s.dy.abs() + s.blur * 1.5,
        (TextEffect::Glow, _, Some((_, r))) => r * 1.5,
        _ => return,
    };
    if let Some(px) = ctx.raster() {
        text_effect_px(px, run, which, m, opacity, place);
        return;
    }
    let Some(fb) = ctx.fallback() else { return };
    let k = run.size / run.face.upem.max(1.0);
    let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
    let mut area: Option<Rect> = None;
    for (gi, (gid, x, y)) in run.glyphs.iter().enumerate() {
        let Some(extra) = place(gi) else { continue };
        let at = m * Affine::translate(extra) * glyph_place(run, *gid, *x, *y) * skew * Affine::scale(k);
        let b = at.transform_rect_bbox(glyph(&run.face, *gid).bounding_box());
        if b.is_finite() {
            area = Some(area.map_or(b, |a| a.union(b)));
        }
    }
    let Some(area) = area else { return };
    let pad = (if reach.is_finite() { reach.clamp(0.0, 1.0e4) } else { 0.0 } + 2.0) * scale_of(m);
    canvas::rasterize(ctx, fb, area.inflate(pad, pad), &mut |v, pre| text_effect_px(v, run, which, pre * m, opacity, place));
}

/// [`text_effect`] on the pixel context.
fn text_effect_px(
    ctx: &mut RenderContext,
    run: &deckcraft_text::GlyphRun,
    which: TextEffect,
    m: Affine,
    opacity: f64,
    place: &dyn Fn(usize) -> Option<Vec2>,
) {
    let Some(fx) = run.effects else { return };
    let k = run.size / run.face.upem.max(1.0);
    let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
    let px = scale_of(m);
    let (c, sigma, offset, grow) = match (which, fx.shadow, fx.glow) {
        (TextEffect::Shadow, Some(s), _) => {
            let (c, sigma, offset) = shadow_params(&s, px);
            (c, sigma, offset, 0.0)
        }
        // Measured on PowerPoint's export: a text glow of radius r is solid to about a third of r
        // past the glyph's edge and fades out by about two thirds of r.
        (TextEffect::Glow, _, Some((gc, r))) => (gc, r * 0.15 * px, Vec2::ZERO, r * 0.68),
        _ => return,
    };
    let alpha = (c.a as f64 / 255.0) * opacity;
    if alpha <= 0.0 {
        return;
    }
    ctx.set_transform(Affine::IDENTITY);
    ctx.push_layer(None, None, Some(alpha as f32), None, Some(blur(sigma)));
    ctx.set_paint(color(c.with_alpha(255), 1.0));
    for (gi, (gid, x, y)) in run.glyphs.iter().enumerate() {
        let Some(extra) = place(gi) else { continue };
        let path = glyph(&run.face, *gid);
        if path.elements().is_empty() {
            continue;
        }
        // The offset is in slide space: a shadow falls the same way whatever the text's rotation.
        let at = pre_translate(m * Affine::translate(extra) * glyph_place(run, *gid, *x, *y), offset * px) * skew * Affine::scale(k);
        ctx.set_transform(at);
        ctx.fill_path(&path);
        if grow > 0.0 {
            ctx.set_stroke(kurbo::Stroke::new(grow / k.max(1e-9)).with_join(kurbo::Join::Round));
            ctx.stroke_path(&path);
        }
    }
    ctx.pop_layer();
}

/// A text shadow's colour, blur sigma (device pixels) and offset (points), at `px` pixels a point.
fn shadow_params(s: &deckcraft_text::TextShadow, px: f64) -> (Rgba, f64, Vec2) {
    (s.color, s.blur * 0.5 * px, Vec2::new(s.dx, s.dy))
}

/// Draw the shadow of decoration `d` (a bullet drawn as a shape), if it casts one, as a run's text
/// shadow is drawn: its shape offset in slide space and blurred, placed by `m`.
/// Blurs need pixels: vector canvases get the shadow rasterized over the area it can reach.
fn deco_shadow(ctx: &mut dyn Canvas, d: &deckcraft_text::Deco, m: Affine, opacity: f64) {
    let Some(s) = d.shadow else { return };
    let px = scale_of(m);
    let (_, sigma, offset) = shadow_params(&s, px);
    let pad = if sigma.is_finite() { (sigma * 3.0).clamp(0.0, 1.0e4) } else { 0.0 } + 2.0 * px;
    let area = pre_translate(m, offset * px).transform_rect_bbox(d.rect).inflate(pad, pad);
    canvas::pixels(ctx, area, &mut |v, pre| deco_shadow_px(v, d, pre * m, opacity));
}

/// [`deco_shadow`] on the pixel context.
fn deco_shadow_px(ctx: &mut RenderContext, d: &deckcraft_text::Deco, m: Affine, opacity: f64) {
    let Some(s) = d.shadow else { return };
    let px = scale_of(m);
    let (c, sigma, offset) = shadow_params(&s, px);
    let alpha = (c.a as f64 / 255.0) * opacity;
    if alpha <= 0.0 {
        return;
    }
    ctx.set_transform(Affine::IDENTITY);
    ctx.push_layer(None, None, Some(alpha as f32), None, Some(blur(sigma)));
    ctx.set_paint(color(c.with_alpha(255), 1.0));
    ctx.set_transform(pre_translate(m, offset * px));
    fill_deco(ctx, d);
    ctx.pop_layer();
}

/// Draw `run`'s reflection (if it has one), placed by `m`: line by line, its glyphs mirrored about
/// the line's baseline and moved `dist` down, in the run's fill, fading from the mirror axis down
/// to `end_pos` of the run's font size, then blurred.
/// Blurs need pixels: vector canvases get the reflection rasterized over the area it can reach.
fn text_reflection(ctx: &mut dyn Canvas, l: &deckcraft_text::TextLayout, run: &deckcraft_text::GlyphRun, m: Affine, opacity: f64, tr: Rect) {
    let Some(rf) = run.effects.and_then(|fx| fx.reflection) else { return };
    // Each line's reflection stays inside its fade box (see `text_reflection_px`).
    let height = run.size.max(0.01);
    let reach = run.size * 2.0 + rf.blur * 2.0;
    let mut area: Option<Rect> = None;
    for (_, x, y) in &run.glyphs {
        let li = line_at_scan(l, run.para, *y);
        let axis = l.lines.get(li).map_or(*y, |i| i.baseline) + rf.dist;
        let b = m.transform_rect_bbox(Rect::new(x - reach, axis - height - reach, x + reach, axis + height + reach));
        if b.is_finite() {
            area = Some(area.map_or(b, |a| a.union(b)));
        }
    }
    let Some(area) = area else { return };
    canvas::pixels(ctx, area, &mut |v, pre| text_reflection_px(v, l, run, pre * m, opacity, tr));
}

/// [`text_reflection`] on the pixel context.
fn text_reflection_px(ctx: &mut RenderContext, l: &deckcraft_text::TextLayout, run: &deckcraft_text::GlyphRun, m: Affine, opacity: f64, tr: Rect) {
    let Some(rf) = run.effects.and_then(|fx| fx.reflection) else { return };
    if (run.alpha <= 0.0 || run.color.a == 0) && run.outline.is_none() {
        return;
    }
    if rf.start_alpha <= 0.0 && rf.end_alpha <= 0.0 {
        return;
    }
    // The run's ascent plus descent: its em box. Measured on PowerPoint's export, 32 pt text with
    // `endPos` 50 % fades out 16 pt under the baseline, whatever the face's line metrics.
    let height = run.size.max(0.01);
    let mut lines: Vec<usize> = Vec::new();
    for (_, _, y) in &run.glyphs {
        let li = line_at_scan(l, run.para, *y);
        if !lines.contains(&li) {
            lines.push(li);
        }
    }
    for li in lines {
        let info = l.lines.get(li);
        let glyphs: Vec<&(u32, f64, f64)> = run.glyphs.iter().filter(|(_, _, y)| line_at_scan(l, run.para, *y) == li).collect();
        let Some(first) = glyphs.first() else { continue };
        let axis = info.map_or(first.2, |i| i.baseline) + rf.dist;
        let mirror = Affine::translate((0.0, 2.0 * axis - rf.dist)) * Affine::scale_non_uniform(1.0, -1.0);
        let grad = run.gradient.as_ref().filter(|g| !g.stops.is_empty()).map(|g| {
            let bounds = info.and_then(line_bounds).unwrap_or(tr);
            text_gradient(g, bounds, run.alpha * opacity)
        });
        ctx.set_transform(Affine::IDENTITY);
        ctx.push_layer(None, None, None, None, Some(blur(rf.blur * 0.5 * scale_of(m))));
        let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
        for (gid, x, y) in &glyphs {
            x0 = x0.min(*x);
            x1 = x1.max(*x);
            let at = m * mirror * glyph_place(run, *gid, *x, *y);
            draw_glyph_with(ctx, run, *gid, at, opacity, grad.as_ref().map(|g| (g, Affine::translate((-*x, -*y)))), 0.0);
        }
        // Fade: keep the mirrored glyphs at `start_alpha` on the axis, `end_alpha` from `end_pos`.
        ctx.set_transform(m);
        ctx.push_layer(None, Some(peniko::BlendMode::new(peniko::Mix::Normal, peniko::Compose::DestIn)), None, None, None);
        let a = |v: f64| peniko::Color::from_rgba8(0, 0, 0, (v * 255.0).round().clamp(0.0, 255.0) as u8);
        let fade = peniko::Gradient::new_linear(kurbo::Point::new(0.0, axis), kurbo::Point::new(0.0, axis + (rf.end_pos * height).max(0.01)))
            .with_stops([(0.0, a(rf.start_alpha)), (1.0, a(rf.end_alpha))].as_slice());
        ctx.set_paint(fade);
        let reach = run.size * 2.0 + rf.blur * 2.0;
        ctx.fill_rect(&Rect::new(x0 - reach, axis - height - reach, x1 + reach, axis + height + reach));
        ctx.pop_layer();
        ctx.pop_layer();
    }
}

/// Draw glyph `gid` of `run` with its origin (on the baseline) mapped by `at`, faded by `opacity`.
pub(crate) fn draw_glyph(ctx: &mut dyn Canvas, run: &deckcraft_text::GlyphRun, gid: u32, at: Affine, opacity: f64) {
    draw_glyph_with(ctx, run, gid, at, opacity, None, 0.0);
}

/// [`draw_glyph`], filled with `fill` (a gradient laid out in the text's space, and the map from
/// the glyph's origin to that space) instead of the run's colour.
fn draw_glyph_with(
    ctx: &mut dyn Canvas,
    run: &deckcraft_text::GlyphRun,
    gid: u32,
    at: Affine,
    opacity: f64,
    fill: Option<(&Paint, Affine)>,
    desaturation: f64,
) {
    let alpha = run.alpha * opacity;
    if (alpha <= 0.0 || run.color.a == 0) && run.outline.is_none() {
        return;
    }
    let k = run.size / run.face.upem.max(1.0);
    // Colour glyphs (emoji) paint their own colours; an outline (text outline effect) still
    // strokes the plain glyph below.
    if alpha > 0.0 && run.outline.is_none() && run.face.is_color() && color_glyph(ctx, run, gid, at, k, alpha, desaturation) {
        return;
    }
    let path = glyph(&run.face, gid);
    if path.elements().is_empty() {
        return;
    }
    let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
    ctx.set_transform(at * skew * Affine::scale(k));
    if let Some((g, to_text)) = fill
        && alpha > 0.0
    {
        // The glyph moved into the text's space, where the gradient is laid out (no paint
        // transform: vector canvases have none).
        let mut in_text = (*path).clone();
        in_text.apply_affine(to_text.inverse() * skew * Affine::scale(k));
        ctx.set_transform(at * to_text);
        ctx.set_paint(g.clone());
        ctx.fill_path(&in_text);
        ctx.set_transform(at * skew * Affine::scale(k));
    } else if alpha > 0.0 && run.color.a > 0 {
        ctx.set_paint(color(run.color, alpha));
        ctx.fill_path(&path);
        if run.fake_bold {
            ctx.set_stroke(kurbo::Stroke::new(run.face.upem * 0.025).with_join(kurbo::Join::Round));
            ctx.stroke_path(&path);
        }
    }
    if let Some((oc, ow)) = run.outline {
        ctx.set_paint(color(oc, opacity));
        ctx.set_stroke(outline_stroke(&path, ow / k.max(1e-9), &run.outline_dash));
        ctx.stroke_path(&path);
    }
}

#[cfg(test)]
mod line_index_tests {
    use super::*;
    use deckcraft_text::{LineInfo, TextLayout};

    fn layout(ordered: bool) -> TextLayout {
        let line = |para, top: f64| LineInfo { para, top, baseline: top + 8.0, bottom: top + 10.0, ..Default::default() };
        let mut lines: Vec<LineInfo> = (0..40).map(|i| line(usize::from(i >= 25), f64::from(i) * 10.0)).collect();
        if !ordered {
            lines.swap(3, 7);
        }
        TextLayout { lines, para_lines: vec![(0, 25), (25, 15)], ..Default::default() }
    }

    #[test]
    fn bisection_matches_the_scan() {
        for ordered in [true, false] {
            let l = layout(ordered);
            let idx = LineIndex::new(l_ref(&l));
            assert_eq!(idx.ordered, vec![ordered, true]);
            for para in 0..2 {
                for k in -20..450 {
                    let y = f64::from(k) * 0.9;
                    assert_eq!(idx.line_at(para, y), line_at_scan(&l, para, y), "line_at {para} {y}");
                    assert_eq!(idx.line_of(para, y), crate::warp::line_of_scan(&l, para, y), "line_of {para} {y}");
                }
            }
        }
    }

    fn l_ref(l: &TextLayout) -> &TextLayout {
        l
    }
}
