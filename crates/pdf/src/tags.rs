//! Tagged PDF (ISO 32000-1 §14.7 logical structure, §14.8 tagged PDF): what the pages draw,
//! sorted into a structure tree a screen reader follows.
//!
//! The tree is `Document` > one `Sect` per slide (in page order) > per shape of the slide, in
//! z-order: the title as `H1`; other text as a `Sect` of `P` paragraphs, bulleted and numbered
//! paragraphs as `L` > `LI` > (`Lbl`, `LBody`); hyperlinked text as `Link` with its link annotation;
//! pictures, charts and diagrams as `Figure` with the shape's alt text; tables as `Table` > `TR` >
//! `TH`/`TD`. Backgrounds, master and layout graphics, slide numbers, footers and dates, and
//! decorative shapes are artifacts. Notes pages and handouts tag each slide as a `Figure` and the
//! notes as a `Sect` of paragraphs.
//!
//! krilla allows one open marked-content sequence at a time and only on the page's own content
//! stream, so [`Tagger`] switches sequences only where the caller says it may (outside groups
//! and transparency layers).

use std::collections::BTreeMap;

use craft_pdf::write::backend as krilla;
use krilla::surface::Surface;
use krilla::tagging::{Artifact, ArtifactType, ContentTag, Identifier, ListNumbering, Node, SpanTag, Tag, TagGroup, TagKind, TagTree};
use kurbo::Rect;

use deckcraft_model::{PhType, Shape, ShapeKind};

/// What a structure element is.
#[derive(Clone, Debug, PartialEq)]
enum Role {
    /// One slide (`Sect`).
    Slide,
    /// The notes of a notes page (`Sect`).
    Notes,
    /// A group shape: its shapes take its place.
    Group,
    /// Not part of the structure (all its content is an artifact of this type).
    Artifact(ArtifactType),
    Figure(Option<String>),
    Table,
    Cell {
        row: usize,
        col: usize,
        header: bool,
    },
    /// Text: a title (`H1`) or a text box (`Sect` of paragraphs).
    Text {
        title: bool,
    },
}

impl Role {
    fn texty(&self) -> bool {
        matches!(self, Role::Text { .. } | Role::Cell { .. } | Role::Notes)
    }
}

/// One paragraph of a text element.
#[derive(Default)]
struct Para {
    /// The paragraph has a bullet or number.
    listed: bool,
    /// The bullet or number.
    label: Vec<Identifier>,
    /// The text, each piece with the hyperlink spot it is (an index into [`Tagger::spots`]).
    body: Vec<(Identifier, Option<usize>)>,
}

struct Elem {
    role: Role,
    serial: u32,
    /// Content and child elements, in drawing order.
    kids: Vec<Kid>,
    /// Text elements: their paragraphs by index.
    paras: BTreeMap<usize, Para>,
}

enum Kid {
    Elem(Elem),
    Content(Identifier),
}

impl Elem {
    fn new(role: Role, serial: u32) -> Self {
        Elem { role, serial, kids: Vec::new(), paras: BTreeMap::new() }
    }
}

/// Where the next drawing goes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Want {
    Artifact(ArtifactType),
    /// Content of element `elem`: paragraph `para` (its label when `.1`), hyperlink spot `spot`.
    Content {
        elem: u32,
        para: Option<(usize, bool)>,
        spot: Option<usize>,
    },
}

/// Hyperlinked text on the current page: where it is (page points) and the link annotation that
/// covers it.
struct Spot {
    rect: Rect,
    /// A slide of the page (index into [`Tagger::page`]).
    slide: usize,
    placed: bool,
    annot: Option<Identifier>,
}

/// Builds the structure tree while pages are drawn. With tagging off it does nothing.
pub(crate) struct Tagger {
    on: bool,
    open: Option<Want>,
    want: Want,
    /// Open elements, outermost first.
    stack: Vec<Elem>,
    serial: u32,
    /// The current page's finished top-level elements.
    page: Vec<Elem>,
    /// Annotations of the current page no text took: (top-level element, identifier).
    loose_links: Vec<(usize, Identifier)>,
    spots: Vec<Spot>,
    tree: TagTree,
}

impl Tagger {
    pub fn new(on: bool) -> Self {
        Tagger {
            on,
            open: None,
            want: Want::Artifact(ArtifactType::Other),
            stack: Vec::new(),
            serial: 0,
            page: Vec::new(),
            loose_links: Vec::new(),
            spots: Vec::new(),
            tree: TagTree::new(),
        }
    }

    pub fn on(&self) -> bool {
        self.on
    }

