//! The DeckCraft document model.
//!
//! A [`Presentation`] has slide masters (each with a theme and layouts) and slides. Each slide
//! uses a layout; placeholders on a slide inherit position, formatting and text styles from the
//! matching placeholder on its layout and master ([`resolve`]). Slides and masters sit behind
//! `Arc`s so an undo snapshot of the whole deck costs one clone of the slide list.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod anim;
pub mod bidi;
pub mod brand;
pub mod chart;
pub mod defaults;
pub mod edit;
pub mod numfmt;
pub mod pattern;
pub mod resolve;
pub mod style;
pub mod table;
pub mod text;
pub mod theme;
mod trendline;
pub mod words;

use std::sync::Arc;

pub use deckcraft_color::{ColorScheme, ColorTransform, Rgba, SchemeSlot};
pub use deckcraft_geom::{Rect, Size, Xfrm};
use serde::{Deserialize, Serialize};

pub use anim::{AnimClass, AnimStart, Animation, Transition};
pub use bidi::{first_strong_is_rtl, is_rtl_script};
pub use chart::Chart;
pub use style::{ColorBase, ColorRef, Effects, Fill, Line, ShapeStyle};
pub use table::{Cell, Table};
pub use text::{Paragraph, Run, RunProps, TextBody};
pub use theme::Theme;

pub(crate) fn yes() -> bool {
    true
}

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u32);
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", self.0)
            }
        }
    };
}
id_type!(SlideId);
id_type!(ShapeId);
id_type!(LayoutId);
id_type!(MasterId);
id_type!(MediaId);

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("no slide {0}")]
    NoSlide(String),
    #[error("no shape {0}")]
    NoShape(ShapeId),
    #[error("no layout {0}")]
    NoLayout(LayoutId),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, ModelError>;

/// Placeholder types.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PhType {
    Title,
    CtrTitle,
    SubTitle,
    #[default]
    Body,
    Obj,
    Chart,
    Table,
    ClipArt,
    Diagram,
    Media,
    Picture,
    Date,
    Footer,
    SlideNum,
    Header,
    SlideImage,
}

impl PhType {
    pub fn xml(self) -> &'static str {
        match self {
            PhType::Title => "title",
            PhType::CtrTitle => "ctrTitle",
            PhType::SubTitle => "subTitle",
            PhType::Body => "body",
            PhType::Obj => "obj",
            PhType::Chart => "chart",
            PhType::Table => "tbl",
            PhType::ClipArt => "clipArt",
            PhType::Diagram => "dgm",
            PhType::Media => "media",
            PhType::Picture => "pic",
            PhType::Date => "dt",
            PhType::Footer => "ftr",
            PhType::SlideNum => "sldNum",
            PhType::Header => "hdr",
            PhType::SlideImage => "sldImg",
        }
    }
    pub fn from_xml(s: &str) -> Self {
        match s {
            "title" => PhType::Title,
            "ctrTitle" => PhType::CtrTitle,
            "subTitle" => PhType::SubTitle,
            "obj" => PhType::Obj,
            "chart" => PhType::Chart,
            "tbl" => PhType::Table,
            "clipArt" => PhType::ClipArt,
            "dgm" => PhType::Diagram,
            "media" => PhType::Media,
            "pic" => PhType::Picture,
            "dt" => PhType::Date,
            "ftr" => PhType::Footer,
            "sldNum" => PhType::SlideNum,
            "hdr" => PhType::Header,
            "sldImg" => PhType::SlideImage,
            _ => PhType::Body,
        }
    }
    pub fn is_title(self) -> bool {
        matches!(self, PhType::Title | PhType::CtrTitle)
    }
    /// The prompt shown in an empty placeholder in Normal view.
    pub fn prompt(self) -> &'static str {
        match self {
            PhType::Title | PhType::CtrTitle => "Click to add title",
            PhType::SubTitle => "Click to add subtitle",
            PhType::Body | PhType::Obj => "Click to add text",
            PhType::Chart => "Click icon to add chart",
            PhType::Table => "Click icon to add table",
            PhType::Diagram => "Click icon to add SmartArt graphic",
            PhType::Media => "Click icon to add media",
            PhType::Picture | PhType::ClipArt => "Click icon to add picture",
            PhType::Date => "Date",
            PhType::Footer => "Footer",
            PhType::SlideNum => "‹#›",
            PhType::Header => "Header",
            PhType::SlideImage => "",
        }
    }
    /// Footer-row placeholders are not shown on slides unless the deck turns them on.
    pub fn is_footer_kind(self) -> bool {
        matches!(self, PhType::Date | PhType::Footer | PhType::SlideNum | PhType::Header)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Placeholder {
    pub kind: PhType,
    pub idx: u32,
    /// `vert` orientation flag.
    pub vertical: bool,
    /// `quarter`, `half`, `full` size hint.
    pub size: Option<String>,
    pub has_custom_prompt: bool,
}

/// Shape geometry: a preset name with adjust values, or a custom path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Geom {
    Preset {
        name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        adj: Vec<f64>,
    },
    /// Custom geometry: sub-paths in their own coordinate space (w, h) scaled to the shape.
    #[serde(rename_all = "camelCase")]
    Custom {
        paths: Vec<CustomPath>,
        /// Text rectangle (`a:rect`) as fractions of the shape box: left, top, right, bottom.
        /// `None` is the whole box.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text_rect: Option<[f64; 4]>,
        /// Connection sites (`a:cxnLst`), in file order: connectors refer to them by index.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sites: Vec<CustomSite>,
    },
}

impl Default for Geom {
    fn default() -> Self {
        Geom::Preset { name: "rect".into(), adj: vec![] }
    }
}

impl Geom {
    pub fn preset(name: &str) -> Self {
        Geom::Preset { name: name.into(), adj: vec![] }
    }
    /// Custom geometry from paths alone: text in the whole box, no connection sites.
    pub fn custom(paths: Vec<CustomPath>) -> Self {
        Geom::Custom { paths, text_rect: None, sites: vec![] }
    }
    pub fn preset_name(&self) -> Option<&str> {
        match self {
            Geom::Preset { name, .. } => Some(name),
            Geom::Custom { .. } => None,
        }
    }
}

/// Original custom geometry and a semantic fingerprint of the evaluated model geometry.
/// Shape transforms are deliberately excluded: resizing must retain symbolic formulas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomGeometrySource {
    pub xml: String,
    pub fingerprint: u64,
}

/// Original shape effect DAG (ECMA-376 Part 1 §20.1.8), retained without interpretation.
/// The effects snapshot limits reuse to shapes whose modelled effects are unchanged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectGraphSource {
    pub xml: String,
    pub effects: Option<Effects>,
}

/// FNV-1a over the serialized geometry, including paths, text rectangle and connection sites.
/// Streaming avoids allocating a second copy of potentially large custom paths.
pub fn geometry_fingerprint(geom: &Geom) -> Option<u64> {
    struct Fingerprint(u64);
    impl std::io::Write for Fingerprint {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            for b in bytes {
                self.0 ^= u64::from(*b);
                self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut fingerprint = Fingerprint(0xcbf2_9ce4_8422_2325);
    serde_json::to_writer(&mut fingerprint, geom).ok()?;
    Some(fingerprint.0)
}

/// One sub-path of a custom geometry: SVG-like commands in path units.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CustomPath {
    pub w: f64,
    pub h: f64,
    /// `M x y`, `L x y`, `C x1 y1 x2 y2 x y`, `Q x1 y1 x y`, `Z`.
    pub d: String,
    pub fill: deckcraft_geom::preset::FillMode,
    pub stroke: bool,
}

impl Default for CustomPath {
    fn default() -> Self {
        CustomPath { w: 0.0, h: 0.0, d: String::new(), fill: deckcraft_geom::preset::FillMode::Norm, stroke: true }
    }
}

/// A connection site of a custom geometry (`a:cxn`): a point as fractions of the shape box
/// (0..1, may lie outside) and the direction a connector leaves it, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CustomSite {
    pub x: f64,
    pub y: f64,
    pub ang: f64,
}

