use super::layout::layout_raw;
use super::nodes::Item;
use super::{
    Align, AutoFit, ColorRef, ColorTransform, Diagram, DiagramNode, Effects, Fill, Geom, Gradient, GradientShape, GradientStop, Line, MAX_LEVEL,
    Paragraph, SchemeSlot, Shadow, Shape, ShapeKind, ShapeStyle, TextBody, Xfrm,
};

fn slot(i: usize) -> SchemeSlot {
    [SchemeSlot::Accent1, SchemeSlot::Accent2, SchemeSlot::Accent3, SchemeSlot::Accent4, SchemeSlot::Accent5, SchemeSlot::Accent6][i % 6]
}

/// The accent shape `i` is drawn in under Change Colors: `colorful` cycles the accents, `accentN`
/// keeps one.
pub(super) fn accent(d: &Diagram, i: usize) -> SchemeSlot {
    let digit = |s: &str, k: usize| s.chars().nth(k).and_then(|c| c.to_digit(10)).map(|n| n as usize);
    if let Some(r) = d.colors.strip_prefix("range")
        && let Some(a @ 1..=6) = digit(r, 0)
    {
        // Colorful Range: alternate between two neighbouring accents.
        return slot(a - 1 + i % 2);
    }
    match d.colors.strip_prefix("accent").and_then(|r| digit(r, 0)) {
        Some(n @ 1..=6) => slot(n - 1),
        _ => slot(i),
    }
}

/// Gradient Range: each shape a step darker than the one before (the steps cycle).
pub(super) fn shade(d: &Diagram, i: usize) -> Option<ColorTransform> {
    d.colors.ends_with("Grad").then(|| ColorTransform::LumMod(100_000 - (i % 4) as i32 * 15_000))
}

/// The 3-D XML (`scene3d` + `sp3d`) for a 3-D SmartArt Style: a top bevel (`w`, `h` in points)
/// lit by the three-point rig.
fn three_d(bevel: &str, w: f64, h: f64, camera: &str) -> String {
    format!(
        "<a:scene3d><a:camera prst=\"{camera}\"/><a:lightRig rig=\"threePt\" dir=\"t\"/></a:scene3d><a:sp3d prstMaterial=\"matte\"><a:bevelT w=\"{}\" h=\"{}\" prst=\"{bevel}\"/></a:sp3d>",
        (w * 12700.0).round() as i64,
        (h * 12700.0).round() as i64
    )
}

/// Brick Scene's camera: the diagram's shapes seen from above and to the side.
pub const BRICK_CAMERA: &str = "isometricOffAxis2Top";

/// Whether `style` is one of the 3-D SmartArt Styles.
pub fn is_3d(style: &str) -> bool {
    matches!(style, "polished" | "inset" | "cartoon" | "powder" | "brick")
}

/// Fill, outline, text colour and effects for the SmartArt style. `light` shapes (the bullet
/// boxes of the bullet lists) are a pale tint of the accent with dark text.
pub(super) fn paint(d: &Diagram, sh: &mut Shape, i: usize, light: bool) {
    paint_as(d, sh, i, light, node_label(&d.kind));
}

/// The style label the layout gives its node boxes (`dgm:styleLbl`): `node1` in the organization
/// charts, `node0` elsewhere.
fn node_label(kind: &str) -> &'static str {
    if matches!(kind, "orgChart" | "halfCircleOrgChart" | "nameTitleOrgChart") { "node1" } else { "node0" }
}

