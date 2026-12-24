//! Design tokens (the suite's colour themes, [`crate::suite_themes`]) and fonts for the UI.

use crate::suite_themes::ColorTheme;
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Brightness {
    #[default]
    Light,
    Dark,
}

/// Every colour the chrome uses.
#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub dark: bool,
    /// Window background (title bar, tab row, side panes).
    pub chrome: Color32,
    /// The ribbon card and popovers.
    pub card: Color32,
    pub card_border: Color32,
    /// Text fields. They have no outline, so the fill alone must set them apart from the card.
    pub text_field: Color32,
    /// Canvas around the slide.
    pub canvas: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub border: Color32,
    pub separator: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub selected: Color32,
    /// DeckCraft's accent (tabs underline, selected thumbnail, primary buttons).
    pub accent: Color32,
    pub accent_text: Color32,
    pub contextual: Color32,
    pub selection: Color32,
    pub handle_fill: Color32,
    pub handle_stroke: Color32,
    pub guide: Color32,
    pub caret: Color32,
    pub text_selection: Color32,
    pub field_bg: Color32,
    /// Unchecked checkbox and radio boxes and slider rails, drawn without an outline, so they
    /// must stand apart from the card and the chrome.
    pub control: Color32,
    /// [`Tokens::control`] under the pointer and pressed: a step darker each in light mode.
    pub control_hover: Color32,
    pub control_pressed: Color32,
    pub shadow: Color32,
}

