//! PPTX export: [`Presentation`] → package.

pub(crate) mod chart;
pub(crate) mod dml;
mod shapes;
mod theme;
mod timing;
mod xlsx;

use std::collections::HashMap;
use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::text::{ListStyle, Paragraph, TextBody};
use deckcraft_model::theme::Theme;
use deckcraft_model::{
    Background, Comment, HeaderFooterFlags, Layout, LayoutId, Master, MediaId, PhType, Placeholder, Presentation, Shape, ShapeId, Slide, SlideId,
    defaults,
};

use crate::PptxError;
use crate::opc::{self, NS_A, NS_P, NS_P14, NS_P188, NS_R, PackageOut, RelsOut};
use crate::xml::{A, W};

pub(crate) const CT_PRES: &str = "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";
pub(crate) const CT_TEMPLATE: &str = "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml";
pub(crate) const CT_SHOW: &str = "application/vnd.openxmlformats-officedocument.presentationml.slideshow.main+xml";
pub(crate) const CT_PRES_MACRO: &str = "application/vnd.ms-powerpoint.presentation.macroEnabled.main+xml";
pub(crate) const CT_TEMPLATE_MACRO: &str = "application/vnd.ms-powerpoint.template.macroEnabled.main+xml";
pub(crate) const CT_SHOW_MACRO: &str = "application/vnd.ms-powerpoint.slideshow.macroEnabled.main+xml";
const CT_VBA_PROJECT: &str = "application/vnd.ms-office.vbaProject";
const CT_SLIDE: &str = "application/vnd.openxmlformats-officedocument.presentationml.slide+xml";
const CT_LAYOUT: &str = "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml";
const CT_MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml";
const CT_NOTES_MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesMaster+xml";
const CT_HANDOUT_MASTER: &str = "application/vnd.openxmlformats-officedocument.presentationml.handoutMaster+xml";
const CT_NOTES: &str = "application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml";
const CT_THEME: &str = "application/vnd.openxmlformats-officedocument.theme+xml";
const CT_PRINTER_SETTINGS: &str = "application/vnd.openxmlformats-officedocument.presentationml.printerSettings";
const CT_PRES_PROPS: &str = "application/vnd.openxmlformats-officedocument.presentationml.presProps+xml";
const CT_VIEW_PROPS: &str = "application/vnd.openxmlformats-officedocument.presentationml.viewProps+xml";
const CT_TABLE_STYLES: &str = "application/vnd.openxmlformats-officedocument.presentationml.tableStyles+xml";
const CT_TAGS: &str = "application/vnd.openxmlformats-officedocument.presentationml.tags+xml";
const CT_CHART: &str = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";
const CT_CHARTEX: &str = "application/vnd.ms-office.chartex+xml";
const RT_CHARTEX: &str = "http://schemas.microsoft.com/office/2014/relationships/chartEx";
const CT_VML: &str = "application/vnd.openxmlformats-officedocument.vmlDrawing";
const CT_ACTIVEX: &str = "application/vnd.ms-office.activeX+xml";
const CT_ACTIVEX_BIN: &str = "application/vnd.ms-office.activeX";
pub(crate) const RT_CONTROL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/control";
const CT_COMMENTS: &str = "application/vnd.openxmlformats-officedocument.presentationml.comments+xml";
const CT_AUTHORS: &str = "application/vnd.openxmlformats-officedocument.presentationml.commentAuthors+xml";
/// Modern threaded comments (read by PowerPoint 2021+ and DeckCraft; the flattened legacy
/// part next to it serves older readers).
pub(crate) const CT_COMMENTS_MODERN: &str = "application/vnd.ms-powerpoint.comments+xml";
const CT_AUTHORS_MODERN: &str = "application/vnd.ms-powerpoint.authors+xml";
const RT_COMMENTS_MODERN: &str = "http://schemas.microsoft.com/office/2018/10/relationships/comments";
const RT_AUTHORS_MODERN: &str = "http://schemas.microsoft.com/office/2018/10/relationships/authors";
const CT_CORE: &str = "application/vnd.openxmlformats-package.core-properties+xml";
const CT_APP: &str = "application/vnd.openxmlformats-officedocument.extended-properties+xml";

/// Export state.
pub struct Exp<'a> {
    pub p: &'a Presentation,
    pub pkg: PackageOut,
    media_parts: HashMap<MediaId, String>,
    /// A kept tags item's part for each owner part after the first (`(media, owner)` to part): a
    /// tags part is the target of one owner only, so an item shared by several owners (a copied
    /// or duplicated slide, master or layout) is written once per owner.
    tags_copies: HashMap<(MediaId, String), String>,
    /// The owner part each kept tags item was first written for.
    tags_owner: HashMap<MediaId, String>,
    /// Each media id's item in `p.media` (the first with the id, as `Presentation::media`).
    media_at: HashMap<MediaId, usize>,
    n_image: u32,
    n_media: u32,
    n_ink: u32,
    n_chart: u32,
    n_diagram: u32,
    n_tags: u32,
    n_chartex: u32,
    /// Parts kept from an unchanged chart (`ppt/…/keptN.ext`).
    n_kept: u32,
    /// Chart workbooks written for edited and new charts (`ppt/embeddings/workbookN.xlsx`).
    n_embedding: u32,
    /// ActiveX control parts (`ppt/activeX/activeXN.xml`).
    n_activex: u32,
    /// Kept legacy VML drawings by their media item: part name (`ppt/drawings/vmlDrawingN.vml`).
    vml_parts: HashMap<MediaId, String>,
    pub slide_parts: HashMap<SlideId, String>,
    pub table_styles: Vec<String>,
    /// A table past the cell cap was met; export fails rather than write a trimmed one.
    pub table_over_cap: bool,
    /// The ids in `table_styles`, for checking membership without a scan.
    pub table_style_set: std::collections::HashSet<String>,
    placeholder: Option<String>,
    /// The colour scheme of the slide being written (its colour map applied), for animation colours
    /// that must be written resolved.
    pub slide_scheme: Option<deckcraft_model::ColorScheme>,
}

/// A part being written: its name and relationships.
pub struct Out {
    pub name: String,
    pub rels: RelsOut,
}

impl Out {
    fn new(name: &str) -> Self {
        Out { name: name.to_string(), rels: RelsOut::default() }
    }
}

fn ext_for(content_type: &str, name: &str, data: &[u8]) -> String {
    let by_ct = match content_type {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpeg",
        "image/gif" => "gif",
        "image/bmp" => "bmp",
        "image/tiff" => "tiff",
        "image/svg+xml" => "svg",
        "image/x-emf" | "image/emf" => "emf",
        "image/x-wmf" | "image/wmf" => "wmf",
        "image/webp" => "webp",
        "image/vnd.ms-photo" => "wdp",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "video/x-ms-wmv" => "wmv",
        "video/x-msvideo" => "avi",
        "video/webm" => "webm",
        "audio/mpeg" => "mp3",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
        "audio/mp4" | "audio/x-m4a" => "m4a",
        "audio/x-ms-wma" => "wma",
        "audio/ogg" => "ogg",
        "audio/flac" => "flac",
        "model/gltf-binary" => "glb",
        _ => "",
    };
    if !by_ct.is_empty() {
        return by_ct.to_string();
    }
    if data.starts_with(b"\x89PNG") {
        return "png".into();
    }
    if data.starts_with(&[0xFF, 0xD8]) {
        return "jpeg".into();
    }
    if data.starts_with(b"GIF8") {
        return "gif".into();
    }
    let e = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    if !e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()) { e } else { "bin".into() }
}

