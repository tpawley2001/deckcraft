//! Shape trees: `p:sp`, `p:pic`, `p:grpSp`, `p:cxnSp`, `p:graphicFrame` (tables, charts, SmartArt,
//! OLE and other objects) and `p:contentPart` (3-D models).

use std::collections::{HashMap, HashSet};

use deckcraft_color::SchemeSlot;
use deckcraft_geom::{Xfrm, preset};
use deckcraft_model::style::{ColorRef, Effects, Fill};
use deckcraft_model::table::{Cell, Row, Table};
use deckcraft_model::text::{Anchor, TextDir};
use deckcraft_model::{Geom, MediaClip, PhType, Placeholder, Shape, ShapeId, ShapeKind, ShapeStyle, Zoom, ZoomKind};

use super::{Imp, Part, dml};
use crate::xml::El;

/// File shape ids at or above this are reassigned.
pub const MAX_KEPT_ID: u32 = 1 << 30;
const MAX_TREE_DEPTH: usize = 32;
const MAX_SHAPES: usize = 20_000;

/// Shape id bookkeeping for one part.
#[derive(Default)]
pub struct IdCtx {
    pub used: HashSet<u32>,
    /// File id → model id.
    pub map: HashMap<u32, ShapeId>,
    /// Always allocate new ids (shapes pulled in from other parts).
    pub fresh: bool,
    pub count: usize,
}

impl IdCtx {
    fn assign(&mut self, imp: &mut Imp, file_id: Option<u32>) -> ShapeId {
        if !self.fresh
            && let Some(i) = file_id
            && (2..MAX_KEPT_ID).contains(&i)
            && !self.used.contains(&i)
        {
            self.used.insert(i);
            self.map.insert(i, ShapeId(i));
            return ShapeId(i);
        }
        let n = imp.alloc();
        self.used.insert(n);
        if let Some(i) = file_id {
            self.map.entry(i).or_insert(ShapeId(n));
        }
        ShapeId(n)
    }
    pub fn lookup(&self, file_id: u32) -> Option<ShapeId> {
        self.map.get(&file_id).copied()
    }
}

/// Read the children of an `spTree` / `grpSp`.
pub fn sp_tree(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, tree: &El, depth: usize) -> Vec<Shape> {
    let mut out = vec![];
    if depth > MAX_TREE_DEPTH {
        log::warn!("pptx: group nesting too deep in {}", part.name);
        return out;
    }
    for e in tree.elements() {
        if ctx.count >= MAX_SHAPES {
            log::warn!("pptx: too many shapes in {}", part.name);
            break;
        }
        let s = match e.local() {
            "sp" => Some(sp(imp, part, ctx, e)),
            "pic" => Some(pic(imp, part, ctx, e)),
            "grpSp" => Some(grp(imp, part, ctx, e, depth)),
            "cxnSp" => Some(cxn(imp, part, ctx, e)),
            "graphicFrame" => Some(frame(imp, part, ctx, e, depth)),
            "contentPart" => content_part(imp, part, ctx, e).or_else(|| {
                log::warn!("pptx: content part in {} not imported", part.name);
                None
            }),
            "AlternateContent" => read_model_alternate(imp, part, ctx, e),
            _ => None,
        };
        if let Some(s) = s {
            ctx.count += 1;
            out.push(s);
        }
    }
    if depth == 0 {
        remap_connectors(&mut out, ctx, 0);
    }
    out
}

/// ActiveX controls (`p:controls`), each a shape drawn as the picture PowerPoint shows for it and
/// kept (the `p:control`, its ActiveX part and that part's binary) so a save writes it back. The
/// picture and position are the control's `p:pic` (PowerPoint 2010 on) or, for older files, the
/// slide's VML drawing shape with the control's `spid`; a control with neither keeps its place at
/// the slide's corner, `imgW` by `imgH`, drawn with nothing (left out when its part can't be kept
/// either).
pub fn controls(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, controls: &El) -> Vec<Shape> {
    let mut out = vec![];
    for c in controls.children_named("control") {
        if ctx.count >= MAX_SHAPES {
            break;
        }
        if let Some(s) = control(imp, part, ctx, c) {
            ctx.count += 1;
            out.push(s);
        }
    }
    out
}

fn control(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, c: &El) -> Option<Shape> {
    let (mut s, preview) = if let Some(p) = c.child("pic") {
        let s = pic(imp, part, ctx, p);
        let preview = match &s.kind {
            ShapeKind::Picture { fill } => imp.media.iter().any(|m| m.id == fill.media).then_some(fill.media),
            _ => None,
        };
        (s, preview)
    } else {
        let mut s = base(imp, part, ctx, None);
        let size = |n: &str| c.attr(n).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0).map_or(0.0, |v| v / 12700.0);
        s.xfrm = Some(Xfrm::new(0.0, 0.0, size("imgW"), size("imgH")));
        // The VML shape id of a control is `_x0000_s` and its `spid`.
        let spid = c.attr("spid").map(|n| if n.starts_with('_') { n.to_string() } else { format!("_x0000_s{n}") });
        let found = spid.and_then(|id| vml_shape(imp, part, &id));
        let preview = found.and_then(|(target, style)| {
            if let Some(x) = vml_style_box(&style) {
                s.xfrm = Some(x);
            }
            imp.media_for(&target)
        });
        (s, preview)
    };
    if let Some(n) = c.attr("name").filter(|n| !n.is_empty()) {
        s.name = n.to_string();
    }
    s.ph = None;
    // The control's part and the parts it points to itself (its `.bin`), the latter under
    // `<control r:id>/<their own id>`: a save writes them back as the ActiveX part's relationships.
    // A part we can't carry whole leaves the control a plain picture, and with no picture either
    // there is nothing to draw or save.
    let mut parts = Vec::new();
    if let Some(rid) = c.attr("r:id")
        && let Some(rel) = part.rels.get(rid).filter(|r| !r.external)
        && let Some(ax) = imp.media_for(&rel.target)
    {
        parts.push((rid.to_string(), rel.ty.clone(), ax));
        for r in imp.pkg.rels(&rel.target).items {
            let inner = if r.external || !imp.pkg.rels(&r.target).items.is_empty() { None } else { imp.media_for(&r.target) };
            let Some(m) = inner else {
                parts.clear();
                break;
            };
            parts.push((format!("{rid}/{}", r.id), r.ty.clone(), m));
        }
    }
    if parts.is_empty() {
        s.kind = ShapeKind::Picture { fill: deckcraft_model::style::PictureFill { media: preview?, ..Default::default() } };
        return Some(s);
    }
    let label = c.attr("name").unwrap_or("ActiveX control").to_string();
    s.kind = ShapeKind::Opaque { xml: part.keep(c), preview, label, parts, external: vec![] };
    Some(s)
}

/// A VML shape's box from its CSS-like `style` (`left`/`margin-left`, `top`/`margin-top`, `width`,
/// `height`), in points. A length without a unit is in EMU.
fn vml_style_box(style: &str) -> Option<Xfrm> {
    let (mut x, mut y, mut w, mut h) = (0.0, 0.0, None, None);
    for decl in style.split(';') {
        let Some((k, v)) = decl.split_once(':') else { continue };
        let Some(v) = vml_length(v.trim()) else { continue };
        match k.trim().to_ascii_lowercase().as_str() {
            "left" | "margin-left" => x = v,
            "top" | "margin-top" => y = v,
            "width" => w = Some(v),
            "height" => h = Some(v),
            _ => {}
        }
    }
    Some(Xfrm::new(x, y, w?, h?))
}

/// A VML length in points.
fn vml_length(v: &str) -> Option<f64> {
    let v = v.to_ascii_lowercase();
    let split = v.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(v.len());
    let (num, unit) = v.split_at(split);
    let n = num.trim().parse::<f64>().ok().filter(|n| n.is_finite())?;
    let pt = match unit.trim() {
        "pt" => n,
        "in" => n * 72.0,
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "px" => n * 0.75,
        "" | "emu" => n / 12700.0,
        _ => return None,
    };
    Some(pt)
}

fn remap_connectors(shapes: &mut [Shape], ctx: &IdCtx, depth: usize) {
    if depth > MAX_TREE_DEPTH {
        return;
    }
    for s in shapes.iter_mut() {
        match &mut s.kind {
            ShapeKind::Connector { start, end } => {
                for e in [start, end] {
                    *e = e.and_then(|(id, site)| ctx.lookup(id.0).map(|m| (m, site)));
                }
            }
            ShapeKind::Group { children, .. } => remap_connectors(children, ctx, depth + 1),
            _ => {}
        }
    }
}