/// Embedded audio or video on a slide.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaClip {
    pub media: MediaId,
    pub video: bool,
    /// Poster frame image.
    pub poster: Option<MediaId>,
    /// Crop of the picture (left, top, right, bottom as fractions), PowerPoint's `srcRect` on the video.
    pub crop: [f64; 4],
    pub trim_start_ms: u32,
    pub trim_end_ms: u32,
    pub fade_in_ms: u32,
    pub fade_out_ms: u32,
    /// 0–1.
    pub volume: f64,
    pub autoplay: bool,
    pub loop_play: bool,
    pub rewind: bool,
    pub play_across_slides: bool,
    /// Playback stops when the show moves to another slide (`onNext`/`onPrev` end conditions on the
    /// media timing node, ECMA-376 Part 1 §19.5.36).
    pub end_on_slide_change: bool,
    pub hide_while_not_playing: bool,
    pub full_screen: bool,
    /// Bookmarks (name, ms).
    pub bookmarks: Vec<(String, u32)>,
    /// Probed length in ms (0 = unknown).
    pub duration_ms: u32,
    /// Probed picture size of a video in pixels (0 = unknown).
    pub width: u32,
    pub height: u32,
}

impl MediaClip {
    /// Whether the clip's frame (an audio icon, or a video's poster) stays out of the
    /// show picture. `playing` is true while the voice exists and has not ended.
    /// Audio with "Hide During Show" set stays hidden even while it plays; video with
    /// "Hide While Not Playing" set shows its frame while it plays.
    pub fn hidden_during_show(&self, playing: bool) -> bool {
        self.hide_while_not_playing && (!self.video || !playing)
    }
}

/// One ink stroke (Draw tab): points in slide coordinates with pressure (`0..=1`,
/// where `1` is [`InkStroke::width`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InkStroke {
    pub points: Vec<(f64, f64, f32)>,
    pub color: Rgba,
    pub width: f64,
    pub highlighter: bool,
}

/// True when every sample is the placeholder `0.5` written before a device reported pressure.
/// Those strokes were drawn at [`InkStroke::width`] and still are.
pub fn ink_pressure_is_legacy(points: &[(f64, f64, f32)]) -> bool {
    !points.is_empty() && points.iter().all(|p| (p.2 - 0.5).abs() <= 1.0e-3)
}

/// Width of one ink sample. `pressure` of `1` is the pen width. A legacy flat stroke
/// (`legacy`) draws at the pen width. A missing reading draws at the pen width too.
/// A light touch stays visible (at least 8% of the pen).
pub fn ink_sample_width(pen: f64, pressure: f32, legacy: bool) -> f64 {
    let pen = if pen.is_finite() { pen.abs() } else { 0.0 };
    if legacy {
        return pen;
    }
    let p = if pressure.is_finite() { pressure.clamp(0.08, 1.0) } else { 1.0 };
    pen * f64::from(p)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum ShapeKind {
    /// An autoshape or text box.
    Shape,
    Picture {
        fill: style::PictureFill,
    },
    Group {
        children: Vec<Shape>,
        /// Child coordinate space.
        child: Xfrm,
    },
    Connector {
        start: Option<(ShapeId, u32)>,
        end: Option<(ShapeId, u32)>,
    },
    Table(Table),
    Chart(Box<Chart>),
    Media(MediaClip),
    Ink {
        strokes: Vec<InkStroke>,
    },
    /// A 3-D model (`p:contentPart` with a `model3d` relationship, usually a `.glb`).
    /// `poster` is the fallback picture an `mc:AlternateContent` choice carried for older readers.
    Model3d {
        media: MediaId,
        #[serde(default)]
        poster: Option<MediaId>,
    },
    /// Something we read but don't model (SmartArt without fallback, OLE…): its XML is kept and its
    /// fallback picture, if any, is shown.
    Opaque {
        xml: String,
        preview: Option<MediaId>,
        label: String,
        /// The parts its XML points to (SmartArt data, an OLE embedding…), so a save writes them
        /// back: (relationship id used in `xml`, relationship type, the part as a media item).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        parts: Vec<(String, String, MediaId)>,
        /// External relationships its XML points to (a linked OLE object's source file), so a save
        /// re-creates them with `TargetMode="External"`: (relationship id used in `xml`,
        /// relationship type, target as written). Nothing is fetched.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        external: Vec<(String, String, String)>,
    },
}

/// DrawingML restrictions retained independently of the editor's full Lock setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LockFlags {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_grp: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_ungrp: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_select: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_rot: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_change_aspect: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_move: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_resize: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_edit_points: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_adjust_handles: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_change_arrowheads: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_change_shape_type: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_text_edit: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_crop: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_drilldown: bool,
}

impl LockFlags {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Shape {
    pub id: ShapeId,
    pub name: String,
    /// `None`: placeholder inheriting its box from the layout/master.
    pub xfrm: Option<Xfrm>,
    pub kind: ShapeKind,
    pub geom: Geom,
    /// Original DrawingML custom geometry, reusable only while `geom` matches its fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_geometry_source: Option<CustomGeometrySource>,
    pub ph: Option<Placeholder>,
    /// `None`: inherited (placeholder chain or style); `Some(Fill::None)`: no fill.
    pub fill: Option<Fill>,
    pub line: Option<Line>,
    pub effects: Option<Effects>,
    /// Kept relationship-free `effectDag`; effect edits supersede this source on export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_graph_source: Option<EffectGraphSource>,
    pub style: Option<ShapeStyle>,
    pub text: Option<TextBody>,
    pub hidden: bool,
    pub locked: bool,
    #[serde(default, skip_serializing_if = "LockFlags::is_empty")]
    pub lock_flags: LockFlags,
    /// Text box (`txBox="1"`): no fill, autosize, wrap off by default.
    pub text_box: bool,
    /// Alt text.
    pub descr: String,
    pub title: String,
    pub decorative: bool,
    pub click: Option<text::Hyperlink>,
    pub hover: Option<text::Hyperlink>,
    /// Add-in tags (`p:custDataLst` → `ppt/tags/tagN.xml`): name/value pairs kept for round trip.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<(String, String)>,
    /// Unmodelled XML kept for round-trip (extension lists etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_ext: Option<String>,
    /// The object's identity id (`a16:creationId`, a GUID kept as read): modern comments anchor to
    /// it. A copy has none (no two objects share one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creation_id: Option<String>,
    /// A table frame's modification id (`p14:modId`), kept as read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mod_id: Option<String>,
    /// Shape properties' extension list children (`a:spPr/a:extLst`), e.g. PowerPoint's remembered
    /// fill/line, kept for round trip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sp_pr_ext: Option<String>,
    /// On a SmartArt group: the diagram's text outline, from which its shapes are regenerated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagram: Option<Diagram>,
    /// On a picture: it is a zoom (Insert ▸ Zoom). The picture and its click link are what the
    /// show uses; this says how to save it as PowerPoint's own zoom object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zoom: Option<Zoom>,
    /// On ink read from an InkML part (`p:contentPart`): that part, written back while the strokes
    /// are unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ink_source: Option<InkSource>,
    /// On a 3-D model read from a graphic frame (`a:graphicData` of the 2017 model3d kind): its
    /// `am3d:model3d` element as read, written back with the shape's current frame.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model3d_frame: Option<Model3dFrame>,
    /// `p:nvPr/@userDrawn` (ECMA-376 Part 1 §19.3.1.33): the user drew this shape on a layout or
    /// master, so re-applying the layout keeps it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub user_drawn: bool,
    /// Photo album membership (`p:nvPr/@isPhoto`, ECMA-376 Part 1 §19.3.1.33).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_photo: Option<bool>,
    /// `bwMode` of the shape's `spPr` / `grpSpPr` (ST_BlackWhiteMode, §20.1.10.10): how it shows in
    /// grayscale and black-and-white, as read. Only the schema's tokens; see [`BW_MODES`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bw_mode: Option<String>,
    /// On a picture: `p:cNvPicPr/@preferRelativeResize` (ECMA-376 Part 1 §19.3.1.11), whether
    /// resizing is relative to the picture's original size. `None`: not written. Kept as read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefer_relative_resize: Option<bool>,
    /// A sound attached to the shape (`p:nvPr/a:wavAudioFile`, ECMA-376 Part 1 §20.1.3.6), kept
    /// for round trip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wav_sound: Option<WavSound>,
}

/// An embedded WAV sound on a shape (`a:wavAudioFile`): the sound part, its display name and the
/// optional `builtIn` flag, as read.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WavSound {
    pub media: MediaId,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub built_in: Option<bool>,
}