impl Tokens {
    /// `theme`'s light or dark palette.
    pub fn of(theme: ColorTheme, dark: bool) -> Self {
        match (theme.is_parchment(), dark) {
            (true, false) => Self::parchment(),
            (true, true) => Self::midnight_sea(),
            _ => Self::from_theme(theme, dark),
        }
    }
    fn from_theme(theme: ColorTheme, dark: bool) -> Self {
        let c = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
        let r = theme.theme().roles(dark);
        let accent = c(r.accent);
        // A plain box is filled, not outlined, so it takes a step from the border towards the panel.
        let control = |t: f32| c(r.panel).lerp_to_gamma(c(r.border), t);
        Tokens {
            dark,
            chrome: c(r.bg),
            card: c(r.panel),
            card_border: c(r.divider),
            text_field: c(r.field),
            canvas: c(r.canvas),
            text: c(r.text),
            text_dim: c(r.muted),
            text_faint: c(r.muted),
            border: c(r.border),
            separator: c(r.divider),
            hover: c(r.hover),
            pressed: c(r.pressed),
            selected: c(r.checked),
            accent,
            accent_text: c(r.on_accent),
            contextual: c(r.danger),
            selection: c(r.field_border),
            handle_fill: Color32::WHITE,
            handle_stroke: c(r.border),
            guide: c(r.danger),
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 89),
            field_bg: c(r.field),
            control: control(0.45),
            control_hover: control(0.6),
            control_pressed: control(0.75),
            shadow: Color32::from_black_alpha(if dark { 110 } else { 34 }),
        }
    }
    pub fn light() -> Self {
        Self::of(ColorTheme::default(), false)
    }
    pub fn dark() -> Self {
        Self::of(ColorTheme::default(), true)
    }
    fn parchment() -> Self {
        Tokens {
            dark: false,
            chrome: Color32::from_rgb(0xF4, 0xE9, 0xD0),
            card: Color32::from_rgb(0xEA, 0xDB, 0xB8),
            card_border: Color32::from_rgb(0xC9, 0xB2, 0x86),
            text_field: Color32::from_rgb(0xFB, 0xF5, 0xE6),
            canvas: Color32::from_rgb(0xE4, 0xD4, 0xAF),
            text: Color32::from_rgb(0x2B, 0x1D, 0x0E),
            text_dim: Color32::from_rgb(0x5A, 0x45, 0x2E),
            text_faint: Color32::from_rgb(0x84, 0x70, 0x55),
            border: Color32::from_rgb(0x8C, 0x6D, 0x46),
            separator: Color32::from_rgb(0xCF, 0xBA, 0x8F),
            hover: Color32::from_rgb(0xE0, 0xCD, 0xA3),
            pressed: Color32::from_rgb(0xD5, 0xBF, 0x90),
            selected: Color32::from_rgb(0xDB, 0xC6, 0x97),
            accent: Color32::from_rgb(0xB8, 0x86, 0x0B),
            accent_text: Color32::from_rgb(0x2B, 0x1D, 0x0E),
            contextual: Color32::from_rgb(0x8B, 0x1E, 0x1E),
            selection: Color32::from_rgb(0x8C, 0x6D, 0x46),
            handle_fill: Color32::from_rgb(0xFB, 0xF5, 0xE6),
            handle_stroke: Color32::from_rgb(0x8C, 0x6D, 0x46),
            guide: Color32::from_rgb(0x8B, 0x1E, 0x1E),
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(0xC9, 0xA2, 0x27, 89),
            field_bg: Color32::from_rgb(0xFB, 0xF5, 0xE6),
            control: Color32::from_rgb(0xC9, 0xB2, 0x82),
            control_hover: Color32::from_rgb(0xBD, 0xA5, 0x74),
            control_pressed: Color32::from_rgb(0xB0, 0x97, 0x66),
            shadow: Color32::from_rgba_unmultiplied(0x2B, 0x1D, 0x0E, 34),
        }
    }
    fn midnight_sea() -> Self {
        Tokens {
            dark: true,
            chrome: Color32::from_rgb(0x0F, 0x1B, 0x24),
            card: Color32::from_rgb(0x16, 0x26, 0x2F),
            card_border: Color32::from_rgb(0x2A, 0x3D, 0x49),
            text_field: Color32::from_rgb(0x0C, 0x16, 0x1D),
            canvas: Color32::from_rgb(0x0B, 0x15, 0x1C),
            text: Color32::from_rgb(0xE8, 0xDC, 0xC0),
            text_dim: Color32::from_rgb(0xBC, 0xB0, 0x95),
            text_faint: Color32::from_rgb(0x84, 0x8C, 0x86),
            border: Color32::from_rgb(0x3A, 0x4F, 0x5C),
            separator: Color32::from_rgb(0x2C, 0x3F, 0x4B),
            hover: Color32::from_rgb(0x1F, 0x34, 0x41),
            pressed: Color32::from_rgb(0x29, 0x42, 0x52),
            selected: Color32::from_rgb(0x25, 0x3C, 0x4A),
            accent: Color32::from_rgb(0xD4, 0xA0, 0x17),
            accent_text: Color32::from_rgb(0x0F, 0x1B, 0x24),
            contextual: Color32::from_rgb(0xE3, 0x7B, 0x6E),
            selection: Color32::from_rgb(0x9D, 0xAF, 0xB8),
            handle_fill: Color32::from_rgb(0xE8, 0xDC, 0xC0),
            handle_stroke: Color32::from_rgb(0x3A, 0x4F, 0x5C),
            guide: Color32::from_rgb(0xD4, 0xA0, 0x17),
            caret: Color32::BLACK,
            text_selection: Color32::from_rgba_unmultiplied(0xC9, 0xA2, 0x27, 89),
            field_bg: Color32::from_rgb(0x0C, 0x16, 0x1D),
            control: Color32::from_rgb(0x22, 0x36, 0x42),
            control_hover: Color32::from_rgb(0x2C, 0x43, 0x51),
            control_pressed: Color32::from_rgb(0x36, 0x50, 0x60),
            shadow: Color32::from_black_alpha(110),
        }
    }
    pub fn for_brightness(b: Brightness) -> Self {
        match b {
            Brightness::Light => Self::light(),
            Brightness::Dark => Self::dark(),
        }
    }
    pub fn get(ctx: &egui::Context) -> Self {
        // The framework draws from its own root values, not egui's visuals, so those don't say which
        // appearance the window is in.
        let (theme, dark) = ctx.data(|d| d.get_temp(color_theme_id())).unwrap_or_default();
        Self::of(theme, dark)
    }
}