impl<'a> Exp<'a> {
    /// The media item `id`, found through the index rather than a scan of every item.
    pub fn media(&self, id: MediaId) -> Option<&'a deckcraft_model::MediaItem> {
        let p: &'a Presentation = self.p;
        self.media_at.get(&id).and_then(|&i| p.media.get(i))
    }
    fn media_part(&mut self, id: MediaId) -> Option<String> {
        if let Some(p) = self.media_parts.get(&id) {
            return Some(p.clone());
        }
        let name = self.new_media_part(id)?;
        self.media_parts.insert(id, name.clone());
        Some(name)
    }
    /// The part for media `id` related from the owner `owner`: shared by every owner, except a
    /// tags item, which gets a part of its own for each owner (ECMA-376 Part 1, §19.3.3).
    fn media_part_for(&mut self, id: MediaId, owner: &str) -> Option<String> {
        let tags = self.media(id).is_some_and(|m| m.content_type.eq_ignore_ascii_case(CT_TAGS));
        if !tags {
            return self.media_part(id);
        }
        match self.tags_owner.get(&id) {
            None => {
                self.tags_owner.insert(id, owner.to_string());
                self.media_part(id)
            }
            Some(first) if first == owner => self.media_part(id),
            Some(_) => {
                let key = (id, owner.to_string());
                if let Some(p) = self.tags_copies.get(&key) {
                    return Some(p.clone());
                }
                let name = self.new_media_part(id)?;
                self.tags_copies.insert(key, name.clone());
                Some(name)
            }
        }
    }
    /// Write media `id`'s bytes as a new part and return its name.
    fn new_media_part(&mut self, id: MediaId) -> Option<String> {
        let m = self.media(id)?;
        if m.data.is_empty() {
            return None;
        }
        let ext = ext_for(&m.content_type, &m.name, &m.data);
        let ct = if m.content_type.is_empty() || !m.content_type.contains('/') {
            crate::mime_for(&format!("x.{ext}")).to_string()
        } else {
            m.content_type.clone()
        };
        let name = if ct == crate::opc::CT_INKML {
            self.n_ink += 1;
            format!("ppt/ink/ink{}.xml", self.n_ink)
        } else if ct.starts_with("image/") {
            self.n_image += 1;
            format!("ppt/media/image{}.{ext}", self.n_image)
        } else {
            self.n_media += 1;
            format!("ppt/media/media{}.{ext}", self.n_media)
        };
        self.pkg.binary(&name, &ct, m.data.as_ref().clone());
        Some(name)
    }
    /// A relationship from `o` to a media item (embedded part, or external link).
    pub fn media_rel(&mut self, o: &mut Out, id: MediaId, kind: &str) -> Option<String> {
        let m = self.media(id)?;
        if m.data.is_empty() {
            let link = m.link.clone()?;
            return Some(o.rels.add(kind, &link, true));
        }
        let part = self.media_part_for(id, &o.name)?;
        Some(o.rels.add(kind, &opc::relative(&o.name, &part), false))
    }
    /// A relationship from `o` to an embedded file (an OLE object's `package` part), written once
    /// under `/ppt/embeddings/` with its own extension and bytes unchanged.
    pub fn embedding_rel(&mut self, o: &mut Out, id: MediaId, kind: &str) -> Option<String> {
        let m = self.media(id)?;
        if m.data.is_empty() {
            return self.media_rel(o, id, kind);
        }
        let part = match self.media_parts.get(&id) {
            Some(p) => p.clone(),
            None => {
                let ext = ext_for(&m.content_type, &m.name, &m.data);
                let ct = if m.content_type.contains('/') { m.content_type.clone() } else { crate::mime_for(&format!("x.{ext}")).to_string() };
                let base = match ext.as_str() {
                    "docx" | "docm" => "Microsoft_Word_Document",
                    "xlsx" | "xlsm" => "Microsoft_Excel_Worksheet",
                    "pptx" | "pptm" => "Microsoft_PowerPoint_Presentation",
                    _ => "package",
                };
                let name = (1u32..).map(|n| format!("ppt/embeddings/{base}{n}.{ext}")).find(|n| !self.pkg.has(n))?;
                self.pkg.binary(&name, &ct, m.data.as_ref().clone());
                self.media_parts.insert(id, name.clone());
                name
            }
        };
        Some(o.rels.add(kind, &opc::relative(&o.name, &part), false))
    }
    pub fn media_rel_new(&mut self, o: &mut Out, id: MediaId, kind: &str) -> Option<String> {
        let m = self.media(id)?;
        if m.data.is_empty() {
            return None;
        }
        let part = self.media_part_for(id, &o.name)?;
        Some(o.rels.add(kind, &opc::relative(&o.name, &part), false))
    }
    /// A kept ActiveX control part (`ax`, as read) related from `o`, with the parts it points to
    /// itself (its `.bin`) under their original relationship ids, which its XML uses.
    pub fn activex_rel(&mut self, o: &mut Out, ax: MediaId, inner: &[(&str, &str, MediaId)]) -> Option<String> {
        let m = self.p.media(ax)?;
        if m.data.is_empty() || inner.iter().any(|(.., b)| self.p.media(*b).is_none_or(|b| b.data.is_empty())) {
            return None;
        }
        let (data, ct) = (m.data.as_ref().clone(), m.content_type.clone());
        self.n_activex += 1;
        let n = self.n_activex;
        let name = format!("ppt/activeX/activeX{n}.xml");
        let ct = if ct.contains('/') { ct } else { CT_ACTIVEX.to_string() };
        self.pkg.xml_part(&name, &ct, data);
        let mut rels = RelsOut::default();
        for (k, (id, kind, b)) in inner.iter().enumerate() {
            let Some(b) = self.p.media(*b) else { continue };
            let ext = ext_for(&b.content_type, &b.name, &b.data);
            let part = if k == 0 { format!("ppt/activeX/activeX{n}.{ext}") } else { format!("ppt/activeX/activeX{n}_{k}.{ext}") };
            let bct = if b.content_type.contains('/') { b.content_type.clone() } else { CT_ACTIVEX_BIN.to_string() };
            self.pkg.binary(&part, &bct, b.data.as_ref().clone());
            rels.items.push((id.to_string(), kind.to_string(), opc::relative(&name, &part), false));
        }
        self.pkg.rels(&name, &rels);
        Some(o.rels.add_new(RT_CONTROL, &opc::relative(&o.name, &name), false))
    }
    /// A kept legacy VML drawing (`vml`, as read) related from `o` as `kind`, with the parts it
    /// points to itself (`inner`) and its links under their original relationship ids, which its
    /// XML uses. Written once however many shapes and slides name it.
    pub fn vml_rel(
        &mut self,
        o: &mut Out,
        kind: &str,
        vml: MediaId,
        inner: &[(&str, &str, MediaId)],
        links: &[(&str, &str, &str)],
    ) -> Option<String> {
        if let Some(name) = self.vml_parts.get(&vml) {
            return Some(o.rels.add(kind, &opc::relative(&o.name, name), false));
        }
        let m = self.p.media(vml)?;
        if m.data.is_empty() || inner.iter().any(|(.., b)| self.p.media(*b).is_none_or(|b| b.data.is_empty())) {
            return None;
        }
        let n = self.vml_parts.len() + 1;
        let name = format!("ppt/drawings/vmlDrawing{n}.vml");
        self.pkg.xml_part(&name, CT_VML, m.data.as_ref().clone());
        let mut rels = RelsOut::default();
        for (k, (id, kind, b)) in inner.iter().enumerate() {
            let Some(b) = self.p.media(*b) else { continue };
            let ext = ext_for(&b.content_type, &b.name, &b.data);
            let part = format!("ppt/drawings/vmlDrawing{n}_{}.{ext}", k + 1);
            let bct = if b.content_type.contains('/') { b.content_type.clone() } else { crate::mime_for(&part).to_string() };
            self.pkg.binary(&part, &bct, b.data.as_ref().clone());
            rels.items.push((id.to_string(), kind.to_string(), opc::relative(&name, &part), false));
        }
        for (id, kind, target) in links {
            rels.items.push((id.to_string(), kind.to_string(), target.to_string(), true));
        }
        self.pkg.rels(&name, &rels);
        self.vml_parts.insert(vml, name.clone());
        Some(o.rels.add(kind, &opc::relative(&o.name, &name), false))
    }
    /// A tiny transparent PNG for pictures whose image is missing.
    pub fn placeholder_rel(&mut self, o: &mut Out) -> String {
        let part = match &self.placeholder {
            Some(p) => p.clone(),
            None => {
                self.n_image += 1;
                let name = format!("ppt/media/image{}.png", self.n_image);
                self.pkg.binary(&name, "image/png", crate::png::transparent_1x1());
                self.placeholder = Some(name.clone());
                name
            }
        };
        o.rels.add("image", &opc::relative(&o.name, &part), false)
    }
    /// The number of the next SmartArt graphic's parts.
    pub fn next_diagram(&mut self) -> u32 {
        self.n_diagram += 1;
        self.n_diagram
    }
    /// A new `ppt/tags/tagN.xml` part holding `tags`, related from `o`.
    pub fn tags_rel(&mut self, o: &mut Out, tags: &Tags) -> String {
        self.n_tags += 1;
        let name = format!("ppt/tags/tag{}.xml", self.n_tags);
        let mut w = W::new();
        root_open(&mut w, "p:tagLst", A::new());
        // [MS-OI29500] 2.1.1135: every tag needs a name, unique in the list ignoring case. The
        // first of equal names is kept; the model is left as it is.
        let mut seen = std::collections::HashSet::new();
        let kept = tags.iter().filter(|(n, _)| !n.is_empty() && seen.insert(n.to_lowercase()));
        for (n, v) in kept.take(10_000) {
            w.empty("p:tag", A::new().a("name", n).a("val", v));
        }
        w.close("p:tagLst");
        self.pkg.xml_part(&name, CT_TAGS, w.finish());
        o.rels.add_new("tags", &opc::relative(&o.name, &name), false)
    }
    /// An unchanged Office 2016 chart's `chartEx` part and its relationship id.
    pub fn chartex_rel(&mut self, o: &mut Out, c: &deckcraft_model::Chart) -> Option<String> {
        let (xml, preserved) = chart::chartex_part(c)?;
        self.n_chartex += 1;
        let name = format!("ppt/charts/chartEx{}.xml", self.n_chartex);
        self.pkg.xml_part(&name, CT_CHARTEX, xml);
        // A rebuilt part's title weight came from the style part: write it back under a fresh name
        // and relate it, so the title reads back the same. The relationship goes through
        // `write_kept`, which writes the part's rels once (a second `rels` call would replace them
        // and orphan the theme override).
        let mut extra = RelsOut::default();
        if !preserved && let Some((orig, style)) = chart::chartex_style_part(c) {
            self.n_kept += 1;
            let style_name = chart::kept_name(&orig, self.n_kept);
            let ct = c
                .kept
                .parts
                .iter()
                .find(|p| crate::opc::norm(&p.name) == crate::opc::norm(&orig))
                .map(|p| p.content_type.as_str())
                .filter(|ct| !ct.is_empty())
                .unwrap_or("application/vnd.ms-office.chartstyle+xml");
            self.pkg.xml_part(&style_name, ct, style);
            extra.add("http://schemas.microsoft.com/office/2011/relationships/chartStyle", &opc::relative(&name, &style_name), false);
        }
        chart::write_kept(&mut self.pkg, &name, c, &mut self.n_kept, preserved, extra);
        if !preserved && !c.kept.parts.is_empty() {
            log::warn!("pptx: chart data changed; the embedded workbook was not written back");
        }
        Some(o.rels.add_new(RT_CHARTEX, &opc::relative(&o.name, &name), false))
    }

    /// A chart part: the original one with its kept parts when the chart is unchanged, else one
    /// written from the model with the workbook PowerPoint's Edit Data opens when `workbook` is
    /// set: the chart's own, updated in place, while its data still fits where the workbook holds
    /// it, else one generated from the chart data. The plain-chart fallback of an Office 2016
    /// chart has none: the workbook belongs to the `chartEx` part.
    pub fn chart_rel(&mut self, o: &mut Out, c: &deckcraft_model::Chart, workbook: bool) -> String {
        self.n_chart += 1;
        let name = format!("ppt/charts/chart{}.xml", self.n_chart);
        let mut co = Out::new(&name);
        let (xml, preserved) = match chart::kept_chart_xml(c) {
            Some(xml) => (xml, true),
            None => {
                let (book, refs) = if workbook { self.chart_workbook(&mut co, c) } else { (None, None) };
                (chart::build_chart_xml(c, Some((self, &mut co)), book.as_deref(), refs.as_deref()), false)
            }
        };
        self.pkg.xml_part(&name, CT_CHART, xml);
        chart::write_kept(&mut self.pkg, &name, c, &mut self.n_kept, preserved, co.rels);
        o.rels.add_new("chart", &opc::relative(&o.name, &name), false)
    }
    /// The workbook of a chart written from the model, as a relationship of chart part `co`, and
    /// the series formulas into it (`None`: those of a generated workbook).
    fn chart_workbook(&mut self, co: &mut Out, c: &deckcraft_model::Chart) -> (Option<String>, Option<Vec<chart::Refs>>) {
        if let Some(source) = chart::source(c)
            && let Some(rid) = self.original_workbook(co, c, &source.edits)
        {
            return (Some(rid), Some(source.refs));
        }
        if c.kept.workbook().is_some() {
            log::warn!("pptx: chart data no longer fits its workbook; writing a new workbook");
        }
        (self.new_workbook(co, c), None)
    }
    /// The relationship from chart part `co` to a workbook generated from the chart data, laid out
    /// where the generated chart part's formulas point.
    fn new_workbook(&mut self, co: &mut Out, c: &deckcraft_model::Chart) -> Option<String> {
        let data = chart::workbook_xlsx(c)?;
        let part = self.embedding("xlsx", chart::CT_XLSX, data);
        Some(co.rels.add("package", &opc::relative(&co.name, &part), false))
    }
    /// The relationship from chart part `co` to the chart's own workbook, with `edits` applied to
    /// its cells. With no edits the workbook is written as it was read; a linked one stays a link.
    /// `None` when there is none, or when the edits can't be applied in place.
    fn original_workbook(&mut self, co: &mut Out, c: &deckcraft_model::Chart, edits: &[xlsx::Edit]) -> Option<String> {
        let Some(part) = c.kept.workbook() else {
            let link = c
                .kept
                .rels
                .iter()
                .find(|r| r.external && (r.rel_type.ends_with("/package") || r.rel_type.ends_with("/oleObject")))
                .filter(|_| edits.is_empty())?;
            return Some(co.rels.add("oleObject", &link.target, true));
        };
        let is_xlsx = part.content_type == chart::CT_XLSX || part.name.to_ascii_lowercase().ends_with(".xlsx");
        let data = if edits.is_empty() {
            part.bytes.clone()
        } else if is_xlsx {
            xlsx::patch(&part.bytes, edits)?
        } else {
            return None;
        };
        let (kind, ext, ct) = if is_xlsx { ("package", "xlsx", chart::CT_XLSX) } else { ("oleObject", "bin", part.content_type.as_str()) };
        let ct = ct.to_string();
        let name = self.embedding(ext, &ct, data);
        Some(co.rels.add(kind, &opc::relative(&co.name, &name), false))
    }
    /// A new part under `ppt/embeddings/`.
    fn embedding(&mut self, ext: &str, content_type: &str, data: Vec<u8>) -> String {
        let name = loop {
            self.n_embedding += 1;
            let name = format!("ppt/embeddings/workbook{}.{ext}", self.n_embedding);
            if !self.pkg.has(&name) {
                break name;
            }
        };
        self.pkg.binary(&name, content_type, data);
        name
    }
}

