//! Shape trees: autoshapes, pictures, groups, connectors, tables, charts, media, ink, 3-D models and kept objects.

use std::collections::{HashMap, HashSet};

use deckcraft_geom::Xfrm;
use deckcraft_model::style::Fill;
use deckcraft_model::style::PictureFill;
use deckcraft_model::table::{Cell, Table};
use deckcraft_model::{Geom, PhType, Shape, ShapeId, ShapeKind, ShapeStyle, Zoom, ZoomKind, walk};

use super::dml::{self, emu, emu_pos};
use super::{Exp, Out};
use crate::opc::{NS_MC, NS_P14};
use crate::xml::{A, W};

/// cNvPr ids for one part.
pub struct IdMap {
    pub map: HashMap<ShapeId, u32>,
    next: u32,
}

impl IdMap {
    pub fn build(shapes: &[Shape]) -> Self {
        let mut map = HashMap::new();
        let mut used = HashSet::new();
        let mut max = 1u32;
        walk(shapes, &mut |s, _| {
            if s.id.0 >= 2 && s.id.0 < i32::MAX as u32 {
                max = max.max(s.id.0);
            }
        });
        let mut next = max;
        walk(shapes, &mut |s, _| {
            let id = if s.id.0 >= 2 && s.id.0 < i32::MAX as u32 && !used.contains(&s.id.0) {
                s.id.0
            } else {
                next = next.saturating_add(1);
                next
            };
            used.insert(id);
            map.entry(s.id).or_insert(id);
        });
        IdMap { map, next }
    }
    pub fn get(&self, id: ShapeId) -> Option<u32> {
        self.map.get(&id).copied()
    }
    pub fn fresh(&mut self) -> u32 {
        self.next = self.next.saturating_add(1);
        self.next
    }
}

pub struct Ctx<'a> {
    pub ids: &'a mut IdMap,
    /// The shape id written for the shape currently being written (duplicate model ids get fresh ones).
    pub written: HashSet<u32>,
}

impl Ctx<'_> {
    fn id_for(&mut self, s: &Shape) -> u32 {
        let id = self.ids.get(s.id).unwrap_or(0);
        if id >= 2 && self.written.insert(id) {
            return id;
        }
        let f = self.ids.fresh();
        self.written.insert(f);
        f
    }
}

fn preset_name(name: &str) -> &str {
    if name == "textBox" || name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric()) { "rect" } else { name }
}

/// Non-adjust shape guides some presets carry in their `avLst` (ECMA-376 default values).
fn extra_guides(name: &str) -> &'static [(&'static str, i64)] {
    match name {
        "star5" | "pentagon" => &[("hf", 105_146), ("vf", 110_557)],
        "star7" | "heptagon" => &[("hf", 102_572), ("vf", 105_210)],
        "star6" => &[("hf", 115_470)],
        "star10" => &[("hf", 105_146)],
        "hexagon" => &[("vf", 115_470)],
        "decagon" => &[("vf", 105_146)],
        _ => &[],
    }
}

/// `ext` is the shape's size in points (custom geometry writes its text box and sites in it).
pub fn geometry(w: &mut W, g: &Geom, ext: (f64, f64)) {
    match g {
        Geom::Preset { name, adj } => {
            let name = preset_name(name);
            w.open("a:prstGeom", A::new().a("prst", name));
            if adj.is_empty() {
                w.empty0("a:avLst");
            } else {
                // PowerPoint wants the complete guide list once any is given.
                let defaults = deckcraft_geom::preset::adjust_defaults(name);
                let mut vals: Vec<f64> = adj.iter().take(16).copied().collect();
                while vals.len() < defaults.len() {
                    vals.push(defaults.get(vals.len()).copied().unwrap_or(0.0));
                }
                w.open0("a:avLst");
                // A lone guide is `adj`, except in these presets, which name it `adj1` (as PowerPoint
                // writes them); PowerPoint won't open a file that renames it (#214).
                let adj1 = matches!(name, "bentConnector3" | "curvedConnector3" | "frame" | "mathPlus" | "mathMinus" | "mathMultiply");
                let single = !adj1 && if defaults.is_empty() { vals.len() == 1 } else { defaults.len() == 1 };
                for (i, v) in vals.iter().enumerate() {
                    let n = if single && i == 0 { "adj".to_string() } else { format!("adj{}", i + 1) };
                    // A near-zero-width connector can need a large ratio for an ordinary-size bend.
                    // Keep guide literals bounded to the signed integer serialization domain.
                    let v = if v.is_finite() { v.round().clamp(i64::MIN as f64, i64::MAX as f64) as i64 } else { 0 };
                    w.empty("a:gd", A::new().a("name", n).a("fmla", format!("val {v}")));
                }
                for (n, v) in extra_guides(name) {
                    w.empty("a:gd", A::new().a("name", *n).a("fmla", format!("val {v}")));
                }
                w.close("a:avLst");
            }
            w.close("a:prstGeom");
        }
        Geom::Custom { paths, text_rect, sites } => {
            if paths.is_empty() {
                w.open("a:prstGeom", A::new().a("prst", "rect"));
                w.empty0("a:avLst");
                w.close("a:prstGeom");
            } else {
                crate::custgeom::write_cust_geom(w, paths, *text_rect, sites, (dml::emu_pos(ext.0) as f64, dml::emu_pos(ext.1) as f64));
            }
        }
    }
}

fn cnvpr(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape) {
    let a = A::new()
        .a("id", id)
        .a("name", if s.name.is_empty() { format!("Shape {id}") } else { s.name.clone() })
        .o("descr", (!s.descr.is_empty()).then_some(s.descr.as_str()))
        .t("hidden", s.hidden)
        .o("title", (!s.title.is_empty()).then_some(s.title.as_str()));
    if s.click.is_none() && s.hover.is_none() && !s.decorative && s.creation_id.is_none() {
        w.empty("p:cNvPr", a);
        return;
    }
    w.open("p:cNvPr", a);
    if let Some(h) = &s.click {
        dml::hyperlink(w, x, o, "a:hlinkClick", h);
    }
    if let Some(h) = &s.hover {
        dml::hyperlink(w, x, o, "a:hlinkHover", h);
    }
    if s.decorative || s.creation_id.is_some() {
        w.open0("a:extLst");
        if let Some(id) = &s.creation_id {
            w.open("a:ext", A::new().a("uri", crate::opc::EXT_CREATION_ID));
            w.empty("a16:creationId", A::new().a("xmlns:a16", crate::opc::NS_A16).a("id", id));
            w.close("a:ext");
        }
        if s.decorative {
            w.open("a:ext", A::new().a("uri", "{C183D7F6-B498-43B3-948B-1728B52AA6E4}"));
            w.empty("adec:decorative", A::new().a("xmlns:adec", "http://schemas.microsoft.com/office/drawing/2017/decorative").a("val", "1"));
            w.close("a:ext");
        }
        w.close("a:extLst");
    }
    w.close("p:cNvPr");
}

/// What a `p:nvPr` may hold for the element it is written in: PowerPoint rejects `p:ph` in a
/// connector's or group's non-visual properties and `isPhoto` on a group ([MS-OI29500] 2.1.1126),
/// though ECMA-376 Part 1 §19.3.1.33 allows both everywhere.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NvKind {
    /// `p:sp`, `p:pic`, `p:graphicFrame`: everything.
    Any,
    /// `p:cxnSp`: no `p:ph`.
    Connector,
    /// `p:grpSp`: no `p:ph`, no `isPhoto`.
    Group,
}

fn nv_pr(w: &mut W, x: &mut Exp, o: &mut Out, s: &Shape) {
    nv_pr_for(w, x, o, s, NvKind::Any);
}

fn nv_pr_for(w: &mut W, x: &mut Exp, o: &mut Out, s: &Shape, kind: NvKind) {
    let photo = if kind == NvKind::Group { None } else { s.is_photo };
    let ph = if kind == NvKind::Any { s.ph.as_ref() } else { None };
    let a = A::new().t("userDrawn", s.user_drawn).b("isPhoto", photo);
    if ph.is_none() && s.tags.is_empty() && s.mod_id.is_none() && s.wav_sound.is_none() {
        w.empty("p:nvPr", a);
        return;
    }
    w.open("p:nvPr", a);
    if let Some(ph) = ph {
        let ty = match ph.kind {
            PhType::Obj => None,
            k => Some(k.xml()),
        };
        let sz = ph.size.as_deref().filter(|z| matches!(*z, "full" | "half" | "quarter"));
        w.empty(
            "p:ph",
            A::new()
                .o("type", ty)
                .o("orient", ph.vertical.then_some("vert"))
                .o("sz", sz)
                .o("idx", (ph.idx != 0).then_some(ph.idx))
                .t("hasCustomPrompt", ph.has_custom_prompt),
        );
    }
    wav_sound(w, x, o, s);
    super::cust_data(w, x, o, &s.tags);
    if let Some(m) = &s.mod_id {
        w.open0("p:extLst");
        w.open("p:ext", A::new().a("uri", crate::opc::EXT_MOD_ID));
        w.empty("p14:modId", A::new().a("xmlns:p14", crate::opc::NS_P14).a("val", m));
        w.close("p:ext");
        w.close("p:extLst");
    }
    w.close("p:nvPr");
}

