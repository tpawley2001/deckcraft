//! DrawingML writing: colours, fills, lines, effects, transforms and text.

use deckcraft_geom::{Xfrm, pt_to_emu};
use deckcraft_model::style::{
    ColorBase, ColorRef, Compound, Dash, Effects, Fill, GradientFlip, GradientShape, Line, LineAlign, LineCap, LineJoin, PictureFill, PictureMode,
};
use deckcraft_model::text::{
    Action, AutoFit, BodyProps, Bullet, Caps, FontAttrs, Hyperlink, ListStyle, ParaProps, Paragraph, RunKind, RunProps, Spacing, Strike, TextBody,
    UnderlineLine,
};

use super::{Exp, Out};
use crate::xml::{A, W};

pub fn emu(pt: f64) -> i64 {
    pt_to_emu(pt).clamp(-27_273_042_316_900, 27_273_042_316_900)
}

/// Positive coordinate extent (ST_PositiveCoordinate).
pub fn emu_pos(pt: f64) -> i64 {
    emu(pt).max(0)
}

/// Fraction → 1/100 000.
pub fn pct(v: f64) -> i64 {
    if v.is_finite() { (v * 100_000.0).round().clamp(-2.0e9, 2.0e9) as i64 } else { 0 }
}

/// Degrees → 1/60 000 degree, normalised to 0..360.
pub fn ang(deg: f64) -> i64 {
    if !deg.is_finite() {
        return 0;
    }
    let d = deg.rem_euclid(360.0);
    ((d * 60_000.0).round() as i64).clamp(0, 21_599_999)
}

pub fn color(w: &mut W, c: &ColorRef) {
    let (tag, a) = match &c.base {
        ColorBase::Rgb { rgb } => ("a:srgbClr", A::new().a("val", rgb.hex())),
        ColorBase::ScRgb { r, g, b } => ("a:scrgbClr", A::new().a("r", r).a("g", g).a("b", b)),
        ColorBase::Hsl { hue, sat, lum } => ("a:hslClr", A::new().a("hue", (*hue).clamp(0, 21_599_999)).a("sat", sat).a("lum", lum)),
        ColorBase::Scheme { slot } => ("a:schemeClr", A::new().a("val", slot.xml_name())),
        // The reader keeps any name a file has; only names the schema allows are written.
        ColorBase::Preset { name } => ("a:prstClr", A::new().a("val", if deckcraft_color::is_preset_name(name) { name } else { "black" })),
        ColorBase::System { name, last } => {
            ("a:sysClr", A::new().a("val", if deckcraft_color::is_system_name(name) { name } else { "windowText" }).a("lastClr", last.hex()))
        }
    };
    let rgb_alpha = match &c.base {
        ColorBase::Rgb { rgb } if rgb.a < 255 && !c.mods.iter().any(|m| matches!(m, deckcraft_color::ColorTransform::Alpha(_))) => {
            Some((rgb.a as i64 * 100_000 / 255) as i32)
        }
        _ => None,
    };
    if c.mods.is_empty() && rgb_alpha.is_none() {
        w.empty(tag, a);
        return;
    }
    w.open(tag, a);
    for m in &c.mods {
        let name = format!("a:{}", m.xml_name());
        match m.value() {
            Some(v) => w.val(&name, v),
            None => w.empty0(&name),
        }
    }
    if let Some(al) = rgb_alpha {
        w.val("a:alpha", al);
    }
    w.close(tag);
}

pub fn solid(w: &mut W, c: &ColorRef) {
    w.open0("a:solidFill");
    color(w, c);
    w.close("a:solidFill");
}

/// Write a fill. `Fill::Background` (only meaningful on `p:sp`) writes nothing.
pub fn fill(w: &mut W, x: &mut Exp, o: &mut Out, f: &Fill) {
    match f {
        Fill::None => w.empty0("a:noFill"),
        Fill::Solid { color: c } => solid(w, c),
        Fill::Gradient(g) => gradient(w, g),
        Fill::Picture(pf) => blip_fill(w, x, o, "a:blipFill", pf),
        Fill::Pattern(p) => {
            w.open("a:pattFill", A::new().a("prst", if p.preset.is_empty() { "pct5" } else { &p.preset }));
            w.open0("a:fgClr");
            color(w, &p.fg);
            w.close("a:fgClr");
            w.open0("a:bgClr");
            color(w, &p.bg);
            w.close("a:bgClr");
            w.close("a:pattFill");
        }
        Fill::Group => w.empty0("a:grpFill"),
        Fill::Background => {}
    }
}