/// [`paint`] for a shape the layout names with the style label `label` (`asst0` for assistants).
/// With a stored 3-D quick style, a node box (not `light`) takes the label's shape style and 3-D.
pub(super) fn paint_as(d: &Diagram, sh: &mut Shape, i: usize, light: bool, label: &str) {
    let a = accent(d, i);
    let base = match shade(d, i) {
        Some(t) => ColorRef::scheme(a).with(t),
        None => ColorRef::scheme(a),
    };
    // A diagram that names no colour definition takes the default one, accent1_2 (one accent).
    let ph = if d.colors.is_empty() { ColorRef::scheme(SchemeSlot::Accent1) } else { base.clone() };
    if !light && let Some(l) = stored_3d_label(d, label, &ph) {
        sh.style = Some(l.style);
        sh.fill = None;
        sh.line = if l.line_idx == 0 { Some(Line { fill: Some(Fill::None), ..Default::default() }) } else { None };
        sh.effects = Some(Effects { bevel: Some(l.bevel), raw3d: Some(l.raw3d), ..Default::default() });
        if let Some(body) = &mut sh.text {
            for p in &mut body.paragraphs {
                for r in &mut p.runs {
                    r.props.fill = Some(Fill::solid(l.text.clone()));
                }
            }
        }
        return;
    }
    let tint = |pct: i32| ColorRef::scheme(a).with(ColorTransform::LumMod(100_000 - pct * 1000)).with(ColorTransform::LumOff(pct * 1000));
    let dark_text = light || matches!(d.style.as_str(), "outline" | "powder");
    sh.style = Some(ShapeStyle::accent(a));
    match d.style.as_str() {
        _ if light => {
            sh.fill = Some(Fill::solid(tint(80)));
            sh.line = Some(Line::solid(tint(60), 1.0));
        }
        "outline" => {
            sh.fill = Some(Fill::solid(ColorRef::scheme(SchemeSlot::Lt1)));
            sh.line = Some(Line::solid(base.clone(), 2.25));
        }
        "subtle" => {
            sh.fill = Some(Fill::solid(base.clone()));
            sh.line = Some(Line::solid(ColorRef::scheme(SchemeSlot::Lt1), 1.5));
            sh.effects = Some(Effects { outer_shadow: Some(shadow(4.0, 3.0)), ..Default::default() });
        }
        "polished" | "inset" | "cartoon" | "powder" | "brick" => {
            let (bevel, bw, line, fill) = match d.style.as_str() {
                "polished" => ("circle", 12.0, Some(Line::solid(ColorRef::scheme(SchemeSlot::Lt1), 0.75)), base.clone()),
                "inset" => ("relaxedInset", 10.0, None, base.clone()),
                "cartoon" => ("softRound", 8.0, Some(Line::solid(ColorRef::scheme(SchemeSlot::Tx1), 2.0)), base.clone()),
                "powder" => ("convex", 14.0, None, tint(40)),
                _ => ("slope", 6.0, Some(Line::solid(ColorRef::scheme(SchemeSlot::Lt1), 1.0)), base.clone()),
            };
            sh.fill = Some(Fill::solid(fill));
            sh.line = Some(line.unwrap_or_else(|| Line { fill: Some(Fill::None), ..Default::default() }));
            sh.effects = Some(Effects {
                outer_shadow: (d.style != "inset").then(|| shadow(6.0, 4.0)),
                bevel: Some(bevel.into()),
                raw3d: Some(three_d(bevel, bw, bw * 0.6, if d.style == "brick" { BRICK_CAMERA } else { "orthographicFront" })),
                ..Default::default()
            });
        }
        "intense" => {
            sh.fill = Some(Fill::Gradient(Gradient {
                stops: vec![
                    GradientStop { pos: 0.0, color: tint(30) },
                    GradientStop { pos: 1.0, color: base.clone().with(ColorTransform::LumMod(75_000)) },
                ],
                shape: GradientShape::Linear { angle: 90.0, scaled: false },
                rotate_with_shape: true,
                tile: [0.0; 4],
                flip: None,
            }));
            sh.line = Some(Line::solid(ColorRef::scheme(SchemeSlot::Lt1), 1.0));
            sh.effects = Some(Effects { outer_shadow: Some(shadow(8.0, 5.0)), ..Default::default() });
        }
        _ => {
            sh.fill = Some(Fill::solid(base.clone()));
            sh.line = Some(Line::solid(ColorRef::scheme(SchemeSlot::Lt1), 1.5));
        }
    }
    if let Some(body) = &mut sh.text {
        let c = if dark_text { ColorRef::scheme(SchemeSlot::Tx1) } else { ColorRef::scheme(SchemeSlot::Lt1) };
        for p in &mut body.paragraphs {
            for r in &mut p.runs {
                r.props.fill = Some(Fill::solid(c.clone()));
            }
        }
    }
}

