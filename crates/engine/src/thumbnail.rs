//! The package thumbnail a saved `.pptx` carries (ECMA-376 Part 2, OPC `metadata/thumbnail`
//! relationship), as PowerPoint writes one: the first slide a viewer would show, longer side
//! 256 px, JPEG.

use deckcraft_model::Presentation;
use deckcraft_render::{RenderOpts, render_slide};

/// Longer side of the thumbnail, in pixels.
pub const SIDE: u32 = 256;
const QUALITY: u8 = 85;

/// Thumbnail pixel size for a slide of `width` × `height` points: longer side [`SIDE`], aspect kept.
pub fn size(width: f64, height: f64) -> Option<(u32, u32)> {
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return None;
    }
    let short = |long: f64, other: f64| (f64::from(SIDE) * other / long).round().clamp(1.0, f64::from(SIDE)) as u32;
    Some(if width >= height { (SIDE, short(width, height)) } else { (short(height, width), SIDE) })
}

/// JPEG bytes of the first non-hidden slide (else slide 1); `None` for an empty deck or when
/// rendering or encoding fails.
pub fn jpeg(p: &Presentation) -> Option<Vec<u8>> {
    let index = p.slides.iter().position(|s| !s.hidden).unwrap_or(0);
    p.slides.get(index)?;
    let (w, h) = size(p.slide_size.width, p.slide_size.height)?;
    let scale = f64::from(w) / p.slide_size.width;
    let img = render_slide(p, index, &RenderOpts { scale, size: Some((w, h)), threads: 0, ..Default::default() });
    if img.width != w || img.height != h {
        return None;
    }
    // Premultiplied RGBA over white (JPEG has no alpha).
    let rgb: Vec<u8> = img.pixels.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [r, g, b].map(|c| c.saturating_add(255 - a))).collect();
    if rgb.len() != (w as usize) * (h as usize) * 3 {
        return None;
    }
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, QUALITY).encode(&rgb, w, h, image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    #[test]
    fn size_keeps_the_aspect_ratio() {
        assert_eq!(size(960.0, 540.0), Some((256, 144)));
        assert_eq!(size(720.0, 540.0), Some((256, 192)));
        assert_eq!(size(540.0, 960.0), Some((144, 256)));
        assert_eq!(size(10_000.0, 1.0), Some((256, 1)));
        assert_eq!(size(0.0, 540.0), None);
        assert_eq!(size(f64::NAN, 540.0), None);
    }

    #[test]
    fn saved_pptx_carries_a_256_px_first_slide_thumbnail() {
        let mut p = deckcraft_model::defaults::new_presentation(None);
        p.slide_size.width = 720.0;
        p.slide_size.height = 540.0;
        let bytes = crate::cmd::file::save_bytes(&p, "pptx").unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut jpeg = vec![];
        zip.by_name("docProps/thumbnail.jpeg").unwrap().read_to_end(&mut jpeg).unwrap();
        let img = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).unwrap();
        assert_eq!((img.width(), img.height()), (256, 192));
    }

    #[test]
    fn empty_deck_has_no_thumbnail() {
        let mut p = deckcraft_model::defaults::new_presentation(None);
        p.slides.clear();
        assert!(jpeg(&p).is_none());
    }
}
