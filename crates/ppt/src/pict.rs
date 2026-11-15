//! Macintosh PICT pictures (`OfficeArtBlipPICT`): the bitmaps and QuickTime JPEGs inside them,
//! from the opcode list in "Inside Macintosh: Imaging With QuickDraw", Appendix A.
//!
//! A picture holding only raster content is drawn here: the six bitmap opcodes into a white canvas
//! the size of the picture frame (or of the extended header's `srcRect`, the space the opcodes of
//! a high-resolution picture use), or the first QuickTime-compressed JPEG as is. A picture that
//! also draws lines, shapes or text becomes an EMF (`pict_emf`).

use crate::blip::Picture;

/// Largest frame side, in pixels.
const MAX_SIDE: i64 = 16384;
/// Most pixels a frame may have.
const MAX_PIXELS: i64 = 64 << 20;
/// Bytes in front of the pixels of the BMP written: file header + `BITMAPINFOHEADER`.
const BMP_HEADER: usize = 54;

/// The picture a version 2 PICT (without its 512-byte file header) holds: a QuickTime JPEG as is,
/// an EMF when it draws lines, shapes or text, or else its bitmaps drawn into a BMP the size of the
/// picture's coordinate space (the frame, or an extended header's `srcRect`). `None` when it draws
/// nothing.
pub(crate) fn to_picture(pict: &[u8]) -> Option<Picture> {
    let mut r = Reader { b: pict, pos: 2 };
    let frame = r.rect()?;
    if r.u16()? != 0x0011 || r.u16()? != 0x02FF {
        return None;
    }
    let width = i64::from(frame.right) - i64::from(frame.left);
    let height = i64::from(frame.bottom) - i64::from(frame.top);
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) || width * height > MAX_PIXELS {
        return None;
    }
    let start = r.pos;
    let space = ext_src_rect(&r).unwrap_or(frame);
    // QuickTime writers put fallback drawing before the image. Inspect the opcode list first
    // so that drawing cannot hide a JPEG or replace an unsupported image's blank box.
    let mut scan = Reader { b: pict, pos: start };
    let mut non_jpeg_quicktime = false;
    while let Some(op) = next_op(&mut scan) {
        match op {
            0x00FF => break,
            0x8200 | 0x8201 => {
                let Some(data) = scan.u32().and_then(|n| scan.take(n as usize)) else { break };
                if let Some(jpeg) = find_jpeg(data) {
                    return Some(Picture { ext: "jpg", content_type: "image/jpeg", data: jpeg.to_vec() });
                }
                non_jpeg_quicktime = true;
            }
            _ => {
                if skip(&mut scan, op).is_none() {
                    break;
                }
            }
        }
    }
    if non_jpeg_quicktime {
        return crate::pict_emf::blank_box(space);
    }
    let mut canvas = Canvas::new(space)?;
    let mut tried_vector = false;
    while let Some(op) = next_op(&mut r) {
        match op {
            0x00FF => break,
            0x0090 | 0x0091 | 0x0098 | 0x0099 | 0x009A | 0x009B => {
                if bits(&mut r, op, &mut canvas).is_none() {
                    break;
                }
            }
            0x8200 | 0x8201 => {
                let Some(data) = r.u32().and_then(|n| r.take(n as usize)) else { break };
                if let Some(jpeg) = find_jpeg(data) {
                    return Some(Picture { ext: "jpg", content_type: "image/jpeg", data: jpeg.to_vec() });
                }
            }
            _ => {
                if !tried_vector && crate::pict_emf::draws(op) {
                    tried_vector = true;
                    if let Some(emf) = crate::pict_emf::to_emf(pict, space, start) {
                        return Some(emf);
                    }
                }
                if skip(&mut r, op).is_none() {
                    break;
                }
            }
        }
    }
    canvas.finish()
}

/// The `srcRect` of an extended version 2 header (`0x0C00`, version -2) at the reader's position:
/// the opcodes of such a picture are in that space (at hRes x vRes), and drawing maps it onto the
/// frame ("Inside Macintosh: Imaging With QuickDraw", Appendix A). `None` for any other header
/// (version -1 carries a fixed-point bounding box instead) or an empty `srcRect`. The reader is
/// not moved.
fn ext_src_rect(r: &Reader) -> Option<Rect> {
    let mut h = Reader { b: r.b, pos: r.pos };
    if h.u16()? != 0x0C00 || h.u16()? != 0xFFFE {
        return None;
    }
    h.take(10)?; // reserved, hRes, vRes
    let src = h.rect()?;
    (src.right > src.left && src.bottom > src.top).then_some(src)
}