/// A node's look from a stored 3-D quick style label.
struct Stored3d {
    style: ShapeStyle,
    line_idx: u32,
    bevel: String,
    raw3d: String,
    text: ColorRef,
}

/// The style label `label` (or `node0` when the part has no such label) of the stored quick style
/// (`dgm:styleDef`, ECMA-376 §21.4.4), when it is a 3-D one: its `dgm:sp3d` has a top bevel. The
/// label's `dgm:style` references the theme's line, fill, effect and font styles (§20.1.4.2) with
/// `ph` as the placeholder colour; its `dgm:scene3d` / `dgm:sp3d` become DrawingML 3-D.
fn stored_3d_label(d: &Diagram, label: &str, ph: &ColorRef) -> Option<Stored3d> {
    let xml = d.style_xml.as_deref()?;
    let read = |l: &deckcraft_pptx::XmlEl| -> Option<Stored3d> {
        let sp3d = l.child("sp3d")?;
        let bevel = sp3d.child("bevelT")?.attr("prst").unwrap_or("circle").to_string();
        let mut raw3d = String::new();
        for el in [l.child("scene3d"), Some(sp3d)].into_iter().flatten() {
            let mut el = el.clone();
            el.name = format!("a:{}", el.local());
            raw3d.push_str(&el.to_xml());
        }
        let st = l.child("style");
        let idx = |name: &str, default: u32| st.and_then(|s| s.child(name)).and_then(|r| r.u32("idx")).unwrap_or(default);
        let font = st.and_then(|s| s.child("fontRef"));
        let text = font.and_then(|f| f.elements().find_map(deckcraft_pptx::xml_color)).unwrap_or_else(|| ColorRef::scheme(SchemeSlot::Lt1));
        let font_idx = font.and_then(|f| f.attr("idx")).unwrap_or("minor").to_string();
        let line_idx = idx("lnRef", 0);
        Some(Stored3d {
            style: ShapeStyle {
                line_ref: (line_idx, ph.clone()),
                fill_ref: (idx("fillRef", 1), ph.clone()),
                effect_ref: (idx("effectRef", 0), ph.clone()),
                font_ref: (font_idx, Some(text.clone())),
            },
            line_idx,
            bevel,
            raw3d,
            text,
        })
    };
    style_label(Some(xml), label, |l| Some(read(l))).or_else(|| style_label(Some(xml), "node0", |l| Some(read(l)))).flatten()
}

/// A node painted from a stored 3-D quick style label carries only the label's 3-D as its own
/// effects; the effect style its `effectRef` names supplies the effect list (ECMA-376 §20.1.4.2.8:
/// own 3-D replaces only the style's 3-D). Bake the theme's effect list into the node, its
/// placeholder colour replaced by the node's, so the shadow draws with the bevel.
fn merge_style_effects(ctx: &deckcraft_model::resolve::Ctx, sh: &mut Shape) {
    let Some(st) = &sh.style else { return };
    let (idx, ph) = &st.effect_ref;
    let Some(own) = &sh.effects else { return };
    let only_3d = Effects { bevel: None, raw3d: None, ..own.clone() } == Effects::default();
    if *idx == 0 || !only_3d || own.raw3d.is_none() {
        return;
    }
    let Some(theme) = idx.checked_sub(1).and_then(|k| ctx.master.theme.format.effects.get(k as usize)) else { return };
    let ph_of = |c: &mut ColorRef| {
        if matches!(c.base, deckcraft_model::style::ColorBase::Scheme { slot: SchemeSlot::PhClr }) {
            let mods = std::mem::take(&mut c.mods);
            *c = ColorRef { base: ph.base.clone(), mods: ph.mods.iter().cloned().chain(mods).collect() };
        }
    };
    let mut merged = Effects { bevel: own.bevel.clone(), raw3d: own.raw3d.clone(), ..theme.clone() };
    for s in [merged.outer_shadow.as_mut(), merged.inner_shadow.as_mut(), merged.preset_shadow.as_mut().map(|p| &mut p.shadow)].into_iter().flatten()
    {
        ph_of(&mut s.color);
    }
    if let Some(g) = merged.glow.as_mut() {
        ph_of(&mut g.color);
    }
    sh.effects = Some(merged);
}