/// `a:wavAudioFile` (after `p:ph`, before `p:custDataLst`): the shape's embedded sound.
fn wav_sound(w: &mut W, x: &mut Exp, o: &mut Out, s: &Shape) {
    let Some(snd) = &s.wav_sound else { return };
    if x.media(snd.media).is_none_or(|m| m.data.is_empty()) {
        return;
    }
    let Some(rid) = x.media_rel(o, snd.media, "audio") else { return };
    w.empty("a:wavAudioFile", A::new().a("r:embed", rid).a("name", &snd.name).b("builtIn", snd.built_in));
}

/// Locking attributes. Lock writes the full set PowerPoint writes for the element's kind (and
/// reads back as locked): see `read::shapes::is_locked`.
fn locks(w: &mut W, tag: &str, s: &Shape) {
    let f = s.lock_flags;
    let picture = tag == "a:picLocks";
    let group = tag == "a:grpSpLocks";
    let frame = tag == "a:graphicFrameLocks";
    // A connector or group never saves its placeholder (see `NvKind`), so it doesn't lock grouping.
    let ph = s.ph.is_some() && !group && tag != "a:cxnSpLocks";
    let mut a = A::new().t("noChangeAspect", picture).t("noGrp", f.no_grp || ph || s.locked || frame);
    if group {
        a = a.t("noUngrp", f.no_ungrp || s.locked);
    }
    if frame {
        a = a.t("noDrilldown", f.no_drilldown || s.locked);
    } else {
        a = a.t("noRot", f.no_rot || s.locked);
    }
    a = a.t("noMove", f.no_move || s.locked).t("noResize", f.no_resize || s.locked);
    if !group && !frame {
        a = a
            .t("noEditPoints", f.no_edit_points || s.locked)
            .t("noAdjustHandles", f.no_adjust_handles || s.locked)
            .t("noChangeArrowheads", f.no_change_arrowheads || s.locked)
            .t("noChangeShapeType", f.no_change_shape_type || s.locked);
        if picture {
            a = a.t("noCrop", f.no_crop || s.locked);
        } else if tag == "a:spLocks" {
            a = a.t("noTextEdit", f.no_text_edit);
        }
    }
    a = a.t("noSelect", f.no_select).t("noChangeAspect", f.no_change_aspect && !picture);
    if !a.v.is_empty() {
        w.empty(tag, a);
    }
}

fn style(w: &mut W, st: &ShapeStyle) {
    style_tag(w, st, "p:style");
}

fn style_tag(w: &mut W, st: &ShapeStyle, tag: &str) {
    w.open0(tag);
    for (tag, (idx, c)) in [("a:lnRef", &st.line_ref), ("a:fillRef", &st.fill_ref), ("a:effectRef", &st.effect_ref)] {
        w.open(tag, A::new().a("idx", idx));
        dml::color(w, c);
        w.close(tag);
    }
    let idx = match st.font_ref.0.as_str() {
        "major" | "minor" | "none" => st.font_ref.0.as_str(),
        _ => "minor",
    };
    match &st.font_ref.1 {
        Some(c) => {
            w.open("a:fontRef", A::new().a("idx", idx));
            dml::color(w, c);
            w.close("a:fontRef");
        }
        None => w.empty("a:fontRef", A::new().a("idx", idx)),
    }
    w.close(tag);
}

/// `p:spPr` contents (also used for pictures and connectors).
fn sp_pr(w: &mut W, x: &mut Exp, o: &mut Out, s: &Shape, geom: bool) {
    sp_pr_tag(w, x, o, s, geom, "p:spPr");
}

fn sp_pr_tag(w: &mut W, x: &mut Exp, o: &mut Out, s: &Shape, geom: bool, tag: &str) {
    w.open(tag, bw_mode(s));
    if let Some(xf) = &s.xfrm {
        dml::xfrm(w, "a:xfrm", xf, None);
    }
    if geom
        && (s.xfrm.is_some() || s.ph.is_none() || !matches!(&s.geom, Geom::Preset { name, adj } if name == "rect" && adj.is_empty()))
        && !crate::custgeom::write_source(w, s)
    {
        geometry(w, &s.geom, s.xfrm.map(|x| (x.w, x.h)).unwrap_or((0.0, 0.0)));
    }
    if let Some(f) = &s.fill {
        dml::fill(w, x, o, f);
    }
    if let Some(l) = &s.line {
        dml::line(w, x, o, "a:ln", l);
    }
    let kept_graph = tag == "p:spPr" && crate::effect_graph::write_source(w, s);
    if let Some(fx) = &s.effects {
        if !kept_graph {
            dml::effects(w, fx);
        }
        if let Some(raw) = &fx.raw3d {
            w.raw(raw);
        } else if let Some(xml) = fx.bevel.as_deref().and_then(dml::bevel_sp3d) {
            w.raw(&xml);
        }
    }
    sp_pr_ext(w, s);
    w.close(tag);
}

/// `bwMode` of the shape's `spPr` / `grpSpPr`, as read.
fn bw_mode(s: &Shape) -> A {
    A::new().o("bwMode", s.bw_mode.as_deref().and_then(deckcraft_model::bw_mode))
}

/// The kept `a:spPr/a:extLst` (last child of `spPr`, ECMA-376 Part 1 §20.1.2.2.35). A remembered
/// fill (`a14:hiddenFill`) is only meaningful while the shape has no fill, and a remembered line
/// (`a14:hiddenLine`) while its line is No line; otherwise they're dropped.
fn sp_pr_ext(w: &mut W, s: &Shape) {
    let Some(raw) = s.sp_pr_ext.as_deref().filter(|r| !r.trim().is_empty()) else { return };
    let Ok(d) = crate::xml::parse(format!("<x>{raw}</x>").as_bytes()) else { return };
    let no_fill = s.fill == Some(Fill::None);
    let no_line = s.line.as_ref().is_some_and(|l| l.fill == Some(Fill::None));
    let exts: Vec<String> = d
        .root
        .elements()
        .filter(|e| e.is("ext") && e.has_attr("uri"))
        .filter(|e| (no_fill || e.child("hiddenFill").is_none()) && (no_line || e.child("hiddenLine").is_none()))
        .map(|e| e.to_xml())
        .collect();
    if exts.is_empty() {
        return;
    }
    w.open0("a:extLst");
    for e in exts {
        w.raw(&e);
    }
    w.close("a:extLst");
}

/// Write the children of a shape tree.
pub fn shapes(w: &mut W, x: &mut Exp, o: &mut Out, cx: &mut Ctx, list: &[Shape], depth: usize) {
    if depth > 32 {
        return;
    }
    for s in list {
        shape(w, x, o, cx, s, depth);
    }
}