/// The next opcode. Version 2 opcodes start on even offsets, so an odd position has a pad byte
/// first; some writers leave it out after odd-length data, so when the padded reading isn't a
/// plausible opcode and the unpadded one is, the unpadded one is taken.
pub(crate) fn next_op(r: &mut Reader) -> Option<u16> {
    if r.pos % 2 == 1 {
        let at = |i: usize| r.b.get(i).copied();
        let unpadded = u16::from_be_bytes([at(r.pos)?, at(r.pos + 1)?]);
        let padded = at(r.pos + 2).map(|lo| u16::from_be_bytes([at(r.pos + 1).unwrap_or(0), lo]));
        let plausible = |op: u16| op <= 0x00FF || matches!(op, 0x0C00 | 0x8200 | 0x8201);
        if !padded.is_some_and(plausible) && unpadded <= 0x00FF {
            r.pos += 2;
            return Some(unpadded);
        }
        r.pos += 1;
    }
    r.u16()
}

/// The JPEG inside a QuickTime opcode's data: from the first `FF D8 FF` through the last `FF D9`.
fn find_jpeg(data: &[u8]) -> Option<&[u8]> {
    let start = data.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF])?;
    let rest = data.get(start..)?;
    let end = rest.windows(2).rposition(|w| w == [0xFF, 0xD9]).map_or(rest.len(), |i| i + 2);
    rest.get(..end)
}

/// Skip the data of a non-bitmap opcode. `None` for an opcode whose length isn't known (or data
/// that runs past the end): the picture stops there.
pub(crate) fn skip(r: &mut Reader, op: u16) -> Option<()> {
    let n: usize = match op {
        0x0000
        | 0x0017..=0x0019
        | 0x001C
        | 0x001E
        | 0x0038..=0x003F
        | 0x0048..=0x004F
        | 0x0058..=0x005F
        | 0x0078..=0x007F
        | 0x0088..=0x008F
        | 0x00B0..=0x00CF
        | 0x8000..=0x80FF => 0,
        0x0004 => 1,
        0x0003 | 0x0005 | 0x0008 | 0x000D | 0x0011 | 0x0015 | 0x0016 | 0x0023 | 0x00A0 => 2,
        0x0006 | 0x0007 | 0x000B | 0x000C | 0x000E | 0x000F | 0x0021 | 0x0068..=0x006F => 4,
        0x001A | 0x001B | 0x001D | 0x001F | 0x0022 => 6,
        0x0002 | 0x0009 | 0x000A | 0x0010 | 0x0020 | 0x0030..=0x0037 | 0x0040..=0x0047 | 0x0050..=0x0057 => 8,
        0x0060..=0x0067 => 12,
        0x0012..=0x0014 => return skip_pix_pat(r),
        0x0C00 => 24,
        // Region / polygon: a size that counts itself.
        0x0001 | 0x0070..=0x0077 | 0x0080..=0x0087 => usize::from(r.u16()?).checked_sub(2)?,
        0x0024..=0x0027 | 0x002C..=0x002F | 0x009C..=0x009F | 0x00A2..=0x00AF => usize::from(r.u16()?),
        0x0028 => {
            r.take(4)?;
            usize::from(r.u8()?)
        }
        0x0029 | 0x002A => {
            r.take(1)?;
            usize::from(r.u8()?)
        }
        0x002B => {
            r.take(2)?;
            usize::from(r.u8()?)
        }
        0x00A1 => {
            r.u16()?;
            usize::from(r.u16()?)
        }
        0x00D0..=0x00FE | 0x8100..=0xFFFF => r.u32()? as usize,
        0x0100..=0x7FFF => usize::from(op >> 8) * 2,
        _ => return None,
    };
    r.take(n).map(|_| ())
}