/// The ST_BlackWhiteMode tokens (ECMA-376 Part 1 §20.1.10.10).
pub const BW_MODES: [&str; 11] = ["clr", "auto", "gray", "ltGray", "invGray", "grayWhite", "blackGray", "blackWhite", "black", "white", "hidden"];

/// `token` if it is an ST_BlackWhiteMode value.
pub fn bw_mode(token: &str) -> Option<&'static str> {
    BW_MODES.iter().find(|m| **m == token).copied()
}

/// Which zoom a picture is ([MS-PPTX] slide, section and summary zoom).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ZoomKind {
    #[default]
    Slide,
    Section,
    Summary,
}

/// A zoom object as PowerPoint saves it. Return to Zoom is the picture's click link
/// [`text::Hyperlink::zoom_return`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Zoom {
    pub kind: ZoomKind,
    /// The slide shown: a slide zoom's slide, or the first slide of a section or summary zoom's
    /// section.
    pub target: SlideId,
    /// Zoom transition duration (`transitionDur`), in milliseconds.
    pub transition_ms: u32,
    /// The other zoom properties (`zmPr`: `id`, `imageType`, `showBg`…), as read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attrs: Vec<(String, String)>,
}

impl Zoom {
    /// Whether the zoom shows its target slide as it is now. A picture the user chose for it
    /// (`imageType="cover"`) stays as it is; the default (`preview`, or no attribute) follows
    /// the slide.
    pub fn live(&self) -> bool {
        !self.attrs.iter().any(|(k, v)| k == "imageType" && v == "cover")
    }

    /// Whether the tile shows the target slide's background (`showBg`, default on). Zoom
    /// Background on (`showBg="0"`) leaves it out, so the slide the zoom sits on shows through.
    pub fn show_background(&self) -> bool {
        !self.attrs.iter().any(|(k, v)| k == "showBg" && (v == "0" || v == "false"))
    }

    /// Sets (`Some`) or removes (`None`) one `zmPr` attribute, keeping the others in order.
    pub fn set_attr(&mut self, key: &str, value: Option<&str>) {
        match (self.attrs.iter().position(|(k, _)| k == key), value) {
            (Some(i), Some(v)) => {
                if let Some(e) = self.attrs.get_mut(i) {
                    e.1 = v.to_string();
                }
            }
            (Some(i), None) => {
                self.attrs.remove(i);
            }
            (None, Some(v)) => self.attrs.push((key.to_string(), v.to_string())),
            (None, None) => {}
        }
    }
}

/// The InkML part an ink shape was read from, kept as a media item, and the fingerprint
/// ([`ink_fingerprint`]) of the strokes read from it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct InkSource {
    pub media: MediaId,
    pub fingerprint: u64,
}

/// A 3-D model's `am3d:model3d` element ([MS-ODRAWXML]) kept from a graphic frame: camera,
/// rotation, lights and PowerPoint's pre-rendered view, which DeckCraft does not model.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Model3dFrame {
    /// The element's XML as read.
    pub xml: String,
    /// The parts it points to: (relationship id used in `xml`, relationship type, the part).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<(String, String, MediaId)>,
}

/// A fingerprint of ink strokes (FNV-1a over their values), to tell whether they changed.
pub fn ink_fingerprint(strokes: &[InkStroke]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: u64| {
        for b in v.to_le_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for s in strokes {
        eat(s.points.len() as u64);
        for p in &s.points {
            eat(p.0.to_bits());
            eat(p.1.to_bits());
            eat(u64::from(p.2.to_bits()));
        }
        eat(u64::from(u32::from_le_bytes([s.color.r, s.color.g, s.color.b, s.color.a])));
        eat(s.width.to_bits());
        eat(u64::from(s.highlighter));
    }
    h
}

/// A SmartArt diagram's data: its layout and its outline of nodes (the Text Pane).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Diagram {
    /// The layout: list, blockList, hBulletList, process, chevron, verticalProcess, stepUp, cycle,
    /// blockCycle, radial, hierarchy, pyramid, invertedPyramid, matrix or titledMatrix.
    pub kind: String,
    pub nodes: Vec<DiagramNode>,
    /// SmartArt Style: `flat` (default), `subtle`, `intense` or `outline`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// Change Colors: `colorful` (default: each shape its own accent) or `accent1`…`accent6`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub colors: String,
    /// The group's shapes are the file's drawing, not generated from `nodes`: text typed into them
    /// isn't mapped back to nodes (the first outline edit regenerates them).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
    /// PowerPoint's layout id (`layoutDef@uniqueId`) the diagram came with.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub layout_id: String,
    /// The file's own layout, quick style and colour definitions, written back unchanged while the
    /// layout isn't switched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout_xml: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style_xml: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors_xml: Option<String>,
    /// The file's own data part (`dgm:dataModel`), written back in place of one generated from
    /// `nodes` while the graphic is unedited and its outline is still the one this XML holds: it
    /// carries what the outline doesn't model (node text and shape formatting, hyperlinks).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_xml: Option<String>,
    /// The relationships of `data_xml`, under the ids its XML uses.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub data_rels: Vec<DiagramRel>,
}

/// One relationship of a SmartArt graphic's kept data part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramRel {
    /// The id the data part's XML uses (`r:embed`, `r:id`, `r:link`).
    pub id: String,
    /// The full relationship type URI.
    pub rel_type: String,
    pub target: DiagramRelTarget,
}

/// What a kept SmartArt data part relationship reaches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DiagramRelTarget {
    /// A part of the package (a node picture), kept as a media item.
    Media { media: MediaId },
    /// An external target (a web link, a linked picture), never fetched.
    External { url: String },
    /// A slide of this presentation (a slide-jump hyperlink).
    Slide { slide: SlideId },
}

/// One line of the Text Pane: its text and outline level (0 = top level).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DiagramNode {
    pub text: String,
    pub level: u8,
    /// The picture shown in the node's picture placeholder (picture layouts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<MediaId>,
    /// An assistant (organisation charts): drawn beside its parent, off the row of its siblings.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub assistant: bool,
    /// The job title under the name (Name and Title Organization Chart).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// The branch style of the node's `dgm:hierBranch` (`"std"`, `"init"`, `"hang"`, `"l"`, `"r"`),
    /// `None` when the file has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hier_branch: Option<String>,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            id: ShapeId(0),
            name: String::new(),
            xfrm: None,
            kind: ShapeKind::Shape,
            geom: Geom::default(),
            custom_geometry_source: None,
            ph: None,
            fill: None,
            line: None,
            effects: None,
            effect_graph_source: None,
            style: None,
            text: None,
            hidden: false,
            locked: false,
            lock_flags: LockFlags::default(),
            text_box: false,
            descr: String::new(),
            title: String::new(),
            decorative: false,
            click: None,
            hover: None,
            tags: vec![],
            raw_ext: None,
            creation_id: None,
            mod_id: None,
            sp_pr_ext: None,
            diagram: None,
            zoom: None,
            ink_source: None,
            model3d_frame: None,
            user_drawn: false,
            is_photo: None,
            bw_mode: None,
            prefer_relative_resize: None,
            wav_sound: None,
        }
    }
}