/// `a:blipFill` / `p:blipFill`.
pub fn blip_fill(w: &mut W, x: &mut Exp, o: &mut Out, tag: &str, pf: &PictureFill) {
    // An image that lives outside the package is a linked picture: `a:blip` names it through
    // `r:link`; `r:embed` may only reference a part inside the package.
    let linked = x.media(pf.media).is_some_and(|m| m.data.is_empty() && m.link.is_some());
    // An SVG rides in Office's SVG extension. Without a raster fallback the blip itself names no
    // image, as PowerPoint writes it; a picture whose own image is an SVG is written the same way.
    let svg_id = pf.svg.or_else(|| x.media(pf.media).filter(|m| m.content_type == "image/svg+xml").map(|_| pf.media));
    let svg_rel = svg_id.and_then(|m| x.media_rel(o, m, "image"));
    let svg_linked = svg_id.and_then(|m| x.media(m)).is_some_and(|m| m.data.is_empty() && m.link.is_some());
    let svg_only = svg_rel.is_some() && svg_id == Some(pf.media);
    let rid = if svg_only { None } else { Some(x.media_rel(o, pf.media, "image").unwrap_or_else(|| x.placeholder_rel(o))) };
    let mut fa = A::new();
    if let Some(dpi) = pf.dpi {
        fa = fa.a("dpi", dpi.to_string());
    }
    w.open(tag, fa.a("rotWithShape", if pf.upright { "0" } else { "1" }));
    let adj = &pf.adjust;
    let change = adj.color_change_effect();
    let has_kids = pf.alpha.is_some()
        || adj.brightness != 0.0
        || adj.contrast != 0.0
        || adj.grayscale
        || adj.duotone.is_some()
        || change.is_some()
        || adj.bilevel.is_some()
        || adj.alpha_inv
        || pf.artistic.is_some()
        || pf.img_layer.is_some()
        || layer_saturation(x, pf).is_some()
        || pf.use_local_dpi.is_some()
        || svg_rel.is_some();
    let mut a = match &rid {
        None => A::new(),
        Some(rid) if linked => A::new().a("r:link", rid),
        Some(rid) => {
            let a = A::new().a("r:embed", rid);
            // "Insert and Link": the embedded copy's external source rides alongside it.
            let link = pf.link.filter(|&l| x.media(l).is_some_and(|m| m.data.is_empty() && m.link.is_some()));
            match link.and_then(|l| x.media_rel(o, l, "image")) {
                Some(lr) => a.a("r:link", lr),
                None => a,
            }
        }
    };
    if let Some(c) = pf.compression.as_deref().filter(|c| matches!(*c, "email" | "screen" | "print" | "hqprint" | "none")) {
        a = a.a("cstate", c);
    }
    if has_kids {
        w.open("a:blip", a);
        if let Some(cc) = &change {
            match cc.use_alpha {
                Some(u) => w.open("a:clrChange", A::new().a("useA", if u { "1" } else { "0" })),
                None => w.open0("a:clrChange"),
            }
            w.open0("a:clrFrom");
            color(w, &cc.from);
            w.close("a:clrFrom");
            w.open0("a:clrTo");
            color(w, &cc.to);
            w.close("a:clrTo");
            w.close("a:clrChange");
        }
        if let Some(al) = pf.alpha {
            w.empty("a:alphaModFix", A::new().a("amt", pct(al.clamp(0.0, 1.0))));
        }
        if adj.alpha_inv {
            w.empty0("a:alphaInv");
        }
        if let Some(t) = adj.bilevel {
            w.empty("a:biLevel", A::new().a("thresh", pct(t.clamp(0.0, 1.0))));
        }
        if let Some((d, l)) = &adj.duotone {
            w.open0("a:duotone");
            color(w, d);
            color(w, l);
            w.close("a:duotone");
        }
        if adj.grayscale {
            w.empty0("a:grayscl");
        }
        if adj.brightness != 0.0 || adj.contrast != 0.0 {
            w.empty("a:lum", A::new().a("bright", pct(adj.brightness.clamp(-1.0, 1.0))).a("contrast", pct(adj.contrast.clamp(-1.0, 1.0))));
        }
        blip_ext_list(w, x, o, pf, svg_rel.as_deref(), svg_linked);
        w.close("a:blip");
    } else {
        w.empty("a:blip", a);
    }
    let c = pf.crop;
    if c.iter().any(|v| *v != 0.0) {
        w.empty("a:srcRect", A::new().a("l", pct(c[0])).a("t", pct(c[1])).a("r", pct(c[2])).a("b", pct(c[3])));
    }
    match &pf.mode {
        PictureMode::Stretch { fill_rect: r } => {
            w.open0("a:stretch");
            if r.iter().any(|v| *v != 0.0) {
                w.empty("a:fillRect", A::new().a("l", pct(r[0])).a("t", pct(r[1])).a("r", pct(r[2])).a("b", pct(r[3])));
            } else {
                w.empty0("a:fillRect");
            }
            w.close("a:stretch");
        }
        PictureMode::Tile { tx, ty, sx, sy, flip, align } => {
            let flip = match flip.as_str() {
                "x" | "y" | "xy" => flip.as_str(),
                _ => "none",
            };
            let algn = match align.as_str() {
                "tl" | "t" | "tr" | "l" | "ctr" | "r" | "bl" | "b" | "br" => align.as_str(),
                _ => "tl",
            };
            w.empty("a:tile", A::new().a("tx", emu(*tx)).a("ty", emu(*ty)).a("sx", pct(*sx)).a("sy", pct(*sy)).a("flip", flip).a("algn", algn));
        }
    }
    w.close(tag);
}

/// The picture's saturation when it has to be written: `a:blip` has no child for it, so
/// PowerPoint keeps it as `a14:saturation` in an `a14:imgLayer` ([MS-ODRAWXML] 2.3.17). 100 %
/// is the default. A layer without an imported or artistic original points at the picture's own
/// image part, so a linked or SVG-only picture has none to write it in.
fn layer_saturation(x: &Exp, pf: &PictureFill) -> Option<f64> {
    let sat = pf.adjust.saturation.filter(|s| s.is_finite() && (s - 1.0).abs() > 1e-6)?.clamp(0.0, 4.0);
    let has_original =
        pf.img_layer.is_some() || pf.artistic.as_ref().is_some_and(|a| a.effect.starts_with("artistic") && valid_effect_name(&a.effect));
    let own_part = x.media(pf.media).is_some_and(|m| !m.data.is_empty() && m.content_type != "image/svg+xml");
    (has_original || own_part).then_some(sat)
}