/// Skip the PixPat data of BkPixPat, PnPixPat or FillPixPat (0x0012-0x0014). The pattern isn't
/// drawn. `None` for an unknown pattern type or data that runs past the end.
fn skip_pix_pat(r: &mut Reader) -> Option<()> {
    pix_pat(r).map(|_| ())
}

/// Read the PixPat data of BkPixPat, PnPixPat or FillPixPat (0x0012-0x0014) and return the colour
/// it paints as one solid RGB: a dither pattern's RGBColor, or the average of a full pattern's
/// pixels. The inner `None` when a full pattern's colour can't be worked out. The outer `None`
/// for an unknown pattern type or data that runs past the end.
pub(crate) fn pix_pat(r: &mut Reader) -> Option<Option<[u8; 3]>> {
    let pat_type = r.u16()?;
    r.take(8)?; // pat1Data: the 1-bit fallback, not used for colour
    match pat_type {
        // Dither pattern: an RGBColor ends it; the high byte of each component is the colour.
        2 => {
            let c = r.take(6)?;
            return Some(Some([*c.first()?, *c.get(2)?, *c.get(4)?]));
        }
        1 => {}
        _ => return None,
    }
    // PixMap without baseAddr.
    let row_bytes = usize::from(r.u16()? & 0x3FFF);
    let bounds = r.rect()?;
    let fields = r.take(36)?; // pmVersion through pmReserved
    let pixel_size = u16::from_be_bytes([*fields.get(18)?, *fields.get(19)?]);
    // ColorTable: entries of (value, red, green, blue), u16 each.
    r.take(6)?; // ctSeed, ctFlags
    let entries = usize::from(r.u16()?) + 1;
    let raw = r.take(entries.checked_mul(8)?)?;
    let table: Vec<[u8; 3]> = raw.as_chunks::<8>().0.iter().map(|e| [e[2], e[4], e[6]]).collect();
    // Pixel data.
    let rows = i64::from(bounds.bottom) - i64::from(bounds.top);
    if rows < 0 {
        return None;
    }
    let mut avg = PixAverage::new(pixel_size, i64::from(bounds.right) - i64::from(bounds.left), row_bytes);
    let mut buf = vec![];
    for _ in 0..rows {
        let n = if row_bytes < 8 {
            row_bytes
        } else if row_bytes <= 250 {
            usize::from(r.u8()?)
        } else {
            usize::from(r.u16()?)
        };
        let data = r.take(n)?;
        let row = if row_bytes < 8 { Some(data) } else { unpack_bits(data, row_bytes, false, &mut buf).map(|()| buf.as_slice()) };
        avg.row(row, &table);
    }
    Some(avg.color())
}

/// The running average colour of an indexed pattern's pixels.
struct PixAverage {
    /// Bits per pixel: 1, 2, 4 or 8, else the colour is unknown.
    bits: usize,
    /// Pixels in a row.
    w: usize,
    sum: [u64; 3],
    count: u64,
    ok: bool,
}

impl PixAverage {
    fn new(pixel_size: u16, w: i64, row_bytes: usize) -> Self {
        let bits = usize::from(pixel_size);
        let ok = matches!(bits, 1 | 2 | 4 | 8) && w > 0;
        let max = row_bytes.saturating_mul(8) / bits.max(1);
        let w = usize::try_from(w).unwrap_or(0).min(max);
        PixAverage { bits, w, sum: [0; 3], count: 0, ok }
    }

    fn row(&mut self, row: Option<&[u8]>, table: &[[u8; 3]]) {
        let Some(row) = row.filter(|_| self.ok) else {
            self.ok = false;
            return;
        };
        let per_byte = 8 / self.bits;
        let mask = (1u16 << self.bits) - 1;
        for x in 0..self.w {
            let Some(&byte) = row.get(x / per_byte) else {
                self.ok = false;
                return;
            };
            let shift = 8 - self.bits * (x % per_byte + 1);
            let index = usize::from((u16::from(byte) >> shift) & mask);
            let Some(c) = table.get(index) else {
                self.ok = false;
                return;
            };
            for (s, v) in self.sum.iter_mut().zip(c) {
                *s += u64::from(*v);
            }
            self.count += 1;
        }
    }

    fn color(&self) -> Option<[u8; 3]> {
        if !self.ok || self.count == 0 {
            return None;
        }
        let [r, g, b] = self.sum.map(|s| u8::try_from((s + self.count / 2) / self.count).unwrap_or(u8::MAX));
        Some([r, g, b])
    }
}

