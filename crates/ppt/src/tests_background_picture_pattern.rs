//! Pattern fills (`fillType` 1, [MS-ODRAW] 2.3.7.1 msofillPattern) whose `fillBlip` is a
//! two-colour bitmap other than an 8 x 8 one-bit cell: tiled at the bitmap's pixel size (96 dpi)
//! as a picture of its palette index 0 pixels in `fillColor` and index 1 pixels in
//! `fillBackColor`, the mapping 8 x 8 cells use. An 8 x 8 cell keeps its DrawingML preset.
//!
//! Findings from a public test deck with four slide backgrounds, compared with PowerPoint's own
//! PDF of it:
//! - Its blip store holds two pictures, each with `cRef` 1: a 130 x 92, 8-bit palette PNG
//!   (BLIPTYPE 6) and a JPEG. Slides 1, 2 and 3 all name the PNG (`fillBlip` 1, fBid set).
//! - Slide 1, `fillType` 3 (picture): PowerPoint stretches the PNG; so does the import.
//! - Slide 2, `fillType` 1 (pattern), `fillColor` red, `fillBackColor` green: the blip is the
//!   palette PNG, not a pattern bitmap. PowerPoint draws its own missing-picture placeholder (a
//!   crossed box, 1 in pitch) in the two colours, not anything from the file, so there is no
//!   bitmap whose tiles could match it. The import keeps the solid `fillColor`, which is what
//!   most of PowerPoint's page shows; the placeholder artwork is not imitated.
//! - Slide 3, `fillType` 2 (texture): PowerPoint shows its "picture can't be displayed"
//!   placeholder at the top left on white, i.e. it failed to load the same PNG it draws on
//!   slide 1. fFilled is on, the fill type is a valid texture, the blip reference and the blip
//!   are the same as slide 1's, and the slide has its own background. The only property that
//!   differs from PowerPoint-saved decks is the store entry's `cRef` (1, for three uses; decks
//!   PowerPoint saved keep it equal to the use count). [MS-ODRAW] 2.2.32 defines `cRef` as the
//!   reference count without saying that further references draw nothing, so nothing in the
//!   specifications explains the drop: slide 3 is left tiling the texture, as before.
//! - Every other pattern-filled shape and background found in the test corpus uses an 8 x 8,
//!   1-bpp DIB that states 2953 pixels per metre (75 dpi) yet is drawn as the 8-pixel preset, so
//!   a pattern bitmap's stated resolution is not used for its tile size.
#![allow(clippy::unwrap_used)]

use deckcraft_model::style::{PatternFill, PictureMode};
use deckcraft_model::{Background, ColorRef, Fill, Presentation, Rgba};

use super::{MASTER_ID, drawing, fsp, slide_atom, streams_with_slide};
use crate::doc::rt;
use crate::draw::prop;
use crate::record::build::{atom, container};

/// fBid | fComplex on a property id.
const COMPLEX: u16 = 0xC000;
/// OfficeArtCOLORREF values (0x00BBGGRR).
const RED: u32 = 0x0000_00FF;
const GREEN: u32 = 0x0000_FF00;

/// A packed, bottom-up DIB of `bits` per pixel and `palette` entries: `index(x, y)` is the palette
/// index of pixel (x, y), y from the top.
fn dib(width: u32, height: u32, bits: u16, palette: u32, index: impl Fn(u32, u32) -> u8) -> Vec<u8> {
    let mut b = vec![];
    for v in [40u32, width, height] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&bits.to_le_bytes());
    for v in [0u32, 0, 2953, 2953, palette, palette] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    for i in 0..palette {
        let v = if i == 0 { 0xFF } else { 0 };
        b.extend_from_slice(&[v, v, v, 0]);
    }
    let stride = (width * u32::from(bits)).div_ceil(32) * 4;
    for y in (0..height).rev() {
        let mut row = vec![0u8; stride as usize];
        for x in 0..width {
            let bit = (x * u32::from(bits)) as usize;
            row[bit / 8] |= index(x, y) << (8 - usize::from(bits) - bit % 8);
        }
        b.extend_from_slice(&row);
    }
    b
}

/// An OfficeArtBlipDIB record (0xF01F, instance 0x7A8): 16-byte UID, tag byte, then the DIB.
fn blip(dib: &[u8]) -> Vec<u8> {
    let mut d = vec![0x5A; 16];
    d.push(0xFF);
    d.extend_from_slice(dib);
    atom(0xF01F, 0x7A8, &d)
}

/// A slide with its own background: a pattern fill in red over green with `dib` as its blip.
fn import(dib: &[u8]) -> Presentation {
    let complex = blip(dib);
    let entries = [
        (prop::FILL_TYPE, 1),
        (prop::FILL_COLOR, RED),
        (prop::FILL_BACK_COLOR, GREEN),
        (prop::FILL_BLIP | COMPLEX, u32::try_from(complex.len()).unwrap()),
        (prop::FILL_BOOLS, 0x0010_0010),
    ];
    let mut b = vec![];
    for (id, op) in entries {
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&op.to_le_bytes());
    }
    b.extend_from_slice(&complex);
    let fopt = atom(rt::FOPT, u16::try_from(entries.len()).unwrap(), &b);
    let bg = container(rt::SP_CONTAINER, 0, &[fsp(1, 1025, 0x400 | 0x800), fopt]);
    // Slide flags 0x3: own background (no fMasterBackground).
    let slide = container(rt::SLIDE, 0, &[slide_atom(1, MASTER_ID, 0x3), drawing(Some(bg), &[])]);
    let (cu, doc, pics) = streams_with_slide(0xE391_C05F, slide);
    let bytes = crate::cfb::build(&[("Current User", &cu), ("PowerPoint Document", &doc), ("Pictures", &pics)]);
    crate::import(&bytes).unwrap()
}

