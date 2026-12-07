//! Building the DeckCraft model from the parsed `.ppt` structure.
//!
//! Each main master becomes a DeckCraft master (with the standard layouts, its own colours,
//! fonts, text styles, background and decorative shapes); a title master becomes a layout of its
//! main master. Slide shapes keep their own boxes, and their text carries its formatting resolved
//! against the master's text styles, so it draws the same whatever DeckCraft's layouts hold.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use deckcraft_color::{ColorTransform, Rgba, SchemeSlot};
use deckcraft_model::style::{Dash, LineCap, LineEnd, LineJoin, PictureAdjust, PictureFill, PictureMode, Shadow};
use deckcraft_model::text::{
    Align, Anchor as TextAnchor, AutoFit, BodyProps, Bullet, FontAttrs, LevelStyle, ListStyle, ParaProps, RunKind, Spacing, Strike, TabStop, TextDir,
};
use deckcraft_model::{
    Background, ColorRef, Effects, Fill, HeaderFooter, HeaderFooterFlags, Layout, LayoutId, LayoutType, Line, Master, MasterId, MediaId, Paragraph,
    PhType, Placeholder, Presentation, Run, RunProps, Shape, ShapeId, ShapeKind, Size, Slide, SlideId, TextBody, Theme, Xfrm, defaults,
};

use crate::doc::{self, Doc, Listed, rt};
use crate::draw::{self, Props, RawShape, prop};
use crate::geom;
use crate::record::{MAX_DEPTH, Rec};
use crate::text::{self, Cf, FieldKind, Pf, StyleSheet, TextBlock, TextColor, ty};
use crate::transition;
use crate::txstyles12::KernStyles;
use crate::wordart;

#[path = "table.rs"]
mod table;

/// Master units (576 per inch) per point.
const MU: f64 = 8.0;
/// EMUs per point.
const EMU: f64 = 12700.0;
/// Largest picture bullet read from the document's collection.
const MAX_BULLET_PICTURE: usize = 64 << 20;

/// The eight colours of a `.ppt` colour scheme: background, text, shadow, title text, fill,
/// accent, accent and hyperlink, accent and followed hyperlink.
type Scheme = [Rgba; 8];

const DEFAULT_SCHEME: Scheme = [
    Rgba::rgb(0xFF, 0xFF, 0xFF),
    Rgba::rgb(0, 0, 0),
    Rgba::rgb(0x80, 0x80, 0x80),
    Rgba::rgb(0, 0, 0),
    Rgba::rgb(0xBB, 0xE0, 0xE3),
    Rgba::rgb(0x33, 0x33, 0x99),
    Rgba::rgb(0, 0x99, 0x99),
    Rgba::rgb(0x99, 0xCC, 0x00),
];

fn scheme_of(container: &Rec) -> Option<Scheme> {
    let r = container.children_of(rt::COLOR_SCHEME).find(|r| r.instance == 1)?;
    let mut s = DEFAULT_SCHEME;
    for (i, c) in s.iter_mut().enumerate() {
        *c = Rgba::rgb(r.u8(i * 4)?, r.u8(i * 4 + 1)?, r.u8(i * 4 + 2)?);
    }
    Some(s)
}

/// The text container controls inherited styles and automatic bullet hanging.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TextContext {
    Placeholder,
    TextBox,
    TableCell,
}

/// What converting one drawing needs besides the shapes.
struct Scope<'s, 'a> {
    scheme: Scheme,
    styles: &'s StyleSheet,
    /// The slide list's outline text, for placeholders that point at it.
    outline: &'s [crate::record::Records<'a>],
    master: bool,
    /// Whether the resolved sheet background is a solid, opaque white fill.
    solid_white_background: bool,
    date_kind: Option<String>,
    /// What a footer metacharacter (`FooterMCAtom`) draws: the governing `FooterAtom` text when
    /// the header/footer settings turn the footer on. `None` draws nothing for the field.
    footer: Option<String>,
    /// What a date field in a text box that is not a placeholder draws instead of the live date,
    /// from the governing Header & Footer settings ([`hf_date_text`]); `None` keeps the field.
    date_text: Option<String>,
    /// The `TextMasterStyle9Atom`s of the drawing's master's own `___PPT9` tag.
    pp9: &'s crate::pp9::MasterPp9,
    /// The `SlidePersistAtom` id of the slide, master or notes page whose slide list `outline` is.
    outline_id: Option<u32>,
    /// The kerning of the master's round-trip text styles (`RoundTripOArtTextStyles12Atom`);
    /// `None` keeps PowerPoint's legacy default.
    kern: Option<&'s KernStyles>,
}

struct Ctx<'a> {
    p: Presentation,
    fonts: Vec<String>,
    /// Charset and pitch/family of each entry of `fonts`, same order.
    font_attrs: Vec<doc::FontAttrs>,
    blips: crate::blip::Store<'a>,
    media: HashMap<usize, Option<MediaId>>,
    /// Pictures stored inline in a fill's `fillBlip`, by the address and length of their bytes.
    inline_media: HashMap<(usize, usize), Option<MediaId>>,
    defaults: Props<'a>,
    /// Master shapes by master slide id and shape id, for slide shapes that inherit from one
    /// (`hspMaster`).
    master_props: HashMap<(u32, u32), Props<'a>>,
    /// The masters an `hspMaster` of the drawing being converted is looked up in: its own master,
    /// then a title master's main master. Notes pages have no imported master: none.
    shape_masters: Chain,
    /// The builds of the shapes converted since the slide began, with their new ids.
    builds: Vec<(crate::anim::Build, ShapeId)>,
    /// The OfficeArt shape ids of the shapes converted since the slide began, with their new ids.
    pp10_spids: Vec<(u32, ShapeId)>,
    /// The builds of the current slide's master placeholders, by master placeholder type.
    master_builds: Arc<[(u8, crate::anim::Build)]>,
    /// The document's hyperlinks (`ExObjListContainer`), for shape actions.
    links: crate::action::Links,
    clips: crate::media::Clips,
    linked_media: HashMap<u32, MediaId>,
    /// Slide ids, chosen before any drawing is converted, by `SlidePersistAtom` slide id (actions
    /// that jump to a slide name it that way).
    slide_ids: HashMap<u32, SlideId>,
    /// The document's embedded sounds by `soundId`, for transitions and shape actions.
    sounds: HashMap<u32, MediaId>,
    /// The document's embedded OLE objects by `exObjId`, and their storages once added as media.
    embeds: HashMap<u32, crate::ole::Embed>,
    ole_media: HashMap<u32, Option<MediaId>>,
    /// The new ids of the shapes converted since the drawing began, by OfficeArt shape id.
    spids: HashMap<u32, ShapeId>,
    /// The document's `___PPT9` data: master numbering and picture bullets.
    pp9: crate::pp9::DocPp9<'a>,
    /// Picture bullets added as media, by index in the document's collection.
    bullet_media: HashMap<usize, Option<MediaId>>,
    /// Each master's footer and date placeholder text, for header/footer settings that turn
    /// them on without a `FooterAtom` / `UserDateAtom`.
    master_hf: HashMap<u32, MasterHfText>,
    /// What a footer metacharacter on a master draws: the document's slide header/footer
    /// `FooterAtom` text, when they turn the footer on.
    doc_footer: Option<String>,
    /// The date text a master's text box draws from the document's slide Header & Footer ([`hf_date_text`]).
    master_date_text: Option<String>,
    /// Indices into `p.masters` of main masters whose date placeholder stores no text and no field.
    blank_date_masters: HashSet<usize>,
    /// The document environment's text styles alone, without any master's: text outside a
    /// placeholder takes its defaults from these when they cover its text type.
    env_styles: StyleSheet,
}

pub fn convert<'a>(d: &Doc<'a>, pictures: &'a [u8], hlinks: &[(String, String)]) -> Presentation {
    let atom = d.document_atom();
    let side =
        |v: Option<i32>, fallback: f64| v.map(|v| f64::from(v) / MU).filter(|v| v.is_finite() && *v >= 1.0 && *v <= 56.0 * 72.0).unwrap_or(fallback);
    let size = Size::new(side(atom.as_ref().map(|a| a.slide_w), 720.0), side(atom.as_ref().map(|a| a.slide_h), 540.0));
    let mut p = defaults::blank_presentation(size, Theme::default(), false);
    p.masters.clear();
    p.notes_size = Size::new(side(atom.as_ref().map(|a| a.notes_w), 540.0), side(atom.as_ref().map(|a| a.notes_h), 720.0));
    p.first_slide_number = atom.as_ref().map_or(1, |a| u32::from(a.first_slide_number));
    let dgg = d.document.child(rt::DRAWING_GROUP).and_then(|g| g.child(rt::DGG_CONTAINER));
    let mut cx = Ctx {
        p,
        fonts: doc::fonts(d),
        font_attrs: doc::font_attrs(d),
        blips: crate::blip::Store::new(dgg, pictures),
        media: HashMap::new(),
        inline_media: HashMap::new(),
        defaults: draw::default_props(dgg),
        master_props: HashMap::new(),
        shape_masters: [None; 2],
        builds: vec![],
        pp10_spids: vec![],
        master_builds: Arc::new([]),
        links: crate::action::links(&d.document, hlinks),
        clips: crate::media::clips(&d.document),
        linked_media: HashMap::new(),
        slide_ids: HashMap::new(),
        blank_date_masters: HashSet::new(),
        sounds: HashMap::new(),
        embeds: crate::ole::embeds(d),
        ole_media: HashMap::new(),
        spids: HashMap::new(),
        pp9: crate::pp9::doc_ppt9(&d.document),
        bullet_media: HashMap::new(),
        master_hf: d.masters.iter().map(|m| (m.slide_id, master_hf_text(m))).collect(),
        doc_footer: doc::headers_footers(d, 3).as_ref().and_then(footer_field_text),
        master_date_text: None,
        env_styles: StyleSheet::default(),
    };
    for s in crate::sound::sounds(&d.document) {
        if let Some(id) = cx.p.add_media(&s.name, s.content_type, s.data) {
            cx.sounds.entry(s.id).or_insert(id);
        }
    }
    let listed: Vec<&Listed<'a>> = d.slides.iter().filter(|s| s.rec.kind == rt::SLIDE).collect();
    let mut ids = Vec::with_capacity(listed.len());
    for s in &listed {
        let id = cx.alloc().map(SlideId);
        if let Some(id) = id {
            cx.slide_ids.entry(s.slide_id).or_insert(id);
        }
        ids.push(id);
    }
    let environment = d.document.child(rt::ENVIRONMENT);
    cx.env_styles = StyleSheet::new(environment, None);
    let main_hf = d.masters.iter().find(|m| m.rec.kind == rt::MAIN_MASTER).and_then(|m| cx.master_hf.get(&m.slide_id));
    let header_footer = doc::headers_footers(d, 3).map(|hf| match main_hf {
        Some(text) => text.fill(hf),
        None => hf,
    });
    // A master's text box draws the document's slide settings: the model keeps one master for
    // every slide, so a slide's own settings cannot reach the master's shape.
    cx.master_date_text = header_footer.as_ref().and_then(hf_date_text);
    if let Some(hf) = &header_footer {
        cx.p.header_footer = HeaderFooter {
            date: hf.atom.has_date(),
            slide_number: hf.atom.has_slide_number(),
            footer: hf.atom.has_footer(),
            header: hf.atom.has_header(),
            footer_text: hf.footer.clone(),
            date_format: if hf.atom.has_date() && !hf.atom.has_user_date() { hf.atom.date_kind() } else { String::new() },
            date_text: if hf.atom.has_user_date() { hf.user_date.clone() } else { String::new() },
            ..Default::default()
        };
    }
    cx.p.guides = crate::view::guides(&d.document);
    if let Some((grid, objects)) = crate::view::snap(&d.document) {
        let kept = cx.p.view_props_kept.get_or_insert_with(Default::default);
        kept.snap_to_grid = Some(grid);
        kept.snap_to_objects = Some(objects);
    }
    if let Some((x, y)) = crate::view::grid_spacing(&d.document) {
        let kept = cx.p.view_props_kept.get_or_insert_with(Default::default);
        kept.grid_spacing =
            Some(format!("<p:gridSpacing xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" cx=\"{x}\" cy=\"{y}\"/>"));
    }

    // Main masters first, then title masters as layouts of theirs.
    let mut masters: HashMap<u32, MasterInfo> = HashMap::new();
    for m in d.masters.iter().filter(|m| m.rec.kind == rt::MAIN_MASTER) {
        if let Some(info) = cx.main_master(m, environment, size) {
            masters.insert(m.slide_id, info);
        }
    }
    if cx.p.masters.is_empty() {
        let (m, next) = defaults::build_master(size, Theme::default(), cx.p.next_id.max(1));
        cx.p.next_id = next;
        cx.p.masters.push(Arc::new(m));
    }
    for m in d.masters.iter().filter(|m| m.rec.kind == rt::SLIDE) {
        cx.title_master(d, m, &mut masters);
    }
    if let Some(hf) = &header_footer {
        let flags = HeaderFooterFlags {
            date: Some(hf.atom.has_date()),
            slide_number: Some(hf.atom.has_slide_number()),
            footer: Some(hf.atom.has_footer()),
            header: None,
        };
        for m in &mut cx.p.masters {
            Arc::make_mut(m).header_footer = Some(flags);
        }
    }

    // Each slide's notes page, by the slide id its NotesAtom names (the first one wins), built once:
    // a scan per slide would be slides × notes pages.
    let mut notes_of: HashMap<u32, usize> = HashMap::new();
    for (i, n) in d.notes.iter().enumerate() {
        if n.rec.kind == rt::NOTES
            && let Some(id) = n.rec.child(rt::NOTES_ATOM).and_then(|a| a.u32(0))
        {
            notes_of.entry(id).or_insert(i);
        }
    }
    for (s, id) in listed.into_iter().zip(ids) {
        if let Some(slide) = id.and_then(|id| cx.slide(d, s, id, &masters, &notes_of)) {
            cx.p.slides.push(Arc::new(slide));
        }
    }
    cx.notes_and_handout_masters(d, environment, &masters);
    cx.p.custom_shows = crate::show::custom_shows(&d.document, &cx.slide_ids);
    if let Some(settings) = crate::show::settings(
        &d.document,
        &d.masters.iter().find(|m| m.rec.kind == rt::MAIN_MASTER).and_then(|m| scheme_of(&m.rec)).unwrap_or(DEFAULT_SCHEME),
    ) {
        cx.p.show = settings;
    }
    // A jump to a slide that could not be read goes nowhere.
    if cx.p.slides.len() != cx.slide_ids.len() {
        let kept: std::collections::HashSet<SlideId> = cx.p.slides.iter().map(|s| s.id).collect();
        crate::show::keep_slides(&mut cx.p.custom_shows, &kept);
        for slide in &mut cx.p.slides {
            drop_dangling_jumps(&mut Arc::make_mut(slide).shapes, &kept, 0);
        }
        for master in &mut cx.p.masters {
            let master = Arc::make_mut(master);
            drop_dangling_jumps(&mut master.shapes, &kept, 0);
            for layout in &mut master.layouts {
                drop_dangling_jumps(&mut layout.shapes, &kept, 0);
            }
        }
    }
    cx.p
}

/// What PowerPoint draws for a date field in a text box that is not a placeholder: nothing when the
/// Header & Footer settings turn the date off, the fixed date text when they choose one
/// ([MS-PPT] 2.4.15.2). `None` (an automatic date) keeps the live field.
fn hf_date_text(hf: &doc::HeadersFooters) -> Option<String> {
    if !hf.atom.has_date() {
        Some(String::new())
    } else if hf.atom.has_user_date() {
        Some(hf.user_date.clone())
    } else {
        None
    }
}

/// The plain text of a master's footer (0x09) and date (0x07) placeholders, when they hold any.
#[derive(Default)]
struct MasterHfText {
    footer: Option<String>,
    date: Option<String>,
    date_has_field: bool,
}

impl MasterHfText {
    /// The master's own footer / fixed-date placeholder text, when it holds any non-whitespace, is what
    /// PowerPoint draws: it beats a stored FooterAtom / UserDateAtom (those keep only the dialog's
    /// last values). Without master text the atom's text stays.
    fn fill(&self, mut hf: doc::HeadersFooters) -> doc::HeadersFooters {
        if let Some(t) = &self.footer {
            hf.footer.clone_from(t);
        }
        if hf.atom.has_user_date()
            && let Some(t) = &self.date
        {
            hf.user_date.clone_from(t);
        }
        hf
    }
}

/// Reads a master's footer and date placeholder text. Field characters (date, time,
/// slide number) and footer/header metacharacters add no text.
fn master_hf_text(m: &Listed<'_>) -> MasterHfText {
    let mut out = MasterHfText::default();
    for raw in &draw::drawing(&m.rec).shapes {
        let slot = match raw.placeholder.map(|p| p.kind) {
            Some(0x09) => &mut out.footer,
            Some(0x07) => &mut out.date,
            _ => continue,
        };
        let Some(block) = raw.text.and_then(|tb| text::read_block(tb.children())) else { continue };
        if raw.placeholder.is_some_and(|p| p.kind == 0x07) {
            out.date_has_field |= block.fields.iter().any(|(_, kind)| matches!(kind, FieldKind::DateTime(_)));
        }
        if slot.is_some() {
            continue;
        }
        let units: Vec<u16> = block
            .chars
            .iter()
            .enumerate()
            .filter(|(i, _)| !block.fields.iter().any(|(p, _)| usize::try_from(*p).is_ok_and(|p| p == *i)))
            .map(|(_, c)| *c)
            .collect();
        let t = String::from_utf16_lossy(&units);
        let t = t.trim_end_matches('\r');
        // Whitespace-only master text (spaces, tabs, CR/VT) leaves the stored atom text in place.
        if !t.trim().is_empty() {
            *slot = Some(t.to_string());
        }
    }
    out
}

/// The text a footer metacharacter draws under `hf`: its `FooterAtom` text, when `hf` turns the
/// footer on and stores some.
fn footer_field_text(hf: &doc::HeadersFooters) -> Option<String> {
    (hf.atom.has_footer() && !hf.footer.is_empty()).then(|| hf.footer.clone())
}