/// The blip's `a:extLst`: artistic-effect layer, `a14:useLocalDpi`, then the SVG, in PowerPoint's order.
fn blip_ext_list(w: &mut W, x: &mut Exp, o: &mut Out, pf: &PictureFill, svg_rel: Option<&str>, svg_linked: bool) {
    // Imported layers retain every effect; command-created artistic effects use the
    // existing single-effect representation. Originals are opaque media.
    let original = pf
        .img_layer
        .as_ref()
        .map(|l| l.original)
        .or_else(|| pf.artistic.as_ref().filter(|a| a.effect.starts_with("artistic") && valid_effect_name(&a.effect)).map(|a| a.original))
        .or_else(|| layer_saturation(x, pf).map(|_| pf.media));
    let saturation = layer_saturation(x, pf);
    let kind = if original.and_then(|id| x.p.media(id)).is_some_and(|m| m.content_type == "image/vnd.ms-photo") {
        "http://schemas.microsoft.com/office/2007/relationships/hdphoto"
    } else {
        "image"
    };
    let orig = original.and_then(|id| x.media_rel(o, id, kind));
    let original_linked = original.and_then(|id| x.p.media(id)).is_some_and(|m| m.data.is_empty() && m.link.is_some());
    // One `a:extLst` holds every blip extension, in PowerPoint's order.
    let has_ext = orig.is_some() || pf.use_local_dpi.is_some() || svg_rel.is_some();
    if has_ext {
        w.open0("a:extLst");
    }
    if let Some(orig) = orig {
        w.open("a:ext", A::new().a("uri", "{BEBA8EAE-BF5A-486C-A8C5-ECC9F3942E4B}"));
        w.open("a14:imgProps", A::new().a("xmlns:a14", crate::opc::NS_A14));
        w.open("a14:imgLayer", A::new().a(if original_linked { "r:link" } else { "r:embed" }, &orig));
        if let Some(layer) = &pf.img_layer {
            for effect in &layer.effects {
                // Saturation is written from `adjust` below, which may have changed since reading.
                if valid_effect_name(&effect.name) && effect.name != "saturation" {
                    w.open0("a14:imgEffect");
                    w.empty_attrs(&format!("a14:{}", effect.name), &effect.attrs);
                    w.close("a14:imgEffect");
                }
            }
        } else if let Some(art) = &pf.artistic {
            w.open0("a14:imgEffect");
            w.empty0(&format!("a14:{}", art.effect));
            w.close("a14:imgEffect");
        }
        if let Some(sat) = saturation {
            w.open0("a14:imgEffect");
            w.empty("a14:saturation", A::new().a("sat", pct(sat)));
            w.close("a14:imgEffect");
        }
        w.close("a14:imgLayer");
        w.close("a14:imgProps");
        w.close("a:ext");
    }
    if let Some(v) = pf.use_local_dpi {
        w.open("a:ext", A::new().a("uri", crate::opc::LOCAL_DPI_URI));
        w.empty("a14:useLocalDpi", A::new().a("xmlns:a14", crate::opc::NS_A14).a("val", if v { "1" } else { "0" }));
        w.close("a:ext");
    }
    // The SVG extension follows `a14:useLocalDpi`, as PowerPoint writes it.
    if let Some(svg) = svg_rel {
        w.open("a:ext", A::new().a("uri", "{96DAC541-7B7A-43D3-8B79-37D633B846F1}"));
        w.empty("asvg:svgBlip", A::new().a("xmlns:asvg", crate::opc::NS_ASVG).a(if svg_linked { "r:link" } else { "r:embed" }, svg));
        w.close("a:ext");
    }
    if has_ext {
        w.close("a:extLst");
    }
}

pub fn line(w: &mut W, x: &mut Exp, o: &mut Out, tag: &str, l: &Line) {
    let a = A::new()
        .o("w", l.width.map(|v| emu(v.clamp(0.0, 1584.0))))
        .o(
            "cap",
            l.cap.map(|c| match c {
                LineCap::Round => "rnd",
                LineCap::Square => "sq",
                LineCap::Flat => "flat",
            }),
        )
        .o("algn", l.align.map(LineAlign::xml))
        .o("cmpd", l.compound.map(Compound::xml));
    w.open(tag, a);
    if let Some(f) = &l.fill {
        match f {
            Fill::None | Fill::Solid { .. } | Fill::Gradient(_) | Fill::Pattern(_) => fill(w, x, o, f),
            _ => {}
        }
    }
    dash(w, l);
    match l.join {
        Some(LineJoin::Round) => w.empty0("a:round"),
        Some(LineJoin::Bevel) => w.empty0("a:bevel"),
        Some(LineJoin::Miter) => {
            let limit = l.miter_limit.filter(|limit| *limit <= i32::MAX as u32);
            w.empty("a:miter", A::new().o("lim", limit));
        }
        None => {}
    }
    for (t, e) in [("a:headEnd", &l.head), ("a:tailEnd", &l.tail)] {
        if let Some(e) = e {
            let kind = match e.kind.as_str() {
                "triangle" | "stealth" | "diamond" | "oval" | "arrow" => e.kind.as_str(),
                _ => "none",
            };
            let sz = |s: &str| match s {
                "sm" | "lg" => s.to_string(),
                _ => "med".to_string(),
            };
            w.empty(t, A::new().a("type", kind).a("w", sz(&e.w)).a("len", sz(&e.len)));
        }
    }
    w.close(tag);
}

/// A line's `a:prstDash` or `a:custDash` (ECMA-376 Part 1 §20.1.8.48, §20.1.8.21); nothing for
/// a solid line.
pub(crate) fn dash(w: &mut W, l: &Line) {
    match &l.dash {
        Some(Dash::Preset { name }) => {
            let n = if Dash::PRESETS.contains(&name.as_str()) { name.as_str() } else { "solid" };
            w.val("a:prstDash", n);
        }
        Some(Dash::Custom { pattern }) if !pattern.is_empty() => {
            w.open0("a:custDash");
            for (d, s) in pattern.iter().take(64) {
                w.empty("a:ds", A::new().a("d", pct(*d).max(0)).a("sp", pct(*s).max(0)));
            }
            w.close("a:custDash");
        }
        _ => {}
    }
}

fn shadow(w: &mut W, tag: &str, s: &deckcraft_model::style::Shadow) {
    let mut a = A::new().a("blurRad", emu(s.blur).max(0)).a("dist", emu(s.dist).max(0)).a("dir", ang(s.dir));
    if tag == "a:outerShdw" {
        if s.sx != 1.0 {
            a = a.a("sx", pct(s.sx));
        }
        if s.sy != 1.0 {
            a = a.a("sy", pct(s.sy));
        }
        if s.kx != 0.0 {
            a = a.a("kx", (s.kx.clamp(-89.0, 89.0) * 60_000.0).round() as i64);
        }
        if s.ky != 0.0 {
            a = a.a("ky", (s.ky.clamp(-89.0, 89.0) * 60_000.0).round() as i64);
        }
        let algn = match s.align.as_str() {
            "tl" | "t" | "tr" | "l" | "ctr" | "r" | "bl" | "b" | "br" => s.align.as_str(),
            _ => "b",
        };
        a = a.a("algn", algn).a("rotWithShape", if s.rotate_with_shape { "1" } else { "0" });
    }
    w.open(tag, a);
    color(w, &s.color);
    w.close(tag);
}

