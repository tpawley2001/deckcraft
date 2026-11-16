//! Theme parts (`a:theme`).

use deckcraft_color::{ColorScheme, Rgba, SchemeSlot};
use deckcraft_model::style::{ColorBase, ColorRef, Effects};
use deckcraft_model::theme::{FontScheme, FontSet, FormatScheme, ScriptFont, Theme, default_format};

use super::{Imp, Part, dml};
use crate::xml::El;

fn font_set(e: Option<&El>) -> FontSet {
    let tf = |n: &str| e.and_then(|e| e.child(n)).and_then(|c| c.attr("typeface")).unwrap_or("").to_string();
    let scripts = e
        .map(|e| {
            e.children_named("font")
                .filter_map(|f| Some(ScriptFont { script: f.attr("script")?.to_string(), typeface: f.attr("typeface").unwrap_or("").to_string() }))
                .take(256)
                .collect()
        })
        .unwrap_or_default();
    FontSet {
        latin: tf("latin"),
        ea: tf("ea"),
        cs: tf("cs"),
        scripts,
        latin_attrs: e.and_then(|e| e.child("latin")).and_then(super::dml::font_attrs),
        ea_attrs: e.and_then(|e| e.child("ea")).and_then(super::dml::font_attrs),
        cs_attrs: e.and_then(|e| e.child("cs")).and_then(super::dml::font_attrs),
    }
}

/// Bytes of preserved theme XML (object defaults and extra colour schemes) all masters of one
/// presentation may keep.
const MAX_THEME_EXTRA_BYTES: usize = 16 << 20;

pub fn read_theme(imp: &mut Imp, part: &Part, root: &El) -> Theme {
    let mut t = Theme { name: root.attr("name").unwrap_or("Theme").to_string(), ..Default::default() };
    let Some(te) = root.child("themeElements") else { return t };
    if let Some(cs) = te.child("clrScheme") {
        t.colors = read_color_scheme(cs);
    }
    if let Some(fs) = te.child("fontScheme") {
        t.fonts = FontScheme {
            name: fs.attr("name").unwrap_or("").to_string(),
            major: font_set(fs.child("majorFont")),
            minor: font_set(fs.child("minorFont")),
        };
    }
    if let Some(fm) = te.child("fmtScheme") {
        let dflt = default_format();
        let mut f = FormatScheme { name: fm.attr("name").unwrap_or("").to_string(), ..Default::default() };
        if let Some(l) = fm.child("fillStyleLst") {
            f.fills = l.elements().take(16).filter_map(|e| dml::fill_el(imp, part, e)).collect();
        }
        if let Some(l) = fm.child("lnStyleLst") {
            f.lines = l.children_named("ln").take(16).map(|e| dml::line(imp, part, e)).collect();
        }
        if let Some(l) = fm.child("effectStyleLst") {
            f.effects = l
                .children_named("effectStyle")
                .take(16)
                .map(|e| {
                    let mut fx = e.child("effectLst").map(dml::effects).unwrap_or_default();
                    if let Some(b) = e.path(&["sp3d", "bevelT"]) {
                        fx.bevel = Some(b.attr("prst").unwrap_or("circle").to_string());
                    }
                    let raw: String = e.elements().filter(|c| c.is("scene3d") || c.is("sp3d")).map(|c| part.keep(c)).collect();
                    if !raw.is_empty() {
                        fx.raw3d = Some(raw);
                    }
                    fx
                })
                .collect();
        }
        if let Some(l) = fm.child("bgFillStyleLst") {
            f.bg_fills = l.elements().take(16).filter_map(|e| dml::fill_el(imp, part, e)).collect();
        }
        // The style matrix needs three entries of each kind.
        pad(&mut f.fills, &dflt.fills);
        pad(&mut f.lines, &dflt.lines);
        pad(&mut f.bg_fills, &dflt.bg_fills);
        while f.effects.len() < 3 {
            f.effects.push(Effects::default());
        }
        t.format = f;
    }
    // objectDefaults, extraClrSchemeLst, custClrLst and the theme's own extLst, in document order.
    let extra: String = root
        .elements()
        .filter(|e| e.is("objectDefaults") || e.is("extraClrSchemeLst") || e.is("custClrLst") || e.is("extLst"))
        .filter(|e| !super::has_rel_refs(e))
        .map(|e| part.keep(e))
        .collect();
    // Every master that references this theme keeps its own copy of the preserved XML, so the
    // copies share one budget for the presentation.
    if !extra.is_empty() && imp.theme_extra_bytes.saturating_add(extra.len()) <= MAX_THEME_EXTRA_BYTES {
        imp.theme_extra_bytes += extra.len();
        t.raw_extra = Some(extra);
    } else if !extra.is_empty() {
        log::warn!("pptx: theme object defaults not kept; the preserved-XML budget is spent");
    }
    t
}

fn pad<T: Clone>(v: &mut Vec<T>, d: &[T]) {
    while v.len() < 3 {
        match d.get(v.len()) {
            Some(x) => v.push(x.clone()),
            None => break,
        }
    }
}

/// Read the colour scheme shared by theme and theme override parts.
pub(crate) fn read_color_scheme(cs: &El) -> ColorScheme {
    let mut scheme = ColorScheme { name: cs.attr("name").unwrap_or("").to_string(), colors: [Rgba::BLACK; 12], system_colors: Default::default() };
    for slot in SchemeSlot::THEME {
        if let Some(c) = cs.child(slot.xml_name()).and_then(dml::color) {
            let rgb = match c.base {
                ColorBase::Rgb { rgb } => rgb,
                ColorBase::ScRgb { .. } | ColorBase::Hsl { .. } => ColorRef { base: c.base.clone(), mods: vec![] }.resolve(&scheme, None),
                ColorBase::System { name, last } => {
                    scheme.set_system(slot, name, last);
                    continue;
                }
                ColorBase::Preset { name } => deckcraft_color::preset(&name).unwrap_or(Rgba::BLACK),
                ColorBase::Scheme { .. } => continue,
            };
            scheme.set(slot, rgb);
        }
    }
    scheme
}