pub fn shape(w: &mut W, x: &mut Exp, o: &mut Out, cx: &mut Ctx, s: &Shape, depth: usize) {
    match &s.kind {
        ShapeKind::Shape => {
            if s.text.as_ref().is_some_and(dml::has_math) {
                // Equations: OMML for readers that know it, plain text otherwise.
                w.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
                w.open("mc:Choice", A::new().a("xmlns:a14", crate::opc::NS_A14).a("Requires", "a14"));
                let id = cx.id_for(s);
                sp(w, x, o, id, s, true);
                w.close("mc:Choice");
                w.open0("mc:Fallback");
                sp(w, x, o, id, s, false);
                w.close("mc:Fallback");
                w.close("mc:AlternateContent");
            } else {
                let id = cx.id_for(s);
                sp(w, x, o, id, s, false);
            }
        }
        ShapeKind::Picture { fill } if s.zoom.as_ref().and_then(|z| zoom_target(x, z)).is_some() => {
            let id = cx.id_for(s);
            zoom(w, x, o, id, s, fill);
        }
        ShapeKind::Picture { fill } => {
            let id = cx.id_for(s);
            picture(w, x, o, id, s, fill);
        }
        ShapeKind::Group { children, child } if s.diagram.is_some() && depth < 32 => {
            if let Some(d) = &s.diagram {
                diagram(w, x, o, cx, s, d, children, child);
            }
        }
        ShapeKind::Group { children, child } => {
            let id = cx.id_for(s);
            w.open0("p:grpSp");
            w.open0("p:nvGrpSpPr");
            cnvpr(w, x, o, id, s);
            w.open0("p:cNvGrpSpPr");
            locks(w, "a:grpSpLocks", s);
            w.close("p:cNvGrpSpPr");
            nv_pr_for(w, x, o, s, NvKind::Group);
            w.close("p:nvGrpSpPr");
            w.open("p:grpSpPr", bw_mode(s));
            let xf = s.xfrm.unwrap_or(*child);
            dml::xfrm(w, "a:xfrm", &xf, Some(child));
            if let Some(f) = &s.fill {
                dml::fill(w, x, o, f);
            }
            if let Some(fx) = &s.effects {
                if fx.fill_overlay.is_some()
                    || fx.glow.is_some()
                    || fx.inner_shadow.is_some()
                    || fx.outer_shadow.is_some()
                    || fx.reflection.is_some()
                    || fx.soft_edge.is_some()
                {
                    dml::effects(w, fx);
                }
                if let Some(raw) =
                    fx.raw3d.as_deref().map(|s| s.find("<a:sp3d").map_or(s, |i| &s[..i])).and_then(|s| dml::valid_raw3d(s, &["scene3d"]))
                {
                    w.raw(raw);
                }
            }
            w.close("p:grpSpPr");
            shapes(w, x, o, cx, children, depth + 1);
            w.close("p:grpSp");
        }
        ShapeKind::Connector { start, end } => {
            let id = cx.id_for(s);
            w.open0("p:cxnSp");
            w.open0("p:nvCxnSpPr");
            cnvpr(w, x, o, id, s);
            let st = start.and_then(|(sid, site)| cx.ids.get(sid).map(|i| (i, site)));
            let en = end.and_then(|(sid, site)| cx.ids.get(sid).map(|i| (i, site)));
            if st.is_none() && en.is_none() && !s.locked && s.lock_flags.is_empty() {
                w.empty0("p:cNvCxnSpPr");
            } else {
                w.open0("p:cNvCxnSpPr");
                locks(w, "a:cxnSpLocks", s);
                if let Some((i, site)) = st {
                    w.empty("a:stCxn", A::new().a("id", i).a("idx", site));
                }
                if let Some((i, site)) = en {
                    w.empty("a:endCxn", A::new().a("id", i).a("idx", site));
                }
                w.close("p:cNvCxnSpPr");
            }
            nv_pr_for(w, x, o, s, NvKind::Connector);
            w.close("p:nvCxnSpPr");
            let mut s2 = s.clone();
            if matches!(s2.fill, Some(Fill::Background)) {
                s2.fill = None;
            }
            if s2.geom.preset_name() == Some("rect") {
                s2.geom = Geom::preset("line");
            }
            sp_pr(w, x, o, &s2, true);
            if let Some(st) = &s.style {
                style(w, st);
            }
            w.close("p:cxnSp");
        }
        ShapeKind::Table(t) => {
            let id = cx.id_for(s);
            frame_open(w, x, o, id, s);
            w.open("a:graphicData", A::new().a("uri", "http://schemas.openxmlformats.org/drawingml/2006/table"));
            table(w, x, o, t);
            w.close("a:graphicData");
            frame_close(w);
        }
        ShapeKind::Chart(c) => {
            let id = cx.id_for(s);
            // An unchanged Office 2016 chart goes back as itself, with a plain chart of the same
            // data for readers without `cx1`, as PowerPoint writes it.
            let ex = x.chartex_rel(o, c);
            if let Some(exid) = &ex {
                w.open("mc:AlternateContent", A::new().a("xmlns:mc", "http://schemas.openxmlformats.org/markup-compatibility/2006"));
                w.open("mc:Choice", A::new().a("xmlns:cx1", "http://schemas.microsoft.com/office/drawing/2015/9/8/chartex").a("Requires", "cx1"));
                frame_open(w, x, o, id, s);
                w.open("a:graphicData", A::new().a("uri", super::chart::NS_CX));
                w.empty("cx:chart", A::new().a("xmlns:cx", super::chart::NS_CX).a("r:id", exid));
                w.close("a:graphicData");
                frame_close(w);
                w.close("mc:Choice");
                w.open0("mc:Fallback");
            }
            let mut plain = (**c).clone();
            plain.raw = plain.raw.filter(|r| !super::chart::is_chartex_xml(r));
            if ex.is_some() {
                // The kept workbook belongs to the `chartEx` part; the fallback has none.
                plain.kept = Default::default();
            }
            // A chart made here carries the text sizes it is drawn at, so PowerPoint draws it so.
            if let Some(xf) = &s.xfrm {
                super::chart::fill_drawn_text_sizes(&mut plain, xf.w, xf.h);
            }
            let rid = x.chart_rel(o, &plain, ex.is_none());
            frame_open(w, x, o, id, s);
            w.open("a:graphicData", A::new().a("uri", "http://schemas.openxmlformats.org/drawingml/2006/chart"));
            w.empty("c:chart", A::new().a("xmlns:c", crate::opc::NS_C).a("r:id", rid));
            w.close("a:graphicData");
            frame_close(w);
            if ex.is_some() {
                w.close("mc:Fallback");
                w.close("mc:AlternateContent");
            }
        }
        ShapeKind::Media(m) => {
            let id = cx.id_for(s);
            media(w, x, o, id, s, m);
        }
        ShapeKind::Model3d { media, poster } => write_model(w, x, o, cx, s, *media, *poster),
        ShapeKind::Ink { strokes } => {
            // Unchanged ink read from PowerPoint goes back as its InkML part, with the freeform
            // lines below as the fallback for readers without ink.
            let id = cx.id_for(s);
            let src = s.ink_source.filter(|i| i.fingerprint == deckcraft_model::ink_fingerprint(strokes));
            let rid = src.and_then(|i| x.media_rel(o, i.media, crate::opc::RT_INK));
            if let Some(rid) = &rid {
                w.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
                w.open("mc:Choice", A::new().a("xmlns:p14", NS_P14).a("Requires", "p14"));
                w.open("p:contentPart", A::new().a("p14:bwMode", "auto").a("r:id", rid));
                w.open0("p14:nvContentPartPr");
                w.empty("p14:cNvPr", A::new().a("id", id).a("name", if s.name.is_empty() { format!("Ink {id}") } else { s.name.clone() }));
                w.empty0("p14:cNvContentPartPr");
                w.empty0("p14:nvPr");
                w.close("p14:nvContentPartPr");
                if let Some(xf) = &s.xfrm {
                    dml::xfrm(w, "p14:xfrm", xf, None);
                }
                w.close("p:contentPart");
                w.close("mc:Choice");
                w.open0("mc:Fallback");
            }
            // Ink becomes a group of freeform lines.
            let xf = s.xfrm.unwrap_or_default();
            w.open0("p:grpSp");
            w.open0("p:nvGrpSpPr");
            cnvpr(w, x, o, id, s);
            w.empty0("p:cNvGrpSpPr");
            w.empty0("p:nvPr");
            w.close("p:nvGrpSpPr");
            w.open0("p:grpSpPr");
            dml::xfrm(w, "a:xfrm", &xf, Some(&xf));
            w.close("p:grpSpPr");
            for (i, st) in strokes.iter().enumerate().take(10_000) {
                let Some(stroke) = ink_shape(st, i) else { continue };
                let sid = cx.ids.fresh();
                sp(w, x, o, sid, &stroke, false);
            }
            w.close("p:grpSp");
            if rid.is_some() {
                w.close("mc:Fallback");
                w.close("mc:AlternateContent");
            }
        }
        ShapeKind::Opaque { xml, preview, label, parts, external } => opaque(w, x, o, cx, s, xml, *preview, label, parts, external),
    }
}

fn picture(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape, fill: &PictureFill) {
    w.open0("p:pic");
    w.open0("p:nvPicPr");
    cnvpr(w, x, o, id, s);
    w.open("p:cNvPicPr", A::new().b("preferRelativeResize", s.prefer_relative_resize));
    locks(w, "a:picLocks", s);
    w.close("p:cNvPicPr");
    nv_pr(w, x, o, s);
    w.close("p:nvPicPr");
    if x.p.media(fill.media).is_some() {
        dml::blip_fill(w, x, o, "p:blipFill", fill);
    } else {
        w.empty0("p:blipFill");
    }
    sp_pr(w, x, o, &without_picture_fill(s), true);
    if let Some(st) = &s.style {
        style(w, st);
    }
    w.close("p:pic");
}

/// The shape without a fill a picture can't have behind its image.
fn without_picture_fill(s: &Shape) -> Shape {
    let mut s2 = s.clone();
    if matches!(s2.fill, Some(Fill::Picture(_) | Fill::Background)) {
        s2.fill = None;
    }
    s2
}

const NS_SLIDE_ZOOM: &str = "http://schemas.microsoft.com/office/powerpoint/2016/slidezoom";
const NS_SECTION_ZOOM: &str = "http://schemas.microsoft.com/office/powerpoint/2016/sectionzoom";
const NS_SUMMARY_ZOOM: &str = "http://schemas.microsoft.com/office/powerpoint/2016/summaryzoom";
const NS_P166: &str = "http://schemas.microsoft.com/office/powerpoint/2016/6/main";

/// What a zoom object names as its target: a slide zoom the target's `p:sldId/@id`, a section
/// or summary zoom the `p14:section/@id` of the section starting at the target. `None` when the
/// slide (or such a section) is gone.
fn zoom_target(x: &Exp, z: &Zoom) -> Option<(&'static str, String)> {
    let index = x.p.slides.iter().position(|sl| sl.id == z.target)?;
    match z.kind {
        ZoomKind::Slide => Some(("sldId", (256 + index).to_string())),
        ZoomKind::Section | ZoomKind::Summary => super::section_starting_at(x.p, index).map(|g| ("sectionId", g)),
    }
}