fn gradient(w: &mut W, g: &deckcraft_model::style::Gradient) {
    w.open("a:gradFill", A::new().o("flip", g.flip.map(GradientFlip::xml)).a("rotWithShape", if g.rotate_with_shape { "1" } else { "0" }));
    // No stops: no `a:gsLst`, so the gradient keeps taking them from its style's fill.
    let mut stops = g.stops.clone();
    if stops.len() == 1 {
        let mut s = stops[0].clone();
        s.pos = 1.0;
        stops.push(s);
    }
    if !stops.is_empty() {
        w.open0("a:gsLst");
        for s in &stops {
            w.open("a:gs", A::new().a("pos", pct(s.pos.clamp(0.0, 1.0))));
            color(w, &s.color);
            w.close("a:gs");
        }
        w.close("a:gsLst");
    }
    match &g.shape {
        GradientShape::Linear { angle, scaled } => w.empty("a:lin", A::new().a("ang", ang(*angle)).a("scaled", if *scaled { "1" } else { "0" })),
        GradientShape::Path { path, focus } => {
            let p = match path.as_str() {
                "rect" | "shape" | "circle" => path.as_str(),
                _ => "circle",
            };
            w.open("a:path", A::new().a("path", p));
            w.empty("a:fillToRect", A::new().a("l", pct(focus[0])).a("t", pct(focus[1])).a("r", pct(focus[2])).a("b", pct(focus[3])));
            w.close("a:path");
        }
    }
    if g.tile.iter().any(|v| *v != 0.0) {
        let [l, t, r, b] = g.tile;
        w.empty("a:tileRect", A::new().a("l", pct(l)).a("t", pct(t)).a("r", pct(r)).a("b", pct(b)));
    }
    w.close("a:gradFill");
}

/// An `a:pattFill` inside `a:fillOverlay` (needs no package resources).
fn overlay_pattern(w: &mut W, p: &deckcraft_model::style::PatternFill) {
    w.open("a:pattFill", A::new().a("prst", if p.preset.is_empty() { "pct5" } else { &p.preset }));
    w.open0("a:fgClr");
    color(w, &p.fg);
    w.close("a:fgClr");
    w.open0("a:bgClr");
    color(w, &p.bg);
    w.close("a:bgClr");
    w.close("a:pattFill");
}

pub fn effects(w: &mut W, fx: &Effects) {
    w.open0("a:effectLst");
    // Schema order: blur, fillOverlay, glow, innerShdw, outerShdw, prstShdw, reflection, softEdge.
    if let Some(ov) = &fx.fill_overlay {
        let blend = match ov.blend.as_str() {
            b @ ("over" | "mult" | "screen" | "darken" | "lighten") => b,
            _ => "over",
        };
        w.open("a:fillOverlay", A::new().a("blend", blend));
        match &ov.fill {
            Fill::Solid { color: c } => solid(w, c),
            Fill::Gradient(g) => gradient(w, g),
            Fill::Pattern(p) => overlay_pattern(w, p),
            // Picture fills need the export context; group/background have no meaning here.
            _ => w.empty0("a:noFill"),
        }
        w.close("a:fillOverlay");
    }
    if let Some(g) = &fx.glow {
        w.open("a:glow", A::new().a("rad", emu(g.radius).max(0)));
        color(w, &g.color);
        w.close("a:glow");
    }
    if let Some(s) = &fx.inner_shadow {
        shadow(w, "a:innerShdw", s);
    }
    // Direct model edits, as well as commands, must replace retained preset formatting.
    let preset = fx.preset_shadow.as_ref().filter(|p| fx.outer_shadow.as_ref() == Some(&p.shadow));
    if let Some(p) = preset {
        w.open("a:prstShdw", A::new().a("prst", p.preset.xml()).a("dist", emu(p.shadow.dist).max(0)).a("dir", ang(p.shadow.dir)));
        color(w, &p.shadow.color);
        w.close("a:prstShdw");
    } else if let Some(s) = &fx.outer_shadow {
        shadow(w, "a:outerShdw", s);
    }
    if let Some(r) = &fx.reflection {
        w.empty(
            "a:reflection",
            A::new()
                .a("blurRad", emu(r.blur).max(0))
                .a("stA", pct(r.start_alpha.clamp(0.0, 1.0)))
                .a("endA", pct(r.end_alpha.clamp(0.0, 1.0)))
                .a("endPos", pct(r.end_pos.clamp(0.0, 1.0)))
                .a("dist", emu(r.dist).max(0))
                // Kept from a file as read: held to the schema's ranges so a stray value can't
                // make PowerPoint repair the file (ST_PositiveFixedAngle, ST_FixedAngle,
                // ST_PositiveFixedPercentage).
                .o("stPos", r.st_pos.map(|v| v.clamp(0, 100_000)))
                .o("dir", r.dir.map(|v| v.rem_euclid(21_600_000)))
                .o("fadeDir", r.fade_dir.map(|v| v.rem_euclid(21_600_000)))
                .o("sx", r.sx)
                .o("sy", r.sy)
                .o("kx", r.kx.map(|v| v.clamp(-5_399_999, 5_399_999)))
                .o("ky", r.ky.map(|v| v.clamp(-5_399_999, 5_399_999)))
                .o("algn", r.align.as_deref())
                .b("rotWithShape", r.rotate_with_shape),
        );
    }
    if let Some(r) = fx.soft_edge {
        w.empty("a:softEdge", A::new().a("rad", emu(r).max(0)));
    }
    w.close("a:effectLst");
}

/// `a:sp3d` for a bevel preset when the shape or theme style has no kept 3-D XML.
/// The preset name is limited to ASCII letters and digits so it cannot break the markup.
pub fn bevel_sp3d(preset: &str) -> Option<String> {
    if preset.is_empty() || preset.len() > 32 || !preset.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(format!("<a:sp3d><a:bevelT prst=\"{preset}\"/></a:sp3d>"))
}

pub fn xfrm(w: &mut W, tag: &str, x: &Xfrm, child: Option<&Xfrm>) {
    let x = if x.is_finite() { *x } else { Xfrm::default() };
    let rot = ang(x.rot);
    w.open(tag, A::new().o("rot", (rot != 0).then_some(rot)).t("flipH", x.flip_h).t("flipV", x.flip_v));
    w.empty("a:off", A::new().a("x", emu(x.x)).a("y", emu(x.y)));
    w.empty("a:ext", A::new().a("cx", emu_pos(x.w)).a("cy", emu_pos(x.h)));
    if let Some(c) = child {
        let c = if c.is_finite() { *c } else { Xfrm::default() };
        w.empty("a:chOff", A::new().a("x", emu(c.x)).a("y", emu(c.y)));
        w.empty("a:chExt", A::new().a("cx", emu_pos(c.w)).a("cy", emu_pos(c.h)));
    }
    w.close(tag);
}

// ---------------------------------------------------------------------------------------------
// Text