/// `p:custDataLst` pointing at a tags part, when there are tags.
pub fn cust_data(w: &mut W, x: &mut Exp, o: &mut Out, tags: &Tags) {
    if tags.is_empty() {
        return;
    }
    let id = x.tags_rel(o, tags);
    w.open0("p:custDataLst");
    w.empty("p:tags", A::new().a("r:id", id));
    w.close("p:custDataLst");
}

fn root_open(w: &mut W, tag: &str, extra: A) {
    let mut a = A::new().a("xmlns:a", NS_A).a("xmlns:r", NS_R).a("xmlns:p", NS_P);
    a.v.extend(extra.v);
    w.open(tag, a);
}

/// Layout/master roots also bind extension prefixes referenced by their opaque timing XML.
fn timing_root_open(w: &mut W, tag: &str, extra: A, raw: Option<&str>) {
    let standard = A::new().a("xmlns:a", NS_A).a("xmlns:r", NS_R).a("xmlns:p", NS_P);
    let mut attrs: Vec<(String, String)> = standard.v.into_iter().chain(extra.v).map(|(k, v)| (k.to_string(), v)).collect();
    attrs.extend(timing::kept_namespaces(raw));
    w.open_attrs(tag, &attrs);
}

fn background(w: &mut W, x: &mut Exp, o: &mut Out, bg: &Background) {
    let bw_mode = match bg {
        Background::Fill { bw_mode, .. } | Background::Ref { bw_mode, .. } => bw_mode.as_deref().and_then(deckcraft_model::bw_mode),
    };
    w.open("p:bg", A::new().o("bwMode", bw_mode));
    match bg {
        Background::Fill { fill, shade_to_title, .. } => {
            w.open("p:bgPr", A::new().b("shadeToTitle", *shade_to_title));
            match fill {
                deckcraft_model::Fill::Background | deckcraft_model::Fill::Group => w.empty0("a:noFill"),
                f => dml::fill(w, x, o, f),
            }
            w.empty0("a:effectLst");
            w.close("p:bgPr");
        }
        Background::Ref { idx, color, .. } => {
            let idx = if (1..=3).contains(idx) || (1001..=1003).contains(idx) { *idx } else { 1001 };
            w.open("p:bgRef", A::new().a("idx", idx));
            dml::color(w, color);
            w.close("p:bgRef");
        }
    }
    w.close("p:bg");
}

type Tags = [(String, String)];

/// The common slide data; `user_drawn` is the shape tree's own `userDrawn` flag and `ext` the
/// `p:ext` children of its extension list (written last, ECMA-376 Part 1 §19.3.1.16).
/// `controls` is whether the page may carry ActiveX controls: PowerPoint accepts `p:controls` only
/// on slides, layouts and slide masters ([MS-OI29500] 2.1.1121), so elsewhere each control is
/// written in the tree as its picture.
#[allow(clippy::too_many_arguments)]
fn csld(
    w: &mut W,
    x: &mut Exp,
    o: &mut Out,
    name: &str,
    bg: Option<&Background>,
    list: &[Shape],
    tags: &Tags,
    user_drawn: bool,
    ext: Option<&str>,
    controls: bool,
) -> shapes::IdMap {
    w.open("p:cSld", A::new().o("name", (!name.is_empty()).then_some(name)));
    if let Some(bg) = bg {
        background(w, x, o, bg);
    }
    w.open0("p:spTree");
    shapes::tree_header(w, user_drawn);
    let mut ids = shapes::IdMap::build(list);
    // ActiveX controls go in `p:controls` after the tree (and after `p:custDataLst`).
    let allowed = controls;
    let (controls, tree): (Vec<&Shape>, Vec<&Shape>) = list.iter().partition(|s| shapes::is_control(s));
    {
        let mut cx = shapes::Ctx { ids: &mut ids, written: Default::default() };
        if controls.is_empty() {
            shapes::shapes(w, x, o, &mut cx, list, 0);
        } else if allowed {
            for s in tree {
                shapes::shape(w, x, o, &mut cx, s, 0);
            }
        } else {
            for s in list {
                if shapes::is_control(s) {
                    shapes::control_picture(w, x, o, &mut cx, s);
                } else {
                    shapes::shape(w, x, o, &mut cx, s, 0);
                }
            }
        }
        w.close("p:spTree");
        cust_data(w, x, o, tags);
        if allowed {
            shapes::controls(w, x, o, &mut cx, &controls);
        }
    }
    ext_list(w, ext);
    w.close("p:cSld");
    ids
}

const CLR_KEYS: [(&str, &str); 12] = [
    ("bg1", "lt1"),
    ("tx1", "dk1"),
    ("bg2", "lt2"),
    ("tx2", "dk2"),
    ("accent1", "accent1"),
    ("accent2", "accent2"),
    ("accent3", "accent3"),
    ("accent4", "accent4"),
    ("accent5", "accent5"),
    ("accent6", "accent6"),
    ("hlink", "hlink"),
    ("folHlink", "folHlink"),
];

fn clr_map(w: &mut W, map: &[(String, String)]) {
    w.empty("p:clrMap", clr_map_attrs(map));
}

/// `p:clrMapOvr`: the layout's or slide's own colour map, else `a:masterClrMapping`.
fn clr_map_ovr(w: &mut W, map: Option<&[(String, String)]>) {
    w.open0("p:clrMapOvr");
    match map {
        Some(m) => w.empty("a:overrideClrMapping", clr_map_attrs(m)),
        None => w.empty0("a:masterClrMapping"),
    }
    w.close("p:clrMapOvr");
}

/// The twelve colour map attributes, each a theme slot (the default for anything else).
fn clr_map_attrs(map: &[(String, String)]) -> A {
    let mut a = A::new();
    for (k, d) in CLR_KEYS {
        let v = map
            .iter()
            .find(|(mk, _)| mk == k)
            .map(|(_, v)| v.as_str())
            .filter(|v| deckcraft_color::SchemeSlot::from_xml(v).is_some_and(|s| deckcraft_color::SchemeSlot::THEME.contains(&s)))
            .unwrap_or(d);
        a = a.a(k, v);
    }
    a
}

fn ext_list(w: &mut W, raw: Option<&str>) {
    let Some(raw) = raw.filter(|r| !r.trim().is_empty()) else { return };
    // Only keep well-formed extension elements.
    let Ok(d) = crate::xml::parse(format!("<x>{raw}</x>").as_bytes()) else { return };
    let exts: Vec<String> = d.root.elements().filter(|e| e.is("ext") && e.has_attr("uri")).map(|e| e.to_xml()).collect();
    if exts.is_empty() {
        return;
    }
    w.open0("p:extLst");
    for e in exts {
        w.raw(&e);
    }
    w.close("p:extLst");
}

/// Strip an `<p:extLst>` wrapper (masters/layouts keep the whole element).
fn ext_children(raw: Option<&str>) -> Option<String> {
    let raw = raw?;
    let d = crate::xml::parse(raw.as_bytes()).ok()?;
    if d.root.is("extLst") {
        let ns = d.ns_decls();
        return Some(d.root.elements().map(|e| crate::read::keep_xml(e, &ns)).collect());
    }
    Some(raw.to_string())
}

/// The slide's common slide data extensions: the kept ones, then its identity id
/// (`p14:creationId`), where PowerPoint puts it.
fn slide_csld_ext(raw: Option<&str>, creation_id: Option<&str>) -> String {
    let mut out = raw.unwrap_or_default().to_string();
    if let Some(id) = creation_id {
        let mut e = W::frag();
        e.open("p:ext", A::new().a("uri", opc::EXT_SLIDE_CREATION_ID));
        e.empty("p14:creationId", A::new().a("xmlns:p14", NS_P14).a("val", id));
        e.close("p:ext");
        out.push_str(&e.s);
    }
    out
}

/// The slide's extension list, plus the modern-comments anchor when the slide has a threaded
/// comment part: the rel reference is how PowerPoint finds it.
fn slide_ext_list(w: &mut W, raw: Option<&str>, comment_rel: Option<&str>) {
    let mut exts: Vec<String> = raw
        .filter(|r| !r.trim().is_empty())
        .and_then(|raw| crate::xml::parse(format!("<x>{raw}</x>").as_bytes()).ok())
        .map(|d| d.root.elements().filter(|e| e.is("ext") && e.has_attr("uri")).map(|e| e.to_xml()).collect())
        .unwrap_or_default();
    if let Some(rid) = comment_rel {
        let mut e = W::frag();
        e.open("p:ext", A::new().a("uri", crate::COMMENTS_EXT_URI));
        e.empty("p188:commentRel", A::new().a("xmlns:p188", NS_P188).a("r:id", rid));
        e.close("p:ext");
        exts.push(e.s);
    }
    if exts.is_empty() {
        return;
    }
    w.open0("p:extLst");
    for e in exts {
        w.raw(&e);
    }
    w.close("p:extLst");
}