impl Shape {
    /// A stand-in shape for laying out one table cell's `body`: a table, so the cell's text takes
    /// the master's other-text style as PowerPoint's does.
    pub fn table_cell(body: text::TextBody) -> Shape {
        Shape { text: Some(body), kind: ShapeKind::Table(Table::default()), ..Default::default() }
    }
    pub fn is_placeholder(&self) -> bool {
        self.ph.is_some()
    }
    pub fn ph_type(&self) -> Option<PhType> {
        self.ph.as_ref().map(|p| p.kind)
    }
    pub fn is_group(&self) -> bool {
        matches!(self.kind, ShapeKind::Group { .. })
    }
    pub fn children(&self) -> &[Shape] {
        match &self.kind {
            ShapeKind::Group { children, .. } => children,
            _ => &[],
        }
    }
    /// Drop this shape's identity ids (its own, and a table's row and column ids), as on a copy:
    /// PowerPoint never shares one between two objects. Children are left alone.
    pub fn clear_identity(&mut self) {
        self.creation_id = None;
        self.mod_id = None;
        if let ShapeKind::Table(t) = &mut self.kind {
            t.col_ids.clear();
            for r in &mut t.rows {
                r.id = None;
            }
        }
    }
    pub fn children_mut(&mut self) -> Option<&mut Vec<Shape>> {
        match &mut self.kind {
            ShapeKind::Group { children, .. } => Some(children),
            _ => None,
        }
    }
    /// Is this a line-like shape (no area)?
    pub fn is_line(&self) -> bool {
        matches!(self.kind, ShapeKind::Connector { .. }) || self.geom.preset_name().is_some_and(deckcraft_geom::preset::is_line_like)
    }
    pub fn kind_name(&self) -> &'static str {
        match &self.kind {
            ShapeKind::Shape if self.ph.is_some() => "placeholder",
            ShapeKind::Shape if self.text_box => "textBox",
            ShapeKind::Shape => "shape",
            ShapeKind::Picture { .. } => "picture",
            ShapeKind::Group { .. } => "group",
            ShapeKind::Connector { .. } => "connector",
            ShapeKind::Table(_) => "table",
            ShapeKind::Chart(_) => "chart",
            ShapeKind::Media(m) if m.video => "video",
            ShapeKind::Media(_) => "audio",
            ShapeKind::Ink { .. } => "ink",
            ShapeKind::Model3d { .. } => "model",
            ShapeKind::Opaque { .. } => "object",
        }
    }
}

/// Walk shapes depth-first (groups included).
pub fn walk<'a>(shapes: &'a [Shape], f: &mut dyn FnMut(&'a Shape, usize)) {
    fn rec<'a>(shapes: &'a [Shape], depth: usize, f: &mut dyn FnMut(&'a Shape, usize)) {
        if depth > 64 {
            return;
        }
        for s in shapes {
            f(s, depth);
            rec(s.children(), depth + 1, f);
        }
    }
    rec(shapes, 0, f);
}

pub fn find_shape(shapes: &[Shape], id: ShapeId) -> Option<&Shape> {
    fn rec(shapes: &[Shape], id: ShapeId, depth: usize) -> Option<&Shape> {
        if depth > 64 {
            return None;
        }
        for s in shapes {
            if s.id == id {
                return Some(s);
            }
            if let Some(f) = rec(s.children(), id, depth + 1) {
                return Some(f);
            }
        }
        None
    }
    rec(shapes, id, 0)
}

pub fn find_shape_mut(shapes: &mut [Shape], id: ShapeId) -> Option<&mut Shape> {
    fn rec(shapes: &mut [Shape], id: ShapeId, depth: usize) -> Option<&mut Shape> {
        if depth > 64 {
            return None;
        }
        for s in shapes.iter_mut() {
            if s.id == id {
                return Some(s);
            }
            if let ShapeKind::Group { children, .. } = &mut s.kind
                && let Some(f) = rec(children, id, depth + 1)
            {
                return Some(f);
            }
        }
        None
    }
    rec(shapes, id, 0)
}

/// The list holding `id` among its siblings: the tree's top level, or a group's children.
pub fn sibling_list_mut(shapes: &mut Vec<Shape>, id: ShapeId) -> Option<&mut Vec<Shape>> {
    fn rec(shapes: &mut Vec<Shape>, id: ShapeId, depth: usize) -> Option<&mut Vec<Shape>> {
        if depth > 64 {
            return None;
        }
        if shapes.iter().any(|s| s.id == id) {
            return Some(shapes);
        }
        for s in shapes.iter_mut() {
            if let ShapeKind::Group { children, .. } = &mut s.kind
                && let Some(f) = rec(children, id, depth + 1)
            {
                return Some(f);
            }
        }
        None
    }
    rec(shapes, id, 0)
}

/// The group directly holding `id`: `Some(None)` for a top-level shape, `None` when absent.
pub fn parent_of(shapes: &[Shape], id: ShapeId) -> Option<Option<ShapeId>> {
    fn rec(shapes: &[Shape], parent: Option<ShapeId>, id: ShapeId, depth: usize) -> Option<Option<ShapeId>> {
        if depth > 64 {
            return None;
        }
        for s in shapes {
            if s.id == id {
                return Some(parent);
            }
            if let Some(f) = rec(s.children(), Some(s.id), id, depth + 1) {
                return Some(f);
            }
        }
        None
    }
    rec(shapes, None, id, 0)
}

/// Background of a slide, layout or master.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Background {
    Fill {
        fill: Fill,
        /// `p:bg/@bwMode` (ECMA-376 Part 1 §19.3.1.1, ST_BlackWhiteMode), as read; see [`bw_mode`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bw_mode: Option<String>,
        /// `p:bgPr/@shadeToTitle` (§19.3.1.2), as read; `None` when absent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shade_to_title: Option<bool>,
    },
    /// Theme background style reference (1001–1003) with a colour.
    Ref {
        idx: u32,
        color: ColorRef,
        /// `p:bg/@bwMode` (§19.3.1.1), as read; see [`bw_mode`].
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bw_mode: Option<String>,
    },
}

impl Background {
    /// A direct fill background with no black-and-white or shade-to-title settings.
    pub fn fill(fill: Fill) -> Self {
        Background::Fill { fill, bw_mode: None, shade_to_title: None }
    }
    /// A theme style reference background with no black-and-white setting.
    pub fn style_ref(idx: u32, color: ColorRef) -> Self {
        Background::Ref { idx, color, bw_mode: None }
    }
}