fn shadow(blur: f64, dist: f64) -> Shadow {
    Shadow {
        color: ColorRef::rgb(deckcraft_model::Rgba { r: 0, g: 0, b: 0, a: 255 }).with(ColorTransform::Alpha(40_000)),
        blur,
        dist,
        dir: 90.0,
        inner: false,
        sx: 1.0,
        sy: 1.0,
        kx: 0.0,
        ky: 0.0,
        align: String::new(),
        rotate_with_shape: false,
    }
}

/// A shape with text: the first line as the title (centred, larger), the rest as bullets. With
/// `title` false every line is a bullet (the bullet boxes of the bullet lists).
pub(super) fn text_shape(preset: &str, x: Xfrm, lines: &[&DiagramNode], title: bool) -> Shape {
    let mut body = TextBody::default();
    body.body.autofit = Some(AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 });
    let top = lines.first().map(|n| if title { n.level } else { n.level.saturating_sub(1) }).unwrap_or(0);
    for (k, n) in lines.iter().enumerate() {
        let mut para = Paragraph::new(&n.text);
        let head = title && k == 0;
        if head {
            para.props.align = Some(Align::Center);
        } else {
            para.level = n.level.saturating_sub(top).saturating_sub(1).min(MAX_LEVEL);
            para.props.align = Some(Align::Left);
            para.props.bullet = Some(deckcraft_model::text::Bullet::Char { char: "•".into() });
            para.props.margin_left = Some(12.0 * (para.level as f64 + 1.0));
            para.props.indent = Some(-10.0);
        }
        let size = if head { 20.0 } else { 14.0 };
        for r in &mut para.runs {
            r.props.size = Some(size);
        }
        para.end_props.size = Some(size);
        body.paragraphs.push(para);
    }
    if body.paragraphs.is_empty() {
        body.paragraphs.push(Paragraph::new(""));
    }
    if !title {
        body.body.anchor = Some(deckcraft_model::text::Anchor::Top);
    }
    Shape { name: "Diagram shape".into(), xfrm: Some(x), geom: Geom::preset(preset), text: Some(body), ..Default::default() }
}

/// A plain shape with no text (arrows between steps).
pub(super) fn deco(preset: &str, x: Xfrm, rot: f64) -> Shape {
    let mut x = x;
    x.rot = rot;
    Shape { name: "Diagram arrow".into(), xfrm: Some(x), geom: Geom::preset(preset), ..Default::default() }
}

pub(super) fn line_shape(a: (f64, f64), b: (f64, f64)) -> Shape {
    let mut x = Xfrm::new(a.0.min(b.0), a.1.min(b.1), (b.0 - a.0).abs(), (b.1 - a.1).abs());
    x.flip_h = (b.0 < a.0) != (b.1 < a.1);
    Shape {
        name: "Diagram connector".into(),
        xfrm: Some(x),
        geom: Geom::preset("line"),
        fill: Some(Fill::None),
        line: Some(Line::solid(ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::LumMod(60_000)), 1.25)),
        ..Default::default()
    }
}

/// The diagram's shapes laid out in `area` (ids not yet assigned).
pub fn layout(d: &Diagram, area: Xfrm) -> Vec<Shape> {
    layout_items(d, area).into_iter().map(|(s, _)| s).collect()
}

/// Lay out `d`, painted with its style and colours, each shape with the nodes it shows; text is
/// shrunk per shape so its longest word fits on a line.
pub(super) fn layout_items(d: &Diagram, area: Xfrm) -> Vec<Item> {
    layout_items_in(d, area, None)
}

