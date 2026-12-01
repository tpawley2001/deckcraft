//! Laid-out text and click areas of a slide, in slide coordinates, without drawing — for exports
//! that put real text over a raster (PDF text layer, links) and for text extraction.

use deckcraft_geom::preset::FillMode;
use deckcraft_model::resolve::{self, Ctx};
use deckcraft_model::text::{FollowedLink, Hyperlink, RunKind, TextBody};
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind};
use deckcraft_text::{Fields, Opts, TextLayout};
use kurbo::{Affine, BezPath, Rect, Shape as _};

use crate::{SlideFields, shape_geometry, table};

/// One shape's text as drawn on the slide.
pub struct PlacedText {
    pub layout: TextLayout,
    /// Text-local → slide points (text rotation included, flips not: see [`crate::text_transform`]).
    /// Text-local space is the shape's own space, except inside a group whose child coordinates
    /// scale the shape: there the text is set at the shape's size on the slide, as the renderer
    /// draws it, so font sizes and insets stay in points.
    pub transform: Affine,
    pub body: TextBody,
    /// The slide's own top-level shape this text is part of, as an index into the slide's
    /// shapes ([`place_slide`]); `None` for text of the layout, the master or a notes page.
    pub shape: Option<usize>,
}

/// A clickable area: a shape action or a text hyperlink.
pub struct PlacedLink {
    /// Slide-space bounding box.
    pub rect: Rect,
    pub link: Hyperlink,
    /// The shape that owns the link (for a text hyperlink, the shape holding the text).
    pub shape: ShapeId,
    /// A hyperlink on text, not the shape's own action.
    pub text: bool,
    /// Which link in the text this is, for a text hyperlink: what the slide show remembers as
    /// followed. `None` for a shape's action.
    pub followed: Option<FollowedLink>,
}

/// Text carrying a Mouse Over action (`a:hlinkMouseOver` on its run): one box per line the run
/// covers. Kept apart from [`PlacedLink`], which are clicked, so a hover-only run never takes a click.
pub struct PlacedHover {
    /// Slide-space bounding box.
    pub rect: Rect,
    pub link: Hyperlink,
    /// The shape holding the text.
    pub shape: ShapeId,
    /// Which text run of the slide this is: the boxes of one run (one per line) share it, and
    /// different runs differ.
    pub run: usize,
}

/// A shape of the slide itself (not of its layout or master) with its slide-space bounding box:
/// what a click in a slide show lands on.
pub struct PlacedShape {
    pub id: ShapeId,
    /// Index into [`Placed::shapes`] of the group this shape is in.
    pub parent: Option<usize>,
    pub is_group: bool,
    /// Slide-space bounding box.
    pub rect: Rect,
    /// The shape's own action (Insert ▸ Action), not its text hyperlinks.
    pub link: Option<Hyperlink>,
    /// The shape's outline as drawn, in slide points (rotation, flips and group transforms
    /// included), and how a click on it is tested.
    hit: Hit,
}

/// How a click lands on a placed shape.
enum Hit {
    /// Inside the outline (even-odd or non-zero as drawn): a filled shape, or one with no fill,
    /// whose outline still takes clicks.
    Inside { paths: Vec<(BezPath, bool)> },
    /// Within `tol` of the outline: lines, connectors and open paths.
    Stroke { paths: Vec<BezPath>, half_width: f64 },
    /// The bounding box: pictures, tables, charts, groups and shapes without geometry.
    Rect,
}

impl PlacedShape {
    /// A placed shape that takes clicks anywhere in `rect` (no outline to test).
    pub fn boxed(id: ShapeId, parent: Option<usize>, is_group: bool, rect: Rect, link: Option<Hyperlink>) -> Self {
        PlacedShape { id, parent, is_group, rect, link, hit: Hit::Rect }
    }

    /// Whether a click at slide point (`x`, `y`) lands on the shape, `tol` points of slack around
    /// its outline (a line takes clicks within `max(tol, stroke_width / 2)` of its stroke).
    pub fn contains(&self, x: f64, y: f64, tol: f64) -> bool {
        if !(x.is_finite() && y.is_finite()) {
            return false;
        }
        let p = kurbo::Point::new(x, y);
        let tol = if tol.is_finite() { tol.max(0.0) } else { 0.0 };
        match &self.hit {
            Hit::Rect => self.rect.contains(p),
            Hit::Inside { paths } => paths.iter().any(|(path, even_odd)| {
                let w = path.winding(p);
                let inside = if *even_odd { w % 2 != 0 } else { w != 0 };
                inside || deckcraft_geom::near_path(path, p, tol)
            }),
            Hit::Stroke { paths, half_width } => {
                let tol = tol.max(*half_width);
                paths.iter().any(|path| deckcraft_geom::near_path(path, p, tol))
            }
        }
    }
}

