//! Pictures ([MS-ODRAW] §2.2.32–2.2.45): the drawing group's blip store lists every picture
//! (`FBSE`), either holding its blip or pointing into the `Pictures` stream. Shapes name a picture
//! by its 1-based index in the store.

use crate::doc::rt;
use crate::record::{Rec, Records};
use std::collections::HashMap;

/// Largest picture inflated from a compressed metafile.
const MAX_INFLATED: usize = 64 << 20;
/// Most bytes all of a file's pictures may decode to together: 2 GiB, the same total a `.pptx`
/// package may inflate to. It also fits a 32-bit `usize` (wasm32).
const MAX_TOTAL: usize = 2 << 30;
// The budget holds at least one picture on every target; the wasm check fails the build otherwise.
const _: () = assert!(MAX_TOTAL >= MAX_INFLATED);

/// A decoded picture: file extension, content type and bytes as a file of that type.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub ext: &'static str,
    pub content_type: &'static str,
    pub data: Vec<u8>,
}

/// The blip store: each entry's blip record, decoded only when a shape first asks for it, every
/// entry at most once, and all of them together within [`MAX_TOTAL`] bytes.
pub struct Store<'a> {
    entries: Vec<Option<Rec<'a>>>,
    budget: usize,
}

impl<'a> Store<'a> {
    pub fn new(dgg: Option<Rec<'a>>, pictures_stream: &'a [u8]) -> Self {
        // The Pictures stream's blips by type and first UID, built at most once, on first need.
        let mut index: Option<HashMap<(u16, [u8; 16]), Rec<'a>>> = None;
        let entries = match dgg.and_then(|d| d.child(rt::BSTORE)) {
            Some(bstore) => bstore.children().map(|r| if r.kind == rt::FBSE { fbse(&r, pictures_stream, &mut index) } else { None }).collect(),
            None => vec![],
        };
        Store { entries, budget: MAX_TOTAL }
    }

    /// The picture at `index` (0-based; shapes use 1-based ids), taken out of the store. `None`
    /// for an entry that is empty, can't be read, was taken already, or would pass the budget.
    pub fn take(&mut self, index: usize) -> Option<Picture> {
        let blip = self.entries.get_mut(index)?.take()?;
        let pic = decode(&blip, self.budget)?;
        self.budget = self.budget.saturating_sub(pic.data.len());
        Some(pic)
    }

    /// The blip record at `index` (0-based), left in the store: for readers that use the record
    /// itself rather than a picture (pattern fill bitmaps).
    pub fn record(&self, index: usize) -> Option<Rec<'a>> {
        self.entries.get(index).copied().flatten()
    }

    /// Decode a blip record held outside the store (a fill's inline `fillBlip`), counted against
    /// the same budget as the store's own entries.
    pub fn decode_inline(&mut self, bytes: &[u8]) -> Option<Picture> {
        let blip = Rec::at(bytes, 0)?;
        let pic = decode(&blip, self.budget)?;
        self.budget = self.budget.saturating_sub(pic.data.len());
        Some(pic)
    }
}

fn fbse<'a>(r: &Rec<'a>, pictures: &'a [u8], index: &mut Option<HashMap<(u16, [u8; 16]), Rec<'a>>>) -> Option<Rec<'a>> {
    // btWin32, btMacOS, rgbUid[16], tag, size, cRef, foDelay, unused, cbName, unused, unused.
    let size = r.u32(20)? as usize;
    let offset = r.u32(28)? as usize;
    let name_len = usize::from(r.u8(33)?);
    if size == 0 {
        return None;
    }
    let embedded_at = 36usize.checked_add(name_len)?;
    let blip = if r.data.len() > embedded_at { Rec::at(r.data, embedded_at) } else { Rec::at(pictures, offset) }?;
    // A file saved on both platforms keeps a picture twice and `foDelay` may point at the
    // Macintosh copy; the Windows copy is the blip of type `btWin32` with the entry's `rgbUid`.
    let Some(want) = blip_record_type(r.u8(0)?) else { return Some(blip) };
    if blip.kind == want {
        return Some(blip);
    }
    let uid = uid_of(r.data.get(2..18)?)?;
    let index = index.get_or_insert_with(|| uid_index(pictures));
    Some(index.get(&(want, uid)).copied().unwrap_or(blip))
}

/// The blip record type a BLIPTYPE value names ([MS-ODRAW] 2.4.1).
fn blip_record_type(bt: u8) -> Option<u16> {
    Some(match bt {
        2 => 0xF01A,
        3 => 0xF01B,
        4 => 0xF01C,
        5 => 0xF01D,
        6 => 0xF01E,
        7 => 0xF01F,
        0x11 => 0xF029,
        0x12 => 0xF02A,
        _ => return None,
    })
}

