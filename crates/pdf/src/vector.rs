//! Vector drawing: the renderer's [`Canvas`] on a krilla surface.
//!
//! Paths become PDF paths, solid colours and linear/radial gradients PDF paints (with their
//! transparency), glyph runs real text in the embedded font subsets, pictures image XObjects (an
//! unchanged JPEG embedded as it is, a photographic picture as a JPEG with its alpha as a lossless
//! soft mask, other pictures losslessly), pattern fills tiling patterns.
//! Whatever the renderer can only draw as pixels (blur-based effects, path gradients) arrives
//! through [`Canvas::draw_pixels`], rasterized for that element alone.

use std::collections::HashMap;

use craft_pdf::write::{self, WriteError, backend as krilla};
use deckcraft_render::canvas::{Canvas, CanvasImage, Fallback, FillRule as Rule, Mark, Paint};
use deckcraft_text::GlyphRun;
use krilla::color::rgb;
use krilla::geom::{Point, Size, Transform};
use krilla::image::{BitsPerComponent, CustomImage, Image, ImageColorspace};
use krilla::mask::{Mask, MaskType};
use krilla::num::NormalizedF32;
use krilla::paint::{Fill, FillRule, LineCap, LineJoin, LinearGradient, Pattern, RadialGradient, SpreadMethod, Stop, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use kurbo::{Affine, BezPath, Rect, Shape as _};

use crate::tags::Tagger;
use crate::{tf, to_path};

/// Detect three-component Adobe transform-0 JPEGs before SOS so they use the RGB pixel
/// fallback: the JPEG embedding path would incorrectly label their data as CMYK.
/// Incomplete or malformed headers do not identify a transform-0 RGB image.
fn jpeg_is_adobe_rgb(bytes: &[u8]) -> bool {
    fn scan(bytes: &[u8]) -> Option<bool> {
        let mut rest = bytes.strip_prefix(&[0xff, 0xd8])?;
        let mut components = None;
        let mut transform = None;
        loop {
            rest = rest.strip_prefix(&[0xff])?;
            while let Some(tail) = rest.strip_prefix(&[0xff]) {
                rest = tail;
            }
            let (&marker, tail) = rest.split_first()?;
            rest = tail;
            match marker {
                0xda => return Some(components == Some(3) && transform == Some(0)),
                0xd9 | 0x00 => return None,
                0x01 | 0xd0..=0xd7 => continue,
                _ => {}
            }
            let length = u16::from_be_bytes([*rest.first()?, *rest.get(1)?]);
            let payload_len = usize::from(length).checked_sub(2)?;
            rest = rest.get(2..)?;
            let payload = rest.get(..payload_len)?;
            rest = rest.get(payload_len..)?;
            match marker {
                0xc0..=0xc2 => {
                    let count = *payload.get(5)?;
                    // Each frame component needs its identifier, sampling factors and table.
                    payload.get(..6 + usize::from(count) * 3)?;
                    components = Some(count);
                }
                0xee if payload.starts_with(b"Adobe") => transform = Some(*payload.get(11)?),
                _ => {}
            }
        }
    }
    scan(bytes).unwrap_or(false)
}

#[cfg(test)]
mod photo_tests {
    use super::is_photographic;

    fn colours(n: u32) -> Vec<u8> {
        (0..n).flat_map(|i| [(i % 256) as u8, (i / 256) as u8, 7, 255]).collect()
    }

    #[test]
    fn more_than_256_colours_is_photographic() {
        assert!(!is_photographic(&colours(256)));
        assert!(is_photographic(&colours(257)));
    }
}

#[cfg(test)]
mod jpeg_header_tests {
    use super::jpeg_is_adobe_rgb;

    fn header(components: u8, transform: Option<u8>, frame: u8) -> Vec<u8> {
        let mut bytes = vec![0xff, 0xd8];
        if let Some(transform) = transform {
            bytes.extend_from_slice(&[0xff, 0xee, 0, 14]);
            bytes.extend_from_slice(b"Adobe");
            bytes.extend_from_slice(&[0, 100, 0, 0, 0, 0, transform]);
        }
        bytes.extend_from_slice(&[0xff, frame, 0, 8 + components * 3, 8, 0, 1, 0, 1, components]);
        for id in 0..components {
            bytes.extend_from_slice(&[id, 0x11, 0]);
        }
        bytes.extend_from_slice(&[0xff, 0xda]);
        bytes
    }

    #[test]
    fn identifies_only_three_component_transform_zero() {
        for frame in 0xc0..=0xc2 {
            assert!(!jpeg_is_adobe_rgb(&header(3, None, frame)));
            assert!(jpeg_is_adobe_rgb(&header(3, Some(0), frame)));
            assert!(!jpeg_is_adobe_rgb(&header(3, Some(1), frame)));
            assert!(!jpeg_is_adobe_rgb(&header(4, Some(0), frame)));
            assert!(!jpeg_is_adobe_rgb(&header(4, Some(2), frame)));
        }
    }

    #[test]
    fn truncated_headers_are_not_rgb() {
        let bytes = header(3, Some(0), 0xc0);
        for end in 0..bytes.len() {
            assert!(!jpeg_is_adobe_rgb(&bytes[..end]));
        }
        assert!(!jpeg_is_adobe_rgb(&[0xff, 0xd8, 0xff, 0xee, 0, 1]));
    }
}

/// Fonts and pictures already handed to krilla, shared by every page.
#[derive(Default)]
pub(crate) struct Cache {
    /// Keyed by face and, for a stand-in, the measured widths it carries.
    fonts: HashMap<(u32, Option<usize>), (Font, Option<std::sync::Arc<crate::measured::Metrics>>)>,
    images: HashMap<usize, Option<Picture>>,
    /// Cropped pictures cut to their pixels, keyed by picture and cut.
    cut_images: HashMap<(usize, [u32; 4]), Option<Picture>>,
    /// The pixmaps `images` is keyed by, kept alive so a freed one's address is never reused as a key.
    held: Vec<Box<dyn std::any::Any>>,
}

impl Cache {
    /// The embedded font for `face`. A face that can't be embedded is an error: the export
    /// reports it rather than dropping or substituting text. A variable font's instance (Bold,
    /// Black…) is embedded as that instance, under its own PostScript name. A stand-in for a
    /// family with `measured` widths is embedded with those widths as its advances (once per
    /// face and family), so its text needs no word-sized positioning gaps.
    pub fn font(&mut self, face: &deckcraft_fonts::FontFace, measured: Option<&deckcraft_fonts::MeasuredWidths>) -> Result<Font, WriteError> {
        Ok(self.font_metrics(face, measured)?.0)
    }

    /// [`Cache::font`] and, for a stand-in embedded with measured widths, the glyphs it changed
    /// (place the run with [`crate::measured::pen`]).
    pub fn font_metrics(
        &mut self,
        face: &deckcraft_fonts::FontFace,
        measured: Option<&deckcraft_fonts::MeasuredWidths>,
    ) -> Result<(Font, Option<std::sync::Arc<crate::measured::Metrics>>), WriteError> {
        let key = (face.id(), measured.map(|m| m.table_id()));
        if let Some(found) = self.fonts.get(&key) {
            return Ok(found.clone());
        }
        let renamed = if face.coords.is_empty() { None } else { crate::instance::renamed(face.data(), face.index(), &face.style) };
        let (data, index) = match &renamed {
            Some(bytes) => (bytes.as_slice(), 0),
            None => (face.data(), face.index()),
        };
        let coords = (!face.coords.is_empty()).then_some(face.coords.as_slice());
        // A stand-in whose variant can't be built or embedded is embedded as it is.
        let variant = measured.and_then(|m| crate::measured::stand_in(face, data, index, m)).and_then(|(bytes, metrics)| {
            let font = write::font(&bytes, 0, coords).ok()?;
            Some((font, Some(std::sync::Arc::new(metrics))))
        });
        let found = match variant {
            Some(v) => v,
            None => (write::font(data, index, coords)?, None),
        };
        self.fonts.insert(key, found.clone());
        Ok(found)
    }

    fn image(&mut self, img: &CanvasImage) -> Option<Picture> {
        let key = img.key();
        if key == 0 {
            return None;
        }
        if let Some(pm) = &img.pixmap
            && !self.images.contains_key(&key)
        {
            self.held.push(Box::new(pm.clone()));
        }
        self.images
            .entry(key)
            .or_insert_with(|| {
                if let Some(data) = img.encoded {
                    let bytes = data.as_slice();
                    // krilla reads a JPEG's headers now (and copies its data as it is), but decodes
                    // a PNG only when the document is written: a broken one would fail the whole
                    // export, so a PNG is passed on only when it decodes completely and strictly
                    // (a cut-off data stream decodes leniently, so it is embedded as pixels below).
                    if bytes.starts_with(&[0xFF, 0xD8]) {
                        // krilla treats Adobe transform 0 as CMYK even with three components.
                        let jpeg = if jpeg_is_adobe_rgb(bytes) { None } else { Image::from_jpeg(data.clone().into(), true).ok() };
                        if let Some(image) = jpeg {
                            return Some(Picture { image, mask: None });
                        }
                    } else if deckcraft_render::png_is_whole(bytes) {
                        // A photographic PNG is embedded as a JPEG, as PowerPoint's PDF export does;
                        // a few-colour one (a logo, a diagram) as it is, losslessly.
                        let px = deckcraft_render::decode_image(bytes);
                        if let Some(photo) = px.as_ref().and_then(|px| Picture::photo(px.as_raw(), px.width(), px.height())) {
                            return Some(photo);
                        }
                        if let Ok(image) = Image::from_png(data.clone().into(), true) {
                            return Some(Picture { image, mask: None });
                        }
                    }
                    // A file krilla can't read is decoded and embedded as pixels.
                    let px = deckcraft_render::decode_image(bytes)?;
                    let (w, h) = px.dimensions();
                    return Some(Picture::pixels(px.into_raw(), w, h));
                }
                let (px, w, h) = img.rgba()?;
                Some(Picture::pixels(px, w, h))
            })
            .clone()
    }
}

impl Cache {
    /// `img`'s pixels `cut` alone, embedded as a whole picture would be (a photographic cut as a
    /// JPEG, other cuts losslessly; alpha kept). `None` for a JPEG (embedded whole, as it is) and
    /// for a picture that can't be cut.
    fn cut_image(&mut self, img: &CanvasImage, cut: [u32; 4]) -> Option<Picture> {
        let key = img.key();
        if key == 0 || img.encoded.is_some_and(|d| d.starts_with(&[0xFF, 0xD8])) {
            return None;
        }
        if let Some(found) = self.cut_images.get(&(key, cut)) {
            return found.clone();
        }
        let found = cut_rgba(img, cut).map(|(px, w, h)| Picture::pixels(px, w, h));
        if let Some(pm) = &img.pixmap {
            self.held.push(Box::new(pm.clone()));
        }
        self.cut_images.insert((key, cut), found.clone());
        found
    }
}

/// JPEG quality of a photographic picture (PowerPoint's default "Standard" PDF export looks close).
const PHOTO_JPEG_QUALITY: u8 = 85;

/// Whether straight RGBA pixels have more than 256 distinct colours (alpha aside): a photograph
/// rather than a logo, diagram or flat screenshot.
fn is_photographic(rgba: &[u8]) -> bool {
    let mut seen = std::collections::HashSet::with_capacity(257);
    let mut last = None;
    for p in rgba.as_chunks::<4>().0 {
        let c = [p[0], p[1], p[2]];
        if last == Some(c) {
            continue;
        }
        last = Some(c);
        seen.insert(c);
        if seen.len() > 256 {
            return true;
        }
    }
    false
}

/// A picture as embedded: the image and, for a JPEG made from translucent pixels, its alpha as a
/// lossless gray image drawn as a luminosity soft mask (krilla's JPEG images carry no alpha).
#[derive(Clone)]
struct Picture {
    image: Image,
    mask: Option<Image>,
}

impl Picture {
    /// Straight RGBA pixels: a JPEG when photographic, else lossless.
    fn pixels(px: Vec<u8>, w: u32, h: u32) -> Self {
        Self::photo(&px, w, h).unwrap_or_else(|| Picture { image: Image::from_rgba8(px, w, h), mask: None })
    }

    /// Straight RGBA pixels as a JPEG (quality [`PHOTO_JPEG_QUALITY`]) with its alpha as a mask
    /// when any pixel is translucent; `None` when not photographic or the encoding fails.
    fn photo(px: &[u8], w: u32, h: u32) -> Option<Self> {
        if px.len() != (w as usize).checked_mul(h as usize)?.checked_mul(4)? || !is_photographic(px) {
            return None;
        }
        // Opaque pixels, so the encoder's un-premultiply leaves the colours as they are.
        let opaque: Vec<u8> = px.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let jpeg = deckcraft_render::Image { width: w, height: h, pixels: opaque }.to_jpeg(PHOTO_JPEG_QUALITY);
        if jpeg.is_empty() {
            return None;
        }
        let image = Image::from_jpeg(jpeg.into(), true).ok()?;
        let mask = if px.as_chunks::<4>().0.iter().any(|p| p[3] < 255) {
            let alpha: Vec<u8> = px.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            Some(Image::from_custom(Gray { data: std::sync::Arc::new(alpha), size: (w, h) }, true).ok()?)
        } else {
            None
        };
        Some(Picture { image, mask })
    }

    fn size(&self) -> (u32, u32) {
        self.image.size()
    }

    /// Draws the picture at `size` on `s`, under its alpha mask when it has one.
    fn draw(&self, s: &mut Surface<'_>, size: Size) {
        if let Some(mask) = &self.mask {
            let stream = {
                let mut sb = s.stream_builder();
                let mut ms = sb.surface();
                ms.draw_image(mask.clone(), size);
                ms.finish();
                sb.finish()
            };
            s.push_mask(Mask::new(stream, MaskType::Luminosity));
            s.draw_image(self.image.clone(), size);
            s.pop();
        } else {
            s.draw_image(self.image.clone(), size);
        }
    }
}

/// 8-bit gray pixels (a picture's alpha), embedded losslessly.
#[derive(Clone, Hash)]
struct Gray {
    data: std::sync::Arc<Vec<u8>>,
    size: (u32, u32),
}

impl CustomImage for Gray {
    fn color_channel(&self) -> &[u8] {
        &self.data
    }
    fn alpha_channel(&self) -> Option<&[u8]> {
        None
    }
    fn bits_per_component(&self) -> BitsPerComponent {
        BitsPerComponent::Eight
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn icc_profile(&self) -> Option<&[u8]> {
        None
    }
    fn color_space(&self) -> ImageColorspace {
        ImageColorspace::Luma
    }
}

/// The straight RGBA pixels `[x0, y0, x1, y1]` of `img`, with their size; `None` when the
/// rectangle isn't inside the picture's pixel grid.
pub(crate) fn cut_rgba(img: &CanvasImage, cut: [u32; 4]) -> Option<(Vec<u8>, u32, u32)> {
    let (px, w, h) = match img.encoded {
        Some(data) => {
            let px = deckcraft_render::decode_image(data)?;
            let (w, h) = px.dimensions();
            (px.into_raw(), w, h)
        }
        None => img.rgba()?,
    };
    // The cut is in the grid the picture is drawn on: the decoded pixels must be that grid.
    if f64::from(w) != img.width || f64::from(h) != img.height {
        return None;
    }
    let [x0, y0, x1, y1] = cut;
    if !(x0 < x1 && y0 < y1 && x1 <= w && y1 <= h) {
        return None;
    }
    let (row, cw) = ((w as usize).checked_mul(4)?, (x1 - x0) as usize * 4);
    let mut out = Vec::with_capacity(cw.checked_mul((y1 - y0) as usize)?);
    for y in y0..y1 {
        let at = (y as usize).checked_mul(row)?.checked_add(x0 as usize * 4)?;
        out.extend_from_slice(px.get(at..at.checked_add(cw)?)?);
    }
    Some((out, x1 - x0, y1 - y0))
}

fn norm(v: f64) -> NormalizedF32 {
    NormalizedF32::new(if v.is_finite() { v.clamp(0.0, 1.0) as f32 } else { 1.0 }).unwrap_or(NormalizedF32::ONE)
}

fn rgb_of(c: &deckcraft_color::Rgba) -> rgb::Color {
    rgb::Color::new(c.r, c.g, c.b)
}

fn stops(s: &[(f32, deckcraft_color::Rgba)]) -> Vec<Stop> {
    s.iter().map(|(o, c)| Stop { offset: norm(*o as f64), color: rgb_of(c).into(), opacity: norm(c.a as f64 / 255.0) }).collect()
}

/// A krilla paint and its opacity for `p`.
fn paint(p: &Paint) -> (krilla::paint::Paint, NormalizedF32) {
    match p {
        Paint::Solid(c) => (rgb_of(c).into(), norm(c.a as f64 / 255.0)),
        Paint::Linear { stops: s, .. } | Paint::Radial { stops: s, .. } if s.len() < 2 => match s.first() {
            Some((_, c)) => (rgb_of(c).into(), norm(c.a as f64 / 255.0)),
            None => (rgb::Color::black().into(), NormalizedF32::ZERO),
        },
        Paint::Linear { start, end, stops: s } => (
            LinearGradient {
                x1: start.x as f32,
                y1: start.y as f32,
                x2: end.x as f32,
                y2: end.y as f32,
                transform: Transform::identity(),
                spread_method: SpreadMethod::Pad,
                stops: stops(s),
                anti_alias: false,
            }
            .into(),
            NormalizedF32::ONE,
        ),
        // Fills build their tiling pattern on the surface ([`PdfCanvas::tile`]); a stroke takes the
        // foreground.
        Paint::Tile { fg, .. } => (rgb_of(fg).into(), norm(fg.a as f64 / 255.0)),
        Paint::Radial { focus, center, radius, stops: s } => (
            RadialGradient {
                fx: focus.x as f32,
                fy: focus.y as f32,
                fr: 0.0,
                cx: center.x as f32,
                cy: center.y as f32,
                cr: radius.max(1e-3) as f32,
                transform: Transform::identity(),
                spread_method: SpreadMethod::Pad,
                stops: stops(s),
                anti_alias: false,
            }
            .into(),
            NormalizedF32::ONE,
        ),
    }
}

fn stroke(s: &kurbo::Stroke, p: &Paint) -> Stroke {
    let (paint, opacity) = paint(p);
    let dash: Vec<f32> = s.dash_pattern.iter().map(|v| *v as f32).collect();
    Stroke {
        paint,
        width: s.width.max(0.0) as f32,
        miter_limit: s.miter_limit.max(1.0) as f32,
        line_cap: match s.start_cap {
            kurbo::Cap::Butt => LineCap::Butt,
            kurbo::Cap::Round => LineCap::Round,
            kurbo::Cap::Square => LineCap::Square,
        },
        line_join: match s.join {
            kurbo::Join::Bevel => LineJoin::Bevel,
            kurbo::Join::Miter => LineJoin::Miter,
            kurbo::Join::Round => LineJoin::Round,
        },
        opacity,
        dash: (!dash.is_empty() && dash.iter().all(|v| v.is_finite() && *v >= 0.0) && dash.iter().any(|v| *v > 0.0))
            .then_some(StrokeDash { array: dash, offset: s.dash_offset as f32 }),
    }
}

/// A krilla transform as an [`Affine`]; `None` when it is not finite.
fn from_tf(t: Transform) -> Option<Affine> {
    let a = Affine::new([t.sx(), t.ky(), t.kx(), t.sy(), t.tx(), t.ty()].map(f64::from));
    finite(a).then_some(a)
}

fn finite(t: Affine) -> bool {
    t.as_coeffs().iter().all(|v| v.is_finite())
}

/// The renderer's drawing calls as PDF content on one page.
pub(crate) struct PdfCanvas<'a, 'b> {
    s: &'a mut Surface<'b>,
    cache: &'a mut Cache,
    t: Affine,
    paint: Paint,
    stroke: kurbo::Stroke,
    even_odd: bool,
    /// Per open layer: how many krilla pushes it made.
    layers: Vec<u8>,
    fallback: Fallback,
    /// The first font that could not be embedded.
    error: Option<WriteError>,
    /// Tagged output: the structure the drawing goes into.
    tags: Option<&'a mut Tagger>,
    /// The page height in points (the surface's root transform is `1 0 0 -1 0 page_h`).
    page_h: f64,
}

impl<'a, 'b> PdfCanvas<'a, 'b> {
    pub fn new(s: &'a mut Surface<'b>, cache: &'a mut Cache, fallback: Fallback, tags: Option<&'a mut Tagger>, page_h: f64) -> Self {
        PdfCanvas {
            s,
            cache,
            t: Affine::IDENTITY,
            paint: Paint::Solid(deckcraft_color::Rgba::BLACK),
            stroke: kurbo::Stroke::new(1.0),
            even_odd: false,
            layers: Vec::new(),
            fallback,
            error: None,
            tags,
            page_h,
        }
    }

    /// Open the marked-content sequence the next drawing belongs to. Sequences change only on the
    /// page's own content, never inside a layer (a layer can be a separate content stream).
    fn tag(&mut self) {
        if self.layers.is_empty()
            && let Some(t) = self.tags.as_deref_mut()
        {
            t.ensure(self.s);
        }
    }

    /// Close the layers left open (a drawing that stopped half-way), so pushes and pops balance.
    /// An error when a font could not be embedded.
    pub fn finish(mut self) -> Result<(), WriteError> {
        while !self.layers.is_empty() {
            self.pop_layer();
        }
        self.error.map_or(Ok(()), Err)
    }

    fn draw(&mut self, p: &BezPath, fill: Option<Fill>, stroke: Option<Stroke>) {
        if !finite(self.t) || p.elements().is_empty() {
            return;
        }
        let Some(path) = to_path(p) else { return };
        self.tag();
        self.s.push_transform(&tf(self.t));
        self.s.set_fill(fill);
        self.s.set_stroke(stroke);
        self.s.draw_path(&path);
        self.s.set_fill(None);
        self.s.set_stroke(None);
        self.s.pop();
    }
}

/// The 8 × 8 tile `bits` doubled to 16 × 16 straight RGBA pixels, row 0 the top row of tile space: `fg` where
/// [`deckcraft_render::pattern_is_fg`], `bg` elsewhere.
fn tile_pixels(bits: &[u8; 8], fg: &deckcraft_color::Rgba, bg: &deckcraft_color::Rgba) -> Vec<u8> {
    let mut px = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16 {
        for x in 0..16 {
            let c = if deckcraft_render::pattern_is_fg(bits, x / 2, y / 2) { fg } else { bg };
            px.extend_from_slice(&[c.r, c.g, c.b, c.a]);
        }
    }
    px
}

/// The single colour a [`Paint::Tile`] shows when its two colours are the same or its 8 × 8 `bits`
/// are all foreground or all background; `None` when both colours show.
fn uniform_tile(bits: &[u8; 8], fg: &deckcraft_color::Rgba, bg: &deckcraft_color::Rgba) -> Option<deckcraft_color::Rgba> {
    let same = (fg.r, fg.g, fg.b, fg.a) == (bg.r, bg.g, bg.b, bg.a);
    if same || bits.iter().all(|&b| b == 0xFF) {
        Some(*fg)
    } else if bits.iter().all(|&b| b == 0) {
        Some(*bg)
    } else {
        None
    }
}

impl PdfCanvas<'_, '_> {
    /// A PDF tiling pattern (ISO 32000-1 §8.7.3) repeating the 8 × 8 tile `bits` of
    /// [`Paint::Tile`] as one 16 × 16 image, its cells laid out by `transform` in the space of the
    /// path it fills.
    fn tile(&mut self, bits: &[u8; 8], fg: &deckcraft_color::Rgba, bg: &deckcraft_color::Rgba, transform: Affine) -> Option<Pattern> {
        if !finite(transform) {
            return None;
        }
        // Double each cell in both directions to preserve the image sampling used by
        // PowerPoint's PDF export. Halve the matrix scale to keep the page period unchanged.
        // An alpha channel (and so an SMask) only when a colour is translucent.
        let size = Size::from_wh(16.0, 16.0)?;
        let image = Image::from_rgba8(tile_pixels(bits, fg, bg), 16, 16);
        let mut sb = self.s.stream_builder();
        let mut surface = sb.surface();
        let flip = Affine::translate((0.0, 16.0)) * Affine::scale_non_uniform(1.0, -1.0);
        surface.push_transform(&tf(flip));
        surface.draw_image(image, size);
        surface.pop();
        surface.finish();
        Some(Pattern { stream: sb.finish(), transform: tf(transform * Affine::scale(0.5) * flip), width: 16.0, height: 16.0 })
    }
}

impl Canvas for PdfCanvas<'_, '_> {
    fn set_transform(&mut self, t: Affine) {
        self.t = t;
    }
    fn set_paint_to(&mut self, p: Paint) {
        self.paint = p;
    }
    fn set_stroke(&mut self, s: kurbo::Stroke) {
        self.stroke = s;
    }
    fn set_fill_rule(&mut self, r: Rule) {
        self.even_odd = matches!(r, Rule::EvenOdd);
    }
    fn fill_path(&mut self, p: &BezPath) {
        let rule = if self.even_odd { FillRule::EvenOdd } else { FillRule::NonZero };
        let mut solid = None;
        if let Paint::Tile { bits, fg, bg, transform } = self.paint.clone() {
            // Only one colour shows: an ordinary fill, as a tiling pattern's cell seams draw as a
            // grid in PDF viewers.
            solid = uniform_tile(&bits, &fg, &bg).map(Paint::Solid);
            if solid.is_none() {
                if (fg.a == 0 && bg.a == 0) || !finite(self.t) || p.elements().is_empty() {
                    return;
                }
                if let Some(pattern) = self.tile(&bits, &fg, &bg, transform) {
                    self.draw(p, Some(Fill { paint: pattern.into(), opacity: NormalizedF32::ONE, rule }), None);
                }
                return;
            }
        }
        let (paint, opacity) = paint(solid.as_ref().unwrap_or(&self.paint));
        if opacity == NormalizedF32::ZERO {
            return;
        }
        self.draw(p, Some(Fill { paint, opacity, rule }), None);
    }
    fn stroke_path(&mut self, p: &BezPath) {
        let sk = stroke(&self.stroke, &self.paint);
        if sk.opacity == NormalizedF32::ZERO {
            return;
        }
        self.draw(p, None, Some(sk));
    }
    fn push_layer(&mut self, clip: Option<&BezPath>, opacity: Option<f32>) {
        self.tag();
        let mut n = 0;
        if let Some(c) = clip {
            let mut c = c.clone();
            let path = if finite(self.t) {
                c.apply_affine(self.t);
                to_path(&c)
            } else {
                None
            };
            match path {
                Some(path) => {
                    let rule = if self.even_odd { FillRule::EvenOdd } else { FillRule::NonZero };
                    self.s.push_clip_path(&path, &rule)
                }
                // Nothing can show through an empty clip.
                None => self.s.push_opacity(NormalizedF32::ZERO),
            }
            n += 1;
        }
        if let Some(o) = opacity.filter(|o| *o < 0.999) {
            self.s.push_opacity(norm(o as f64));
            n += 1;
        }
        self.layers.push(n);
    }
    fn pop_layer(&mut self) {
        for _ in 0..self.layers.pop().unwrap_or(0) {
            self.s.pop();
        }
    }
    fn draw_image(&mut self, img: &CanvasImage, alpha: f64) {
        let (Some(size), true) = (Size::from_wh(img.width as f32, img.height as f32), finite(self.t)) else { return };
        // A file that can't be embedded (a header that reads but data that doesn't) shows the
        // missing-picture placeholder, as the pixel canvas does.
        let Some(picture) = self.cache.image(img) else {
            deckcraft_render::missing_picture(self, Rect::new(0.0, 0.0, img.width, img.height));
            return;
        };
        self.tag();
        self.s.push_transform(&tf(self.t));
        let faded = alpha < 0.999;
        if faded {
            self.s.push_opacity(norm(alpha));
        }
        picture.draw(self.s, size);
        if faded {
            self.s.pop();
        }
        self.s.pop();
    }
    fn draw_image_cut(&mut self, img: &CanvasImage, cut: [u32; 4], alpha: f64) -> bool {
        let [x0, y0, x1, y1] = cut;
        let Some(size) = Size::from_wh(x1.saturating_sub(x0) as f32, y1.saturating_sub(y0) as f32) else { return false };
        if !finite(self.t) {
            return false;
        }
        let Some(picture) = self.cache.cut_image(img, cut) else { return false };
        self.tag();
        // The cut pixels sit where they are on the whole picture's grid.
        self.s.push_transform(&tf(self.t * Affine::translate((f64::from(x0), f64::from(y0)))));
        let faded = alpha < 0.999;
        if faded {
            self.s.push_opacity(norm(alpha));
        }
        picture.draw(self.s, size);
        if faded {
            self.s.pop();
        }
        self.s.pop();
        true
    }
    fn fill_picture_tiles(&mut self, area: &Rect, img: &CanvasImage, tile: Rect, mirror: (bool, bool), alpha: f64) -> bool {
        let (w, h) = (tile.width(), tile.height());
        if !(finite(self.t) && w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() && tile.x0.is_finite() && tile.y0.is_finite()) {
            return false;
        }
        let Some(picture) = self.cache.image(img) else { return false };
        // The cell is in the image's own pixel units, as PowerPoint's PDF export writes it; the
        // pattern matrix scales it to the tile size in points.
        let (pw, ph) = picture.size();
        let (pw, ph) = (f64::from(pw), f64::from(ph));
        let Some(size) = Size::from_wh(pw as f32, ph as f32) else { return false };
        if alpha <= 0.0 {
            return true;
        }
        // The fill runs in upright page space (y up): the transform in force while the area is
        // filled is the page's own, so viewers phase the cells as they do PowerPoint's. `page` maps
        // the canvas's current space to page space; the pushed `undo` cancels krilla's current
        // transform and its y-down page root, so `page` is the whole transform of the drawn path.
        let Some(cur) = from_tf(self.s.ctm()) else { return false };
        let flip = Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, self.page_h]);
        let page = flip * cur * self.t;
        let undo = cur.inverse() * flip;
        if cur.determinant().abs() < 1e-12 || !finite(page) || !finite(undo) {
            return false;
        }
        // A tiling pattern (ISO 32000-1 §8.7.3.1) only repeats: a mirrored axis makes the cell two
        // tiles long, the second copy drawn flipped.
        let (nx, ny) = (if mirror.0 { 2 } else { 1 }, if mirror.1 { 2 } else { 1 });
        let cell_flip = Affine::translate((0.0, ph * ny as f64)) * Affine::scale_non_uniform(1.0, -1.0);
        let mut sb = self.s.stream_builder();
        let mut surface = sb.surface();
        for j in 0..ny {
            for i in 0..nx {
                let (fx, fy) = (i == 1, j == 1);
                let mirror_place = Affine::translate((if fx { 2.0 * pw } else { 0.0 }, if fy { 2.0 * ph } else { 0.0 }))
                    * Affine::scale_non_uniform(if fx { -1.0 } else { 1.0 }, if fy { -1.0 } else { 1.0 });
                surface.push_transform(&tf(cell_flip * mirror_place));
                picture.draw(&mut surface, size);
                surface.pop();
            }
        }
        surface.finish();
        let to_points = Affine::scale_non_uniform(w / pw, h / ph);
        let pattern = Pattern {
            stream: sb.finish(),
            // Anchored at the tile origin: the matrix translation is the origin in page space and
            // the cell spans one period upward from it (`cell_flip` shifted by one cell height),
            // as PowerPoint writes it; viewers phase small cells from that anchor.
            transform: tf(page * Affine::translate(tile.origin().to_vec2()) * to_points * Affine::scale_non_uniform(1.0, -1.0)),
            width: (pw * nx as f64) as f32,
            height: (ph * ny as f64) as f32,
        };
        let rule = if self.even_odd { FillRule::EvenOdd } else { FillRule::NonZero };
        let Some(path) = to_path(&(page * area.to_path(0.1))) else { return true };
        self.tag();
        self.s.push_transform(&tf(undo));
        self.s.set_fill(Some(Fill { paint: pattern.into(), opacity: norm(alpha), rule }));
        self.s.set_stroke(None);
        self.s.draw_path(&path);
        self.s.set_fill(None);
        self.s.pop();
        true
    }
    fn glyph_run(&mut self, run: &GlyphRun, text: &str, at: Affine, opacity: f64) -> bool {
        let (Some(first), true) = (run.glyphs.first(), run.size > 0.0 && run.size.is_finite()) else { return true };
        if let Some(tags) = self.tags.as_deref_mut() {
            let link = (run.link && finite(at)).then(|| at.transform_rect_bbox(run_box(run)));
            tags.run(run.para, run.cells.is_empty(), link);
        }
        // A bullet or number has no paragraph characters: its label is the text. Runs with
        // neither (or with glyphs and characters out of step) stay outlines.
        let label = run.label.as_deref().filter(|_| run.cells.is_empty());
        if label.is_none() && run.cells.len() != run.glyphs.len() {
            return false;
        }
        // A condensed face (missing Arial Narrow as Liberation Sans at 82%) is embedded as it is
        // and drawn under a horizontal scale: its own advances, scaled, are the measured ones.
        let sx = run.face.x_scale();
        let sx = if sx.is_finite() && sx > 0.0 { sx } else { 1.0 };
        let measured = run.measured.as_ref().filter(|_| sx == 1.0);
        let (font, metrics) = match self.cache.font_metrics(&run.face, measured) {
            Ok(found) => found,
            Err(e) => {
                // The export fails with this error; nothing more to draw for the run.
                self.error.get_or_insert(e);
                return true;
            }
        };
        let pen = crate::measured::pen(run, metrics.as_deref());
        let (x0, y0) = (pen.first().map_or(first.1, |p| p.0), first.2);
        // The characters the run covers, and each glyph's cluster within them.
        let chars: Vec<char> = text.chars().collect();
        let lo = run.chars.0.min(chars.len());
        let hi = run.chars.1.clamp(lo, chars.len());
        let sub: String = match label {
            Some(l) => l.to_string(),
            // Greek letters typed in the Symbol font copy as PowerPoint writes them (U+F000 + code).
            None if run.symbol_font => chars.get(lo..hi).unwrap_or_default().iter().map(|&c| deckcraft_text::symbol_run_text_char(c)).collect(),
            None => chars.get(lo..hi).unwrap_or_default().iter().collect(),
        };
        let label_ranges = label.map(|l| crate::label_text_ranges(l, run.glyphs.len()));
        let mut offs: Vec<usize> = sub.char_indices().map(|(b, _)| b).collect();
        offs.push(sub.len());
        let mut heads: Vec<usize> = run.cells.iter().map(|c| c.0.clamp(lo, hi)).collect();
        heads.sort_unstable();
        heads.dedup();
        let range = |gi: usize| {
            if let Some(r) = label_ranges.as_ref() {
                return r.get(gi).cloned().unwrap_or(sub.len()..sub.len());
            }
            let Some(&(h, _)) = run.cells.get(gi) else { return 0..0 };
            let h = h.clamp(lo, hi);
            let end = heads.iter().copied().find(|x| *x > h).unwrap_or(hi);
            let (a, b) = (offs.get(h - lo).copied().unwrap_or(0), offs.get(end - lo).copied().unwrap_or(sub.len()));
            a.min(b)..b
        };
        let glyphs: Vec<KrillaGlyph> = run
            .glyphs
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let adv = pen.get(gi).map_or(0.0, |p| p.1);
                // Pen gaps between glyphs are drawn widths; under the scale they shrink by `sx`.
                let adv = if gi + 1 < run.glyphs.len() { adv / sx } else { adv };
                KrillaGlyph::new(GlyphId::new(g.0), adv as f32, 0.0, (-(g.2 - y0) / run.size) as f32, 0.0, range(gi), None)
            })
            .collect();
        let skew = if run.fake_italic { Affine::new([1.0, 0.0, -0.2, 1.0, 0.0, 0.0]) } else { Affine::IDENTITY };
        let t = at * Affine::translate((x0, y0)) * skew * Affine::scale_non_uniform(sx, 1.0);
        if !finite(t) {
            return true;
        }
        // Upright glyphs in vertical text (East Asian `eaVert`, stacked WordArt), each turned
        // about its own em box, which a PDF text run can't express. The renderer draws those
        // glyphs as outlines and the text goes underneath, invisible, for search, selection and
        // copy.
        // A bullet drawn as a shape (its run never drawn, `alpha` 0) writes the same way.
        if run.upright || (label.is_some() && run.alpha <= 0.0) {
            self.tag();
            self.s.push_transform(&tf(t));
            self.s.set_fill(Some(Fill { opacity: NormalizedF32::ZERO, ..Default::default() }));
            self.s.draw_glyphs(Point::from_xy(0.0, 0.0), &glyphs, font, &sub, run.size as f32, false);
            self.s.set_fill(None);
            self.s.pop();
            return false;
        }
        let alpha = run.alpha * opacity;
        let fill = (alpha > 0.0 && run.color.a > 0).then(|| Fill {
            paint: rgb_of(&run.color).into(),
            opacity: norm(alpha * run.color.a as f64 / 255.0),
            ..Default::default()
        });
        let line = |c: &deckcraft_color::Rgba, w: f64, o: f64| Stroke {
            paint: rgb_of(c).into(),
            width: w.max(0.0) as f32,
            line_join: LineJoin::Round,
            opacity: norm(o * c.a as f64 / 255.0),
            ..Default::default()
        };
        let outline = match (&run.outline, &fill) {
            (Some((oc, ow)), _) => Some(line(oc, *ow, opacity)),
            (None, Some(_)) if run.fake_bold => Some(line(&run.color, run.size * 0.025, alpha)),
            _ => None,
        };
        if fill.is_none() && outline.is_none() {
            return true;
        }
        self.tag();
        self.s.push_transform(&tf(t));
        self.s.set_fill(fill);
        self.s.set_stroke(outline);
        self.s.draw_glyphs(Point::from_xy(0.0, 0.0), &glyphs, font, &sub, run.size as f32, false);
        self.s.set_fill(None);
        self.s.set_stroke(None);
        self.s.pop();
        true
    }
    fn fallback(&self) -> Option<Fallback> {
        Some(self.fallback)
    }
    fn draw_pixels(&mut self, img: &deckcraft_render::Image, dest: Rect) {
        let Some(size) = Size::from_wh(dest.width() as f32, dest.height() as f32) else { return };
        let image = Image::from_rgba8(img.to_straight(), img.width, img.height);
        self.tag();
        self.s.push_transform(&Transform::from_translate(dest.x0 as f32, dest.y0 as f32));
        self.s.draw_image(image, size);
        self.s.pop();
    }
    fn mark(&mut self, m: Mark<'_>) {
        let Some(t) = self.tags.as_deref_mut() else { return };
        match m {
            Mark::Shape(s) => t.shape(s),
            Mark::End => t.end_shape(),
            Mark::Cell { row, col, header } => t.cell(row, col, header),
        }
    }
}