/// Imported comment author identity, independent of the display name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CommentAuthorIdentity {
    /// Modern author GUID, kept as read.
    pub id: Option<String>,
    /// Legacy source id; output may remap it consistently.
    pub legacy_id: Option<String>,
    pub user_id: Option<String>,
    pub provider_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Comment {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_identity: Option<CommentAuthorIdentity>,
    pub author: String,
    pub initials: String,
    pub text: String,
    /// ISO 8601.
    pub date: String,
    pub x: f64,
    pub y: f64,
    pub resolved: bool,
    pub replies: Vec<Comment>,
    /// The shape the comment is attached to.
    pub shape: Option<ShapeId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Slide {
    pub id: SlideId,
    pub layout: LayoutId,
    pub name: String,
    pub shapes: Vec<Shape>,
    pub background: Option<Background>,
    pub hidden: bool,
    pub show_master_shapes: bool,
    /// `p:sld/@showMasterPhAnim`: whether master placeholder shapes animate on this slide.
    /// Preserved independently of master shape visibility; playback does not yet use it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_master_placeholder_animations: Option<bool>,
    pub transition: Option<Transition>,
    pub animations: Vec<Animation>,
    /// Speaker notes.
    pub notes: TextBody,
    /// The notes page's own shapes besides the slide image and the body: header, footer and date
    /// placeholders with text, the slide number placeholder, and shapes added in Notes Page view.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes_shapes: Vec<Shape>,
    /// The notes page's own slide image position (`p:spPr/a:xfrm`, ECMA-376 Part 1 §19.3.1.37,
    /// §20.1.7.6); None inherits the notes master's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_image_xfrm: Option<Xfrm>,
    /// The notes page's own notes body position (`p:spPr/a:xfrm`, §19.3.1.37, §20.1.7.6); None
    /// inherits the notes master's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_body_xfrm: Option<Xfrm>,
    /// Whether the slide has an associated notes slide even if its text is empty.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_notes_slide: bool,
    pub comments: Vec<Comment>,
    /// `clrMapOvr`: a colour map replacing the layout's or master's (`bg1`→`dk1`…); None follows
    /// the layout.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_map: Option<Vec<(String, String)>>,
    /// Add-in tags (`p:custDataLst` → `ppt/tags/tagN.xml`): name/value pairs kept for round trip.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<(String, String)>,
    /// Unmodelled XML kept for round-trip (custom data).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_ext: Option<String>,
    /// The slide's identity id (`p14:creationId`, kept as read): modern comments anchor to it. A
    /// copy has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creation_id: Option<String>,
    /// The other extensions of the common slide data (`p:cSld/p:extLst`, ECMA-376 Part 1
    /// §19.3.1.16) kept verbatim, without the modelled `creation_id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csld_ext: Option<String>,
    /// The notes page's `p:cSld/p:extLst` extensions (its `p14:creationId` included), kept verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_csld_ext: Option<String>,
    /// The notes page's `p:notes/@showMasterSp` (ECMA-376 Part 1 §19.3.1.28), kept as read and
    /// independent of the slide's own `show_master_shapes`; None leaves it unwritten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_show_master_shapes: Option<bool>,
    /// The notes page's `p:notes/@showMasterPhAnim` (§19.3.1.28), kept as read and independent of
    /// the slide's own `show_master_placeholder_animations`; None leaves it unwritten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_show_master_placeholder_animations: Option<bool>,
    /// The notes page's own colour map (`p:notes/p:clrMapOvr/a:overrideClrMapping`, ECMA-376 Part 1
    /// §19.3.1.7); None follows the notes master.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_color_map: Option<Vec<(String, String)>>,
    /// The notes page's own background (`p:notes/p:cSld/p:bg`, §19.3.1.1); None follows the notes master.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_background: Option<Background>,
    /// The notes page's `p:cSld/@name` (§19.3.1.16); None when absent or empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_name: Option<String>,
}

impl Default for Slide {
    fn default() -> Self {
        Slide {
            id: SlideId(0),
            layout: LayoutId(0),
            name: String::new(),
            shapes: vec![],
            background: None,
            hidden: false,
            show_master_shapes: true,
            show_master_placeholder_animations: None,
            transition: None,
            animations: vec![],
            notes: TextBody::default(),
            notes_shapes: vec![],
            notes_image_xfrm: None,
            notes_body_xfrm: None,
            has_notes_slide: false,
            comments: vec![],
            color_map: None,
            tags: vec![],
            raw_ext: None,
            creation_id: None,
            csld_ext: None,
            notes_csld_ext: None,
            notes_show_master_shapes: None,
            notes_show_master_placeholder_animations: None,
            notes_color_map: None,
            notes_background: None,
            notes_name: None,
        }
    }
}

impl Slide {
    pub fn shape(&self, id: ShapeId) -> Option<&Shape> {
        find_shape(&self.shapes, id)
    }
    pub fn shape_mut(&mut self, id: ShapeId) -> Option<&mut Shape> {
        find_shape_mut(&mut self.shapes, id)
    }
    /// The slide's title text (first title placeholder), for thumbnails, outline and navigation.
    pub fn title(&self) -> String {
        self.shapes
            .iter()
            .find(|s| s.ph_type().is_some_and(PhType::is_title))
            .and_then(|s| s.text.as_ref())
            .map(|t| t.text().replace('\u{b}', " "))
            .unwrap_or_default()
    }
    pub fn notes_text(&self) -> String {
        self.notes.text()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LayoutType {
    Title,
    #[default]
    TitleAndContent,
    SectionHeader,
    TwoContent,
    Comparison,
    TitleOnly,
    Blank,
    ContentWithCaption,
    PictureWithCaption,
    TitleAndVerticalText,
    VerticalTitleAndText,
    Custom,
}

impl LayoutType {
    pub fn xml(self) -> &'static str {
        match self {
            LayoutType::Title => "title",
            LayoutType::TitleAndContent => "obj",
            LayoutType::SectionHeader => "secHead",
            LayoutType::TwoContent => "twoObj",
            LayoutType::Comparison => "twoTxTwoObj",
            LayoutType::TitleOnly => "titleOnly",
            LayoutType::Blank => "blank",
            LayoutType::ContentWithCaption => "objTx",
            LayoutType::PictureWithCaption => "picTx",
            LayoutType::TitleAndVerticalText => "vertTx",
            LayoutType::VerticalTitleAndText => "vertTitleAndTx",
            LayoutType::Custom => "cust",
        }
    }
    pub fn from_xml(s: &str) -> Self {
        match s {
            "title" => LayoutType::Title,
            "obj" | "tx" => LayoutType::TitleAndContent,
            "secHead" => LayoutType::SectionHeader,
            "twoObj" | "twoColTx" => LayoutType::TwoContent,
            "twoTxTwoObj" => LayoutType::Comparison,
            "titleOnly" => LayoutType::TitleOnly,
            "blank" => LayoutType::Blank,
            "objTx" => LayoutType::ContentWithCaption,
            "picTx" => LayoutType::PictureWithCaption,
            "vertTx" => LayoutType::TitleAndVerticalText,
            "vertTitleAndTx" => LayoutType::VerticalTitleAndText,
            _ => LayoutType::Custom,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Layout {
    pub id: LayoutId,
    pub name: String,
    pub kind: LayoutType,
    pub shapes: Vec<Shape>,
    pub background: Option<Background>,
    /// Transition inherited by slides without their own transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<anim::Transition>,
    /// `p:timing` (ECMA-376 Part 1 §19.3.1.48) kept verbatim: animations authored on this layout/master.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_timing: Option<String>,
    pub show_master_shapes: bool,
    /// `p:sldLayout/@showMasterPhAnim` (ECMA-376 Part 1 §19.3.1.39): None when the file left it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_master_placeholder_animations: Option<bool>,
    /// `p:sldLayout/@matchingName`, the name used to match layouts when a theme is applied; kept
    /// apart from the display name (`p:cSld/@name`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matching_name: Option<String>,
    pub preserve: bool,
    /// `clrMapOvr`: a colour map replacing the master's for this layout and the slides using it
    /// (dark "section" layouts map `bg1` to `dk1`); None follows the master.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_map: Option<Vec<(String, String)>>,
    /// `p:hf`: which header/footer placeholders this layout's Header & Footer settings show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_footer: Option<HeaderFooterFlags>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_ext: Option<String>,
    /// The common slide data's extensions (`p:cSld/p:extLst`, ECMA-376 Part 1 §19.3.1.16, its
    /// `p14:creationId` included), kept verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csld_ext: Option<String>,
    /// `p:sldLayout/@userDrawn` (ECMA-376 Part 1 §19.3.1.39), kept as read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub user_drawn: bool,
    /// `userDrawn` on the shape tree's own `p:nvPr`, kept as read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tree_user_drawn: bool,
}

/// `p:hf` on a master or layout (ECMA-376 Part 1 §19.3.1.25): whether the slide number, header,
/// footer and date placeholders are shown. Each flag is None when the file left the attribute
/// out (the schema default is true), so it is written back exactly as read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HeaderFooterFlags {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_number: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<bool>,
}

impl HeaderFooterFlags {
    pub fn shows_slide_number(&self) -> bool {
        self.slide_number.unwrap_or(true)
    }
    pub fn shows_header(&self) -> bool {
        self.header.unwrap_or(true)
    }
    pub fn shows_footer(&self) -> bool {
        self.footer.unwrap_or(true)
    }
    pub fn shows_date(&self) -> bool {
        self.date.unwrap_or(true)
    }
}

/// Which placeholders slides show in the footer row (Header & Footer dialog).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct HeaderFooter {
    pub date: bool,
    pub slide_number: bool,
    pub footer: bool,
    pub header: bool,
    pub footer_text: String,
    /// Fixed date text; empty = automatic date.
    pub date_text: String,
    /// `datetime1`…`datetime13` format for automatic dates.
    pub date_format: String,
    pub hide_on_title: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Master {
    pub id: MasterId,
    pub name: String,
    pub theme: Theme,
    pub shapes: Vec<Shape>,
    pub background: Option<Background>,
    /// Transition inherited by slides without their own transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<anim::Transition>,
    /// `p:timing` (ECMA-376 Part 1 §19.3.1.48) kept verbatim: animations authored on this layout/master.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_timing: Option<String>,
    pub title_style: text::ListStyle,
    pub body_style: text::ListStyle,
    pub other_style: text::ListStyle,
    pub layouts: Vec<Layout>,
    /// `bg1`→`lt1` etc. Default mapping when empty.
    pub color_map: Vec<(String, String)>,
    /// `p:hf`: which header/footer placeholders the Header & Footer settings show.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header_footer: Option<HeaderFooterFlags>,
    pub preserve: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_ext: Option<String>,
    /// The common slide data's extensions (`p:cSld/p:extLst`, ECMA-376 Part 1 §19.3.1.16, its
    /// `p14:creationId` included), kept verbatim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub csld_ext: Option<String>,
    /// `userDrawn` on the shape tree's own `p:nvPr`, kept as read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tree_user_drawn: bool,
}

impl Master {
    pub fn layout(&self, id: LayoutId) -> Option<&Layout> {
        self.layouts.iter().find(|l| l.id == id)
    }
    /// Resolve `bg1`/`tx1`/`bg2`/`tx2` through the colour map.
    pub fn map_slot(&self, slot: SchemeSlot) -> SchemeSlot {
        map_slot(&self.color_map, slot)
    }
    /// The theme's colour scheme with the colour map applied (`bg1`… resolve to mapped colours).
    pub fn scheme(&self) -> ColorScheme {
        self.scheme_with(&self.color_map)
    }
    /// The theme's colour scheme with `map` (a layout's or slide's override, or the master's own)
    /// applied.
    pub fn scheme_with(&self, map: &[(String, String)]) -> ColorScheme {
        let mut s = self.theme.colors.clone();
        if map.is_empty() {
            return s;
        }
        let base = self.theme.colors.clone();
        for (alias, slot) in [
            (SchemeSlot::Bg1, SchemeSlot::Lt1),
            (SchemeSlot::Tx1, SchemeSlot::Dk1),
            (SchemeSlot::Bg2, SchemeSlot::Lt2),
            (SchemeSlot::Tx2, SchemeSlot::Dk2),
        ] {
            s.set(slot, base.get(map_slot(map, alias)));
        }
        s
    }
}

/// Resolve `bg1`/`tx1`/`bg2`/`tx2` through the colour map `map` (the default mapping when it has
/// no entry).
pub fn map_slot(map: &[(String, String)], slot: SchemeSlot) -> SchemeSlot {
    let key = match slot {
        SchemeSlot::Bg1 => "bg1",
        SchemeSlot::Tx1 => "tx1",
        SchemeSlot::Bg2 => "bg2",
        SchemeSlot::Tx2 => "tx2",
        other => return other,
    };
    map.iter().find(|(k, _)| k == key).and_then(|(_, v)| SchemeSlot::from_xml(v)).unwrap_or(match slot {
        SchemeSlot::Bg1 => SchemeSlot::Lt1,
        SchemeSlot::Tx1 => SchemeSlot::Dk1,
        SchemeSlot::Bg2 => SchemeSlot::Lt2,
        _ => SchemeSlot::Dk2,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Section {
    pub name: String,
    pub slides: Vec<SlideId>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CustomShow {
    pub name: String,
    pub slides: Vec<SlideId>,
}

/// Slide Show ▸ Set Up Slide Show.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShowSettings {
    /// `speaker`, `browsed`, `kiosk`.
    pub show_type: String,
    pub loop_until_esc: bool,
    pub without_narration: bool,
    pub without_animation: bool,
    pub use_timings: bool,
    /// 1-based inclusive range; `None` = all.
    pub range: Option<(u32, u32)>,
    pub custom_show: Option<String>,
    pub pen_color: Rgba,
    pub laser_color: Rgba,
    /// `p14:laserClr` as authored (scheme, preset or RGB with transforms); `None` when the file has
    /// none. Written back in place of `laser_color` so scheme colours keep following the theme.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub laser_color_ref: Option<ColorRef>,
    /// `p:browse/@showScrollbar`: `None` when absent (the schema default, shown).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub browse_scrollbar: Option<bool>,
    pub show_media_controls: bool,
    /// `p:kiosk/@restart`: idle milliseconds before a kiosk show restarts; `None` when absent
    /// (the schema default, 300000). Only meaningful when `show_type` is `kiosk`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kiosk_restart_ms: Option<u32>,
}

impl Default for ShowSettings {
    fn default() -> Self {
        ShowSettings {
            show_type: "speaker".into(),
            loop_until_esc: false,
            without_narration: false,
            without_animation: false,
            use_timings: true,
            range: None,
            custom_show: None,
            pen_color: Rgba::rgb(0xFF, 0x00, 0x00),
            laser_color: Rgba::rgb(0xFF, 0x00, 0x00),
            laser_color_ref: None,
            browse_scrollbar: None,
            show_media_controls: true,
            kiosk_restart_ms: None,
        }
    }
}

/// Document properties (File ▸ Properties).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Properties {
    pub title: String,
    pub subject: String,
    pub author: String,
    pub keywords: String,
    pub comments: String,
    pub category: String,
    pub company: String,
    pub created: String,
    pub modified: String,
    pub last_modified_by: String,
    pub revision: u32,
    /// `cp:lastPrinted`: when the file was last printed (W3CDTF text, as written).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_printed: String,
    /// `dc:language`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// `cp:contentStatus` (for example "Draft" or "Final").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub content_status: String,
    /// `cp:version`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// `dc:identifier`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub identifier: String,
    /// `Manager` in the extended properties.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub manager: String,
    /// `HyperlinkBase` in the extended properties: the base for relative hyperlinks.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hyperlink_base: String,
}

/// One typeface embedded in the presentation (`p:embeddedFont`). Each slot is a font file in
/// [`Presentation::media`]: regular, bold, italic, bold italic. A slot is absent when the file
/// didn't include that face.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct EmbeddedFont {
    pub typeface: String,
    /// `panose` on `p:font`, when the file gave the 20 hex digits.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panose: Option<String>,
    /// `pitchFamily` on `p:font`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch_family: Option<u8>,
    /// `charset` on `p:font`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charset: Option<u8>,
    pub regular: Option<MediaId>,
    pub bold: Option<MediaId>,
    pub italic: Option<MediaId>,
    pub bold_italic: Option<MediaId>,
}

impl EmbeddedFont {
    /// The four face slots, in the order the package stores them.
    pub fn faces(&self) -> [Option<MediaId>; 4] {
        [self.regular, self.bold, self.italic, self.bold_italic]
    }
}

/// An embedded file (image, audio, video, font, workbook).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaItem {
    pub id: MediaId,
    /// Original file name, e.g. `image1.png`.
    pub name: String,
    pub content_type: String,
    /// Bytes; kept out of the JSON manifest and stored as a separate file in native files.
    #[serde(skip)]
    pub data: Arc<Vec<u8>>,
    /// External link instead of embedded bytes.
    pub link: Option<String>,
}

/// A size whose sides may be missing, null or not numbers (NaN then); see `Presentation::slide_size`.
fn lenient_size<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Size, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    let side = |k: &str| v.get(k).and_then(serde_json::Value::as_f64).unwrap_or(f64::NAN);
    Ok(Size::new(side("width"), side("height")))
}

/// An XML package part DeckCraft doesn't model, kept as written.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KeptPart {
    /// Part name from the package root (`customXml/item1.xml`).
    pub name: String,
    /// Content type; empty for a relationships part.
    pub content_type: String,
    pub xml: String,
    /// Full relationship type linking it, empty when only its sibling parts point at it.
    pub rel_type: String,
    /// Linked from the package root rather than from the presentation part.
    pub from_root: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Presentation {
    /// Slide size in points (default 16:9, 960 × 540). Read leniently: a missing, null or
    /// non-numeric side becomes NaN for `deckcraft_format::repair` to replace, instead of the
    /// whole file failing to open.
    #[serde(deserialize_with = "lenient_size")]
    pub slide_size: Size,
    #[serde(deserialize_with = "lenient_size")]
    pub notes_size: Size,
    pub slides: Vec<Arc<Slide>>,
    pub masters: Vec<Arc<Master>>,
    pub notes_master: Option<Arc<Master>>,
    pub handout_master: Option<Arc<Master>>,
    pub sections: Vec<Section>,
    pub custom_shows: Vec<CustomShow>,
    /// Album settings retained independently of slide contents.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_album: Option<PhotoAlbum>,
    /// East Asian line-break rules (`p:kinsoku`, ECMA-376 Part 1 §19.2.1.17), kept for round trip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kinsoku: Option<Kinsoku>,
    /// "Password to modify" (`p:modifyVerifier`, ECMA-376 Part 1 §19.2.1.19), kept for round trip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modify_verifier: Option<ModifyVerifier>,
    pub show: ShowSettings,
    pub header_footer: HeaderFooter,
    pub props: Properties,
    /// Presentation-wide default text style (shapes that aren't placeholders).
    pub default_text_style: text::ListStyle,
    pub media: Vec<MediaItem>,
    pub first_slide_number: u32,
    /// Next free shape/slide/layout/media id.
    pub next_id: u32,
    /// Embedded fonts. The face bytes live in [`Self::media`].
    pub embedded_fonts: Vec<EmbeddedFont>,
    /// Table styles defined in the file (`ppt/tableStyles.xml`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table_styles: Vec<table::TableStyleDef>,
    /// Add-in tags (`p:custDataLst` → `ppt/tags/tagN.xml`): name/value pairs kept for round trip.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<(String, String)>,
    /// Package parts kept verbatim for round trip: custom XML data (SharePoint metadata), the
    /// sensitivity label and custom document properties.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kept_parts: Vec<KeptPart>,
    /// Printer settings parts linked from the presentation part (ECMA-376 Part 1 §13.3.11):
    /// opaque, device-specific bytes kept as written and never interpreted.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub printer_settings: Vec<Vec<u8>>,
    /// The VBA project of a macro-enabled deck (`ppt/vbaProject.bin`, [MS-OFFMACRO2]/[MS-OVBA]):
    /// opaque bytes kept as read, never parsed or run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vba_project: Option<Vec<u8>>,
    /// Drawing guides (View › Guides), shared by every slide (`p:guideLst` in viewProps).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<DrawGuide>,
    /// Unmodelled presentation-level XML kept for round-trip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_ext: Option<String>,
    /// Presentation properties (`ppt/presProps.xml`) DeckCraft doesn't edit, kept as read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pres_props_kept: Option<KeptPresProps>,
    /// View settings (`ppt/viewProps.xml`) DeckCraft doesn't edit, kept as read. Guides are
    /// modelled in [`Presentation::guides`] instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_props_kept: Option<KeptViewProps>,
    /// The slide size's name as read (`p:sldSz/@type`): written back while the size is unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_size_type: Option<SlideSizeType>,
    /// Options on `p:presentation` (ECMA-376 Part 1 §19.2.1.26) as read.
    #[serde(skip_serializing_if = "PresentationOptions::is_empty")]
    pub options: PresentationOptions,
}

/// `p:kinsoku`: characters a line may not start or end with (East Asian line breaking).
/// Kept for round trip only; not used in line breaking.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Kinsoku {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    pub inval_st_chars: String,
    pub inval_end_chars: String,
}

/// The attributes defined on `CT_ModifyVerifier` (ECMA-376 Part 1 §19.2.1.19), in schema order.
pub const MODIFY_VERIFIER_ATTRS: [&str; 16] = [
    "algorithmName",
    "hashValue",
    "saltValue",
    "spinValue",
    "cryptProviderType",
    "cryptAlgorithmClass",
    "cryptAlgorithmType",
    "cryptAlgorithmSid",
    "spinCount",
    "saltData",
    "hashData",
    "cryptProvider",
    "algIdExt",
    "algIdExtSource",
    "cryptProviderTypeExt",
    "cryptProviderTypeExtSource",
];

/// `p:modifyVerifier`: the "password to modify" hash. Attributes are opaque (name, value) pairs in
/// the order read, limited to [`MODIFY_VERIFIER_ATTRS`]; nothing is decoded, checked or enforced.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModifyVerifier {
    pub attrs: Vec<(String, String)>,
}

/// Photo album attributes (ECMA-376 Part 1 §19.2.1.24). Missing attributes stay absent;
/// layout and frame retain the original schema tokens without applying rendering rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PhotoAlbum {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bw: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_captions: Option<bool>,
}