/// Read one bitmap opcode and draw it. `None` when it can't be read: the picture stops there.
fn bits(r: &mut Reader, op: u16, canvas: &mut Canvas) -> Option<()> {
    let head = bits_head(r, op)?;
    let mut blit = Blit::new(head.src, head.dst, canvas);
    let left = i64::from(head.bounds.left);
    head.rows(r, |by, rgb| blit.row(by, left, rgb, canvas))
}

/// A bitmap opcode read up to its pixel data: how the rows are stored and where they go.
pub(crate) struct BitsHead {
    pm: PixMap,
    is_pixmap: bool,
    row_bytes: usize,
    table: Vec<[u8; 3]>,
    /// Rows in the pixel data.
    rows: i64,
    /// Pixels in a row.
    w: usize,
    pub(crate) bounds: Rect,
    pub(crate) src: Rect,
    pub(crate) dst: Rect,
}

/// Read a bitmap opcode's PixMap or BitMap, colour table, rectangles, mode and mask region.
pub(crate) fn bits_head(r: &mut Reader, op: u16) -> Option<BitsHead> {
    let direct = matches!(op, 0x009A | 0x009B);
    if direct {
        r.u32()?; // baseAddr
    }
    let raw_row_bytes = r.u16()?;
    let row_bytes = usize::from(raw_row_bytes & 0x3FFF);
    let bounds = r.rect()?;
    let is_pixmap = direct || raw_row_bytes & 0x8000 != 0;
    let mut pm = PixMap { pack_type: 0, pixel_size: 1, cmp_count: 1 };
    let mut table: Vec<[u8; 3]> = vec![];
    if is_pixmap {
        r.u16()?; // pmVersion
        pm.pack_type = r.u16()?;
        r.take(12)?; // packSize, hRes, vRes
        r.u16()?; // pixelType
        pm.pixel_size = r.u16()?;
        pm.cmp_count = r.u16()?;
        r.take(14)?; // cmpSize, planeBytes, pmTable, pmReserved
        let indexed = matches!(pm.pixel_size, 1 | 2 | 4 | 8);
        if direct == indexed {
            return None;
        }
        if indexed {
            r.u32()?; // ctSeed
            r.u16()?; // ctFlags
            let entries = usize::from(r.u16()?) + 1;
            let raw = r.take(entries.checked_mul(8)?)?;
            // Entries of (value, red, green, blue), u16 each; the high bytes are the colour.
            table = raw.as_chunks::<8>().0.iter().map(|e| [e[2], e[4], e[6]]).collect();
        }
    }
    let src = r.rect()?;
    let dst = r.rect()?;
    r.u16()?; // mode
    if matches!(op, 0x0091 | 0x0099 | 0x009B) {
        let size = usize::from(r.u16()?);
        r.take(size.checked_sub(2)?)?;
    }
    let rows = i64::from(bounds.bottom) - i64::from(bounds.top);
    let w = i64::from(bounds.right) - i64::from(bounds.left);
    if rows < 0 || w <= 0 {
        return None;
    }
    Some(BitsHead { pm, is_pixmap, row_bytes, table, rows, w: w as usize, bounds, src, dst })
}

impl BitsHead {
    /// Read the pixel rows, handing each to `f` with its y in bounds coordinates. `None` when a
    /// row can't be read.
    pub(crate) fn rows(&self, r: &mut Reader, mut f: impl FnMut(i64, &[[u8; 3]])) -> Option<()> {
        let mut packed: Vec<u8> = vec![];
        let mut rgb: Vec<[u8; 3]> = vec![[255; 3]; self.w];
        for row in 0..self.rows {
            read_row(r, &self.pm, self.is_pixmap, self.row_bytes, self.w, &mut packed)?;
            to_rgb(&packed, &self.pm, self.is_pixmap, self.row_bytes, &self.table, &mut rgb)?;
            f(i64::from(self.bounds.top) + row, &rgb);
        }
        Some(())
    }
}

/// The PixMap fields that say how pixels are stored.
struct PixMap {
    pack_type: u16,
    pixel_size: u16,
    cmp_count: u16,
}