fn notes_master_shapes(size: deckcraft_geom::Size) -> Vec<Shape> {
    let (w, h) = (size.width, size.height);
    let mk = |id: u32, name: &str, kind: PhType, idx: u32, x: f64, y: f64, ww: f64, hh: f64| Shape {
        id: ShapeId(id),
        name: name.into(),
        xfrm: Some(Xfrm::new(x, y, ww, hh)),
        ph: Some(Placeholder { kind, idx, size: (kind != PhType::SlideImage).then(|| "quarter".to_string()), ..Default::default() }),
        text: (kind != PhType::SlideImage).then(TextBody::default),
        ..Default::default()
    };
    let mut img = mk(4, "Slide Image Placeholder 3", PhType::SlideImage, 2, w * 0.125, h * 0.125, w * 0.75, h * 0.375);
    img.fill = Some(deckcraft_model::Fill::None);
    img.line = Some(deckcraft_model::Line::solid(deckcraft_model::ColorRef::rgb(deckcraft_color::Rgba::BLACK), 1.0));
    let mut body = mk(5, "Notes Placeholder 4", PhType::Body, 3, w * 0.1, h * 0.53, w * 0.8, h * 0.36);
    if let Some(t) = body.text.as_mut() {
        t.paragraphs = vec![Paragraph::new("Click to edit Master text styles")];
    }
    vec![
        mk(2, "Header Placeholder 1", PhType::Header, 0, 0.0, 0.0, w * 0.43, h * 0.05),
        mk(3, "Date Placeholder 2", PhType::Date, 1, w * 0.57, 0.0, w * 0.43, h * 0.05),
        img,
        body,
        mk(6, "Footer Placeholder 5", PhType::Footer, 4, 0.0, h * 0.95, w * 0.43, h * 0.05),
        mk(7, "Slide Number Placeholder 6", PhType::SlideNum, 5, w * 0.57, h * 0.95, w * 0.43, h * 0.05),
    ]
}

/// What the notes master should be on save. A master we read is written back, including its
/// header, footer, date and slide-number text. A deck that has never had one gets the placeholders
/// we generate.
struct NotesMasterWrite {
    shapes: Vec<Shape>,
    background: Option<Background>,
    color_map: Vec<(String, String)>,
    style: ListStyle,
    theme: Option<Theme>,
    csld_ext: Option<String>,
}

fn notes_master_write(p: &Presentation) -> Option<NotesMasterWrite> {
    let nm = p.notes_master.as_deref();
    let kept = nm.filter(|m| !m.shapes.is_empty());
    let has_notes = p.slides.iter().any(writes_notes);
    if !has_notes && nm.is_none() {
        return None;
    }
    let default_bg = || Background::style_ref(1001, deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Bg1));
    Some(match kept {
        Some(m) => NotesMasterWrite {
            shapes: m.shapes.clone(),
            background: Some(m.background.clone().unwrap_or_else(default_bg)),
            color_map: m.color_map.clone(),
            style: if m.body_style.is_empty() { notes_style() } else { m.body_style.clone() },
            theme: Some(m.theme.clone()),
            csld_ext: m.csld_ext.clone(),
        },
        // A master without placeholders of its own gets PowerPoint's defaults, keeping its
        // background and colour map.
        None => NotesMasterWrite {
            shapes: notes_master_shapes(p.notes_size),
            background: Some(nm.and_then(|m| m.background.clone()).unwrap_or_else(default_bg)),
            color_map: nm.map(|m| m.color_map.clone()).unwrap_or_default(),
            style: notes_style(),
            theme: None,
            csld_ext: nm.and_then(|m| m.csld_ext.clone()),
        },
    })
}

fn notes_style() -> ListStyle {
    let mut ls = deckcraft_model::text::ListStyle::default();
    for i in 0..9u8 {
        ls.set(
            i,
            deckcraft_model::text::LevelStyle {
                para: deckcraft_model::text::ParaProps {
                    margin_left: Some(36.0 * i as f64),
                    align: Some(deckcraft_model::text::Align::Left),
                    ..Default::default()
                },
                run: deckcraft_model::text::RunProps {
                    size: Some(12.0),
                    font: Some("+mn-lt".into()),
                    fill: Some(deckcraft_model::Fill::solid(deckcraft_model::ColorRef::scheme(deckcraft_color::SchemeSlot::Tx1))),
                    ..Default::default()
                },
            },
        );
    }
    ls
}

/// A plausible xsd:dateTime (`YYYY-MM-DD[THH:MM:SS(.frac)?(Z|±HH:MM)?]`): the ranges are
/// checked, so a model value like `2025-13-45T99:99` falls back to the default instead of
/// reaching a required `dt`/`created` attribute.
fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    let n = |r: std::ops::Range<usize>| s.get(r).and_then(|v| v.parse::<u32>().ok());
    let (Some(_), Some(mo), Some(d)) = (n(0..4), n(5..7), n(8..10)) else { return false };
    if b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || !(1..=12).contains(&mo) || !(1..=31).contains(&d) {
        return false;
    }
    match b.get(10) {
        None => true,
        Some(b'T') => match (n(11..13), n(14..16), n(17..19)) {
            (Some(h), Some(mi), Some(sec)) => h <= 23 && mi <= 59 && sec <= 60 && b.get(13) == Some(&b':') && b.get(16) == Some(&b':'),
            _ => false,
        },
        Some(_) => false,
    }
}

/// A copy of the presentation with every slide pointing at a layout that exists.
fn sanitized(p: &Presentation) -> std::borrow::Cow<'_, Presentation> {
    let mut need = p.masters.is_empty() || p.masters.iter().any(|m| m.layouts.is_empty());
    let layouts: std::collections::HashSet<_> = p.masters.iter().flat_map(|m| m.layouts.iter().map(|l| l.id)).collect();
    need |= p.slides.iter().any(|s| !layouts.contains(&s.layout));
    if !need {
        return std::borrow::Cow::Borrowed(p);
    }
    let mut q = p.clone();
    if q.masters.is_empty() {
        let (m, next) = defaults::build_master(q.slide_size, Default::default(), q.next_id.max(1));
        q.next_id = next;
        q.masters.push(Arc::new(m));
    }
    for m in q.masters.iter_mut() {
        if m.layouts.is_empty() {
            // An exhausted id space exports without the synthesized layout rather than with a
            // duplicated one (#407).
            let Some(raw) = q.next_id.max(1).checked_add(1) else { continue };
            let id = LayoutId(raw);
            q.next_id = raw;
            Arc::make_mut(m).layouts.push(Layout {
                id,
                name: "Blank".into(),
                kind: deckcraft_model::LayoutType::Blank,
                show_master_shapes: true,
                ..Default::default()
            });
        }
    }
    let first = q.masters.first().and_then(|m| m.layouts.first()).map(|l| l.id).unwrap_or_default();
    let ok: Vec<LayoutId> = q.masters.iter().flat_map(|m| m.layouts.iter().map(|l| l.id)).collect();
    for s in q.slides.iter_mut() {
        if !ok.contains(&s.layout) {
            Arc::make_mut(s).layout = first;
        }
    }
    std::borrow::Cow::Owned(q)
}

/// Package relationship type of a thumbnail part (ECMA-376 Part 2).
pub const RT_THUMBNAIL: &str = "http://schemas.openxmlformats.org/package/2006/relationships/metadata/thumbnail";
/// Part name of the thumbnail the writer makes.
pub const THUMBNAIL_PART: &str = "docProps/thumbnail.jpeg";