/// [`layout_items`], with the words measured by the text layout in `ctx` when there is one.
fn layout_items_in(d: &Diagram, area: Xfrm, ctx: Option<&deckcraft_model::resolve::Ctx>) -> Vec<Item> {
    let mut v = layout_raw(d, area);
    let conn = connector_style(d);
    let margins = layout_font_margins(d);
    let outline = node_outline(&d.kind);
    for (sh, m) in &mut v {
        if !m.is_empty() {
            set_font_margins(sh, margins);
        }
        fit_words(sh, ctx, outline);
        restyle_connectors(sh, &conn, 0);
    }
    if equal_node_text(&d.kind) {
        // One size for every node: the size the tightest box's words fit at.
        let size = v.iter().filter(|(_, m)| !m.is_empty()).filter_map(|(sh, _)| run_size(sh)).fold(f64::INFINITY, f64::min);
        if size.is_finite() {
            for (sh, _) in v.iter_mut().filter(|(_, m)| !m.is_empty()) {
                set_run_size(sh, size);
            }
        }
    }
    // Each margin follows the size the text ended at, including the equal-size pass.
    for (sh, _) in v.iter_mut().filter(|(_, m)| !m.is_empty()) {
        set_font_margins(sh, margins);
    }
    v
}

/// The diagram's shapes laid out in `area` as [`layout`] does, with the node text of the layouts
/// that draw every node at one size fitted together: each node box's shrink-on-overflow scale is
/// computed with the text layout in `ctx`, and the smallest is stored in every node box, so all
/// are drawn at one size that fits the tightest box.
pub fn layout_fitted(d: &Diagram, area: Xfrm, ctx: &deckcraft_model::resolve::Ctx) -> Vec<Shape> {
    let mut v = layout_items_in(d, area, Some(ctx));
    if d.style_xml.is_some() {
        for (sh, _) in v.iter_mut() {
            merge_style_effects(ctx, sh);
        }
    }
    if equal_node_text(&d.kind) {
        let mut fit: Option<(f64, f64)> = None;
        for (sh, _) in v.iter().filter(|(_, m)| !m.is_empty()) {
            let Some((scale, reduction)) = shrink_fit(ctx, sh) else { continue };
            if fit.is_none_or(|(s, _)| scale < s) {
                fit = Some((scale, reduction));
            }
        }
        if let Some((scale, reduction)) = fit.filter(|(s, r)| *s < 1.0 || *r > 0.0) {
            for (sh, _) in v.iter_mut().filter(|(_, m)| !m.is_empty()) {
                if let Some(body) = &mut sh.text {
                    body.body.autofit = Some(AutoFit::Shrink { font_scale: Some(scale), line_reduction: reduction });
                }
            }
        }
    }
    v.into_iter().map(|(s, _)| s).collect()
}

/// Layouts whose definition constrains the primary font size of all their nodes equal
/// (`<dgm:constr type="primFontSz" for="des" ptType="node" op="equ"/>`, ECMA-376 Part 1, 21.4.2.8):
/// the organization charts and hierarchies.
fn equal_node_text(kind: &str) -> bool {
    matches!(kind, "orgChart" | "halfCircleOrgChart" | "nameTitleOrgChart" | "hierarchy" | "horizontalHierarchy")
}

/// Width (pt) of the outline drawn around each node box of the organization charts: their node
/// style references the theme's 2nd line style (`lnRef idx="2"`, 2 pt). A DrawingML outline is
/// centred on the geometry edge (ECMA-376 Part 1, 20.1.2.2.24), so it covers half its width inside
/// the box on each side, and words are fitted to the visible fill inside it.
fn node_outline(kind: &str) -> f64 {
    if matches!(kind, "orgChart" | "halfCircleOrgChart" | "nameTitleOrgChart") { 2.0 } else { 0.0 }
}

/// Node text margins as a fraction of the node's font size, for the layouts whose definition sets
/// them that way (`<dgm:constr type="lMarg" refType="primFontSz" fact=".."/>` and the same for
/// `rMarg`, `tMarg`, `bMarg`, ECMA-376 Part 1, 21.4.2.8). orgChart1 gives its nodes 0.05 of the
/// font size (PowerPoint saves a 22 pt node with 1.1 pt insets); the other layouts keep the body's
/// default insets.
fn font_margin(kind: &str) -> Option<f64> {
    (kind == "orgChart").then_some(0.05)
}