/// A zoom as PowerPoint writes it ([MS-PPTX] slide, section and summary zoom): the zoom object for
/// readers that know it, and the linked picture as the fallback for the rest.
fn zoom(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape, fill: &PictureFill) {
    let Some(z) = &s.zoom else { return };
    let Some((target_attr, target)) = zoom_target(x, z) else { return };
    let (prefix, ns, root, obj) = match z.kind {
        ZoomKind::Slide => ("pslz", NS_SLIDE_ZOOM, "pslz:sldZm", "pslz:sldZmObj"),
        ZoomKind::Section => ("psez", NS_SECTION_ZOOM, "psez:sectionZm", "psez:sectionZmObj"),
        ZoomKind::Summary => ("psuz", NS_SUMMARY_ZOOM, "psuz:summZm", "psuz:summZmObj"),
    };
    let xmlns = match z.kind {
        ZoomKind::Slide => "xmlns:pslz",
        ZoomKind::Section => "xmlns:psez",
        ZoomKind::Summary => "xmlns:psuz",
    };
    w.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
    w.open("mc:Choice", A::new().a(xmlns, ns).a("Requires", prefix));
    // The click link belongs to the fallback picture; the zoom object carries its own target.
    let mut frame = s.clone();
    frame.click = None;
    frame.hover = None;
    frame_open(w, x, o, id, &frame);
    w.open("a:graphicData", A::new().a("uri", ns));
    w.open0(root);
    let mut a = A::new().a(target_attr, target);
    if z.kind == ZoomKind::Slide {
        let cid = x.p.slides.iter().find(|sl| sl.id == z.target).and_then(|sl| sl.creation_id.as_deref()).and_then(|c| c.trim().parse::<u32>().ok());
        a = a.a("cId", cid.unwrap_or(0));
    }
    w.open(obj, a);
    let mut attrs: Vec<(String, String)> =
        z.attrs.iter().filter(|(k, _)| !k.starts_with("xmlns") && k != "returnToParent" && k != "transitionDur").cloned().collect();
    if !attrs.iter().any(|(k, _)| k == "id") {
        attrs.insert(0, ("id".into(), crate::tables::guid(&format!("zoom:{}:{}", s.id.0, z.target.0))));
    }
    attrs.push(("returnToParent".into(), if s.click.as_ref().is_some_and(|l| l.zoom_return.is_some()) { "1" } else { "0" }.into()));
    attrs.push(("transitionDur".into(), z.transition_ms.to_string()));
    attrs.push(("xmlns:p166".into(), NS_P166.into()));
    let zm = format!("{prefix}:zmPr");
    w.open_attrs(&zm, &attrs);
    dml::blip_fill(w, x, o, "p166:blipFill", fill);
    sp_pr_tag(w, x, o, &without_picture_fill(s), true, "p166:spPr");
    w.close(&zm);
    w.close(obj);
    w.close(root);
    w.close("a:graphicData");
    frame_close(w);
    w.close("mc:Choice");
    w.open0("mc:Fallback");
    picture(w, x, o, id, s, fill);
    w.close("mc:Fallback");
    w.close("mc:AlternateContent");
}

fn model_rel(x: &mut Exp, o: &mut Out, media: deckcraft_model::MediaId) -> Option<String> {
    if x.media(media).is_none_or(|m| m.data.is_empty()) {
        return None;
    }
    x.media_rel(o, media, crate::opc::RT_MODEL3D)
}

fn write_model_part(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape, rid: &str) {
    w.open("p:contentPart", A::new().a("r:id", rid));
    w.open0("p:nvContentPartPr");
    cnvpr(w, x, o, id, s);
    w.empty0("p:cNvContentPartPr");
    w.empty0("p:nvPr");
    w.close("p:nvContentPartPr");
    if let Some(xf) = &s.xfrm {
        dml::xfrm(w, "p:xfrm", xf, None);
    }
    w.close("p:contentPart");
}

const NS_AM3D: &str = "http://schemas.microsoft.com/office/drawing/2017/model3d";

/// A kept `am3d:model3d` element with its relationship ids pointed at this slide's copies of its
/// parts (`model_rid` for the model itself). `None` when it doesn't parse or a part is gone.
fn kept_model3d(x: &mut Exp, o: &mut Out, k: &deckcraft_model::Model3dFrame, model_rid: &str) -> Option<crate::xml::El> {
    let doc = crate::xml::parse(k.xml.as_bytes()).ok().filter(|d| d.root.is("model3d"))?;
    let mut root = doc.root;
    let old_model = root.attr("r:embed").filter(|v| !v.is_empty())?.to_string();
    let mut ids = std::collections::HashMap::new();
    for r in crate::read::rel_refs(&root) {
        let new = if r == old_model {
            model_rid.to_string()
        } else {
            let (_, kind, m) = k.parts.iter().find(|(id, ..)| *id == r)?;
            x.media_rel(o, *m, kind)?
        };
        ids.insert(r, new);
    }
    set_rel_ids(&mut root, &ids, 0);
    Some(root)
}

/// A 3-D model graphic frame at the shape's current place, holding the kept `am3d:model3d`.
fn write_model_frame(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape, model: &crate::xml::El) {
    frame_open(w, x, o, id, s);
    w.open("a:graphicData", A::new().a("uri", NS_AM3D));
    w.raw(&model.to_xml());
    w.close("a:graphicData");
    frame_close(w);
}

fn write_model(
    w: &mut W,
    x: &mut Exp,
    o: &mut Out,
    cx: &mut Ctx,
    s: &Shape,
    media: deckcraft_model::MediaId,
    poster: Option<deckcraft_model::MediaId>,
) {
    let Some(rid) = model_rel(x, o, media) else {
        log::warn!("pptx: 3-D model '{}' has no embedded part", s.name);
        return;
    };
    let id = cx.id_for(s);
    let poster = poster.filter(|p| x.media(*p).is_some_and(|m| !m.data.is_empty()));
    let kept = s.model3d_frame.as_ref().and_then(|k| kept_model3d(x, o, k, &rid));
    let Some(poster) = poster else {
        match kept {
            Some(el) => {
                w.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
                w.open("mc:Choice", A::new().a("xmlns:am3d", NS_AM3D).a("Requires", "am3d"));
                write_model_frame(w, x, o, id, s, &el);
                w.close("mc:Choice");
                w.close("mc:AlternateContent");
            }
            None => write_model_part(w, x, o, id, s, &rid),
        }
        return;
    };
    // Older readers draw the fallback picture; readers that know `am3d` use the model.
    w.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
    w.open("mc:Choice", A::new().a("xmlns:am3d", NS_AM3D).a("Requires", "am3d"));
    match kept {
        Some(el) => write_model_frame(w, x, o, id, s, &el),
        None => write_model_part(w, x, o, id, s, &rid),
    }
    w.close("mc:Choice");
    w.open0("mc:Fallback");
    let pic = Shape {
        id: ShapeId(0),
        name: s.name.clone(),
        xfrm: s.xfrm,
        kind: ShapeKind::Picture { fill: deckcraft_model::style::PictureFill { media: poster, ..Default::default() } },
        ..Default::default()
    };
    let pid = cx.ids.fresh();
    shape_with_id(w, x, o, cx, &pic, pid);
    w.close("mc:Fallback");
    w.close("mc:AlternateContent");
}

/// A SmartArt graphic: a graphic frame naming its data, layout, quick style and colour parts,
/// with the group's shapes as the cached drawing PowerPoint shows until it lays the diagram out.
#[allow(clippy::too_many_arguments)]
fn diagram(w: &mut W, x: &mut Exp, o: &mut Out, cx: &mut Ctx, s: &Shape, d: &deckcraft_model::Diagram, children: &[Shape], child: &Xfrm) {
    use crate::dgm;
    let id = cx.id_for(s);
    let n = x.next_diagram();
    let frame = s.xfrm.unwrap_or(*child);
    let name = |kind: &str| format!("ppt/diagrams/{kind}{n}.xml");
    // The drawing: the group's shapes in the frame's own coordinates.
    let dname = name("drawing");
    let mut dout = Out::new(&dname);
    let mut dw = W::new();
    dw.open(
        "dsp:drawing",
        A::new().a("xmlns:dgm", dgm::NS_DGM).a("xmlns:dsp", dgm::NS_DSP).a("xmlns:a", crate::opc::NS_A).a("xmlns:r", crate::opc::NS_R),
    );
    dw.open0("dsp:spTree");
    dw.open0("dsp:nvGrpSpPr");
    dw.empty("dsp:cNvPr", A::new().a("id", 0).a("name", ""));
    dw.empty0("dsp:cNvGrpSpPr");
    dw.close("dsp:nvGrpSpPr");
    dw.empty0("dsp:grpSpPr");
    let (sx, sy) = (frame.w / child.w.max(1e-6), frame.h / child.h.max(1e-6));
    let mut k = 0;
    let mut flat = vec![];
    walk(children, &mut |c, _| match &c.kind {
        ShapeKind::Shape => flat.push(c.clone()),
        ShapeKind::Connector { .. } => {
            let mut sc = c.clone();
            if sc.geom.preset_name() == Some("rect") {
                sc.geom = Geom::preset("line");
            }
            flat.push(sc);
        }
        ShapeKind::Picture { fill } => {
            let mut sc = c.clone();
            sc.kind = ShapeKind::Shape;
            sc.fill = Some(deckcraft_model::style::Fill::Picture(fill.clone()));
            flat.push(sc);
        }
        _ => {}
    });
    for mut c in flat.into_iter().take(10_000) {
        if let Some(xf) = &mut c.xfrm {
            *xf = Xfrm { x: (xf.x - child.x) * sx, y: (xf.y - child.y) * sy, w: xf.w * sx, h: xf.h * sy, ..*xf };
        }
        k += 1;
        dw.open("dsp:sp", A::new().a("modelId", format!("{{{:08X}-5D1A-4C0A-9E5B-{k:012X}}}", s.id.0)));
        dw.open0("dsp:nvSpPr");
        dw.empty("dsp:cNvPr", A::new().a("id", 0).a("name", ""));
        dw.empty0("dsp:cNvSpPr");
        dw.close("dsp:nvSpPr");
        sp_pr_tag(&mut dw, x, &mut dout, &c, true, "dsp:spPr");
        if let Some(st) = &c.style {
            style_tag(&mut dw, st, "dsp:style");
        }
        if let Some(tb) = &c.text {
            dml::text_body(&mut dw, x, &mut dout, "dsp:txBody", &shape_text_anchored(&c, tb), false);
        }
        dw.close("dsp:sp");
    }
    dw.close("dsp:spTree");
    dw.close("dsp:drawing");
    x.pkg.xml_part(&dname, dgm::CT_DRAWING, dw.finish());
    x.pkg.rels(&dname, &dout.rels);
    let rel = |o: &mut Out, kind: &str, part: &str| o.rels.add_new(kind, &crate::opc::relative(&o.name, part), false);
    let drawing_rel = rel(o, dgm::RT_DRAWING, &dname);
    let data = name("data");
    if let Some((xml, rels)) = kept_data(x, &data, d, &drawing_rel) {
        x.pkg.xml_part(&data, dgm::CT_DATA, xml);
        x.pkg.rels(&data, &rels);
    } else {
        // Node pictures: on the data model's presentation points, through the data part's rels.
        let mut mout = Out::new(&data);
        let pics: Vec<(usize, String)> =
            d.nodes.iter().enumerate().filter_map(|(k, n)| n.picture.and_then(|m| x.media_rel(&mut mout, m, "image")).map(|r| (k, r))).collect();
        x.pkg.xml_part(&data, dgm::CT_DATA, dgm::data_xml(d, s.id.0, &drawing_rel, &pics));
        x.pkg.rels(&data, &mout.rels);
    }
    let dm = rel(o, "diagramData", &data);
    let layout = name("layout");
    let lo_xml = d.layout_xml.clone().map(String::into_bytes).unwrap_or_else(|| dgm::layout_xml(&d.kind));
    x.pkg.xml_part(&layout, dgm::CT_LAYOUT, lo_xml);
    let lo = rel(o, "diagramLayout", &layout);
    let style = name("quickStyle");
    x.pkg.xml_part(&style, dgm::CT_STYLE, d.style_xml.clone().map(String::into_bytes).unwrap_or_else(|| dgm::style_xml(&d.style)));
    let qs = rel(o, "diagramQuickStyle", &style);
    let colors = name("colors");
    x.pkg.xml_part(&colors, dgm::CT_COLORS, d.colors_xml.clone().map(String::into_bytes).unwrap_or_else(|| dgm::colors_xml(&d.colors)));
    let cs = rel(o, "diagramColors", &colors);
    let mut fs = s.clone();
    fs.xfrm = Some(frame);
    frame_open(w, x, o, id, &fs);
    w.open("a:graphicData", A::new().a("uri", "http://schemas.openxmlformats.org/drawingml/2006/diagram"));
    w.empty("dgm:relIds", A::new().a("xmlns:dgm", dgm::NS_DGM).a("r:dm", dm).a("r:lo", lo).a("r:qs", qs).a("r:cs", cs));
    w.close("a:graphicData");
    frame_close(w);
}

