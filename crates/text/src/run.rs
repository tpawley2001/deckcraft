use super::{Arc, FontFace, Point, Rect, Rgba};

/// A run's picture fill with its picture's bytes, so the renderer needs no presentation.
#[derive(Clone, Debug)]
pub struct TextPicture {
    /// The fill (duotone colours resolved to plain RGB).
    pub fill: deckcraft_model::style::PictureFill,
    pub data: Arc<Vec<u8>>,
}

/// A run of glyphs in one face, size and colour.
#[derive(Clone)]
pub struct GlyphRun {
    pub face: Arc<FontFace>,
    /// Font size in points (after autofit scaling).
    pub size: f64,
    pub color: Rgba,
    /// Glyph id and pen position of its origin (baseline), in shape-local points.
    pub glyphs: Vec<(u32, f64, f64)>,
    /// Per glyph: the paragraph character it draws (index, char); empty for bullets.
    pub cells: Vec<(usize, char)>,
    /// Draw a heavier stroke because the family has no bold face.
    pub fake_bold: bool,
    /// Slant because the family has no italic face.
    pub fake_italic: bool,
    pub outline: Option<(Rgba, f64)>,
    /// The outline's dash and gap lengths in multiples of its width; empty = solid.
    pub outline_dash: Vec<f64>,
    /// Paragraph and character range this run covers (for hyperlinks, selection colours).
    pub para: usize,
    pub chars: (usize, usize),
    pub link: bool,
    /// Opacity of the fill on top of `color`'s own alpha (0 for no fill).
    pub alpha: f64,
    pub gradient: Option<std::sync::Arc<deckcraft_model::style::Gradient>>,
    /// A picture or texture fill (`a:rPr/a:blipFill`): the glyphs show the picture, laid out
    /// over each line's text like [`Self::gradient`]; `color` is the fallback.
    pub picture: Option<std::sync::Arc<TextPicture>>,
    /// Shadow and glow behind the glyphs (`a:rPr/a:effectLst`).
    pub effects: Option<RunEffects>,
    /// East Asian vertical text (`eaVert`): each glyph stands upright, turned a quarter turn
    /// back about the centre of its em box ([`GlyphRun::upright_centre`]) inside text that is
    /// laid out turned a quarter turn.
    pub upright: bool,
    /// The text a bullet run draws (its character(s) or number, e.g. "•", "1.", "iv)"), so
    /// exporters can write it as real text; `None` on every other run.
    pub label: Option<String>,
    /// PowerPoint's measured advances the layout used for this run, when its face is a stand-in
    /// for a missing family that has them (Broadway drawn in a substitute); `None` otherwise.
    /// Exporters that embed the face give it these advances so the text's spacing is the font's own.
    pub measured: Option<deckcraft_fonts::MeasuredWidths>,
    /// The run's resolved font is "Symbol": exporters write its text through
    /// [`crate::symbol_run_text_char`] (Greek letters typed as Latin keys become U+F000 + code).
    pub symbol_font: bool,
}

/// Share of the size the ideographic em box's centre sits above the baseline (CJK fonts put the
/// em box from 0.88 em above to 0.12 em below it).
pub const UPRIGHT_CENTRE: f64 = 0.38;

impl GlyphRun {
    /// The point an upright glyph at pen position (`x`, `y`) turns about: the centre of its em box,
    /// `advance` wide (`None` when the run is not upright).
    pub fn upright_centre(&self, gid: u32, x: f64, y: f64) -> Option<(f64, f64)> {
        if !self.upright {
            return None;
        }
        let adv = self.face.advance(gid) * self.face.x_scale() * self.size / self.face.upem.max(1.0);
        Some((x + adv / 2.0, y - self.size * UPRIGHT_CENTRE))
    }
}

/// A text run's shadow, glow and reflection, colours resolved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunEffects {
    pub shadow: Option<TextShadow>,
    /// Glow colour (with its alpha) and radius in points.
    pub glow: Option<(Rgba, f64)>,
    pub reflection: Option<TextReflection>,
}

/// A reflection (`a:reflection`): the glyphs mirrored under the baseline, `dist` points below
/// it, blurred by `blur` points and fading from `start_alpha` at the mirror axis to `end_alpha`
/// `end_pos` (a share of the font size) below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextReflection {
    pub blur: f64,
    pub start_alpha: f64,
    pub end_alpha: f64,
    pub end_pos: f64,
    pub dist: f64,
}