pub fn hyperlink(w: &mut W, x: &mut Exp, o: &mut Out, tag: &str, h: &Hyperlink) {
    let (rid, action) = match &h.action {
        Action::Url { url } => {
            if url.is_empty() {
                return;
            }
            // A same-document fragment (`#_ftn1`) is an internal target, written as it was read.
            (o.rels.add("hyperlink", url, !url.starts_with('#')), None)
        }
        Action::Slide { slide } => match x.slide_parts.get(slide) {
            Some(target) => {
                let rel = crate::opc::relative(&o.name, target);
                (o.rels.add("slide", &rel, false), Some("ppaction://hlinksldjump".to_string()))
            }
            None => return,
        },
        Action::NextSlide => (String::new(), Some("ppaction://hlinkshowjump?jump=nextslide".into())),
        Action::PreviousSlide => (String::new(), Some("ppaction://hlinkshowjump?jump=previousslide".into())),
        Action::FirstSlide => (String::new(), Some("ppaction://hlinkshowjump?jump=firstslide".into())),
        Action::LastSlide => (String::new(), Some("ppaction://hlinkshowjump?jump=lastslide".into())),
        Action::EndShow => (String::new(), Some("ppaction://hlinkshowjump?jump=endshow".into())),
        Action::LastViewed => (String::new(), Some("ppaction://hlinkshowjump?jump=lastslideviewed".into())),
        Action::CustomShow { name, returns } => {
            let id = x.p.custom_shows.iter().position(|c| c.name == *name).unwrap_or(0);
            let ret = if *returns { "&return=true" } else { "" };
            (String::new(), Some(format!("ppaction://customshow?id={id}{ret}")))
        }
        Action::Program { path } => {
            if path.is_empty() {
                return;
            }
            (o.rels.add("hyperlink", path, true), Some("ppaction://program".into()))
        }
        Action::PlayMedia => (String::new(), Some("ppaction://media".into())),
        Action::Macro { name } => (String::new(), Some(format!("ppaction://macro?name={}", percent_encode(name)))),
        Action::OtherPresentation { path, slide_index, slide_title } => {
            if path.is_empty() {
                return;
            }
            let mut action = String::from("ppaction://hlinkpres?");
            if let Some(i) = slide_index {
                action.push_str(&format!("slideindex={i}&"));
            }
            action.push_str(&format!("slidetitle={}", escape_slide_title(slide_title)));
            (o.rels.add("hyperlink", path, true), Some(action))
        }
        Action::OleVerb { verb } => (String::new(), Some(format!("ppaction://ole?verb={verb}"))),
        Action::NoAction => (String::new(), Some("ppaction://noaction".into())),
    };
    let attrs = A::new()
        .a("r:id", rid)
        .o("action", action)
        .o("tooltip", (!h.tooltip.is_empty()).then_some(h.tooltip.as_str()))
        .o("tgtFrame", h.target_frame.as_deref().filter(|f| !f.is_empty()))
        .b("history", h.history)
        .t("highlightClick", h.highlight_click)
        .t("endSnd", h.stop_sound);
    let sound = h.sound.and_then(|id| x.media_rel(o, id, "audio").map(|rid| (rid, id)));
    let Some((sound_rid, sound_id)) = sound else {
        w.empty(tag, attrs);
        return;
    };
    w.open(tag, attrs);
    let name = x.media(sound_id).map(|m| sound_label(&m.name)).unwrap_or_else(|| "sound.wav".into());
    w.empty("a:snd", A::new().a("r:embed", sound_rid).a("name", name));
    w.close(tag);
}

/// `%XX` escapes for an action's query value: everything but unreserved characters.
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The `slidetitle` query value as PowerPoint writes it: spaces and other letters stay as they
/// are; only `%`, `&`, `=`, `#` and control characters, which would break the query, become `%XX`.
fn escape_slide_title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '%' | '&' | '=' | '#') || c.is_ascii_control() {
            out.push_str(&format!("%{:02X}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

/// Display name PowerPoint stores on `a:snd`.
fn sound_label(name: &str) -> String {
    let file = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let label: String = file.chars().filter(|c| c.is_ascii() && !c.is_control() && *c != '"' && *c != '<' && *c != '>').take(80).collect();
    if label.is_empty() { "sound.wav".into() } else { label }
}

/// Validate an unmodelled 3-D fragment (`a:scene3d`, `a:sp3d`, `a:flatTx`) before writing raw XML.
pub fn valid_raw3d<'a>(raw: &'a str, allowed: &[&str]) -> Option<&'a str> {
    if raw.is_empty() || raw.len() > 64 * 1024 {
        return None;
    }
    let wrap = format!("<r xmlns:a=\"{}\">{raw}</r>", crate::opc::NS_A);
    let doc = crate::xml::parse(wrap.as_bytes()).ok()?;
    let els: Vec<_> = doc.root.elements().collect();
    (!els.is_empty()
        && els.len() <= allowed.len()
        && doc.root.children.len() == els.len()
        && els.iter().all(|e| e.prefix() == "a" && allowed.contains(&e.local()) && !crate::read::has_rel_refs(e)))
    .then_some(raw)
}

pub fn body_pr(w: &mut W, b: &BodyProps) {
    let a = A::new()
        .o("rot", b.rot.map(|r| (r * 60_000.0).round().clamp(-21_600_000.0, 21_600_000.0) as i64))
        .o("vert", b.vert.map(|v| v.xml()))
        .o("wrap", b.wrap.map(|v| if v { "square" } else { "none" }))
        .b("fromWordArt", b.from_word_art)
        .o("lIns", b.inset_l.map(emu))
        .o("tIns", b.inset_t.map(emu))
        .o("rIns", b.inset_r.map(emu))
        .o("bIns", b.inset_b.map(emu))
        .o("numCol", b.columns.map(|c| c.clamp(1, 16)))
        .o("spcCol", b.col_spacing.map(|v| emu(v).max(0)))
        .b("rtlCol", b.rtl_col)
        .o("anchor", b.anchor.map(|a| a.xml()))
        .b("anchorCtr", b.anchor_ctr)
        .b("upright", b.upright)
        .b("spcFirstLastPara", b.space_first_last)
        .b("compatLnSpc", b.compat_ln_spc)
        .o("vertOverflow", b.vert_overflow.map(|v| v.xml()))
        .o("horzOverflow", deckcraft_model::text::TextOverflow::horz_xml(b.horz_overflow));
    let warp = b.warp.as_deref().filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric()));
    let raw3d = b.raw3d.as_deref().and_then(|s| valid_raw3d(s, &["scene3d", "sp3d", "flatTx"]));
    if warp.is_none() && b.autofit.is_none() && raw3d.is_none() {
        w.empty("a:bodyPr", a);
        return;
    }
    w.open("a:bodyPr", a);
    if let Some(p) = warp {
        w.open("a:prstTxWarp", A::new().a("prst", p));
        let adj: Vec<(usize, i64)> =
            b.warp_adj.iter().take(8).enumerate().filter(|(_, v)| v.is_finite()).map(|(i, v)| (i, v.round().clamp(-2.0e9, 2.0e9) as i64)).collect();
        if adj.is_empty() {
            w.empty0("a:avLst");
        } else {
            let single = deckcraft_geom::warp::adjust_count(p) <= 1 && b.warp_adj.len() == 1;
            w.open0("a:avLst");
            for (i, v) in adj {
                let n = if single { "adj".to_string() } else { format!("adj{}", i + 1) };
                w.empty("a:gd", A::new().a("name", n).a("fmla", format!("val {v}")));
            }
            w.close("a:avLst");
        }
        w.close("a:prstTxWarp");
    }
    match b.autofit {
        Some(AutoFit::None) => w.empty0("a:noAutofit"),
        Some(AutoFit::Shape) => w.empty0("a:spAutoFit"),
        Some(AutoFit::Shrink { font_scale, line_reduction }) => {
            // A scale the model holds is written, 100 % included: reopening then keeps the same
            // "draw the saved scale" state instead of becoming a bare `<a:normAutofit/>` (#724).
            let fs = font_scale.map(|s| pct(s.clamp(0.01, 1.0)));
            let lr = pct(line_reduction.clamp(0.0, 1.0));
            w.empty("a:normAutofit", A::new().o("fontScale", fs).o("lnSpcReduction", (lr != 0).then_some(lr)));
        }
        None => {}
    }
    if let Some(raw) = raw3d {
        w.raw(raw);
    }
    w.close("a:bodyPr");
}