/// Font-relative left, right, top and bottom insets from the file's layout definition.
/// Missing constraints preserve the body's defaults; only app-created layouts use the kind fallback.
fn layout_font_margins(d: &Diagram) -> [Option<f64>; 4] {
    let Some(xml) = &d.layout_xml else { return [font_margin(&d.kind); 4] };
    let Ok(doc) = deckcraft_pptx::parse_xml(xml.as_bytes()) else { return [None; 4] };
    if !doc.root.is("layoutDef") {
        return [None; 4];
    }
    let mut constraints = Vec::new();
    doc.root.find_all("constr", &mut constraints);
    let mut margins = [None; 4];
    let mut seen = [false; 4];
    for c in constraints {
        if c.attr("refType") != Some("primFontSz") {
            continue;
        }
        for ((side, margin), seen) in ["lMarg", "rMarg", "tMarg", "bMarg"].into_iter().zip(&mut margins).zip(&mut seen) {
            if c.attr("type") == Some(side) && !*seen {
                // The first matching constraint wins even when its factor is invalid.
                *seen = true;
                *margin = if c.has_attr("fact") { c.f64("fact") } else { Some(1.0) };
            }
        }
    }
    margins
}

/// Set each specified inset to its factor times the shape's first run size.
fn set_font_margins(sh: &mut Shape, factors: [Option<f64>; 4]) {
    let Some(size) = run_size(sh).filter(|s| s.is_finite() && *s > 0.0) else { return };
    let Some(body) = &mut sh.text else { return };
    for (inset, factor) in [&mut body.body.inset_l, &mut body.body.inset_r, &mut body.body.inset_t, &mut body.body.inset_b].into_iter().zip(factors) {
        if let Some(value) = factor.map(|f| f * size).filter(|v| v.is_finite()) {
            *inset = Some(value);
        }
    }
}

/// The size of the shape's first sized run.
fn run_size(sh: &Shape) -> Option<f64> {
    sh.text.as_ref()?.paragraphs.iter().flat_map(|p| p.runs.iter()).find_map(|r| r.props.size)
}

fn set_run_size(sh: &mut Shape, size: f64) {
    let Some(body) = &mut sh.text else { return };
    for p in &mut body.paragraphs {
        for r in &mut p.runs {
            r.props.size = Some(size);
        }
        p.end_props.size = Some(size);
    }
}

/// The shrink-on-overflow (font scale, line spacing reduction) the text layout gives the shape's text.
fn shrink_fit(ctx: &deckcraft_model::resolve::Ctx, sh: &Shape) -> Option<(f64, f64)> {
    let x = sh.xfrm?;
    let mut body = sh.text.clone()?;
    body.body.autofit = Some(AutoFit::Shrink { font_scale: Some(1.0), line_reduction: 0.0 });
    let tr = deckcraft_render::shape_geometry(sh, x.w, x.h).text_rect;
    let opts = deckcraft_text::Opts { rect: tr, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink: false };
    let l = deckcraft_text::layout(ctx, sh, &body, &opts);
    (l.font_scale.is_finite() && l.line_reduction.is_finite()).then_some((l.font_scale, l.line_reduction))
}

/// Style label of the parent-to-child connectors. PowerPoint labels them `parChTrans1D2`..`4` by
/// depth; every built-in quick style and colour definition gives the three the same line.
const CONNECTOR_LABEL: &str = "parChTrans1D2";

/// Group depth the connector post-pass descends to.
const MAX_GROUP_DEPTH: usize = 16;

/// The `dgm:styleLbl` named `label` in a raw quick style or colour definition part.
fn style_label<T>(xml: Option<&str>, label: &str, f: impl Fn(&deckcraft_pptx::XmlEl) -> Option<T>) -> Option<T> {
    let doc = deckcraft_pptx::parse_xml(xml?.as_bytes()).ok()?;
    let lbl = doc.root.children_named("styleLbl").find(|e| e.attr("name") == Some(label))?;
    f(lbl)
}