    fn next_serial(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1);
        self.serial
    }

    /// What the innermost element's own drawing (not its text) is.
    fn default_want(&self) -> Want {
        match self.stack.last() {
            Some(Elem { role: Role::Figure(_), serial, .. }) => Want::Content { elem: *serial, para: None, spot: None },
            Some(Elem { role: Role::Artifact(kind), .. }) => Want::Artifact(*kind),
            _ => Want::Artifact(ArtifactType::Other),
        }
    }

    /// Open a top-level element of the page (a slide, a slide picture, notes).
    fn begin(&mut self, role: Role) -> u32 {
        self.end_all();
        let serial = self.next_serial();
        self.stack.push(Elem::new(role, serial));
        self.want = self.default_want();
        serial
    }

    /// Close every open element; the outermost one becomes part of the page.
    fn end_all(&mut self) {
        while self.stack.len() > 1 {
            self.pop();
        }
        if let Some(e) = self.stack.pop() {
            self.page.push(e);
        }
        self.want = Want::Artifact(ArtifactType::Other);
    }

    /// Close the innermost element into its parent.
    fn pop(&mut self) {
        let Some(e) = self.stack.pop() else { return };
        match self.stack.last_mut() {
            Some(parent) => parent.kids.push(Kid::Elem(e)),
            None => self.page.push(e),
        }
        self.want = self.default_want();
    }

    /// The structure of slide `slide`'s page box starts.
    pub fn begin_slide(&mut self) {
        if self.on {
            self.begin(Role::Slide);
        }
    }

    /// A picture of a slide (notes pages, handouts) starts.
    pub fn begin_figure(&mut self, alt: String) {
        if self.on {
            self.begin(Role::Figure(Some(alt).filter(|a| !a.trim().is_empty())));
        }
    }

    /// The notes of a notes page start: [`Tagger::paragraph`] then tags each paragraph.
    pub fn begin_notes(&mut self) {
        if self.on {
            self.begin(Role::Notes);
        }
    }

    /// The current top-level element ends.
    pub fn end(&mut self) {
        if self.on {
            self.end_all();
        }
    }

    /// What follows is an artifact of `kind` (outside the structure).
    pub fn artifact(&mut self, kind: ArtifactType) {
        self.want = Want::Artifact(kind);
    }

    /// What follows is paragraph `para` of the innermost text element.
    pub fn paragraph(&mut self, para: usize) {
        if let Some(e) = self.stack.last().filter(|e| e.role.texty()) {
            self.want = Want::Content { elem: e.serial, para: Some((para, false)), spot: None };
        }
    }

    /// A shape of the slide starts (nested for groups).
    pub fn shape(&mut self, s: &Shape) {
        if !self.on {
            return;
        }
        let role = match self.stack.last().map(|e| &e.role) {
            // Inside an artifact, everything is.
            Some(Role::Artifact(kind)) => Role::Artifact(*kind),
            _ => role_of(s),
        };
        let serial = self.next_serial();
        self.stack.push(Elem::new(role, serial));
        self.want = self.default_want();
    }

    /// A text element for laid-out text of the slide's own top-level shape `s` (raster pages:
    /// the invisible text layer); `None` for text that isn't the slide's.
    pub fn text(&mut self, s: Option<&Shape>) {
        if !self.on {
            return;
        }
        let role = match s.map(role_of) {
            Some(r @ (Role::Text { .. } | Role::Artifact(_))) => r,
            Some(_) => Role::Text { title: false },
            None => Role::Artifact(ArtifactType::Other),
        };
        let serial = self.next_serial();
        self.stack.push(Elem::new(role, serial));
        self.want = self.default_want();
    }

    /// The innermost shape (or text element) ends.
    pub fn end_shape(&mut self) {
        if !self.on || self.stack.len() <= 1 {
            return;
        }
        if matches!(self.stack.last().map(|e| &e.role), Some(Role::Cell { .. })) {
            self.pop();
        }
        if self.stack.len() > 1 {
            self.pop();
        }
    }

    /// A cell of the innermost table starts.
    pub fn cell(&mut self, row: usize, col: usize, header: bool) {
        if !self.on {
            return;
        }
        if matches!(self.stack.last().map(|e| &e.role), Some(Role::Cell { .. })) {
            self.pop();
        }
        if !matches!(self.stack.last().map(|e| &e.role), Some(Role::Table)) {
            return;
        }
        let serial = self.next_serial();
        self.stack.push(Elem::new(Role::Cell { row, col, header }, serial));
        self.want = self.default_want();
    }

    /// A glyph run of paragraph `para` follows: its bullet or number when `label`; `link` with the
    /// run's box on the page when the run is hyperlinked.
    pub fn run(&mut self, para: usize, label: bool, link: Option<Rect>) {
        if !self.on {
            return;
        }
        let Some(e) = self.stack.last_mut().filter(|e| e.role.texty()) else { return };
        let elem = e.serial;
        if label {
            e.paras.entry(para).or_default().listed = true;
        }
        let spot = match link.filter(|_| !label) {
            Some(rect) => {
                let slide = self.page.len();
                self.spots.push(Spot { rect, slide, placed: false, annot: None });
                Some(self.spots.len() - 1)
            }
            None => None,
        };
        self.want = Want::Content { elem, para: Some((para, label)), spot };
    }

    /// Mark the paragraph `para` of the innermost text element as a list item.
    pub fn listed(&mut self, para: usize) {
        if let Some(e) = self.stack.last_mut().filter(|e| e.role.texty()) {
            e.paras.entry(para).or_default().listed = true;
        }
    }

    /// Make the open marked-content sequence the one the next drawing belongs to. Call only
    /// where a sequence may start or end (on the page's own content, outside layers).
    pub fn ensure(&mut self, s: &mut Surface) {
        if !self.on || self.open == Some(self.want) {
            return;
        }
        self.close(s);
        match self.want {
            Want::Artifact(kind) => {
                s.start_tagged(ContentTag::Artifact(Artifact::with_kind(kind)));
            }
            Want::Content { elem, para, spot } => {
                let tag = if para.is_some() { ContentTag::Span(SpanTag::empty()) } else { ContentTag::Other };
                let id = s.start_tagged(tag);
                self.place(id, elem, para, spot);
            }
        }
        self.open = Some(self.want);
    }

    /// End the open marked-content sequence, if any.
    pub fn close(&mut self, s: &mut Surface) {
        if self.open.take().is_some() {
            s.end_tagged();
        }
    }

    /// Give content `id` its parent.
    fn place(&mut self, id: Identifier, elem: u32, para: Option<(usize, bool)>, spot: Option<usize>) {
        let page = self.page.len();
        let Some(e) = self.stack.iter_mut().rev().find(|e| e.serial == elem) else {
            // Never left without a parent: krilla requires each content to have exactly one.
            match self.stack.first_mut() {
                Some(root) => root.kids.push(Kid::Content(id)),
                None => self.tree.push(id),
            }
            return;
        };
        match para {
            Some((p, true)) => e.paras.entry(p).or_default().label.push(id),
            Some((p, false)) => {
                let spot = spot.filter(|i| match self.spots.get_mut(*i) {
                    Some(sp) if !sp.placed && sp.slide == page => {
                        sp.placed = true;
                        true
                    }
                    _ => false,
                });
                e.paras.entry(p).or_default().body.push((id, spot));
            }
            None => e.kids.push(Kid::Content(id)),
        }
    }

    /// A link annotation of the page's top-level element `slide` (an index into the page's
    /// elements, in the order they began) covering `rect` (page points), and whether it is a
    /// text hyperlink: it goes with the hyperlinked text under it, or stands alone in the slide.
    pub fn link(&mut self, slide: usize, id: Identifier, rect: Rect, text: bool) {
        if !self.on {
            return;
        }
        let near = rect.inflate(2.0, 2.0);
        let hit = text
            .then(|| self.spots.iter_mut().find(|sp| sp.slide == slide && sp.placed && sp.annot.is_none() && near.contains(sp.rect.center())))
            .flatten();
        match hit {
            Some(sp) => sp.annot = Some(id),
            None => self.loose_links.push((slide, id)),
        }
    }

    /// The number of top-level elements the page has so far (the next one's index).
    pub fn page_len(&self) -> usize {
        self.page.len() + usize::from(!self.stack.is_empty())
    }

    /// The page is drawn and its annotations added: its elements join the tree.
    pub fn end_page(&mut self) {
        if !self.on {
            return;
        }
        self.end_all();
        let page = std::mem::take(&mut self.page);
        let mut loose = std::mem::take(&mut self.loose_links);
        for (i, e) in page.into_iter().enumerate() {
            let mut nodes = self.convert(e);
            let links: Vec<Node> =
                loose.iter().filter(|(s, _)| *s == i).map(|(_, id)| TagGroup::with_children(Tag::Link, vec![(*id).into()]).into()).collect();
            loose.retain(|(s, _)| *s != i);
            if !links.is_empty() {
                let single = nodes.len() == 1;
                match nodes.first_mut() {
                    Some(Node::Group(g)) if single => g.children.extend(links),
                    _ => nodes.extend(links),
                }
            }
            for n in nodes {
                self.tree.push(n);
            }
        }
        // Annotations nothing took (no element on the page) and spots whose text never came.
        for (_, id) in loose {
            self.tree.push(TagGroup::with_children(Tag::Link, vec![id.into()]));
        }
        for sp in std::mem::take(&mut self.spots) {
            if let Some(id) = sp.annot {
                self.tree.push(TagGroup::with_children(Tag::Link, vec![id.into()]));
            }
        }
    }

    /// The finished tree (`None` with tagging off).
    pub fn finish(mut self) -> Option<TagTree> {
        if !self.on {
            return None;
        }
        self.end_page();
        Some(self.tree)
    }

    /// The tree nodes of an element: itself, or for a group its shapes'.
    fn convert(&mut self, e: Elem) -> Vec<Node> {
        let Elem { role, kids, paras, .. } = e;
        let mut children = Vec::new();
        let mut cells: BTreeMap<usize, Vec<(usize, Node)>> = BTreeMap::new();
        for k in kids {
            match k {
                Kid::Content(id) => children.push(id.into()),
                Kid::Elem(c) => match c.role {
                    Role::Cell { row, col, .. } if role == Role::Table => {
                        for n in self.convert(c) {
                            cells.entry(row).or_default().push((col, n));
                        }
                    }
                    _ => children.extend(self.convert(c)),
                },
            }
        }
        let title = matches!(role, Role::Text { title: true });
        children.extend(self.paragraphs(paras, title));
        for (_, mut row) in cells {
            row.sort_by_key(|(c, _)| *c);
            children.push(TagGroup::with_children(Tag::TR, row.into_iter().map(|(_, n)| n).collect()).into());
        }
        let kind: TagKind = match role {
            Role::Group => return children,
            // Content never goes into an artifact; anything there (none) is kept in the tree.
            Role::Artifact(_) => return children,
            Role::Slide | Role::Notes | Role::Text { title: false } => Tag::Section.into(),
            Role::Text { title: true } => Tag::Hn(std::num::NonZeroU16::MIN, None).into(),
            Role::Figure(alt) => Tag::Figure(alt).into(),
            Role::Table => Tag::Table.into(),
            Role::Cell { header: true, .. } => Tag::TH(krilla::tagging::TableHeaderScope::Column).into(),
            Role::Cell { header: false, .. } => Tag::TD.into(),
        };
        if children.is_empty() {
            return Vec::new();
        }
        vec![TagGroup::with_children(kind, children).into()]
    }

    /// Paragraphs as `P`, runs of list paragraphs as one `L`; a title's text goes straight into it.
    fn paragraphs(&mut self, paras: BTreeMap<usize, Para>, title: bool) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut list: Vec<Node> = Vec::new();
        let flush = |list: &mut Vec<Node>, out: &mut Vec<Node>| {
            if !list.is_empty() {
                out.push(TagGroup::with_children(Tag::L(ListNumbering::None), std::mem::take(list)).into());
            }
        };
        for (_, p) in paras {
            let body = self.inline(p.body);
            if title {
                out.extend(p.label.into_iter().map(Node::from));
                out.extend(body);
                continue;
            }
            if p.label.is_empty() && body.is_empty() {
                continue;
            }
            if p.listed || !p.label.is_empty() {
                let mut li = Vec::new();
                if !p.label.is_empty() {
                    li.push(TagGroup::with_children(Tag::Lbl, p.label.into_iter().map(Node::from).collect()).into());
                }
                if !body.is_empty() {
                    li.push(TagGroup::with_children(Tag::LBody, body).into());
                }
                list.push(TagGroup::with_children(Tag::LI, li).into());
            } else {
                flush(&mut list, &mut out);
                out.push(TagGroup::with_children(Tag::P, body).into());
            }
        }
        flush(&mut list, &mut out);
        out
    }

    /// Text pieces, a hyperlinked one as `Link` with its annotation.
    fn inline(&mut self, body: Vec<(Identifier, Option<usize>)>) -> Vec<Node> {
        body.into_iter()
            .map(|(id, spot)| match spot.and_then(|i| self.spots.get_mut(i)).and_then(|sp| sp.annot.take()) {
                Some(annot) => TagGroup::with_children(Tag::Link, vec![id.into(), annot.into()]).into(),
                None => id.into(),
            })
            .collect()
    }
}

/// The element a slide shape becomes.
fn role_of(s: &Shape) -> Role {
    if s.decorative {
        return Role::Artifact(ArtifactType::Other);
    }
    let alt = Some(s.descr.clone()).filter(|d| !d.trim().is_empty());
    match s.ph_type() {
        Some(PhType::SlideNum | PhType::Footer | PhType::Date | PhType::Header) => return Role::Artifact(ArtifactType::PaginationOther),
        Some(k) if k.is_title() => return Role::Text { title: true },
        _ => {}
    }
    match &s.kind {
        ShapeKind::Group { .. } => Role::Group,
        ShapeKind::Table(_) => Role::Table,
        ShapeKind::Shape | ShapeKind::Connector { .. } => {
            if s.text.as_ref().is_some_and(|t| !t.is_empty()) {
                Role::Text { title: false }
            } else if alt.is_some() {
                Role::Figure(alt)
            } else {
                Role::Artifact(ArtifactType::Other)
            }
        }
        _ => Role::Figure(alt),
    }
}