fn spacing(w: &mut W, tag: &str, s: &Spacing) {
    w.open0(tag);
    match s {
        Spacing::Pct(v) => w.val("a:spcPct", pct(v.clamp(0.0, 132.0))),
        Spacing::Pts(v) => w.val("a:spcPts", (v.clamp(0.0, 1584.0) * 100.0).round() as i64),
    }
    w.close(tag);
}

pub fn is_default_ppr(p: &ParaProps) -> bool {
    *p == ParaProps::default()
}

/// `a:pPr` / `a:lvlNpPr`.
pub fn ppr(w: &mut W, x: &mut Exp, o: &mut Out, tag: &str, level: Option<u8>, p: &ParaProps, def: Option<&RunProps>) {
    let a = A::new()
        .o("marL", p.margin_left.map(|v| emu(v.clamp(0.0, 4032.0))))
        .o("marR", p.margin_right.map(|v| emu(v.clamp(0.0, 4032.0))))
        .o("lvl", level.filter(|l| *l > 0).map(|l| l.min(8)))
        .o("indent", p.indent.map(|v| emu(v.clamp(-4032.0, 4032.0))))
        .o("algn", p.align.map(|a| a.xml()))
        .o("defTabSz", p.default_tab.map(|v| emu(v).max(0)))
        .b("rtl", p.rtl)
        .b("eaLnBrk", p.east_asian_line_break)
        .b("latinLnBrk", p.latin_line_break)
        .b("hangingPunct", p.hanging_punct)
        .o("fontAlgn", p.font_align.as_deref().filter(|f| matches!(*f, "auto" | "t" | "ctr" | "base" | "b")));
    let has_kids = p.line_spacing.is_some()
        || p.space_before.is_some()
        || p.space_after.is_some()
        || p.bullet.is_some()
        || p.bullet_font.is_some()
        || p.bullet_font_follow_text.is_some()
        || p.bullet_color.is_some()
        || p.bullet_color_follow_text.is_some()
        || p.bullet_size.is_some()
        || p.bullet_size_points.is_some()
        || p.bullet_size_follow_text.is_some()
        || p.tabs.is_some()
        || def.is_some();
    if !has_kids {
        w.empty(tag, a);
        return;
    }
    w.open(tag, a);
    if let Some(s) = &p.line_spacing {
        spacing(w, "a:lnSpc", s);
    }
    if let Some(s) = &p.space_before {
        spacing(w, "a:spcBef", s);
    }
    if let Some(s) = &p.space_after {
        spacing(w, "a:spcAft", s);
    }
    if p.bullet_color.is_none() && p.bullet_color_follow_text == Some(true) {
        w.empty0("a:buClrTx");
    } else if let Some(c) = &p.bullet_color {
        w.open0("a:buClr");
        color(w, c);
        w.close("a:buClr");
    }
    if p.bullet_size.is_none() && p.bullet_size_points.is_none() && p.bullet_size_follow_text == Some(true) {
        w.empty0("a:buSzTx");
    } else if let Some(s) = p.bullet_size_points.filter(|s| s.is_finite() && (1.0..=4000.0).contains(s)) {
        w.val("a:buSzPts", ((s * 100.0).round() as u32).to_string());
    } else if let Some(s) = p.bullet_size {
        w.val("a:buSzPct", pct(s.clamp(0.25, 4.0)));
    }
    if p.bullet_font.is_none() && p.bullet_font_follow_text == Some(true) {
        w.empty0("a:buFontTx");
    } else if let Some(f) = &p.bullet_font {
        w.empty("a:buFont", font_attrs(A::new().a("typeface", f), p.bullet_font_attrs.as_ref()));
    }
    match &p.bullet {
        Some(Bullet::None) => w.empty0("a:buNone"),
        Some(Bullet::Char { char }) => w.empty("a:buChar", A::new().a("char", if char.is_empty() { "•" } else { char })),
        Some(Bullet::AutoNum { scheme, start_at }) => {
            let s = if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric()) { "arabicPeriod" } else { scheme };
            w.empty("a:buAutoNum", A::new().a("type", s).o("startAt", (*start_at != 1).then_some((*start_at).clamp(1, 32767))));
        }
        Some(Bullet::Picture { media }) => match x.media_rel(o, *media, "image") {
            Some(rid) => {
                w.open0("a:buBlip");
                let a = if x.media(*media).is_some_and(|m| m.data.is_empty() && m.link.is_some()) {
                    A::new().a("r:link", &rid)
                } else {
                    A::new().a("r:embed", &rid)
                };
                w.empty("a:blip", a);
                w.close("a:buBlip");
            }
            None => w.empty("a:buChar", A::new().a("char", "•")),
        },
        None => {}
    }
    if let Some(t) = &p.tabs {
        w.open0("a:tabLst");
        for tab in t.iter().take(32) {
            let al = match tab.align.as_str() {
                "ctr" | "r" | "dec" => tab.align.as_str(),
                _ => "l",
            };
            w.empty("a:tab", A::new().a("pos", emu(tab.pos)).a("algn", al));
        }
        w.close("a:tabLst");
    }
    if let Some(d) = def {
        rpr(w, x, o, "a:defRPr", d);
    }
    w.close(tag);
}