/// An outer shadow: colour (with its alpha), blur radius and offset in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextShadow {
    pub color: Rgba,
    pub blur: f64,
    pub dx: f64,
    pub dy: f64,
}

impl std::fmt::Debug for GlyphRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GlyphRun").field("family", &self.face.family).field("size", &self.size).field("glyphs", &self.glyphs.len()).finish()
    }
}

/// An underline, strikethrough or highlight box.
#[derive(Clone, Debug)]
pub struct Deco {
    pub rect: Rect,
    pub color: Rgba,
    /// Highlights draw behind text.
    pub behind: bool,
    /// Paragraph the decoration belongs to (by-paragraph animation).
    pub para: usize,
    /// How the line fills `rect`.
    pub line: DecoLine,
    /// The shadow cast under it: a bullet drawn as a shape takes its paragraph's first run's.
    pub shadow: Option<TextShadow>,
}

/// How an underline fills its box.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DecoLine {
    /// The whole box.
    #[default]
    Solid,
    /// Dashes or dots across the box's height, from its left end.
    Dashed(Dash),
    /// A zigzag between the box's top and bottom: `stroke` wide, one wave every `period`.
    Wave { stroke: f64, period: f64 },
    /// A filled triangle across the box's height, its flat edge on one side and its apex at the
    /// other's middle (`right`: pointing right). Bullets drawn as shapes, not glyphs.
    Triangle { right: bool },
    /// The box's outline, `width` thick, around an empty hole; at least half the box's smaller
    /// side thick, the whole box filled. Bullets drawn as shapes.
    Frame { width: f64 },
    /// A filled circle inscribed in the box. Bullets drawn as shapes.
    Disc,
    /// Four filled diamonds, one in each half of the box along its middle lines, meeting at its
    /// centre. Bullets drawn as shapes.
    Diamonds,
    /// One filled diamond inscribed in the box: corners at the middle of each side. Bullets drawn
    /// as shapes.
    Diamond,
    /// A filled arrow pointing right: a rectangle `body` wide from the box's left edge, then a
    /// point to the middle of its right edge. Bullets drawn as shapes.
    Pentagon { body: f64 },
    /// A right-pointing dart: corners at the box's top and bottom left, tip at the middle of its
    /// right edge, notch `notch` in from its left edge on the middle line. The lower half is filled,
    /// the upper half only outlined along its two outer edges, `stroke` thick. Bullets drawn as
    /// shapes.
    ArrowHead3d { notch: f64, stroke: f64 },
}

/// Dash patterns of the dotted and dashed underlines, in units of the line's thickness. Measured
/// on PowerPoint's export: dots and their gaps as long as the line is thick, dashes three
/// thicknesses long with gaps of two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dash {
    Dot,
    Dash,
    Long,
    DotDash,
    DotDotDash,
}

impl Dash {
    /// On, off, on, off… lengths in thicknesses.
    fn pattern(self) -> &'static [f64] {
        match self {
            Dash::Dot => &[1.0, 1.0],
            Dash::Dash => &[3.0, 2.0],
            Dash::Long => &[6.0, 2.0],
            Dash::DotDash => &[3.0, 2.0, 1.0, 2.0],
            Dash::DotDotDash => &[3.0, 2.0, 1.0, 2.0, 1.0, 2.0],
        }
    }
}

/// Half the width (and height) of each of the four diamonds of a diamonds decoration, as a
/// fraction of the ornament box's width (height). Measured from PowerPoint's PDF export of a 28 pt
/// Wingdings `v` bullet at 600 dpi: box 168 x 167 px, each side diamond 68 px wide (68/168/2).
const DIAMOND_HALF: f64 = 0.2024;

/// How far each diamond's centre sits from the box centre, as a fraction of the box's width
/// (left/right diamonds) or height (top/bottom); with [`DIAMOND_HALF`] the outer corners reach the
/// box edges (0.2976 + 0.2024 = 0.5) and opposite inner corners leave a 0.1905 gap (32 of 168 px
/// across, 33 of 167 px down in the same measurement).
const DIAMOND_OFFSET: f64 = 0.2976;