/// A named slide size (ST_SlideSizeType, ECMA-376 Part 1 §19.7.18) and the size, in EMU, it was
/// read with. Once the slide size differs, the name no longer applies (the size is custom).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SlideSizeType {
    /// The token, e.g. `screen4x3`, `screen16x9`, `letter`, `A4`.
    pub name: String,
    pub cx: i64,
    pub cy: i64,
}

/// The ST_SlideSizeType tokens (ECMA-376 Part 1 §19.7.18).
pub const SLIDE_SIZE_TYPES: [&str; 16] = [
    "screen4x3",
    "letter",
    "A4",
    "35mm",
    "overhead",
    "banner",
    "custom",
    "ledger",
    "A3",
    "B4ISO",
    "B5ISO",
    "B4JIS",
    "B5JIS",
    "hagakiCard",
    "screen16x9",
    "screen16x10",
];

/// Presentation options on `p:presentation`. Each is None when the file left the attribute out,
/// so it is written back exactly as read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PresentationOptions {
    /// `showSpecialPlsOnTitleSld`: false hides the date, footer and slide number placeholders on
    /// title slides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_special_pls_on_title_sld: Option<bool>,
    /// `autoCompressPictures`: false keeps pictures uncompressed on save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_compress_pictures: Option<bool>,
    /// `strictFirstAndLastChars`: East Asian line-breaking rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strict_first_and_last_chars: Option<bool>,
    /// `removePersonalInfoOnSave`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remove_personal_info_on_save: Option<bool>,
    /// `saveSubsetFonts`; None writes DeckCraft's default (true).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_subset_fonts: Option<bool>,
    /// `compatMode`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compat_mode: Option<bool>,
    /// `bookmarkIdSeed`: the next bookmark id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmark_id_seed: Option<u32>,
    /// `rtl`: the presentation reads right to left. Kept for round trip; paragraph and table
    /// direction are separate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rtl: Option<bool>,
    /// `serverZoom` (ST_Percentage, 1000 units per percent: 50000 is 50%): the zoom of the
    /// presentation when shown as an embedded object. Not a view zoom.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server_zoom: Option<i32>,
}