pub(super) fn font_attrs(a: A, attrs: Option<&FontAttrs>) -> A {
    match attrs {
        Some(f) => a.o("panose", f.panose.as_deref()).o("pitchFamily", f.pitch_family).o("charset", f.charset),
        None => a,
    }
}

fn typeface(w: &mut W, tag: &str, f: &Option<String>, attrs: Option<&FontAttrs>) {
    if let Some(f) = f {
        w.empty(tag, font_attrs(A::new().a("typeface", f), attrs));
    }
}

/// `a:rPr`, `a:defRPr`, `a:endParaRPr`.
pub fn rpr(w: &mut W, x: &mut Exp, o: &mut Out, tag: &str, r: &RunProps) {
    let a = A::new()
        .o("lang", r.lang.as_deref().filter(|l| !l.is_empty()))
        .o("altLang", r.alt_lang.as_deref().filter(|l| !l.is_empty()))
        .o("sz", r.size.map(|s| (s.clamp(1.0, 4000.0) * 100.0).round() as i64))
        .b("b", r.bold)
        .b("i", r.italic)
        .o("u", r.underline.as_deref().filter(|u| !u.is_empty() && u.chars().all(|c| c.is_ascii_alphanumeric())))
        .o(
            "strike",
            r.strike.map(|s| match s {
                Strike::None => "noStrike",
                Strike::Single => "sngStrike",
                Strike::Double => "dblStrike",
            }),
        )
        .o("kern", r.kern.map(|k| (k.clamp(0.0, 4000.0) * 100.0).round() as i64))
        .o(
            "cap",
            r.caps.map(|c| match c {
                Caps::None => "none",
                Caps::Small => "small",
                Caps::All => "all",
            }),
        )
        .o("spc", r.spacing.map(|s| (s.clamp(-4000.0, 4000.0) * 100.0).round() as i64))
        .o("baseline", r.baseline.map(|b| pct(b.clamp(-10.0, 10.0))))
        .b("noProof", r.no_proof)
        .b("normalizeH", r.normalize_height)
        .o("bmk", r.bookmark.as_deref().filter(|b| !b.is_empty()));
    let has_fx = r.shadow.is_some() || r.inner_shadow.is_some() || r.glow.is_some() || r.reflection.is_some() || r.soft_edge.is_some();
    // `EG_TextUnderlineFill` has no background fill; one writes nothing.
    let underline_fill = r.underline_fill.as_ref().filter(|f| !matches!(f, Fill::Background));
    let has_kids = r.outline.is_some()
        || r.fill.is_some()
        || has_fx
        || r.effects_own == Some(true)
        || r.highlight.is_some()
        || r.underline_line.is_some()
        || r.underline_fill_follows_text == Some(true)
        || r.underline_color.is_some()
        || underline_fill.is_some()
        || r.font.is_some()
        || r.font_ea.is_some()
        || r.font_cs.is_some()
        || r.font_sym.is_some()
        || r.link.is_some()
        || r.hover.is_some();
    if !has_kids {
        w.empty(tag, a);
        return;
    }
    w.open(tag, a);
    if let Some(l) = &r.outline {
        line(w, x, o, "a:ln", l);
    }
    if let Some(f) = &r.fill {
        match f {
            Fill::Background => {}
            f => fill(w, x, o, f),
        }
    }
    if !has_fx && r.effects_own == Some(true) {
        w.empty0("a:effectLst");
    } else if has_fx {
        // Same child order as a shape's effect list: glow, inner shadow, outer shadow, reflection, soft edge.
        effects(
            w,
            &Effects {
                outer_shadow: r.shadow.clone(),
                inner_shadow: r.inner_shadow.clone(),
                glow: r.glow.clone(),
                reflection: r.reflection.clone(),
                soft_edge: r.soft_edge,
                ..Default::default()
            },
        );
    }
    if let Some(h) = &r.highlight {
        w.open0("a:highlight");
        color(w, h);
        w.close("a:highlight");
    }
    // Schema order: uLnTx | uLn, then uFillTx | uFill.
    match &r.underline_line {
        Some(UnderlineLine::FollowText) => w.empty0("a:uLnTx"),
        Some(UnderlineLine::Line(l)) => line(w, x, o, "a:uLn", l),
        None => {}
    }
    if r.underline_fill_follows_text == Some(true) {
        w.empty0("a:uFillTx");
    } else if let Some(c) = &r.underline_color {
        w.open0("a:uFill");
        solid(w, c);
        w.close("a:uFill");
    } else if let Some(f) = underline_fill {
        w.open0("a:uFill");
        fill(w, x, o, f);
        w.close("a:uFill");
    }
    typeface(w, "a:latin", &r.font, r.font_attrs.as_ref().and_then(|a| a.latin.as_ref()));
    typeface(w, "a:ea", &r.font_ea, r.font_attrs.as_ref().and_then(|a| a.ea.as_ref()));
    typeface(w, "a:cs", &r.font_cs, r.font_attrs.as_ref().and_then(|a| a.cs.as_ref()));
    typeface(w, "a:sym", &r.font_sym, r.font_attrs.as_ref().and_then(|a| a.sym.as_ref()));
    if let Some(h) = &r.link {
        hyperlink(w, x, o, "a:hlinkClick", h);
    }
    // Schema order: hlinkClick, hlinkMouseOver.
    if let Some(h) = &r.hover {
        hyperlink(w, x, o, "a:hlinkMouseOver", h);
    }
    w.close(tag);
}