impl Deco {
    /// The filled boxes of a solid or dashed line (dashes start at the box's left end). A wavy
    /// line gives a thin box along its middle, for drawing that can't stroke a path; a frame its four
    /// sides (the whole box when the frame leaves no hole); a triangle, disc, diamond, diamonds,
    /// pentagon or arrowhead none ([`Deco::triangle`], [`Deco::disc`], [`Deco::diamond`],
    /// [`Deco::diamonds`], [`Deco::pentagon`], [`Deco::arrowhead`]).
    pub fn pieces(&self) -> Vec<Rect> {
        let r = self.rect;
        match self.line {
            DecoLine::Solid => vec![r],
            DecoLine::Triangle { .. }
            | DecoLine::Disc
            | DecoLine::Diamonds
            | DecoLine::Diamond
            | DecoLine::Pentagon { .. }
            | DecoLine::ArrowHead3d { .. } => {
                vec![]
            }
            DecoLine::Frame { width } => {
                let half = r.width().min(r.height()) / 2.0;
                if width >= half {
                    // No hole left: one box, so no seam is drawn across the middle.
                    return vec![r];
                }
                let t = width.max(0.0);
                vec![
                    Rect::new(r.x0, r.y0, r.x1, r.y0 + t),
                    Rect::new(r.x0, r.y1 - t, r.x1, r.y1),
                    Rect::new(r.x0, r.y0 + t, r.x0 + t, r.y1 - t),
                    Rect::new(r.x1 - t, r.y0 + t, r.x1, r.y1 - t),
                ]
            }
            DecoLine::Wave { stroke, .. } => {
                let c = (r.y0 + r.y1) / 2.0;
                vec![Rect::new(r.x0, c - stroke / 2.0, r.x1, c + stroke / 2.0)]
            }
            DecoLine::Dashed(d) => {
                let unit = r.height().max(0.1);
                let pat = d.pattern();
                let mut out = Vec::new();
                let mut x = r.x0;
                let mut k = 0usize;
                while x < r.x1 && out.len() < 10_000 {
                    let len = pat.get(k % pat.len()).copied().unwrap_or(1.0) * unit;
                    if k.is_multiple_of(2) {
                        out.push(Rect::new(x, r.y0, (x + len).min(r.x1), r.y1));
                    }
                    x += len;
                    k += 1;
                }
                out
            }
        }
    }

    /// The corners of a triangle decoration; None for lines.
    pub fn triangle(&self) -> Option<[Point; 3]> {
        let DecoLine::Triangle { right } = self.line else { return None };
        let r = self.rect;
        let mid = (r.y0 + r.y1) / 2.0;
        let (back, apex) = if right { (r.x0, r.x1) } else { (r.x1, r.x0) };
        Some([Point::new(back, r.y0), Point::new(apex, mid), Point::new(back, r.y1)])
    }

    /// The corners of a pentagon arrow decoration, clockwise from its top left; None for lines.
    pub fn pentagon(&self) -> Option<[Point; 5]> {
        let DecoLine::Pentagon { body } = self.line else { return None };
        let r = self.rect;
        let mid = (r.y0 + r.y1) / 2.0;
        let b = r.x0 + body.clamp(0.0, r.width().max(0.0));
        Some([Point::new(r.x0, r.y0), Point::new(b, r.y0), Point::new(r.x1, mid), Point::new(b, r.y1), Point::new(r.x0, r.y1)])
    }

    /// The filled polygons of a 3-D arrowhead decoration, all wound the same way: the lower half
    /// (bottom left, tip, notch), then the strips along the upper half's two outer edges, `stroke`
    /// thick inside it (the whole upper half when the stroke leaves no hole). None for lines.
    pub fn arrowhead(&self) -> Option<Vec<Vec<Point>>> {
        let DecoLine::ArrowHead3d { notch, stroke } = self.line else { return None };
        let r = self.rect;
        let mid = (r.y0 + r.y1) / 2.0;
        let top = Point::new(r.x0, r.y0);
        let tip = Point::new(r.x1, mid);
        let notch = Point::new(r.x0 + notch.clamp(0.0, r.width().max(0.0)), mid);
        let lower = vec![Point::new(r.x0, r.y1), tip, notch];
        let upper = vec![top, tip, notch];
        let strips = arrowhead_strips(top, tip, notch, stroke).map_or_else(|| vec![upper], |[a, b]| vec![a.to_vec(), b.to_vec()]);
        let mut out = vec![lower];
        out.extend(strips);
        for p in &mut out {
            if signed_area(p) < 0.0 {
                p.reverse();
            }
        }
        Some(out)
    }