/// Which of date, footer and slide number a slide that follows the title master `master_id` may
/// show: none when the deck omits them on title slides (`DocumentAtom.fOmitTitlePlace`), otherwise
/// those the title master has a placeholder for (PlaceholderEnum 0x07, 0x09, 0x08).
fn title_footer_kinds(d: &Doc, master_id: u32) -> [bool; 3] {
    if d.document_atom().is_some_and(|a| a.omit_title_place) {
        return [false; 3];
    }
    let Some(master) = d.masters.iter().find(|m| m.slide_id == master_id) else { return [true; 3] };
    let drawing = draw::drawing(&master.rec);
    let has = |kind: u8| drawing.shapes.iter().any(|s| !s.deleted && s.placeholder.is_some_and(|p| p.kind == kind));
    [has(0x07), has(0x09), has(0x08)]
}

/// A master's slide id, then its main master's for a title master.
type Chain = [Option<u32>; 2];

/// A converted master: where it went and what its slides inherit.
#[derive(Clone)]
struct MasterInfo {
    index: usize,
    /// This master's slide id, then its main master's for a title master.
    ids: Chain,
    scheme: Scheme,
    styles: Arc<StyleSheet>,
    /// A layout made for a title master; slides of that title master use it.
    layout: Option<LayoutId>,
    /// Its main master's placeholder builds, which slide builds may follow.
    builds: Arc<[(u8, crate::anim::Build)]>,
    /// Its `___PPT9` tag's level styles (a title master without one keeps its main master's).
    pp9: Arc<crate::pp9::MasterPp9>,
    /// Its main master's round-trip text style kerning, if it has that record.
    kern: Option<Arc<KernStyles>>,
}

/// A text inset stored in EMU ([MS-ODRAW] 2.3.21.2-5), in points; never negative.
fn inset_pt(v: u32) -> f64 {
    (f64::from(v as i32) / EMU).max(0.0)
}

/// The vertical anchor of an `AnchorText` value (MSOANCHOR, [MS-ODRAW] 2.4.1).
fn text_anchor(v: u32) -> TextAnchor {
    match v {
        // middle, middle centred
        1 | 4 => TextAnchor::Middle,
        // bottom, bottom centred, and their baseline forms
        2 | 5 | 7 | 9 => TextAnchor::Bottom,
        _ => TextAnchor::Top,
    }
}

/// Whether an `AnchorText` value centres the text horizontally.
fn anchor_centred(v: u32) -> bool {
    matches!(v, 3 | 4 | 5 | 8 | 9)
}

/// Overrides `body` with the text-box properties a shape's own FOPT stores, mapped as
/// `Ctx::text_body` maps them; a property the shape does not store keeps `body`'s value.
fn stored_body_props(props: &Props, body: &mut BodyProps) {
    if props.flag(prop::TEXT_BOOLS, 3) == Some(true) {
        // fAutoTextMargin: the default margins, whatever is stored.
        (body.inset_l, body.inset_t, body.inset_r, body.inset_b) = (Some(7.2), Some(3.6), Some(7.2), Some(3.6));
    } else {
        for (id, inset) in [
            (prop::TEXT_LEFT, &mut body.inset_l),
            (prop::TEXT_TOP, &mut body.inset_t),
            (prop::TEXT_RIGHT, &mut body.inset_r),
            (prop::TEXT_BOTTOM, &mut body.inset_b),
        ] {
            if let Some(v) = props.get(id) {
                *inset = Some(inset_pt(v));
            }
        }
    }
    stored_anchor(props, body);
    if let Some(v) = props.get(prop::WRAP_TEXT) {
        body.wrap = Some(v != 2);
    }
}

/// Overrides `body`'s anchor with the `AnchorText` a shape's own FOPT stores, if any.
fn stored_anchor(props: &Props, body: &mut BodyProps) {
    if let Some(v) = props.get(prop::ANCHOR_TEXT) {
        body.anchor = Some(text_anchor(v));
        body.anchor_ctr = Some(anchor_centred(v));
    }
}

/// A master placeholder (title, body, footer...) that stores no `AnchorText`, neither itself nor
/// through its master shape, takes the property's default, `msoanchorTop` ([MS-ODRAW] 2.3.21.2), as
/// PowerPoint draws it, rather than the template master's anchor (a centred title).
fn default_anchor(stores_anchor: bool, body: &mut BodyProps) {
    if !stores_anchor {
        body.anchor = Some(TextAnchor::Top);
        body.anchor_ctr = Some(false);
    }
}

impl<'a> Ctx<'a> {
    fn alloc(&mut self) -> Option<u32> {
        self.p.alloc_id()
    }