/// `a:lstStyle`-like element (`a:lstStyle`, `p:titleStyle`, `p:defaultTextStyle`…).
pub fn list_style(w: &mut W, x: &mut Exp, o: &mut Out, tag: &str, ls: &ListStyle) {
    if ls.is_empty() {
        w.empty0(tag);
        return;
    }
    w.open0(tag);
    if let Some(l) = &ls.default {
        let def = (l.run != RunProps::default()).then_some(&l.run);
        ppr(w, x, o, "a:defPPr", None, &l.para, def);
    }
    for (i, l) in ls.levels.iter().enumerate().take(9) {
        if let Some(l) = l {
            let t = format!("a:lvl{}pPr", i + 1);
            let def = (l.run != RunProps::default()).then_some(&l.run);
            ppr(w, x, o, &t, None, &l.para, def);
        }
    }
    w.close(tag);
}

/// Write `<tag>` text body (`p:txBody`, `a:txBody`). `math` selects the OMML form of equations.
pub fn text_body(w: &mut W, x: &mut Exp, o: &mut Out, tag: &str, tb: &TextBody, math: bool) {
    w.open0(tag);
    body_pr(w, &tb.body);
    list_style(w, x, o, "a:lstStyle", &tb.list_style);
    if tb.paragraphs.is_empty() {
        w.empty0("a:p");
    }
    for (pi, p) in tb.paragraphs.iter().enumerate() {
        paragraph(w, x, o, p, math, pi);
    }
    w.close(tag);
}

fn run_text(w: &mut W, x: &mut Exp, o: &mut Out, text: &str, props: &RunProps) {
    // The run's properties are the same for every piece and line break: serialize them once.
    let mut rpr_xml: Option<String> = None;
    let mut put_rpr = |w: &mut W| match &rpr_xml {
        Some(xml) => w.s.push_str(xml),
        None => {
            let start = w.s.len();
            rpr(w, x, o, "a:rPr", props);
            rpr_xml = Some(w.s[start..].to_string());
        }
    };
    for (i, piece) in text.split(['\n', '\u{b}']).enumerate() {
        if i > 0 {
            w.open0("a:br");
            put_rpr(w);
            w.close("a:br");
        }
        if piece.is_empty() && i > 0 {
            continue;
        }
        w.open0("a:r");
        // `a:rPr` is optional (§21.1.2.3.8); a run with no own properties writes none.
        if *props != RunProps::default() {
            put_rpr(w);
        }
        w.elt("a:t", piece);
        w.close("a:r");
    }
}

// ST_Guid (§22.9.2.4): braces around hexadecimal groups of 8-4-4-4-12.
fn valid_field_id(id: &str) -> bool {
    id.len() == 38
        && id.bytes().enumerate().all(|(i, b)| match i {
            0 => b == b'{',
            37 => b == b'}',
            9 | 14 | 19 | 24 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

pub fn paragraph(w: &mut W, x: &mut Exp, o: &mut Out, p: &Paragraph, math: bool, index: usize) {
    w.open0("a:p");
    let def = (p.def_props != RunProps::default()).then_some(&p.def_props);
    if p.level > 0 || !is_default_ppr(&p.props) || def.is_some() {
        ppr(w, x, o, "a:pPr", Some(p.level), &p.props, def);
    }
    for (ri, r) in p.runs.iter().enumerate() {
        match &r.kind {
            RunKind::Text => run_text(w, x, o, &r.text, &r.props),
            RunKind::Break => {
                w.open0("a:br");
                rpr(w, x, o, "a:rPr", &r.props);
                w.close("a:br");
            }
            RunKind::Field { field } => {
                let id = r
                    .field_id
                    .as_deref()
                    .filter(|id| valid_field_id(id))
                    .map(str::to_owned)
                    .unwrap_or_else(|| crate::tables::guid(&format!("{}:{index}:{ri}:{field}", o.name)));
                let ty = (!field.is_empty() && field.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).then_some(field.as_str());
                w.open("a:fld", A::new().a("id", id).o("type", ty));
                rpr(w, x, o, "a:rPr", &r.props);
                if let Some(pr) = &r.field_ppr {
                    w.raw(pr);
                }
                w.elt("a:t", &r.text);
                w.close("a:fld");
            }
            RunKind::Math { omml } => {
                if math && !omml.is_empty() {
                    w.open("a14:m", A::new().a("xmlns:a14", crate::opc::NS_A14));
                    w.raw(omml);
                    w.close("a14:m");
                } else {
                    run_text(w, x, o, &r.text, &r.props);
                }
            }
        }
    }
    if p.end_props != RunProps::default() {
        rpr(w, x, o, "a:endParaRPr", &p.end_props);
    }
    w.close("a:p");
}

pub fn has_math(tb: &TextBody) -> bool {
    tb.paragraphs.iter().flat_map(|p| &p.runs).any(|r| matches!(&r.kind, RunKind::Math { omml } if !omml.is_empty()))
}

fn valid_effect_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_color::Rgba;

    #[test]
    fn source_coordinates_save_without_gamut_clipping_and_hue_stays_valid() {
        let write = |base| {
            let mut w = W::frag();
            color(&mut w, &ColorRef { base, mods: vec![] });
            w.s
        };
        assert_eq!(write(ColorBase::ScRgb { r: -25_000, g: 150_000, b: i32::MAX }), r#"<a:scrgbClr r="-25000" g="150000" b="2147483647"/>"#);
        assert_eq!(write(ColorBase::Hsl { hue: -1, sat: -25_000, lum: 150_000 }), r#"<a:hslClr hue="0" sat="-25000" lum="150000"/>"#);
        assert_eq!(write(ColorBase::Hsl { hue: i32::MAX, sat: 0, lum: 0 }), r#"<a:hslClr hue="21599999" sat="0" lum="0"/>"#);
    }

    #[test]
    fn unknown_preset_and_system_names_save_as_black_and_window_text() {
        let write = |base: ColorBase| {
            let mut w = W::frag();
            color(&mut w, &ColorRef { base, mods: vec![] });
            w.s
        };
        assert_eq!(write(ColorBase::Preset { name: "notAColor".into() }), r#"<a:prstClr val="black"/>"#);
        assert_eq!(write(ColorBase::Preset { name: "darkBlue".into() }), r#"<a:prstClr val="darkBlue"/>"#);
        let last = Rgba::rgb(0x12, 0x34, 0x56);
        assert_eq!(write(ColorBase::System { name: "notAColor".into(), last }), r#"<a:sysClr val="windowText" lastClr="123456"/>"#);
        assert_eq!(write(ColorBase::System { name: "3dLight".into(), last }), r#"<a:sysClr val="3dLight" lastClr="123456"/>"#);
    }
}