/// The hit test of shape `s` drawn with shape-local → slide transform `m` at size `w` x `h`.
fn hit_test(rctx: &Ctx, s: &Shape, m: Affine, w: f64, h: f64) -> Hit {
    if matches!(s.kind, ShapeKind::Group { .. } | ShapeKind::Picture { .. } | ShapeKind::Table(_) | ShapeKind::Chart(_)) {
        return Hit::Rect;
    }
    let geo = shape_geometry(s, w, h);
    let mut inside = vec![];
    let mut stroke = vec![];
    for sp in &geo.paths {
        let path = m * &sp.path;
        if sp.fill == FillMode::None {
            stroke.push(path);
        } else {
            inside.push((path, sp.even_odd));
        }
    }
    if !inside.is_empty() {
        return Hit::Inside { paths: inside };
    }
    if stroke.is_empty() {
        return Hit::Rect;
    }
    let (line, _) = resolve::line(rctx, s);
    let half_width = line.width.unwrap_or(0.75).max(0.0) / 2.0 * crate::scale_of(m);
    Hit::Stroke { paths: stroke, half_width }
}

#[derive(Default)]
pub struct Placed {
    pub texts: Vec<PlacedText>,
    pub links: Vec<PlacedLink>,
    /// Text runs' Mouse Over actions (not clickable).
    pub hover_links: Vec<PlacedHover>,
    /// The slide's own shapes in drawing order (back to front; a group before its children). Hidden
    /// shapes are left out.
    pub shapes: Vec<PlacedShape>,
}

/// Text and links of slide `index` (master and layout graphics first, as rendered).
pub fn place_slide(pres: &Presentation, index: usize) -> Placed {
    place_slide_with(pres, index, &crate::RenderOpts::default())
}

/// [`place_slide`] with the render options the slide was drawn with, so date fields take the same
/// date and time as the raster (`opts.now`).
pub fn place_slide_with(pres: &Presentation, index: usize, opts: &crate::RenderOpts) -> Placed {
    let mut out = Placed::default();
    let Some(slide) = pres.slides.get(index) else { return out };
    let Some(rctx) = Ctx::for_slide(pres, slide) else { return out };
    let fields = SlideFields::new(pres.slide_number(index), pres.header_footer.footer_text.clone(), opts, Some(slide.id));
    // Master and layout links are never followed: their shape ids may clash with the slide's.
    let back_fields = SlideFields::new(pres.slide_number(index), pres.header_footer.footer_text.clone(), opts, None);
    let (show_layout, show_master) = resolve::show_master_shapes(slide, rctx.layout);
    if show_master {
        let mctx = Ctx::for_master(pres, rctx.master);
        for s in rctx.master.shapes.iter().filter(|s| s.ph.is_none()) {
            place(&mut out, &mctx, &back_fields, s, Affine::IDENTITY, 0, None, false);
        }
    }
    if show_layout && let Some(l) = rctx.layout {
        let lctx = Ctx::for_layout(pres, rctx.master, l);
        for s in l.shapes.iter().filter(|s| s.ph.is_none()) {
            place(&mut out, &lctx, &back_fields, s, Affine::IDENTITY, 0, None, false);
        }
    }
    for (i, s) in slide.shapes.iter().enumerate() {
        let first = out.texts.len();
        place(&mut out, &rctx, &fields, s, Affine::IDENTITY, 0, None, true);
        for t in out.texts.iter_mut().skip(first) {
            t.shape = Some(i);
        }
    }
    out
}