/// PowerPoint's Lock (right-click > Lock, the Selection pane padlock) writes a full set of locking
/// attributes; it reads an object as locked only when the whole set for its kind is there, so a
/// lone `noMove` or `noResize` (other tools' partial locks) isn't Lock.
fn is_locked(l: &El) -> bool {
    let set: &[&str] = match l.local() {
        "grpSpLocks" => &["noGrp", "noUngrp", "noRot", "noMove", "noResize"],
        "graphicFrameLocks" => &["noGrp", "noDrilldown", "noMove", "noResize"],
        _ => &["noGrp", "noRot", "noMove", "noResize", "noEditPoints", "noAdjustHandles", "noChangeArrowheads", "noChangeShapeType"],
    };
    set.iter().all(|a| l.bool(a) == Some(true))
}

fn read_locks(s: &mut Shape, l: Option<&El>) {
    if let Some(l) = l {
        s.locked = is_locked(l);
        s.lock_flags = deckcraft_model::LockFlags {
            no_grp: l.bool("noGrp").unwrap_or(false),
            no_ungrp: l.bool("noUngrp").unwrap_or(false),
            no_select: l.bool("noSelect").unwrap_or(false),
            no_rot: l.bool("noRot").unwrap_or(false),
            no_change_aspect: l.bool("noChangeAspect").unwrap_or(false),
            no_move: l.bool("noMove").unwrap_or(false),
            no_resize: l.bool("noResize").unwrap_or(false),
            no_edit_points: l.bool("noEditPoints").unwrap_or(false),
            no_adjust_handles: l.bool("noAdjustHandles").unwrap_or(false),
            no_change_arrowheads: l.bool("noChangeArrowheads").unwrap_or(false),
            no_change_shape_type: l.bool("noChangeShapeType").unwrap_or(false),
            no_text_edit: l.bool("noTextEdit").unwrap_or(false),
            no_crop: l.bool("noCrop").unwrap_or(false),
            no_drilldown: l.bool("noDrilldown").unwrap_or(false),
        };
    }
}

/// Common non-visual properties (`p:nvSpPr`, `p:nvPicPr`…).
fn base(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, nv: Option<&El>) -> Shape {
    let c = nv.and_then(|n| n.child("cNvPr"));
    let mut s = Shape { id: ctx.assign(imp, c.and_then(|c| c.u32("id"))), ..Default::default() };
    if let Some(c) = c {
        s.name = c.attr("name").unwrap_or("").to_string();
        s.descr = c.attr("descr").unwrap_or("").to_string();
        s.title = c.attr("title").unwrap_or("").to_string();
        s.hidden = c.bool("hidden").unwrap_or(false);
        s.click = c.child("hlinkClick").and_then(|h| dml::hyperlink(imp, part, h));
        s.hover = c.child("hlinkHover").and_then(|h| dml::hyperlink(imp, part, h));
        s.decorative = c.find("decorative").and_then(|d| d.bool("val")).unwrap_or(false);
        s.creation_id = super::ext_value(c, crate::opc::EXT_CREATION_ID, "creationId", "id");
    }
    if let Some(nv) = nv {
        for e in nv.elements() {
            match e.local() {
                "cNvSpPr" => {
                    s.text_box = e.bool("txBox").unwrap_or(false);
                    read_locks(&mut s, e.child("spLocks"));
                }
                "cNvPicPr" | "cNvGrpSpPr" | "cNvCxnSpPr" | "cNvGraphicFramePr" => {
                    read_locks(&mut s, e.elements().find(|l| l.local().ends_with("Locks")));
                }
                "nvPr" => {
                    s.user_drawn = e.bool("userDrawn").unwrap_or(false);
                    s.is_photo = e.bool("isPhoto");
                    s.wav_sound = e.child("wavAudioFile").and_then(|f| {
                        let media = dml::media_ref(imp, part, f)?;
                        let name = f.attr("name").unwrap_or("").chars().take(256).collect();
                        Some(deckcraft_model::WavSound { media, name, built_in: f.bool("builtIn") })
                    });
                    if let Some(ph) = e.child("ph") {
                        s.ph = Some(Placeholder {
                            kind: ph.attr("type").map(PhType::from_xml).unwrap_or(PhType::Obj),
                            idx: ph.u32("idx").unwrap_or(0),
                            vertical: ph.attr("orient") == Some("vert"),
                            size: ph.attr("sz").map(String::from),
                            has_custom_prompt: ph.bool("hasCustomPrompt").unwrap_or(false),
                        });
                    }
                    s.tags = super::tags(imp, part, e);
                }
                _ => {}
            }
        }
    }
    s
}

fn preset_geom(pg: &El) -> Geom {
    let name = pg.attr("prst").unwrap_or("rect").to_string();
    let defaults: Vec<f64> = preset::adjust_defaults(&name).to_vec();
    let mut adj = defaults;
    let mut any = false;
    if let Some(av) = pg.child("avLst") {
        for gd in av.children_named("gd").take(16) {
            let n = gd.attr("name").unwrap_or("");
            let idx = if n == "adj" {
                0
            } else if let Some(k) = n.strip_prefix("adj").and_then(|k| k.parse::<usize>().ok()).filter(|k| (1..=16).contains(k)) {
                k - 1
            } else {
                continue;
            };
            let Some(v) =
                gd.attr("fmla").and_then(|f| f.trim().strip_prefix("val")).and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite())
            else {
                continue;
            };
            if adj.len() <= idx {
                adj.resize(idx + 1, 0.0);
            }
            if let Some(slot) = adj.get_mut(idx) {
                *slot = v;
                any = true;
            }
        }
    }
    if !any {
        adj.clear();
    }
    Geom::Preset { name, adj }
}

/// A placeholder whose `spPr` names no geometry takes its layout's (or master's) placeholder's:
/// marked here with an empty custom geometry, filled in once the layouts are read
/// (`inherit_placeholder_geometry`).
fn mark_inherited_geometry(s: &mut Shape, pr: Option<&El>) {
    if s.ph.is_some() && pr.is_none_or(|pr| pr.child("prstGeom").is_none() && pr.child("custGeom").is_none()) {
        s.geom = Geom::custom(vec![]);
    }
}

/// `bwMode` of `spPr` / `grpSpPr`, when it is an ST_BlackWhiteMode token.
fn bw_mode(pr: &El) -> Option<String> {
    pr.attr("bwMode").and_then(deckcraft_model::bw_mode).map(String::from)
}

/// `spPr` → transform, geometry, fill, line, effects.
fn sp_pr(imp: &mut Imp, part: &Part, s: &mut Shape, pr: &El) {
    s.bw_mode = bw_mode(pr);
    if let Some(x) = pr.child("xfrm") {
        s.xfrm = Some(dml::xfrm(x).0);
    }
    s.custom_geometry_source = None;
    if let Some(pg) = pr.child("prstGeom") {
        s.geom = preset_geom(pg);
    } else if let Some(cg) = pr.child("custGeom") {
        let (w, h) = s.xfrm.map(|x| (deckcraft_geom::pt_to_emu(x.w) as f64, deckcraft_geom::pt_to_emu(x.h) as f64)).unwrap_or((21600.0, 21600.0));
        let paths = crate::custgeom::read_cust_geom(cg, w, h);
        let (text_rect, sites) = crate::custgeom::read_cust_extras(cg, w, h);
        s.geom = Geom::Custom { paths, text_rect, sites };
        s.custom_geometry_source = crate::custgeom::keep_source(part, cg, &s.geom);
    }
    s.fill = dml::fill_of(imp, part, pr);
    if let Some(ln) = pr.child("ln") {
        s.line = Some(dml::line(imp, part, ln));
    }
    if let Some(fx) = pr.child("effectLst") {
        s.effects = Some(dml::effects(fx));
    }
    let raw: String = pr.elements().filter(|c| c.is("scene3d") || c.is("sp3d")).map(|c| part.keep(c)).collect();
    if !raw.is_empty() {
        let fx = s.effects.get_or_insert_with(Effects::default);
        fx.bevel = pr.path(&["sp3d", "bevelT"]).map(|b| b.attr("prst").unwrap_or("circle").to_string());
        fx.raw3d = Some(raw);
    }
    s.effect_graph_source = pr.child("effectDag").and_then(|graph| crate::effect_graph::keep_source(part, graph, &s.effects));
    if let Some(ext) = pr.child("extLst").filter(|e| !super::has_rel_refs(e)) {
        let kept: String = ext.elements().map(|e| part.keep(e)).collect();
        s.sp_pr_ext = Some(kept).filter(|k| !k.is_empty());
    }
}