    fn main_master(&mut self, m: &Listed<'a>, environment: Option<Rec<'a>>, size: Size) -> Option<MasterInfo> {
        let scheme = scheme_of(&m.rec).unwrap_or(DEFAULT_SCHEME);
        let styles = Arc::new(StyleSheet::new(environment, Some(&m.rec)));
        let pp9 = Arc::new(crate::pp9::master_ppt9(&m.rec));
        let kern = crate::txstyles12::master_kerning(&m.rec).map(Arc::new);
        let theme = self.theme(&scheme, &styles);
        let (mut master, next) = defaults::build_master(size, theme, self.p.next_id.max(1));
        self.p.next_id = next;
        let drawing = draw::drawing(&m.rec);
        self.remember_master_props(m.slide_id, &drawing.shapes, 0);
        self.shape_masters = [Some(m.slide_id), None];
        let mut scope = Scope {
            scheme,
            solid_white_background: false,
            styles: &styles,
            outline: &m.outline,
            master: true,
            date_kind: None,
            footer: self.doc_footer.clone(),
            date_text: self.master_date_text.clone(),
            pp9: &pp9,
            outline_id: Some(m.slide_id),
            kern: kern.as_deref(),
        };
        master.background = drawing.background.as_ref().and_then(|b| self.background(b, &scope));
        scope.solid_white_background = solid_white_background(master.background.as_ref());
        if let Some(name) = crate::names::slide_name(&m.rec) {
            master.name = name;
        }
        master.transition = m.rec.child(rt::SLIDE_SHOW_SLIDE_INFO).as_ref().and_then(|i| transition::read(i, &self.sounds));
        let mut builds = vec![];
        let mut blank_date = false;
        for raw in &drawing.shapes {
            if let Some(ph) = raw.placeholder.filter(|p| p.kind != 0) {
                builds.extend(raw.anim.map(|b| (ph.kind, b)));
                // A date box storing no text (or only white space) and no field: its slides show no date.
                if ph_type(ph.kind) == Some(PhType::Date) && !raw.deleted {
                    blank_date = self.text_block(raw, &scope).is_some_and(|b| b.fields.is_empty() && blank_chars(&b.chars));
                }
                // A slide number or date placeholder's own text around its field ("VI - *").
                if let Some(kind) = ph_type(ph.kind)
                    && let Some(paragraphs) = self.stored_field_text(raw, &scope, kind)
                    && let Some(text) = master.shapes.iter_mut().find(|s| s.ph_type() == Some(kind)).and_then(|s| s.text.as_mut())
                {
                    text.paragraphs = paragraphs;
                }
                // The master's placeholders set where new slides' placeholders go.
                if let (Some(kind), Some(x)) = (ph_type(ph.kind), raw.anchor.map(|a| xfrm(&a, TOP, 0.0, false, false)))
                    && let Some(s) = master.shapes.iter_mut().find(|s| s.ph_type().is_some_and(|t| same_family(t, kind)))
                {
                    s.xfrm = Some(x);
                }
                if let Some(kind) = ph_type(ph.kind)
                    && let Some(s) = master.shapes.iter_mut().find(|s| s.ph_type().is_some_and(|t| same_family(t, kind)))
                    && let Some(text) = s.text.as_mut()
                {
                    default_anchor(self.stores_anchor(raw), &mut text.body);
                    stored_body_props(&raw.props, &mut text.body);
                    if is_footer_family(kind) {
                        self.own_footer_format(raw, &scope).apply(&mut text.list_style);
                    }
                }
                continue;
            }
            if let Some(s) = self.shape(raw, &scope, 0, TOP) {
                master.shapes.push(s);
            }
        }
        self.glue_connectors(&mut master.shapes, &drawing.rules);
        // A date, footer or slide number placeholder the master does not store (PlaceholderEnum
        // 0x07, 0x09, 0x08; a deleted shape counts as absent) is not on its slides either.
        let stored_kinds: Vec<PhType> =
            drawing.shapes.iter().filter(|r| !r.deleted).filter_map(|r| r.placeholder.and_then(|p| ph_type(p.kind))).collect();
        let absent =
            |s: &Shape| s.ph_type().is_some_and(|t| matches!(t, PhType::Date | PhType::Footer | PhType::SlideNum) && !stored_kinds.contains(&t));
        // Template placeholders absent from the stored master use the property default too;
        // otherwise the template's centred title leaks into slides with no stored anchor.
        for s in master.shapes.iter_mut().chain(master.layouts.iter_mut().flat_map(|l| &mut l.shapes)) {
            if s.ph_type().is_some_and(|t| !stored_kinds.iter().any(|k| same_family(*k, t)))
                && let Some(text) = s.text.as_mut()
            {
                default_anchor(false, &mut text.body);
            }
        }
        master.shapes.retain(|s| !absent(s));
        for layout in &mut master.layouts {
            layout.shapes.retain(|s| !absent(s));
        }
        // The layouts' date, footer, slide number and header placeholders follow the master's, so
        // slides (whose footers carry no xfrm of their own) sit where the deck's master puts them.
        let footers: Vec<(PhType, Xfrm)> = master.shapes.iter().filter_map(|s| s.ph_type().filter(|t| is_footer_family(*t)).zip(s.xfrm)).collect();
        // So do the text-box properties (anchor, insets, wrap) the master's own footers store; the
        // other placeholders (title, body...) follow the master's anchor only.
        let stored: Vec<(PhType, &Props<'a>, bool, FooterFormat)> = drawing
            .shapes
            .iter()
            .filter(|r| !r.deleted)
            .filter_map(|r| {
                let kind = r.placeholder.filter(|p| p.kind != 0).and_then(|p| ph_type(p.kind))?;
                Some((kind, &r.props, self.stores_anchor(r), self.own_footer_format(r, &scope)))
            })
            .collect();
        for layout in &mut master.layouts {
            for s in &mut layout.shapes {
                if let Some(x) = s.ph_type().and_then(|t| footers.iter().find(|(k, _)| same_family(*k, t))).map(|(_, x)| *x) {
                    s.xfrm = Some(x);
                }
                if let Some((kind, props, anchored, format)) = s.ph_type().and_then(|t| stored.iter().find(|(k, _, _, _)| same_family(*k, t)))
                    && let Some(text) = s.text.as_mut()
                {
                    default_anchor(*anchored, &mut text.body);
                    if is_footer_family(*kind) {
                        stored_body_props(props, &mut text.body);
                        // And the text formatting their own first run and paragraph store.
                        format.apply(&mut text.list_style);
                    } else {
                        stored_anchor(props, &mut text.body);
                    }
                }
            }
        }
        master.title_style = self.list_style(&styles, ty::TITLE, &scheme, scope.solid_white_background, kern.as_deref());
        master.body_style = self.list_style(&styles, ty::BODY, &scheme, scope.solid_white_background, kern.as_deref());
        master.other_style = self.list_style(&styles, ty::OTHER, &scheme, scope.solid_white_background, kern.as_deref());
        let index = self.p.masters.len();
        if blank_date {
            self.blank_date_masters.insert(index);
        }
        self.p.masters.push(Arc::new(master));
        Some(MasterInfo { index, ids: [Some(m.slide_id), None], scheme, styles, layout: None, builds: builds.into(), pp9, kern })
    }

    /// A title master: a layout of its main master holding its background and shapes.
    fn title_master(&mut self, d: &Doc<'a>, m: &Listed<'a>, masters: &mut HashMap<u32, MasterInfo>) {
        let atom = doc::slide_atom(&m.rec);
        let Some(parent) = masters.get(&atom.master_id).cloned() else { return };
        let scheme = if atom.follow_master_scheme { parent.scheme } else { scheme_of(&m.rec).unwrap_or(parent.scheme) };
        let Some(id) = self.alloc() else { return };
        let drawing = draw::drawing(&m.rec);
        self.remember_master_props(m.slide_id, &drawing.shapes, 0);
        let ids = [Some(m.slide_id), parent.ids[0]];
        self.shape_masters = ids;
        let own9 = crate::pp9::master_ppt9(&m.rec);
        let pp9 = if own9.is_empty() { parent.pp9.clone() } else { Arc::new(own9) };
        let mut scope = Scope {
            scheme,
            solid_white_background: false,
            styles: &parent.styles,
            outline: &m.outline,
            master: true,
            date_kind: None,
            footer: self.doc_footer.clone(),
            date_text: self.master_date_text.clone(),
            pp9: &pp9,
            outline_id: Some(m.slide_id),
            kern: parent.kern.as_deref(),
        };
        let inherited = self.p.masters.get(parent.index).and_then(|m| m.background.clone());
        let background = if atom.follow_master_background {
            self.rescheme_master_background(d, &atom, &scope, inherited.clone())
        } else {
            drawing.background.as_ref().and_then(|b| self.background(b, &scope))
        };
        scope.solid_white_background =
            solid_white_background(background.as_ref().or_else(|| atom.follow_master_background.then_some(inherited.as_ref()).flatten()));
        let mut shapes: Vec<Shape> =
            drawing.shapes.iter().filter(|r| r.placeholder.is_none_or(|p| p.kind == 0)).filter_map(|r| self.shape(r, &scope, 0, TOP)).collect();
        self.glue_connectors(&mut shapes, &drawing.rules);
        // Its placeholders follow the main master's title layout, with ids of their own.
        let base = self
            .p
            .masters
            .get(parent.index)
            .and_then(|m| m.layouts.iter().find(|l| l.kind == LayoutType::Title))
            .map(|l| l.shapes.clone())
            .unwrap_or_default();
        // Its own date, footer, slide number and header anchors win over the main master's; so does
        // the text anchor of its other placeholders (title, subtitle...).
        let own: Vec<(PhType, Option<Xfrm>, &Props<'a>, bool, FooterFormat)> = drawing
            .shapes
            .iter()
            .filter_map(|r| {
                let kind = r.placeholder.filter(|p| p.kind != 0).and_then(|p| ph_type(p.kind))?;
                let x = r.anchor.map(|a| xfrm(&a, TOP, 0.0, false, false));
                Some((kind, x, &r.props, self.stores_anchor(r), self.own_footer_format(r, &scope)))
            })
            .collect();
        let texts: Vec<(PhType, Vec<Paragraph>)> = drawing
            .shapes
            .iter()
            .filter_map(|r| {
                let kind = r.placeholder.filter(|p| p.kind != 0).and_then(|p| ph_type(p.kind))?;
                Some((kind, self.stored_field_text(r, &scope, kind)?))
            })
            .collect();
        let mut placeholders = Vec::with_capacity(base.len());
        for mut s in base {
            let Some(id) = self.alloc() else { break };
            s.id = ShapeId(id);
            if let Some((_, paragraphs)) = s.ph_type().and_then(|t| texts.iter().find(|(k, _)| *k == t))
                && let Some(text) = s.text.as_mut()
            {
                text.paragraphs.clone_from(paragraphs);
            }
            if let Some(x) = s
                .ph_type()
                .filter(|t| is_footer_family(*t))
                .and_then(|t| own.iter().find(|(k, x, _, _, _)| x.is_some() && same_family(*k, t)))
                .and_then(|(_, x, _, _, _)| *x)
            {
                s.xfrm = Some(x);
            }
            // And so do the text-box properties and text formatting they store themselves.
            if let Some((kind, _, props, anchored, format)) = s.ph_type().and_then(|t| own.iter().find(|(k, _, _, _, _)| same_family(*k, t)))
                && let Some(text) = s.text.as_mut()
            {
                default_anchor(*anchored, &mut text.body);
                if is_footer_family(*kind) {
                    stored_body_props(props, &mut text.body);
                    format.apply(&mut text.list_style);
                } else {
                    stored_anchor(props, &mut text.body);
                }
            }
            placeholders.push(s);
        }
        let Some(master) = self.p.masters.get_mut(parent.index) else { return };
        Arc::make_mut(master).layouts.push(Layout {
            id: LayoutId(id),
            name: crate::names::slide_name(&m.rec).unwrap_or_else(|| "Title Master".into()),
            kind: LayoutType::Title,
            shapes: shapes.into_iter().chain(placeholders).collect(),
            background,
            show_master_shapes: atom.follow_master_objects,
            ..Default::default()
        });
        masters.insert(m.slide_id, MasterInfo { layout: Some(LayoutId(id)), ids, scheme, pp9, ..parent });
    }

    /// The background of a slide or title master that follows its master's background
    /// (`fMasterBackground`) but not its colour scheme (`fMasterScheme`, [MS-PPT] 2.4.4): the
    /// followed master's background shape with its scheme colours taken from `scope`'s scheme.
    /// `None` when that is what it inherits anyway.
    fn rescheme_master_background(&mut self, d: &Doc<'a>, atom: &doc::SlideAtom, scope: &Scope, inherited: Option<Background>) -> Option<Background> {
        if atom.follow_master_scheme {
            return None;
        }
        // The master whose stored background is shown: a title master that follows its own
        // master's background passes it on. Bounded, as master ids in the file may form a cycle.
        let mut id = atom.master_id;
        let mut source = None;
        for _ in 0..4 {
            let Some(m) = d.masters.iter().find(|m| m.slide_id == id) else { break };
            let a = doc::slide_atom(&m.rec);
            if m.rec.kind != rt::MAIN_MASTER && a.follow_master_background {
                id = a.master_id;
                continue;
            }
            source = Some(m);
            break;
        }
        let raw = draw::drawing(&source?.rec).background?;
        let own = self.background(&raw, scope)?;
        (Some(&own) != inherited.as_ref()).then_some(own)
    }

    /// Glue each connector of a just-converted drawing to the shapes its connector rule names
    /// ([MS-ODRAW] 2.2.36), then forget the drawing's shape ids.
    fn glue_connectors(&mut self, shapes: &mut [Shape], rules: &[draw::ConnectorRule]) {
        let ids = std::mem::take(&mut self.spids);
        if rules.is_empty() {
            return;
        }
        // The last rule for a connector wins.
        let mut by_connector: HashMap<ShapeId, &draw::ConnectorRule> = HashMap::new();
        for rule in rules {
            if let Some(&c) = ids.get(&rule.spid_c) {
                by_connector.insert(c, rule);
            }
        }
        glue_tree(shapes, &by_connector, &ids, 0);
    }

    /// The notes master and handout master ([MS-PPT] 2.5.6, 2.5.8), when the document names them.
    fn notes_and_handout_masters(&mut self, d: &Doc<'a>, environment: Option<Rec<'a>>, masters: &HashMap<u32, MasterInfo>) {
        let first = masters.values().min_by_key(|m| m.index).map_or(DEFAULT_SCHEME, |m| m.scheme);
        if let Some(rec) = &d.notes_master {
            self.p.notes_master = self.aux_master(rec, environment, first, "Notes Master").map(Arc::new);
        }
        if let Some(rec) = &d.handout_master {
            self.p.handout_master = self.aux_master(rec, environment, first, "Handout Master").map(Arc::new);
        }
    }

    /// A notes or handout master: its own colours (else `fallback`), background and shapes, the
    /// placeholders keeping their kind.
    fn aux_master(&mut self, rec: &Rec<'a>, environment: Option<Rec<'a>>, fallback: Scheme, name: &str) -> Option<Master> {
        let scheme = scheme_of(rec).unwrap_or(fallback);
        let styles = StyleSheet::new(environment, Some(rec));
        let theme = self.theme(&scheme, &styles);
        let id = MasterId(self.alloc()?);
        self.shape_masters = [None; 2];
        let drawing = draw::drawing(rec);
        let pp9 = crate::pp9::master_ppt9(rec);
        let mut scope = Scope {
            scheme,
            solid_white_background: false,
            styles: &styles,
            outline: &[],
            master: false,
            date_kind: None,
            footer: None,
            date_text: None,
            pp9: &pp9,
            outline_id: None,
            kern: None,
        };
        let background = drawing.background.as_ref().and_then(|b| self.background(b, &scope));
        scope.solid_white_background = solid_white_background(background.as_ref());
        self.builds.clear();
        let mut shapes: Vec<Shape> = drawing.shapes.iter().filter_map(|r| self.shape(r, &scope, 0, TOP)).collect();
        self.builds.clear();
        self.glue_connectors(&mut shapes, &drawing.rules);
        let body_style = self.list_style(&styles, ty::NOTES, &scheme, scope.solid_white_background, None);
        Some(Master {
            id,
            name: crate::names::slide_name(rec).unwrap_or_else(|| name.into()),
            theme,
            shapes,
            background,
            body_style,
            ..Default::default()
        })
    }

    fn remember_master_props(&mut self, master: u32, shapes: &[RawShape<'a>], depth: usize) {
        if depth > MAX_DEPTH {
            return;
        }
        for s in shapes {
            self.master_props.insert((master, s.spid), s.props.clone());
            self.remember_master_props(master, &s.children, depth + 1);
        }
    }

    /// The master shape a shape inherits from (`hspMaster`), looked up in the drawing's own
    /// master, then a title master's main master.
    pub(crate) fn master_shape(&self, raw: &RawShape<'a>) -> Option<&Props<'a>> {
        let spid = raw.props.get(prop::HSP_MASTER)?;
        self.shape_masters.iter().flatten().find_map(|&master| self.master_props.get(&(master, spid)))
    }

    /// A theme carrying the master's colours and fonts, so shapes added later match the deck.
    fn theme(&self, scheme: &Scheme, styles: &StyleSheet) -> Theme {
        let mut t = Theme { name: "Imported".into(), ..Default::default() };
        for (slot, i) in [
            (SchemeSlot::Lt1, 0),
            (SchemeSlot::Dk1, 1),
            (SchemeSlot::Lt2, 2),
            (SchemeSlot::Dk2, 3),
            (SchemeSlot::Accent1, 4),
            (SchemeSlot::Accent2, 5),
            (SchemeSlot::Hlink, 6),
            (SchemeSlot::FolHlink, 7),
        ] {
            if let Some(c) = scheme.get(i) {
                t.colors.set(slot, *c);
            }
        }
        if let Some(f) = styles.resolve(ty::TITLE, 0).1.font.and_then(|i| self.fonts.get(usize::from(i))) {
            t.fonts.major.latin = f.clone();
        }
        if let Some(f) = styles.resolve(ty::BODY, 0).1.font.and_then(|i| self.fonts.get(usize::from(i))) {
            t.fonts.minor.latin = f.clone();
        }
        t
    }

    /// The master text style of `text_type`. `kern` is the master's round-trip text style kerning,
    /// which replaces the legacy default when present.
    fn list_style(&self, styles: &StyleSheet, text_type: u32, scheme: &Scheme, solid_white_background: bool, kern: Option<&KernStyles>) -> ListStyle {
        let mut ls = ListStyle::default();
        for level in 0..5u8 {
            let (pf, cf) = styles.resolve(text_type, level);
            let mut run = self.run_props(&cf, scheme, None, solid_white_background);
            if let Some(k) = kern {
                run.kern = k.of(text_type, level);
            }
            let para = self.para_props(&pf, &crate::pp9::Pf9::default(), scheme, run.size.unwrap_or(18.0));
            ls.set(level, LevelStyle { para, run });
        }
        ls
    }

    fn slide(
        &mut self,
        d: &Doc<'a>,
        s: &Listed<'a>,
        id: SlideId,
        masters: &HashMap<u32, MasterInfo>,
        notes_of: &HashMap<u32, usize>,
    ) -> Option<Slide> {
        let atom = doc::slide_atom(&s.rec);
        // A slide naming no known master falls back to the first main master. A title master shares
        // its main master's index, so leaving it in would make the HashMap's order pick between them.
        let first_main = || masters.values().filter(|m| m.layout.is_none()).min_by_key(|m| m.index);
        let info = masters.get(&atom.master_id).or_else(first_main).cloned();
        let (index, master_scheme, styles, title_layout, pp9, kern) = match &info {
            Some(m) => (m.index, m.scheme, m.styles.clone(), m.layout, m.pp9.clone(), m.kern.clone()),
            None => (0, DEFAULT_SCHEME, Arc::new(StyleSheet::new(d.document.child(rt::ENVIRONMENT), None)), None, Arc::default(), None),
        };
        self.shape_masters = info.as_ref().map_or([None; 2], |m| m.ids);
        let scheme = if atom.follow_master_scheme { master_scheme } else { scheme_of(&s.rec).unwrap_or(master_scheme) };
        let layout = title_layout.or_else(|| {
            let kind = layout_kind(atom.geom);
            let m = self.p.masters.get(index)?;
            m.layouts.iter().find(|l| l.kind == kind).or_else(|| m.layouts.first()).map(|l| l.id)
        })?;
        let drawing = draw::drawing(&s.rec);
        // Literal footer text belongs to the followed master's box, including title masters.
        let master_hf = self.master_hf.get(&atom.master_id);
        // A followed master's literal date (no date field) stays literal even with an automatic date.
        let literal_master_date = master_hf.filter(|t| !t.date_has_field).and_then(|t| t.date.clone());
        let header_footer = doc::headers_footers_in(&s.rec, 0).or_else(|| doc::headers_footers(d, 3)).map(|hf| match master_hf {
            Some(text) => text.fill(hf),
            None => hf,
        });
        let mut scope = Scope {
            scheme,
            solid_white_background: false,
            styles: &styles,
            outline: &s.outline,
            master: false,
            date_kind: header_footer.as_ref().map(|hf| hf.atom.date_kind()),
            // The FooterAtom itself, not the master's footer text `header_footer` carries.
            footer: doc::headers_footers_in(&s.rec, 0).or_else(|| doc::headers_footers(d, 3)).as_ref().and_then(footer_field_text),
            date_text: header_footer.as_ref().and_then(hf_date_text),
            pp9: &pp9,
            outline_id: Some(s.slide_id),
            kern: kern.as_deref(),
        };
        let inherited = self
            .p
            .masters
            .get(index)
            .and_then(|m| m.layouts.iter().find(|l| l.id == layout).and_then(|l| l.background.clone()).or_else(|| m.background.clone()));
        let background = if atom.follow_master_background {
            self.rescheme_master_background(d, &atom, &scope, inherited.clone())
        } else {
            drawing.background.as_ref().and_then(|b| self.background(b, &scope))
        };
        scope.solid_white_background =
            solid_white_background(background.as_ref().or_else(|| atom.follow_master_background.then_some(inherited.as_ref()).flatten()));
        self.builds.clear();
        self.master_builds = info.as_ref().map_or_else(|| Arc::new([]) as Arc<[_]>, |m| m.builds.clone());
        self.pp10_spids.clear();
        let mut shapes: Vec<Shape> = drawing.shapes.iter().filter_map(|r| self.shape(r, &scope, 0, TOP)).collect();
        self.glue_connectors(&mut shapes, &drawing.rules);
        let builds = std::mem::take(&mut self.builds);
        let mut animations = crate::pp10::animations(&s.rec, &std::mem::take(&mut self.pp10_spids), &shapes, &scheme);
        if animations.is_empty() {
            animations = crate::anim::animations(builds, &shapes, &scheme, &self.sounds);
        }
        let show_info = s.rec.child(rt::SLIDE_SHOW_SLIDE_INFO);
        let hidden = show_info.as_ref().and_then(|i| i.u16(10)).is_some_and(|f| f & 0x4 != 0);
        let transition = show_info.as_ref().and_then(|i| transition::read(i, &self.sounds));
        let notes_page = notes_of.get(&s.slide_id).and_then(|&i| d.notes.get(i));
        let notes = notes_page.map(|n| self.notes(n, &styles, scheme)).unwrap_or_default();
        let number = self.p.first_slide_number.saturating_add(u32::try_from(self.p.slides.len()).unwrap_or(u32::MAX));
        if let Some(hf) = &header_footer {
            // A slide that omits master graphics ([MS-PPT] 2.4.5 fMasterObjects = 0), or a title-layout
            // slide (SL_TitleSlide) in a deck that hides them on title slides, shows none of them.
            let omit_title = atom.geom == 0 && d.document_atom().is_some_and(|a| a.omit_title_place);
            let allowed = if !atom.follow_master_objects || omit_title {
                [false; 3]
            } else if title_layout.is_some() {
                title_footer_kinds(d, atom.master_id)
            } else {
                [true; 3]
            };
            self.footer_shapes(&mut shapes, hf, number, Some(index), allowed, literal_master_date.as_deref());
        }
        let mut notes_shapes = Vec::new();
        if notes_page.is_some()
            && let Some(hf) = doc::headers_footers(d, 4)
        {
            self.footer_shapes(&mut notes_shapes, &hf, number, None, [true; 3], None);
        }
        Some(Slide {
            id,
            layout,
            shapes,
            background,
            hidden,
            show_master_shapes: atom.follow_master_objects,
            notes,
            notes_shapes,
            animations,
            transition,
            name: crate::names::slide_name(&s.rec).unwrap_or_default(),
            comments: crate::comments::slide_comments(&s.rec),
            ..Default::default()
        })
    }

    /// The paragraphs a master's slide number or date placeholder stores, when they hold text other
    /// than the field and white space (a slide number "VI - *", the `*` marked by its
    /// `SlideNumberMCAtom`; a date box may hold such a slide number caption too). `None` keeps the default bare field, also when the text holds no field.
    /// A footer counts its slide number field ("Module 3<TAB>Slide *").
    fn stored_field_text(&mut self, raw: &RawShape<'a>, scope: &Scope, kind: PhType) -> Option<Vec<Paragraph>> {
        if !matches!(kind, PhType::SlideNum | PhType::Date | PhType::Footer) {
            return None;
        }
        let block = self.text_block(raw, scope)?;
        // Text without the placeholder's own field (no metacharacter atom) keeps the default field.
        let own_field = |k: &FieldKind| match kind {
            PhType::SlideNum | PhType::Footer => *k == FieldKind::SlideNumber,
            // A date box can hold a slide number caption ("Slide *") instead of a date.
            _ => matches!(k, FieldKind::DateTime(_) | FieldKind::SlideNumber),
        };
        if !block.fields.iter().any(|(_, k)| own_field(k)) {
            return None;
        }
        let literal = block.chars.iter().enumerate().any(|(i, &c)| {
            let field = u32::try_from(i).is_ok_and(|i| block.fields.iter().any(|(at, _)| *at == i));
            !field && char::from_u32(u32::from(c)).is_some_and(|c| !c.is_whitespace() && !c.is_control())
        });
        if !literal {
            return None;
        }
        Some(self.text_body(&block, scope, &raw.props, true, TextContext::Placeholder).paragraphs)
    }

    /// Slides inherit geometry from their model master; notes use the page's default positions.
    /// `allowed` says whether the date, footer and slide number may appear at all.
    fn footer_shapes(
        &mut self,
        shapes: &mut Vec<Shape>,
        hf: &doc::HeadersFooters,
        number: u32,
        master: Option<usize>,
        allowed: [bool; 3],
        literal_master_date: Option<&str>,
    ) {
        let [date, footer, slide_number] = allowed;
        // These come from the master, which draws beneath the slide: they go in front of every
        // shape the slide stores, so the slide's own content covers them.
        let mut added = Vec::new();
        for (idx, kind, enabled) in [
            (0, PhType::Date, date && hf.atom.has_date()),
            (1, PhType::Footer, footer && hf.atom.has_footer()),
            (2, PhType::SlideNum, slide_number && hf.atom.has_slide_number()),
            (3, PhType::Header, master.is_none() && hf.atom.has_header()),
        ] {
            if !enabled || shapes.iter().any(|s| s.ph_type() == Some(kind)) {
                continue;
            }
            let (ph, name, numbered) = if let Some(index) = master {
                let Some(template) = self.p.masters.get(index).and_then(|m| m.shapes.iter().find(|s| s.ph_type() == Some(kind))) else { continue };
                // The slide shows the master's date text: an empty master date box shows no date.
                if kind == PhType::Date && !hf.atom.has_user_date() && self.blank_date_masters.contains(&index) {
                    continue;
                }
                (template.ph.clone(), template.name.clone(), numbered_text(template, number))
            } else {
                (Some(Placeholder { kind, idx, ..Default::default() }), format!("{kind:?}"), None)
            };
            let text = match kind {
                PhType::SlideNum if numbered.is_some() => numbered.unwrap_or_default(),
                // A master date box holding a slide number caption ("Slide *") draws it numbered,
                // whatever the date setting.
                PhType::Date if numbered.as_ref().is_some_and(has_slide_number_field) => numbered.unwrap_or_default(),
                PhType::Date if hf.atom.has_user_date() => TextBody::from_text(&hf.user_date),
                // An automatic setting cannot turn a master's literal date into a live field.
                PhType::Date if master.is_some() && literal_master_date.is_some() => TextBody::from_text(literal_master_date.unwrap_or_default()),
                // Master footer text around a slide number field keeps the field, numbered.
                PhType::Footer => numbered.filter(has_slide_number_field).unwrap_or_else(|| TextBody::from_text(&hf.footer)),
                PhType::Header => TextBody::from_text(&hf.header),
                _ => TextBody {
                    paragraphs: vec![Paragraph {
                        runs: vec![Run {
                            text: if kind == PhType::SlideNum { number.to_string() } else { String::new() },
                            kind: RunKind::Field { field: if kind == PhType::SlideNum { "slidenum".into() } else { hf.atom.date_kind() } },
                            props: RunProps::default(),
                            field_id: None,
                            field_ppr: None,
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            };
            let Some(id) = self.alloc() else { break };
            added.push(Shape { id: ShapeId(id), ph, name, text: Some(text), ..Default::default() });
        }
        shapes.splice(0..0, added);
    }

    /// The text of a notes page's notes placeholder.
    fn notes(&mut self, n: &Listed<'a>, styles: &StyleSheet, scheme: Scheme) -> TextBody {
        // A notes page has no imported master, so its shapes inherit no master shape.
        let slide_masters = std::mem::take(&mut self.shape_masters);
        let body = self.notes_body(n, styles, scheme);
        self.shape_masters = slide_masters;
        body
    }

    fn notes_body(&mut self, n: &Listed<'a>, styles: &StyleSheet, scheme: Scheme) -> TextBody {
        let drawing = draw::drawing(&n.rec);
        let pp9 = crate::pp9::MasterPp9::default();
        let mut scope = Scope {
            scheme,
            solid_white_background: false,
            styles,
            outline: &n.outline,
            master: false,
            date_kind: None,
            footer: None,
            date_text: None,
            pp9: &pp9,
            outline_id: Some(n.slide_id),
            kern: None,
        };
        let follows_master = n.rec.child(rt::NOTES_ATOM).and_then(|a| a.u16(4)).is_none_or(|flags| flags & 0x4 != 0);
        let background = if follows_master {
            self.p.notes_master.as_ref().and_then(|m| m.background.clone())
        } else {
            drawing.background.as_ref().and_then(|b| self.background(b, &scope))
        };
        scope.solid_white_background = solid_white_background(background.as_ref());
        for raw in &drawing.shapes {
            let Some(block) = self.text_block(raw, &scope) else { continue };
            // The notes body placeholder; a slide number or header placeholder on the page isn't notes.
            let is_notes = match raw.placeholder.filter(|p| p.kind != 0) {
                Some(p) => matches!(p.kind, 0x06 | 0x0C),
                None => block.text_type == ty::NOTES,
            };
            if is_notes {
                let mut body = self.text_body(&block, &scope, &raw.props, true, TextContext::Placeholder);
                body.body = BodyProps::default();
                return body;
            }
        }
        TextBody::default()
    }

    fn background(&mut self, raw: &RawShape<'a>, scope: &Scope) -> Option<Background> {
        let props = self.props_of(raw, false);
        let fill = self.fill(&props, scope, true, None)?;
        Some(Background::fill(fill))
    }

    /// The shape's properties with what it inherits: its master shape's, then (for placeholders
    /// and text boxes) no fill and no line, then the drawing defaults (except the text anchor of a
    /// text box, which is top unless the box or its master shape stores one, its missing insets,
    /// which use the property defaults for non-placeholder text boxes, and the fill colour of
    /// a background, text box or autoshape, i.e. any stored shape that is not a placeholder, which
    /// is white unless the shape or its master shape stores one). A stored shape's fill type,
    /// fill back colour, shadow and 3-D are their property defaults (solid, white, none, flat)
    /// unless the shape or its master shape stores them.
    fn props_of(&self, raw: &RawShape<'a>, unfilled: bool) -> Props<'a> {
        let stored = raw.placeholder.is_none_or(|p| p.kind == 0);
        self.props_with(raw, unfilled, raw.background || stored)
    }

    /// A table cell's properties: as [`Self::props_of`], with the fill colour white unless the
    /// cell or its master shape stores one, as for a background, text box or autoshape.
    pub(crate) fn cell_props(&self, raw: &RawShape<'a>) -> Props<'a> {
        self.props_with(raw, false, true)
    }

    /// [`Self::props_of`], with `white_fill` saying whether a missing `fillColor` is white rather
    /// than the drawing defaults' colour.
    fn props_with(&self, raw: &RawShape<'a>, unfilled: bool, white_fill: bool) -> Props<'a> {
        let mut props = raw.props.clone();
        if let Some(m) = self.master_shape(raw) {
            props.inherit(m);
        }
        if unfilled {
            props.inherit(&no_fill_no_line());
        } else if raw.shape_type == PICTURE_FRAME {
            // The drawing defaults describe newly drawn autoshapes. A picture frame that turns
            // neither its fill nor its line on itself (or through its master shape) has neither.
            let mut none = Props::default();
            if props.flag(prop::FILL_BOOLS, 4).is_none() {
                none.set(prop::FILL_BOOLS, 0x0010_0000);
            }
            if props.flag(prop::LINE_BOOLS, 3).is_none() {
                none.set(prop::LINE_BOOLS, 0x0008_0000);
            }
            props.inherit(&none);
        }
        if raw.placeholder.is_some_and(|p| p.kind != 0) && props.get(prop::WRAP_TEXT).is_none() {
            // Drawing defaults describe newly drawn shapes, not placeholders. Keep the
            // square-wrap default unless the placeholder or its master specifies a mode.
            props.set(prop::WRAP_TEXT, 0);
        }
        if raw.placeholder.is_none_or(|p| p.kind == 0) && props.get(prop::ANCHOR_TEXT).is_none() {
            // A stored shape (not a placeholder) without an anchor of its own or from its master
            // shape is top-anchored, the property's default ([MS-ODRAW] 2.3.21.2), whatever anchor
            // the drawing defaults give newly drawn shapes.
            props.set(prop::ANCHOR_TEXT, 0);
        }
        if raw.shape_type == 202 && raw.placeholder.is_none_or(|p| p.kind == 0) {
            // Text boxes use the inset property defaults ([MS-ODRAW] 2.3.21), not the
            // drawing defaults for autoshapes. Own and master-shape insets still win.
            for (id, default) in [(prop::TEXT_LEFT, 91440), (prop::TEXT_TOP, 45720), (prop::TEXT_RIGHT, 91440), (prop::TEXT_BOTTOM, 45720)] {
                if props.get(id).is_none() {
                    props.set(id, default);
                }
            }
        }
        if white_fill && props.get(prop::FILL_COLOR).is_none() {
            // A stored background, text box, autoshape or table cell without a `fillColor` of its
            // own or from its master shape is filled in that property's default, white
            // ([MS-ODRAW] 2.3.7.2), whatever fill colour the drawing defaults give newly drawn
            // shapes. Whether it is filled at all still follows fFilled as resolved below.
            props.set(prop::FILL_COLOR, 0x00FF_FFFF);
        }
        if props.get(prop::FILL_TYPE).is_none() {
            // A stored shape without a `fillType` of its own or from its master shape is solid,
            // the property's default ([MS-ODRAW] 2.3.7.1), whatever pattern, gradient or picture
            // fill the drawing defaults give newly drawn shapes.
            props.set(prop::FILL_TYPE, 0);
        }
        if props.get(prop::FILL_BACK_COLOR).is_none() {
            // A stored shape without a `fillBackColor` of its own or from its master shape uses
            // that property's default, white ([MS-ODRAW] 2.3.7.4), so a gradient ends in white
            // whatever back colour the drawing defaults give newly drawn shapes.
            props.set(prop::FILL_BACK_COLOR, 0x00FF_FFFF);
        }
        if props.get(prop::SHADOW_BOOLS).is_none() {
            // A stored shape without `shadowStyleBooleanProperties` of its own or from its master
            // shape has no shadow, the property's default (fShadow = 0, [MS-ODRAW] 2.3.13.23),
            // whatever shadow the drawing defaults give newly drawn shapes. Only fShadow is fixed:
            // the defaults' other shadow bits still apply.
            props.set(prop::SHADOW_BOOLS, 0x0002_0000);
        }
        if props.get(prop::THREE_D_OBJECT_BOOLS).is_none() {
            // Likewise 3-D: a stored shape without `ThreeDObjectBooleanProperties` of its own or
            // from its master shape is flat (f3D = 0, [MS-ODRAW] 2.3.16.12), whatever the drawing
            // defaults say.
            props.set(prop::THREE_D_OBJECT_BOOLS, 0x0008_0000);
        }
        props.inherit(&self.defaults);
        props
    }

    /// The shape's wrap mode (`WrapText`, [MS-ODRAW] 2.3.21.4) from its own properties, then its
    /// master shape's. The drawing defaults describe newly drawn shapes: PowerPoint wraps the text
    /// of a stored shape without its own wrap mode even when the defaults say `msowrapNone`.
    fn own_wrap_mode(&self, raw: &RawShape<'a>) -> Option<u32> {
        raw.props.get(prop::WRAP_TEXT).or_else(|| self.master_shape(raw).and_then(|m| m.get(prop::WRAP_TEXT)))
    }

    /// The shape's line colour (`lineColor`, [MS-ODRAW] 2.3.8.1) from its own properties, then its
    /// master shape's, ignoring the drawing defaults.
    pub(crate) fn own_line_colour(&self, raw: &RawShape<'a>) -> Option<u32> {
        raw.props.get(prop::LINE_COLOR).or_else(|| self.master_shape(raw).and_then(|m| m.get(prop::LINE_COLOR)))
    }

    /// Whether a slide placeholder takes its text anchor from the drawing defaults. It does not:
    /// those describe newly drawn shapes, and a placeholder without an `AnchorText` of its own or
    /// from its master shape keeps its master placeholder's anchor.
    fn anchor_from_defaults(&self, raw: &RawShape<'a>) -> bool {
        if raw.placeholder.is_none_or(|p| p.kind == 0) {
            return true;
        }
        self.stores_anchor(raw)
    }

    /// Whether a shape stores an `AnchorText`, itself or through its master shape (`hspMaster`).
    fn stores_anchor(&self, raw: &RawShape<'a>) -> bool {
        raw.props.get(prop::ANCHOR_TEXT).is_some() || self.master_shape(raw).is_some_and(|m| m.get(prop::ANCHOR_TEXT).is_some())
    }

    fn shape(&mut self, raw: &RawShape<'a>, scope: &Scope, depth: usize, map: Map) -> Option<Shape> {
        if raw.deleted || depth > MAX_DEPTH {
            return None;
        }
        let ph = raw.placeholder.filter(|p| p.kind != 0);
        let mut props = self.props_of(raw, ph.is_some());
        if raw.placeholder.is_none_or(|p| p.kind == 0) && self.own_line_colour(raw).is_none() {
            // PowerPoint draws every stored non-placeholder shape (straight lines, text boxes,
            // autoshapes, pictures) without a line colour of its own (or from its master shape) in
            // `lineColor`'s default, black ([MS-ODRAW] 2.3.8.1), not in the colour the drawing
            // defaults give newly drawn shapes.
            props.set(prop::LINE_COLOR, 0);
        }
        let anchor_from_defaults = self.anchor_from_defaults(raw);
        let rot = props.fixed(prop::ROTATION).unwrap_or(0.0);
        let anchor = raw.anchor?;
        let mut s = Shape {
            id: ShapeId(self.alloc()?),
            name: props.string(prop::NAME).unwrap_or_else(|| default_name(raw)),
            xfrm: Some(xfrm(&anchor, map, rot, raw.flip_h, raw.flip_v)),
            descr: props.string(prop::DESCRIPTION).unwrap_or_default(),
            hidden: props.flag(prop::GROUP_BOOLS, 1).unwrap_or(false),
            click: raw.click.and_then(|r| crate::action::hyperlink(&r, &self.links, &self.slide_ids, &self.sounds)),
            hover: raw.hover.and_then(|r| crate::action::hyperlink(&r, &self.links, &self.slide_ids, &self.sounds)),
            ..Default::default()
        };
        self.spids.insert(raw.spid, s.id);
        if let Some(b) = raw.anim.and_then(|b| crate::anim::resolve(b, ph.map(|p| p.kind), &self.master_builds)) {
            self.builds.push((b, s.id));
        }
        self.pp10_spids.push((raw.spid, s.id));
        if raw.is_group {
            // Children are placed in slide points; the group's child space is its own box.
            let at = s.xfrm.unwrap_or_default();
            let inner = Map::into_group(&at, &raw.group_rect.unwrap_or(anchor));
            if table::is_table(raw)
                && let Some(t) = self.table(raw, scope, inner, rot)
            {
                s.kind = ShapeKind::Table(t);
                return Some(s);
            }
            let children = raw.children.iter().filter_map(|c| self.shape(c, scope, depth + 1, inner)).collect();
            let child = Xfrm::new(at.x, at.y, at.w, at.h);
            s.kind = ShapeKind::Group { children, child };
            return Some(s);
        }
        if !scope.master
            && let Some(ph) = ph
            && let Some(kind) = ph_type(ph.kind)
        {
            s.ph = Some(Placeholder { kind, idx: ph.position, ..Default::default() });
        }
        // The shape's own size (the anchor box is turned for some rotations) sets its adjust values.
        let (w, h) = s.xfrm.map_or((1.0, 1.0), |x| (x.w, x.h));
        s.geom = geom::geometry_in(raw.shape_type, &props, w, h);
        if geom::is_connector(raw.shape_type) {
            s.kind = ShapeKind::Connector { start: None, end: None };
        }
        // A picture: a picture frame, or any shape showing a picture (an OLE object's preview).
        let mut preview = false;
        if let Some(pib) = props.get(prop::PIB).filter(|&i| i > 0)
            && let Some(media) = self.media(pib as usize)
        {
            // Scheme destinations (toIndex) come from the scheme of the sheet holding the shape; equal
            // recoloured bytes share one media item, so each distinct resolved recolour gets its own.
            let scheme = scope.scheme.map(|c| [c.r, c.g, c.b]);
            let media = raw.recolor.as_ref().and_then(|atom| self.recolored(media, &atom.resolve(&scheme))).unwrap_or(media);
            let crop = |id| props.fixed(id).unwrap_or(0.0).clamp(-1.0, 1.0);
            s.kind = ShapeKind::Picture {
                fill: PictureFill {
                    media,
                    crop: [crop(prop::CROP_LEFT), crop(prop::CROP_TOP), crop(prop::CROP_RIGHT), crop(prop::CROP_BOTTOM)],
                    adjust: self.picture_adjust(&props, scope),
                    ..Default::default()
                },
            };
            preview = true;
            // An embedded OLE object showing that preview stays an object.
            if let Some(kind) = raw.ex_obj_ref.and_then(|id| self.ole_object(id, media, &s)) {
                s.kind = kind;
            }
        }
        let mut clip_shape = false;
        if let Some((media, clip)) = raw.ex_obj_ref.and_then(|id| self.linked_clip(id)) {
            clip_shape = true;
            let poster = match &s.kind {
                ShapeKind::Picture { fill } => Some(fill.media),
                _ => None,
            };
            s.kind = ShapeKind::Media(deckcraft_model::MediaClip { media, poster, ..clip });
        }
        let mut fill = self.fill(&props, scope, false, Some((w, h))).unwrap_or(Fill::None);
        let rot = s.xfrm.as_ref().map_or(0.0, |x| x.rot);
        unflip_linear_gradient(&mut fill, raw.flip_h, raw.flip_v, rot);
        s.fill = Some(fill);
        s.line = Some(self.line(&props, scope));
        if raw.ole_shape && raw.ex_obj_ref.is_some() && !preview && !clip_shape {
            // An object shape without a usable preview picture (no `pib`, or a blip that does not
            // load; MS-OLEDS 2.3.4 has nothing to draw): PowerPoint draws the empty object frame,
            // a box filled solid white (it hides what lies under it) with a black hairline on the
            // anchor, whatever the shape's fill and line say (measured in PowerPoint's PDFs).
            s.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(255, 255, 255))));
            s.line = Some(Line::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0)), OLE_FRAME_WIDTH));
        } else if raw.shape_type == PICTURE_FRAME && !preview && !clip_shape && props.get(prop::PIB).is_some_and(|i| i > 0) {
            // A picture frame whose `pib` names a blip that does not load (no entry, a deleted entry
            // of size 0, or bytes that do not decode): PowerPoint draws an empty picture box, a white
            // fill with a black hairline on the anchor, whatever the shape's fill and line say.
            s.fill = Some(Fill::solid(ColorRef::rgb(Rgba::rgb(255, 255, 255))));
            s.line = Some(Line::solid(ColorRef::rgb(Rgba::rgb(0, 0, 0)), OLE_FRAME_WIDTH));
        }
        let art = wordart::word_art(raw.shape_type, &props);
        // A WordArt's shadow falls from its letters (put on the runs below), not from its box.
        let mut letter_shadow = None;
        if let Some(shadow) = self.shadow(&props, scope) {
            if art.is_some() {
                letter_shadow = Some(shadow);
            } else {
                s.effects = Some(Effects { outer_shadow: Some(shadow), ..Default::default() });
            }
        }
        // 3-D: on the text for WordArt, whose letters are what is drawn in 3-D, whatever the camera.
        let mut text3d = None;
        if let Some(raw3d) = self.three_d(&props, scope, art.is_some()) {
            if art.is_some() {
                text3d = Some(raw3d);
            } else {
                s.effects.get_or_insert_with(Effects::default).raw3d = Some(raw3d);
            }
        }
        if let Some(art) = art {
            // WordArt: the letters carry the shape's fill and line; the box itself is not drawn.
            let letters = RunProps {
                font: art.font,
                size: Some(art.size),
                bold: art.bold,
                italic: art.italic,
                underline: art.underline.map(|u| if u { "sng" } else { "none" }.into()),
                strike: art.strike.map(|v| if v { Strike::Single } else { Strike::None }),
                fill: s.fill.replace(Fill::None),
                outline: s.line.replace(Line::none()),
                spacing: art.spacing,
                shadow: letter_shadow,
                ..Default::default()
            };
            let align = Some(art.align);
            let paragraphs = art
                .lines
                .into_iter()
                .map(|t| {
                    let mut para = Paragraph { runs: vec![Run::with(t, letters.clone())], ..Default::default() };
                    para.props.align = align;
                    para
                })
                .collect();
            let mut body = self.text_body(
                &TextBlock::default(),
                scope,
                &props,
                anchor_from_defaults,
                if ph.is_some() { TextContext::Placeholder } else { TextContext::TextBox },
            );
            body.body.warp = Some(art.warp.into());
            body.body.warp_adj = wordart::warp_adj(raw.shape_type, &props);
            body.body.from_word_art = Some(true);
            body.body.wrap = Some(false);
            body.body.raw3d = text3d;
            s.text = Some(TextBody { body: body.body, paragraphs, ..Default::default() });
        } else if let Some(block) = self.text_block(raw, scope) {
            let mut body = self.text_body(
                &block,
                scope,
                &props,
                anchor_from_defaults,
                if ph.is_some() { TextContext::Placeholder } else { TextContext::TextBox },
            );
            body.body.wrap = Some(self.own_wrap_mode(raw) != Some(2));
            s.text = Some(body);
        } else if ph.is_some() {
            // An empty placeholder draws nothing (its prompt shows only while editing).
            s.text = Some(TextBody::default());
        }
        Some(s)
    }

    /// The embedded object `ex_obj_id` names, shown by `shape` with `preview`, as a kept
    /// `p:oleObj` frame with its storage; `None` when it is no embedded object with a storage.
    fn ole_object(&mut self, ex_obj_id: u32, preview: MediaId, shape: &Shape) -> Option<ShapeKind> {
        const OLE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/oleObject";
        const IMAGE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
        const OLE_CT: &str = "application/vnd.openxmlformats-officedocument.oleObject";
        let embed = self.embeds.get(&ex_obj_id)?;
        let storage = match self.ole_media.get(&ex_obj_id) {
            Some(m) => *m,
            None => {
                let n = self.ole_media.len() + 1;
                let m = self.p.add_media(&format!("oleObject{n}.bin"), OLE_CT, embed.storage.clone());
                self.ole_media.insert(ex_obj_id, m);
                m
            }
        }?;
        let x = shape.xfrm.unwrap_or_default();
        let emu = |v: f64| if v.is_finite() { (v * EMU).round() as i64 } else { 0 };
        // The preview keeps the shape's picture crop and colour settings, as PowerPoint draws it.
        let (crop, adjust) = match &shape.kind {
            ShapeKind::Picture { fill } => (fill.crop, fill.adjust.clone()),
            _ => ([0.0; 4], PictureAdjust::default()),
        };
        let xml = crate::ole::frame_xml(embed, &shape.name, "rIdOle", "rIdPreview", [emu(x.x), emu(x.y), emu(x.w), emu(x.h)], crop, &adjust);
        let label = [&embed.prog_id, &embed.menu_name].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_else(|| "Object".into());
        Some(ShapeKind::Opaque {
            xml,
            preview: Some(preview),
            label,
            parts: vec![("rIdOle".into(), OLE_REL.into(), storage), ("rIdPreview".into(), IMAGE_REL.into(), preview)],
            external: vec![],
        })
    }

    fn linked_clip(&mut self, id: u32) -> Option<(MediaId, deckcraft_model::MediaClip)> {
        let clip = self.clips.get(&id)?;
        let media = if let Some(media) = self.linked_media.get(&id) {
            *media
        } else {
            let media = MediaId(self.p.alloc_id()?);
            self.p.media.push(deckcraft_model::MediaItem {
                id: media,
                name: crate::media::file_name(&clip.path).into(),
                content_type: crate::media::content_type(&clip.path).into(),
                data: Arc::new(Vec::new()),
                link: Some(clip.path.clone()),
            });
            self.linked_media.insert(id, media);
            media
        };
        Some((
            media,
            deckcraft_model::MediaClip { video: clip.video, loop_play: clip.loop_play, rewind: clip.rewind, volume: 1.0, ..Default::default() },
        ))
    }

    /// A picture's colour mode and transparent colour: Blip Boolean Properties `fPictureGray` and
    /// `fPictureBiLevel` ([MS-ODRAW] 2.3.23), and `pictureTransparent` as a colour change to none.
    fn picture_adjust(&self, props: &Props, scope: &Scope) -> PictureAdjust {
        let gray = props.flag(prop::BLIP_BOOLS, 2).unwrap_or(false);
        let bilevel = props.flag(prop::BLIP_BOOLS, 1).unwrap_or(false);
        PictureAdjust {
            grayscale: gray && !bilevel,
            bilevel: bilevel.then_some(0.5),
            clear_color: props.get(prop::PICTURE_TRANSPARENT).map(|v| self.color(v, props, scope, 0)),
            // [MS-ODRAW] 2.3.23: brightness is signed with 32768 as full; contrast is 16.16 fixed point
            // with 1.0 as unchanged. Washout is stored as exactly these two values.
            brightness: props
                .get(prop::PICTURE_BRIGHTNESS)
                .map_or(0.0, |v| (f64::from(i32::from_le_bytes(v.to_le_bytes())) / 32768.0).clamp(-1.0, 1.0)),
            contrast: props.get(prop::PICTURE_CONTRAST).map_or(0.0, |v| {
                let c = f64::from(v) / 65536.0;
                let k = if c <= 1.0 { c - 1.0 } else { 1.0 - 1.0 / c };
                k.clamp(-1.0, 1.0)
            }),
            ..Default::default()
        }
    }

    fn media(&mut self, pib: usize) -> Option<MediaId> {
        if let Some(m) = self.media.get(&pib) {
            return *m;
        }
        let id =
            self.blips.take(pib.wrapping_sub(1)).and_then(|pic| self.p.add_media(&format!("image{pib}.{}", pic.ext), pic.content_type, pic.data));
        self.media.insert(pib, id);
        id
    }

    /// A metafile picture recoloured by a shape's `RecolorInfoAtom`, added as its own media item so other
    /// shapes showing the same picture keep its colours. None for bitmaps and when no colour changes.
    fn recolored(&mut self, media: MediaId, info: &crate::recolor_info::RecolorInfo) -> Option<MediaId> {
        let item = self.p.media.iter().find(|m| m.id == media)?;
        let data = match item.content_type.as_str() {
            "image/x-wmf" => crate::recolor_info::recolor_wmf(&item.data, info)?,
            "image/x-emf" => crate::recolor_info::recolor_emf(&item.data, info)?,
            _ => return None,
        };
        let (stem, ext) = item.name.rsplit_once('.').unwrap_or((item.name.as_str(), "bin"));
        let name = format!("{stem}-recolored.{ext}");
        let content_type = item.content_type.clone();
        self.p.add_media(&name, &content_type, data)
    }

    /// The picture an inline (complex) `fillBlip` holds: one OfficeArtBlip record ([MS-ODRAW]
    /// 2.3.7.3), added as media once per distinct record.
    fn inline_media(&mut self, bytes: &[u8]) -> Option<MediaId> {
        let key = (bytes.as_ptr() as usize, bytes.len());
        if let Some(m) = self.inline_media.get(&key) {
            return *m;
        }
        let id = self.blips.decode_inline(bytes).and_then(|pic| {
            let n = self.p.media.len().saturating_add(1);
            self.p.add_media(&format!("image{n}.{}", pic.ext), pic.content_type, pic.data)
        });
        self.inline_media.insert(key, id);
        id
    }

    /// The picture a texture or picture fill names: the inline blip when the property carries one,
    /// otherwise a BStore index (some decks store it with a non-zero high word).
    fn fill_media(&mut self, props: &Props<'a>) -> Option<MediaId> {
        match props.complex(prop::FILL_BLIP) {
            Some(bytes) => self.inline_media(bytes),
            None => props.get(prop::FILL_BLIP).map(|i| i & 0xFFFF).and_then(|i| self.media(i as usize)),
        }
    }

    /// The pattern bitmap record in blip property `id` (`fillBlip` or `lineFillBlip`; inline or a
    /// BStore index, as [`Self::fill_media`] finds it).
    fn fill_pattern_blip(&self, props: &Props<'a>, id: u16) -> Option<crate::record::Rec<'a>> {
        match props.complex(id) {
            Some(bytes) => crate::record::Rec::at(bytes, 0),
            None => {
                let index = (props.get(id)? & 0xFFFF) as usize;
                self.blips.record(index.checked_sub(1)?)
            }
        }
    }

    /// The cell of a pattern bitmap in blip property `id`, when it is an 8 × 8 one-bit DIB.
    fn fill_pattern_mask(&self, props: &Props<'a>, id: u16) -> Option<[u8; 8]> {
        crate::pattern::mask(&self.fill_pattern_blip(props, id)?)
    }

    /// A pattern fill ([MS-ODRAW] 2.3.7.1, msofillPattern) whose `fillBlip` is a two-colour bitmap:
    /// an 8 × 8 one-bit cell imports as its DrawingML preset; a bitmap of another size is tiled at
    /// its own pixel size (96 dpi, see below) as a picture of its index 0 pixels in `fg` and its
    /// index 1 pixels in `bg`, the same mapping as the 8 × 8 cell. `None` when the blip is not a
    /// two-colour bitmap, or the colours are not plain opaque RGB (a picture can't carry them).
    fn pattern_fill(&mut self, props: &Props<'a>, fg: &ColorRef, bg: &ColorRef) -> Option<Fill> {
        let blip = self.fill_pattern_blip(props, prop::FILL_BLIP)?;
        if let Some(mask) = crate::pattern::mask(&blip) {
            let (preset, swap) = crate::pattern::preset(mask);
            let (fg, bg) = if swap { (bg, fg) } else { (fg, bg) };
            return Some(Fill::Pattern(deckcraft_model::style::PatternFill { preset: preset.into(), fg: fg.clone(), bg: bg.clone() }));
        }
        let bitmap = crate::pattern::two_colour(&blip)?;
        let rgb = |c: &ColorRef| match &c.base {
            deckcraft_model::style::ColorBase::Rgb { rgb } if c.mods.is_empty() && rgb.a == 255 => Some([rgb.r, rgb.g, rgb.b]),
            _ => None,
        };
        let png = crate::pattern::png(&bitmap, rgb(fg)?, rgb(bg)?)?;
        let n = self.p.media.len().saturating_add(1);
        let media = self.p.add_media(&format!("image{n}.png"), "image/png", png)?;
        // The tile is the bitmap's pixels at 96 dpi whatever resolution the DIB header states:
        // PowerPoint writes 2953 pixels per metre (75 dpi) into its own 8 × 8 pattern bitmaps yet
        // draws them as the 8-pixel presets. The PNG carries no resolution, so scale 1 is 96 dpi.
        let mode = PictureMode::Tile { tx: 0.0, ty: 0.0, sx: 1.0, sy: 1.0, flip: String::new(), align: "tl".into() };
        Some(Fill::Picture(PictureFill { media, mode, ..Default::default() }))
    }

    fn color(&self, v: u32, props: &Props, scope: &Scope, depth: u8) -> Rgba {
        let [r, g, b, flags] = v.to_le_bytes();
        if flags & 0x08 != 0 {
            return scope.scheme.get(usize::from(r)).copied().unwrap_or(Rgba::BLACK);
        }
        if flags & 0x10 != 0 {
            // A system colour index; the high ones stand for the shape's own fill and line colours.
            let other = match r {
                0xF0 => Some(prop::FILL_COLOR),
                0xF1 => Some(prop::LINE_COLOR),
                0xF3 => Some(prop::FILL_BACK_COLOR),
                _ => None,
            };
            // Byte 1 may ask for that colour darkened or lightened by the amount in byte 2.
            return match other.and_then(|id| props.get(id)) {
                Some(o) if depth < 2 => modify_sys_color(self.color(o, props, scope, depth + 1), g, b),
                _ => Rgba::BLACK,
            };
        }
        if flags & 0x01 != 0 {
            return Rgba::BLACK;
        }
        Rgba::rgb(r, g, b)
    }

    fn color_ref(&self, id: u16, fallback: u32, opacity: Option<u16>, props: &Props, scope: &Scope) -> ColorRef {
        self.color_value(props.get(id).unwrap_or(fallback), opacity, props, scope)
    }

    /// A stored OfficeArtCOLORREF with the opacity property `opacity` applied.
    fn color_value(&self, raw: u32, opacity: Option<u16>, props: &Props, scope: &Scope) -> ColorRef {
        let c = ColorRef::rgb(self.color(raw, props, scope, 0));
        match opacity.and_then(|o| props.fixed(o)).filter(|a| *a < 1.0) {
            Some(a) => c.with(ColorTransform::Alpha((a.clamp(0.0, 1.0) * 100_000.0) as i32)),
            None => c,
        }
    }

    /// The gradient stops of `fillShadeColors` ({colour, 16.16 position} pairs), when it holds at
    /// least two whole entries.
    fn shade_stops(&self, props: &Props, scope: &Scope) -> Option<Vec<deckcraft_model::style::GradientStop>> {
        /// Bounds the stops taken from a hostile array.
        const MAX_STOPS: usize = 64;
        let (size, body) = props.array(prop::FILL_SHADE_COLORS)?;
        if size != 8 {
            return None;
        }
        let stops: Vec<_> = body
            .as_chunks::<8>()
            .0
            .iter()
            .take(MAX_STOPS)
            .filter_map(|e| {
                let [c0, c1, c2, c3, p0, p1, p2, p3] = *e;
                let pos = f64::from(u32::from_le_bytes([p0, p1, p2, p3])) / 65536.0;
                pos.is_finite().then(|| deckcraft_model::style::GradientStop {
                    pos: pos.clamp(0.0, 1.0),
                    color: self.color_value(u32::from_le_bytes([c0, c1, c2, c3]), Some(prop::FILL_OPACITY), props, scope),
                })
            })
            .collect();
        (stops.len() >= 2).then_some(stops)
    }

    fn picture_fill_mode(&self, props: &Props<'a>, media: MediaId, size: Option<(f64, f64)>) -> Option<PictureMode> {
        if props.get(prop::FILL_DZTYPE) != Some(8) {
            return None;
        }
        let (w, h) = size?;
        if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return None;
        }
        let item = self.p.media.iter().find(|m| m.id == media)?;
        let (pw, ph) = crate::picture_size::read(&item.data)?;
        let k = (w / pw).max(h / ph);
        let (fw, fh) = (pw * k / w, ph * k / h);
        // Origins are signed 16.16 offsets from the centre. Left/top alignment (-0.5)
        // is measured; the general point-to-point placement is unverified, most likely.
        let x = props.fixed(prop::FILL_ORIGIN_X).unwrap_or(0.0) + 0.5 - (props.fixed(prop::FILL_SHAPE_ORIGIN_X).unwrap_or(0.0) + 0.5) * fw;
        let y = props.fixed(prop::FILL_ORIGIN_Y).unwrap_or(0.0) + 0.5 - (props.fixed(prop::FILL_SHAPE_ORIGIN_Y).unwrap_or(0.0) + 0.5) * fh;
        let fill_rect = [x, y, 1.0 - (x + fw), 1.0 - (y + fh)];
        fill_rect.iter().all(|v| v.is_finite()).then_some(PictureMode::Stretch { fill_rect })
    }

    fn fill(&mut self, props: &Props<'a>, scope: &Scope, background: bool, size: Option<(f64, f64)>) -> Option<Fill> {
        if !background && !props.flag(prop::FILL_BOOLS, 4).unwrap_or(true) {
            return None;
        }
        let fg = self.color_ref(prop::FILL_COLOR, 0x00FF_FFFF, Some(prop::FILL_OPACITY), props, scope);
        let bg = self.color_ref(prop::FILL_BACK_COLOR, 0x00FF_FFFF, Some(prop::FILL_BACK_OPACITY), props, scope);
        Some(match props.get(prop::FILL_TYPE).unwrap_or(0) {
            // Texture (tiled) and picture (stretched).
            t @ (2 | 3) => match self.fill_media(props) {
                Some(media) => {
                    let mode = if t == 2 {
                        PictureMode::Tile { tx: 0.0, ty: 0.0, sx: 1.0, sy: 1.0, flip: String::new(), align: "tl".into() }
                    } else {
                        self.picture_fill_mode(props, media, size).unwrap_or_default()
                    };
                    // fRecolorFillAsPicture draws the picture as a duotone from pictureRecolor to white.
                    let duotone = props
                        .flag(prop::FILL_BOOLS, 6)
                        .unwrap_or(false)
                        .then(|| props.get(prop::PICTURE_RECOLOR))
                        .flatten()
                        .map(|c| (self.color_value(c, None, props, scope), ColorRef::rgb(Rgba::WHITE)));
                    let adjust = PictureAdjust { duotone, ..Default::default() };
                    let alpha = (!background)
                        .then(|| props.get(prop::FILL_OPACITY))
                        .flatten()
                        .filter(|&opacity| opacity < 0x0001_0000)
                        .map(|opacity| (f64::from(opacity) / 65536.0).clamp(0.0, 1.0));
                    Fill::Picture(PictureFill { media, mode, adjust, alpha, ..Default::default() })
                }
                None => Fill::solid(fg),
            },
            // Pattern: a two-colour bitmap; anything else stays solid in the fill colour.
            1 => self.pattern_fill(props, &fg, &bg).unwrap_or_else(|| Fill::solid(fg)),
            // Gradients.
            t @ 4..=8 => {
                use deckcraft_model::style::{Gradient, GradientShape, GradientStop};
                let raw_angle = props.fixed(prop::FILL_ANGLE).unwrap_or(0.0);
                let a = raw_angle.rem_euclid(360.0);
                let axis_distance = a.rem_euclid(90.0);
                let axis_or_raw = raw_angle < -180.0 || axis_distance.min(90.0 - axis_distance) <= 1e-6;
                // Path gradients (5/6) ignore the angle, so the swap applies to linear ones only.
                let mirrored_diagonal = !axis_or_raw && !matches!(t, 5 | 6);
                let stored_focus = props.get(prop::FILL_FOCUS).map_or(0, |v| v as i32).clamp(-100, 100);
                let focus = if mirrored_diagonal && (0 < stored_focus.abs()) && stored_focus.abs() < 100 { -stored_focus } else { stored_focus };
                // Focus 0 runs from the back colour to the fill colour. A positive focus puts the
                // back colour at that point with the fill colour at both ends (100 is fill to
                // back); a negative one the other way round. On mirrored diagonal angles, a
                // mirrored focus swaps these colour roles, so use its negation.
                let stop = |pos: f64, c: &ColorRef| GradientStop { pos, color: c.clone() };
                let shades = if focus == 100 { self.shade_stops(props, scope) } else { None };
                // Mirrored sigma ramps use smoothstep, blended in gamma-2.2 light when bit 3
                // is set or fillShadeType is absent. An explicit sigma without bit 3 blends sRGB.
                let shade_type = props.get(prop::FILL_SHADE_TYPE);
                let sigma = matches!(t, 4 | 7 | 8) && shade_type.is_none_or(|v| v & 0x2 != 0);
                let gamma = shade_type.is_none_or(|v| v & 0x8 != 0);
                let stops = shades.unwrap_or_else(|| match focus {
                    0 => vec![stop(0.0, &bg), stop(1.0, &fg)],
                    100 => vec![stop(0.0, &fg), stop(1.0, &bg)],
                    -100 => vec![stop(0.0, &bg), stop(1.0, &fg)],
                    f => {
                        let mid = f64::from(f.abs()) / 100.0;
                        let (edge, centre) = if f > 0 { (&fg, &bg) } else { (&bg, &fg) };
                        if sigma {
                            let mut v = eased_stops(edge, centre, 0.0, mid, gamma);
                            v.extend(eased_stops(edge, centre, 1.0, mid, gamma).into_iter().rev().skip(1));
                            v
                        } else {
                            vec![stop(0.0, edge), stop(mid, centre), stop(1.0, edge)]
                        }
                    }
                });
                let shape = if matches!(t, 5 | 6) {
                    // The stored focus rectangle (edges measured from the left/top, default 0)
                    // becomes DrawingML fillToRect insets from each edge.
                    let to = |id| props.fixed(id).filter(|v| v.is_finite()).unwrap_or(0.0).clamp(0.0, 1.0);
                    let focus = [to(prop::FILL_TO_LEFT), to(prop::FILL_TO_TOP), 1.0 - to(prop::FILL_TO_RIGHT), 1.0 - to(prop::FILL_TO_BOTTOM)];
                    GradientShape::Path { path: if t == 5 { "rect".into() } else { "shape".into() }, focus }
                } else {
                    // PowerPoint PDF measurements: fillAngle 0 / focus 100 runs top to bottom
                    // (DrawingML 90), -90 / 100 left to right (0), -135 / 100 top-left to
                    // bottom-right (45), and -45 / 0 back at bottom-left to fill at top-right (315).
                    // Preserve axis directions; mirror other angles to match the measured diagonals.
                    // Raw angles below -180 use 90 + raw instead (measured on one real deck at
                    // -210, which runs top-left to bottom-right, DrawingML 240).
                    // Other non-axis angles have not been verified against PowerPoint.
                    let angle = if axis_or_raw { (90.0 + raw_angle).rem_euclid(360.0) } else { (270.0 - a).rem_euclid(360.0) };
                    GradientShape::Linear { angle, scaled: false }
                };
                Fill::Gradient(Gradient { stops, shape, rotate_with_shape: true, tile: [0.0; 4], flip: None })
            }
            9 => Fill::Background,
            _ => Fill::solid(fg),
        })
    }

    fn line(&self, props: &Props, scope: &Scope) -> Line {
        if !props.flag(prop::LINE_BOOLS, 3).unwrap_or(true) {
            return Line::none();
        }
        let width = props.get(prop::LINE_WIDTH).map_or(9525.0, f64::from) / EMU;
        let fg = self.color_ref(prop::LINE_COLOR, 0, Some(prop::LINE_OPACITY), props, scope);
        // A pattern line (lineType 1) tiles its 8 x 8 bitmap in lineColor over lineBackColor, as a
        // pattern fill does; without a decodable bitmap (and for texture/picture lines) it stays solid.
        let pattern = (props.get(prop::LINE_TYPE) == Some(1)).then(|| self.fill_pattern_mask(props, prop::LINE_FILL_BLIP)).flatten().map(|mask| {
            let bg = self.color_ref(prop::LINE_BACK_COLOR, 0x00FF_FFFF, None, props, scope);
            let (preset, swap) = crate::pattern::preset(mask);
            let (fg, bg) = if swap { (bg, fg.clone()) } else { (fg.clone(), bg) };
            Fill::Pattern(deckcraft_model::style::PatternFill { preset: preset.into(), fg, bg })
        });
        let mut l = Line::solid(fg, width);
        if pattern.is_some() {
            l.fill = pattern;
        }
        l.dash = Some(Dash::Preset {
            name: match props.get(prop::LINE_DASHING).unwrap_or(0) {
                1 => "sysDash",
                2 => "sysDot",
                3 => "sysDashDot",
                4 => "sysDashDotDot",
                5 => "dot",
                6 => "dash",
                7 => "lgDash",
                8 => "dashDot",
                9 => "lgDashDot",
                10 => "lgDashDotDot",
                _ => "solid",
            }
            .into(),
        });
        l.compound = props.get(prop::LINE_STYLE).map(|v| match v {
            1 => deckcraft_model::style::Compound::Double,
            2 => deckcraft_model::style::Compound::ThickThin,
            3 => deckcraft_model::style::Compound::ThinThick,
            4 => deckcraft_model::style::Compound::Triple,
            _ => deckcraft_model::style::Compound::Single,
        });
        l.join = props.get(prop::LINE_JOIN).map(|v| match v {
            0 => LineJoin::Bevel,
            1 => LineJoin::Miter,
            _ => LineJoin::Round,
        });
        l.cap = props.get(prop::LINE_CAP).map(|v| match v {
            0 => LineCap::Round,
            1 => LineCap::Square,
            _ => LineCap::Flat,
        });
        let end = |kind: u16, w: u16, len: u16| {
            let k = match props.get(kind).unwrap_or(0) {
                1 => "triangle",
                2 => "stealth",
                3 => "diamond",
                4 => "oval",
                5 => "arrow",
                _ => return None,
            };
            let size = |v: Option<u32>| match v {
                Some(0) => "sm",
                Some(2) => "lg",
                _ => "med",
            };
            Some(LineEnd { kind: k.into(), w: size(props.get(w)).into(), len: size(props.get(len)).into() })
        };
        l.head = end(prop::LINE_START_ARROW, prop::LINE_START_ARROW_WIDTH, prop::LINE_START_ARROW_LENGTH);
        l.tail = end(prop::LINE_END_ARROW, prop::LINE_END_ARROW_WIDTH, prop::LINE_END_ARROW_LENGTH);
        l
    }

    fn shadow(&self, props: &Props, scope: &Scope) -> Option<Shadow> {
        if !props.flag(prop::SHADOW_BOOLS, 1).unwrap_or(false) {
            return None;
        }
        let dx = props.get(prop::SHADOW_OFFSET_X).map_or(25400.0, |v| f64::from(v as i32)) / EMU;
        let dy = props.get(prop::SHADOW_OFFSET_Y).map_or(25400.0, |v| f64::from(v as i32)) / EMU;
        Some(Shadow {
            color: self.color_ref(prop::SHADOW_COLOR, 0x0080_8080, Some(prop::SHADOW_OPACITY), props, scope),
            blur: 0.0,
            dist: dx.hypot(dy),
            dir: dy.atan2(dx).to_degrees().rem_euclid(360.0),
            inner: false,
            sx: 1.0,
            sy: 1.0,
            kx: 0.0,
            ky: 0.0,
            align: String::new(),
            rotate_with_shape: false,
        })
    }

    /// The shape's 3-D extrusion ([MS-ODRAW] 2.3.16 3D Object and 2.3.17 3D Style properties) as
    /// DrawingML `a:scene3d` + `a:sp3d`, when `f3D` is on.
    ///
    /// Only the parallel (oblique) view is carried: the camera is the `legacyOblique…` preset
    /// nearest the skew. Convention: `c3DSkewAngle` (default 225°) is the direction, counter-
    /// clockwise from the page's right with up positive, from the back face to the front face, so
    /// the back face lies at the angle minus 180°: the default 225° puts it at 45°, up and to the
    /// right (`legacyObliqueTopRight`, as PowerPoint draws its default 3-D), and 180° to the right.
    /// A skew amount of 0 looks straight down the depth (`legacyObliqueFront`). DrawingML presets
    /// carry no skew amount, so amounts other than 50% draw as 50%.
    ///
    /// A shape turned about its horizontal or vertical axis (`c3DXRotationAngle`,
    /// `c3DYRotationAngle`) instead gets a camera carrying the turn in `a:rot`: a
    /// `legacyPerspective…` preset in the direction of the viewpoint when drawn in perspective
    /// (`fc3DParallel` clear; see [`Self::perspective_camera`]), else `legacyObliqueFront`. The
    /// turn about the vertical axis is the other way round from `a:rot`'s longitude: PowerPoint
    /// draws a shape turned 18° about both with its left end nearer.
    ///
    /// On WordArt (`wordart`) a stored `c3DExtrusionColor` is used even with
    /// fc3DUseExtrusionColor clear: PowerPoint draws legacy WordArt sides in that colour.
    fn three_d(&self, props: &Props, scope: &Scope, wordart: bool) -> Option<String> {
        if !props.flag(prop::THREE_D_OBJECT_BOOLS, 3).unwrap_or(false) {
            return None;
        }
        let emu = |id, d: i64| props.get(id).map_or(d, |v| i64::from(v as i32));
        let depth = (emu(prop::C3D_EXTRUDE_BACKWARD, 457_200) + emu(prop::C3D_EXTRUDE_FORWARD, 0)).clamp(0, 50_800_000);
        let amount = props.get(prop::C3D_SKEW_AMOUNT).map_or(50, |v| v as i32);
        let angle = props.fixed(prop::C3D_SKEW_ANGLE).unwrap_or(225.0);
        let turn = |id| props.fixed(id).filter(|v| v.is_finite()).unwrap_or(0.0);
        // An angle as `a:rot` stores it: 60000ths of a degree in 0..21600000.
        let rot = |deg: f64| ((deg.rem_euclid(360.0) * 60000.0).round() as i64).rem_euclid(21_600_000);
        let (lat, lon) = (rot(turn(prop::C3D_X_ROTATION)), rot(-turn(prop::C3D_Y_ROTATION)));
        let turned = lat != 0 || lon != 0;
        let camera = if turned {
            if props.flag(prop::THREE_D_STYLE_BOOLS, 2).unwrap_or(true) { "legacyObliqueFront" } else { Self::perspective_camera(props) }
        } else if amount == 0 || !angle.is_finite() {
            "legacyObliqueFront"
        } else {
            const BY_OCTANT: [&str; 8] = [
                "legacyObliqueRight",
                "legacyObliqueTopRight",
                "legacyObliqueTop",
                "legacyObliqueTopLeft",
                "legacyObliqueLeft",
                "legacyObliqueBottomLeft",
                "legacyObliqueBottom",
                "legacyObliqueBottomRight",
            ];
            let back = (angle - 180.0).rem_euclid(360.0);
            let octant = ((back / 45.0).round() as usize) % 8;
            BY_OCTANT.get(octant).copied().unwrap_or("legacyObliqueTopRight")
        };
        // fc3DUseExtrusionColor: otherwise the sides take the fill colour.
        let stored = wordart && props.get(prop::C3D_EXTRUSION_COLOR).is_some();
        let color = if stored || props.flag(prop::THREE_D_OBJECT_BOOLS, 1).unwrap_or(false) {
            let c = self.color(props.get(prop::C3D_EXTRUSION_COLOR).unwrap_or(0x0080_8080), props, scope, 0);
            format!(r#"<a:extrusionClr><a:srgbClr val="{:02X}{:02X}{:02X}"/></a:extrusionClr>"#, c.r, c.g, c.b)
        } else {
            String::new()
        };
        let sp3d =
            if color.is_empty() { format!(r#"<a:sp3d extrusionH="{depth}"/>"#) } else { format!(r#"<a:sp3d extrusionH="{depth}">{color}</a:sp3d>"#) };
        let camera = if turned {
            format!(r#"<a:camera prst="{camera}"><a:rot lat="{lat}" lon="{lon}" rev="0"/></a:camera>"#)
        } else {
            format!(r#"<a:camera prst="{camera}"/>"#)
        };
        Some(format!(r#"<a:scene3d>{camera}<a:lightRig rig="legacyFlat3" dir="t"/></a:scene3d>{sp3d}"#))
    }

    /// The `legacyPerspective…` preset of a turned perspective shape: the direction of its eye
    /// from `c3DXViewpoint` / `c3DYViewpoint` (signed EMU, y down) when the record stores either,
    /// as ECMA-376 Part 1 20.1.10.47 names the nine directions; `legacyPerspectiveFront` without.
    fn perspective_camera(props: &Props) -> &'static str {
        let (x, y) = (props.get(prop::C3D_X_VIEWPOINT), props.get(prop::C3D_Y_VIEWPOINT));
        if x.is_none() && y.is_none() {
            return "legacyPerspectiveFront";
        }
        let sign = |v: Option<u32>| v.map_or(0, |v| (v as i32).signum());
        match (sign(x), sign(y)) {
            (-1, -1) => "legacyPerspectiveTopLeft",
            (0, -1) => "legacyPerspectiveTop",
            (1, -1) => "legacyPerspectiveTopRight",
            (-1, 0) => "legacyPerspectiveLeft",
            (1, 0) => "legacyPerspectiveRight",
            (-1, 1) => "legacyPerspectiveBottomLeft",
            (0, 1) => "legacyPerspectiveBottom",
            (1, 1) => "legacyPerspectiveBottomRight",
            _ => "legacyPerspectiveFront",
        }
    }

    /// The text block of a shape: its own, or the slide list's outline block it points at.
    fn text_block(&self, raw: &RawShape<'a>, scope: &Scope) -> Option<TextBlock> {
        let tb = raw.text?;
        let own = text::read_block(tb.children())?;
        let from_outline = own.outline_ref.filter(|_| own.chars.is_empty());
        let mut block = match from_outline {
            Some(i) => {
                let ruler = own.ruler.clone();
                let mut block = scope.outline.get(i as usize).and_then(|r| text::read_block(r.clone())).unwrap_or(own);
                // The slide-list block carries no ruler: the shape's own `TextRulerAtom` ([MS-PPT]
                // 2.9.42) supplies the margins, indents, default tab and tab stops it sets.
                block.ruler = ruler;
                block
            }
            None => own,
        };
        block.pp9.clone_from(&raw.pp9);
        // Slide-list text keeps its StyleTextProp9 in the document's "___PPT9" tag
        // (`OutlineTextProps9Container`); the shape's own entries win when present.
        if let (true, Some(i), Some(id)) = (block.pp9.is_empty(), from_outline, scope.outline_id) {
            block.pp9 = self.pp9.outline(id, i).to_vec();
        }
        Some(block)
    }

    /// `anchor_from_defaults` is false for a slide placeholder that stores no `AnchorText` of its
    /// own or from its master shape: its anchor stays unset and comes from its master placeholder.
    ///
    /// Text outside a placeholder takes its defaults
    /// from the document environment's style for its text type, not the master's (see
    /// `paragraphs`).
    fn text_body(&mut self, block: &TextBlock, scope: &Scope, props: &Props, anchor_from_defaults: bool, context: TextContext) -> TextBody {
        // Text Boolean Properties ([MS-ODRAW] 2.3.21.13): fAutoTextMargin ignores the stored insets.
        let auto_margin = props.flag(prop::TEXT_BOOLS, 3) == Some(true);
        let fit_shape = props.flag(prop::TEXT_BOOLS, 1) == Some(true);
        let inset = |id, d: f64| if auto_margin { d } else { props.get(id).map_or(d, inset_pt) };
        // txflTextFlow (MSOTXFL) to ST_TextVerticalType.
        let vert = match props.get(prop::TEXT_FLOW) {
            Some(1) => Some(TextDir::Vertical),
            Some(2) => Some(TextDir::Vertical270),
            Some(3 | 5) => Some(TextDir::EaVertical),
            _ => None,
        };
        // cdirFont (MSOCDIR) turns the text relative to the shape; it adds to the shape's rotation.
        let rot = match props.get(prop::CDIR_FONT) {
            Some(1) => Some(90.0),
            Some(2) => Some(180.0),
            Some(3) => Some(270.0),
            _ => None,
        };
        let body = BodyProps {
            inset_l: Some(inset(prop::TEXT_LEFT, 7.2)),
            inset_t: Some(inset(prop::TEXT_TOP, 3.6)),
            inset_r: Some(inset(prop::TEXT_RIGHT, 7.2)),
            inset_b: Some(inset(prop::TEXT_BOTTOM, 3.6)),
            anchor: anchor_from_defaults.then(|| text_anchor(props.get(prop::ANCHOR_TEXT).unwrap_or(0))),
            anchor_ctr: anchor_from_defaults.then(|| props.get(prop::ANCHOR_TEXT).is_some_and(anchor_centred)),
            wrap: Some(props.get(prop::WRAP_TEXT) != Some(2)),
            autofit: Some(if fit_shape { AutoFit::Shape } else { AutoFit::None }),
            vert,
            rot,
            ..Default::default()
        };
        // Embossed runs draw in the shape's fill colour when it is filled, else in the slide's
        // background colour (scheme index 0), whatever their own text colour.
        let emboss_body = if props.flag(prop::FILL_BOOLS, 4).unwrap_or(true) {
            self.color(props.get(prop::FILL_COLOR).unwrap_or(0x00FF_FFFF), props, scope, 0)
        } else {
            scope.scheme.first().copied().unwrap_or(Rgba::WHITE)
        };
        TextBody { body, paragraphs: self.paragraphs(block, scope, context, emboss_body), ..Default::default() }
    }

    /// `emboss_body` is the colour embossed runs draw in (see [`Self::run_props`]).
    fn paragraphs(&mut self, block: &TextBlock, scope: &Scope, context: TextContext, emboss_body: Rgba) -> Vec<Paragraph> {
        // PowerPoint draws text outside a placeholder with the environment's style for its text
        // type (TextMasterStyleAtom in the EnvironmentContainer, [MS-PPT] 2.4.2), not the
        // master's. Without such a style the master's applies over the environment defaults.
        let env_style = context != TextContext::Placeholder && self.env_styles.has_type(block.text_type);
        let chars = &block.chars;
        let total = chars.len();
        let fields: HashMap<usize, FieldKind> = block.fields.iter().map(|(p, k)| (*p as usize, *k)).collect();
        // Where each formatting run starts.
        let starts = |counts: &mut dyn Iterator<Item = u32>| -> Vec<usize> {
            let mut at = 0usize;
            counts
                .map(|n| {
                    let s = at;
                    at = at.saturating_add(n as usize);
                    s
                })
                .collect()
        };
        let para_starts = starts(&mut block.para_runs.iter().map(|r| r.0));
        let char_starts = starts(&mut block.char_runs.iter().map(|r| r.0));
        // The starts never decrease (a running sum), so both lookups are binary searches. A scan per
        // run, break and field made text with many runs quadratic in the number of runs.
        let run_at = |starts: &[usize], i: usize| starts.partition_point(|&s| s <= i).checked_sub(1);
        // Actions on text ranges; a later range wins where two of the same kind overlap.
        let links: Vec<(usize, usize, bool, deckcraft_model::text::Hyperlink)> = block
            .links
            .iter()
            .filter_map(|l| {
                let container = Rec { ver: 0xF, instance: u16::from(l.hover), kind: rt::INTERACTIVE_INFO, data: &l.info, offset: 0 };
                crate::action::text_hyperlink(&container, &self.links, &self.slide_ids, &self.sounds).map(|h| (l.begin, l.end, l.hover, h))
            })
            .collect();
        // Where a link range starts or ends, sorted, so the next one after a position is a binary search.
        let mut link_bounds: Vec<usize> = links.iter().flat_map(|l| [l.0, l.1]).collect();
        link_bounds.sort_unstable();
        let next_at = |bounds: &[usize], i: usize| bounds.get(bounds.partition_point(|&s| s <= i)).copied();
        let link_at = |i: usize, hover: bool| links.iter().rev().find(|l| l.2 == hover && l.0 <= i && i < l.1).map(|l| l.3.clone());
        let uses_pp9rt = block.char_runs.iter().any(|r| r.1.pp9rt.is_some());
        let mut out = vec![];
        let mut start = 0usize;
        loop {
            let end = chars.get(start..).and_then(|rest| rest.iter().position(|&c| c == 0x0D)).map_or(total, |e| start + e);
            let run = run_at(&para_starts, start);
            let (level, pf_exc) = run.and_then(|i| block.para_runs.get(i)).map_or((0, None), |r| (r.1, Some(&r.2)));
            let (mut pf, base_cf) = if env_style { &self.env_styles } else { scope.styles }.resolve(block.text_type, level);
            if let Some((lm, ind)) = block.ruler.levels.get(usize::from(level)) {
                if lm.is_some() {
                    pf.left_margin = *lm;
                }
                if ind.is_some() {
                    pf.indent = *ind;
                }
            }
            if block.ruler.default_tab.is_some() {
                pf.default_tab = block.ruler.default_tab;
            }
            if let Some(tabs) = &block.ruler.tabs {
                pf.tabs = Some(tabs.iter().filter(|(pos, _)| *pos >= 0).take(64).copied().collect());
            }
            if let Some(e) = pf_exc {
                pf.apply(e);
            }
            let cf_at = |i: usize| -> Cf {
                let mut cf = base_cf.clone();
                if let Some(e) = run_at(&char_starts, i).and_then(|k| block.char_runs.get(k)) {
                    cf.apply(&e.1);
                }
                cf
            };
            // With round-trip text styles the master's level kerning replaces the legacy default.
            let kerned = |mut r: RunProps| {
                if let Some(k) = scope.kern {
                    r.kern = k.of(block.text_type, level);
                }
                r
            };
            let first = kerned(self.run_props(&cf_at(start), &scope.scheme, Some(emboss_body), scope.solid_white_background));
            // The StyleTextProp9 entry is the one `pp9rt` of the character run at the paragraph's
            // first character names; a run whose exception leaves pp9rt unset has the default 0
            // ([MS-PPT] 2.9.13). Files whose runs carry no pp9rt index it by paragraph run.
            let entry = if uses_pp9rt {
                let rt = run_at(&char_starts, start).and_then(|k| block.char_runs.get(k)).and_then(|r| r.1.pp9rt);
                Some(rt.map_or(0, usize::from))
            } else {
                run
            };
            let shape9 = entry.and_then(|i| block.pp9.get(i)).copied().unwrap_or_default();
            let pf9 = shape9.or(self.pp9.master_in(scope.pp9, block.text_type, level));
            let picture = if pf.has_bullet == Some(true) { pf9.blip_index().and_then(|i| self.bullet_picture(i)) } else { None };
            let mut para_props = self.para_props(&pf, &pf9, &scope.scheme, first.size.unwrap_or(18.0));
            if let Some(media) = picture {
                para_props.bullet = Some(Bullet::Picture { media });
            }
            bullet_follows_text(&mut para_props);
            // A ruler-set left margin with no ruler indent puts the bullet at the text start;
            // PowerPoint does not add an automatic hang when the resolved indent is zero.
            if block.ruler.present && context == TextContext::TextBox {
                let margin_without_indent =
                    block.ruler.levels.get(usize::from(level)).is_some_and(|(margin, indent)| margin.is_some() && indent.is_none());
                let tabs_without_level = block.ruler.levels.get(usize::from(level)).is_some_and(|(margin, indent)| {
                    margin.is_none() && indent.is_none() && (block.ruler.default_tab.is_some() || block.ruler.tabs.is_some())
                });
                if !tabs_without_level && !(margin_without_indent && para_props.indent.unwrap_or(0.0) == 0.0) {
                    auto_hang(&mut para_props, first.size.unwrap_or(18.0));
                }
            }
            let mut para = Paragraph { level, props: para_props, ..Default::default() };
            let mut i = start;
            while i < end {
                let mut props = kerned(self.run_props(&cf_at(i), &scope.scheme, Some(emboss_body), scope.solid_white_background));
                props.link = link_at(i, false);
                props.hover = link_at(i, true);
                // A click-linked range always draws in the scheme's hyperlink colour, underlined, in
                // the binary format: its own character colour and underline flag do not show. Leave
                // both unset so the hyperlink look resolves as for a link run with no run colour.
                if props.link.is_some() {
                    props.fill = None;
                    props.underline = None;
                }
                let c = chars.get(i).copied().unwrap_or(0);
                if let Some(k) = fields.get(&i) {
                    // A text box's date follows the Header & Footer settings, as its placeholder does.
                    if context != TextContext::Placeholder
                        && matches!(k, FieldKind::DateTime(_))
                        && let Some(text) = &scope.date_text
                    {
                        para.runs.push(Run::with(text.clone(), props));
                        i += 1;
                        continue;
                    }
                    let field = match k {
                        FieldKind::SlideNumber => "slidenum".into(),
                        FieldKind::DateTime(Some(index)) => {
                            let number = if *index <= 12 { u16::from(*index) + 1 } else { 1 };
                            format!("datetime{number}")
                        }
                        FieldKind::DateTime(None) => scope.date_kind.clone().unwrap_or_else(|| "datetime1".into()),
                        // A footer metacharacter draws the footer text when the footer is on, as a
                        // plain run in the metacharacter's formatting.
                        FieldKind::Footer if scope.footer.is_some() => {
                            para.runs.push(Run::with(scope.footer.clone().unwrap_or_default(), props));
                            i += 1;
                            continue;
                        }
                        // Otherwise it, and a header metacharacter, stands in for the field and
                        // draws nothing.
                        FieldKind::Footer | FieldKind::Header => {
                            i += 1;
                            continue;
                        }
                    };
                    para.runs.push(Run {
                        text: if *k == FieldKind::SlideNumber { "‹#›".into() } else { String::new() },
                        props,
                        kind: RunKind::Field { field },
                        field_id: None,
                        field_ppr: None,
                    });
                    i += 1;
                    continue;
                }
                if c == 0x0B {
                    para.runs.push(Run { text: String::new(), props, kind: RunKind::Break, field_id: None, field_ppr: None });
                    i += 1;
                    continue;
                }
                // A text run: up to the next format change, field, break or the paragraph's end.
                let next_change = [next_at(&char_starts, i), next_at(&link_bounds, i)].into_iter().flatten().min().unwrap_or(end).min(end);
                let mut j = i;
                while j < next_change && !fields.contains_key(&j) && chars.get(j) != Some(&0x0B) {
                    j += 1;
                }
                let j = j.max(i + 1);
                let units: Vec<u16> = chars.get(i..j).unwrap_or(&[]).iter().copied().filter(|&u| u >= 0x20 || u == 0x09).collect();
                para.runs.push(Run::with(String::from_utf16_lossy(&units), props));
                i = j;
            }
            // The paragraph mark (its CR, or the character the runs count beyond the text for the last
            // paragraph; [MS-PPT] 2.9.44) carries the end-of-paragraph format. When the runs stop short
            // of it, the paragraph's last character stands in, then its first.
            let covers = |i: usize| {
                run_at(&char_starts, i)
                    .and_then(|k| Some((char_starts.get(k)?, block.char_runs.get(k)?)))
                    .is_some_and(|(s, r)| s.saturating_add(r.0 as usize) > i)
            };
            para.end_props = if covers(end) {
                kerned(self.run_props(&cf_at(end), &scope.scheme, Some(emboss_body), scope.solid_white_background))
            } else if end > start && covers(end - 1) {
                kerned(self.run_props(&cf_at(end - 1), &scope.scheme, Some(emboss_body), scope.solid_white_background))
            } else {
                first
            };
            para.normalize();
            out.push(para);
            if end >= total {
                break;
            }
            start = end + 1;
        }
        out
    }

    /// The picture bullet at `index` of the document's collection, added to the media once.
    fn bullet_picture(&mut self, index: usize) -> Option<MediaId> {
        if let Some(m) = self.bullet_media.get(&index) {
            return *m;
        }
        let pic = self.pp9.blips.get(index).copied().flatten().and_then(|b| crate::blip::decode(&b, MAX_BULLET_PICTURE));
        let id = pic.and_then(|pic| self.p.add_media(&format!("bullet{}.{}", index.saturating_add(1), pic.ext), pic.content_type, pic.data));
        self.bullet_media.insert(index, id);
        id
    }

    /// The text formatting a master's date, footer, slide number or header placeholder stores on
    /// its own text: the typeface, size, colour, bold and italic (TextCFException, [MS-PPT]
    /// 2.9.13) of the character run holding the first character that is neither a field or
    /// metacharacter position nor whitespace (the first run when there is none), and the first
    /// paragraph's alignment. Fields the placeholder does not store stay unset.
    fn own_footer_format(&self, raw: &RawShape<'a>, scope: &Scope) -> FooterFormat {
        let Some(block) = self.text_block(raw, scope) else { return FooterFormat::default() };
        let mut run = RunProps::default();
        let first_text = block.chars.iter().enumerate().position(|(i, &c)| {
            let field = block.fields.iter().any(|(p, _)| usize::try_from(*p).is_ok_and(|p| p == i));
            !field && !char::from_u32(u32::from(c)).is_some_and(char::is_whitespace)
        });
        let cf_run = first_text
            .and_then(|at| {
                let mut start = 0usize;
                block.char_runs.iter().find(|(n, _)| {
                    start = start.saturating_add(*n as usize);
                    at < start
                })
            })
            .or(block.char_runs.first());
        if let Some((_, cf)) = cf_run {
            run.font = cf.font.and_then(|i| self.fonts.get(usize::from(i))).filter(|f| !f.is_empty()).cloned();
            run.size = cf.size.map(f64::from).filter(|s| (1.0..=4000.0).contains(s));
            run.bold = cf.bold;
            run.italic = cf.italic;
            run.fill = cf.color.map(|c| Fill::solid(ColorRef::rgb(text_color(c, &scope.scheme))));
        }
        // A first paragraph without its own alignment takes the master text style of its text type
        // ([MS-PPT] 2.9.35; master footers are Other, textType 4), when the master defines that style.
        let has_style = scope.styles.types.get(block.text_type as usize).is_some_and(Option::is_some);
        // A run without its own colour takes that style's level-1 colour rather than the default grey.
        if run.fill.is_none() && has_style {
            run.fill = scope.styles.resolve(block.text_type, 0).1.color.map(|c| Fill::solid(ColorRef::rgb(text_color(c, &scope.scheme))));
        }
        let align = block
            .para_runs
            .first()
            .and_then(|(_, _, pf)| pf.align)
            .or_else(|| has_style.then(|| scope.styles.resolve(block.text_type, 0).0.align).flatten())
            .map(align_of);
        FooterFormat { run, align }
    }

    /// The run formatting of a resolved CF. `emboss_body` is the colour an embossed run
    /// ([MS-PPT] 2.9.13 fontStyle bit 9) draws in: the owning shape's fill, else the slide
    /// background. `None` leaves emboss out (styles not attached to a shape).
    fn run_props(&self, cf: &Cf, scheme: &Scheme, emboss_body: Option<Rgba>, solid_white_background: bool) -> RunProps {
        let font = |i: Option<u16>| i.and_then(|i| self.fonts.get(usize::from(i))).filter(|f| !f.is_empty()).cloned();
        let mut run = RunProps {
            font: font(cf.font).or_else(|| self.fonts.first().cloned()),
            font_ea: font(cf.ea_font),
            font_sym: font(cf.symbol_font),
            size: cf.size.map(f64::from).filter(|s| (1.0..=4000.0).contains(s)),
            bold: Some(cf.bold.unwrap_or(false)),
            italic: Some(cf.italic.unwrap_or(false)),
            underline: Some(if cf.underline.unwrap_or(false) { "sng" } else { "none" }.into()),
            // Legacy text shadows are a soft black offset whose distance and softness grow with the
            // font size, toned by the text colour (see `legacy_shadow`). The size is the run's
            // resolved CF size: its own, else the text style's for its text type and level, else
            // 18 pt. A run without its own colour takes the scheme's text colour.
            shadow: (cf.shadow == Some(true)).then(|| {
                let size = cf.size.map(f64::from).filter(|s| (1.0..=4000.0).contains(s)).unwrap_or(18.0);
                let (color, dist, blur) = legacy_shadow(text_color(cf.color.unwrap_or(TextColor::Scheme(1)), scheme), size, solid_white_background);
                Shadow {
                    color: ColorRef::rgb(color),
                    blur,
                    dist,
                    dir: 45.0,
                    inner: false,
                    sx: 1.0,
                    sy: 1.0,
                    kx: 0.0,
                    ky: 0.0,
                    align: String::new(),
                    rotate_with_shape: false,
                }
            }),
            // An explicit "shadow off" ([MS-PPT] 2.9.13: mask bit set, fontStyle bit 4 clear) is an
            // own, empty effect list, so a master style's shadow is not inherited. No mask bit inherits.
            effects_own: (cf.shadow == Some(false)).then_some(true),
            baseline: cf.position.filter(|p| *p != 0).map(|p| f64::from(p) / 100.0),
            fill: cf.color.map(|c| Fill::solid(ColorRef::rgb(text_color(c, scheme)))),
            // PowerPoint pair-kerns legacy text at 12 pt and above (its own default, `kern="1200"`).
            kern: Some(12.0),
            ..Default::default()
        };
        // PowerPoint draws embossed text as a relief: a light body in the colour beneath it
        // (ignoring the run's own colour) with a thin dark edge down and to the right, modelled
        // as a hard, faint black offset of 1 pt. It replaces a legacy text shadow.
        if cf.emboss == Some(true)
            && let Some(body) = emboss_body
        {
            run.fill = Some(Fill::solid(ColorRef::rgb(body)));
            run.shadow = Some(Shadow {
                color: ColorRef::rgb(Rgba::rgba(0, 0, 0, 71)),
                blur: 0.0,
                dist: 1.0,
                dir: 45.0,
                inner: false,
                sx: 1.0,
                sy: 1.0,
                kx: 0.0,
                ky: 0.0,
                align: String::new(),
                rotate_with_shape: false,
            });
        }
        run
    }

    fn para_props(&self, pf: &Pf, pf9: &crate::pp9::Pf9, scheme: &Scheme, text_size: f64) -> ParaProps {
        let spacing = |v: i16| if v >= 0 { Spacing::Pct(f64::from(v) / 100.0) } else { Spacing::Pts(-f64::from(v) / MU) };
        let margin = f64::from(pf.left_margin.unwrap_or(0)) / MU;
        let indent = f64::from(pf.indent.unwrap_or(0)) / MU;
        let bullet = if pf.has_bullet == Some(true)
            && let Some((scheme, start_at)) = pf9.auto_number()
        {
            Bullet::AutoNum { scheme: scheme.into(), start_at }
        } else if pf.has_bullet == Some(true) {
            let c = pf.bullet_char.filter(|&c| c >= 0x20).unwrap_or(0x2022);
            Bullet::Char { char: char::from_u32(u32::from(c)).unwrap_or('•').to_string() }
        } else {
            Bullet::None
        };
        let has_bullet = matches!(bullet, Bullet::Char { .. } | Bullet::AutoNum { .. });
        let bullet_font =
            if has_bullet && pf.bullet_has_font == Some(true) { pf.bullet_font.and_then(|i| self.fonts.get(usize::from(i))).cloned() } else { None };
        // The bullet font's charset and pitch/family, kept as DrawingML's signed bytes
        // (ECMA-376 21.1.2.4.10: SHIFTJIS 0x80 is -128).
        let bullet_font_attrs = bullet_font
            .as_ref()
            .and(pf.bullet_font)
            .and_then(|i| self.font_attrs.get(usize::from(i)))
            .map(|a| FontAttrs {
                charset: a.charset.map(|c| i8::from_le_bytes([c])),
                pitch_family: a.pitch_family.map(|p| i8::from_le_bytes([p])),
                panose: None,
            })
            .filter(|a| !a.is_empty());
        ParaProps {
            align: Some(align_of(pf.align.unwrap_or(0))),
            margin_left: Some(margin),
            indent: Some(indent - margin),
            line_spacing: Some(spacing(pf.line_spacing.unwrap_or(100))),
            space_before: Some(spacing(pf.space_before.unwrap_or(0))),
            space_after: Some(spacing(pf.space_after.unwrap_or(0))),
            bullet: Some(bullet),
            bullet_font_attrs,
            bullet_font,
            bullet_color: if has_bullet && pf.bullet_has_color == Some(true) {
                pf.bullet_color.map(|c| ColorRef::rgb(text_color(c, scheme)))
            } else {
                None
            },
            bullet_size: if has_bullet && pf.bullet_has_size == Some(true) {
                pf.bullet_size.map(|v| if v > 0 { f64::from(v) / 100.0 } else { -f64::from(v) / text_size.max(1.0) }).map(|v| v.clamp(0.25, 4.0))
            } else {
                None
            },
            default_tab: pf.default_tab.map(|t| f64::from(t) / MU),
            tabs: pf.tabs.as_ref().map(|t| {
                t.iter()
                    .map(|(pos, kind)| TabStop {
                        pos: f64::from(*pos) / MU,
                        align: match kind {
                            1 => "ctr",
                            2 => "r",
                            3 => "dec",
                            _ => "l",
                        }
                        .into(),
                    })
                    .collect()
            }),
            ..Default::default()
        }
    }
}

/// PowerPoint's automatic hang for a plain text box's bulleted paragraph with no hanging room.
///
/// A level whose text position is not to the right of its bullet position (in DrawingML terms,
/// `indent >= 0`) is drawn by PowerPoint with the bullet where it is and the text, with every
/// wrapped line, starting a gap to its right. That gap grows with the text size but less than
/// proportionally; measured from PowerPoint (Arial bullet at 100 %): 9.2 pt at 10 pt text,
/// 13.8 to 14.2 pt at 16 pt and 17.75 pt (142 master units) at 24 pt. `hang_for` fits those
/// rows. The paragraph is given the explicit hang (`marL` moves right by it, `indent` is its
/// negative), so the bullet keeps its place and a saved .pptx draws the same way.
///
/// A level whose first line starts right of its left margin (`indent > leftMargin` in
/// [MS-PPT] 2.9.18 / 2.9.39 terms; DrawingML `indent > 0`) is drawn with the bullet at the left
/// margin and the text at the first-line position, with no automatic gap: the two lengths act
/// as a hang of `indent - leftMargin`. Measured on PowerPoint's PDF export (left margins 288 and
/// 576, indents 503 and 795 master units: bullets at 36.0 and 72.0 pt, text at 62.9 and
/// 99.4 pt). The paragraph becomes `marL` = first-line position, `indent` = its negative
/// distance from the left margin. Only `indent == 0` gets the automatic hang.
///
/// Only text boxes with their own `TextRulerAtom` ([MS-PPT] 2.9.39) are hung, such as
/// PowerPoint's default one: a text box without a ruler draws its bullet at the paragraph's
/// resolved position with the text right after it and wrapped lines under the bullet, so its
/// margin and indent are kept as resolved.
/// A ruler with tab settings but no margin or indent for the paragraph's level also keeps them resolved.
///
/// Placeholders are not automatically hung, even with their own ruler. In PowerPoint's PDF
/// export, 77 body-placeholder paragraphs in one deck put the bullet at 36.0–45.4 pt, the first
/// line's text at 45.4 pt and wrapped lines at 36.0 pt. Two more body-placeholder decks with
/// 28–32 pt Arial/Times bullets confirm this: automatic hanging shifts text 9.2–9.3 pt too far
/// right. Keep their resolved margins and indents, including any real negative indent.
fn auto_hang(props: &mut ParaProps, text_size: f64) {
    let visible = match &props.bullet {
        Some(Bullet::Char { char }) => !char.trim().is_empty(),
        Some(Bullet::AutoNum { .. } | Bullet::Picture { .. }) => true,
        _ => false,
    };
    let indent = props.indent.unwrap_or(0.0);
    if !visible || !indent.is_finite() || indent < 0.0 {
        return;
    }
    let left = props.margin_left.unwrap_or(0.0);
    if indent > 0.0 {
        props.margin_left = Some(left + indent);
        props.indent = Some(-indent);
        return;
    }
    let bullet_at = left + indent;
    let hang = hang_for(text_size);
    props.margin_left = Some(bullet_at + hang);
    props.indent = Some(-hang);
}

/// The automatic hang in points for `text_size` points of text: `17.75 + K * ln(size / 24)`
/// with `K = (17.75 - 9.2) / ln(2.4)`, which goes through the measured 10 pt and 24 pt rows and
/// gives 13.8 pt at 16 pt. Outside the measured range it is kept between 0.6 and 0.92 of the
/// text size (0.92 is the measured ratio at 10 pt), so tiny text keeps a proportional gap and
/// large text a gap wider than the bullet.
fn hang_for(text_size: f64) -> f64 {
    let size = if text_size.is_finite() { text_size.clamp(1.0, 4000.0) } else { 18.0 };
    let k = (17.75 - 9.2) / 2.4f64.ln();
    let fit = 17.75 + k * (size / 24.0).ln();
    fit.clamp(0.6 * size, 0.92 * size)
}

/// Clear click and hover jumps to slides not in `kept`, through groups.
fn drop_dangling_jumps(shapes: &mut [Shape], kept: &std::collections::HashSet<SlideId>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    for sh in shapes {
        for link in [&mut sh.click, &mut sh.hover] {
            if let Some(h) = link
                && let deckcraft_model::text::Action::Slide { slide } = h.action
                && !kept.contains(&slide)
            {
                *link = None;
            }
        }
        if let ShapeKind::Group { children, .. } = &mut sh.kind {
            drop_dangling_jumps(children, kept, depth + 1);
        }
    }
}

/// The sigma ramp: an S-curve, flat at both ends.
fn smoothstep(s: f64) -> f64 {
    s * s * (3.0 - 2.0 * s)
}

/// Nine stops from `edge` at `p0` to `centre` at `p1`, eased by smoothstep.
/// RGB blends in gamma-2.2 light when requested; alpha always blends directly by the easing weight.
fn eased_stops(edge: &ColorRef, centre: &ColorRef, p0: f64, p1: f64, gamma: bool) -> Vec<deckcraft_model::style::GradientStop> {
    const STEPS: u8 = 8;
    let rgb = |c: &ColorRef| match &c.base {
        deckcraft_model::style::ColorBase::Rgb { rgb } => *rgb,
        _ => Rgba::BLACK,
    };
    let (e, c) = (rgb(edge), rgb(centre));
    let has_alpha = edge.mods.iter().chain(&centre.mods).any(|m| matches!(m, ColorTransform::Alpha(_)));
    let (ea, ca) = (edge.alpha(), centre.alpha());
    (0..=STEPS)
        .map(|k| {
            let s = f64::from(k) / f64::from(STEPS);
            let w = smoothstep(s).clamp(0.0, 1.0);
            let mix = |a: u8, b: u8| {
                let (a, b) = (f64::from(a), f64::from(b));
                let value = if gamma {
                    let (a, b) = ((a / 255.0).powf(2.2), (b / 255.0).powf(2.2));
                    255.0 * (a + (b - a) * w).clamp(0.0, 1.0).powf(1.0 / 2.2)
                } else {
                    a + (b - a) * w
                };
                value.round().clamp(0.0, 255.0) as u8
            };
            let mut color = ColorRef::rgb(Rgba::rgb(mix(e.r, c.r), mix(e.g, c.g), mix(e.b, c.b)));
            if has_alpha {
                let a = (ea + (ca - ea) * w).clamp(0.0, 1.0);
                color = color.with(ColorTransform::Alpha((a * 100_000.0).round() as i32));
            }
            deckcraft_model::style::GradientStop { pos: p0 + (p1 - p0) * s, color }
        })
        .collect()
}

/// Applies an OfficeArt system-colour modification ([MS-ODRAW] 2.2.2): `op` 1 darkens each channel
/// to `param`/255 of itself, 2 lightens it towards white by (255 - `param`)/255. Other operations
/// leave the colour as it is.
fn modify_sys_color(c: Rgba, op: u8, param: u8) -> Rgba {
    let p = f64::from(param);
    let f = |v: u8| -> u8 {
        let v = f64::from(v);
        let out = match op {
            1 => v * p / 255.0,
            2 => v + (255.0 - v) * (255.0 - p) / 255.0,
            _ => v,
        };
        out.round().clamp(0.0, 255.0) as u8
    };
    Rgba { r: f(c.r), g: f(c.g), b: f(c.b), a: c.a }
}

fn solid_white_background(background: Option<&Background>) -> bool {
    matches!(background, Some(Background::Fill { fill: Fill::Solid { color }, .. })
        if matches!(&color.base, deckcraft_model::style::ColorBase::Rgb { rgb }
            if deckcraft_color::apply(*rgb, &color.mods) == Rgba::WHITE))
}

/// The colour, distance (pt, at 45 degrees) and blur (pt) of a legacy `.ppt` text shadow for text
/// drawn in `text` at `size` pt. Measured on PowerPoint's PDF export, the shadow edge sits
/// 0.29 + 0.024 x size pt right and down with a 10-90% edge ramp of 0.04 x size pt, for light and
/// dark text alike. The ramp is a Gaussian with sigma = ramp / 2.563, and the renderer's sigma is
/// blur / 2. Dark non-black text casts opaque black off solid white, while pure black casts the
/// soft black shadow (alpha 54/255) on every background. On solid white, text below Rec. 601 luma
/// 0.60 also casts the soft shadow:
/// FF6600 (0.534), FF6633 (0.557), 729FC4 (0.587). Other measured mid-tones stay opaque:
/// 00CCCC on navy, 00CC99 on a tiled picture, 95934B on a gradient. Lighter D1AC23/FFCC66
/// on a stretched picture stay opaque. Soft shadows above 0.587 remain unverified.
fn legacy_shadow(text: Rgba, size: f64, solid_white_background: bool) -> (Rgba, f64, f64) {
    let luma = (0.299 * f64::from(text.r) + 0.587 * f64::from(text.g) + 0.114 * f64::from(text.b)) / 255.0;
    let color =
        if (text.r == 0 && text.g == 0 && text.b == 0) || (solid_white_background && luma < 0.60) { Rgba::rgba(0, 0, 0, 54) } else { Rgba::BLACK };
    let dist = (0.29 + 0.024 * size) * std::f64::consts::SQRT_2;
    let blur = 2.0 * 0.04 * size / 2.563;
    (color, dist, blur)
}

fn text_color(c: TextColor, scheme: &Scheme) -> Rgba {
    match c {
        TextColor::Rgb(r, g, b) => Rgba::rgb(r, g, b),
        TextColor::Scheme(i) => scheme.get(usize::from(i)).copied().unwrap_or(Rgba::BLACK),
    }
}

/// The FSP shape type of a picture frame (`msosptPictureFrame`).
const PICTURE_FRAME: u16 = 75;
/// The width, in points, of the hairline frame PowerPoint draws for an embedded object that has
/// no preview picture.
const OLE_FRAME_WIDTH: f64 = 0.25;

fn no_fill_no_line<'a>() -> Props<'a> {
    let mut p = Props::default();
    p.set(prop::FILL_BOOLS, 0x0010_0000); // fFilled set to false
    p.set(prop::LINE_BOOLS, 0x0008_0000); // fLine set to false
    p
}

/// Maps anchor coordinates to slide points: master units at the top level, a group's child units
/// inside it (`x * sx + ox`).
#[derive(Clone, Copy, Debug)]
struct Map {
    sx: f64,
    sy: f64,
    ox: f64,
    oy: f64,
}

const TOP: Map = Map { sx: 1.0 / MU, sy: 1.0 / MU, ox: 0.0, oy: 0.0 };

impl Map {
    /// The map for the children of a group placed at `at` (points) whose child space is `rect`.
    fn into_group(at: &Xfrm, rect: &draw::Anchor) -> Map {
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let sx = if w.abs() > f64::EPSILON { at.w / w } else { 0.0 };
        let sy = if h.abs() > f64::EPSILON { at.h / h } else { 0.0 };
        Map { sx, sy, ox: at.x - rect.left * sx, oy: at.y - rect.top * sy }
    }
}

/// PowerPoint draws a binary shape's linear gradient as stored, whatever the shape's own fFlipH /
/// fFlipV ([MS-ODRAW] 2.2.40), while DrawingML mirrors a `rotWithShape` gradient with its shape's
/// flips (ECMA-376 §20.1.8.33, §20.1.7.6). Mirroring the angle here cancels that out, so the
/// imported shape draws as PowerPoint draws it. A flipped shape ignores its rotation too (measured),
/// so the emitted `rot` is taken off as well; an unflipped gradient still turns with its shape.
fn unflip_linear_gradient(fill: &mut Fill, flip_h: bool, flip_v: bool, rot: f64) {
    use deckcraft_model::style::GradientShape;
    if let Fill::Gradient(g) = fill
        && g.rotate_with_shape
        && let GradientShape::Linear { angle, .. } = &mut g.shape
    {
        // DrawingML draws `a` at `mirror(a) + rot`: store `mirror(raw - rot)` to show the raw angle.
        let a = *angle - if rot.is_finite() { rot } else { 0.0 };
        let mirrored = match (flip_h, flip_v) {
            (false, false) => return,
            (true, false) => 180.0 - a,
            (false, true) => 360.0 - a,
            (true, true) => a + 180.0,
        };
        *angle = mirrored.rem_euclid(360.0);
    }
}

/// A box in points from an anchor. A shape turned by 45–135° or 225–315° stores the box of its
/// turned outline: swap it back. A binary shape is flipped after it is turned ([MS-ODRAW]
/// 2.2.40), a DrawingML one before (ECMA-376 20.1.7.6): with exactly one flip the same picture
/// turns the other way.
fn xfrm(a: &draw::Anchor, m: Map, rot: f64, flip_h: bool, flip_v: bool) -> Xfrm {
    let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
    let (l, t, r, b) = (finite(a.left * m.sx + m.ox), finite(a.top * m.sy + m.oy), finite(a.right * m.sx + m.ox), finite(a.bottom * m.sy + m.oy));
    let (mut x, mut y, mut w, mut h) = (l.min(r), t.min(b), (r - l).abs(), (b - t).abs());
    let stored_rot = if rot.is_finite() { rot.rem_euclid(360.0) } else { 0.0 };
    if (45.0..135.0).contains(&stored_rot) || (225.0..315.0).contains(&stored_rot) {
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        std::mem::swap(&mut w, &mut h);
        x = cx - w / 2.0;
        y = cy - h / 2.0;
    }
    // A shape flipped in exactly one direction stores its angle mirrored; undo it.
    let rot = if flip_h ^ flip_v { (360.0 - stored_rot).rem_euclid(360.0) } else { stored_rot };
    Xfrm { x, y, w, h, rot, flip_h, flip_v }
}

fn default_name(raw: &RawShape) -> String {
    match raw.shape_type {
        75 => "Picture".into(),
        202 => "Text Box".into(),
        20 => "Line".into(),
        _ if raw.is_group => "Group".into(),
        _ => format!("Shape {}", raw.spid & 0x3FF),
    }
}

/// `PlaceholderEnum` as a DeckCraft placeholder type.
fn ph_type(kind: u8) -> Option<PhType> {
    Some(match kind {
        0x01 | 0x0D | 0x11 => PhType::Title,
        0x03 | 0x0F => PhType::CtrTitle,
        0x04 | 0x10 => PhType::SubTitle,
        0x02 | 0x06 | 0x0C | 0x0E | 0x12 => PhType::Body,
        0x07 => PhType::Date,
        0x08 => PhType::SlideNum,
        0x09 => PhType::Footer,
        0x0A => PhType::Header,
        0x05 | 0x0B => PhType::SlideImage,
        0x13 | 0x19 => PhType::Obj,
        0x14 => PhType::Chart,
        0x15 => PhType::Table,
        0x16 => PhType::ClipArt,
        0x17 => PhType::Diagram,
        0x18 => PhType::Media,
        0x1A => PhType::Picture,
        _ => return None,
    })
}

/// A `TextAlignmentEnum` value ([MS-PPT] 2.13.32) as a paragraph alignment.
fn align_of(v: u16) -> Align {
    match v {
        1 => Align::Center,
        2 => Align::Right,
        3 | 5 => Align::Justify,
        4 => Align::Distributed,
        6 => Align::JustLow,
        _ => Align::Left,
    }
}

/// The level-1 text formatting a master footer-family placeholder stores on its own text.
#[derive(Clone, Default)]
struct FooterFormat {
    run: RunProps,
    align: Option<Align>,
}

impl FooterFormat {
    /// Sets the stored fields on `list`'s level 1; the others keep what the level had.
    fn apply(&self, list: &mut ListStyle) {
        if self.align.is_none() && self.run == RunProps::default() {
            return;
        }
        let mut level = list.level(0).cloned().unwrap_or_default();
        let mut run = self.run.clone();
        run.inherit(&level.run);
        level.run = run;
        if self.align.is_some() {
            level.para.align = self.align;
        }
        list.set(0, level);
    }
}

/// A slide's slide number text from its master placeholder's, when that holds more than the bare
/// field (the master's own text, set by `Ctx::stored_field_text`): its paragraphs with each slide
/// number field showing `number`.
fn numbered_text(template: &Shape, number: u32) -> Option<TextBody> {
    let master = template.text.as_ref()?;
    let literal = master.paragraphs.iter().flat_map(|p| &p.runs).any(|r| r.kind == RunKind::Text && !r.text.trim().is_empty());
    if !literal {
        return None;
    }
    let mut paragraphs = master.paragraphs.clone();
    for run in paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
        if matches!(&run.kind, RunKind::Field { field } if field == "slidenum") {
            run.text = number.to_string();
        }
    }
    Some(TextBody { paragraphs, ..Default::default() })
}

/// Whether `chars` (UTF-16) hold only white space and control characters.
fn blank_chars(chars: &[u16]) -> bool {
    char::decode_utf16(chars.iter().copied()).all(|c| c.is_ok_and(|c| c.is_whitespace() || c.is_control()))
}

fn has_slide_number_field(body: &TextBody) -> bool {
    body.paragraphs.iter().flat_map(|p| &p.runs).any(|r| matches!(&r.kind, RunKind::Field { field } if field == "slidenum"))
}

/// The date, footer, slide number and header placeholders, which every layout places like its master.
fn is_footer_family(t: PhType) -> bool {
    matches!(t, PhType::Date | PhType::Footer | PhType::SlideNum | PhType::Header)
}

fn same_family(a: PhType, b: PhType) -> bool {
    let title = |t| matches!(t, PhType::Title | PhType::CtrTitle);
    a == b || (title(a) && title(b))
}

/// `SlideLayoutType` as a DeckCraft layout.
fn layout_kind(geom: u32) -> LayoutType {
    match geom {
        0 => LayoutType::Title,
        7 => LayoutType::TitleOnly,
        8 | 9 | 10 | 11 | 13 | 14 => LayoutType::TwoContent,
        16 => LayoutType::Blank,
        17 => LayoutType::VerticalTitleAndText,
        18 => LayoutType::TitleAndVerticalText,
        _ => LayoutType::TitleAndContent,
    }
}

fn glue_tree(shapes: &mut [Shape], rules: &HashMap<ShapeId, &draw::ConnectorRule>, ids: &HashMap<u32, ShapeId>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let side = |spid: u32, site: u32| if spid == 0 { None } else { ids.get(&spid).map(|&id| (id, site)) };
    for sh in shapes.iter_mut() {
        let rule = rules.get(&sh.id).copied();
        match &mut sh.kind {
            ShapeKind::Group { children, .. } => glue_tree(children, rules, ids, depth + 1),
            ShapeKind::Connector { start, end } => {
                if let Some(r) = rule {
                    *start = side(r.spid_a, r.cpti_a);
                    *end = side(r.spid_b, r.cpti_b);
                }
            }
            _ => {}
        }
    }
}

/// A slide paragraph's character or number bullet whose resolved PF gives it no font of its own
/// ([MS-PPT] 2.9.20 `bulletHasFont` clear or absent) draws in the paragraph's text font, so say so
/// (`a:buFontTx`) rather than inherit the master level style's bullet font. Likewise one with no size
/// of its own (`bulletHasSize` clear or absent) draws at the text size (`a:buSzTx`), not the master
/// level style's size. Master level styles keep their own bullet font and size: this is for slide
/// paragraphs only.
fn bullet_follows_text(para_props: &mut ParaProps) {
    if !matches!(para_props.bullet, Some(Bullet::Char { .. } | Bullet::AutoNum { .. })) {
        return;
    }
    if para_props.bullet_font.is_none() {
        para_props.bullet_font_follow_text = Some(true);
    }
    if para_props.bullet_size.is_none() && para_props.bullet_size_points.is_none() {
        para_props.bullet_size_follow_text = Some(true);
    }
}

#[cfg(test)]
mod flip_tests {
    use super::*;

    /// [MS-ODRAW] stores the angle of a shape flipped in exactly one direction as 360° - θ.
    /// The importer must undo that before writing `a:xfrm rot` (#2407).
    #[test]
    fn a_single_flip_mirrors_the_stored_legacy_rotation_back() {
        let a = draw::Anchor { left: 0.0, top: 0.0, right: 100.0, bottom: 50.0 };
        let m = Map { sx: 1.0, sy: 1.0, ox: 0.0, oy: 0.0 };

        // A 30° visual shape is stored as 330° with one flip.
        let h = xfrm(&a, m, 330.0, true, false);
        assert_eq!((h.rot, h.flip_h, h.flip_v), (30.0, true, false));
        let v = xfrm(&a, m, 330.0, false, true);
        assert_eq!((v.rot, v.flip_h, v.flip_v), (30.0, false, true));
        assert_eq!(xfrm(&a, m, 30.0, true, false).rot, 330.0);

        // Both flips and no flip keep the stored angle.
        assert_eq!(xfrm(&a, m, 330.0, true, true).rot, 330.0);
        assert_eq!(xfrm(&a, m, 330.0, false, false).rot, 330.0);

        // A 90° visual shape is stored as 270°; the box swap still follows the stored angle.
        let q = xfrm(&a, m, 270.0, true, false);
        assert_eq!((q.rot, q.w, q.h), (90.0, 50.0, 100.0));

        // The wrap is applied before the mirror.
        assert_eq!(xfrm(&a, m, 360.0, true, false).rot, 0.0);
        assert_eq!(xfrm(&a, m, -30.0, true, false).rot, 30.0);

        // A group's child map still applies before the flip correction.
        let g = xfrm(&a, Map { sx: 2.0, sy: 3.0, ox: 10.0, oy: 20.0 }, 330.0, true, false);
        assert_eq!((g.rot, g.x, g.y, g.w, g.h), (30.0, 10.0, 20.0, 200.0, 150.0));
    }
}