/// The file's own data part of an unedited SmartArt graphic, with its relationships under the ids
/// its XML uses, when its outline is still the diagram's: `dsp:dataModelExt@relId` names the
/// drawing relationship (`drawing_rel`) this save wrote. `None` (generate the part from the
/// outline) when nothing is kept, the outline, style or colours differ, or a relationship's target
/// is no longer in the presentation.
fn kept_data(x: &mut Exp, part: &str, d: &deckcraft_model::Diagram, drawing_rel: &str) -> Option<(Vec<u8>, crate::opc::RelsOut)> {
    use crate::dgm;
    use deckcraft_model::DiagramRelTarget;
    let xml = d.data_xml.as_deref().filter(|_| d.imported)?;
    let doc = crate::xml::parse(xml.as_bytes()).ok()?;
    let mut nodes = dgm::outline(&doc.root);
    for (k, rid) in dgm::node_pictures(&doc.root) {
        let media = d.data_rels.iter().find(|r| r.id == rid).and_then(|r| match r.target {
            DiagramRelTarget::Media { media } => Some(media),
            _ => None,
        });
        if let Some(n) = nodes.get_mut(k) {
            n.picture = media;
        }
    }
    let pr = doc.root.path(&["ptLst"]).and_then(|l| l.children_named("pt").find(|p| p.attr("type") == Some("doc"))).and_then(|p| p.child("prSet"));
    let style = dgm::style_for(pr.and_then(|p| p.attr("qsTypeId")).unwrap_or(""));
    let colors = dgm::colors_for(pr.and_then(|p| p.attr("csTypeId")).unwrap_or(""));
    if nodes != d.nodes || style != d.style || colors != d.colors {
        return None;
    }
    // Every target is checked before any media part is written for it.
    let reachable = d.data_rels.iter().all(|r| match &r.target {
        DiagramRelTarget::Media { media } => x.media(*media).is_some_and(|m| !m.data.is_empty()),
        DiagramRelTarget::External { url } => !url.is_empty(),
        DiagramRelTarget::Slide { slide } => x.slide_parts.contains_key(slide),
    });
    if !reachable {
        return None;
    }
    let mut rels = crate::opc::RelsOut::default();
    for r in &d.data_rels {
        let (target, external) = match &r.target {
            DiagramRelTarget::Media { media } => (crate::opc::relative(part, &x.media_part(*media)?), false),
            DiagramRelTarget::External { url } => (url.clone(), true),
            DiagramRelTarget::Slide { slide } => (crate::opc::relative(part, x.slide_parts.get(slide)?), false),
        };
        rels.items.push((r.id.clone(), r.rel_type.clone(), target, external));
    }
    Some((dgm::with_drawing_rel(xml, drawing_rel).into_bytes(), rels))
}

fn ink_shape(st: &deckcraft_model::InkStroke, i: usize) -> Option<Shape> {
    let pts: Vec<(f64, f64)> = st.points.iter().filter(|p| p.0.is_finite() && p.1.is_finite()).map(|p| (p.0, p.1)).collect();
    let (x0, y0) = pts.iter().fold((f64::MAX, f64::MAX), |a, p| (a.0.min(p.0), a.1.min(p.1)));
    let (x1, y1) = pts.iter().fold((f64::MIN, f64::MIN), |a, p| (a.0.max(p.0), a.1.max(p.1)));
    if pts.len() < 2 {
        return None;
    }
    let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    // PPTX keeps one line width. A pressured stroke exports at its mean sample width;
    // a legacy flat `0.5` stroke stays at the pen width.
    let legacy = deckcraft_model::ink_pressure_is_legacy(&st.points);
    let width = if legacy {
        st.width
    } else {
        let n = st.points.len().max(1) as f64;
        st.points.iter().map(|p| deckcraft_model::ink_sample_width(st.width, p.2, false)).sum::<f64>() / n
    };
    let mut d = String::new();
    for (k, (px, py)) in pts.iter().enumerate() {
        d.push_str(if k == 0 { "M " } else { "L " });
        d.push_str(&format!("{:.2} {:.2} ", px - x0, py - y0));
    }
    let mut c = deckcraft_model::style::ColorRef::rgb(st.color.with_alpha(255));
    if st.highlighter {
        c = c.with(deckcraft_color::ColorTransform::Alpha(50_000));
    }
    Some(Shape {
        id: ShapeId(0),
        name: format!("Ink {}", i + 1),
        xfrm: Some(Xfrm::new(x0, y0, w, h)),
        geom: Geom::custom(vec![deckcraft_model::CustomPath { w, h, d, fill: deckcraft_geom::preset::FillMode::None, stroke: true }]),
        fill: Some(Fill::None),
        line: Some(deckcraft_model::Line {
            cap: Some(deckcraft_model::style::LineCap::Round),
            join: Some(deckcraft_model::style::LineJoin::Round),
            ..deckcraft_model::Line::solid(c, width.max(0.25))
        }),
        ..Default::default()
    })
}

fn sp(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape, math: bool) {
    w.open("p:sp", A::new().t("useBgFill", matches!(s.fill, Some(Fill::Background))));
    w.open0("p:nvSpPr");
    cnvpr(w, x, o, id, s);
    let mut cnv = A::new();
    if s.text_box {
        cnv = cnv.a("txBox", "1");
    }
    let lock = s.ph.is_some() || s.locked || !s.lock_flags.is_empty();
    if lock {
        w.open("p:cNvSpPr", cnv);
        locks(w, "a:spLocks", s);
        w.close("p:cNvSpPr");
    } else {
        w.empty("p:cNvSpPr", cnv);
    }
    nv_pr(w, x, o, s);
    w.close("p:nvSpPr");
    let tmp;
    let sref = if matches!(s.fill, Some(Fill::Background)) {
        let mut c = s.clone();
        c.fill = None;
        tmp = c;
        &tmp
    } else {
        s
    };
    sp_pr(w, x, o, sref, true);
    if let Some(st) = &s.style {
        style(w, st);
    }
    if let Some(tb) = &s.text {
        dml::text_body(w, x, o, "p:txBody", &shape_text_anchored(s, tb), math);
    }
    w.close("p:sp");
}

/// A shape's text without its own anchor sits in the middle in the model; a file without one
/// would put it at the top, so say so. Placeholders and text boxes keep their body as is.
fn shape_text_anchored<'a>(s: &Shape, tb: &'a deckcraft_model::text::TextBody) -> std::borrow::Cow<'a, deckcraft_model::text::TextBody> {
    if s.ph.is_none() && !s.text_box && tb.body.anchor.is_none() {
        let mut tb = tb.clone();
        tb.body.anchor = Some(deckcraft_model::text::Anchor::Middle);
        std::borrow::Cow::Owned(tb)
    } else {
        std::borrow::Cow::Borrowed(tb)
    }
}