    /// The centre and radius of a disc decoration; None for lines.
    pub fn disc(&self) -> Option<(Point, f64)> {
        if self.line != DecoLine::Disc {
            return None;
        }
        let r = self.rect;
        Some((r.center(), (r.width().min(r.height()) / 2.0).max(0.0)))
    }

    /// The corners of a single diamond decoration, left, top, right, bottom (the middles of the
    /// box's sides); None for lines.
    pub fn diamond(&self) -> Option<[Point; 4]> {
        if self.line != DecoLine::Diamond {
            return None;
        }
        let r = self.rect;
        let (cx, cy) = (r.center().x, r.center().y);
        Some([Point::new(r.x0, cy), Point::new(cx, r.y0), Point::new(r.x1, cy), Point::new(cx, r.y1)])
    }

    /// The four diamonds of a diamonds decoration, each its corners left, top, right, bottom; None
    /// for lines.
    pub fn diamonds(&self) -> Option<[[Point; 4]; 4]> {
        if self.line != DecoLine::Diamonds {
            return None;
        }
        let r = self.rect;
        let (cx, cy) = (r.center().x, r.center().y);
        let (hw, hh) = (r.width() * DIAMOND_HALF, r.height() * DIAMOND_HALF);
        let (ow, oh) = (r.width() * DIAMOND_OFFSET, r.height() * DIAMOND_OFFSET);
        let diamond = |x: f64, y: f64| [Point::new(x - hw, y), Point::new(x, y - hh), Point::new(x + hw, y), Point::new(x, y + hh)];
        Some([diamond(cx - ow, cy), diamond(cx, cy - oh), diamond(cx + ow, cy), diamond(cx, cy + oh)])
    }

    /// The zigzag of a wavy underline, left to right from the box's top, and its stroke width;
    /// None for other lines.
    pub fn wave(&self) -> Option<(Vec<Point>, f64)> {
        let DecoLine::Wave { stroke, period } = self.line else { return None };
        let r = self.rect;
        let half = (period / 2.0).max(0.1);
        let n = ((r.width().max(0.0) / half).ceil() as usize).min(20_000);
        let pts = (0..=n)
            .map(|i| {
                let x = (r.x0 + i as f64 * half).min(r.x1);
                Point::new(x, if i % 2 == 0 { r.y0 } else { r.y1 })
            })
            .collect();
        Some((pts, stroke))
    }
}

/// Twice the signed area of polygon `p` (positive when wound one way, negative the other).
fn signed_area(p: &[Point]) -> f64 {
    p.iter().zip(p.iter().cycle().skip(1)).map(|(a, b)| a.x * b.y - b.x * a.y).sum()
}

/// Where the lines through `p` along `d` and through `q` along `e` cross; None when (nearly)
/// parallel.
fn cross_lines(p: Point, d: Point, q: Point, e: Point) -> Option<Point> {
    let den = d.x * e.y - d.y * e.x;
    if !den.is_finite() || den.abs() < 1e-9 {
        return None;
    }
    let s = ((q.x - p.x) * e.y - (q.y - p.y) * e.x) / den;
    let out = Point::new(p.x + s * d.x, p.y + s * d.y);
    (out.x.is_finite() && out.y.is_finite()).then_some(out)
}