/// One row of pixel data, unpacked: `rowBytes` bytes, or for packed 32-bit rows `w * 3` bytes
/// (packType 2) or `cmpCount * w` component planes (packType 4).
fn read_row(r: &mut Reader, pm: &PixMap, is_pixmap: bool, row_bytes: usize, w: usize, buf: &mut Vec<u8>) -> Option<()> {
    let mut copy = |raw: Option<&[u8]>| {
        buf.clear();
        buf.extend_from_slice(raw?);
        Some(())
    };
    if row_bytes < 8 {
        return copy(r.take(row_bytes));
    }
    let size = if is_pixmap { pm.pixel_size } else { 1 };
    let (target, words) = match (size, pm.pack_type) {
        (32, 1) | (16, 1) => return copy(r.take(row_bytes)),
        (32, 2) => return copy(r.take(w.checked_mul(3)?)),
        (32, 0 | 4) => (w.checked_mul(usize::from(pm.cmp_count))?, false),
        (32, _) => return None,
        (16, 0 | 3) => (row_bytes, true),
        (16, _) => return None,
        _ => (row_bytes, false),
    };
    let count = if row_bytes <= 250 { usize::from(r.u8()?) } else { usize::from(r.u16()?) };
    let packed = r.take(count)?;
    unpack_bits(packed, target, words, buf)
}

/// PackBits (exactly `target` bytes out), on bytes or on 16-bit words.
fn unpack_bits(mut src: &[u8], target: usize, words: bool, out: &mut Vec<u8>) -> Option<()> {
    out.clear();
    let unit = if words { 2 } else { 1 };
    while let Some((&n, rest)) = src.split_first() {
        src = rest;
        let n = n as i8;
        if n == -128 {
            continue;
        }
        if n >= 0 {
            let len = (n as usize + 1) * unit;
            let lit = src.get(..len)?;
            src = src.get(len..)?;
            if out.len() + len > target {
                return None;
            }
            out.extend_from_slice(lit);
        } else {
            let times = 1 + usize::from(n.unsigned_abs());
            let item = src.get(..unit)?;
            src = src.get(unit..)?;
            if out.len() + times * unit > target {
                return None;
            }
            for _ in 0..times {
                out.extend_from_slice(item);
            }
        }
    }
    (out.len() == target).then_some(())
}

/// Turn one unpacked row into `rgb.len()` colours.
fn to_rgb(line: &[u8], pm: &PixMap, is_pixmap: bool, row_bytes: usize, table: &[[u8; 3]], rgb: &mut [[u8; 3]]) -> Option<()> {
    let w = rgb.len();
    if !is_pixmap {
        for (x, px) in rgb.iter_mut().enumerate() {
            let byte = *line.get(x / 8)?;
            *px = if byte >> (7 - x % 8) & 1 == 1 { [0; 3] } else { [255; 3] };
        }
        return Some(());
    }
    match pm.pixel_size {
        s @ (1 | 2 | 4 | 8) => {
            let s = usize::from(s);
            let per_byte = 8 / s;
            let mask = (1u16 << s) - 1;
            for (x, px) in rgb.iter_mut().enumerate() {
                let byte = u16::from(*line.get(x / per_byte)?);
                let shift = 8 - s * (x % per_byte + 1);
                let v = usize::from(byte >> shift & mask);
                *px = table.get(v).copied().unwrap_or([0; 3]);
            }
        }
        16 => {
            let five = |c: u16| -> u8 {
                let c = (c & 0x1F) as u8;
                (c << 3) | (c >> 2)
            };
            for (x, px) in rgb.iter_mut().enumerate() {
                let hi = *line.get(x * 2)?;
                let lo = *line.get(x * 2 + 1)?;
                let v = u16::from_be_bytes([hi, lo]);
                *px = [five(v >> 10), five(v >> 5), five(v)];
            }
        }
        32 => {
            let planar = !(row_bytes < 8 || matches!(pm.pack_type, 1 | 2));
            if planar {
                let first = usize::from(pm.cmp_count).checked_sub(3)?.checked_mul(w)?;
                for (x, px) in rgb.iter_mut().enumerate() {
                    let at = first + x;
                    *px = [*line.get(at)?, *line.get(at + w)?, *line.get(at + 2 * w)?];
                }
            } else {
                let (step, skip) = if row_bytes >= 8 && pm.pack_type == 2 { (3, 0) } else { (4, 1) };
                for (x, px) in rgb.iter_mut().enumerate() {
                    let at = x * step + skip;
                    *px = [*line.get(at)?, *line.get(at + 1)?, *line.get(at + 2)?];
                }
            }
        }
        _ => return None,
    }
    Some(())
}