fn frame_open(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape) {
    w.open0("p:graphicFrame");
    w.open0("p:nvGraphicFramePr");
    cnvpr(w, x, o, id, s);
    w.open0("p:cNvGraphicFramePr");
    locks(w, "a:graphicFrameLocks", s);
    w.close("p:cNvGraphicFramePr");
    nv_pr(w, x, o, s);
    w.close("p:nvGraphicFramePr");
    let xf = s.xfrm.unwrap_or_default();
    let mut xf0 = xf;
    xf0.rot = 0.0;
    xf0.flip_h = false;
    xf0.flip_v = false;
    dml::xfrm(w, "p:xfrm", &xf0, None);
    w.open0("a:graphic");
}

/// An `a:extLst` holding one a16 `val` id (`a16:rowId`, `a16:colId`).
fn a16_id(w: &mut W, uri: &str, tag: &str, id: &str) {
    w.open0("a:extLst");
    w.open("a:ext", A::new().a("uri", uri));
    w.empty(tag, A::new().a("xmlns:a16", crate::opc::NS_A16).a("val", id));
    w.close("a:ext");
    w.close("a:extLst");
}

fn frame_close(w: &mut W) {
    w.close("a:graphic");
    w.close("p:graphicFrame");
}

fn table(w: &mut W, x: &mut Exp, o: &mut Out, t: &Table) {
    x.table_over_cap |= t.over_cap();
    let t = t.normalized();
    w.open0("a:tbl");
    let (guid, _) = crate::tables::guid_for_style(&t.style);
    if x.table_style_set.insert(t.style.clone()) {
        x.table_styles.push(t.style.clone());
    }
    w.open(
        "a:tblPr",
        A::new()
            .t("firstRow", t.first_row)
            .t("firstCol", t.first_col)
            .t("lastRow", t.last_row)
            .t("lastCol", t.last_col)
            .t("bandRow", t.band_row)
            .t("bandCol", t.band_col)
            .b("rtl", t.rtl),
    );
    if let Some(f) = &t.background {
        dml::fill(w, x, o, f);
    }
    if let Some(fx) = &t.effects {
        dml::effects(w, fx);
    }
    w.elt("a:tableStyleId", &guid);
    w.close("a:tblPr");
    w.open0("a:tblGrid");
    for (i, c) in t.cols.iter().enumerate() {
        let a = A::new().a("w", emu_pos(*c));
        match t.col_ids.get(i).and_then(Option::as_ref) {
            Some(id) => {
                w.open("a:gridCol", a);
                a16_id(w, crate::opc::EXT_COL_ID, "a16:colId", id);
                w.close("a:gridCol");
            }
            None => w.empty("a:gridCol", a),
        }
    }
    w.close("a:tblGrid");
    for row in &t.rows {
        w.open("a:tr", A::new().a("h", emu_pos(row.height)));
        for c in &row.cells {
            w.open(
                "a:tc",
                A::new()
                    .o("gridSpan", (c.grid_span > 1).then_some(c.grid_span))
                    .o("rowSpan", (c.row_span > 1).then_some(c.row_span))
                    .t("hMerge", c.h_merge)
                    .t("vMerge", c.v_merge),
            );
            dml::text_body(w, x, o, "a:txBody", &c.text, false);
            let mut a = A::new();
            if let Some(m) = c.margins {
                a = a.a("marL", emu(m[0])).a("marR", emu(m[1])).a("marT", emu(m[2])).a("marB", emu(m[3]));
            }
            a = a.o("vert", c.vertical.map(|v| v.xml())).o(
                "anchor",
                c.anchor.map(|a| match a {
                    deckcraft_model::text::Anchor::Justified | deckcraft_model::text::Anchor::Distributed => "t",
                    other => other.xml(),
                }),
            );
            a = a.b("anchorCtr", c.anchor_ctr);
            a = a.o("horzOverflow", deckcraft_model::text::TextOverflow::horz_xml(c.horz_overflow));
            w.open("a:tcPr", a);
            for (tag, l) in [
                ("a:lnL", &c.borders[0]),
                ("a:lnR", &c.borders[1]),
                ("a:lnT", &c.borders[2]),
                ("a:lnB", &c.borders[3]),
                ("a:lnTlToBr", &c.diag_down),
                ("a:lnBlToTr", &c.diag_up),
            ] {
                if let Some(l) = l {
                    dml::line(w, x, o, tag, l);
                }
            }
            if let Some(f) = &c.fill {
                match f {
                    Fill::Background => {}
                    f => dml::fill(w, x, o, f),
                }
            }
            cell_3d(w, c);
            cell_properties_ext(w, c);
            w.close("a:tcPr");
            w.close("a:tc");
        }
        if let Some(id) = &row.id {
            a16_id(w, crate::opc::EXT_ROW_ID, "a16:rowId", id);
        }
        w.close("a:tr");
    }
    w.close("a:tbl");
}

/// The kept `a:tcPr/a:cell3D` (ECMA-376 Part 1 §21.1.3, `CT_Cell3D`), after the fill.
fn cell_3d(w: &mut W, c: &Cell) {
    let Some(raw) = c.raw_cell_3d.as_deref().filter(|r| !r.trim().is_empty()) else { return };
    let Ok(d) = crate::xml::parse(format!("<x>{raw}</x>").as_bytes()) else { return };
    if let Some(e) = d.root.elements().find(|e| e.is("cell3D")) {
        w.raw(&e.to_xml());
    }
}

/// The kept `a:tcPr/a:extLst` children, last in `tcPr`.
fn cell_properties_ext(w: &mut W, c: &Cell) {
    let Some(raw) = c.raw_properties_ext.as_deref().filter(|r| !r.trim().is_empty()) else { return };
    let Ok(d) = crate::xml::parse(format!("<x>{raw}</x>").as_bytes()) else { return };
    let exts: Vec<String> = d.root.elements().filter(|e| e.is("ext") && e.has_attr("uri")).map(|e| e.to_xml()).collect();
    if exts.is_empty() {
        return;
    }
    w.open0("a:extLst");
    for e in exts {
        w.raw(&e);
    }
    w.close("a:extLst");
}

fn media(w: &mut W, x: &mut Exp, o: &mut Out, id: u32, s: &Shape, m: &deckcraft_model::MediaClip) {
    let kind = if m.video { "video" } else { "audio" };
    let link = x.media_rel(o, m.media, kind);
    let embed = x.media_rel_new(o, m.media, crate::opc::RT_MEDIA);
    w.open0("p:pic");
    w.open0("p:nvPicPr");
    let mut s2 = s.clone();
    if s2.click.is_none() {
        s2.click = Some(deckcraft_model::text::Hyperlink {
            action: deckcraft_model::text::Action::PlayMedia,
            tooltip: String::new(),
            highlight_click: false,
            sound: None,
            stop_sound: false,
            zoom_return: None,
            history: None,
            target_frame: None,
        });
    }
    cnvpr(w, x, o, id, &s2);
    w.open0("p:cNvPicPr");
    locks(w, "a:picLocks", s);
    w.close("p:cNvPicPr");
    w.open("p:nvPr", A::new().t("userDrawn", s.user_drawn).b("isPhoto", s.is_photo));
    if let Some(ph) = &s.ph {
        let _ = ph;
    }
    let tag = if m.video { "a:videoFile" } else { "a:audioFile" };
    if let Some(l) = &link {
        w.empty(tag, A::new().a("r:link", l));
    }
    if let Some(e) = &embed {
        w.open0("p:extLst");
        w.open("p:ext", A::new().a("uri", "{DAA4B4D4-6D71-4841-9C94-3DE7FCFB9230}"));
        w.open("p14:media", A::new().a("xmlns:p14", crate::opc::NS_P14).a("r:embed", e));
        if m.trim_start_ms > 0 || m.trim_end_ms > 0 {
            w.empty(
                "p14:trim",
                A::new().o("st", (m.trim_start_ms > 0).then_some(m.trim_start_ms)).o("end", (m.trim_end_ms > 0).then_some(m.trim_end_ms)),
            );
        }
        if m.fade_in_ms > 0 || m.fade_out_ms > 0 {
            w.empty("p14:fade", A::new().o("in", (m.fade_in_ms > 0).then_some(m.fade_in_ms)).o("out", (m.fade_out_ms > 0).then_some(m.fade_out_ms)));
        }
        if !m.bookmarks.is_empty() {
            w.open0("p14:bmkLst");
            for (n, t) in m.bookmarks.iter().take(1000) {
                w.empty("p14:bmk", A::new().a("name", n).a("time", t));
            }
            w.close("p14:bmkLst");
        }
        w.close("p14:media");
        w.close("p:ext");
        w.close("p:extLst");
    }
    w.close("p:nvPr");
    w.close("p:nvPicPr");
    let poster = deckcraft_model::style::PictureFill { media: m.poster.unwrap_or_default(), crop: m.crop, ..Default::default() };
    dml::blip_fill(w, x, o, "p:blipFill", &poster);
    let mut s3 = s.clone();
    s3.fill = None;
    sp_pr(w, x, o, &s3, true);
    w.close("p:pic");
}