/// The two strips, `stroke` thick inside triangle `top`-`tip`-`notch`, along its edges from `top`
/// to `tip` and from `top` to `notch`, ending on the `tip`-`notch` line; None when the stroke
/// leaves no hole (or the triangle is degenerate).
fn arrowhead_strips(top: Point, tip: Point, notch: Point, stroke: f64) -> Option<[[Point; 4]; 2]> {
    let t = stroke.max(0.0);
    // Offset an edge from `a` to `b` by `t` towards `other` (the triangle's third corner).
    let inward = |a: Point, b: Point, other: Point| -> Option<Point> {
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let len = dx.hypot(dy);
        if !len.is_finite() || len < 1e-9 {
            return None;
        }
        let (mut nx, mut ny) = (-dy / len, dx / len);
        if nx * (other.x - a.x) + ny * (other.y - a.y) < 0.0 {
            (nx, ny) = (-nx, -ny);
        }
        Some(Point::new(a.x + nx * t, a.y + ny * t))
    };
    let d1 = Point::new(tip.x - top.x, tip.y - top.y);
    let d2 = Point::new(notch.x - top.x, notch.y - top.y);
    let base = Point::new(tip.x - notch.x, tip.y - notch.y);
    let o1 = inward(top, tip, notch)?;
    let o2 = inward(top, notch, tip)?;
    let inner = cross_lines(o1, d1, o2, d2)?;
    let inner_tip = cross_lines(o1, d1, notch, base)?;
    let inner_notch = cross_lines(o2, d2, notch, base)?;
    // The hole must lie between the notch and the tip, below the top corner.
    let (lo, hi) = (notch.x.min(tip.x), notch.x.max(tip.x));
    if !(inner_notch.x < inner_tip.x && inner_notch.x >= lo && inner_tip.x <= hi) {
        return None;
    }
    if (inner.y - top.y).abs() >= (notch.y - top.y).abs() {
        return None;
    }
    Some([[top, tip, inner_tip, inner], [top, inner, inner_notch, notch]])
}

/// An underline style (`a:rPr/@u`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Underline {
    Single,
    Double,
    Heavy,
    /// Dotted or dashed, heavy or not.
    Dashed(Dash, bool),
    /// Wavy, heavy or not.
    Wavy(bool),
}

impl Underline {
    pub(crate) fn from_xml(u: &str) -> Option<Self> {
        Some(match u {
            "none" => return None,
            // PowerPoint underlines the spaces of a "words" underline too.
            "words" => Underline::Single,
            // At text sizes PowerPoint's double wave reads as two straight lines.
            "dbl" | "wavyDbl" => Underline::Double,
            "heavy" => Underline::Heavy,
            "dotted" => Underline::Dashed(Dash::Dot, false),
            "dottedHeavy" => Underline::Dashed(Dash::Dot, true),
            "dash" => Underline::Dashed(Dash::Dash, false),
            "dashHeavy" => Underline::Dashed(Dash::Dash, true),
            "dashLong" => Underline::Dashed(Dash::Long, false),
            "dashLongHeavy" => Underline::Dashed(Dash::Long, true),
            "dotDash" => Underline::Dashed(Dash::DotDash, false),
            "dotDashHeavy" => Underline::Dashed(Dash::DotDash, true),
            "dotDotDash" => Underline::Dashed(Dash::DotDotDash, false),
            "dotDotDashHeavy" => Underline::Dashed(Dash::DotDotDash, true),
            "wavy" => Underline::Wavy(false),
            "wavyHeavy" => Underline::Wavy(true),
            _ => Underline::Single,
        })
    }

    /// The boxes of this underline below the baseline (top, bottom, fill), from the font's
    /// underline position `p` and thickness `t` at the run's size. Measured on PowerPoint's export
    /// (Arial 96 pt: p = 10.2, t = 7.0): single at p..p+t; heavy from p-t to p+0.55t; double as two
    /// lines 0.55t thick spanning p-t..p+t; wavy a thin zigzag from p-0.6t to p+1.1t, a wave every
    /// 3.9t.
    pub(crate) fn boxes(self, p: f64, t: f64) -> Vec<(f64, f64, DecoLine)> {
        let heavy = (p - t, p + 0.55 * t);
        match self {
            Underline::Single => vec![(p, p + t, DecoLine::Solid)],
            Underline::Heavy => vec![(heavy.0, heavy.1, DecoLine::Solid)],
            Underline::Double => vec![(p - t, p - 0.45 * t, DecoLine::Solid), (p + 0.45 * t, p + t, DecoLine::Solid)],
            Underline::Dashed(d, false) => vec![(p, p + t, DecoLine::Dashed(d))],
            Underline::Dashed(d, true) => vec![(heavy.0, heavy.1, DecoLine::Dashed(d))],
            Underline::Wavy(h) => {
                let stroke = (t * 0.15).max(0.4) * if h { 2.0 } else { 1.0 };
                vec![(p - 0.6 * t, p + 1.1 * t, DecoLine::Wave { stroke, period: t * 3.9 })]
            }
        }
    }
}