impl PresentationOptions {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// View settings from `p:viewPr` (ECMA-376 Part 1 §19.2.2.18) kept for round trip: the view the
/// file reopens in, the pane sizes and each view's zoom. Raw children carry the namespace
/// declarations they need.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KeptViewProps {
    /// `lastView` (ST_ViewType, §19.7.55): the view the file reopens in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_view: Option<String>,
    /// `showComments`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_comments: Option<bool>,
    /// `p:normalViewPr`: thumbnail and notes pane sizes (§19.2.2.11).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal: Option<String>,
    /// `snapToGrid` of the slide view's `p:cSldViewPr` (§19.2.2.3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap_to_grid: Option<bool>,
    /// `snapToObjects` of the slide view's `p:cSldViewPr`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap_to_objects: Option<bool>,
    /// `showGuides` of the slide view's `p:cSldViewPr`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show_guides: Option<bool>,
    /// `p:cViewPr` of the slide view: zoom and scroll origin (§19.2.2.4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slide_view: Option<String>,
    /// `p:outlineViewPr` (§19.2.2.13).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<String>,
    /// `p:notesTextViewPr` (§19.2.2.10).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes_text: Option<String>,
    /// `p:sorterViewPr` (§19.2.2.17).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sorter: Option<String>,
    /// `p:notesViewPr` (§19.2.2.9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// `p:gridSpacing` (§19.2.2.5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid_spacing: Option<String>,
    /// `p:extLst` of `p:viewPr`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext_lst: Option<String>,
}