fn style(st: &El) -> ShapeStyle {
    let r = |n: &str| {
        st.child(n)
            .map(|e| (e.u32("idx").unwrap_or(0).min(1003), dml::color(e).unwrap_or(ColorRef::scheme(SchemeSlot::Accent1))))
            .unwrap_or((0, ColorRef::scheme(SchemeSlot::Accent1)))
    };
    let font = st.child("fontRef");
    ShapeStyle {
        line_ref: r("lnRef"),
        fill_ref: r("fillRef"),
        effect_ref: r("effectRef"),
        font_ref: (font.and_then(|f| f.attr("idx")).unwrap_or("minor").to_string(), font.and_then(dml::color)),
    }
}

fn sp(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El) -> Shape {
    let mut s = base(imp, part, ctx, e.child("nvSpPr"));
    if let Some(pr) = e.child("spPr") {
        sp_pr(imp, part, &mut s, pr);
    }
    mark_inherited_geometry(&mut s, e.child("spPr"));
    if e.bool("useBgFill") == Some(true) {
        s.fill = Some(Fill::Background);
    }
    s.style = e.child("style").map(style);
    s.text = e.child("txBody").map(|t| dml::text_body(imp, part, t));
    s
}

/// A shape of a chart drawing part (`cdr:sp`, `cdr:pic`, `cdr:grpSp`, `cdr:cxnSp`, ECMA-376 Part 1
/// §21.3), read as the same shape on a slide. A chart drawing's `cdr:graphicFrame` is not shown by
/// PowerPoint and gives `None`, as does anything else. Shape actions are dropped: a click on a
/// shape inside a chart does nothing in PowerPoint.
pub(crate) fn chart_drawing_shape(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El) -> Option<Shape> {
    if ctx.count >= MAX_SHAPES {
        return None;
    }
    let mut s = match e.local() {
        "sp" => sp(imp, part, ctx, e),
        "pic" => pic(imp, part, ctx, e),
        "grpSp" => grp(imp, part, ctx, e, 1),
        "cxnSp" => cxn(imp, part, ctx, e),
        _ => return None,
    };
    ctx.count += 1;
    drop_actions(&mut s, 0);
    Some(s)
}

fn drop_actions(s: &mut Shape, depth: usize) {
    s.click = None;
    s.hover = None;
    if depth < MAX_TREE_DEPTH
        && let ShapeKind::Group { children, .. } = &mut s.kind
    {
        for c in children {
            drop_actions(c, depth + 1);
        }
    }
}

fn ms(v: Option<&str>) -> u32 {
    v.and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).map(|v| v.clamp(0.0, u32::MAX as f64) as u32).unwrap_or(0)
}

fn find_content_part(el: &El) -> Option<&El> {
    fn rec(el: &El, depth: usize) -> Option<&El> {
        if depth > 16 {
            return None;
        }
        if el.is("contentPart") {
            return Some(el);
        }
        el.elements().find_map(|c| rec(c, depth + 1))
    }
    rec(el, 0)
}

/// `p:contentPart` whose relationship is a 3-D model or InkML ink. Others are left out.
fn content_part(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El) -> Option<Shape> {
    let id = e.attr("r:id").filter(|s| !s.is_empty())?;
    let rel = part.rels.get(id)?;
    if super::is_ink(rel) {
        return ink_part(imp, part, ctx, e);
    }
    if !super::is_model3d(rel) {
        return None;
    }
    let target = rel.target.clone();
    let media = imp.media_for(&target).or_else(|| {
        log::warn!("pptx: 3-D model part missing in {}", part.name);
        None
    })?;
    let mut s = base(imp, part, ctx, e.child("nvContentPartPr"));
    if let Some(x) = e.child("xfrm") {
        s.xfrm = Some(dml::xfrm(x).0);
    }
    s.kind = ShapeKind::Model3d { media, poster: None };
    Some(s)
}

/// `a:graphicData` uri of a 3-D model graphic frame ([MS-ODRAWXML]).
const URI_MODEL3D: &str = "http://schemas.microsoft.com/office/drawing/2017/model3d";

/// The graphic frame in an `mc:Choice` that holds a 3-D model, and its `am3d:model3d`.
fn model3d_frame(choice: &El) -> Option<(&El, &El)> {
    choice.elements().filter(|f| f.is("graphicFrame")).find_map(|f| {
        let gd = f.child("graphic")?.child("graphicData")?;
        if gd.attr("uri") != Some(URI_MODEL3D) {
            return None;
        }
        Some((f, gd.child("model3d")?))
    })
}

/// A 3-D model as PowerPoint 365 writes it: a graphic frame whose `am3d:model3d` embeds the model
/// part. The element is kept as read, with the parts it points to; without the model part there
/// is no model shape.
fn model3d_graphic(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, frame: &El, model: &El) -> Option<Shape> {
    let rel = part.rels.get(model.attr("r:embed").filter(|s| !s.is_empty())?)?;
    if !super::is_model3d(rel) {
        return None;
    }
    let target = rel.target.clone();
    let media = imp.media_for(&target).or_else(|| {
        log::warn!("pptx: 3-D model part missing in {}", part.name);
        None
    })?;
    // Every part the element points to (the model and its rendered view) must be kept for the
    // element to be written back; otherwise the model saves in the content-part form.
    let parts: Option<Vec<(String, String, deckcraft_model::MediaId)>> = super::rel_refs(model)
        .into_iter()
        .map(|id| {
            let r = part.rels.get(&id).filter(|r| !r.external)?;
            let (ty, target) = (r.ty.clone(), r.target.clone());
            Some((id, ty, imp.media_for(&target)?))
        })
        .collect();
    let mut s = base(imp, part, ctx, frame.child("nvGraphicFramePr"));
    if let Some(x) = frame.child("xfrm") {
        s.xfrm = Some(dml::xfrm(x).0);
    }
    s.kind = ShapeKind::Model3d { media, poster: None };
    s.model3d_frame = parts.map(|parts| deckcraft_model::Model3dFrame { xml: model.to_xml(), parts });
    Some(s)
}

/// Ink drawn in PowerPoint: the InkML part's traces as strokes in the content part's frame. The
/// part is kept so an unchanged drawing saves back as itself.
fn ink_part(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El) -> Option<Shape> {
    let target = part.rels.get(e.attr("r:id")?)?.target.clone();
    let frame = e.child("xfrm").map(|x| dml::xfrm(x).0);
    let strokes = super::inkml::strokes(imp.pkg.get(&target)?, frame).or_else(|| {
        log::warn!("pptx: ink part {target} in {} has no readable strokes", part.name);
        None
    })?;
    let media = imp.media_for(&target)?;
    let mut s = base(imp, part, ctx, e.child("nvContentPartPr"));
    s.xfrm = frame;
    s.ink_source = Some(deckcraft_model::InkSource { media, fingerprint: deckcraft_model::ink_fingerprint(&strokes) });
    s.kind = ShapeKind::Ink { strokes };
    Some(s)
}

/// A 3-D model or ink wrapped in `mc:AlternateContent`: the model choice, plus the fallback picture.
/// If the model part is missing, the fallback picture is the shape.
fn read_model_alternate(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El) -> Option<Shape> {
    if let Some((kind, obj)) = e.children_named("Choice").find_map(zoom_object)
        && let Some(p) = e.child("Fallback").and_then(|fb| fb.elements().find(|c| c.is("pic")))
    {
        let mut s = pic(imp, part, ctx, p);
        read_zoom(imp, part, &mut s, kind, obj);
        return Some(s);
    }
    let model = e.children_named("Choice").find_map(model3d_frame).and_then(|(frame, model)| model3d_graphic(imp, part, ctx, frame, model));
    let content = || e.children_named("Choice").find_map(find_content_part);
    if let Some(mut s) = model.or_else(|| content().and_then(|c| content_part(imp, part, ctx, c))) {
        let poster = e.child("Fallback").and_then(|fb| {
            let mut pics = vec![];
            fb.find_all("blip", &mut pics);
            pics.into_iter().find_map(|b| dml::media_ref(imp, part, b))
        });
        if let ShapeKind::Model3d { media, .. } = s.kind {
            s.kind = ShapeKind::Model3d { media, poster };
        }
        return Some(s);
    }
    e.child("Fallback").and_then(|fb| fb.elements().find(|c| c.is("pic")).map(|p| pic(imp, part, ctx, p)))
}

/// The zoom an `mc:Choice` holds when it is a single zoom object ([MS-PPTX] slide, section and
/// summary zoom): its kind and its `sldZmObj` / `sectionZmObj` / `summZmObj`.
pub fn zoom_object(choice: &El) -> Option<(ZoomKind, &El)> {
    let (kind, tag) = match choice.attr("Requires")?.trim() {
        "pslz" => (ZoomKind::Slide, "sldZmObj"),
        "psez" => (ZoomKind::Section, "sectionZmObj"),
        "psuz" => (ZoomKind::Summary, "summZmObj"),
        _ => return None,
    };
    let data = choice.child("graphicFrame")?.path(&["graphic", "graphicData"])?;
    let mut objs = vec![];
    data.find_all(tag, &mut objs);
    match objs.as_slice() {
        [one] => Some((kind, *one)),
        _ => None,
    }
}