/// A glyph run's box in its own space (origin at the pen positions, y down): from an em above
/// the baseline to a quarter em below, over its glyphs' advances.
pub(crate) fn run_box(run: &GlyphRun) -> Rect {
    let upem = run.face.upem.max(1.0);
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for (gid, x, y) in &run.glyphs {
        let adv = run.face.advance(*gid) * run.face.x_scale() * run.size / upem;
        x0 = x0.min(*x).min(x + adv);
        x1 = x1.max(*x).max(x + adv);
        y0 = y0.min(*y);
        y1 = y1.max(*y);
    }
    if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite()) {
        return Rect::ZERO;
    }
    Rect::new(x0, y0 - run.size, x1, y1 + run.size * 0.25)
}

#[cfg(test)]
mod uniform_tile_tests {
    use super::uniform_tile;
    use deckcraft_color::Rgba;

    #[test]
    fn one_colour_tiles_are_that_colour() {
        let (fg, bg) = (Rgba::rgb(0xFC, 0x01, 0x28), Rgba::rgb(0xFF, 0xFF, 0xFF));
        assert_eq!(uniform_tile(&[0xFF; 8], &fg, &bg), Some(fg), "all foreground cells");
        assert_eq!(uniform_tile(&[0; 8], &fg, &bg), Some(bg), "all background cells");
        assert_eq!(uniform_tile(&[0xAA; 8], &bg, &bg), Some(bg), "same colours");
        assert_eq!(uniform_tile(&[0xAA; 8], &fg, &bg), None, "two colours show");
        let faint = Rgba { a: 0x80, ..bg };
        assert_eq!(uniform_tile(&[0xAA; 8], &faint, &bg), None, "same RGB, different alpha");
    }
}