fn uid_of(bytes: &[u8]) -> Option<[u8; 16]> {
    bytes.get(..16)?.try_into().ok()
}

/// The top-level blips of the Pictures stream by record type and first UID (the first one wins).
fn uid_index(pictures: &[u8]) -> HashMap<(u16, [u8; 16]), Rec<'_>> {
    let mut index = HashMap::new();
    for rec in Records::new(pictures) {
        if let Some(uid) = uid_of(rec.data) {
            index.entry((rec.kind, uid)).or_insert(rec);
        }
    }
    index
}

/// Decode one blip record into at most `limit` bytes.
pub fn decode(b: &Rec, limit: usize) -> Option<Picture> {
    // The instance says whether a second UID follows the first.
    let (kind, two_uids): (u16, bool) = match b.instance {
        0x3D4 | 0x216 | 0x542 | 0x46A | 0x6E2 | 0x6E0 | 0x7A8 | 0x6E4 => (b.kind, false),
        0x3D5 | 0x217 | 0x543 | 0x46B | 0x6E3 | 0x6E1 | 0x7A9 | 0x6E5 => (b.kind, true),
        _ => (b.kind, false),
    };
    let uids = if two_uids { 32 } else { 16 };
    // The bytes a picture is copied from, refused before copying when they (plus `extra` bytes of
    // header to add) would pass the budget.
    let within = |bytes: &'_ [u8], extra: usize| bytes.len().checked_add(extra).is_some_and(|n| n <= limit);
    let bitmap = || b.data.get(uids + 1..).filter(|d| within(d, 0)).map(<[u8]>::to_vec);
    match kind {
        // EMF, WMF: a metafile header then (usually deflated) data.
        0xF01A | 0xF01B => {
            let h = b.data.get(uids..uids.checked_add(34)?)?;
            let body = b.data.get(uids.checked_add(34)?..)?;
            let mut data = metafile_bytes(h, body, limit)?;
            if kind == 0xF01B
                && let Some(header) = placeable_header(h, &data)
                && data.len().checked_add(header.len()).is_some_and(|n| n <= limit)
            {
                data.splice(0..0, header);
            }
            let (ext, content_type) = if kind == 0xF01A { ("emf", "image/x-emf") } else { ("wmf", "image/x-wmf") };
            Some(Picture { ext, content_type, data })
        }
        // PICT (Macintosh): Windows draws a blank picture box for the one-UID instance.
        0xF01C => {
            if b.instance == 0x543
                && let Some((instance, header, body)) = pict_windows_tail(b.data, uids)
                && matches!(instance, 0x0216 | 0x03D4)
                && let Some(mut data) = metafile_bytes(header, body, limit)
            {
                let (ext, content_type) = if instance == 0x0216 {
                    if let Some(placeable) = placeable_header(header, &data)
                        && data.len().checked_add(placeable.len()).is_some_and(|n| n <= limit)
                    {
                        data.splice(0..0, placeable);
                    }
                    ("wmf", "image/x-wmf")
                } else {
                    ("emf", "image/x-emf")
                };
                return Some(Picture { ext, content_type, data }).filter(|p| p.data.len() <= limit);
            }
            let h = b.data.get(uids..uids.checked_add(34)?)?;
            let body = b.data.get(uids.checked_add(34)?..)?;
            let pict = metafile_bytes(h, body, limit)?;
            if b.instance == 0x542 { crate::pict::blank_picture(&pict) } else { crate::pict::to_picture(&pict) }
        }
        // Bitmaps: a one-byte tag then the file.
        0xF01D | 0xF02A => Some(Picture { ext: "jpg", content_type: "image/jpeg", data: bitmap()? }),
        0xF01E => Some(Picture { ext: "png", content_type: "image/png", data: bitmap()? }),
        0xF029 => Some(Picture { ext: "tif", content_type: "image/tiff", data: bitmap()? }),
        0xF01F => Some(Picture { ext: "bmp", content_type: "image/bmp", data: dib_to_bmp(b.data.get(uids + 1..).filter(|d| within(d, 14))?)? }),
        _ => None,
    }
    .filter(|p| p.data.len() <= limit)
}

/// The data after the UIDs and the 34-byte `OfficeArtMetafileHeader` ([MS-ODRAW] 2.2.31):
/// inflated when its compression byte is 0 (deflate), else stored; at most `limit` bytes.
fn pict_windows_tail(data: &[u8], uids: usize) -> Option<(u16, &[u8], &[u8])> {
    let header_start = uids;
    let header_end = header_start.checked_add(34)?;
    let header = data.get(header_start..header_end)?;
    let saved = crate::cfb::u32_at(header, 28)? as usize;
    let pict_end = header_end.checked_add(saved)?;
    let prefix_end = pict_end.checked_add(2)?;
    let tail_header_end = prefix_end.checked_add(34)?;
    // A candidate tail must at least have its instance and complete metafile header.
    if data.len().checked_sub(pict_end)? < 36 {
        return None;
    }
    let instance = crate::cfb::u16_at(data, pict_end)?;
    let tail_header = data.get(prefix_end..tail_header_end)?;
    let tail_body = data.get(tail_header_end..)?;
    Some((instance, tail_header, tail_body))
}