/// The header, date, footer and page-number text of a notes or handout `master`, laid out in its
/// placeholders (master points) with their own formatting and wrapping, for page `n`. The page
/// number placeholder shows `n` in its first run's formatting.
pub fn place_master_texts(pres: &Presentation, master: &deckcraft_model::Master, n: usize) -> Vec<PlacedText> {
    use deckcraft_model::PhType;
    let mut out = Placed::default();
    let ctx = Ctx::for_master(pres, master);
    let fields = SlideFields::new(u32::try_from(n).unwrap_or(u32::MAX), pres.header_footer.footer_text.clone(), &crate::RenderOpts::default(), None);
    for s in master.shapes.iter().filter(|s| matches!(s.ph_type(), Some(PhType::Header | PhType::Date | PhType::Footer | PhType::SlideNum))) {
        let mut s = s.clone();
        if s.ph_type() == Some(PhType::SlideNum) {
            let mut body = s.text.clone().unwrap_or_default();
            let props =
                body.paragraphs.first().and_then(|p| p.runs.first().map(|r| r.props.clone()).or(Some(p.end_props.clone()))).unwrap_or_default();
            let mut para = body.paragraphs.first().cloned().unwrap_or_default();
            para.runs = vec![deckcraft_model::text::Run::with(n.to_string(), props)];
            body.paragraphs = vec![para];
            s.text = Some(body);
        }
        place(&mut out, &ctx, &fields, &s, Affine::IDENTITY, 0, None, false);
    }
    out.texts
}

/// Text-bearing shapes on a notes page, in header/date/footer/number order followed by
/// extra text shapes in document order. Own placeholders replace master placeholders,
/// including when cleared; only their position falls back to the master.
pub fn notes_page_text_shapes(master: &deckcraft_model::Master, slide: &deckcraft_model::Slide, n: usize) -> Vec<Shape> {
    use deckcraft_model::PhType;
    let mut out = Vec::new();
    for kind in [PhType::Header, PhType::Date, PhType::Footer, PhType::SlideNum] {
        let inherited = master.shapes.iter().find(|s| s.ph_type() == Some(kind));
        let own = slide.notes_shapes.iter().find(|s| !s.hidden && s.ph_type() == Some(kind));
        let Some(shape) = own.or(inherited) else { continue };
        let mut shape = shape.clone();
        shape.xfrm = shape.xfrm.or_else(|| inherited.and_then(|s| s.xfrm));
        if kind == PhType::SlideNum {
            let mut body = shape.text.clone().unwrap_or_default();
            let mut para = body.paragraphs.first().cloned().unwrap_or_default();
            let props = para.runs.first().map(|r| r.props.clone()).unwrap_or_else(|| para.end_props.clone());
            para.runs = vec![deckcraft_model::text::Run::with(n.to_string(), props)];
            body.paragraphs = vec![para];
            shape.text = Some(body);
        }
        if shape.xfrm.is_some() && shape.text.as_ref().is_some_and(|t| !t.text().trim().is_empty()) {
            out.push(shape);
        }
    }
    out.extend(
        slide
            .notes_shapes
            .iter()
            .filter(|s| {
                !s.hidden
                    && !matches!(
                        s.ph_type(),
                        Some(PhType::Header | PhType::Date | PhType::Footer | PhType::SlideNum | PhType::SlideImage | PhType::Body)
                    )
                    && s.xfrm.is_some()
                    && s.text.as_ref().is_some_and(|t| !t.text().trim().is_empty())
            })
            .cloned(),
    );
    out
}

/// A slide's notes-page text laid out in notes coordinates, using its own placeholders
/// and additional text shapes with the notes master's text styles.
pub fn place_notes_page_texts(pres: &Presentation, master: &deckcraft_model::Master, slide: &deckcraft_model::Slide, n: usize) -> Vec<PlacedText> {
    if slide.notes_shapes.is_empty() {
        return place_master_texts(pres, master, n);
    }
    let ctx = Ctx::for_master(pres, master);
    let fields = SlideFields::new(u32::try_from(n).unwrap_or(u32::MAX), pres.header_footer.footer_text.clone(), &crate::RenderOpts::default(), None);
    let mut out = Placed::default();
    for shape in notes_page_text_shapes(master, slide, n) {
        let Some(x) = shape.xfrm.filter(|x| x.is_finite()) else { continue };
        let Some(body) = shape.text.as_ref().filter(|_| !shape.hidden) else { continue };
        let rect = shape_geometry(&shape, x.w, x.h).text_rect;
        place_text(&mut out, &ctx, &fields, shape.id, None, &shape, body, rect, x.affine());
    }
    out.texts
}