/// Children of `p:presentationPr` (ECMA-376 Part 1 §19.2.1.27) kept as XML for round trip, each
/// with the namespace declarations it needs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct KeptPresProps {
    /// `p:webPr`: web publishing options (§19.2.1.39).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web: Option<String>,
    /// `p:prnPr`: print options (§19.2.1.28).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub print: Option<String>,
    /// `p:clrMru`: the colour pickers' recent colours (§19.2.1.4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recent_colors: Option<String>,
    /// `p:extLst` of `p:presentationPr` (image size and quality, chart tracking).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext_lst: Option<String>,
    /// `p:ext` children of `p:showPr/p:extLst` other than the laser colour, in file order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub show_exts: Vec<String>,
}

/// A drawing guide: a vertical line at `pos` points from the slide's left edge, or a horizontal
/// one from its top.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawGuide {
    pub vertical: bool,
    pub pos: f64,
}

impl Default for Presentation {
    fn default() -> Self {
        defaults::new_presentation(None)
    }
}

impl Presentation {
    /// A fresh id, unique across slides, shapes, layouts, masters and media in this deck. `None`
    /// once every id is in use (a hostile file can arrive that way): the deck cannot grow
    /// further, and callers must refuse the change rather than duplicate ids (#407).
    pub fn alloc_id(&mut self) -> Option<u32> {
        let next = self.next_id.max(1).checked_add(1)?;
        self.next_id = next;
        Some(next)
    }
    /// Make sure `next_id` is above every id in use (after loading a file).
    pub fn fix_next_id(&mut self) {
        let mut m = self.next_id;
        for s in &self.slides {
            m = m.max(s.id.0);
            walk(&s.shapes, &mut |sh, _| m = m.max(sh.id.0));
            walk(&s.notes_shapes, &mut |sh, _| m = m.max(sh.id.0));
        }
        for ma in &self.masters {
            m = m.max(ma.id.0);
            walk(&ma.shapes, &mut |sh, _| m = m.max(sh.id.0));
            for l in &ma.layouts {
                m = m.max(l.id.0);
                walk(&l.shapes, &mut |sh, _| m = m.max(sh.id.0));
            }
        }
        for md in &self.media {
            m = m.max(md.id.0);
        }
        for extra in [self.notes_master.as_deref(), self.handout_master.as_deref()].into_iter().flatten() {
            m = m.max(extra.id.0);
            walk(&extra.shapes, &mut |sh, _| m = m.max(sh.id.0));
        }
        self.next_id = m;
    }
    pub fn slide_index(&self, id: SlideId) -> Option<usize> {
        self.slides.iter().position(|s| s.id == id)
    }
    pub fn slide(&self, id: SlideId) -> Option<&Slide> {
        self.slides.iter().find(|s| s.id == id).map(AsRef::as_ref)
    }
    pub fn slide_mut(&mut self, id: SlideId) -> Option<&mut Slide> {
        self.slides.iter_mut().find(|s| s.id == id).map(Arc::make_mut)
    }
    pub fn slide_at(&self, i: usize) -> Option<&Slide> {
        self.slides.get(i).map(AsRef::as_ref)
    }
    /// Master and layout for a layout id.
    pub fn layout(&self, id: LayoutId) -> Option<(&Master, &Layout)> {
        self.masters.iter().find_map(|m| m.layout(id).map(|l| (m.as_ref(), l)))
    }
    /// The master (and layout) a slide uses, falling back to the first.
    pub fn master_for(&self, slide: &Slide) -> Option<(&Master, Option<&Layout>)> {
        if let Some((m, l)) = self.layout(slide.layout) {
            return Some((m, Some(l)));
        }
        self.masters.first().map(|m| (m.as_ref(), m.layouts.first()))
    }
    /// Slide transition, then layout, then master. An explicit `none` overrides inheritance.
    pub fn effective_transition(&self, slide_index: usize) -> Option<&anim::Transition> {
        self.transition_for(self.slide_at(slide_index)?)
    }
    /// Resolve a transition for a slide, including detached slides used by previews.
    pub fn transition_for<'a>(&'a self, slide: &'a Slide) -> Option<&'a anim::Transition> {
        slide.transition.as_ref().or_else(|| {
            let (master, layout) = self.master_for(slide)?;
            layout.and_then(|l| l.transition.as_ref()).or(master.transition.as_ref())
        })
    }
    pub fn first_master(&self) -> Option<&Master> {
        self.masters.first().map(AsRef::as_ref)
    }
    pub fn media(&self, id: MediaId) -> Option<&MediaItem> {
        self.media.iter().find(|m| m.id == id)
    }
    /// Add media bytes, reusing an identical existing item.
    pub fn add_media(&mut self, name: &str, content_type: &str, data: Vec<u8>) -> Option<MediaId> {
        if let Some(m) = self.media.iter().find(|m| m.data.len() == data.len() && *m.data == data) {
            return Some(m.id);
        }
        let id = MediaId(self.alloc_id()?);
        self.media.push(MediaItem { id, name: name.into(), content_type: content_type.into(), data: Arc::new(data), link: None });
        Some(id)
    }
    /// Section index containing a slide (by position), when sections exist.
    pub fn section_of(&self, slide: SlideId) -> Option<usize> {
        self.sections.iter().position(|s| s.slides.contains(&slide))
    }
    /// 1-based slide number as displayed (respects `first_slide_number`).
    pub fn slide_number(&self, index: usize) -> u32 {
        self.first_slide_number.saturating_add(u32::try_from(index).unwrap_or(u32::MAX))
    }
    /// Basic consistency check: unique slide/shape ids, layouts exist. Returns problems found.
    pub fn validate(&self) -> Vec<String> {
        let mut out = vec![];
        let mut seen = std::collections::HashSet::new();
        // Indexed once: a per-slide scan of every layout is slides × layouts work.
        let layouts: std::collections::HashSet<_> = self.masters.iter().flat_map(|m| m.layouts.iter().map(|l| l.id)).collect();
        for s in &self.slides {
            if !seen.insert(s.id) {
                out.push(format!("duplicate slide id {}", s.id));
            }
            if !layouts.contains(&s.layout) {
                out.push(format!("slide {} uses missing layout {}", s.id, s.layout));
            }
            let mut ids = std::collections::HashSet::new();
            walk(&s.shapes, &mut |sh, _| {
                if !ids.insert(sh.id) {
                    out.push(format!("slide {}: duplicate shape id {}", s.id, sh.id));
                }
            });
        }
        out
    }
}

#[cfg(test)]
mod tests;