/// Write the package with `main_ct` as the main part's content type and an optional thumbnail.
pub fn export(p: &Presentation, main_ct: &str, thumbnail_jpeg: Option<Vec<u8>>) -> Result<Vec<u8>, PptxError> {
    let p = sanitized(p);
    let p: &Presentation = &p;
    let mut x = Exp {
        p,
        pkg: PackageOut::default(),
        media_parts: HashMap::new(),
        tags_copies: HashMap::new(),
        tags_owner: HashMap::new(),
        media_at: {
            let mut m = HashMap::new();
            for (i, item) in p.media.iter().enumerate() {
                m.entry(item.id).or_insert(i);
            }
            m
        },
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
        vml_parts: HashMap::new(),
        slide_parts: HashMap::new(),
        table_styles: vec![],
        table_over_cap: false,
        table_style_set: Default::default(),
        placeholder: None,
        slide_scheme: None,
    };
    for (i, s) in p.slides.iter().enumerate() {
        x.slide_parts.insert(s.id, format!("ppt/slides/slide{}.xml", i + 1));
    }
    let mut pres = Out::new("ppt/presentation.xml");

    // Masters, themes and layouts.
    let mut master_rids = vec![];
    let mut layout_parts: HashMap<LayoutId, String> = HashMap::new();
    let mut n_layout = 0u32;
    let mut big_id: u64 = 2_147_483_648;
    for (mi, m) in p.masters.iter().enumerate() {
        let mname = format!("ppt/slideMasters/slideMaster{}.xml", mi + 1);
        let tname = format!("ppt/theme/theme{}.xml", mi + 1);
        let mut mo = Out::new(&mname);
        let mut lrids = vec![];
        for l in &m.layouts {
            n_layout += 1;
            let lname = format!("ppt/slideLayouts/slideLayout{n_layout}.xml");
            layout_parts.insert(l.id, lname.clone());
            let rid = mo.rels.add("slideLayout", &opc::relative(&mname, &lname), false);
            lrids.push(rid);
            let mut lo = Out::new(&lname);
            lo.rels.add("slideMaster", &opc::relative(&lname, &mname), false);
            let xml = layout_xml(&mut x, &mut lo, l);
            x.pkg.xml_part(&lname, CT_LAYOUT, xml);
            x.pkg.rels(&lname, &lo.rels);
        }
        mo.rels.add("theme", &opc::relative(&mname, &tname), false);
        let mut to = Out::new(&tname);
        let txml = theme::theme_xml(&mut x, &mut to, &m.theme);
        x.pkg.xml_part(&tname, CT_THEME, txml);
        x.pkg.rels(&tname, &to.rels);
        let master_id = big_id;
        big_id += 1;
        let mut layout_ids = vec![];
        for rid in lrids {
            layout_ids.push((big_id, rid));
            big_id += 1;
        }
        let xml = master_xml(&mut x, &mut mo, m, &layout_ids);
        x.pkg.xml_part(&mname, CT_MASTER, xml);
        x.pkg.rels(&mname, &mo.rels);
        master_rids.push((master_id, pres.rels.add("slideMaster", &opc::relative("ppt/presentation.xml", &mname), false)));
    }

    // Notes master when a slide has notes, or the file already has one (its header and footer
    // live on the master, not on the notes slides).
    let notes_master = "ppt/notesMasters/notesMaster1.xml";
    let mut notes_master_rid = None;
    if let Some(nm) = notes_master_write(p) {
        let tname = format!("ppt/theme/theme{}.xml", p.masters.len() + 1);
        let mut no = Out::new(notes_master);
        no.rels.add("theme", &opc::relative(notes_master, &tname), false);
        let theme = nm.theme.or_else(|| p.masters.first().map(|m| m.theme.clone())).unwrap_or_default();
        let mut to = Out::new(&tname);
        let txml = theme::theme_xml(&mut x, &mut to, &theme);
        x.pkg.xml_part(&tname, CT_THEME, txml);
        x.pkg.rels(&tname, &to.rels);
        let mut w = W::new();
        root_open(&mut w, "p:notesMaster", A::new());
        csld(&mut w, &mut x, &mut no, "", nm.background.as_ref(), &nm.shapes, &[], false, nm.csld_ext.as_deref(), false);
        clr_map(&mut w, &nm.color_map);
        header_footer_flags(&mut w, p.notes_master.as_deref().and_then(|m| m.header_footer.as_ref()));
        dml::list_style(&mut w, &mut x, &mut no, "p:notesStyle", &nm.style);
        w.close("p:notesMaster");
        x.pkg.xml_part(notes_master, CT_NOTES_MASTER, w.finish());
        x.pkg.rels(notes_master, &no.rels);
        notes_master_rid = Some(pres.rels.add("notesMaster", &opc::relative("ppt/presentation.xml", notes_master), false));
    }

    // Handout master. Its header, footer, date and slide-number text live on this part; a deck
    // that has never had one does not gain an empty master on save.
    let handout_path = "ppt/handoutMasters/handoutMaster1.xml";
    let mut handout_rid = None;
    if let Some(hm) = p.handout_master.as_ref() {
        let tindex = p.masters.len() + 1 + usize::from(notes_master_rid.is_some());
        let tname = format!("ppt/theme/theme{tindex}.xml");
        let mut ho = Out::new(handout_path);
        ho.rels.add("theme", &opc::relative(handout_path, &tname), false);
        let mut to = Out::new(&tname);
        let txml = theme::theme_xml(&mut x, &mut to, &hm.theme);
        x.pkg.xml_part(&tname, CT_THEME, txml);
        x.pkg.rels(&tname, &to.rels);
        let mut w = W::new();
        root_open(&mut w, "p:handoutMaster", A::new());
        csld(&mut w, &mut x, &mut ho, &hm.name, hm.background.as_ref(), &hm.shapes, &[], false, hm.csld_ext.as_deref(), false);
        clr_map(&mut w, &hm.color_map);
        header_footer_flags(&mut w, hm.header_footer.as_ref());
        w.close("p:handoutMaster");
        x.pkg.xml_part(handout_path, CT_HANDOUT_MASTER, w.finish());
        x.pkg.rels(handout_path, &ho.rels);
        handout_rid = Some(pres.rels.add("handoutMaster", &opc::relative("ppt/presentation.xml", handout_path), false));
    }

    // Comment authors.
    let mut authors: Vec<CommentAuthor> = vec![];
    let mut author_map: HashMap<AuthorKey, usize> = HashMap::new();
    let mut n_comments = 0u32;

    // Slides.
    let mut slide_rids = vec![];
    for (i, s) in p.slides.iter().enumerate() {
        let sname = format!("ppt/slides/slide{}.xml", i + 1);
        let mut so = Out::new(&sname);
        if let Some(lp) = layout_parts.get(&s.layout) {
            so.rels.add("slideLayout", &opc::relative(&sname, lp), false);
        }
        if writes_notes(s) {
            let nname = format!("ppt/notesSlides/notesSlide{}.xml", i + 1);
            so.rels.add("notesSlide", &opc::relative(&sname, &nname), false);
            let mut no = Out::new(&nname);
            no.rels.add("notesMaster", &opc::relative(&nname, notes_master), false);
            no.rels.add("slide", &opc::relative(&nname, &sname), false);
            let xml = notes_xml(&mut x, &mut no, s);
            x.pkg.xml_part(&nname, CT_NOTES, xml);
            x.pkg.rels(&nname, &no.rels);
        }
        let mut comment_rel = None;
        if !s.comments.is_empty() {
            n_comments += 1;
            let cname = format!("ppt/comments/comment{n_comments}.xml");
            so.rels.add("comments", &opc::relative(&sname, &cname), false);
            x.pkg.xml_part(&cname, CT_COMMENTS, comments_xml(&s.comments, &mut authors, &mut author_map));
            // The modern threaded part next to the flattened legacy one (issue #70):
            // PowerPoint 2021+ and DeckCraft read replies and resolved state from it,
            // older readers keep the legacy part.
            let mname = format!("ppt/comments/modernComment{n_comments}.xml");
            let rid = so.rels.add(RT_COMMENTS_MODERN, &opc::relative(&sname, &mname), false);
            x.pkg.xml_part(&mname, CT_COMMENTS_MODERN, modern_comments_xml(&s.comments, &cname, &mut authors, &mut author_map));
            comment_rel = Some(rid);
        }
        let xml = slide_xml(&mut x, &mut so, s, comment_rel.as_deref());
        x.pkg.xml_part(&sname, CT_SLIDE, xml);
        x.pkg.rels(&sname, &so.rels);
        slide_rids.push(pres.rels.add("slide", &opc::relative("ppt/presentation.xml", &sname), false));
    }
    if !authors.is_empty() {
        let name = "ppt/commentAuthors.xml";
        let mut w = W::new();
        root_open(&mut w, "p:cmAuthorLst", A::new());
        for (i, author) in authors.iter().enumerate() {
            let attrs = A::new().a("id", i).a("name", &author.name).a("initials", &author.initials).a("lastIdx", author.last).a("clrIdx", i % 8);
            if let Some(identity) = &author.identity
                && (identity.user_id.is_some() || identity.provider_id.is_some())
            {
                w.open("p:cmAuthor", attrs);
                w.open0("p:extLst");
                w.open("p:ext", A::new().a("uri", "{19B8F6BF-5375-455C-9EA6-DF929625EA0E}"));
                let mut presence = A::new().a("xmlns:p15", "http://schemas.microsoft.com/office/powerpoint/2012/main");
                if let Some(user) = &identity.user_id {
                    presence = presence.a("userId", user);
                }
                if let Some(provider) = &identity.provider_id {
                    presence = presence.a("providerId", provider);
                }
                w.empty("p15:presenceInfo", presence);
                w.close("p:ext");
                w.close("p:extLst");
                w.close("p:cmAuthor");
            } else {
                w.empty("p:cmAuthor", attrs);
            }
        }
        w.close("p:cmAuthorLst");
        x.pkg.xml_part(name, CT_AUTHORS, w.finish());
        pres.rels.add("commentAuthors", "commentAuthors.xml", false);
        // The modern authors part the threaded comments' authorId GUIDs point at.
        let mut w = W::new();
        w.open("p188:authorLst", A::new().a("xmlns:p188", NS_P188));
        for author in &authors {
            let identity = author.identity.as_ref();
            w.empty(
                "p188:author",
                A::new()
                    .a("id", &author.guid)
                    .a("name", &author.name)
                    .a("initials", &author.initials)
                    .a("userId", identity.and_then(|i| i.user_id.as_deref()).unwrap_or(""))
                    .a("providerId", identity.and_then(|i| i.provider_id.as_deref()).unwrap_or("None")),
            );
        }
        w.close("p188:authorLst");
        x.pkg.xml_part("ppt/authors.xml", CT_AUTHORS_MODERN, w.finish());
        pres.rels.add(RT_AUTHORS_MODERN, "authors.xml", false);
    }

    // Presentation-level parts.
    let theme1 = "theme/theme1.xml";
    pres.rels.add("theme", theme1, false);
    pres.rels.add("presProps", "presProps.xml", false);
    pres.rels.add("viewProps", "viewProps.xml", false);
    pres.rels.add("tableStyles", "tableStyles.xml", false);
    x.pkg.xml_part("ppt/presProps.xml", CT_PRES_PROPS, pres_props_xml(p));
    x.pkg.xml_part("ppt/viewProps.xml", CT_VIEW_PROPS, view_props_xml(p));
    let ts = crate::tables::table_styles_xml(&x.table_styles, &p.table_styles);
    x.pkg.xml_part("ppt/tableStyles.xml", CT_TABLE_STYLES, ts);
    for (i, bytes) in p.printer_settings.iter().enumerate() {
        let name = format!("printerSettings/printerSettings{}.bin", i + 1);
        pres.rels.add(crate::read::RT_PRINTER_SETTINGS, &name, false);
        x.pkg.xml_part(&format!("ppt/{name}"), CT_PRINTER_SETTINGS, bytes.clone());
    }
    if matches!(main_ct, CT_PRES_MACRO | CT_TEMPLATE_MACRO | CT_SHOW_MACRO)
        && let Some(bytes) = &p.vba_project
    {
        pres.rels.add(crate::read::RT_VBA_PROJECT, "vbaProject.bin", false);
        // A part override leaves the shared .bin default available for ActiveX controls.
        x.pkg.xml_part("ppt/vbaProject.bin", CT_VBA_PROJECT, bytes.clone());
    }
    let pxml = presentation_xml(&mut x, &mut pres, &master_rids, notes_master_rid.as_deref(), handout_rid.as_deref(), &slide_rids);
    x.pkg.xml_part("ppt/presentation.xml", main_ct, pxml);
    // Kept parts never replace a part the writer makes.
    let kept: Vec<_> = p
        .kept_parts
        .iter()
        .filter(|k| {
            let n = k.name.to_ascii_lowercase();
            !n.is_empty()
                && !n.contains("..")
                && !n.starts_with("ppt/")
                && !n.starts_with("docprops/core")
                && !n.starts_with("docprops/app")
                && !n.starts_with("docprops/thumbnail")
                && !n.starts_with("[content_types]")
                && n != "_rels/.rels"
                && k.rel_type != RT_THUMBNAIL
        })
        .collect();
    for k in kept.iter().filter(|k| !k.rel_type.is_empty() && !k.from_root) {
        pres.rels.add_new(&k.rel_type, &opc::relative("ppt/presentation.xml", &k.name), false);
    }
    x.pkg.rels("ppt/presentation.xml", &pres.rels);
    for k in &kept {
        if k.content_type.is_empty() {
            x.pkg.raw(&k.name, k.xml.clone().into_bytes());
        } else {
            x.pkg.xml_part(&k.name, &k.content_type, k.xml.clone().into_bytes());
        }
    }

    // Document properties and package relationships.
    x.pkg.xml_part("docProps/core.xml", CT_CORE, core_xml(p));
    x.pkg.xml_part("docProps/app.xml", CT_APP, app_xml(p));
    let mut root = RelsOut::default();
    root.add("officeDocument", "ppt/presentation.xml", false);
    root.add(opc::RT_CORE, "docProps/core.xml", false);
    root.add("extended-properties", "docProps/app.xml", false);
    // Only the caller's fresh thumbnail, never an imported (stale) one; none for an empty deck.
    if let Some(jpeg) = thumbnail_jpeg.filter(|j| !j.is_empty() && !p.slides.is_empty()) {
        x.pkg.binary(THUMBNAIL_PART, "image/jpeg", jpeg);
        root.add(RT_THUMBNAIL, THUMBNAIL_PART, false);
    }
    for k in kept.iter().filter(|k| !k.rel_type.is_empty() && k.from_root) {
        root.add_new(&k.rel_type, &k.name, false);
    }
    x.pkg.rels("", &root);
    if x.table_over_cap {
        return Err(PptxError::Unsupported(format!(
            "a table has more than {} cells; export refused rather than drop rows",
            deckcraft_model::table::MAX_CELLS
        )));
    }
    x.pkg.finish()
}