/// The connectors' shape style: the line index from the quick style's `a:lnRef@idx` (theme line
/// styles, ECMA-376 §21.4.7) and the colour from the colour definition's `dgm:linClrLst`
/// (§21.4.4). Without the parts, the simple1 / accent1_2 defaults: line 2 in accent 1 shaded 60%.
fn connector_style(d: &Diagram) -> ShapeStyle {
    let idx = style_label(d.style_xml.as_deref(), CONNECTOR_LABEL, |l| l.path(&["style", "lnRef"]).and_then(|r| r.u32("idx"))).unwrap_or(2);
    let color = style_label(d.colors_xml.as_deref(), CONNECTOR_LABEL, |l| {
        l.child("linClrLst").and_then(|c| c.elements().find_map(deckcraft_pptx::xml_color))
    })
    .unwrap_or_else(|| ColorRef::scheme(SchemeSlot::Accent1).with(ColorTransform::Shade(60_000)));
    ShapeStyle { line_ref: (idx, color.clone()), fill_ref: (0, color.clone()), effect_ref: (0, color), font_ref: ("minor".into(), None) }
}

/// Give every laid-out connector (in groups too) the diagram's connector style, with no line of
/// its own so the theme line's width and dash apply.
fn restyle_connectors(sh: &mut Shape, style: &ShapeStyle, depth: usize) {
    if sh.name == "Diagram connector" {
        sh.style = Some(style.clone());
        sh.line = None;
        sh.fill = Some(Fill::None);
    }
    if depth < MAX_GROUP_DEPTH
        && let ShapeKind::Group { children, .. } = &mut sh.kind
    {
        for c in children {
            restyle_connectors(c, style, depth + 1);
        }
    }
}

/// Rough advance of a character as a fraction of the font size (a sans text face), for when the
/// shape's font cannot be measured.
const CHAR_W: f64 = 0.6;

/// Smallest font scale shrinking to fit goes to.
pub(super) const MIN_SCALE: f64 = 0.25;

/// Shrink the shape's text (all paragraphs together, as PowerPoint's per-shape font size does) so
/// no word is wider than its line and would break mid-word. Overflow in height is left to the
/// body's shrink-on-overflow autofit. With `ctx` each word is measured in the run's resolved font
/// (theme fonts included) by the text layout; without it, or when that fails, the width is estimated.
/// `outline` is the width of the box's centred outline, half of which covers each side of the fill.
fn fit_words(sh: &mut Shape, ctx: Option<&deckcraft_model::resolve::Ctx>, outline: f64) {
    let Some(w) = sh.xfrm.map(|x| x.w) else { return };
    // Round shapes keep their text in the inscribed rectangle (about 71% of the width).
    let text_w = match sh.geom.preset_name() {
        Some("ellipse" | "gear6" | "gear9") => w * 0.71,
        _ => w,
    };
    let measured = ctx.map(|c| measured_words(c, sh));
    let Some(body) = &mut sh.text else { return };
    let avail = text_w - outline - body.body.inset_l.unwrap_or(7.2) - body.body.inset_r.unwrap_or(7.2);
    let mut scale: f64 = 1.0;
    for (pi, p) in body.paragraphs.iter().enumerate() {
        let line = avail - p.props.margin_left.unwrap_or(0.0).max(0.0);
        for (ri, r) in p.runs.iter().enumerate() {
            let size = r.props.size.unwrap_or(18.0);
            let estimate = || r.text.split_whitespace().map(|t| t.chars().count()).max().unwrap_or(0) as f64 * size * CHAR_W;
            let need = measured.as_ref().and_then(|m| m.get(pi)).and_then(|p| p.get(ri)).copied().flatten().unwrap_or_else(estimate);
            if need > 0.0 && need.is_finite() {
                scale = scale.min(line.max(0.0) / need);
            }
        }
    }
    let scale = scale.max(MIN_SCALE);
    if scale >= 0.999 {
        return;
    }
    let shrink = |v: &mut Option<f64>| {
        if let Some(x) = v {
            *x = (*x * scale * 2.0).floor() / 2.0;
        }
    };
    for p in &mut body.paragraphs {
        for r in &mut p.runs {
            shrink(&mut r.props.size);
        }
        shrink(&mut p.end_props.size);
        shrink(&mut p.props.margin_left);
        if let Some(i) = &mut p.props.indent {
            *i *= scale;
        }
    }
}