/// The zoom of a picture read from a zoom's Fallback. Return to Zoom (`returnToParent`) becomes
/// the click link's [`deckcraft_model::text::Hyperlink::zoom_return`]: the zoom's own slide for a
/// slide zoom, the section's last slide for a section or summary zoom. A target that is not in the
/// file leaves a plain linked picture.
fn read_zoom(imp: &Imp, part: &Part, s: &mut Shape, kind: ZoomKind, obj: &El) {
    let (target, last) = match kind {
        ZoomKind::Slide => {
            let Some(t) = obj.u32("sldId").and_then(|i| imp.slide_by_file_id.get(&i).copied()) else { return };
            let own = imp.slide_by_part.get(&crate::opc::norm(&part.name)).copied();
            (t, own.unwrap_or(t))
        }
        ZoomKind::Section | ZoomKind::Summary => {
            let slides = obj.attr("sectionId").and_then(|g| imp.section_by_guid.get(&g.trim().to_ascii_uppercase()));
            let (Some(first), Some(last)) = (slides.and_then(|l| l.first()), slides.and_then(|l| l.last())) else { return };
            (*first, *last)
        }
    };
    let zm = obj.child("zmPr");
    let back = zm.and_then(|z| z.bool("returnToParent")).unwrap_or(false);
    let attrs = zm
        .map(|z| z.attrs.iter().filter(|(k, _)| !k.starts_with("xmlns") && k != "returnToParent" && k != "transitionDur").take(64).cloned().collect())
        .unwrap_or_default();
    s.zoom = Some(Zoom { kind, target, transition_ms: zm.and_then(|z| z.u32("transitionDur")).unwrap_or(1000), attrs });
    let link = s.click.get_or_insert_with(|| deckcraft_model::text::Hyperlink {
        action: deckcraft_model::text::Action::Slide { slide: target },
        tooltip: String::new(),
        highlight_click: false,
        sound: None,
        stop_sound: false,
        zoom_return: None,
        history: None,
        target_frame: None,
    });
    link.zoom_return = back.then_some(last);
}

fn pic(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El) -> Shape {
    let mut s = base(imp, part, ctx, e.child("nvPicPr"));
    s.prefer_relative_resize = e.path(&["nvPicPr", "cNvPicPr"]).and_then(|c| c.bool("preferRelativeResize"));
    if let Some(pr) = e.child("spPr") {
        sp_pr(imp, part, &mut s, pr);
    }
    // A picture in a picture placeholder is cut into the layout's shape (a circle, say).
    mark_inherited_geometry(&mut s, e.child("spPr"));
    s.style = e.child("style").map(style);
    let pf = e.child("blipFill").and_then(|b| dml::blip_fill(imp, part, b));
    let nvpr = e.path(&["nvPicPr", "nvPr"]);
    let vf = nvpr.and_then(|n| n.child("videoFile"));
    let af = nvpr.and_then(|n| n.child("audioFile"));
    let p14 = nvpr.and_then(|n| n.child("extLst")).and_then(|x| x.find("media"));
    if vf.is_some() || af.is_some() || p14.is_some() {
        let media = p14.and_then(|m| dml::media_ref(imp, part, m)).or_else(|| vf.or(af).and_then(|f| dml::media_ref(imp, part, f)));
        if let Some(media) = media {
            let mut clip = MediaClip {
                media,
                video: vf.is_some() || af.is_none(),
                poster: pf.as_ref().map(|p| p.media),
                crop: pf.as_ref().map(|p| p.crop).unwrap_or_default(),
                volume: 1.0,
                ..Default::default()
            };
            if let Some(m) = p14 {
                if let Some(t) = m.child("trim") {
                    clip.trim_start_ms = ms(t.attr("st"));
                    clip.trim_end_ms = ms(t.attr("end"));
                }
                if let Some(f) = m.child("fade") {
                    clip.fade_in_ms = ms(f.attr("in"));
                    clip.fade_out_ms = ms(f.attr("out"));
                }
                if let Some(l) = m.child("bmkLst") {
                    clip.bookmarks =
                        l.children_named("bmk").take(1000).map(|b| (b.attr("name").unwrap_or("").to_string(), ms(b.attr("time")))).collect();
                }
            }
            s.kind = ShapeKind::Media(clip);
            return s;
        }
    }
    match pf {
        Some(fill) => s.kind = ShapeKind::Picture { fill },
        None => {
            log::warn!("pptx: picture {} in {} has no readable image", s.name, part.name);
            s.kind = ShapeKind::Picture { fill: Default::default() };
        }
    }
    s
}

fn grp(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El, depth: usize) -> Shape {
    let mut s = base(imp, part, ctx, e.child("nvGrpSpPr"));
    let mut child = None;
    if let Some(pr) = e.child("grpSpPr") {
        s.bw_mode = bw_mode(pr);
        if let Some(x) = pr.child("xfrm") {
            let (xf, ch) = dml::xfrm(x);
            s.xfrm = Some(xf);
            child = ch;
        }
        s.fill = dml::fill_of(imp, part, pr);
        if let Some(fx) = pr.child("effectLst") {
            s.effects = Some(dml::effects(fx));
        }
        if let Some(sc) = pr.child("scene3d") {
            let raw = part.keep_inner(sc);
            if !raw.is_empty() && raw.len() <= 64 * 1024 {
                s.effects.get_or_insert_with(Effects::default).raw3d = Some(raw);
            }
        }
    }
    let children = sp_tree(imp, part, ctx, e, depth + 1);
    let child = child.or_else(|| s.xfrm.map(|x| Xfrm::new(x.x, x.y, x.w, x.h))).unwrap_or_default();
    s.kind = ShapeKind::Group { children, child };
    s
}

fn cxn(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El) -> Shape {
    let nv = e.child("nvCxnSpPr");
    let mut s = base(imp, part, ctx, nv);
    if let Some(pr) = e.child("spPr") {
        sp_pr(imp, part, &mut s, pr);
    }
    s.style = e.child("style").map(style);
    let c = nv.and_then(|n| n.child("cNvCxnSpPr"));
    let end = |n: &str| c.and_then(|c| c.child(n)).and_then(|x| Some((ShapeId(x.u32("id")?), x.u32("idx").unwrap_or(0))));
    s.kind = ShapeKind::Connector { start: end("stCxn"), end: end("endCxn") };
    s
}