fn layout_xml(x: &mut Exp, o: &mut Out, l: &Layout) -> Vec<u8> {
    let mut w = W::new();
    timing_root_open(
        &mut w,
        "p:sldLayout",
        A::new()
            .o("showMasterSp", (!l.show_master_shapes).then_some("0"))
            .b("showMasterPhAnim", l.show_master_placeholder_animations)
            .o("matchingName", l.matching_name.as_deref())
            .a("type", l.kind.xml())
            .t("preserve", l.preserve)
            .t("userDrawn", l.user_drawn),
        l.raw_timing.as_deref(),
    );
    let ids = csld(&mut w, x, o, &l.name, l.background.as_ref(), &l.shapes, &[], l.tree_user_drawn, l.csld_ext.as_deref(), true);
    clr_map_ovr(&mut w, l.color_map.as_deref());
    if let Some(t) = &l.transition {
        timing::transition(&mut w, x, o, t);
    }
    timing::kept_timing(&mut w, l.raw_timing.as_deref(), &ids);
    header_footer_flags(&mut w, l.header_footer.as_ref());
    ext_list(&mut w, ext_children(l.raw_ext.as_deref()).as_deref());
    w.close("p:sldLayout");
    w.finish()
}

/// `p:hf`, with only the attributes the file had; nothing when None.
fn header_footer_flags(w: &mut W, hf: Option<&HeaderFooterFlags>) {
    if let Some(hf) = hf {
        w.empty("p:hf", A::new().b("sldNum", hf.slide_number).b("hdr", hf.header).b("ftr", hf.footer).b("dt", hf.date));
    }
}

fn master_xml(x: &mut Exp, o: &mut Out, m: &Master, layouts: &[(u64, String)]) -> Vec<u8> {
    let mut w = W::new();
    timing_root_open(&mut w, "p:sldMaster", A::new().t("preserve", m.preserve), m.raw_timing.as_deref());
    let ids = csld(&mut w, x, o, &m.name, m.background.as_ref(), &m.shapes, &[], m.tree_user_drawn, m.csld_ext.as_deref(), true);
    clr_map(&mut w, &m.color_map);
    w.open0("p:sldLayoutIdLst");
    for (id, rid) in layouts {
        w.empty("p:sldLayoutId", A::new().a("id", id).a("r:id", rid));
    }
    w.close("p:sldLayoutIdLst");
    if let Some(t) = &m.transition {
        timing::transition(&mut w, x, o, t);
    }
    timing::kept_timing(&mut w, m.raw_timing.as_deref(), &ids);
    header_footer_flags(&mut w, m.header_footer.as_ref());
    // Only the styles the master has. A master without them (LibreOffice writes none) inherits
    // the presentation's default text style; filling in our defaults here changed every
    // placeholder's size, bullets and kerning on the next open.
    let styles = [("p:titleStyle", &m.title_style), ("p:bodyStyle", &m.body_style), ("p:otherStyle", &m.other_style)];
    if styles.iter().any(|(_, s)| !s.is_empty()) {
        w.open0("p:txStyles");
        for (tag, s) in styles {
            if !s.is_empty() {
                dml::list_style(&mut w, x, o, tag, s);
            }
        }
        w.close("p:txStyles");
    }
    ext_list(&mut w, ext_children(m.raw_ext.as_deref()).as_deref());
    w.close("p:sldMaster");
    w.finish()
}

fn slide_xml(x: &mut Exp, o: &mut Out, s: &Slide, comment_rel: Option<&str>) -> Vec<u8> {
    let mut w = W::new();
    root_open(
        &mut w,
        "p:sld",
        A::new()
            .o("showMasterSp", (!s.show_master_shapes).then_some("0"))
            .b("showMasterPhAnim", s.show_master_placeholder_animations)
            .o("show", s.hidden.then_some("0")),
    );
    let ext = slide_csld_ext(s.csld_ext.as_deref(), s.creation_id.as_deref());
    let ids = csld(&mut w, x, o, &s.name, s.background.as_ref(), &s.shapes, &s.tags, false, Some(&ext), true);
    clr_map_ovr(&mut w, s.color_map.as_deref());
    if let Some(t) = &s.transition {
        timing::transition(&mut w, x, o, t);
    }
    x.slide_scheme = deckcraft_model::resolve::Ctx::for_slide(x.p, s).map(|c| c.scheme);
    timing::timing(&mut w, x, o, &s.animations, &s.shapes, &ids);
    x.slide_scheme = None;
    slide_ext_list(&mut w, s.raw_ext.as_deref(), comment_rel);
    w.close("p:sld");
    w.finish()
}

/// Whether the slide gets a notes part: notes text or own shapes besides a lone slide number
/// (PowerPoint recreates such a notes page on demand).
fn writes_notes(s: &Arc<Slide>) -> bool {
    !s.notes.is_empty() || s.has_notes_slide || s.notes_shapes.iter().any(|sh| sh.ph_type() != Some(PhType::SlideNum))
}

/// A notes slide: the slide image, the body, then the page's own shapes.
fn notes_xml(x: &mut Exp, o: &mut Out, s: &Slide) -> Vec<u8> {
    let (notes, extra) = (&s.notes, &s.notes_shapes);
    let mut w = W::new();
    root_open(
        &mut w,
        "p:notes",
        A::new().b("showMasterSp", s.notes_show_master_shapes).b("showMasterPhAnim", s.notes_show_master_placeholder_animations),
    );
    let img = Shape {
        id: ShapeId(2),
        name: "Slide Image Placeholder 1".into(),
        ph: Some(Placeholder { kind: PhType::SlideImage, ..Default::default() }),
        xfrm: s.notes_image_xfrm,
        ..Default::default()
    };
    let body = Shape {
        id: ShapeId(3),
        name: "Notes Placeholder 2".into(),
        ph: Some(Placeholder { kind: PhType::Body, idx: 1, ..Default::default() }),
        xfrm: s.notes_body_xfrm,
        text: Some(notes.clone()),
        ..Default::default()
    };
    let mut list = vec![img, body];
    list.extend(extra.iter().cloned());
    let name = s.notes_name.as_deref().unwrap_or("");
    csld(&mut w, x, o, name, s.notes_background.as_ref(), &list, &[], false, s.notes_csld_ext.as_deref(), false);
    clr_map_ovr(&mut w, s.notes_color_map.as_deref());
    w.close("p:notes");
    w.finish()
}

fn comments_xml(list: &[Comment], authors: &mut Vec<CommentAuthor>, author_map: &mut HashMap<AuthorKey, usize>) -> Vec<u8> {
    let mut w = W::new();
    root_open(&mut w, "p:cmLst", A::new());
    let mut flat: Vec<&Comment> = vec![];
    for c in list.iter().take(10_000) {
        flat.push(c);
        for r in c.replies.iter().take(1000) {
            flat.push(r);
        }
    }
    for c in flat {
        let ai = author_slot(c, authors, author_map);
        let idx = match authors.get_mut(ai) {
            Some(a) => {
                a.last = a.last.saturating_add(1);
                a.last
            }
            None => 1,
        };
        let dt = if valid_date(&c.date) { c.date.clone() } else { "2024-01-01T00:00:00.000".into() };
        w.open("p:cm", A::new().a("authorId", ai).a("dt", dt).a("idx", idx));
        let pos = |v: f64| if v.is_finite() { (v * 8.0).round().clamp(0.0, 1.0e9) as i64 } else { 0 };
        w.empty("p:pos", A::new().a("x", pos(c.x)).a("y", pos(c.y)));
        w.elt("p:text", &c.text);
        w.close("p:cm");
    }
    w.close("p:cmLst");
    w.finish()
}

type AuthorKey = (String, Option<deckcraft_model::CommentAuthorIdentity>);

struct CommentAuthor {
    name: String,
    initials: String,
    identity: Option<deckcraft_model::CommentAuthorIdentity>,
    guid: String,
    last: u32,
}

/// Allocate one slot for each display name and imported identity. Both output formats and
/// replies use this same slot; a name alone is sufficient only for comments without metadata.
fn author_slot(c: &Comment, authors: &mut Vec<CommentAuthor>, map: &mut HashMap<AuthorKey, usize>) -> usize {
    let author = if c.author.is_empty() { "Author" } else { &c.author };
    let key = (author.to_string(), c.author_identity.clone());
    if let Some(&i) = map.get(&key) {
        return i;
    }
    let initials = if c.initials.is_empty() { author.chars().filter(|ch| ch.is_alphabetic()).take(2).collect() } else { c.initials.clone() };
    let idx = authors.len();
    let mut guid = c.author_identity.as_ref().and_then(|i| i.id.clone()).unwrap_or_else(|| author_guid(author));
    // Same-name imported users (or edited copies of an imported author) must never share a GUID.
    let mut salt = idx;
    while authors.iter().any(|a| a.guid == guid) {
        guid = author_guid(&format!("{author}:{salt}"));
        salt = salt.saturating_add(1);
    }
    authors.push(CommentAuthor { name: author.to_string(), initials, identity: c.author_identity.clone(), guid, last: 0 });
    map.insert(key, idx);
    idx
}

/// The modern (p188) threaded-comment part: replies nest and the resolved state is kept, which
/// the flattened legacy part cannot express (issue #70).
fn modern_comments_xml(list: &[Comment], part: &str, authors: &mut Vec<CommentAuthor>, author_map: &mut HashMap<AuthorKey, usize>) -> Vec<u8> {
    let mut w = W::new();
    w.open("p188:cmLst", A::new().a("xmlns:p188", NS_P188).a("xmlns:a", NS_A).a("xmlns:r", NS_R));
    for (ti, c) in list.iter().take(10_000).enumerate() {
        modern_comment(&mut w, c, part, ti, authors, author_map, 0);
    }
    w.close("p188:cmLst");
    w.finish()
}

fn modern_comment(
    w: &mut W,
    c: &Comment,
    part: &str,
    ti: usize,
    authors: &mut Vec<CommentAuthor>,
    author_map: &mut HashMap<AuthorKey, usize>,
    depth: usize,
) {
    let ai = author_slot(c, authors, author_map);
    let author = authors.get(ai).map(|a| a.guid.clone()).unwrap_or_default();
    let dt = if valid_date(&c.date) { c.date.clone() } else { "2024-01-01T00:00:00.000".into() };
    let mut a = A::new().a("id", crate::tables::guid(&format!("deckcraft-comment:{part}:{ti}"))).a("authorId", author).a("created", dt);
    if c.resolved {
        a = a.a("status", "resolved");
    }
    w.open("p188:cm", a);
    w.empty0("p188:unknownAnchor");
    let emu = |v: f64| if v.is_finite() { (v * 12_700.0).round().clamp(0.0, 1.0e9) as i64 } else { 0 };
    w.empty("p188:pos", A::new().a("x", emu(c.x)).a("y", emu(c.y)));
    if depth < 4 && !c.replies.is_empty() {
        w.open0("p188:replyLst");
        for (ri, r) in c.replies.iter().take(1000).enumerate() {
            let ri_ai = author_slot(r, authors, author_map);
            let r_author = authors.get(ri_ai).map(|a| a.guid.clone()).unwrap_or_default();
            let rdt = if valid_date(&r.date) { r.date.clone() } else { "2024-01-01T00:00:00.000".into() };
            let mut ra =
                A::new().a("id", crate::tables::guid(&format!("deckcraft-comment:{part}:{ti}:{ri}"))).a("authorId", r_author).a("created", rdt);
            if r.resolved {
                ra = ra.a("status", "resolved");
            }
            w.open("p188:reply", ra);
            tx_body(w, &r.text);
            w.close("p188:reply");
        }
        w.close("p188:replyLst");
    }
    tx_body(w, &c.text);
    w.close("p188:cm");
}