/// Most words measured per run; longer runs fall back to the estimate.
const MAX_MEASURED_WORDS: usize = 64;

/// Width of the widest word of every run of the shape's text (by paragraph, then run), measured
/// unwrapped by the text layout in the run's own properties; `None` where it cannot be measured.
fn measured_words(ctx: &deckcraft_model::resolve::Ctx, sh: &Shape) -> Vec<Vec<Option<f64>>> {
    let Some(body) = &sh.text else { return vec![] };
    let mut probe = sh.clone();
    if let Some(t) = &mut probe.text {
        t.body.wrap = Some(false);
        t.body.autofit = None;
    }
    let rect = deckcraft_geom::Rect::new(0.0, 0.0, 100_000.0, 1_000.0);
    let opts = deckcraft_text::Opts { rect, fields: &deckcraft_text::NoFields, prompt_color: None, no_shrink: true };
    let width = |p: &Paragraph, r: &deckcraft_model::text::Run, word: &str| -> Option<f64> {
        let mut para = Paragraph::new(word);
        para.props = p.props.clone();
        para.props.margin_left = Some(0.0);
        para.props.indent = Some(0.0);
        para.props.bullet = None;
        for run in &mut para.runs {
            run.props = r.props.clone();
        }
        para.end_props = r.props.clone();
        let mut b = probe.text.clone()?;
        b.paragraphs = vec![para];
        let l = deckcraft_text::layout(ctx, &probe, &b, &opts);
        let w = l.lines.iter().map(|li| li.extent.1 - li.extent.0).fold(0.0, f64::max);
        (w.is_finite() && w > 0.0).then_some(w)
    };
    body.paragraphs
        .iter()
        .map(|p| {
            p.runs
                .iter()
                .map(|r| {
                    let words: Vec<&str> = r.text.split_whitespace().take(MAX_MEASURED_WORDS + 1).collect();
                    if words.is_empty() || words.len() > MAX_MEASURED_WORDS {
                        return None;
                    }
                    words.iter().map(|w| width(p, r, w)).try_fold(0.0_f64, |m, w| w.map(|w| m.max(w)))
                })
                .collect()
        })
        .collect()
}

/// A picture placeholder for node `node`: its picture when it has one, else a pale box.
pub(super) fn picture_shape(d: &Diagram, preset: &str, x: Xfrm, i: usize, node: usize) -> Shape {
    let mut sh = Shape { name: "Diagram picture".into(), xfrm: Some(x), geom: Geom::preset(preset), ..Default::default() };
    paint(d, &mut sh, i, true);
    if let Some(m) = d.nodes.get(node).and_then(|n| n.picture) {
        sh.fill = Some(Fill::Picture(deckcraft_model::style::PictureFill { media: m, ..Default::default() }));
        sh.line = Some(Line::solid(ColorRef::scheme(SchemeSlot::Lt1), 1.5));
    }
    sh
}

#[cfg(test)]
mod margin_tests {
    use super::*;

    #[test]
    fn layout_margins_use_first_constraint_and_default_factor() {
        let d = Diagram {
            layout_xml: Some(r#"<x:layoutDef xmlns:x="urn:test"><x:constr fact="0.3" refType="primFontSz" type="lMarg"/><x:constr type="lMarg" refType="primFontSz" fact="0.8"/><x:constr type="rMarg" refType="primFontSz"/><x:constr type="tMarg" refType="primFontSz" fact="bad"/><x:constr type="tMarg" refType="primFontSz" fact="0.2"/><x:constr type="bMarg" refType="primFontSz" fact="NaN"/></x:layoutDef>"#.into()),
            ..Default::default()
        };
        assert_eq!(layout_font_margins(&d), [Some(0.3), Some(1.0), None, None]);
    }

    #[test]
    fn unreadable_layout_keeps_default_insets() {
        let d = Diagram { kind: "orgChart".into(), layout_xml: Some("<layoutDef><constr".into()), ..Default::default() };
        assert_eq!(layout_font_margins(&d), [None; 4]);
    }
}