#[allow(clippy::too_many_arguments)]
fn opaque(
    w: &mut W,
    x: &mut Exp,
    o: &mut Out,
    cx: &mut Ctx,
    s: &Shape,
    xml: &str,
    preview: Option<deckcraft_model::MediaId>,
    label: &str,
    parts: &[(String, String, deckcraft_model::MediaId)],
    external: &[(String, String, String)],
) {
    // Kept XML is written back as it was when every part it references was kept too, with those
    // parts re-added under this slide's relationship ids. External relationships (a linked OLE
    // object's source) are re-created with the same type and target, `TargetMode="External"`.
    if let Ok(doc) = crate::xml::parse(xml.as_bytes())
        && matches!(doc.root.local(), "graphicFrame" | "sp" | "grpSp" | "cxnSp")
    {
        // An old Office 97 diagram names its shape in the slide's VML drawing: written with that
        // drawing or not at all.
        if let Some(spid) = legacy_spid(&doc.root) {
            let vml = parts.iter().find(|(id, ..)| !id.contains('/'));
            let rel = vml.and_then(|(rid, kind, m)| {
                let prefix = format!("{rid}/");
                let inner: Vec<(&str, &str, deckcraft_model::MediaId)> =
                    parts.iter().filter_map(|(id, kind, m)| Some((id.strip_prefix(&prefix)?, kind.as_str(), *m))).collect();
                let links: Vec<(&str, &str, &str)> =
                    external.iter().filter_map(|(id, kind, t)| Some((id.strip_prefix(&prefix)?, kind.as_str(), t.as_str()))).collect();
                x.vml_rel(o, kind, *m, &inner, &links)
            });
            if rel.is_none() {
                log::warn!("pptx: legacy diagram '{spid}' has lost its VML drawing and is not written");
                return;
            }
        }
        let mut part_map: std::collections::HashMap<&str, (&str, deckcraft_model::MediaId)> = std::collections::HashMap::new();
        for (id, kind, m) in parts {
            part_map.entry(id.as_str()).or_insert((kind.as_str(), *m));
        }
        let mut link_map: std::collections::HashMap<&str, (&str, &str)> = std::collections::HashMap::new();
        for (id, kind, target) in external {
            link_map.entry(id.as_str()).or_insert((kind.as_str(), target.as_str()));
        }
        if let Some(ids) = crate::read::rel_refs(&doc.root)
            .iter()
            .map(|r| {
                if let Some((kind, target)) = link_map.get(r.as_str()) {
                    return Some((r.clone(), o.rels.add(kind, target, true)));
                }
                let (kind, m) = part_map.get(r.as_str())?;
                if kind.ends_with("/package") {
                    return Some((r.clone(), x.embedding_rel(o, *m, kind)?));
                }
                Some((r.clone(), x.media_rel(o, *m, kind)?))
            })
            .collect::<Option<std::collections::HashMap<_, _>>>()
        {
            let mut root = doc.root;
            set_rel_ids(&mut root, &ids, 0);
            frame_position(&mut root, s);
            ole_fallback(&mut root, x, o, preview);
            let id = cx.id_for(s);
            set_cnvpr_id(&mut root, id);
            w.raw(&root.to_xml());
            return;
        }
    }
    log::warn!("pptx: object '{label}' written as its preview picture");
    let id = cx.id_for(s);
    let mut p = s.clone();
    if p.name.is_empty() {
        p.name = label.to_string();
    }
    match preview {
        Some(m) if x.media(m).is_some() => {
            p.kind = ShapeKind::Picture { fill: deckcraft_model::style::PictureFill { media: m, ..Default::default() } };
            p.ph = None;
            shape_with_id(w, x, o, cx, &p, id);
        }
        _ => {
            p.kind = ShapeKind::Shape;
            p.ph = None;
            p.geom = Geom::preset("rect");
            p.fill = Some(Fill::None);
            p.text = None;
            sp(w, x, o, id, &p, false);
        }
    }
}

/// A kept graphic frame is written where the shape now is (moved or resized since it was read or
/// inserted): its `p:xfrm` offset and extent take the shape's position.
fn frame_position(root: &mut crate::xml::El, s: &Shape) {
    let Some(t) = s.xfrm else { return };
    if !root.is("graphicFrame") {
        return;
    }
    let Some(xf) = root.elements_mut().find(|e| e.is("xfrm")) else { return };
    for c in xf.elements_mut() {
        if c.is("off") {
            c.set_attr("x", &emu(t.x).to_string());
            c.set_attr("y", &emu(t.y).to_string());
        } else if c.is("ext") {
            c.set_attr("cx", &emu(t.w).to_string());
            c.set_attr("cy", &emu(t.h).to_string());
        }
    }
}

/// The `spid` of a graphic frame holding an old Office 97 diagram (`com:legacyDrawing`).
fn legacy_spid(root: &crate::xml::El) -> Option<&str> {
    let gd = root.child("graphic")?.child("graphicData")?;
    if gd.attr("uri") != Some(crate::opc::NS_COMPAT) {
        return None;
    }
    gd.child("legacyDrawing")?.attr("spid")
}

fn shape_with_id(w: &mut W, x: &mut Exp, o: &mut Out, cx: &mut Ctx, s: &Shape, id: u32) {
    // Pictures only: reuse the given id.
    if let ShapeKind::Picture { fill } = &s.kind {
        w.open0("p:pic");
        w.open0("p:nvPicPr");
        cnvpr(w, x, o, id, s);
        w.open0("p:cNvPicPr");
        locks(w, "a:picLocks", s);
        w.close("p:cNvPicPr");
        w.empty0("p:nvPr");
        w.close("p:nvPicPr");
        if x.p.media(fill.media).is_some() {
            dml::blip_fill(w, x, o, "p:blipFill", fill);
        } else {
            w.empty0("p:blipFill");
        }
        // As for any picture, a colour or pattern fill shows behind the image (an object's preview
        // keeps its fallback picture's fill).
        let mut s2 = s.clone();
        if matches!(s2.fill, Some(Fill::Picture(_) | Fill::Background)) {
            s2.fill = None;
        }
        sp_pr(w, x, o, &s2, true);
        w.close("p:pic");
    } else {
        shape(w, x, o, cx, s, 0);
    }
}

/// An ActiveX control kept from a read deck: its `p:control` element (`xml`) parsed, with the
/// part its `r:id` names, when that part was kept. Anything else is no control we can write.
fn kept_control(s: &Shape) -> Option<(crate::xml::El, &[(String, String, deckcraft_model::MediaId)])> {
    let ShapeKind::Opaque { xml, parts, .. } = &s.kind else { return None };
    let doc = crate::xml::parse(xml.as_bytes()).ok()?;
    let rid = doc.root.attr("r:id")?;
    (doc.root.is("control") && parts.iter().any(|(id, ..)| id == rid)).then_some((doc.root, parts.as_slice()))
}

/// Whether `s` is written in the slide's `p:controls` rather than its shape tree. A pasted copy of
/// a control carries its parts and saves as a control of its own, with its own copy of the ActiveX
/// part; one grouped with other shapes can't sit in `p:controls` and saves as its picture.
pub fn is_control(s: &Shape) -> bool {
    kept_control(s).is_some()
}

/// The slide's ActiveX controls (`p:controls`, after `p:spTree`), each in PowerPoint 2010's form:
/// the kept ActiveX part (and its binary) under a new relationship, and a `p:pic` with the
/// control's picture at its current position. No VML drawing is written, so no `spid`.
pub fn controls(w: &mut W, x: &mut Exp, o: &mut Out, cx: &mut Ctx, list: &[&Shape]) {
    let mut opened = false;
    for s in list {
        let Some((el, parts)) = kept_control(s) else { continue };
        let Some(rid) = el.attr("r:id") else { continue };
        let Some((_, _, ax)) = parts.iter().find(|(id, ..)| id == rid) else { continue };
        let prefix = format!("{rid}/");
        let inner: Vec<(&str, &str, deckcraft_model::MediaId)> =
            parts.iter().filter_map(|(id, kind, m)| Some((id.strip_prefix(&prefix)?, kind.as_str(), *m))).collect();
        let Some(new_rid) = x.activex_rel(o, *ax, &inner) else {
            log::warn!("pptx: ActiveX control '{}' has lost its part and is not written", s.name);
            continue;
        };
        if !opened {
            w.open0("p:controls");
            opened = true;
        }
        let name = if s.name.is_empty() { el.attr("name").unwrap_or("") } else { s.name.as_str() };
        let size = |n: &str, v: f64| el.attr(n).and_then(|a| a.parse::<i64>().ok()).filter(|v| *v > 0).unwrap_or_else(|| emu(v));
        let (w_pt, h_pt) = s.xfrm.map(|t| (t.w, t.h)).unwrap_or_default();
        let a = A::new()
            .a("name", name)
            .a("r:id", &new_rid)
            .a("imgW", size("imgW", w_pt))
            .a("imgH", size("imgH", h_pt))
            .o("showAsIcon", el.bool("showAsIcon").filter(|b| *b).map(|_| "1"));
        w.open("p:control", a);
        control_picture(w, x, o, cx, s);
        w.close("p:control");
    }
    if opened {
        w.close("p:controls");
    }
}

/// A control's picture as a plain `p:pic`: its preview at the control's name and position, with
/// no ActiveX part. Written inside `p:control`, and on its own in the shape tree of a page that
/// can't carry controls (a notes page, the notes master, the handout master).
pub fn control_picture(w: &mut W, x: &mut Exp, o: &mut Out, cx: &mut Ctx, s: &Shape) {
    let preview = match &s.kind {
        ShapeKind::Opaque { preview, .. } => *preview,
        _ => None,
    };
    let mut p = s.clone();
    p.ph = None;
    // A control drawn with nothing still keeps its place: no media has this id, so the
    // picture is written with an empty `p:blipFill`.
    p.kind = ShapeKind::Picture {
        fill: deckcraft_model::style::PictureFill { media: preview.unwrap_or(deckcraft_model::MediaId(u32::MAX)), ..Default::default() },
    };
    let id = cx.id_for(s);
    shape_with_id(w, x, o, cx, &p, id);
}