/// An `a:txBody` with one paragraph per line, the shape the reader re-joins with `\n`.
fn tx_body(w: &mut W, text: &str) {
    w.open0("p188:txBody");
    w.empty0("a:bodyPr");
    for line in text.split('\n') {
        w.open0("a:p");
        w.open0("a:r");
        w.empty("a:rPr", A::new().a("lang", "en-US"));
        w.elt("a:t", line);
        w.close("a:r");
        w.close("a:p");
    }
    w.close("p188:txBody");
}

/// The modern author id for a name: the same GUID the authors part writes.
fn author_guid(name: &str) -> String {
    crate::tables::guid(&format!("deckcraft-comment-author:{name}"))
}

/// Sections with every slide in exactly one section, in slide order.
/// The `p14:section/@id` written for section `i`.
fn section_guid(i: usize, name: &str) -> String {
    crate::tables::guid(&format!("section:{i}:{name}"))
}

/// The id written for the section that starts with slide `index` (what a section zoom names).
pub(crate) fn section_starting_at(p: &Presentation, index: usize) -> Option<String> {
    section_slides(p).iter().enumerate().find(|(_, (_, list))| list.first() == Some(&index)).map(|(i, (name, _))| section_guid(i, name))
}

fn section_slides(p: &Presentation) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = p.sections.iter().map(|s| (s.name.clone(), vec![])).collect();
    if out.is_empty() {
        return out;
    }
    // Each slide's first section, found once: a section may name a slide many times.
    let mut first: HashMap<SlideId, usize> = HashMap::new();
    for (k, sec) in p.sections.iter().enumerate() {
        for id in &sec.slides {
            first.entry(*id).or_insert(k);
        }
    }
    let mut cur = 0usize;
    for (i, s) in p.slides.iter().enumerate() {
        if let Some(&k) = first.get(&s.id)
            && k >= cur
        {
            cur = k;
        }
        if let Some(sec) = out.get_mut(cur) {
            sec.1.push(i);
        }
    }
    out
}

/// One embedded typeface, with the relationship id of each face that had bytes.
struct WrittenFont {
    typeface: String,
    panose: Option<String>,
    pitch_family: Option<u8>,
    charset: Option<u8>,
    regular: Option<String>,
    bold: Option<String>,
    italic: Option<String>,
    bold_italic: Option<String>,
}

impl WrittenFont {
    fn any(&self) -> bool {
        self.regular.is_some() || self.bold.is_some() || self.italic.is_some() || self.bold_italic.is_some()
    }
}

/// Font parts for `p:embeddedFontLst`. One part per distinct media item, named `ppt/fonts/fontN.fntdata`.
fn write_embedded_fonts(x: &mut Exp, o: &mut Out) -> Vec<WrittenFont> {
    struct Plan {
        typeface: String,
        panose: Option<String>,
        pitch_family: Option<u8>,
        charset: Option<u8>,
        regular: Option<MediaId>,
        bold: Option<MediaId>,
        italic: Option<MediaId>,
        bold_italic: Option<MediaId>,
    }
    let mut plans = Vec::new();
    for font in x.p.embedded_fonts.iter().take(64) {
        let typeface = font.typeface.trim();
        if typeface.is_empty() {
            continue;
        }
        plans.push(Plan {
            typeface: typeface.chars().take(255).collect(),
            panose: font.panose.clone().filter(|s| s.len() == 20 && s.chars().all(|c| c.is_ascii_hexdigit())),
            pitch_family: font.pitch_family,
            charset: font.charset,
            regular: font.regular,
            bold: font.bold,
            italic: font.italic,
            bold_italic: font.bold_italic,
        });
    }
    let mut seen_part: HashMap<MediaId, String> = HashMap::new();
    let mut n = 0u32;
    let mut rel = |x: &mut Exp, o: &mut Out, id: Option<MediaId>| -> Option<String> {
        let id = id?;
        if let Some(rid) = seen_part.get(&id) {
            return Some(rid.clone());
        }
        let m = x.media(id)?;
        if m.data.is_empty() || m.data.len() > 32 * 1024 * 1024 {
            return None;
        }
        let bytes = m.data.as_ref().clone();
        n = n.saturating_add(1);
        let name = format!("ppt/fonts/font{n}.fntdata");
        x.pkg.binary(&name, "application/x-fontdata", bytes);
        let rid = o.rels.add("font", &opc::relative("ppt/presentation.xml", &name), false);
        seen_part.insert(id, rid.clone());
        Some(rid)
    };
    let mut seen_face = Vec::new();
    let mut out = Vec::new();
    for font in plans {
        let written = WrittenFont {
            typeface: font.typeface,
            panose: font.panose,
            pitch_family: font.pitch_family,
            charset: font.charset,
            regular: rel(x, o, font.regular),
            bold: rel(x, o, font.bold),
            italic: rel(x, o, font.italic),
            bold_italic: rel(x, o, font.bold_italic),
        };
        if written.any() && !seen_face.iter().any(|s| s == &written.typeface) {
            seen_face.push(written.typeface.clone());
            out.push(written);
        }
    }
    out
}

fn presentation_xml(x: &mut Exp, o: &mut Out, masters: &[(u64, String)], notes: Option<&str>, handout: Option<&str>, slides: &[String]) -> Vec<u8> {
    let fonts = write_embedded_fonts(x, o);
    let p = x.p;
    let mut w = W::new();
    let first = (p.first_slide_number != 1).then_some(p.first_slide_number.min(9999));
    let opt = p.options;
    let bit = |v: Option<bool>| v.map(|b| if b { "1" } else { "0" });
    root_open(
        &mut w,
        "p:presentation",
        A::new()
            .o("serverZoom", opt.server_zoom)
            .o("showSpecialPlsOnTitleSld", bit(opt.show_special_pls_on_title_sld))
            .o("rtl", bit(opt.rtl))
            .o("removePersonalInfoOnSave", bit(opt.remove_personal_info_on_save))
            .a("saveSubsetFonts", bit(opt.save_subset_fonts).unwrap_or("1"))
            .t("embedTrueTypeFonts", !fonts.is_empty())
            .o("firstSlideNum", first)
            .o("strictFirstAndLastChars", bit(opt.strict_first_and_last_chars))
            .o("bookmarkIdSeed", opt.bookmark_id_seed.filter(|v| *v >= 1))
            .o("autoCompressPictures", bit(opt.auto_compress_pictures))
            .o("compatMode", bit(opt.compat_mode)),
    );
    w.open0("p:sldMasterIdLst");
    for (id, rid) in masters {
        w.empty("p:sldMasterId", A::new().a("id", id).a("r:id", rid));
    }
    w.close("p:sldMasterIdLst");
    if let Some(n) = notes {
        w.open0("p:notesMasterIdLst");
        w.empty("p:notesMasterId", A::new().a("r:id", n));
        w.close("p:notesMasterIdLst");
    }
    if let Some(h) = handout {
        w.open0("p:handoutMasterIdLst");
        w.empty("p:handoutMasterId", A::new().a("r:id", h));
        w.close("p:handoutMasterIdLst");
    }
    if !slides.is_empty() {
        w.open0("p:sldIdLst");
        for (i, rid) in slides.iter().enumerate() {
            w.empty("p:sldId", A::new().a("id", 256 + i).a("r:id", rid));
        }
        w.close("p:sldIdLst");
    }
    let clamp = |v: f64| dml::emu(v).clamp(914_400, 51_206_400);
    let (cx, cy) = (clamp(p.slide_size.width), clamp(p.slide_size.height));
    // A size name only while the size is still the one it named.
    let size_name = p.slide_size_type.as_ref().filter(|t| t.cx == cx && t.cy == cy && deckcraft_model::SLIDE_SIZE_TYPES.contains(&t.name.as_str()));
    w.empty("p:sldSz", A::new().a("cx", cx).a("cy", cy).o("type", size_name.map(|t| t.name.as_str())));
    w.empty("p:notesSz", A::new().a("cx", dml::emu_pos(p.notes_size.width).max(1)).a("cy", dml::emu_pos(p.notes_size.height).max(1)));
    if !fonts.is_empty() {
        w.open0("p:embeddedFontLst");
        for f in &fonts {
            w.open0("p:embeddedFont");
            w.empty(
                "p:font",
                A::new().a("typeface", &f.typeface).o("panose", f.panose.clone()).o("pitchFamily", f.pitch_family).o("charset", f.charset),
            );
            for (tag, rid) in [("p:regular", &f.regular), ("p:bold", &f.bold), ("p:italic", &f.italic), ("p:boldItalic", &f.bold_italic)] {
                if let Some(rid) = rid {
                    w.empty(tag, A::new().a("r:id", rid));
                }
            }
            w.close("p:embeddedFont");
        }
        w.close("p:embeddedFontLst");
    }
    if !p.custom_shows.is_empty() {
        w.open0("p:custShowLst");
        for (i, cs) in p.custom_shows.iter().enumerate() {
            w.open("p:custShow", A::new().a("name", &cs.name).a("id", i));
            w.open0("p:sldLst");
            for sid in &cs.slides {
                if let Some(part) = x.slide_parts.get(sid).cloned() {
                    let rid = o.rels.add("slide", &opc::relative("ppt/presentation.xml", &part), false);
                    w.empty("p:sld", A::new().a("r:id", rid));
                }
            }
            w.close("p:sldLst");
            w.close("p:custShow");
        }
        w.close("p:custShowLst");
    }
    if let Some(album) = &p.photo_album {
        w.empty(
            "p:photoAlbum",
            A::new().o("layout", album.layout.as_deref()).o("frame", album.frame.as_deref()).b("bw", album.bw).b("showCaptions", album.show_captions),
        );
    }
    cust_data(&mut w, x, o, &p.tags);
    if let Some(k) = &p.kinsoku {
        w.empty("p:kinsoku", A::new().o("lang", k.lang.as_deref()).a("invalStChars", &k.inval_st_chars).a("invalEndChars", &k.inval_end_chars));
    }
    // New presentations always have one; a file that had none (LibreOffice writes none) keeps
    // having none, so its text keeps the size and kerning it opened with.
    if !p.default_text_style.is_empty() {
        dml::list_style(&mut w, x, o, "p:defaultTextStyle", &p.default_text_style);
    }
    if let Some(v) = &p.modify_verifier {
        let mut a = A::new();
        for (k, val) in &v.attrs {
            // Only CT_ModifyVerifier's own attributes, with the static name the builder needs.
            if let Some(name) = deckcraft_model::MODIFY_VERIFIER_ATTRS.iter().find(|n| **n == k.as_str()) {
                a = a.a(name, val);
            }
        }
        w.empty("p:modifyVerifier", a);
    }
    let sections = section_slides(p);
    let raw = p.raw_ext.as_deref().filter(|r| !r.trim().is_empty());
    if !sections.is_empty() || raw.is_some() {
        let mut inner = W::frag();
        if !sections.is_empty() {
            inner.open("p:ext", A::new().a("uri", crate::SECTION_EXT_URI));
            inner.open("p14:sectionLst", A::new().a("xmlns:p14", NS_P14));
            for (i, (name, list)) in sections.iter().enumerate() {
                inner.open("p14:section", A::new().a("name", name).a("id", section_guid(i, name)));
                inner.open0("p14:sldIdLst");
                for si in list {
                    inner.empty("p14:sldId", A::new().a("id", 256 + si));
                }
                inner.close("p14:sldIdLst");
                inner.close("p14:section");
            }
            inner.close("p14:sectionLst");
            inner.close("p:ext");
        }
        if let Some(r) = raw {
            inner.raw(r);
        }
        ext_list(&mut w, Some(&inner.s));
    }
    w.close("p:presentation");
    w.finish()
}

