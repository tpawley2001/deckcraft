//! Text bodies: body properties, paragraphs, runs, list styles.

use serde::{Deserialize, Serialize};

use crate::style::{ColorRef, Fill, Line};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    Top,
    Middle,
    Bottom,
    Justified,
    Distributed,
}

impl Anchor {
    pub fn xml(self) -> &'static str {
        match self {
            Anchor::Top => "t",
            Anchor::Middle => "ctr",
            Anchor::Bottom => "b",
            Anchor::Justified => "just",
            Anchor::Distributed => "dist",
        }
    }
    pub fn from_xml(s: &str) -> Option<Self> {
        Some(match s {
            "t" => Anchor::Top,
            "ctr" => Anchor::Middle,
            "b" => Anchor::Bottom,
            "just" => Anchor::Justified,
            "dist" => Anchor::Distributed,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum AutoFit {
    /// Do not autofit.
    None,
    /// Shrink text on overflow: font scale and line-spacing reduction (0–1). `font_scale` is
    /// `None` for a file's `<a:normAutofit/>` with no `fontScale`: the schema default 100 %,
    /// which PowerPoint draws as it is and only fits again when the text changes (#724).
    Shrink {
        #[serde(skip_serializing_if = "Option::is_none")]
        font_scale: Option<f64>,
        line_reduction: f64,
    },
    /// Resize shape to fit text.
    Shape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextDir {
    Horizontal,
    Vertical,
    Vertical270,
    Stacked,
    EaVertical,
    /// `mongolianVert`: turned like `vert`, lines running from left to right.
    MongolianVertical,
    /// `wordArtVertRtl`: stacked, lines running from right to left.
    StackedRtl,
}

impl TextDir {
    pub fn xml(self) -> &'static str {
        match self {
            TextDir::Horizontal => "horz",
            TextDir::Vertical => "vert",
            TextDir::Vertical270 => "vert270",
            TextDir::Stacked => "wordArtVert",
            TextDir::EaVertical => "eaVert",
            TextDir::MongolianVertical => "mongolianVert",
            TextDir::StackedRtl => "wordArtVertRtl",
        }
    }
    pub fn from_xml(s: &str) -> Option<Self> {
        Some(match s {
            "horz" => TextDir::Horizontal,
            "vert" => TextDir::Vertical,
            "mongolianVert" => TextDir::MongolianVertical,
            "vert270" => TextDir::Vertical270,
            "wordArtVert" => TextDir::Stacked,
            "wordArtVertRtl" => TextDir::StackedRtl,
            "eaVert" => TextDir::EaVertical,
            _ => return None,
        })
    }
}

/// `bodyPr`: insets in points, anchoring, wrapping, autofit, columns, direction, warp.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BodyProps {
    pub inset_l: Option<f64>,
    pub inset_t: Option<f64>,
    pub inset_r: Option<f64>,
    pub inset_b: Option<f64>,
    pub anchor: Option<Anchor>,
    pub anchor_ctr: Option<bool>,
    pub wrap: Option<bool>,
    /// Whether the text originated as WordArt, including an explicit false value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_word_art: Option<bool>,
    pub autofit: Option<AutoFit>,
    pub vert: Option<TextDir>,
    /// Extra text rotation in degrees.
    pub rot: Option<f64>,
    pub columns: Option<u32>,
    pub col_spacing: Option<f64>,
    /// WordArt transform (`prstTxWarp`), e.g. `textArchUp`.
    pub warp: Option<String>,
    /// The warp's adjust values (`prstTxWarp/avLst`: `adj` or `adj1`, `adj2`…, raw guide values);
    /// empty = the preset's defaults.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub warp_adj: Vec<f64>,
    pub rtl_col: Option<bool>,
    /// Keep text upright when the shape rotates.
    pub upright: Option<bool>,
    /// Space before the first paragraph and after the last count too (`spcFirstLastPara`).
    pub space_first_last: Option<bool>,
    /// PowerPoint's compatible line spacing flag (`compatLnSpc`, ECMA-376 Part 1 §21.1.2.1.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compat_ln_spc: Option<bool>,
    /// 3-D text (`a:scene3d` + `a:sp3d` or `a:flatTx`) kept as read, in schema order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw3d: Option<String>,
    pub vert_overflow: Option<TextOverflow>,
    pub horz_overflow: Option<TextOverflow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextOverflow {
    Overflow,
    Clip,
    Ellipsis,
}

impl TextOverflow {
    pub fn xml(self) -> &'static str {
        match self {
            Self::Overflow => "overflow",
            Self::Clip => "clip",
            Self::Ellipsis => "ellipsis",
        }
    }

    pub fn from_xml(value: &str) -> Option<Self> {
        Some(match value {
            "overflow" => Self::Overflow,
            "clip" => Self::Clip,
            "ellipsis" => Self::Ellipsis,
            _ => return None,
        })
    }

    /// A `horzOverflow` value: `ST_TextHorzOverflowType` has only `overflow` and `clip`.
    pub fn from_horz_xml(value: &str) -> Option<Self> {
        Self::from_xml(value).filter(|v| *v != Self::Ellipsis)
    }

    /// The `horzOverflow` attribute to write, leaving out `ellipsis`, which is vertical only.
    pub fn horz_xml(v: Option<Self>) -> Option<&'static str> {
        v.filter(|v| *v != Self::Ellipsis).map(Self::xml)
    }
}

impl BodyProps {
    pub fn inherit(&mut self, p: &BodyProps) {
        self.inset_l = self.inset_l.or(p.inset_l);
        self.inset_t = self.inset_t.or(p.inset_t);
        self.inset_r = self.inset_r.or(p.inset_r);
        self.inset_b = self.inset_b.or(p.inset_b);
        self.anchor = self.anchor.or(p.anchor);
        self.anchor_ctr = self.anchor_ctr.or(p.anchor_ctr);
        self.wrap = self.wrap.or(p.wrap);
        self.from_word_art = self.from_word_art.or(p.from_word_art);
        self.autofit = self.autofit.or(p.autofit);
        self.vert = self.vert.or(p.vert);
        self.rot = self.rot.or(p.rot);
        self.columns = self.columns.or(p.columns);
        self.col_spacing = self.col_spacing.or(p.col_spacing);
        if self.warp.is_none() {
            self.warp.clone_from(&p.warp);
            self.warp_adj.clone_from(&p.warp_adj);
        }
        self.rtl_col = self.rtl_col.or(p.rtl_col);
        self.upright = self.upright.or(p.upright);
        self.space_first_last = self.space_first_last.or(p.space_first_last);
        self.compat_ln_spc = self.compat_ln_spc.or(p.compat_ln_spc);
        if self.raw3d.is_none() {
            self.raw3d.clone_from(&p.raw3d);
        }
        self.vert_overflow = self.vert_overflow.or(p.vert_overflow);
        self.horz_overflow = self.horz_overflow.or(p.horz_overflow);
        if self.raw3d.is_none() {
            self.raw3d.clone_from(&p.raw3d);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
    /// Justified with kashida (tatweel) elongation for Arabic (`justLow`).
    JustLow,
    Distributed,
    ThaiDistributed,
}

impl Align {
    pub fn xml(self) -> &'static str {
        match self {
            Align::Left => "l",
            Align::Center => "ctr",
            Align::Right => "r",
            Align::Justify => "just",
            Align::JustLow => "justLow",
            Align::Distributed => "dist",
            Align::ThaiDistributed => "thaiDist",
        }
    }
    pub fn from_xml(s: &str) -> Option<Self> {
        Some(match s {
            "l" => Align::Left,
            "ctr" => Align::Center,
            "r" => Align::Right,
            "just" => Align::Justify,
            "thaiDist" => Align::ThaiDistributed,
            "justLow" => Align::JustLow,
            "dist" => Align::Distributed,
            _ => return None,
        })
    }
}

/// Spacing as a percentage of the line (1.0 = single) or in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "v")]
pub enum Spacing {
    Pct(f64),
    Pts(f64),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Bullet {
    None,
    Char {
        char: String,
    },
    /// `arabicPeriod`, `arabicParenR`, `romanUcPeriod`, `romanLcPeriod`, `alphaUcPeriod`,
    /// `alphaLcParenR`, `alphaLcPeriod`, `circleNumDbPlain`…
    AutoNum {
        scheme: String,
        #[serde(default = "start_one")]
        start_at: u32,
    },
    Picture {
        media: crate::MediaId,
    },
}

fn start_one() -> u32 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TabStop {
    pub pos: f64,
    /// `l`, `ctr`, `r`, `dec`.
    pub align: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ParaProps {
    pub align: Option<Align>,
    /// Left margin (points).
    pub margin_left: Option<f64>,
    pub margin_right: Option<f64>,
    /// First-line indent relative to the margin (negative = hanging).
    pub indent: Option<f64>,
    pub line_spacing: Option<Spacing>,
    pub space_before: Option<Spacing>,
    pub space_after: Option<Spacing>,
    pub bullet: Option<Bullet>,
    pub bullet_font: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet_font_attrs: Option<FontAttrs>,
    pub bullet_font_follow_text: Option<bool>,
    /// `None` = follow text colour.
    pub bullet_color: Option<ColorRef>,
    pub bullet_color_follow_text: Option<bool>,
    /// Bullet size as a fraction of the text size.
    pub bullet_size: Option<f64>,
    /// Absolute bullet font size in points, independent of the paragraph's run size.
    pub bullet_size_points: Option<f64>,
    pub bullet_size_follow_text: Option<bool>,
    pub tabs: Option<Vec<TabStop>>,
    pub default_tab: Option<f64>,
    pub rtl: Option<bool>,
    pub font_align: Option<String>,
    pub east_asian_line_break: Option<bool>,
    /// `latinLnBrk`: Latin words may break inside (after `/`, `\`); off by default.
    pub latin_line_break: Option<bool>,
    /// `hangingPunct`: closing East Asian punctuation may hang past the end of a line.
    pub hanging_punct: Option<bool>,
}

impl ParaProps {
    pub fn inherit(&mut self, p: &ParaProps) {
        self.align = self.align.or(p.align);
        self.margin_left = self.margin_left.or(p.margin_left);
        self.margin_right = self.margin_right.or(p.margin_right);
        self.indent = self.indent.or(p.indent);
        self.line_spacing = self.line_spacing.or(p.line_spacing);
        self.space_before = self.space_before.or(p.space_before);
        self.space_after = self.space_after.or(p.space_after);
        if self.bullet.is_none() {
            self.bullet.clone_from(&p.bullet);
        }
        if self.bullet_font_follow_text == Some(false) || self.bullet_font.is_some() {
            self.bullet_font_follow_text = None;
        }
        if self.bullet_font.is_none() && self.bullet_font_follow_text.is_none() {
            if p.bullet_font_follow_text == Some(true) {
                self.bullet_font_follow_text = Some(true);
            } else {
                self.bullet_font.clone_from(&p.bullet_font);
                self.bullet_font_attrs.clone_from(&p.bullet_font_attrs);
            }
        }
        if self.bullet_color_follow_text == Some(false) || self.bullet_color.is_some() {
            self.bullet_color_follow_text = None;
        }
        if self.bullet_color.is_none() && self.bullet_color_follow_text.is_none() {
            if p.bullet_color_follow_text == Some(true) {
                self.bullet_color_follow_text = Some(true);
            } else {
                self.bullet_color.clone_from(&p.bullet_color);
            }
        }
        if self.bullet_size_follow_text == Some(false) || self.bullet_size.is_some() || self.bullet_size_points.is_some() {
            self.bullet_size_follow_text = None;
        }
        if self.bullet_size.is_none() && self.bullet_size_points.is_none() && self.bullet_size_follow_text.is_none() {
            if p.bullet_size_points.is_some() {
                self.bullet_size_points = p.bullet_size_points;
            } else if p.bullet_size_follow_text == Some(true) {
                self.bullet_size_follow_text = Some(true);
            } else {
                self.bullet_size = p.bullet_size;
            }
        }
        if self.tabs.is_none() {
            self.tabs.clone_from(&p.tabs);
        }
        self.default_tab = self.default_tab.or(p.default_tab);
        self.rtl = self.rtl.or(p.rtl);
        if self.font_align.is_none() {
            self.font_align.clone_from(&p.font_align);
        }
        self.east_asian_line_break = self.east_asian_line_break.or(p.east_asian_line_break);
        self.latin_line_break = self.latin_line_break.or(p.latin_line_break);
        self.hanging_punct = self.hanging_punct.or(p.hanging_punct);
    }
}

#[cfg(test)]
mod bullet_size_tests {
    use super::ParaProps;

    #[test]
    fn bullet_size_inheritance_keeps_percentage_and_points_as_one_mode() {
        let parent = ParaProps { bullet_size_points: Some(12.0), ..Default::default() };
        let mut child = ParaProps { bullet_size: Some(2.0), ..Default::default() };
        child.inherit(&parent);
        assert_eq!(child.bullet_size, Some(2.0));
        assert_eq!(child.bullet_size_points, None);

        let parent = ParaProps { bullet_size: Some(1.5), ..Default::default() };
        let mut child = ParaProps { bullet_size_points: Some(14.0), ..Default::default() };
        child.inherit(&parent);
        assert_eq!(child.bullet_size, None);
        assert_eq!(child.bullet_size_points, Some(14.0));

        let parent = ParaProps { bullet_size_points: Some(12.0), ..Default::default() };
        let mut child = ParaProps { bullet_size_follow_text: Some(true), ..Default::default() };
        child.inherit(&parent);
        assert_eq!(child.bullet_size, None);
        assert_eq!(child.bullet_size_points, None);
        assert_eq!(child.bullet_size_follow_text, Some(true));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Caps {
    None,
    Small,
    All,
}

/// A run's underline line: `a:uLnTx` (follow the text's line) or its own `a:uLn`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UnderlineLine {
    FollowText,
    Line(Line),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Strike {
    None,
    Single,
    Double,
}

/// A hyperlink or action on text or a shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Action {
    Url {
        url: String,
    },
    Slide {
        slide: crate::SlideId,
    },
    NextSlide,
    PreviousSlide,
    FirstSlide,
    LastSlide,
    EndShow,
    LastViewed,
    /// Run a custom show. `returns` is PowerPoint's "Show and return".
    CustomShow {
        name: String,
        #[serde(default = "custom_show_returns", skip_serializing_if = "is_true")]
        returns: bool,
    },
    Program {
        path: String,
    },
    PlayMedia,
    /// Run a macro (`ppaction://macro?name=…`). Kept for PowerPoint; DeckCraft never runs it.
    Macro {
        name: String,
    },
    /// Hyperlink to a slide of another presentation (`ppaction://hlinkpres?…`). `path` is the
    /// external file; `slide_index` is PowerPoint's 1-based slide number when it recorded one.
    OtherPresentation {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slide_index: Option<u32>,
        #[serde(default)]
        slide_title: String,
    },
    /// Object action: run the OLE object's verb (`ppaction://ole?verb=…`). Never launched.
    OleVerb {
        verb: i32,
    },
    /// No action (`ppaction://noaction`); the sound and highlight still apply.
    NoAction,
}

/// Can a link from a (possibly untrusted) deck be opened outside it, by the slide show or by
/// whoever opens an exported file? Only web pages and mail: `file:`, `javascript:`, relative paths
/// and other schemes (OS protocol handlers, network shares) are not.
pub fn safe_url(url: &str) -> bool {
    let u = url.trim();
    let Some((scheme, rest)) = u.split_once(':') else { return false };
    match scheme.to_ascii_lowercase().as_str() {
        "http" | "https" => rest.starts_with("//") && rest.len() > 2,
        "mailto" => !rest.is_empty(),
        _ => false,
    }
}

fn custom_show_returns() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hyperlink {
    pub action: Action,
    #[serde(default)]
    pub tooltip: String,
    #[serde(default)]
    pub highlight_click: bool,
    /// Sound played when the action runs (`a:snd`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<crate::MediaId>,
    /// `endSnd`: stop the sound that is already playing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_sound: bool,
    /// Zoom (Insert ▸ Zoom) with Return to Zoom: in the show, after this slide is shown and
    /// advanced past, go back to the slide with the zoom. The zoom's own slide here means after
    /// the slide the link jumps to (as a zoom read from .pptx says it). Saved as `returnToParent`
    /// of the shape's [`crate::Zoom`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom_return: Option<crate::SlideId>,
    /// `history`: whether following the link is added to the viewed-links list. `None` is the
    /// schema default (on); an explicit `Some(false)` is kept apart from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<bool>,
    /// `tgtFrame`: the frame the link's target opens in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_frame: Option<String>,
}

/// DrawingML font classification and character encoding hints.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FontAttrs {
    pub panose: Option<String>,
    pub pitch_family: Option<i8>,
    pub charset: Option<i8>,
}

impl FontAttrs {
    pub fn is_empty(&self) -> bool {
        self.panose.is_none() && self.pitch_family.is_none() && self.charset.is_none()
    }
}

/// Hints belong to the typeface in the corresponding script slot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunFontAttrs {
    pub latin: Option<FontAttrs>,
    pub ea: Option<FontAttrs>,
    pub cs: Option<FontAttrs>,
    pub sym: Option<FontAttrs>,
}

/// One hyperlink in text, as the slide show tells it apart from the others: the slide, the shape
/// holding the text (and the table cell, in a table), the paragraph, and the first run of the link
/// (see [`Paragraph::link_start`]). Two links that point at the same place are still two links, and
/// so are links at the same place on two slides: imported decks repeat shape ids from slide to slide.
/// Only links in the slide's own shapes are followed; links in master and layout graphics are not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FollowedLink {
    pub slide: crate::SlideId,
    pub shape: crate::ShapeId,
    /// The `(row, column)` of the table cell holding the link, when `shape` is a table.
    pub cell: Option<(usize, usize)>,
    pub para: usize,
    pub run: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunProps {
    /// Latin font family, or a theme reference `+mj-lt` / `+mn-lt`.
    pub font: Option<String>,
    pub font_ea: Option<String>,
    pub font_cs: Option<String>,
    pub font_sym: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_attrs: Option<Box<RunFontAttrs>>,
    /// Size in points.
    pub size: Option<f64>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    /// `none`, `sng`, `dbl`, `heavy`, `dotted`, `dash`, `wavy`…
    pub underline: Option<String>,
    pub underline_color: Option<ColorRef>,
    /// `Some(true)`: `a:uFillTx`, the underline takes the text colour even if a style sets
    /// `underline_color`. A choice with `underline_color`.
    pub underline_fill_follows_text: Option<bool>,
    /// `a:uFill` as authored: a gradient or pattern underline fill, or an explicit `a:noFill`.
    /// A solid one is kept in `underline_color`; a picture fill is not kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline_fill: Option<Fill>,
    /// `a:uLnTx` / `a:uLn`.
    pub underline_line: Option<UnderlineLine>,
    pub strike: Option<Strike>,
    /// Baseline offset as a fraction of the size (0.3 = superscript 30%).
    pub baseline: Option<f64>,
    pub caps: Option<Caps>,
    /// Character spacing in points.
    pub spacing: Option<f64>,
    /// Kern at and above this size (points); 0 = off.
    pub kern: Option<f64>,
    pub fill: Option<Fill>,
    pub outline: Option<Line>,
    pub highlight: Option<ColorRef>,
    pub link: Option<Hyperlink>,
    /// Action on mouse over (Insert ▸ Action ▸ Mouse Over on selected text, `a:hlinkMouseOver`).
    pub hover: Option<Hyperlink>,
    pub lang: Option<String>,
    /// Alternate language tag (`altLang`); preserved without changing proofing.
    #[serde(deserialize_with = "bounded_language")]
    pub alt_lang: Option<String>,
    /// `Some(true)`: these props carry their own `a:effectLst`; the five effect fields
    /// are the whole list, empty included, and nothing is inherited for them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effects_own: Option<bool>,
    pub shadow: Option<crate::style::Shadow>,
    /// `a:innerShdw` on the run. Outer shadow stays in `shadow`.
    pub inner_shadow: Option<crate::style::Shadow>,
    pub glow: Option<crate::style::Glow>,
    pub reflection: Option<crate::style::Reflection>,
    /// Soft-edge radius in points (`a:softEdge`).
    pub soft_edge: Option<f64>,
    /// Spelling/grammar errors are not flagged.
    pub no_proof: Option<bool>,
    pub normalize_height: Option<bool>,
    /// `bmk`: the bookmark name of this run. Belongs to the run it is authored on: never
    /// inherited from list styles or copied to text typed next to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmark: Option<String>,
}

fn bounded_language<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<String>::deserialize(deserializer).map(|lang| lang.map(|value| value.chars().take(256).collect()))
}

impl RunProps {
    pub fn inherit(&mut self, p: &RunProps) {
        macro_rules! take {
            ($($f:ident),*) => { $( if self.$f.is_none() { self.$f.clone_from(&p.$f); } )* };
        }
        self.inherit_fonts(p);
        take!(
            size,
            bold,
            italic,
            underline,
            underline_line,
            strike,
            baseline,
            caps,
            spacing,
            kern,
            fill,
            outline,
            highlight,
            link,
            hover,
            lang,
            alt_lang,
            no_proof,
            normalize_height
        );
        if self.effects_own != Some(true) {
            take!(shadow, inner_shadow, glow, reflection, soft_edge);
            self.effects_own = p.effects_own;
        }
        // `a:uFill` and `a:uFillTx` are one choice: an explicit one at this level hides all inherited.
        if self.underline_color.is_none() && self.underline_fill_follows_text.is_none() && self.underline_fill.is_none() {
            self.underline_color.clone_from(&p.underline_color);
            self.underline_fill_follows_text = p.underline_fill_follows_text;
            self.underline_fill.clone_from(&p.underline_fill);
        }
    }

    fn inherit_fonts(&mut self, p: &RunProps) {
        macro_rules! take_font {
            ($($face:ident => $slot:ident),*) => { $(
                if self.$face.is_none() {
                    self.$face.clone_from(&p.$face);
                    let attrs = p.font_attrs.as_ref().and_then(|a| a.$slot.clone());
                    if attrs.is_some() || self.font_attrs.is_some() {
                        self.font_attrs.get_or_insert_with(Default::default).$slot = attrs;
                    }
                }
            )* };
        }
        take_font!(font => latin, font_ea => ea, font_cs => cs, font_sym => sym);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum RunKind {
    Text,
    /// A line break inside the paragraph (Shift+Enter).
    Break,
    /// A field: `slidenum`, `datetime`, `datetime1`…`datetime13`, or other; `text` holds the last value.
    Field {
        field: String,
    },
    /// An inline equation (OMML kept as XML; `text` is its linear form).
    Math {
        omml: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    /// Authored DrawingML field identity; meaningful only for `RunKind::Field`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_id: Option<String>,
    /// Field-local `a:pPr` XML with namespace declarations, without relationship references.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_ppr: Option<String>,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "is_default_props")]
    pub props: RunProps,
    #[serde(default = "text_kind", skip_serializing_if = "is_text_kind")]
    pub kind: RunKind,
}

fn is_default_props(p: &RunProps) -> bool {
    *p == RunProps::default()
}
fn text_kind() -> RunKind {
    RunKind::Text
}
fn is_text_kind(k: &RunKind) -> bool {
    *k == RunKind::Text
}

impl Run {
    pub fn new(text: impl Into<String>) -> Self {
        Run { text: text.into(), props: RunProps::default(), kind: RunKind::Text, field_id: None, field_ppr: None }
    }
    pub fn with(text: impl Into<String>, props: RunProps) -> Self {
        Run { text: text.into(), props, kind: RunKind::Text, field_id: None, field_ppr: None }
    }
    /// The characters this run contributes to the paragraph (a break is one `\u{b}`).
    pub fn content(&self) -> &str {
        match self.kind {
            RunKind::Break => "\u{b}",
            _ => &self.text,
        }
    }
    pub fn char_len(&self) -> usize {
        self.content().chars().count()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Paragraph {
    /// Outline level 0–8.
    pub level: u8,
    #[serde(skip_serializing_if = "is_default_para")]
    pub props: ParaProps,
    pub runs: Vec<Run>,
    /// `a:defRPr`: defaults for runs in this paragraph that omit a property. Sits above the
    /// placeholder's list style, so a layout can still supply what this paragraph leaves unset.
    #[serde(skip_serializing_if = "is_default_props")]
    pub def_props: RunProps,
    /// Properties of the paragraph end mark (used for an empty paragraph's caret).
    #[serde(skip_serializing_if = "is_default_props")]
    pub end_props: RunProps,
}

fn is_default_para(p: &ParaProps) -> bool {
    *p == ParaProps::default()
}

impl Paragraph {
    pub fn new(text: &str) -> Self {
        Paragraph { runs: if text.is_empty() { vec![] } else { vec![Run::new(text)] }, ..Default::default() }
    }
    /// The first run of the link that run `run` belongs to: runs side by side with the same link
    /// (a link over partly bold text) are one link to the reader. `run` itself when it has no link
    /// or is out of range.
    pub fn link_start(&self, run: usize) -> usize {
        let Some(link) = self.runs.get(run).and_then(|r| r.props.link.as_ref()) else { return run };
        let mut start = run;
        while start > 0 && self.runs.get(start - 1).and_then(|r| r.props.link.as_ref()) == Some(link) {
            start -= 1;
        }
        start
    }
    /// Leading tabs are the outline level (at most 8), the same rule as a typed indent.
    /// Returns whether any tab was consumed.
    pub fn promote_leading_tabs(&mut self) -> bool {
        let Some(r) = self.runs.first_mut() else { return false };
        if r.kind != RunKind::Text {
            return false;
        }
        let tabs = r.text.chars().take_while(|c| *c == '\t').count();
        if tabs == 0 {
            return false;
        }
        r.text = r.text.trim_start_matches('\t').to_string();
        self.level = tabs.min(8) as u8;
        true
    }
    pub fn text(&self) -> String {
        self.runs.iter().map(Run::content).collect()
    }
    pub fn char_len(&self) -> usize {
        self.runs.iter().map(Run::char_len).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.char_len() == 0
    }
    /// Merge adjacent text runs with identical properties.
    pub fn normalize(&mut self) {
        let mut out: Vec<Run> = Vec::with_capacity(self.runs.len());
        for r in self.runs.drain(..) {
            if r.kind == RunKind::Text && r.text.is_empty() {
                continue;
            }
            if let Some(last) = out.last_mut()
                && last.kind == RunKind::Text
                && r.kind == RunKind::Text
                && last.props == r.props
            {
                last.text.push_str(&r.text);
                continue;
            }
            out.push(r);
        }
        self.runs = out;
    }
}

/// Per-level paragraph + run defaults (`lstStyle`, master text styles, `defaultTextStyle`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LevelStyle {
    pub para: ParaProps,
    pub run: RunProps,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ListStyle {
    /// Levels 1–9 (index 0–8); `None` = not specified.
    pub levels: Vec<Option<LevelStyle>>,
    /// `a:defPPr`, kept for round trip. Boxed so `ListStyle` (inline in every text body) stays small
    /// for deeply nested groups.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Box<LevelStyle>>,
}

impl ListStyle {
    pub fn level(&self, l: u8) -> Option<&LevelStyle> {
        self.levels.get(l as usize).and_then(Option::as_ref)
    }
    pub fn set(&mut self, l: u8, s: LevelStyle) {
        let i = (l as usize).min(8);
        if self.levels.len() <= i {
            self.levels.resize(i + 1, None);
        }
        if let Some(slot) = self.levels.get_mut(i) {
            *slot = Some(s);
        }
    }
    pub fn is_empty(&self) -> bool {
        self.default.is_none() && self.levels.iter().all(Option::is_none)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TextBody {
    pub body: BodyProps,
    #[serde(skip_serializing_if = "ListStyle::is_empty")]
    pub list_style: ListStyle,
    pub paragraphs: Vec<Paragraph>,
}

impl TextBody {
    pub fn from_text(text: &str) -> Self {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        TextBody { paragraphs: text.split('\n').map(Paragraph::new).collect(), ..Default::default() }
    }
    /// Plain text with `\n` between paragraphs.
    pub fn text(&self) -> String {
        self.paragraphs.iter().map(Paragraph::text).collect::<Vec<_>>().join("\n")
    }
    pub fn is_empty(&self) -> bool {
        self.paragraphs.iter().all(Paragraph::is_empty)
    }
    /// Total characters, counting one separator between paragraphs.
    pub fn char_len(&self) -> usize {
        let n: usize = self.paragraphs.iter().map(Paragraph::char_len).sum();
        n + self.paragraphs.len().saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deckcraft_color::Rgba;

    #[test]
    fn alternate_language_and_height_cascade_without_overwriting_explicit_values() {
        let parent = RunProps { alt_lang: Some("ja-JP".into()), normalize_height: Some(true), ..Default::default() };
        let mut inherited = RunProps::default();
        inherited.inherit(&parent);
        assert_eq!(inherited, parent);
        let mut own = RunProps { alt_lang: Some("de-DE".into()), normalize_height: Some(false), ..Default::default() };
        let before = own.clone();
        own.inherit(&parent);
        assert_eq!(own, before);
        let mut absent = RunProps::default();
        absent.inherit(&RunProps::default());
        assert_eq!(absent, RunProps::default());
    }

    #[test]
    fn alternate_language_and_height_json_defaults_and_roundtrip() {
        let old: RunProps = serde_json::from_str(r#"{"lang":"en-US"}"#).expect("older run properties");
        assert_eq!(old.alt_lang, None);
        assert_eq!(old.normalize_height, None);
        for normalize_height in [None, Some(false), Some(true)] {
            let props = RunProps { alt_lang: Some("ja-JP".into()), normalize_height, ..Default::default() };
            let json = serde_json::to_string(&props).expect("serialize");
            assert_eq!(serde_json::from_str::<RunProps>(&json).expect("deserialize"), props);
        }
    }

    #[test]
    fn list_style_default_round_trips_and_old_json_loads() {
        let ls = ListStyle {
            default: Some(Box::new(LevelStyle { para: ParaProps { align: Some(Align::Center), ..Default::default() }, ..Default::default() })),
            ..Default::default()
        };
        assert!(!ls.is_empty());
        let json = serde_json::to_string(&ls).expect("serialize");
        assert_eq!(serde_json::from_str::<ListStyle>(&json).expect("deserialize"), ls);
        let old: ListStyle = serde_json::from_str(r#"{"levels":[null]}"#).expect("old json");
        assert_eq!(old.default, None);
        assert!(!serde_json::to_string(&old).expect("serialize").contains("default"));
    }

    fn all_text_effects() -> RunProps {
        let shadow = crate::style::Shadow {
            color: ColorRef::rgb(Rgba::BLACK),
            blur: 3.0,
            dist: 2.0,
            dir: 45.0,
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: String::new(),
            rotate_with_shape: false,
        };
        RunProps {
            effects_own: Some(true),
            shadow: Some(shadow.clone()),
            inner_shadow: Some(crate::style::Shadow { inner: true, ..shadow }),
            glow: Some(crate::style::Glow { color: ColorRef::rgb(Rgba::BLACK), radius: 5.0 }),
            reflection: Some(crate::style::Reflection { blur: 1.0, start_alpha: 0.5, end_alpha: 0.0, end_pos: 0.5, dist: 0.0, ..Default::default() }),
            soft_edge: Some(2.0),
            ..Default::default()
        }
    }

    #[test]
    fn own_empty_effect_list_blocks_all_parent_effects() {
        let parent = RunProps { bold: Some(true), ..all_text_effects() };
        let mut own = RunProps { effects_own: Some(true), ..Default::default() };
        own.inherit(&parent);
        assert_eq!(own, RunProps { effects_own: Some(true), bold: Some(true), ..Default::default() });
    }

    #[test]
    fn own_glow_list_does_not_merge_parent_effects() {
        let parent = all_text_effects();
        let mut own = RunProps { effects_own: Some(true), glow: parent.glow.clone(), ..Default::default() };
        let expected = own.clone();
        own.inherit(&parent);
        assert_eq!(own, expected);
    }

    #[test]
    fn inherited_effect_list_blocks_more_distant_effects() {
        for parent in [RunProps { effects_own: Some(true), ..Default::default() }, all_text_effects()] {
            let mut run = RunProps::default();
            run.inherit(&parent);
            assert_eq!(run, parent);
            let inherited = run.clone();
            run.inherit(&all_text_effects());
            assert_eq!(run, inherited);
        }
    }

    #[test]
    fn effects_without_an_owned_list_keep_field_inheritance() {
        let parent = all_text_effects();
        for effects_own in [None, Some(false)] {
            let mut run = RunProps { effects_own, soft_edge: Some(7.0), ..Default::default() };
            run.inherit(&parent);
            assert_eq!(run, RunProps { effects_own: Some(true), soft_edge: Some(7.0), ..parent.clone() });
        }
    }

    #[test]
    fn underline_fill_follow_text_and_colour_are_one_choice() {
        let red = ColorRef::rgb(Rgba::rgb(255, 0, 0));
        let parent = RunProps { underline_color: Some(red.clone()), ..Default::default() };
        let mut follows = RunProps { underline_fill_follows_text: Some(true), ..Default::default() };
        follows.inherit(&parent);
        assert_eq!(follows.underline_color, None);
        let parent = RunProps { underline_fill_follows_text: Some(true), ..Default::default() };
        let mut own = RunProps { underline_color: Some(red.clone()), ..Default::default() };
        own.inherit(&parent);
        assert_eq!((own.underline_color, own.underline_fill_follows_text), (Some(red), None));
        let mut plain = RunProps::default();
        plain.inherit(&parent);
        assert_eq!(plain.underline_fill_follows_text, Some(true));
    }

    #[test]
    fn underline_fill_inherits_and_any_explicit_choice_suppresses_it() {
        let gradient = Fill::Gradient(crate::style::Gradient {
            stops: vec![crate::style::GradientStop { pos: 0.0, color: ColorRef::rgb(Rgba::rgb(1, 2, 3)) }],
            shape: crate::style::GradientShape::Linear { angle: 0.0, scaled: false },
            flip: None,
            rotate_with_shape: true,
            tile: [0.0; 4],
        });
        let parent = RunProps { underline_fill: Some(gradient.clone()), ..Default::default() };
        let mut inherited = RunProps::default();
        inherited.inherit(&parent);
        assert_eq!(inherited.underline_fill, Some(gradient.clone()));
        for own in [
            RunProps { underline_fill: Some(Fill::None), ..Default::default() },
            RunProps { underline_color: Some(ColorRef::rgb(Rgba::rgb(1, 2, 3))), ..Default::default() },
            RunProps { underline_fill_follows_text: Some(true), ..Default::default() },
        ] {
            let mut props = own.clone();
            props.inherit(&parent);
            assert_eq!(props, own);
        }
        let mut plain = RunProps::default();
        plain.inherit(&RunProps::default());
        assert_eq!(plain.underline_fill, None);
    }

    #[test]
    fn underline_fill_is_absent_from_older_native_files() {
        let mut old = serde_json::to_value(RunProps::default()).expect("encode");
        let old = old.as_object_mut().expect("object");
        old.remove("underlineFill");
        old.insert("underlineColor".into(), serde_json::json!({"base": {"kind": "rgb", "rgb": {"r": 1, "g": 2, "b": 3, "a": 255}}, "mods": []}));
        let text = serde_json::to_string(&serde_json::Value::Object(old.clone())).expect("text");
        let props: RunProps = serde_json::from_str(&text).expect(&text);
        assert_eq!(props.underline_fill, None);
        assert!(props.underline_color.is_some());
        assert!(!old.contains_key("underlineFill"));
    }

    #[test]
    fn alternate_language_inherits_and_native_input_is_bounded() {
        let mut child = RunProps::default();
        child.inherit(&RunProps { lang: Some("en-US".into()), alt_lang: Some("fr-FR".into()), ..Default::default() });
        assert_eq!(child.lang.as_deref(), Some("en-US"));
        assert_eq!(child.alt_lang.as_deref(), Some("fr-FR"));

        let oversized = "x".repeat(300);
        let json = serde_json::json!({"altLang": oversized});
        let props: RunProps = serde_json::from_value(json).expect("run props");
        assert_eq!(props.alt_lang.as_deref().map(str::len), Some(256));
        assert_eq!(serde_json::from_value::<RunProps>(serde_json::json!({})).expect("old run props"), RunProps::default());
    }

    #[test]
    fn explicit_bullet_follow_text_resets_block_inheritance() {
        let parent = ParaProps {
            bullet_font: Some("Inter".into()),
            bullet_color: Some(ColorRef::rgb(Rgba::rgb(0, 0, 0))),
            bullet_size: Some(2.0),
            ..Default::default()
        };
        let mut child = ParaProps {
            bullet_font_follow_text: Some(true),
            bullet_color_follow_text: Some(true),
            bullet_size_follow_text: Some(true),
            ..Default::default()
        };

        child.inherit(&parent);

        assert_eq!(child.bullet_font, None);
        assert_eq!(child.bullet_color, None);
        assert_eq!(child.bullet_size, None);

        let mut inherited_reset = ParaProps::default();
        inherited_reset.inherit(&ParaProps {
            bullet_font_follow_text: Some(true),
            bullet_color_follow_text: Some(true),
            bullet_size_follow_text: Some(true),
            ..Default::default()
        });
        assert_eq!(inherited_reset.bullet_font_follow_text, Some(true));
        assert_eq!(inherited_reset.bullet_color_follow_text, Some(true));
        assert_eq!(inherited_reset.bullet_size_follow_text, Some(true));

        let mut explicit_false = ParaProps {
            bullet_font_follow_text: Some(false),
            bullet_color_follow_text: Some(false),
            bullet_size_follow_text: Some(false),
            ..Default::default()
        };
        explicit_false.inherit(&parent);
        assert_eq!(explicit_false.bullet_font, parent.bullet_font);
        assert_eq!(explicit_false.bullet_color, parent.bullet_color);
        assert_eq!(explicit_false.bullet_size, parent.bullet_size);
    }
}

#[cfg(test)]
mod font_attrs_tests {
    use super::*;

    fn hints() -> FontAttrs {
        FontAttrs { panose: Some("020b0603020202020204".into()), pitch_family: Some(34), charset: Some(2) }
    }

    #[test]
    fn run_font_hints_inherit_with_each_typeface() {
        let parent = RunProps {
            font: Some("Parent Latin".into()),
            font_ea: Some("Parent EA".into()),
            font_cs: Some("Parent CS".into()),
            font_sym: Some("Parent Symbol".into()),
            font_attrs: Some(Box::new(RunFontAttrs { latin: Some(hints()), ea: Some(hints()), cs: Some(hints()), sym: Some(hints()) })),
            ..Default::default()
        };
        let mut inherited = RunProps::default();
        inherited.inherit(&parent);
        assert_eq!(inherited, parent);
        for slot in 0..4 {
            for own_hints in [None, Some(FontAttrs { charset: Some(0), ..Default::default() })] {
                let mut child = RunProps::default();
                let face = match slot {
                    0 => &mut child.font,
                    1 => &mut child.font_ea,
                    2 => &mut child.font_cs,
                    _ => &mut child.font_sym,
                };
                *face = Some("Child".into());
                let a = child.font_attrs.get_or_insert_with(Default::default);
                let attrs = match slot {
                    0 => &mut a.latin,
                    1 => &mut a.ea,
                    2 => &mut a.cs,
                    _ => &mut a.sym,
                };
                *attrs = own_hints.clone();
                child.inherit(&parent);
                let a = child.font_attrs.as_ref().unwrap();
                let slots = [&a.latin, &a.ea, &a.cs, &a.sym];
                for (i, attrs) in slots.into_iter().enumerate() {
                    assert_eq!(*attrs, if i == slot { own_hints.clone() } else { Some(hints()) });
                }
            }
        }
        // Per-slot choices are independent within the shared allocation.
        let mut mixed = RunProps { font: Some("Child".into()), ..Default::default() };
        mixed.inherit(&parent);
        let a = mixed.font_attrs.as_ref().unwrap();
        assert_eq!(a.latin, None);
        assert_eq!(a.ea, Some(hints()));
        assert_eq!(a.cs, Some(hints()));
        assert_eq!(a.sym, Some(hints()));
        let mut no_hints = parent.clone();
        no_hints.font_attrs = None;
        let mut orphan = RunProps { font_attrs: parent.font_attrs.clone(), ..Default::default() };
        orphan.inherit(&no_hints);
        assert_eq!(orphan.font_attrs, Some(Box::default()));
    }

    #[test]
    fn bullet_font_hints_inherit_with_the_typeface() {
        let parent = ParaProps { bullet_font: Some("Parent".into()), bullet_font_attrs: Some(hints()), ..Default::default() };
        let mut child = ParaProps::default();
        child.inherit(&parent);
        assert_eq!(child, parent);
        let mut explicit = ParaProps { bullet_font: Some("Parent".into()), ..Default::default() };
        explicit.inherit(&parent);
        assert_eq!(explicit.bullet_font_attrs, None);
        explicit.bullet_font_attrs = Some(hints());
        let before = explicit.clone();
        explicit.inherit(&parent);
        assert_eq!(explicit, before);
        let mut follow = ParaProps { bullet_font_follow_text: Some(true), ..Default::default() };
        follow.inherit(&parent);
        assert_eq!(follow.bullet_font, None);
        assert_eq!(follow.bullet_font_attrs, None);
    }
}