/// Where the colour theme and whether it is dark are kept in the egui context, for [`Tokens::get`].
fn color_theme_id() -> egui::Id {
    egui::Id::unique("deckcraft_color_theme")
}

/// Makes [`Tokens::get`] follow `theme`; the framework gets its own copy ([`app_theme`]).
pub fn set_color_theme(ctx: &egui::Context, theme: ColorTheme, dark: bool) {
    ctx.data_mut(|d| d.insert_temp(color_theme_id(), (theme, dark)));
}

/// Apply tokens to egui's style.
pub fn apply(ctx: &egui::Context, t: &Tokens) {
    let mut v = if t.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = t.chrome;
    v.window_fill = t.card;
    v.extreme_bg_color = t.field_bg;
    v.text_edit_bg_color = Some(t.text_field);
    v.faint_bg_color = t.hover;
    v.window_stroke = Stroke::new(1.0, t.card_border);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.selection.bg_fill = t.accent.gamma_multiply(0.85);
    v.selection.stroke = Stroke::new(1.0, t.accent_text);
    v.hyperlink_color = t.accent;
    v.override_text_color = Some(t.text);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(5);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.separator);
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_fill = t.control;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.hovered.bg_fill = t.control_hover;
    v.widgets.hovered.bg_stroke = Stroke::NONE;
    v.widgets.active.weak_bg_fill = t.pressed;
    v.widgets.active.bg_fill = t.control_pressed;
    v.widgets.open.weak_bg_fill = t.pressed;
    v.window_shadow = egui::epaint::Shadow { offset: [0, 4], blur: 18, spread: 0, color: t.shadow };
    v.popup_shadow = egui::epaint::Shadow { offset: [0, 3], blur: 12, spread: 0, color: t.shadow };
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 3.0);
        s.spacing.interact_size.y = 22.0;
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.0));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        s.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
    });
}

/// UI fonts: Inter (from craft-fonts) when embedded, a Japanese UI face for CJK, then egui's.
pub fn install_fonts(ctx: &egui::Context) {
    install_fonts_with(ctx, &[]);
}

/// [`install_fonts`], with `extra` faces from the font database after every interface font: the
/// installed or embedded faces that draw text the interface faces lack (Hangul, Simplified
/// Chinese, Devanagari…, #101). See [`crate::uifonts`].
pub fn install_fonts_with(ctx: &egui::Context, extra: &[std::sync::Arc<deckcraft_fonts::FontFace>]) {
    ctx.set_fonts(font_definitions(extra));
}

/// The interface font definitions; see [`install_fonts_with`].
pub fn font_definitions(extra: &[std::sync::Arc<deckcraft_fonts::FontFace>]) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut names = vec![];
    for (i, f) in deckcraft_fonts::CRAFT_FONTS.iter().enumerate() {
        let wanted = (f.family == "Inter" && (f.style == "Regular" || f.style == "SemiBold" || f.style == "Bold"))
            || (f.family == "BIZ UDPGothic" && f.style == "Regular")
            // Exact craft-fonts family names: the Korean face is "NanumGothic" (no space), and
            // the symbol faces are "Noto Sans Symbols" / "Noto Sans Symbols 2". A near-miss here
            // would leave Hangul and the ◉ laser toggle without a glyph. Hebrew backs the
            // Language dialog's native "עברית" label where no system font supplies it.
            || matches!(f.family, "Noto Sans Arabic" | "Noto Sans Hebrew" | "NanumGothic" | "Noto Sans Symbols" | "Noto Sans Symbols 2")
            // This opt-in native face follows the existing families. Keep per-character
            // fallback and Latin metrics; no Chinese payload enters the wasm allowlist.
            || (cfg!(not(target_arch = "wasm32")) && f.family == "LXGW WenKai Lite" && f.style == "Regular");
        if !wanted {
            continue;
        }
        let name = format!("craft-{i}-{}-{}", f.family, f.style);
        defs.font_data.insert(name.clone(), std::sync::Arc::new(FontData::from_static(f.bytes)));
        names.push((f.family, f.style, name));
    }
    let regular: Vec<String> = names.iter().filter(|(fam, st, _)| !(*fam == "Inter" && *st != "Regular")).map(|(_, _, n)| n.clone()).collect();
    if let Some(list) = defs.families.get_mut(&FontFamily::Proportional) {
        for (k, n) in regular.iter().enumerate() {
            list.insert(k, n.clone());
        }
    }
    // A bold family for headings and selected tabs.
    let mut bold: Vec<String> = names.iter().filter(|(fam, st, _)| *fam == "Inter" && *st == "SemiBold").map(|(_, _, n)| n.clone()).collect();
    bold.extend(defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    defs.families.insert(FontFamily::Name("bold".into()), bold);
    // Hack is already bundled for Monospace and covers the interface's arrows and triangles.
    // Keep it after every proportional face so ordinary text metrics stay unchanged.
    if defs.font_data.contains_key("Hack") {
        for chain in defs.families.values_mut() {
            if !chain.iter().any(|name| name == "Hack") {
                chain.push("Hack".into());
            }
        }
    }
    add_fallback_faces(&mut defs, extra);
    // The Japanese interface face (the first one when Inter isn't embedded) hints its en and em
    // dashes, bars thinner than a pixel, down to nothing, so they drew as gaps in interface text;
    // unhinted, they draw.
    for (name, d) in defs.font_data.iter_mut() {
        if name.contains("BIZ UDPGothic") {
            let mut data = (**d).clone();
            data.tweak.hinting = Some(false);
            *d = std::sync::Arc::new(data);
        }
    }
    defs
}