/// Copies source rows (in bounds coordinates) from `src` onto `dst` (canvas pixels), nearest
/// neighbour, clipped to the canvas.
struct Blit {
    src: Rect,
    /// Destination `[left, top, right, bottom]` in canvas pixels.
    dst: [i64; 4],
    /// The next destination row not yet drawn.
    next_dy: i64,
    /// Destination columns on the canvas: `[from, to)`.
    cols: (i64, i64),
}

impl Blit {
    fn new(src: Rect, dst: Rect, canvas: &Canvas) -> Self {
        let (dl, dt) = canvas.to_pixel(dst.left, dst.top);
        let (dr, db) = canvas.to_pixel(dst.right, dst.bottom);
        let from = dl.max(0);
        let to = dr.min(canvas.w as i64);
        Blit { src, dst: [dl, dt, dr, db], next_dy: dt.max(0), cols: (from, to) }
    }

    fn row(&mut self, by: i64, bounds_left: i64, rgb: &[[u8; 3]], canvas: &mut Canvas) {
        let (st, sl) = (i64::from(self.src.top), i64::from(self.src.left));
        let sh = i64::from(self.src.bottom) - st;
        let sw = i64::from(self.src.right) - sl;
        let [dl, dt, dr, db] = self.dst;
        let dh = db - dt;
        let dw = dr - dl;
        if sh <= 0 || sw <= 0 || dh <= 0 || dw <= 0 {
            return;
        }
        let db = db.min(canvas.h as i64);
        while self.next_dy < db {
            let sy = st + (self.next_dy - dt) * sh / dh;
            if sy > by {
                break;
            }
            if sy == by {
                let dy = self.next_dy;
                for dx in self.cols.0..self.cols.1 {
                    let sx = sl + (dx - dl) * sw / dw - bounds_left;
                    if let Some(&px) = usize::try_from(sx).ok().and_then(|i| rgb.get(i)) {
                        canvas.put(dx, dy, px);
                    }
                }
            }
            self.next_dy += 1;
        }
    }
}

/// The pixels of the picture's coordinate space (the frame, or the extended header's `srcRect`),
/// kept as the BMP they will be written as; allocated (white) on the first bitmap drawn. A space
/// larger than [`MAX_SIDE`] / [`MAX_PIXELS`] is scaled down uniformly to fit.
struct Canvas {
    space: Rect,
    w: usize,
    h: usize,
    bmp: Option<Vec<u8>>,
}

impl Canvas {
    /// A canvas for `space`. `None` when the space is empty.
    fn new(space: Rect) -> Option<Self> {
        let sw = i64::from(space.right) - i64::from(space.left);
        let sh = i64::from(space.bottom) - i64::from(space.top);
        if sw < 1 || sh < 1 {
            return None;
        }
        let (mut w, mut h) = (sw, sh);
        if w > MAX_SIDE || h > MAX_SIDE || w * h > MAX_PIXELS {
            let by_side = MAX_SIDE as f64 / sw.max(sh) as f64;
            let by_area = (MAX_PIXELS as f64 / (sw as f64 * sh as f64)).sqrt();
            let scale = by_side.min(by_area);
            w = ((sw as f64 * scale) as i64).clamp(1, MAX_SIDE);
            h = ((sh as f64 * scale) as i64).clamp(1, MAX_SIDE);
        }
        Some(Canvas { space, w: usize::try_from(w).ok()?, h: usize::try_from(h).ok()?, bmp: None })
    }

    /// The canvas pixel at picture coordinates (`x`, `y`), possibly outside the canvas.
    fn to_pixel(&self, x: i16, y: i16) -> (i64, i64) {
        let sw = i64::from(self.space.right) - i64::from(self.space.left);
        let sh = i64::from(self.space.bottom) - i64::from(self.space.top);
        let px = (i64::from(x) - i64::from(self.space.left)) * self.w as i64;
        let py = (i64::from(y) - i64::from(self.space.top)) * self.h as i64;
        (px.div_euclid(sw.max(1)), py.div_euclid(sh.max(1)))
    }