/// A shape drawn on a chart, placed in the chart frame's `w` x `h` space at its anchor; its own
/// rotation and flips are kept.
pub(crate) fn chart_user_shape(u: &deckcraft_model::chart::ChartUserShape, w: f64, h: f64) -> Shape {
    let mut s = u.shape.clone();
    let own = s.xfrm.unwrap_or_default();
    let mut x = deckcraft_geom::Xfrm::new(u.x * w, u.y * h, u.width * w, u.height * h);
    (x.rot, x.flip_h, x.flip_v) = (own.rot, own.flip_h, own.flip_v);
    s.xfrm = Some(x);
    s
}

/// `group` is the index in `out.shapes` of the enclosing group; `own` is true for the slide's own
/// shapes (recorded in `out.shapes`), false for the layout's and master's.
#[allow(clippy::too_many_arguments)]
fn place(out: &mut Placed, rctx: &Ctx, fields: &SlideFields, s: &Shape, parent: Affine, depth: usize, group: Option<usize>, own: bool) {
    if depth > 32 || s.hidden {
        return;
    }
    let x = resolve::xfrm(rctx, s);
    if !x.is_finite() {
        return;
    }
    let m = parent * x.affine();
    let rect = m.transform_rect_bbox(Rect::new(0.0, 0.0, x.w, x.h));
    if let Some(link) = &s.click {
        out.links.push(PlacedLink { rect, link: link.clone(), shape: s.id, text: false, followed: None });
    }
    let me = if own {
        let hit = hit_test(rctx, s, m, x.w, x.h);
        out.shapes.push(PlacedShape {
            id: s.id,
            parent: group,
            is_group: matches!(s.kind, ShapeKind::Group { .. }),
            rect,
            link: s.click.clone(),
            hit,
        });
        Some(out.shapes.len() - 1)
    } else {
        None
    };
    match &s.kind {
        ShapeKind::Group { children, child } => {
            let ch = Rect::new(child.x, child.y, child.x + child.w, child.y + child.h);
            let gm = parent * deckcraft_geom::group_child_affine(&x, ch);
            for c in children {
                place(out, rctx, fields, c, gm, depth + 1, me, own);
            }
        }
        ShapeKind::Table(t) => {
            // Cell text, laid out exactly as the table draws it.
            // The table's style is looked up once, not once per cell.
            let def = table::resolve_style(rctx, t);
            for (r, c, rect) in table::cell_rects(t, &table::row_heights(rctx, t, fields)) {
                let Some(cell) = t.cell(r, c).filter(|cell| !cell.text.is_empty()) else { continue };
                let body = table::cell_body_with_def(rctx, def, t, r, c, cell);
                let tmp = Shape::table_cell(body.clone());
                place_text(out, rctx, fields, s.id, Some((r, c)), &tmp, &body, rect, m);
            }
        }
        // Chart text (title, axis labels, legend, data labels), laid out where the chart draws it.
        ShapeKind::Chart(c) => {
            out.texts.extend(crate::chart::placed_text(rctx, c, m, x.w, x.h));
            // Text of shapes drawn on the chart. Their links do nothing inside a chart.
            let (links, hovers) = (out.links.len(), out.hover_links.len());
            for u in &c.user_shapes {
                place(out, rctx, fields, &chart_user_shape(u, x.w, x.h), m, depth + 1, None, false);
            }
            out.links.truncate(links);
            out.hover_links.truncate(hovers);
        }
        ShapeKind::Ink { .. } => {}
        _ => {
            let Some(body) = s.text.as_ref().filter(|b| deckcraft_text::body_draws_text(b, fields)) else { return };
            // Placed space is slide points, so `m` is also the shape's transform relative to them.
            let (tw, th, tm) = text_space(m, m, depth, x.w, x.h);
            let tr = shape_geometry(s, tw, th).text_rect;
            place_text(out, rctx, fields, s.id, None, s, body, tr, tm);
        }
    }
}