/// Add `faces` after every other font of each interface family (the last fallbacks).
pub fn add_fallback_faces(defs: &mut FontDefinitions, faces: &[std::sync::Arc<deckcraft_fonts::FontFace>]) {
    for f in faces {
        let name = format!("fallback {} {} {}", f.family, f.style, f.id());
        if defs.font_data.contains_key(&name) {
            continue;
        }
        let mut data = FontData::from_owned(f.data().to_vec());
        data.index = f.index();
        defs.font_data.insert(name.clone(), std::sync::Arc::new(data));
        for list in defs.families.values_mut() {
            list.push(name.clone());
        }
    }
}

pub fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}

pub fn to_color32(c: deckcraft_color::Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// DeckCraft's overrides of the suite's size sets (`sizes.json`): its interface type scale, title and status bar heights, surface rounding, File page column and the slide's fit margin (0.19's 28 points). One
/// shared value, so every root that carries it keeps one identity for the token cache.
pub fn app_sizes() -> std::sync::Arc<craft::theme::AppSizes> {
    static SIZES: std::sync::LazyLock<std::sync::Arc<craft::theme::AppSizes>> =
        std::sync::LazyLock::new(|| std::sync::Arc::new(craft::theme::AppSizes::parse_or_default(include_bytes!("sizes.json"))));
    SIZES.clone()
}

/// The app's root values before the frame's own: [`RootEnv`](craft::ui::runtime::env::RootEnv) with DeckCraft's sizes,
/// and number fields that write their number and unit as one run at their start, to two decimals ("1.39″", "0.75 pt")
/// and whole percents, as the old app's fields did. Value menus (Zoom, Change Colors, Paste) mark their current value
/// with the selection fill and no radio circles, as the old app's plain lists did.
pub fn root_env() -> craft::ui::runtime::env::RootEnv {
    root_env_for(ColorTheme::default())
}

/// `theme` for the framework. Each theme is parsed once and shared, so every root that carries it
/// keeps one identity for the token cache. Parchment has a file of its own.
pub fn app_theme(theme: ColorTheme) -> Option<std::sync::Arc<craft::theme::ThemeDef>> {
    type Parsed = Vec<(&'static str, Option<std::sync::Arc<craft::theme::ThemeDef>>)>;
    static THEMES: std::sync::LazyLock<Parsed> = std::sync::LazyLock::new(|| {
        let parse = |t: ColorTheme| {
            let json = if t.is_parchment() { include_str!("broadside_theme.json").to_owned() } else { t.craft_theme_json() };
            craft::theme::format::parse(json.as_bytes())
                .map(|file| std::sync::Arc::new(file.theme))
                .map_err(|errors| log::error!("the {} theme is invalid: {errors:?}", t.id))
                .ok()
        };
        ColorTheme::all().map(|t| (t.theme().id, parse(t))).collect()
    });
    THEMES.iter().find(|(id, _)| *id == theme.id).and_then(|(_, def)| def.clone())
}

/// [`root_env`] in a colour theme.
pub fn root_env_for(theme: ColorTheme) -> craft::ui::runtime::env::RootEnv {
    let mut root = craft::ui::runtime::env::RootEnv::new();
    if let Some(theme) = app_theme(theme) {
        root = root.library_theme(theme);
    }
    root.sizes = app_sizes();
    root.values.set(craft::ui::text::NumberLook::Inline);
    root.values.set(craft::ui::text::NumberPrecision::Hundredths);
    root.values.set(craft::ui::runtime::env::InchSpelling::Mark);
    root.values.set(craft::ui::menu::ValueMark::Fill);
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each character of `text` laid out in the interface fonts at interface sizes, and whether it
    /// has ink (a glyph image).
    fn drawn(text: &str) -> Vec<(char, f32, bool)> {
        let ctx = egui::Context::default();
        // A replacement glyph also gets a nonempty atlas rectangle. Fail before layout when no
        // font can draw a character, so `uv_rect` cannot mistake tofu for real ink.
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);
        ctx.set_fonts(super::font_definitions(&[]));
        let mut o = ctx.run_ui(Default::default(), |_| {});
        o.textures_delta.clear();
        let mut out = vec![];
        ctx.fonts_mut(|f| {
            for size in [11.0, 12.0, 13.0, 16.0] {
                for family in [egui::FontFamily::Proportional, egui::FontFamily::Name("bold".into())] {
                    let font = egui::FontId::new(size, family);
                    for c in text.chars() {
                        assert!(f.has_glyph(&font, c), "no font supplies {c:?} at {size} px in {font:?}");
                    }
                    let g = f.layout_no_wrap(text.to_string(), font, egui::Color32::WHITE);
                    for gl in g.rows.iter().flat_map(|r| &r.glyphs) {
                        out.push((gl.chr, size, gl.uv_rect.size.x > 0.0 && gl.uv_rect.size.y > 0.0));
                    }
                }
            }
        });
        let mut o = ctx.run_ui(Default::default(), |_| {});
        o.textures_delta.clear();
        out
    }

    /// The UI font library supplies default text fonts and an explicit monochrome emoji face,
    /// independent of kittest defaults.
    #[test]
    fn the_ui_library_has_default_fonts_and_explicit_monochrome_emoji_for_tests() {
        // `egui`'s `default_fonts` is no longer a default feature and kittest's own dev
        // dependencies do not propagate. This library enables it (and the test build enables
        // `monochrome_emoji_fonts`) explicitly.
        let defs = FontDefinitions::default();
        assert!(defs.font_data.contains_key("Hack"), "default_fonts must be enabled by deckcraft-ui-egui itself");
        assert!(defs.font_data.contains_key("Ubuntu-Light"));
        assert!(defs.font_data.contains_key("NotoEmoji-Regular"), "monochrome_emoji_fonts is an explicit test feature");
        assert!(defs.families.contains_key(&FontFamily::Proportional));
        // The production font policy still owns the UI families: craft faces first, then egui's.
        let ours = super::font_definitions(&[]);
        assert!(ours.families.contains_key(&FontFamily::Name("bold".into())));
        assert!(ours.font_data.contains_key("Hack"));
    }

    /// When the Chinese face is present (required builds guarantee it), exactly one LXGW WenKai
    /// Lite Regular is embedded, and Chinese labels have glyph coverage and ink; builds without the
    /// optional face skip this test.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_chinese_fallback_draws_initial_document_labels() {
        let faces: Vec<_> = deckcraft_fonts::CRAFT_FONTS.iter().filter(|f| f.family == "LXGW WenKai Lite").collect();
        if faces.is_empty() {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native font input must include the reviewed Chinese fallback");
            eprintln!("optional Chinese input absent: bundled Chinese coverage was not qualified");
            return;
        }
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0].style, "Regular");
        assert_eq!(faces[0].bytes.len(), 13_949_472);
        let face = skrifa::FontRef::new(faces[0].bytes).unwrap();
        use skrifa::MetadataProvider as _;
        assert!(face.charmap().map('简').is_some(), "the approved fallback supplies the original missing glyph");
        let defs = font_definitions(&[]);
        for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
            let chain = &defs.families[&family];
            let chinese = chain.iter().position(|name| name.contains("LXGW WenKai Lite")).unwrap();
            let japanese = chain.iter().position(|name| name.contains("BIZ UDPGothic")).unwrap();
            assert!(japanese < chinese, "retain existing glyph selection and Latin metrics");
            assert_eq!(chain.iter().filter(|name| name.contains("LXGW WenKai Lite")).count(), 1);
        }
        let text = "简体中文演示文稿";
        let ctx = egui::Context::default();
        ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Panic);
        ctx.set_fonts(defs);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts_mut(|fonts| {
            for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
                let font = egui::FontId::new(13.0, family);
                for c in text.chars() {
                    assert!(fonts.has_glyph(&font, c), "the embedded fallback does not supply {c:?} in {font:?}");
                }
            }
        });
        let ink = drawn(text);
        assert_eq!(ink.len(), text.chars().count() * 4 * 2);
        for (c, size, visible) in ink {
            assert!(visible, "Chinese label {c:?} has no ink at {size} px");
        }
    }

    /// When the face is present (required builds guarantee it), the native Hebrew fallback is exactly
    /// one static Regular Noto Sans Hebrew face with glyph coverage and ink for language labels.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_hebrew_fallback_is_one_regular_face_and_draws_language_labels() {
        let faces: Vec<_> = deckcraft_fonts::CRAFT_FONTS.iter().filter(|f| f.family == "Noto Sans Hebrew").collect();
        if faces.is_empty() {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native font input must include Noto Sans Hebrew Regular");
            eprintln!("optional font input absent: native Hebrew coverage was not qualified");
            return;
        }
        assert_eq!(faces.len(), 1, "one static face, without variable named instances");
        assert_eq!(faces[0].style, "Regular");
        assert_eq!(faces[0].bytes.len(), 66_156, "use the approved full static Regular face");
        use skrifa::raw::{ReadError, TableProvider};
        let face = skrifa::FontRef::new(faces[0].bytes).unwrap();
        assert_eq!(face.os2().unwrap().us_weight_class(), 400, "the embedded bytes must be Regular, not a renamed Thin face");
        assert!(matches!(face.fvar(), Err(ReadError::TableIsMissing(_))), "embed one static face, not variable named instances");
        let defs = super::font_definitions(&[]);
        let names: Vec<_> = defs.font_data.keys().filter(|name| name.contains("Noto Sans Hebrew")).collect();
        assert_eq!(names.len(), 1);
        for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
            assert_eq!(defs.families[&family].iter().filter(|name| *name == names[0]).count(), 1);
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(defs);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        ctx.fonts_mut(|fonts| {
            for family in [FontFamily::Proportional, FontFamily::Name("bold".into())] {
                let font = egui::FontId::new(13.0, family);
                for c in "עבריתשלוםdeck42".chars() {
                    assert!(fonts.has_glyph(&font, c), "missing language-label glyph {c:?}");
                }
            }
        });
        // This checks ink and coverage only, not bidi ordering or GPOS mark positioning.
        for (c, size, ink) in drawn("עבריתשלוםdeck42") {
            assert!(ink, "{c:?} has no ink at {size} px");
        }
    }

    /// Hebrew fallback preserves logical-order editing in mixed-direction text.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn native_hebrew_fallback_keeps_mixed_text_editing_in_logical_order() {
        if !deckcraft_fonts::CRAFT_FONTS.iter().any(|f| f.family == "Noto Sans Hebrew") {
            assert!(option_env!("CRAFT_FONTS_REQUIRED").is_none(), "required native Hebrew face is absent");
            return;
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(super::font_definitions(&[]));
        let id = egui::Id::unique("mixed-hebrew-label-edit");
        let mut text = "deck שלום 42".to_owned();
        let frame = |text: &mut String, events: Vec<egui::Event>| {
            let output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 100.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.memory_mut(|m| m.request_focus(id));
                    ui.add(egui::TextEdit::singleline(text).id(id));
                },
            );
            output.drop_without_applying_deltas();
        };
        frame(&mut text, vec![]);
        // Character offsets remain logical even though the Hebrew glyphs are drawn right-to-left.
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(7))));
        egui::TextEdit::store_state(&ctx, id, state);
        frame(&mut text, vec![egui::Event::Text("א".into())]);
        assert_eq!(text, "deck שלאום 42");
        let state = egui::TextEdit::load_state(&ctx, id).unwrap();
        assert_eq!(state.cursor.char_range().unwrap().primary.index.0, 8);
        frame(
            &mut text,
            vec![egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }],
        );
        assert_eq!(text, "deck שלום 42");
        ctx.fonts_mut(|fonts| {
            let galley = fonts.layout_no_wrap(text.clone(), egui::FontId::proportional(13.0), egui::Color32::WHITE);
            let row = &galley.rows[0];
            let x = |c| row.glyphs.iter().find(|g| g.chr == c).unwrap().pos.x;
            assert!(x('ש') > x('ל') && x('ל') > x('ו') && x('ו') > x('ם'), "Hebrew paints in visual RTL order");
            assert!(x('4') < x('2'), "the adjacent number keeps its LTR order");
        });
        frame(&mut text, vec![]); // consume the atlas updates from the explicit layout above
    }

    #[test]
    fn the_framework_takes_every_colour_theme() {
        for t in ColorTheme::all() {
            assert!(app_theme(t).is_some(), "{} isn't a valid craft theme", t.id);
        }
    }

    #[test]
    fn light_checkboxes_and_slider_rails_stand_out_from_their_background() {
        // An unchecked checkbox and a slider rail are filled with the inactive widget fill and
        // have no outline, so in light mode they vanished into the white dialog (#766).
        let ctx = egui::Context::default();
        super::apply(&ctx, &super::Tokens::light());
        let v = ctx.global_style().visuals.clone();
        assert_eq!(v.widgets.inactive.bg_stroke, egui::Stroke::NONE, "the test assumes no outline");
        let fill = v.widgets.inactive.bg_fill;
        for (name, bg) in [("dialog", v.window_fill), ("panel", v.panel_fill)] {
            let diff = [fill.r().abs_diff(bg.r()), fill.g().abs_diff(bg.g()), fill.b().abs_diff(bg.b())];
            assert!(diff.iter().all(|d| *d >= 24), "control fill {fill:?} is too close to the {name} background {bg:?}");
        }
        // Hovering and pressing darken the control a step each, as they do buttons.
        let (hovered, active) = (v.widgets.hovered.bg_fill, v.widgets.active.bg_fill);
        assert!(fill.r() > hovered.r() && hovered.r() > active.r(), "idle {fill:?}, hovered {hovered:?}, active {active:?} don't darken in turn");
    }

    #[test]
    fn thin_punctuation_is_drawn_in_interface_text() {
        // En and em dashes (thin bars) were hinted down to nothing in the Japanese interface face,
        // so notes and the outline showed gaps where they were.
        for (c, size, ink) in drawn("\u{2013}\u{2014}-_\u{2026}\u{2022}\u{00b7}\u{2018}\u{2019}\u{201c}\u{201d}=~") {
            assert!(ink, "{c:?} ({:04X}) draws nothing at {size} px", c as u32);
        }
    }

    /// A path or value the size sets reject would make the app fall back to the suite's sizes with only a log line.
    #[test]
    fn the_apps_sizes_file_is_accepted() {
        let sizes = craft::theme::AppSizes::parse(include_bytes!("sizes.json")).expect("sizes.json is valid");
        assert!(!sizes.is_empty());
    }
}