fn frame(imp: &mut Imp, part: &Part, ctx: &mut IdCtx, e: &El, depth: usize) -> Shape {
    let mut s = base(imp, part, ctx, e.child("nvGraphicFramePr"));
    s.mod_id = e.path(&["nvGraphicFramePr", "nvPr"]).and_then(|n| super::ext_value(n, crate::opc::EXT_MOD_ID, "modId", "val"));
    if let Some(x) = e.child("xfrm") {
        s.xfrm = Some(dml::xfrm(x).0);
    }
    let gd = e.path(&["graphic", "graphicData"]);
    let uri = gd.and_then(|g| g.attr("uri")).unwrap_or("");
    if let Some(gd) = gd {
        if let Some(tbl) = gd.child("tbl") {
            let size = s.xfrm.map(|x| (x.w, x.h));
            s.kind = ShapeKind::Table(table(imp, part, tbl, size));
            return s;
        }
        if let Some(c) = gd.child("chart")
            && let Some(chart) = super::chart::frame_chart(imp, part, c.attr("r:id").unwrap_or(""), uri, s.xfrm.map(|x| (x.w, x.h)))
        {
            s.kind = ShapeKind::Chart(Box::new(chart));
            return s;
        }
        if uri.ends_with("/diagram")
            && let Some(g) = smartart(imp, part, gd, &s, depth)
        {
            return g;
        }
    }
    // Something we don't model: keep its XML and show a preview picture when it has one.
    let preview = {
        let mut pics = vec![];
        e.find_all("blip", &mut pics);
        pics.into_iter().find_map(|b| dml::media_ref(imp, part, b))
    }
    .or_else(|| gd.and_then(|g| g.find("oleObj")).and_then(|o| vml_preview(imp, part, o.attr("spid")?)));
    // An embedded object's fallback picture (`p:oleObj/p:pic`) can carry a fill and an outline,
    // which PowerPoint draws behind and around the preview (old equation objects on coloured
    // boxes). The frame's own position stays.
    if let Some(pr) = gd.and_then(|g| g.find("oleObj")).and_then(|o| o.find("pic")).and_then(|p| p.child("spPr")) {
        if s.fill.is_none() {
            s.fill = dml::fill_of(imp, part, pr);
        }
        if s.line.is_none() {
            s.line = pr.child("ln").map(|ln| dml::line(imp, part, ln));
        }
    }
    let label = if let Some(o) = gd.and_then(|g| g.find("oleObj")) {
        o.attr("progId").or(o.attr("name")).unwrap_or("Object").to_string()
    } else if uri.ends_with("/diagram") {
        "SmartArt".to_string()
    } else if uri.contains("chart") {
        "Chart".to_string()
    } else {
        uri.rsplit('/').next().unwrap_or("Object").to_string()
    };
    // Keep the parts it points to so a save writes it back whole (#203). A part with relationships
    // of its own can't be carried: the save then falls back to the preview. An external
    // relationship (a linked OLE object's source) is kept as its type and target, never fetched.
    // Validate every relationship (and charge the budget) before copying anything, so a fallback
    // that cannot be kept whole copies no part at all.
    let mark = imp.mark();
    let mut planned = Vec::new();
    let mut external = Vec::new();
    let mut spent = imp.diagram_xml_bytes;
    let mut ok = true;
    for id in super::rel_refs(e) {
        let Some(rel) = part.rels.get(&id) else { continue };
        if rel.external {
            if super::chart::safe_rel(&id, &rel.ty, &rel.target_raw) {
                external.push((id, rel.ty.clone(), rel.target_raw.clone()));
            }
            continue;
        }
        let pkg = imp.pkg;
        if *imp.has_rels.entry(crate::opc::norm(&rel.target)).or_insert_with(|| !pkg.rels(&rel.target).items.is_empty()) {
            ok = false;
            break;
        }
        // A diagram's definition parts copied here count against the same presentation-wide budget.
        if rel.kind.starts_with("diagram") && !imp.media_by_part.contains_key(&crate::opc::norm(&rel.target)) {
            let len = pkg.get(&rel.target).map_or(0, |b| b.len());
            if len > MAX_DIAGRAM_PART_BYTES || spent.saturating_add(len) > MAX_DIAGRAM_XML_BYTES {
                ok = false;
                break;
            }
            spent += len;
        }
        if pkg.get(&rel.target).is_none() {
            ok = false;
            break;
        }
        planned.push((id, rel.ty.clone(), rel.target.clone(), rel.kind == "diagramData"));
    }
    let parts = if ok {
        imp.diagram_xml_bytes = spent;
        let copied: Option<Vec<_>> = planned
            .into_iter()
            .map(|(id, kind, target, data)| {
                let media = if data { diagram_data(imp, &target) } else { imp.media_for(&target) };
                Some((id, kind, media?))
            })
            .collect();
        if copied.is_none() {
            imp.rollback(&mark);
        }
        copied
    } else {
        None
    };
    let (mut parts, mut external) = match parts {
        Some(p) => (p, external),
        None => (vec![], vec![]),
    };
    // An old Office 97 diagram (`com:legacyDrawing spid`) is drawn by the slide's VML drawing:
    // keep that part and its own parts, or a save would name a shape that exists nowhere.
    if uri == crate::opc::NS_COMPAT
        && let Some(spid) = gd.and_then(|g| g.child("legacyDrawing")).and_then(|l| l.attr("spid"))
    {
        (parts, external) = legacy_vml(imp, part, spid).unwrap_or_default();
    }
    s.kind = ShapeKind::Opaque { xml: part.keep(e), preview, label, parts, external };
    s
}

type KeptParts = (Vec<(String, String, deckcraft_model::MediaId)>, Vec<(String, String, String)>);

/// The slide's VML drawing that holds the shape `spid` (its `id` or `o:spid`), kept under its
/// slide relationship id, with the parts it points to itself under `<rid>/<their own id>` (links
/// as type and target). `None` when no drawing holds it or one of its parts can't be read.
fn legacy_vml(imp: &mut Imp, part: &Part, spid: &str) -> Option<KeptParts> {
    for rel in part.rels.items.iter().filter(|r| r.kind == "vmlDrawing" && !r.external) {
        let key = crate::opc::norm(&rel.target);
        if !imp.vml_ids.contains_key(&key) {
            let mut ids = std::collections::HashSet::new();
            if let Some(doc) = imp.pkg.xml(&rel.target) {
                vml_ids(&doc.root, &mut ids, 0);
            }
            imp.vml_ids.insert(key.clone(), ids);
        }
        if !imp.vml_ids.get(&key).is_some_and(|ids| ids.contains(spid)) {
            continue;
        }
        let vml = imp.media_for(&rel.target)?;
        let mut parts = vec![(rel.id.clone(), rel.ty.clone(), vml)];
        let mut external = vec![];
        for r in imp.pkg.rels(&rel.target).items {
            let id = format!("{}/{}", rel.id, r.id);
            if r.external {
                if super::chart::safe_rel(&r.id, &r.ty, &r.target_raw) {
                    external.push((id, r.ty.clone(), r.target_raw.clone()));
                }
                continue;
            }
            parts.push((id, r.ty.clone(), imp.media_for(&r.target)?));
        }
        return Some((parts, external));
    }
    log::warn!("pptx: legacy diagram '{spid}' has no VML drawing and is not kept");
    None
}

/// Every `id` and `o:spid` in a VML drawing.
fn vml_ids(e: &El, out: &mut std::collections::HashSet<String>, depth: usize) {
    if depth > crate::xml::MAX_DEPTH {
        return;
    }
    for c in e.elements() {
        for a in ["id", "o:spid"] {
            if let Some(v) = c.attr(a) {
                out.insert(v.to_string());
            }
        }
        vml_ids(c, out, depth + 1);
    }
}

/// The preview picture of an old-style embedded object (`p:oleObj spid` with no `p:pic`): the
/// `v:imagedata` of the legacy VML drawing shape with that id, as PowerPoint 2007 wrote them.
fn vml_preview(imp: &mut Imp, part: &Part, spid: &str) -> Option<deckcraft_model::MediaId> {
    let (target, _) = vml_shape(imp, part, spid)?;
    imp.media_for(&target)
}

/// The legacy VML drawing shape with id `spid` that has a picture: (picture part, `style`).
fn vml_shape(imp: &mut Imp, part: &Part, spid: &str) -> Option<(String, String)> {
    for rel in part.rels.items.iter().filter(|r| r.kind == "vmlDrawing" && !r.external) {
        let key = crate::opc::norm(&rel.target);
        if !imp.vml_previews.contains_key(&key) {
            let index = vml_index(imp.pkg, &rel.target);
            imp.vml_previews.insert(key.clone(), index);
        }
        if let Some(found) = imp.vml_previews.get(&key).and_then(|m| m.get(spid)).cloned() {
            return Some(found);
        }
    }
    None
}