fn pres_props_xml(p: &Presentation) -> Vec<u8> {
    let s = &p.show;
    let mut w = W::new();
    let kept = p.pres_props_kept.as_ref();
    let raw = |f: fn(&deckcraft_model::KeptPresProps) -> &Option<String>| kept.and_then(|k| f(k).as_deref()).filter(|x| !x.trim().is_empty());
    root_open(&mut w, "p:presentationPr", A::new());
    // Schema order (§19.2.1.27): htmlPubPr (not kept), webPr, prnPr, showPr, clrMru, extLst.
    for x in [raw(|k| &k.web), raw(|k| &k.print)].into_iter().flatten() {
        w.raw(x);
    }
    w.open(
        "p:showPr",
        A::new()
            .t("loop", s.loop_until_esc)
            .a("showNarration", if s.without_narration { 0 } else { 1 })
            .o("showAnimation", s.without_animation.then_some("0"))
            .o("useTimings", (!s.use_timings).then_some("0")),
    );
    match s.show_type.as_str() {
        "browsed" => w.empty("p:browse", A::new().b("showScrollbar", s.browse_scrollbar)),
        "kiosk" => w.empty("p:kiosk", A::new().o("restart", s.kiosk_restart_ms)),
        _ => w.empty0("p:present"),
    }
    let custom = s.custom_show.as_ref().and_then(|n| p.custom_shows.iter().position(|c| c.name == *n));
    match (custom, s.range) {
        (Some(i), _) => w.empty("p:custShow", A::new().a("id", i)),
        (None, Some((a, b))) => w.empty("p:sldRg", A::new().a("st", a.max(1)).a("end", b.max(a).max(1))),
        _ => w.empty0("p:sldAll"),
    }
    w.open0("p:penClr");
    w.val("a:srgbClr", s.pen_color.hex());
    w.close("p:penClr");
    // The media-controls extension is written from the model, never from the kept XML.
    let (media, show_exts): (Vec<_>, Vec<_>) =
        kept.map(|k| k.show_exts.as_slice()).unwrap_or_default().iter().partition(|x| x.contains(MEDIA_CTRLS_EXT));
    // "Show media controls" is PowerPoint's p14 extension; absent means shown. A file that said
    // so explicitly keeps saying it.
    let media_ext = !s.show_media_controls || !media.is_empty();
    if s.laser_color_ref.is_some() || media_ext || !show_exts.is_empty() {
        w.open0("p:extLst");
        if media_ext {
            w.open("p:ext", A::new().a("uri", MEDIA_CTRLS_EXT));
            w.empty("p14:showMediaCtrls", A::new().a("xmlns:p14", NS_P14).a("val", u8::from(s.show_media_controls)));
            w.close("p:ext");
        }
        if let Some(c) = &s.laser_color_ref {
            w.open("p:ext", A::new().a("uri", "{EC167BDD-8182-4AB7-AECC-EB403E3ABB37}"));
            w.open("p14:laserClr", A::new().a("xmlns:p14", NS_P14));
            dml::color(&mut w, c);
            w.close("p14:laserClr");
            w.close("p:ext");
        }
        for x in show_exts {
            w.raw(x);
        }
        w.close("p:extLst");
    }
    w.close("p:showPr");
    for x in [raw(|k| &k.recent_colors), raw(|k| &k.ext_lst)].into_iter().flatten() {
        w.raw(x);
    }
    w.close("p:presentationPr");
    w.finish()
}

const MEDIA_CTRLS_EXT: &str = "{2FDB2607-1784-4EEB-B798-7EB5836EED8A}";

fn view_props_xml(p: &Presentation) -> Vec<u8> {
    let mut w = W::new();
    let kept = p.view_props_kept.as_ref();
    let raw = |f: fn(&deckcraft_model::KeptViewProps) -> &Option<String>| kept.and_then(|k| f(k).as_deref()).filter(|x| !x.trim().is_empty());
    root_open(
        &mut w,
        "p:viewPr",
        A::new().o("lastView", kept.and_then(|k| k.last_view.as_deref())).b("showComments", kept.and_then(|k| k.show_comments)),
    );
    // Schema order (§19.2.2.18): normalViewPr, slideViewPr, outlineViewPr, notesTextViewPr,
    // sorterViewPr, notesViewPr, gridSpacing, extLst.
    if let Some(x) = raw(|k| &k.normal) {
        w.raw(x);
    } else {
        w.open0("p:normalViewPr");
        w.empty("p:restoredLeft", A::new().a("sz", 15620));
        w.empty("p:restoredTop", A::new().a("sz", 94660));
        w.close("p:normalViewPr");
    }
    let flags = kept.map(|k| (k.snap_to_grid, k.snap_to_objects, k.show_guides)).unwrap_or_default();
    let slide_view = raw(|k| &k.slide_view);
    if !p.guides.is_empty() || slide_view.is_some() || flags != (None, None, None) {
        w.open0("p:slideViewPr");
        w.open("p:cSldViewPr", A::new().b("snapToGrid", flags.0).b("snapToObjects", flags.1).b("showGuides", flags.2));
        if let Some(x) = slide_view {
            w.raw(x);
        } else {
            w.open0("p:cViewPr");
            w.open0("p:scale");
            w.empty("a:sx", A::new().a("n", 100).a("d", 100));
            w.empty("a:sy", A::new().a("n", 100).a("d", 100));
            w.close("p:scale");
            w.empty("p:origin", A::new().a("x", 0).a("y", 0));
            w.close("p:cViewPr");
        }
        // Drawing guides; `pos` is in eighths of a point (576 per inch).
        w.open0("p:guideLst");
        for g in p.guides.iter().take(1000) {
            let pos = (g.pos * 8.0).round().clamp(-1.0e9, 1.0e9) as i64;
            let a = if g.vertical { A::new().a("pos", pos) } else { A::new().a("orient", "horz").a("pos", pos) };
            w.empty("p:guide", a);
        }
        w.close("p:guideLst");
        w.close("p:cSldViewPr");
        w.close("p:slideViewPr");
    }
    for x in [raw(|k| &k.outline), raw(|k| &k.notes_text), raw(|k| &k.sorter), raw(|k| &k.notes)].into_iter().flatten() {
        w.raw(x);
    }
    if let Some(x) = raw(|k| &k.grid_spacing) {
        w.raw(x);
    } else {
        w.empty("p:gridSpacing", A::new().a("cx", 76200).a("cy", 76200));
    }
    if let Some(x) = raw(|k| &k.ext_lst) {
        w.raw(x);
    }
    w.close("p:viewPr");
    w.finish()
}

fn core_xml(p: &Presentation) -> Vec<u8> {
    let pr = &p.props;
    let mut w = W::new();
    w.open(
        "cp:coreProperties",
        A::new()
            .a("xmlns:cp", "http://schemas.openxmlformats.org/package/2006/metadata/core-properties")
            .a("xmlns:dc", "http://purl.org/dc/elements/1.1/")
            .a("xmlns:dcterms", "http://purl.org/dc/terms/")
            .a("xmlns:dcmitype", "http://purl.org/dc/dcmitype/")
            .a("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
    );
    for (tag, v) in [
        ("dc:title", &pr.title),
        ("dc:subject", &pr.subject),
        ("dc:creator", &pr.author),
        ("cp:keywords", &pr.keywords),
        ("dc:description", &pr.comments),
        ("cp:category", &pr.category),
        ("cp:lastModifiedBy", &pr.last_modified_by),
        ("dc:identifier", &pr.identifier),
        ("dc:language", &pr.language),
        ("cp:contentStatus", &pr.content_status),
        ("cp:version", &pr.version),
    ] {
        if !v.is_empty() {
            w.elt(tag, v);
        }
    }
    if pr.revision > 0 {
        w.elt("cp:revision", &pr.revision.to_string());
    }
    // Plain text, unlike created/modified (no xsi:type), as PowerPoint writes it.
    if valid_date(&pr.last_printed) {
        w.elt("cp:lastPrinted", &pr.last_printed);
    }
    for (tag, v) in [("dcterms:created", &pr.created), ("dcterms:modified", &pr.modified)] {
        if valid_date(v) {
            w.open(tag, A::new().a("xsi:type", "dcterms:W3CDTF"));
            w.text(v);
            w.close(tag);
        }
    }
    w.close("cp:coreProperties");
    w.finish()
}

fn app_xml(p: &Presentation) -> Vec<u8> {
    let mut w = W::new();
    w.open(
        "Properties",
        A::new()
            .a("xmlns", "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties")
            .a("xmlns:vt", "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"),
    );
    w.elt("Application", deckcraft_model::brand::APP_NAME);
    w.elt("Slides", &p.slides.len().to_string());
    w.elt("Notes", &p.slides.iter().filter(|s| !s.notes.is_empty() || s.has_notes_slide).count().to_string());
    w.elt("HiddenSlides", &p.slides.iter().filter(|s| s.hidden).count().to_string());
    // CT_Properties sequence: Manager, Company, ..., HyperlinkBase.
    for (tag, v) in [("Manager", &p.props.manager), ("Company", &p.props.company), ("HyperlinkBase", &p.props.hyperlink_base)] {
        if !v.is_empty() {
            w.elt(tag, v);
        }
    }
    w.close("Properties");
    w.finish()
}
