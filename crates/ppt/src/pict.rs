//! Macintosh PICT pictures (`OfficeArtBlipPICT`): the bitmaps and QuickTime JPEGs inside them,
//! from the opcode list in "Inside Macintosh: Imaging With QuickDraw", Appendix A.

use crate::blip::Picture;

/// The raster picture a version 2 PICT (without its 512-byte file header) holds: a QuickTime
/// JPEG as is, or its bitmaps drawn into a BMP the size of the picture frame. `None` when it holds
/// no raster image.
#[allow(dead_code)] // stub: the task wires this into blip.rs
pub(crate) fn to_picture(pict: &[u8]) -> Option<Picture> {
    let _ = pict;
    None // stub: the task implements this
}

#[cfg(test)]
#[path = "tests_pict.rs"]
mod tests;