fn background(p: &Presentation) -> Fill {
    match &p.slides[0].background {
        Some(Background::Fill { fill, .. }) => fill.clone(),
        other => panic!("no background fill: {other:?}"),
    }
}

/// The tiled picture of a background: its decoded pixels and its tile size in points.
fn tile(p: &Presentation) -> (image::RgbaImage, (f64, f64)) {
    let Fill::Picture(pf) = background(p) else { panic!("not a picture fill: {:?}", background(p)) };
    let PictureMode::Tile { sx, sy, tx, ty, .. } = pf.mode else { panic!("not tiled: {:?}", pf.mode) };
    assert_eq!((tx, ty), (0.0, 0.0));
    let item = p.media.iter().find(|m| m.id == pf.media).unwrap();
    assert_eq!(item.content_type, "image/png");
    let size = png_size(&item.data);
    let img = image::load_from_memory(&item.data).unwrap().to_rgba8();
    (img, (size.0 * 0.75 * sx, size.1 * 0.75 * sy))
}

/// A PNG's own size in 96-dpi pixels: its pixel size, as it carries no `pHYs` chunk.
fn png_size(png: &[u8]) -> (f64, f64) {
    assert!(!png.windows(4).any(|w| w == b"pHYs"), "the tile states no resolution, so it is 96 dpi");
    let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
    (f64::from(w), f64::from(h))
}

const RED_PX: image::Rgba<u8> = image::Rgba([0xFF, 0, 0, 0xFF]);
const GREEN_PX: image::Rgba<u8> = image::Rgba([0, 0xFF, 0, 0xFF]);

/// A crossed box: index 1 on the border and both diagonals, index 0 elsewhere.
fn crossed(n: u32) -> impl Fn(u32, u32) -> u8 {
    move |x, y| u8::from(x == 0 || y == 0 || x == n - 1 || y == n - 1 || x == y || x + y == n - 1)
}

#[test]
fn background_picture_pattern_16px_one_bit_tiles_recoloured() {
    let p = import(&dib(16, 16, 1, 2, crossed(16)));
    let (img, size) = tile(&p);
    assert_eq!(img.dimensions(), (16, 16));
    // 16 px at 96 dpi = 12 pt.
    assert_eq!(size, (12.0, 12.0));
    let index = crossed(16);
    for (x, y, px) in img.enumerate_pixels() {
        // Index 0 takes fillColor, index 1 fillBackColor, as in an 8 x 8 cell.
        let want = if index(x, y) == 0 { RED_PX } else { GREEN_PX };
        assert_eq!(*px, want, "pixel ({x}, {y})");
    }
}

#[test]
fn background_picture_pattern_odd_size_two_colour_palette() {
    // 12 x 10, 4 bits per pixel but a two-entry palette: still two-colour.
    let index = |x: u32, y: u32| u8::from((x + 2 * y).is_multiple_of(5));
    let p = import(&dib(12, 10, 4, 2, index));
    let (img, size) = tile(&p);
    assert_eq!(img.dimensions(), (12, 10));
    assert_eq!(size, (9.0, 7.5));
    for (x, y, px) in img.enumerate_pixels() {
        assert_eq!(*px, if index(x, y) == 0 { RED_PX } else { GREEN_PX }, "pixel ({x}, {y})");
    }
}

#[test]
fn background_picture_pattern_8px_preset_stays_a_preset() {
    // The fillColor (index 0) pixels form the ltDnDiag cell, as in the shape pattern tests.
    let cell = [0x88u8, 0x44, 0x22, 0x11, 0x88, 0x44, 0x22, 0x11];
    let p = import(&dib(8, 8, 1, 2, |x, y| u8::from(cell[y as usize] & (0x80 >> x) == 0)));
    let (red, green) = (ColorRef::rgb(Rgba::rgb(0xFF, 0, 0)), ColorRef::rgb(Rgba::rgb(0, 0xFF, 0)));
    assert_eq!(background(&p), Fill::Pattern(PatternFill { preset: "ltDnDiag".into(), fg: red, bg: green }));
}

#[test]
fn background_picture_pattern_eight_bit_many_colours_stays_solid() {
    // A 256-colour bitmap that uses index 2: not a pattern bitmap; solid fillColor, as before.
    let p = import(&dib(16, 16, 8, 0, |x, y| ((x + y) % 3) as u8));
    assert_eq!(background(&p), Fill::solid(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0))));
    // Two palette entries but a pixel of index 2: not two-colour either.
    let p = import(&dib(16, 16, 8, 2, |x, _| u8::from(x == 3) * 2));
    assert_eq!(background(&p), Fill::solid(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0))));
}

#[test]
fn background_picture_pattern_truncated_or_huge_bitmaps_stay_solid() {
    let mut short = dib(16, 16, 1, 2, crossed(16));
    short.truncate(70);
    assert_eq!(background(&import(&short)), Fill::solid(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0))));
    // A header claiming 65536 x 65536 pixels with no rows behind it.
    let mut huge = dib(1, 1, 1, 2, |_, _| 0);
    huge[4..8].copy_from_slice(&65_536u32.to_le_bytes());
    huge[8..12].copy_from_slice(&65_536u32.to_le_bytes());
    assert_eq!(background(&import(&huge)), Fill::solid(ColorRef::rgb(Rgba::rgb(0xFF, 0, 0))));
}