fn metafile_bytes(h: &[u8], body: &[u8], limit: usize) -> Option<Vec<u8>> {
    let h = h.get(..34)?;
    let size = crate::cfb::u32_at(h, 0)? as usize;
    let compressed = *h.get(32)? == 0;
    if compressed {
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(body, size.min(MAX_INFLATED).min(limit)).ok()
    } else {
        body.get(..size.min(body.len())).filter(|d| d.len() <= limit).map(<[u8]>::to_vec)
    }
}

/// The Aldus placeable header ([MS-WMF] 2.3.2.3 META_PLACEABLE) for a WMF blip, which the blip
/// stores without one: the bounding box is the metafile header's `rcBounds` and Inch the logical
/// units per inch that make it `ptSize` (EMU) wide, so the picture keeps its natural size.
/// `None` when the WMF already has one or the header gives no usable size.
fn placeable_header(h: &[u8], wmf: &[u8]) -> Option<[u8; 22]> {
    const KEY: u32 = 0x9AC6_CDD7;
    if crate::cfb::u32_at(wmf, 0)? == KEY {
        return None;
    }
    let h = h.get(..34)?;
    let i32_at = |o: usize| crate::cfb::u32_at(h, o).map(|v| v as i32);
    let [l, t, r, b] = [4, 8, 12, 16].map(i32_at);
    let (l, t, r, b) = (i16::try_from(l?).ok()?, i16::try_from(t?).ok()?, i16::try_from(r?).ok()?, i16::try_from(b?).ok()?);
    let pt_x = i32_at(20)?;
    let width = i32::from(r) - i32::from(l);
    if width <= 0 || i32::from(b) <= i32::from(t) || pt_x <= 0 {
        return None;
    }
    let inch = (f64::from(width) * 914_400.0 / f64::from(pt_x)).round().clamp(1.0, f64::from(u16::MAX)) as u16;
    let mut out = [0u8; 22];
    let mut words: Vec<u16> = Vec::with_capacity(11);
    words.extend([KEY as u16, (KEY >> 16) as u16, 0]);
    words.extend([l, t, r, b].map(|v| v as u16));
    words.extend([inch, 0, 0]);
    let checksum = words.iter().fold(0u16, |a, w| a ^ w);
    words.push(checksum);
    for (dst, w) in out.as_chunks_mut::<2>().0.iter_mut().zip(words) {
        *dst = w.to_le_bytes();
    }
    Some(out)
}