/// Lay out `body` in text rect `tr` of shape `s` (text-local → slide `m`) and record it and its hyperlinks.
#[allow(clippy::too_many_arguments)]
fn place_text(
    out: &mut Placed,
    rctx: &Ctx,
    fields: &SlideFields,
    owner: ShapeId,
    cell: Option<(usize, usize)>,
    s: &Shape,
    body: &TextBody,
    tr: Rect,
    m: Affine,
) {
    // A table cell's links are told apart from the other cells' (the layout's fields know the cell).
    let cell_fields = cell.and_then(|(r, c)| fields.in_cell(owner, r, c));
    let layout_fields: &dyn Fields = cell_fields.as_deref().unwrap_or(fields);
    let layout = deckcraft_text::layout(rctx, s, body, &Opts { rect: tr, fields: layout_fields, prompt_color: None, no_shrink: false });
    let m = crate::text_transform(m, tr, layout.rotation);
    // Field runs carry their saved text (`‹#›`); the layout drew their values, so the body that
    // goes with it (character offsets, text layer) must hold the same values.
    let mut placed = body.clone();
    for (pi, para) in body.paragraphs.iter().enumerate() {
        for (ri, run) in para.runs.iter().enumerate() {
            let RunKind::Field { field } = &run.kind else { continue };
            let lang = resolve::run(rctx, s, para, &run.props).lang;
            if let Some(v) = fields.field_in(field, lang.as_deref())
                && let Some(out_run) = placed.paragraphs.get_mut(pi).and_then(|p| p.runs.get_mut(ri))
            {
                out_run.text = v;
                out_run.kind = RunKind::Text;
            }
        }
    }
    // Text hyperlinks: one box per line segment of a linked run.
    for run in layout.runs.iter().filter(|r| r.link && !r.glyphs.is_empty()) {
        let Some((link, run_ix)) = run_link(&placed, run.para, run.chars.0) else { continue };
        let followed = fields.slide.zip(placed.paragraphs.get(run.para)).map(|(slide, p)| FollowedLink {
            slide,
            shape: owner,
            cell,
            para: run.para,
            run: p.link_start(run_ix),
        });
        if run.cells.is_empty() {
            // A bullet (glyphs without characters): it takes the link of the paragraph's first
            // run (character 0) and gets a box of its own over the bullet glyphs.
            if let Some(r) = bullet_box(&layout, run) {
                out.links.push(PlacedLink { rect: m.transform_rect_bbox(r), link: link.clone(), shape: owner, text: true, followed });
            }
            continue;
        }
        let (c0, c1) = run.chars;
        // Every line holding the run's characters. Line ranges are half-open, and a line that
        // breaks mid-word ends exactly where the next starts, so `c0 == l.end` is the next line.
        let mut lines: Vec<_> = layout.lines.iter().filter(|l| l.para == run.para && l.start < c1.max(c0.saturating_add(1)) && c0 < l.end).collect();
        if lines.is_empty() {
            // E.g. an empty run at the very end of a paragraph.
            lines.extend(layout.lines.iter().find(|l| l.para == run.para && l.start <= c0 && c0 <= l.end));
        }
        for line in lines {
            // The run's visual extent on this line (right-to-left runs run from right to left).
            let Some((x0, x1)) = line.span(c0.max(line.start), c1.min(line.end)) else { continue };
            let r = Rect::new(x0.min(x1), line.top, x0.max(x1), line.bottom);
            if r.width() > 0.0 && r.height() > 0.0 {
                out.links.push(PlacedLink { rect: m.transform_rect_bbox(r), link: link.clone(), shape: owner, text: true, followed });
            }
        }
    }
    place_text_hovers(out, &layout, &placed, owner, m);
    out.texts.push(PlacedText { layout, transform: m, body: placed, shape: None });
}

/// The Mouse Over boxes of `body`'s runs (laid out as `layout`, text-local → slide `m`): each
/// run's visual extent on every line holding its characters, as for text hyperlinks.
fn place_text_hovers(out: &mut Placed, layout: &TextLayout, body: &TextBody, owner: ShapeId, m: Affine) {
    for (pi, para) in body.paragraphs.iter().enumerate() {
        let mut pos = 0;
        for run in &para.runs {
            let (c0, c1) = (pos, pos + run.char_len());
            pos = c1;
            let Some(link) = run.props.hover.as_ref().filter(|_| c1 > c0) else { continue };
            let id = out.hover_links.last().map_or(0, |h| h.run + 1);
            for line in layout.lines.iter().filter(|l| l.para == pi && l.start < c1 && c0 < l.end) {
                let Some((x0, x1)) = line.span(c0.max(line.start), c1.min(line.end)) else { continue };
                let r = Rect::new(x0.min(x1), line.top, x0.max(x1), line.bottom);
                if r.width() > 0.0 && r.height() > 0.0 {
                    out.hover_links.push(PlacedHover { rect: m.transform_rect_bbox(r), link: link.clone(), shape: owner, run: id });
                }
            }
        }
    }
}