    fn stride(&self) -> usize {
        (self.w * 3 + 3) & !3
    }

    /// Set the canvas pixel (`x`, `y`); outside the canvas does nothing.
    fn put(&mut self, x: i64, y: i64, rgb: [u8; 3]) {
        let (Ok(cx), Ok(cy)) = (usize::try_from(x), usize::try_from(y)) else { return };
        if cx >= self.w || cy >= self.h {
            return;
        }
        let (stride, h) = (self.stride(), self.h);
        let bmp = self.bmp.get_or_insert_with(|| {
            let mut v = vec![0xFF; BMP_HEADER + stride * h];
            write_header(&mut v, self.w, h);
            v
        });
        let at = BMP_HEADER + (h - 1 - cy) * stride + cx * 3;
        if let Some(p) = bmp.get_mut(at..at + 3) {
            p.copy_from_slice(&[rgb[2], rgb[1], rgb[0]]);
        }
    }

    fn finish(self) -> Option<Picture> {
        self.bmp.map(|data| Picture { ext: "bmp", content_type: "image/bmp", data })
    }
}

/// The 14-byte file header and 40-byte `BITMAPINFOHEADER` of a 24-bit bottom-up BMP.
fn write_header(v: &mut [u8], w: usize, h: usize) {
    let total = u32::try_from(v.len()).unwrap_or(u32::MAX);
    let image = total.saturating_sub(BMP_HEADER as u32);
    let mut head = Vec::with_capacity(BMP_HEADER);
    head.extend_from_slice(b"BM");
    head.extend_from_slice(&total.to_le_bytes());
    head.extend_from_slice(&[0; 4]);
    head.extend_from_slice(&(BMP_HEADER as u32).to_le_bytes());
    head.extend_from_slice(&40u32.to_le_bytes());
    head.extend_from_slice(&i32::try_from(w).unwrap_or(0).to_le_bytes());
    head.extend_from_slice(&i32::try_from(h).unwrap_or(0).to_le_bytes());
    head.extend_from_slice(&1u16.to_le_bytes()); // planes
    head.extend_from_slice(&24u16.to_le_bytes());
    head.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    head.extend_from_slice(&image.to_le_bytes());
    head.extend_from_slice(&2835u32.to_le_bytes()); // 72 dpi
    head.extend_from_slice(&2835u32.to_le_bytes());
    head.extend_from_slice(&[0; 8]); // colours used, important
    if let Some(dst) = v.get_mut(..BMP_HEADER) {
        dst.copy_from_slice(&head);
    }
}

/// A QuickDraw rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) top: i16,
    pub(crate) left: i16,
    pub(crate) bottom: i16,
    pub(crate) right: i16,
}

/// Big-endian reads, every one bounds-checked.
pub(crate) struct Reader<'a> {
    pub(crate) b: &'a [u8],
    pub(crate) pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let s = self.b.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }
    pub(crate) fn u8(&mut self) -> Option<u8> {
        self.take(1)?.first().copied()
    }
    pub(crate) fn u16(&mut self) -> Option<u16> {
        let s = self.take(2)?;
        Some(u16::from_be_bytes([*s.first()?, *s.get(1)?]))
    }
    pub(crate) fn i16(&mut self) -> Option<i16> {
        self.u16().map(|x| x as i16)
    }
    pub(crate) fn u32(&mut self) -> Option<u32> {
        let s = self.take(4)?;
        Some(u32::from_be_bytes([*s.first()?, *s.get(1)?, *s.get(2)?, *s.get(3)?]))
    }
    pub(crate) fn rect(&mut self) -> Option<Rect> {
        let v = |x: u16| x as i16;
        Some(Rect { top: v(self.u16()?), left: v(self.u16()?), bottom: v(self.u16()?), right: v(self.u16()?) })
    }
}

#[cfg(test)]
#[path = "tests_pict.rs"]
mod tests;

#[cfg(test)]
#[path = "tests_pict_ext_scale.rs"]
mod tests_ext_scale;