/// A device-independent bitmap with the 14-byte file header a `.bmp` needs in front.
fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let header = crate::cfb::u32_at(dib, 0)? as usize;
    let (bits, compression, used) = if header == 12 {
        (usize::from(crate::cfb::u16_at(dib, 10)?), 0, 0)
    } else {
        (usize::from(crate::cfb::u16_at(dib, 14)?), crate::cfb::u32_at(dib, 16)?, crate::cfb::u32_at(dib, 32)? as usize)
    };
    let entry = if header == 12 { 3 } else { 4 };
    let colors = if used > 0 {
        used.min(256)
    } else if bits <= 8 {
        1 << bits
    } else {
        0
    };
    // BI_BITFIELDS with the 40-byte header: three masks follow it.
    let masks = if compression == 3 && header == 40 { 12 } else { 0 };
    let offset = 14usize.checked_add(header)?.checked_add(colors * entry)?.checked_add(masks)?;
    let total = u32::try_from(14 + dib.len()).ok()?;
    let mut out = Vec::with_capacity(dib.len() + 14);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&u32::try_from(offset).ok()?.to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::record::build::*;

    fn decode_all(b: &Rec) -> Option<Picture> {
        decode(b, usize::MAX)
    }

    /// Many entries pointing at one deflated metafile decode within the shared budget, each
    /// at most once.
    #[test]
    fn the_store_decodes_lazily_within_a_budget() {
        let wmf = vec![7u8; 1000];
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&wmf, 6);
        let mut header = vec![0u8; 34];
        header[..4].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
        let pictures = atom(0xF01B, 0x216, &[&[0u8; 16][..], &header, &z].concat());
        let mut fbse = vec![0u8; 36];
        fbse[20..24].copy_from_slice(&(pictures.len() as u32).to_le_bytes());
        let entries: Vec<Vec<u8>> = (0..5).map(|_| atom(rt::FBSE, 3, &fbse)).collect();
        let dgg = container(rt::DGG_CONTAINER, 0, &[container(rt::BSTORE, 5, &entries)]);
        let mut store = Store::new(Rec::at(&dgg, 0), &pictures);
        store.budget = 2500;
        assert_eq!(store.take(0).map(|p| p.data.len()), Some(1000));
        assert!(store.take(0).is_none(), "taken already");
        assert!(store.take(1).is_some());
        assert!(store.take(2).is_none(), "past the budget");
        assert!(store.take(99).is_none());
    }

    #[test]
    fn decodes_png_and_deflated_metafiles() {
        let png = [&[0u8; 17][..], b"\x89PNG..."].concat();
        let p = decode_all(&Rec::at(&atom(0xF01E, 0x6E0, &png), 0).unwrap()).unwrap();
        assert_eq!((p.ext, &p.data[..4]), ("png", &b"\x89PNG"[..]));
        // Over the remaining budget: refused before it is copied.
        assert!(decode(&Rec::at(&atom(0xF01E, 0x6E0, &png), 0).unwrap(), 6).is_none());

        let wmf = b"\x01\x00\x09\x00\x00\x03 a tiny metafile".to_vec();
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&wmf, 6);
        let mut header = vec![0u8; 34];
        header[..4].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
        header[28..32].copy_from_slice(&(z.len() as u32).to_le_bytes());
        let body = [&[0u8; 16][..], &header, &z].concat();
        let p = decode_all(&Rec::at(&atom(0xF01B, 0x216, &body), 0).unwrap()).unwrap();
        assert_eq!((p.ext, p.data), ("wmf", wmf));
        // Damaged deflate data is no picture rather than a panic.
        let bad = [&[0u8; 16][..], &header, &[1, 2, 3]].concat();
        assert!(decode_all(&Rec::at(&atom(0xF01A, 0x3D4, &bad), 0).unwrap()).is_none());
    }

    #[test]
    fn a_wmf_blip_gets_a_placeable_header_with_its_natural_size() {
        let wmf = b"\x01\x00\x09\x00\x00\x03 a tiny metafile".to_vec();
        let mut header = vec![0u8; 34];
        header[..4].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
        for (i, v) in [0i32, 0, 29602, 32185, 5_501_640, 5_981_700].into_iter().enumerate() {
            header[4 + i * 4..8 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        header[28..32].copy_from_slice(&(wmf.len() as u32).to_le_bytes());
        header[32] = 0xFE; // stored, not deflated
        let body = [&[0u8; 16][..], &header, &wmf].concat();
        let p = decode_all(&Rec::at(&atom(0xF01B, 0x216, &body), 0).unwrap()).unwrap();
        let d = &p.data;
        let u16_at = |o: usize| u16::from_le_bytes([d[o], d[o + 1]]);
        assert_eq!(u32::from_le_bytes([d[0], d[1], d[2], d[3]]), 0x9AC6_CDD7);
        assert_eq!([6, 8, 10, 12].map(u16_at), [0, 0, 29602, 32185]);
        assert_eq!(u16_at(14), 4920);
        assert_eq!((0..20).step_by(2).fold(0u16, |a, o| a ^ u16_at(o)), u16_at(20), "checksum");
        assert_eq!(&d[22..], &wmf[..]);
        // Natural size: 433.2 x 471.0 pt, as ptSize says.
        let (w, h): (f64, f64) = (29602.0 * 72.0 / 4920.0, 32185.0 * 72.0 / 4920.0);
        assert!((w - 433.2).abs() < 0.1 && (h - 471.0).abs() < 0.1, "{w} x {h}");
    }

    #[test]
    fn a_dib_becomes_a_bmp_the_image_crate_reads() {
        // 1×1, 24-bit.
        let mut dib = vec![0u8; 40];
        dib[0] = 40;
        dib[4] = 1;
        dib[8] = 1;
        dib[12] = 1;
        dib[14] = 24;
        dib.extend_from_slice(&[0, 0, 255, 0]);
        let body = [&[0u8; 17][..], &dib].concat();
        let p = decode_all(&Rec::at(&atom(0xF01F, 0x7A8, &body), 0).unwrap()).unwrap();
        assert_eq!(&p.data[..2], b"BM");
        assert_eq!(u32::from_le_bytes(p.data[10..14].try_into().unwrap()), 54);
        let img = image::load_from_memory_with_format(&p.data, image::ImageFormat::Bmp).unwrap().to_rgba8();
        assert_eq!(img.dimensions(), (1, 1));
        assert_eq!(img.get_pixel(0, 0).0, [255, 0, 0, 255]);
    }
}