/// The box of bullet run `run`: its glyphs' horizontal extent over the height of its line.
fn bullet_box(layout: &TextLayout, run: &deckcraft_text::GlyphRun) -> Option<Rect> {
    let upem = run.face.upem.max(1.0);
    let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
    for (gid, x, _) in &run.glyphs {
        let adv = run.face.advance(*gid) * run.face.x_scale() * run.size / upem;
        x0 = x0.min(*x).min(x + adv);
        x1 = x1.max(*x).max(x + adv);
    }
    let y = run.glyphs.first()?.2;
    let line = layout.lines.iter().filter(|l| l.para == run.para).min_by(|a, b| (a.baseline - y).abs().total_cmp(&(b.baseline - y).abs()))?;
    let r = Rect::new(x0, line.top, x1, line.bottom);
    (r.x0.is_finite() && r.x1.is_finite() && r.width() > 0.0 && r.height() > 0.0).then_some(r)
}

/// The size and transform a shape's text is set in. `rel` is the shape's transform relative to
/// slide points and `m` the one its text is drawn under; `depth` is its group nesting. Inside a
/// group whose child coordinates scale the shape, the text is set at the shape's size in slide
/// points under `m` with that scale taken out, so insets and font sizes stay in points; otherwise
/// in `w` × `h` under `m` itself.
pub(crate) fn text_space(rel: Affine, m: Affine, depth: usize, w: f64, h: f64) -> (f64, f64, Affine) {
    let c = rel.as_coeffs();
    let (sx, sy) = (c[0].hypot(c[1]), c[2].hypot(c[3]));
    let ok = |k: f64| k.is_finite() && k > 1e-9;
    if depth == 0 || !ok(sx) || !ok(sy) || ((sx - 1.0).abs() < 1e-9 && (sy - 1.0).abs() < 1e-9) {
        return (w, h, m);
    }
    let (tw, th) = (w * sx, h * sy);
    if !tw.is_finite() || !th.is_finite() {
        return (w, h, m);
    }
    (tw, th, m * Affine::scale_non_uniform(1.0 / sx, 1.0 / sy))
}

/// The hyperlink of the model run containing character `at` of paragraph `para`, and that run's index.
fn run_link(body: &TextBody, para: usize, at: usize) -> Option<(Hyperlink, usize)> {
    let p = body.paragraphs.get(para)?;
    let mut pos = 0;
    for (i, r) in p.runs.iter().enumerate() {
        let n = r.char_len();
        if at < pos + n.max(1) {
            return r.props.link.clone().map(|l| (l, i));
        }
        pos += n;
    }
    None
}

/// The outlines of shape `s`'s text as drawn, in the space `m` maps shape-local points to, and
/// the colour of its first visible run: what Merge Shapes turns letters into. Empty when the
/// shape has no text.
pub fn text_outline(rctx: &Ctx, s: &Shape, m: Affine) -> (kurbo::BezPath, Option<deckcraft_color::Rgba>) {
    let mut out = kurbo::BezPath::new();
    let Some(body) = s.text.as_ref().filter(|b| !b.is_empty()) else { return (out, None) };
    let x = resolve::xfrm(rctx, s);
    let tr = shape_geometry(s, x.w, x.h).text_rect;
    let layout = deckcraft_text::layout(rctx, s, body, &Opts { rect: tr, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink: false });
    let m = crate::text_transform(m, tr, layout.rotation);
    let mut first = None;
    for run in &layout.runs {
        let k = run.size / run.face.upem.max(1.0);
        let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
        for (gid, gx, gy) in &run.glyphs {
            let path = crate::glyph(&run.face, *gid);
            if path.elements().is_empty() {
                continue;
            }
            if first.is_none() && run.color.a > 0 {
                first = Some(run.color);
            }
            let at = m * crate::glyph_place(run, *gid, *gx, *gy) * skew * Affine::scale(k);
            out.extend(path.elements().iter().map(|e| at * *e));
        }
    }
    (out, first)
}