/// `bytes` without Office's conditional-comment markers: `<!--[if …]>`, `<![if …]>` and
/// `<![endif]>` / `<![endif]-->`. Everything else is kept as it is.
fn strip_vml_conditionals(bytes: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    let starts = |at: usize| [&b"<!--[if"[..], b"<![if", b"<![endif"].iter().any(|m| bytes[at..].starts_with(m));
    if !(0..bytes.len()).any(|i| bytes[i] == b'<' && starts(i)) {
        return std::borrow::Cow::Borrowed(bytes);
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' && starts(i) {
            let Some(end) = bytes[i..].iter().position(|b| *b == b'>') else {
                out.extend_from_slice(&bytes[i..]);
                break;
            };
            i += end + 1;
            if bytes[i..].starts_with(b"-->") {
                i += 3;
            }
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    std::borrow::Cow::Owned(out)
}

/// Every shape id in a VML drawing with a picture, mapped to that picture's part and the shape's
/// `style`: parsed once per drawing however many objects look it up.
fn vml_index(pkg: &crate::opc::Package, vml: &str) -> std::collections::HashMap<String, (String, String)> {
    let mut out = std::collections::HashMap::new();
    let Some(raw) = pkg.xml_bytes(vml) else { return out };
    // Office wraps VML shapes in conditional comments (`<!--[if gte vml 1]>` … `<![endif]-->`);
    // drop the markers so the shapes inside are parsed rather than skipped as a comment.
    let Ok(doc) = crate::xml::parse(&strip_vml_conditionals(raw)) else { return out };
    let rels = pkg.rels(vml);
    let mut shapes = vec![];
    doc.root.find_all("shape", &mut shapes);
    // A shape's spid is in `o:spid` when its `id` is a name (VML `shape`, ECMA-376 Part 4
    // §19.1.2.19); a shape is keyed by both. An `o:spid` key beats an `id` key, and otherwise the
    // first shape with a key wins, as the old lookup did.
    let mut by_spid = std::collections::HashSet::new();
    for s in shapes {
        let Some(img) = s.find("imagedata") else { continue };
        let Some(rid) = img.attr("o:relid").or(img.attr("r:id")) else { continue };
        let Some(r) = rels.get(rid).filter(|r| !r.external) else { continue };
        let found = (r.target.clone(), s.attr("style").unwrap_or("").to_string());
        if let Some(spid) = s.attr("o:spid")
            && by_spid.insert(spid.to_string())
        {
            out.insert(spid.to_string(), found.clone());
        }
        if let Some(id) = s.attr("id").filter(|id| !out.contains_key(*id)) {
            out.insert(id.to_string(), found);
        }
    }
    out
}

/// A diagram's data part, without the link to its cached drawing: that link is a slide
/// relationship id, which a save renumbers. Only diagrams whose drawing is missing or empty get
/// here, and those are drawn from their data.
fn diagram_data(imp: &mut Imp, target: &str) -> Option<deckcraft_model::MediaId> {
    let norm_target = crate::opc::norm(target);
    if let Some(&id) = imp.media_by_part.get(&norm_target) {
        return Some(id);
    }
    fn strip(e: &mut El, depth: usize) {
        if depth > crate::xml::MAX_DEPTH {
            return;
        }
        e.children.retain(|n| !matches!(n, crate::xml::Node::El(c) if c.is("ext") && c.find("dataModelExt").is_some()));
        for c in e.elements_mut() {
            strip(c, depth + 1);
        }
    }
    let mut doc = imp.pkg.xml(target)?;
    strip(&mut doc.root, 0);
    let xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n{}", doc.root.to_xml());
    let id = deckcraft_model::MediaId(imp.alloc());
    let content_type = imp.pkg.content_type(target)?;
    imp.media.push(deckcraft_model::MediaItem {
        id,
        name: crate::opc::file_of(target).to_string(),
        content_type,
        data: std::sync::Arc::new(xml.into_bytes()),
        link: None,
    });
    imp.media_keys.push(norm_target.clone());
    imp.media_by_part.insert(norm_target, id);
    Some(id)
}

/// Shapes all SmartArt drawings of one presentation may add; a frame read after that is left as a
/// placeholder. Each frame that references a drawing reads it again.
const MAX_SMARTART_SHAPES: usize = 250_000;

/// SmartArt definition XML (layout, style, colours) all diagrams of one presentation may copy.
const MAX_DIAGRAM_XML_BYTES: usize = 32 << 20;

/// The largest single diagram definition part copied.
const MAX_DIAGRAM_PART_BYTES: usize = 4 << 20;

fn count_shapes(shapes: &[Shape]) -> usize {
    shapes.iter().map(|s| 1 + count_shapes(s.children())).sum()
}

/// SmartArt: read the pre-drawn shapes of its drawing part as a group. Without a drawing part the
/// group has the outline and no children: the engine lays it out on open.
fn smartart(imp: &mut Imp, part: &Part, gd: &El, frame: &Shape, depth: usize) -> Option<Shape> {
    if depth > 8 || imp.smartart_shapes >= MAX_SMARTART_SHAPES {
        return None;
    }
    let rel_ids = gd.child("relIds")?;
    let dm = part.rels.get(rel_ids.attr("r:dm").unwrap_or(""))?;
    let data = imp.pkg.xml(&dm.target)?;
    let ext_rel = data.root.find("dataModelExt").and_then(|x| x.attr("relId"));
    let before = imp.smartart_shapes;
    let mark = imp.mark();
    let mut g = frame.clone();
    let x = frame.xfrm.unwrap_or_default();
    match drawing_shapes(imp, part, ext_rel, depth) {
        Some((_, tree, mut sub, children)) => {
            // Counted once here, nested SmartArt included: a drawing that frames reuse counts every time it is read.
            let total = before.saturating_add(count_shapes(&children));
            if total > MAX_SMARTART_SHAPES {
                // Over the presentation's remaining budget: a placeholder, and nothing charged, nested SmartArt included.
                imp.smartart_shapes = before;
                imp.rollback(&mark);
                return None;
            }
            imp.smartart_shapes = total;
            let children = smartart_text_rects(imp, &mut sub, &tree, children, depth + 1);
            g.kind = ShapeKind::Group { children, child: Xfrm::new(0.0, 0.0, x.w, x.h) };
            g.diagram = diagram_outline(imp, part, rel_ids, &data.root);
        }
        None => {
            // No pre-drawn drawing (Office 2007 and several libraries write none): keep the
            // outline and leave the group empty for the opener to lay it out from its nodes. A
            // diagram naming no layout maps to no layout of ours and stays an object.
            let d = diagram_outline(imp, part, rel_ids, &data.root).filter(|d| !d.layout_id.is_empty() && !d.kind.is_empty())?;
            g.kind = ShapeKind::Group { children: vec![], child: Xfrm::new(0.0, 0.0, x.w, x.h) };
            g.diagram = Some(d);
        }
    }
    // Node pictures, from the blips of the data model's presentation points.
    if let Some(d) = &mut g.diagram {
        let rels = imp.pkg.rels(&dm.target);
        for (k, rid) in crate::dgm::node_pictures(&data.root) {
            let Some(target) = rels.get(&rid).filter(|r| !r.external).map(|r| r.target.clone()) else { continue };
            let media = imp.media_for(&target);
            if let Some(n) = d.nodes.get_mut(k) {
                n.picture = media;
            }
        }
        keep_data(imp, &dm.target, &data.root, d);
    }
    Some(g)
}

/// Keep the data part's own XML and the relationships it uses on `d`, so an unedited graphic is
/// saved with what its outline doesn't model. Nothing is kept when the part is over the diagram
/// budget, isn't UTF-8, or uses a relationship that can't be carried (missing, a part other than a
/// picture, a slide not in this presentation): the writer then generates the part from the outline.
fn keep_data(imp: &mut Imp, target: &str, root: &El, d: &mut deckcraft_model::Diagram) {
    use deckcraft_model::{DiagramRel, DiagramRelTarget};
    let pkg = imp.pkg;
    let Some(bytes) = pkg.get(target) else { return };
    let len = bytes.len();
    if len > MAX_DIAGRAM_PART_BYTES || imp.diagram_xml_bytes.saturating_add(len) > MAX_DIAGRAM_XML_BYTES {
        return;
    }
    let Ok(xml) = std::str::from_utf8(bytes) else { return };
    let rels = pkg.rels(target);
    let mark = imp.mark();
    let mut kept = vec![];
    for id in super::rel_refs(root) {
        let Some(r) = rels.get(&id) else {
            imp.rollback(&mark);
            return;
        };
        let to = if r.external {
            super::chart::safe_rel(&r.id, &r.ty, &r.target_raw).then(|| DiagramRelTarget::External { url: r.target_raw.clone() })
        } else if let Some(slide) = imp.slide_by_part.get(&crate::opc::norm(&r.target)) {
            Some(DiagramRelTarget::Slide { slide: *slide })
        } else if r.kind == "image" {
            imp.media_for(&r.target).map(|media| DiagramRelTarget::Media { media })
        } else {
            None
        };
        let Some(to) = to else {
            imp.rollback(&mark);
            return;
        };
        kept.push(DiagramRel { id: r.id.clone(), rel_type: r.ty.clone(), target: to });
    }
    imp.diagram_xml_bytes += len;
    d.data_xml = Some(xml.to_string());
    d.data_rels = kept;
}

/// The drawing part of a SmartArt frame and the shapes it holds: its name, its `spTree`, the id
/// context the shapes were read with, and the shapes (never empty).
///
/// The part named by `dsp:dataModelExt/@relId` (the MS-ODRAWXML extension; ECMA-376 has no drawing
/// part) comes first. PowerPoint also writes a second `diagramDrawing` relationship to the full
/// pre-drawn shapes, while the extension may name a part whose `spTree` is empty; then the first
/// other `diagramDrawing` relationship of the slide part, in relationship order, whose part holds
/// shapes is read instead. A relationship named by another frame's `dataModelExt` is skipped, so
/// several frames on one slide each get their own drawing.
fn drawing_shapes(imp: &mut Imp, part: &Part, ext_rel: Option<&str>, depth: usize) -> Option<(String, El, IdCtx, Vec<Shape>)> {
    if depth > 8 {
        return None;
    }
    let read = |imp: &mut Imp, name: &str| -> Option<(El, IdCtx, Vec<Shape>)> {
        let mut d = imp.pkg.xml(name)?;
        super::resolve_mc(&mut d.root, 0);
        let tree = d.root.child("spTree")?.clone();
        let dpart = Part::new(imp.pkg, name, &d);
        let mut sub = IdCtx { fresh: true, ..Default::default() };
        let children = sp_tree(imp, &dpart, &mut sub, &tree, depth + 1);
        (!children.is_empty()).then_some((tree, sub, children))
    };
    if let Some(name) = ext_rel.and_then(|id| part.rels.get(id)).map(|r| r.target.clone())
        && let Some((tree, sub, children)) = read(imp, &name)
    {
        return Some((name, tree, sub, children));
    }
    let used: Vec<String> = part
        .rels
        .items
        .iter()
        .filter(|r| r.kind == "diagramData")
        .filter_map(|r| imp.pkg.xml(&r.target).and_then(|d| d.root.find("dataModelExt").and_then(|x| x.attr("relId")).map(str::to_string)))
        .collect();
    for r in part.rels.items.iter().filter(|r| r.kind == "diagramDrawing" && !r.external) {
        if ext_rel == Some(r.id.as_str()) || used.contains(&r.id) {
            continue;
        }
        if let Some((tree, sub, children)) = read(imp, &r.target) {
            return Some((r.target.clone(), tree, sub, children));
        }
    }
    None
}

/// A SmartArt drawing shape (`dsp:sp`) keeps its text rectangle in `dsp:txXfrm`, apart from the
/// shape's own box: the text of a narrow shape turned by 90° is often laid out across it. Put each
/// shape's text on that rectangle. `shapes` are what [`sp_tree`] read from `tree`, in order.
fn smartart_text_rects(imp: &mut Imp, ctx: &mut IdCtx, tree: &El, shapes: Vec<Shape>, depth: usize) -> Vec<Shape> {
    if depth > MAX_TREE_DEPTH {
        return shapes;
    }
    let mut out = Vec::with_capacity(shapes.len());
    let mut shapes = shapes.into_iter();
    // The same elements `sp_tree` turns into shapes.
    for e in tree.elements().filter(|e| matches!(e.local(), "sp" | "pic" | "grpSp" | "cxnSp" | "graphicFrame")) {
        let Some(mut s) = shapes.next() else { break };
        let mut text_box = None;
        match (e.local(), &mut s.kind) {
            ("grpSp", ShapeKind::Group { children, .. }) => {
                let kids = std::mem::take(children);
                *children = smartart_text_rects(imp, ctx, e, kids, depth + 1);
            }
            ("sp", ShapeKind::Shape) => {
                if let Some(t) = e.child("txXfrm") {
                    text_box = text_on_rect(imp, ctx, &mut s, dml::xfrm(t).0);
                }
            }
            _ => {}
        }
        out.push(s);
        out.extend(text_box);
    }
    out.extend(shapes);
    out
}

/// Lay out the text of `s` on `t`, a text rectangle in the same space as the shape's box, turned by
/// the shape's rotation plus its own. When that is the shape's text area shrunk by some margin, the
/// shape keeps its text with wider insets. Otherwise (a rectangle reaching outside the shape, or
/// turned against it) the text moves to a new frameless text shape over `s`, which is returned:
/// both export as plain DrawingML that any reader lays out the same way.
fn text_on_rect(imp: &mut Imp, ctx: &mut IdCtx, s: &mut Shape, t: Xfrm) -> Option<Shape> {
    const EPS: f64 = 0.01;
    let x = s.xfrm?;
    if !x.is_finite() || !t.is_finite() || t.w <= EPS || t.h <= EPS {
        return None;
    }
    let body = s.text.as_mut().filter(|b| !b.is_empty())?;
    let turn = |a: f64| a.rem_euclid(360.0);
    let upright = |a: f64| turn(a + EPS) < 2.0 * EPS;
    let bp = &mut body.body;
    if !x.flip_h
        && !x.flip_v
        && upright(t.rot)
        && bp.rot.is_none_or(upright)
        && bp.vert.is_none_or(|v| v == TextDir::Horizontal)
        && bp.upright != Some(true)
    {
        // Same orientation as the shape: express the rectangle as insets from the shape's text area.
        let c = x.affine().inverse() * t.center();
        let (l, top) = (c.x - t.w / 2.0, c.y - t.h / 2.0);
        let (r, b) = (l + t.w, top + t.h);
        let area = text_area(&s.geom, x.w, x.h);
        let extra = [l - area.x0, top - area.y0, area.x1 - r, area.y1 - b];
        if extra.iter().all(|v| v.is_finite() && *v >= -EPS) {
            let [el, et, er, eb] = extra.map(|v| v.max(0.0));
            bp.inset_l = Some(bp.inset_l.unwrap_or(7.2) + el);
            bp.inset_t = Some(bp.inset_t.unwrap_or(3.6) + et);
            bp.inset_r = Some(bp.inset_r.unwrap_or(7.2) + er);
            bp.inset_b = Some(bp.inset_b.unwrap_or(3.6) + eb);
            return None;
        }
    }
    if ctx.count >= MAX_SHAPES || imp.smartart_shapes >= MAX_SMARTART_SHAPES {
        return None;
    }
    ctx.count += 1;
    imp.smartart_shapes += 1;
    let text = s.text.take();
    // No fill, outline or effects; the style keeps only the text colour and font.
    let style = s.style.clone().map(|mut st| {
        st.fill_ref.0 = 0;
        st.line_ref.0 = 0;
        st.effect_ref.0 = 0;
        st
    });
    Some(Shape {
        id: ctx.assign(imp, None),
        name: s.name.clone(),
        xfrm: Some(Xfrm { rot: turn(x.rot + t.rot), flip_h: false, flip_v: false, ..t }),
        fill: Some(Fill::None),
        line: Some(deckcraft_model::style::Line { fill: Some(Fill::None), ..Default::default() }),
        style,
        text,
        click: s.click.clone(),
        hover: s.hover.clone(),
        ..Default::default()
    })
}

/// Where a shape's geometry puts its text, in shape-local points (as the renderer computes it).
fn text_area(geom: &Geom, w: f64, h: f64) -> deckcraft_geom::Rect {
    let full = deckcraft_geom::Rect::new(0.0, 0.0, w, h);
    match geom {
        Geom::Preset { name, adj } => {
            preset::build(name, w, h, adj).or_else(|| preset::build("rect", w, h, &[])).map(|g| g.text_rect).unwrap_or(full)
        }
        Geom::Custom { text_rect: Some([l, t, r, b]), .. } if [l, t, r, b].iter().all(|v| v.is_finite()) => {
            deckcraft_geom::Rect::new(l * w, t * h, r * w, b * h).abs()
        }
        Geom::Custom { .. } => full,
    }
}

/// The outline of a SmartArt graphic (for the Text Pane), with its layout, quick style and colour
/// parts kept to be written back.
fn diagram_outline(imp: &mut Imp, part: &Part, rel_ids: &El, data: &El) -> Option<deckcraft_model::Diagram> {
    let nodes = crate::dgm::outline(data);
    if nodes.is_empty() {
        return None;
    }
    let (pkg, spent) = (imp.pkg, std::cell::Cell::new(imp.diagram_xml_bytes));
    let raw = |attr: &str| -> Option<String> {
        let rel = part.rels.get(rel_ids.attr(attr)?)?;
        let bytes = pkg.get(&rel.target)?;
        // Every diagram copies its definitions, so the copies share one presentation-wide budget.
        if bytes.len() > MAX_DIAGRAM_PART_BYTES || spent.get().saturating_add(bytes.len()) > MAX_DIAGRAM_XML_BYTES {
            return None;
        }
        let xml = String::from_utf8(bytes.to_vec()).ok()?;
        spent.set(spent.get() + xml.len());
        Some(xml)
    };
    let layout_xml = raw("r:lo");
    let (layout_id, cat) = layout_xml
        .as_deref()
        .and_then(|x| crate::xml::parse(x.as_bytes()).ok())
        .map(|d| {
            let cat = d.root.child("catLst").and_then(|c| c.child("cat")).and_then(|c| c.attr("type")).unwrap_or("").to_string();
            (d.root.attr("uniqueId").unwrap_or("").to_string(), cat)
        })
        .unwrap_or_default();
    let lo_type = data
        .path(&["ptLst"])
        .and_then(|l| l.children_named("pt").find(|p| p.attr("type") == Some("doc")))
        .and_then(|p| p.child("prSet"))
        .and_then(|p| p.attr("loTypeId"))
        .unwrap_or("");
    let id = if layout_id.is_empty() { lo_type.to_string() } else { layout_id };
    let pr = data.path(&["ptLst"]).and_then(|l| l.children_named("pt").find(|p| p.attr("type") == Some("doc"))).and_then(|p| p.child("prSet"));
    let style = crate::dgm::style_for(pr.and_then(|p| p.attr("qsTypeId")).unwrap_or("")).to_string();
    let colors = crate::dgm::colors_for(pr.and_then(|p| p.attr("csTypeId")).unwrap_or(""));
    let (style_xml, colors_xml) = (raw("r:qs"), raw("r:cs"));
    imp.diagram_xml_bytes = spent.get();
    Some(deckcraft_model::Diagram {
        kind: crate::dgm::kind_for(&id, &cat).to_string(),
        nodes,
        style,
        colors,
        imported: true,
        // Without the layout part the writer generates one for `kind`; empty keeps data's loTypeId in step with it.
        layout_id: if layout_xml.is_some() { id } else { String::new() },
        layout_xml,
        style_xml,
        colors_xml,
        // Kept by `keep_data` once its relationships are read.
        data_xml: None,
        data_rels: vec![],
    })
}

/// `size` is the graphic frame's width and height in points, used only when the table has no columns.
fn table(imp: &mut Imp, part: &Part, tbl: &El, size: Option<(f64, f64)>) -> Table {
    // A table naming no style is drawn by PowerPoint with thin dark grid lines ("No Style, Table
    // Grid"), not without lines.
    let mut t = Table { style: "grid".into(), first_row: false, band_row: false, ..Default::default() };
    if let Some(pr) = tbl.child("tblPr") {
        t.background = pr.elements().find(|e| e.local().ends_with("Fill") && e.local() != "noFill").and_then(|f| dml::fill_el(imp, part, f));
        t.effects = pr.child("effectLst").map(|e| Box::new(dml::effects(e)));
        t.first_row = pr.bool("firstRow").unwrap_or(false);
        t.first_col = pr.bool("firstCol").unwrap_or(false);
        t.last_row = pr.bool("lastRow").unwrap_or(false);
        t.last_col = pr.bool("lastCol").unwrap_or(false);
        t.band_row = pr.bool("bandRow").unwrap_or(false);
        t.band_col = pr.bool("bandCol").unwrap_or(false);
        t.rtl = pr.bool("rtl");
        if let Some(id) = pr.child("tableStyleId").map(|e| e.text()) {
            // A style the file defines is drawn from its definition (by its GUID).
            // DeckCraft's own styles (written with GUIDs derived from their ids) map back to them.
            let up = id.trim().to_ascii_uppercase();
            t.style =
                if imp.table_style_ids.contains(&up) && !crate::tables::is_own_guid(&up) { up } else { crate::tables::style_from_guid(id.trim()) };
        }
    }
    let grid: Vec<&El> = tbl.child("tblGrid").map(|g| g.children_named("gridCol").take(1000).collect()).unwrap_or_default();
    t.cols = grid.iter().map(|c| dml::pt(c, "w").unwrap_or(72.0).clamp(0.0, 20_000.0)).collect();
    let col_ids: Vec<Option<String>> = grid.iter().map(|c| super::ext_value(c, crate::opc::EXT_COL_ID, "colId", "val")).collect();
    if col_ids.iter().any(Option::is_some) {
        t.col_ids = col_ids;
    }
    for tr in tbl.children_named("tr").take(1000) {
        let mut row = Row {
            height: dml::pt(tr, "h").unwrap_or(0.0).clamp(0.0, 20_000.0),
            cells: vec![],
            id: super::ext_value(tr, crate::opc::EXT_ROW_ID, "rowId", "val"),
        };
        for tc in tr.children_named("tc").take(1000) {
            row.cells.push(cell(imp, part, tc));
        }
        t.rows.push(row);
    }
    if t.cols.is_empty() {
        let n = t.rows.iter().map(|r| r.cells.len()).max().unwrap_or(0);
        t.cols = vec![72.0; n];
    }
    // No grid columns and no cells: PowerPoint needs 1..=1000 a:gridCol ([MS-OI29500] 2.1.1425), so
    // the table gets one column as wide as its frame (and one empty row if it has none) instead of
    // being saved with an empty a:tblGrid.
    if t.cols.is_empty() {
        let usable = |v: f64| v.is_finite() && v > 0.0;
        let w = size.map(|s| s.0).filter(|w| usable(*w)).unwrap_or(72.0).clamp(0.0, 20_000.0);
        t.cols = vec![w];
        if t.rows.is_empty() {
            let h = size.map(|s| s.1).filter(|h| usable(*h)).unwrap_or(0.0).clamp(0.0, 20_000.0);
            t.rows.push(Row { height: h, cells: vec![Cell::new("")], id: None });
        }
    }
    if t.over_cap() {
        imp.warn(format!("a table in {} is over {} cells; its last rows were left out", part.name, deckcraft_model::table::MAX_CELLS));
    }
    t.normalize();
    t
}

fn cell(imp: &mut Imp, part: &Part, tc: &El) -> Cell {
    let mut c = Cell {
        grid_span: tc.u32("gridSpan").unwrap_or(1).clamp(1, 1000),
        row_span: tc.u32("rowSpan").unwrap_or(1).clamp(1, 1000),
        h_merge: tc.bool("hMerge").unwrap_or(false),
        v_merge: tc.bool("vMerge").unwrap_or(false),
        ..Default::default()
    };
    if let Some(tx) = tc.child("txBody") {
        c.text = dml::text_body(imp, part, tx);
    }
    if let Some(pr) = tc.child("tcPr") {
        if ["marL", "marR", "marT", "marB"].iter().any(|n| pr.has_attr(n)) {
            c.margins = Some([
                dml::pt(pr, "marL").unwrap_or(7.2),
                dml::pt(pr, "marR").unwrap_or(7.2),
                dml::pt(pr, "marT").unwrap_or(3.6),
                dml::pt(pr, "marB").unwrap_or(3.6),
            ]);
        }
        c.anchor = pr.attr("anchor").and_then(Anchor::from_xml);
        c.anchor_ctr = pr.bool("anchorCtr");
        c.horz_overflow = pr.attr("horzOverflow").and_then(deckcraft_model::text::TextOverflow::from_horz_xml);
        c.vertical = pr.attr("vert").and_then(TextDir::from_xml);
        for (i, n) in ["lnL", "lnR", "lnT", "lnB"].iter().enumerate() {
            if let Some(ln) = pr.child(n)
                && let Some(b) = c.borders.get_mut(i)
            {
                *b = Some(dml::line(imp, part, ln));
            }
        }
        c.diag_down = pr.child("lnTlToBr").map(|l| dml::line(imp, part, l));
        c.diag_up = pr.child("lnBlToTr").map(|l| dml::line(imp, part, l));
        c.fill = dml::fill_of(imp, part, pr);
        c.raw_cell_3d = pr.child("cell3D").filter(|e| !super::has_rel_refs(e)).map(|e| part.keep(e));
        if let Some(ext) = pr.child("extLst").filter(|e| !super::has_rel_refs(e)) {
            let kept: String = ext.elements().map(|e| part.keep(e)).collect();
            c.raw_properties_ext = Some(kept).filter(|k| !k.is_empty());
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vml_style_lengths_in_points() {
        let x = vml_style_box("position:absolute;margin-left:1in;margin-top:2.54cm;width:96px;height:25.4mm").expect("box");
        assert!((x.x - 72.0).abs() < 1e-9 && (x.y - 72.0).abs() < 1e-9 && (x.w - 72.0).abs() < 1e-9 && (x.h - 72.0).abs() < 1e-9, "{x:?}");
        let x = vml_style_box("left:12700;top:0;width:25400;height:10pt").expect("EMU without a unit");
        assert!((x.x - 1.0).abs() < 1e-9 && (x.w - 2.0).abs() < 1e-9 && (x.h - 10.0).abs() < 1e-9, "{x:?}");
        assert!(vml_style_box("left:10pt;top:10pt").is_none(), "no size");
        assert!(vml_style_box("width:nonsense;height:1pt").is_none());
    }
}

#[cfg(test)]
mod preset_geom_tests {
    use super::*;

    fn geom(xml: &str) -> Geom {
        let doc = crate::xml::parse(xml.as_bytes()).unwrap();
        preset_geom(&doc.root)
    }

    // A file may give some adjust values and rely on the defaults for the rest. A preset outside the
    // gallery had no defaults, so a missing value read as 0: a bentConnector4 with only adj2 lost
    // its middle leg.
    #[test]
    fn a_missing_adjust_value_takes_the_spec_default() {
        let a = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
        let g = geom(&format!(r#"<a:prstGeom {a} prst="bentConnector4"><a:avLst><a:gd name="adj2" fmla="val 25000"/></a:avLst></a:prstGeom>"#));
        assert!(matches!(&g, Geom::Preset { name, adj } if name == "bentConnector4" && adj == &[50000.0, 25000.0]), "{g:?}");
        let g = geom(&format!(r#"<a:prstGeom {a} prst="bentConnector5"><a:avLst><a:gd name="adj3" fmla="val 10000"/></a:avLst></a:prstGeom>"#));
        assert!(matches!(&g, Geom::Preset { adj, .. } if adj == &[50000.0, 50000.0, 10000.0]), "{g:?}");
    }
}