/// A legacy OLE object finds its preview in the slide's VML drawing through `spid`, and PowerPoint
/// won't open the slide without it. We don't write that drawing, so write PowerPoint's own
/// fallback form instead: no `spid`, and the preview as a `p:pic`.
fn ole_fallback(root: &mut crate::xml::El, x: &mut Exp, o: &mut Out, preview: Option<deckcraft_model::MediaId>) {
    let xfrm = root.child("xfrm").map(|t| {
        let at = |e: &str, a: &str| t.child(e).and_then(|c| c.attr(a)).unwrap_or("0").to_string();
        (at("off", "x"), at("off", "y"), at("ext", "cx"), at("ext", "cy"))
    });
    let Some(ole) = root
        .elements_mut()
        .find(|e| e.is("graphic"))
        .and_then(|g| g.elements_mut().find(|e| e.is("graphicData")))
        .and_then(|d| d.elements_mut().find(|e| e.is("oleObj")))
    else {
        return;
    };
    if ole.child("pic").is_some() || ole.attr("spid").is_none() {
        return;
    }
    ole.attrs.retain(|(k, _)| k != "spid");
    let rel = preview.and_then(|m| x.media_rel(o, m, "image")).unwrap_or_else(|| x.placeholder_rel(o));
    let (ox, oy, cx, cy) = xfrm.unwrap_or_default();
    let pic = format!(
        r#"<p:pic><p:nvPicPr><p:cNvPr id="0" name=""/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="{rel}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x="{ox}" y="{oy}"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#
    );
    if let Ok(d) = crate::xml::parse(pic.as_bytes()) {
        ole.children.push(crate::xml::Node::El(d.root));
    }
}

fn set_rel_ids(e: &mut crate::xml::El, ids: &std::collections::HashMap<String, String>, depth: usize) {
    if depth > crate::xml::MAX_DEPTH {
        return;
    }
    for (k, v) in &mut e.attrs {
        if crate::read::is_rel_attr(k, v)
            && let Some(new) = ids.get(v.as_str())
        {
            v.clone_from(new);
        }
    }
    for c in e.elements_mut() {
        set_rel_ids(c, ids, depth + 1);
    }
}

fn set_cnvpr_id(el: &mut crate::xml::El, id: u32) {
    fn rec(e: &mut crate::xml::El, id: u32, depth: usize) -> bool {
        if depth > 8 {
            return false;
        }
        if e.is("cNvPr") {
            e.set_attr("id", &id.to_string());
            return true;
        }
        e.elements_mut().any(|c| rec(c, id, depth + 1))
    }
    rec(el, id, 0);
}

/// The fixed group header every shape tree starts with.
pub fn tree_header(w: &mut W, user_drawn: bool) {
    w.open0("p:nvGrpSpPr");
    w.empty("p:cNvPr", A::new().a("id", 1).a("name", ""));
    w.empty0("p:cNvGrpSpPr");
    w.empty("p:nvPr", A::new().t("userDrawn", user_drawn));
    w.close("p:nvGrpSpPr");
    w.open0("p:grpSpPr");
    w.open0("a:xfrm");
    w.empty("a:off", A::new().a("x", 0).a("y", 0));
    w.empty("a:ext", A::new().a("cx", 0).a("cy", 0));
    w.empty("a:chOff", A::new().a("x", 0).a("y", 0));
    w.empty("a:chExt", A::new().a("cx", 0).a("cy", 0));
    w.close("a:xfrm");
    w.close("p:grpSpPr");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Editing a cell's text and margins keeps its kept `a:cell3D` and `a:extLst`, in order.
    #[test]
    fn cell_edits_keep_3d_and_extensions() {
        let cell3d = r#"<a:cell3D prstMaterial="matte"><a:bevel w="25400" h="12700" prst="circle"/></a:cell3D>"#;
        let ext = r#"<a:ext uri="urn:deckcraft:test:cell"><probe:payload xmlns:probe="urn:deckcraft:test" value="kept"/></a:ext>"#;
        let c = Cell {
            text: deckcraft_model::text::TextBody::from_text("edited"),
            margins: Some([1.0, 2.0, 3.0, 4.0]),
            raw_cell_3d: Some(cell3d.to_string()),
            raw_properties_ext: Some(ext.to_string()),
            ..Default::default()
        };
        let t = Table { cols: vec![72.0], rows: vec![deckcraft_model::table::Row { height: 36.0, cells: vec![c], id: None }], ..Default::default() };
        let p = deckcraft_model::defaults::new_presentation(None);
        let mut x = Exp {
            p: &p,
            pkg: Default::default(),
            media_parts: Default::default(),
            tags_copies: Default::default(),
            tags_owner: Default::default(),
            media_at: Default::default(),
            n_image: 0,
            n_media: 0,
            n_ink: 0,
            n_chart: 0,
            n_diagram: 0,
            n_tags: 0,
            n_chartex: 0,
            n_kept: 0,
            n_embedding: 0,
            n_activex: 0,
            vml_parts: Default::default(),
            slide_parts: Default::default(),
            table_styles: vec![],
            table_over_cap: false,
            table_style_set: Default::default(),
            placeholder: None,
            slide_scheme: None,
        };
        let mut o = Out::new("ppt/slides/slide1.xml");
        let mut w = W::frag();
        table(&mut w, &mut x, &mut o, &t);
        let xml = String::from_utf8(w.finish()).unwrap_or_default();
        let at = |needle: &str| xml.find(needle);
        let (fill, bevel, ext_at) = (at("<a:marL"), at("<a:cell3D"), at("<a:extLst"));
        assert!(bevel.is_some() && ext_at.is_some(), "{xml}");
        assert!(fill < bevel && bevel < ext_at, "cell3D after fill, extLst last: {xml}");
        assert!(xml.contains("edited") && xml.contains(r#"marL="12700""#), "{xml}");
        assert!(xml.contains(r#"prstMaterial="matte""#) && xml.contains(r#"value="kept""#), "{xml}");
    }

    #[test]
    fn guide_literals_remain_finite_bounded_integers() {
        for (guide, expected) in [
            (f64::NAN, 0),
            (f64::INFINITY, 0),
            (f64::NEG_INFINITY, 0),
            (f64::MAX, i64::MAX),
            (f64::MIN, i64::MIN),
            (12500.6, 12501),
            (-12500.6, -12501),
        ] {
            let mut w = W::frag();
            geometry(&mut w, &Geom::Preset { name: "bentConnector3".into(), adj: vec![guide] }, (100.0, 100.0));
            assert!(w.s.contains(&format!(r#"fmla="val {expected}""#)), "{}", w.s);
        }
    }

    /// PowerPoint asks to repair a `star5` whose guide list lacks `hf`/`vf` (found black-box).
    #[test]
    fn lock_attributes_are_filtered_by_element_kind() {
        let shape = Shape {
            lock_flags: deckcraft_model::LockFlags {
                no_grp: true,
                no_ungrp: true,
                no_select: true,
                no_rot: true,
                no_change_aspect: true,
                no_move: true,
                no_resize: true,
                no_edit_points: true,
                no_adjust_handles: true,
                no_change_arrowheads: true,
                no_change_shape_type: true,
                no_text_edit: true,
                no_crop: true,
                no_drilldown: true,
            },
            ..Default::default()
        };
        for (tag, allowed) in [
            (
                "a:spLocks",
                "noGrp noSelect noRot noChangeAspect noMove noResize noEditPoints noAdjustHandles noChangeArrowheads noChangeShapeType noTextEdit",
            ),
            (
                "a:picLocks",
                "noGrp noSelect noRot noChangeAspect noMove noResize noEditPoints noAdjustHandles noChangeArrowheads noChangeShapeType noCrop",
            ),
            ("a:cxnSpLocks", "noGrp noSelect noRot noChangeAspect noMove noResize noEditPoints noAdjustHandles noChangeArrowheads noChangeShapeType"),
            ("a:grpSpLocks", "noGrp noUngrp noSelect noRot noChangeAspect noMove noResize"),
            ("a:graphicFrameLocks", "noGrp noDrilldown noSelect noChangeAspect noMove noResize"),
        ] {
            let mut w = W::frag();
            locks(&mut w, tag, &shape);
            for attr in allowed.split_whitespace() {
                assert!(w.s.contains(&format!("{attr}=\"1\"")), "{tag}: {}", w.s);
            }
            assert_eq!(w.s.matches("=\"1\"").count(), allowed.split_whitespace().count(), "{tag}: {}", w.s);
        }
    }

    #[test]
    fn preset_guides_are_complete() {
        let mut w = W::frag();
        geometry(&mut w, &Geom::Preset { name: "star5".into(), adj: vec![20000.0] }, (100.0, 100.0));
        assert_eq!(
            w.s,
            r#"<a:prstGeom prst="star5"><a:avLst><a:gd name="adj" fmla="val 20000"/><a:gd name="hf" fmla="val 105146"/><a:gd name="vf" fmla="val 110557"/></a:avLst></a:prstGeom>"#
        );
        let mut w = W::frag();
        geometry(&mut w, &Geom::Preset { name: "rightArrow".into(), adj: vec![10000.0] }, (100.0, 100.0));
        assert!(w.s.contains(r#"name="adj1" fmla="val 10000""#) && w.s.contains(r#"name="adj2" fmla="val 50000""#), "{}", w.s);
        let mut w = W::frag();
        geometry(&mut w, &Geom::Preset { name: "textBox".into(), adj: vec![] }, (100.0, 100.0));
        assert_eq!(w.s, r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#);
    }
}
