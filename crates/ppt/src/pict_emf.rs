//! Macintosh PICT pictures drawn with QuickDraw lines, shapes and text, written as an Enhanced
//! Metafile. Opcodes follow "Inside Macintosh: Imaging With QuickDraw", Appendix A; records follow
//! [MS-EMF].
//!
//! EMF logical units are PICT pixels from the picture frame's top-left corner (`MM_TEXT`); the
//! header gives the frame at 72 dpi. Bitmaps in the picture become `EMR_STRETCHDIBITS` at their
//! destination rectangle. An opcode that can't be read or isn't known stops the translation and
//! keeps what was drawn so far.

use std::collections::HashMap;

use crate::blip::Picture;
use crate::pict::{self, Reader, Rect};

/// Most bytes an EMF written here may have.
const MAX_EMF_BYTES: usize = 64 << 20;
/// Most records an EMF written here may have.
const MAX_RECORDS: u32 = 1 << 20;
/// Font names a picture may define with `FontName`.
const MAX_FONT_NAMES: usize = 256;
/// Largest pen side, in pixels.
const MAX_PEN: i32 = 1000;

/// `EMR_HEADER` with the extension 2 fields (`cbPixelFormat` … `szlMicrometers`).
const HEADER_SIZE: usize = 108;
const EOF_SIZE: usize = 20;

const EMR_HEADER: u32 = 1;
const EMR_POLYGON: u32 = 3;
const EMR_POLYLINE: u32 = 4;
const EMR_EOF: u32 = 14;
const EMR_SETMAPMODE: u32 = 17;
const EMR_SETBKMODE: u32 = 18;
const EMR_SETTEXTALIGN: u32 = 22;
const EMR_SETTEXTCOLOR: u32 = 24;
const EMR_MOVETOEX: u32 = 27;
const EMR_INTERSECTCLIPRECT: u32 = 30;
const EMR_SAVEDC: u32 = 33;
const EMR_RESTOREDC: u32 = 34;
const EMR_SELECTOBJECT: u32 = 37;
const EMR_CREATEPEN: u32 = 38;
const EMR_CREATEBRUSHINDIRECT: u32 = 39;
const EMR_DELETEOBJECT: u32 = 40;
const EMR_ELLIPSE: u32 = 42;
const EMR_RECTANGLE: u32 = 43;
const EMR_ROUNDRECT: u32 = 44;
const EMR_ARC: u32 = 45;
const EMR_PIE: u32 = 47;
const EMR_LINETO: u32 = 54;
const EMR_STRETCHDIBITS: u32 = 81;
const EMR_EXTCREATEFONTINDIRECTW: u32 = 82;
const EMR_EXTTEXTOUTW: u32 = 84;
const EMR_POLYGON16: u32 = 86;
const EMR_POLYLINE16: u32 = 87;

const MM_TEXT: i32 = 1;
const TRANSPARENT: i32 = 1;
const TA_BASELINE: i32 = 24;
const GM_COMPATIBLE: i32 = 1;
const PS_SOLID: i32 = 0;
const PS_NULL: i32 = 5;
const BS_SOLID: i32 = 0;
const BS_NULL: i32 = 1;
const SRCCOPY: i32 = 0x00CC_0020;
const SYMBOL_CHARSET: u8 = 2;
/// Stock objects selected while one of ours is deleted: `WHITE_BRUSH`, `BLACK_PEN`, `SYSTEM_FONT`.
const STOCK_BRUSH: u32 = 0x8000_0000;
const STOCK_PEN: u32 = 0x8000_0007;
const STOCK_FONT: u32 = 0x8000_000D;

/// COLORREF (0x00BBGGRR) of black and white.
const BLACK: u32 = 0;
const WHITE: u32 = 0x00FF_FFFF;

/// True for an opcode that draws a line, shape or text: a picture with one becomes an EMF.
pub(crate) fn draws(op: u16) -> bool {
    match op {
        0x0020..=0x0023 | 0x0028..=0x002B => true,
        0x0030..=0x006F => op & 7 <= 4,
        0x0070..=0x0074 => true,
        _ => false,
    }
}

/// The EMF for a version 2 PICT whose opcodes start at `start`, drawn in `frame`: the picture's
/// coordinate space (its frame, or an extended header's `srcRect`). `None` when nothing could be
/// drawn.
pub(crate) fn to_emf(pict: &[u8], frame: Rect, start: usize) -> Option<Picture> {
    let mut r = Reader { b: pict, pos: start };
    let mut qd = Qd::new(frame);
    qd.begin()?;
    while let Some(op) = pict::next_op(&mut r) {
        if op == 0x00FF || qd.op(&mut r, op).is_none() {
            break;
        }
    }
    if qd.drawn == 0 {
        return None;
    }
    let data = qd.finish();
    Some(Picture { ext: "emf", content_type: "image/x-emf", data })
}

/// Unsupported QuickTime picture: an opaque white frame with a black cosmetic hairline.
/// Use the same coordinate space and header as vector PICTs, without their fallback drawing.
pub(crate) fn blank_box(space: Rect) -> Option<Picture> {
    let mut qd = Qd::new(space);
    let (w, h) = qd.size();
    if w <= 0 || h <= 0 {
        return None;
    }
    qd.begin()?;
    qd.select(Obj::Brush(Some(WHITE)))?;
    qd.select(Obj::Pen(Some((BLACK, 0))))?;
    qd.out.ints(EMR_RECTANGLE, &[0, 0, w, h])?;
    Some(Picture { ext: "emf", content_type: "image/x-emf", data: qd.finish() })
}

/// An EMF being written: a header placeholder, then the records.
struct Emf {
    buf: Vec<u8>,
    records: u32,
}

impl Emf {
    fn new() -> Self {
        Emf { buf: vec![0; HEADER_SIZE], records: 1 }
    }

    /// Bytes still free for records, keeping room for `EMR_EOF`.
    fn room(&self) -> usize {
        MAX_EMF_BYTES.saturating_sub(self.buf.len()).saturating_sub(EOF_SIZE)
    }

    /// Append a record. `None` past the size or record cap.
    fn rec(&mut self, kind: u32, body: &[u8]) -> Option<()> {
        let size = body.len().checked_add(8 + 3)? & !3;
        if self.records >= MAX_RECORDS || size > self.room() {
            return None;
        }
        self.buf.extend_from_slice(&kind.to_le_bytes());
        self.buf.extend_from_slice(&u32::try_from(size).ok()?.to_le_bytes());
        self.buf.extend_from_slice(body);
        self.buf.resize(self.buf.len() + (size - 8 - body.len()), 0);
        self.records += 1;
        Some(())
    }

    fn ints(&mut self, kind: u32, xs: &[i32]) -> Option<()> {
        self.rec(kind, &ints(xs))
    }

    /// The finished file for a `w` x `h` pixel frame: `EMR_EOF`, then the header filled in.
    fn finish(mut self, w: i32, h: i32) -> Vec<u8> {
        let eof = ints(&[EMR_EOF as i32, EOF_SIZE as i32, 0, 16, EOF_SIZE as i32]);
        self.buf.extend_from_slice(&eof);
        self.records = self.records.saturating_add(1);
        // 72 dpi: a pixel is 2540 / 72 hundredths of a millimetre. The reference device is 1440
        // pixels on 508 mm, also 72 dpi.
        let hmm = |px: i32| ((i64::from(px) * 2540 + 36) / 72) as i32;
        let total = u32::try_from(self.buf.len()).unwrap_or(u32::MAX);
        let mut head = ints(&[EMR_HEADER as i32, HEADER_SIZE as i32, 0, 0, w - 1, h - 1, 0, 0, hmm(w), hmm(h)]);
        head.extend_from_slice(&0x464D_4520u32.to_le_bytes()); // " EMF"
        head.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        head.extend_from_slice(&total.to_le_bytes());
        head.extend_from_slice(&self.records.to_le_bytes());
        head.extend_from_slice(&4u16.to_le_bytes()); // handles: the three slots and index 0
        head.extend_from_slice(&0u16.to_le_bytes());
        head.extend_from_slice(&ints(&[0, 0, 0, 1440, 1440, 508, 508, 0, 0, 0, 508_000, 508_000]));
        if let Some(dst) = self.buf.get_mut(..HEADER_SIZE) {
            dst.copy_from_slice(&head);
        }
        self.buf
    }
}

fn ints(xs: &[i32]) -> Vec<u8> {
    xs.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A GDI object the EMF selects. Each kind lives in its own object slot.
#[derive(Clone, PartialEq)]
enum Obj {
    /// Colour and width; `None` is the null pen.
    Pen(Option<(u32, i32)>),
    /// Colour; `None` is the null brush.
    Brush(Option<u32>),
    Font(FontDesc),
}

#[derive(Clone, PartialEq)]
struct FontDesc {
    name: String,
    height: i32,
    weight: i32,
    italic: bool,
    underline: bool,
    charset: u8,
    /// Baseline angle, tenths of a degree counter-clockwise (LogFont escapement and orientation).
    escapement: i32,
}

impl Obj {
    /// Slot index (0-based; the object index is one more) and the stock object that stands in
    /// while the slot's object is replaced.
    fn slot(&self) -> (usize, u32) {
        match self {
            Obj::Pen(_) => (0, STOCK_PEN),
            Obj::Brush(_) => (1, STOCK_BRUSH),
            Obj::Font(_) => (2, STOCK_FONT),
        }
    }

    /// The record that creates this object at index `ih`.
    fn create(&self, ih: u32) -> (u32, Vec<u8>) {
        let mut body = ih.to_le_bytes().to_vec();
        match self {
            Obj::Pen(p) => {
                let (style, (color, width)) = p.map_or((PS_NULL, (BLACK, 0)), |p| (PS_SOLID, p));
                body.extend_from_slice(&ints(&[style, width, 0, color as i32]));
                (EMR_CREATEPEN, body)
            }
            Obj::Brush(b) => {
                let (style, color) = b.map_or((BS_NULL, BLACK), |c| (BS_SOLID, c));
                body.extend_from_slice(&ints(&[style, color as i32, 0]));
                (EMR_CREATEBRUSHINDIRECT, body)
            }
            Obj::Font(f) => {
                // LogFont: height, width, escapement, orientation, weight, then eight bytes of
                // flags, then a 32-character face name.
                body.extend_from_slice(&ints(&[-f.height, 0, f.escapement, f.escapement, f.weight]));
                body.extend_from_slice(&[u8::from(f.italic), u8::from(f.underline), 0, f.charset, 0, 0, 0, 0]);
                let mut face: Vec<u16> = f.name.encode_utf16().take(31).collect();
                face.resize(32, 0);
                body.extend(face.iter().flat_map(|u| u.to_le_bytes()));
                (EMR_EXTCREATEFONTINDIRECTW, body)
            }
        }
    }
}

/// How a shape opcode draws: its outline with the pen, or filled with a colour.
#[derive(Clone, Copy)]
enum Verb {
    Frame,
    Fill(u32),
}

#[derive(Clone, Copy)]
enum Shape {
    Rect,
    RRect,
    Oval,
    /// Start angle and arc angle, degrees clockwise from 12 o'clock.
    Arc(i16, i16),
}

/// QuickDraw state and the EMF it is drawn into.
struct Qd {
    out: Emf,
    frame: Rect,
    fg: u32,
    bg: u32,
    /// Pen width and height.
    pen: (i32, i32),
    /// The pen pattern is all background (`PnPat` of zeros).
    pen_bg: bool,
    /// The solid colour of a colour pen, fill or background pattern (PnPixPat, FillPixPat,
    /// BkPixPat). QuickDraw paints a PixPat in its own colours, so these win over `fg` / `bg`
    /// until a classic pattern replaces them.
    pen_pix: Option<u32>,
    fill_pix: Option<u32>,
    bk_pix: Option<u32>,
    /// Pen location, frame coordinates.
    loc: (i32, i32),
    /// Where the last text was drawn, frame coordinates.
    text_loc: (i32, i32),
    last_rect: Option<Rect>,
    /// Corner oval width and height for rounded rectangles.
    oval: (i32, i32),
    font_id: u16,
    font_names: HashMap<u16, String>,
    face: u8,
    size: u16,
    /// Vertical text ratio: numerator, denominator.
    ratio: (i32, i32),
    made: [Option<Obj>; 3],
    selected: [bool; 3],
    text_color: Option<u32>,
    clip_saved: bool,
    /// The clip rectangle in force while `clip_saved`.
    clip_rect: [i32; 4],
    /// Rotated text from a TextBegin picture comment, until TextEnd.
    rot: Option<TextRot>,
    /// Drawing records written.
    drawn: usize,
}

impl Qd {
    fn new(frame: Rect) -> Self {
        Qd {
            out: Emf::new(),
            frame,
            fg: BLACK,
            bg: WHITE,
            pen: (1, 1),
            pen_bg: false,
            pen_pix: None,
            fill_pix: None,
            bk_pix: None,
            loc: (0, 0),
            text_loc: (0, 0),
            last_rect: None,
            oval: (0, 0),
            font_id: 0,
            font_names: HashMap::new(),
            face: 0,
            size: 0,
            ratio: (1, 1),
            made: [None, None, None],
            selected: [false; 3],
            text_color: None,
            clip_saved: false,
            clip_rect: [0; 4],
            rot: None,
            drawn: 0,
        }
    }

    fn begin(&mut self) -> Option<()> {
        self.out.ints(EMR_SETMAPMODE, &[MM_TEXT])?;
        self.out.ints(EMR_SETBKMODE, &[TRANSPARENT])?;
        self.out.ints(EMR_SETTEXTALIGN, &[TA_BASELINE])
    }

    fn size(&self) -> (i32, i32) {
        let f = self.frame;
        (i32::from(f.right) - i32::from(f.left), i32::from(f.bottom) - i32::from(f.top))
    }

    fn finish(mut self) -> Vec<u8> {
        if self.clip_saved {
            let _ = self.out.ints(EMR_RESTOREDC, &[-1]);
        }
        let (w, h) = self.size();
        self.out.finish(w, h)
    }

    /// Translate one opcode. `None` stops the picture.
    fn op(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        match op {
            0x0001 => self.clip(r),
            0x0003 => r.u16().map(|id| self.font_id = id),
            0x0004 => r.u8().map(|face| self.face = face),
            0x0007 => self.point_pair(r).map(|(h, v)| self.pen = (h.clamp(0, MAX_PEN), v.clamp(0, MAX_PEN))),
            0x0002 => r.take(8).map(|_| self.bk_pix = None),
            0x0009 => r.take(8).map(|pat| {
                self.pen_bg = pat.iter().all(|&b| b == 0);
                self.pen_pix = None;
            }),
            0x000A => r.take(8).map(|_| self.fill_pix = None),
            0x000B => self.point_pair(r).map(|(h, v)| self.oval = (h, v)),
            0x000D => r.u16().map(|size| self.size = size),
            0x000E | 0x000F => self.classic_color(r, op),
            0x0010 => self.text_ratio(r),
            0x0012..=0x0014 => self.pix_pat(r, op),
            0x001A | 0x001B => self.rgb_color(r, op),
            0x0020..=0x0023 => self.line(r, op),
            0x0028..=0x002B => self.text_op(r, op),
            0x002C => self.font_name(r),
            0x0030..=0x006F if op & 7 <= 4 => self.shape_op(r, op),
            0x0070..=0x0074 => self.poly(r, op),
            0x0090 | 0x0091 | 0x0098..=0x009B => self.bits(r, op),
            0x00A0 => r.u16().map(|kind| self.comment(kind, &[])),
            0x00A1 => {
                let kind = r.u16()?;
                let len = usize::from(r.u16()?);
                let data = r.take(len)?;
                self.comment(kind, data);
                Some(())
            }
            _ => pict::skip(r, op),
        }
    }

    /// A QuickDraw point (v, h) as (h, v), not moved to the frame.
    fn point_pair(&self, r: &mut Reader) -> Option<(i32, i32)> {
        let v = i32::from(r.i16()?);
        let h = i32::from(r.i16()?);
        Some((h, v))
    }

    /// A QuickDraw point as frame coordinates (x, y).
    fn point(&self, r: &mut Reader) -> Option<(i32, i32)> {
        let (h, v) = self.point_pair(r)?;
        Some((h - i32::from(self.frame.left), v - i32::from(self.frame.top)))
    }

    /// A QuickDraw rectangle as frame coordinates `[left, top, right, bottom]`.
    fn rect(&self, q: Rect) -> [i32; 4] {
        let (x, y) = (i32::from(self.frame.left), i32::from(self.frame.top));
        [i32::from(q.left) - x, i32::from(q.top) - y, i32::from(q.right) - x, i32::from(q.bottom) - y]
    }

    /// BkPixPat, PnPixPat, FillPixPat: the pattern's colour, drawn solid.
    fn pix_pat(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let c = pict::pix_pat(r)?.map(|[red, green, blue]| u32::from(red) | u32::from(green) << 8 | u32::from(blue) << 16);
        match op {
            0x0012 => self.bk_pix = c,
            0x0013 => self.pen_pix = c,
            _ => self.fill_pix = c,
        }
        Some(())
    }

    fn rgb_color(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let (red, green, blue) = (r.u16()?, r.u16()?, r.u16()?);
        let c = u32::from(red >> 8) | u32::from(green >> 8) << 8 | u32::from(blue >> 8) << 16;
        if op == 0x001A {
            self.fg = c
        } else {
            self.bg = c
        }
        Some(())
    }

    /// `FgColor` / `BkColor`: one of the eight classic QuickDraw colour constants.
    fn classic_color(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let c = match r.u32()? {
            33 => BLACK,
            30 => WHITE,
            205 => 0x0000_00FF,
            341 => 0x0000_FF00,
            409 => 0x00FF_0000,
            273 => 0x00FF_FF00,
            137 => 0x00FF_00FF,
            69 => 0x0000_FFFF,
            _ => return Some(()),
        };
        if op == 0x000E {
            self.fg = c
        } else {
            self.bg = c
        }
        Some(())
    }

    fn text_ratio(&mut self, r: &mut Reader) -> Option<()> {
        let (_, num) = self.point_pair(r)?;
        let (_, den) = self.point_pair(r)?;
        if num > 0 && den > 0 {
            self.ratio = (num, den);
        }
        Some(())
    }

    /// `FontName`: data length, the font id, then a Pascal string.
    fn font_name(&mut self, r: &mut Reader) -> Option<()> {
        let len = usize::from(r.u16()?);
        let data = r.take(len)?;
        let id = u16::from_be_bytes([*data.first()?, *data.get(1)?]);
        let n = usize::from(*data.get(2)?);
        let name: String = data.get(3..3 + n)?.iter().map(|&b| mac_roman(b)).collect();
        if self.font_names.len() < MAX_FONT_NAMES || self.font_names.contains_key(&id) {
            self.font_names.insert(id, name);
        }
        Some(())
    }

    /// `Clip`: the region's bounding box limits what follows. A clip that holds the whole frame
    /// clips nothing.
    fn clip(&mut self, r: &mut Reader) -> Option<()> {
        let size = usize::from(r.u16()?);
        let q = r.rect()?;
        r.take(size.checked_sub(10)?)?;
        let [l, t, rr, b] = self.rect(q);
        let (w, h) = self.size();
        // Our objects leave the DC before a save, so a restore never selects a deleted one.
        self.select_stock()?;
        if self.clip_saved {
            self.out.ints(EMR_RESTOREDC, &[-1])?;
            self.clip_saved = false;
        }
        if l <= 0 && t <= 0 && rr >= w && b >= h {
            return Some(());
        }
        self.out.rec(EMR_SAVEDC, &[])?;
        self.out.ints(EMR_INTERSECTCLIPRECT, &[l, t, rr, b])?;
        self.clip_saved = true;
        self.clip_rect = [l, t, rr, b];
        Some(())
    }

    /// Picture comments (Apple Technical Note QD 091): TextBegin (150) turns the text opcodes
    /// up to TextEnd (151) by its angle about the point TextCenter (154) gives. Other comments,
    /// and comments whose data is too short, change nothing.
    fn comment(&mut self, kind: u16, data: &[u8]) {
        match kind {
            150 => self.rot = TextRot::begin(data),
            151 => self.rot = None,
            154 => {
                if let (Some(rot), Some(y), Some(x)) = (self.rot.as_mut(), fixed(data, 0), fixed(data, 4)) {
                    rot.center = (x, y);
                }
            }
            _ => {}
        }
    }

    fn select_stock(&mut self) -> Option<()> {
        for (i, stock) in [STOCK_PEN, STOCK_BRUSH, STOCK_FONT].into_iter().enumerate() {
            if self.selected.get(i) == Some(&true) {
                self.out.ints(EMR_SELECTOBJECT, &[stock as i32])?;
            }
        }
        self.selected = [false; 3];
        self.text_color = None;
        Some(())
    }

    /// Select `want`, creating it in its slot unless the slot already holds it.
    fn select(&mut self, want: Obj) -> Option<()> {
        let (slot, stock) = want.slot();
        let ih = slot as u32 + 1;
        if self.made.get(slot)?.as_ref() == Some(&want) {
            if !*self.selected.get(slot)? {
                self.out.ints(EMR_SELECTOBJECT, &[ih as i32])?;
            }
        } else {
            if self.made.get(slot)?.is_some() {
                self.out.ints(EMR_SELECTOBJECT, &[stock as i32])?;
                self.out.ints(EMR_DELETEOBJECT, &[ih as i32])?;
            }
            let (kind, body) = want.create(ih);
            self.out.rec(kind, &body)?;
            self.out.ints(EMR_SELECTOBJECT, &[ih as i32])?;
            *self.made.get_mut(slot)? = Some(want);
        }
        *self.selected.get_mut(slot)? = true;
        Some(())
    }

    /// The colour the pen draws (frames, lines and paint verbs) in.
    fn pen_color(&self) -> u32 {
        self.pen_pix.unwrap_or(if self.pen_bg { self.bg } else { self.fg })
    }

    /// The colour of the fill verbs.
    fn fill_color(&self) -> u32 {
        self.fill_pix.unwrap_or(self.fg)
    }

    /// The colour of the erase verbs.
    fn erase_color(&self) -> u32 {
        self.bk_pix.unwrap_or(self.bg)
    }

    /// Select a solid pen of the current pen colour and size and no brush. `false` when the pen
    /// has no size (QuickDraw draws nothing).
    fn outline(&mut self) -> Option<bool> {
        let (pw, ph) = self.pen;
        if pw == 0 || ph == 0 {
            return Some(false);
        }
        self.select(Obj::Pen(Some((self.pen_color(), pw.max(ph)))))?;
        self.select(Obj::Brush(None))?;
        Some(true)
    }

    fn fill_with(&mut self, color: u32) -> Option<()> {
        self.select(Obj::Pen(None))?;
        self.select(Obj::Brush(Some(color)))
    }

    /// Line, LineFrom, ShortLine, ShortLineFrom.
    fn line(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let from = if matches!(op, 0x0020 | 0x0022) { self.point(r)? } else { self.loc };
        let to = if matches!(op, 0x0020 | 0x0021) {
            self.point(r)?
        } else {
            let dh = i32::from(r.u8()? as i8);
            let dv = i32::from(r.u8()? as i8);
            (from.0 + dh, from.1 + dv)
        };
        self.loc = to;
        let (pw, ph) = self.pen;
        if from == to {
            // A dot: the pen's rectangle.
            if pw == 0 || ph == 0 {
                return Some(());
            }
            self.fill_with(self.pen_color())?;
            self.drawn += 1;
            return self.out.ints(EMR_RECTANGLE, &[from.0, from.1, from.0 + pw, from.1 + ph]);
        }
        if !self.outline()? {
            return Some(());
        }
        // The QuickDraw pen hangs below and to the right of the path.
        let (dx, dy) = (pw / 2, ph / 2);
        self.out.ints(EMR_MOVETOEX, &[from.0 + dx, from.1 + dy])?;
        self.drawn += 1;
        self.out.ints(EMR_LINETO, &[to.0 + dx, to.1 + dy])
    }

    /// Rect, RRect, Oval and Arc opcodes and their Same* forms (verbs 0-4).
    fn shape_op(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let same = op & 0x08 != 0;
        let read = if same { None } else { Some(r.rect()?) };
        let shape = match op & 0xF0 {
            0x30 => Shape::Rect,
            0x40 => Shape::RRect,
            0x50 => Shape::Oval,
            _ => Shape::Arc(r.i16()?, r.i16()?),
        };
        if read.is_some() {
            self.last_rect = read;
        }
        let Some(q) = read.or(self.last_rect) else { return Some(()) };
        let verb = match op & 7 {
            0 => Verb::Frame,
            1 => Verb::Fill(self.pen_color()),
            2 => Verb::Fill(self.erase_color()),
            4 => Verb::Fill(self.fill_color()),
            // Invert has no EMF counterpart without raster operations; it is left out.
            _ => return Some(()),
        };
        self.shape(shape, verb, self.rect(q))
    }

    fn shape(&mut self, shape: Shape, verb: Verb, full: [i32; 4]) -> Option<()> {
        let [l, t, r, b] = full;
        let bx = match verb {
            Verb::Frame => {
                if !self.outline()? {
                    return Some(());
                }
                // The pen draws inside the shape: its centre line is half a pen in.
                let (pw, ph) = self.pen;
                [l + pw / 2, t + ph / 2, r - (pw + 1) / 2, b - (ph + 1) / 2]
            }
            Verb::Fill(c) => {
                self.fill_with(c)?;
                full
            }
        };
        self.drawn += 1;
        match shape {
            Shape::Rect => self.out.ints(EMR_RECTANGLE, &bx),
            Shape::Oval => self.out.ints(EMR_ELLIPSE, &bx),
            Shape::RRect => {
                let [a, c, d, e] = bx;
                self.out.ints(EMR_ROUNDRECT, &[a, c, d, e, self.oval.0, self.oval.1])
            }
            Shape::Arc(start, arc) => {
                let (s, e) = arc_ends(full, start, arc);
                let kind = if matches!(verb, Verb::Frame) { EMR_ARC } else { EMR_PIE };
                let [a, c, d, f] = bx;
                self.out.ints(kind, &[a, c, d, f, s.0, s.1, e.0, e.1])
            }
        }
    }

    /// Poly opcodes: frame draws the open outline, the others fill.
    fn poly(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let size = usize::from(r.u16()?);
        let body = r.take(size.checked_sub(2)?)?;
        let (x0, y0) = (i32::from(self.frame.left), i32::from(self.frame.top));
        let pts: Vec<(i32, i32)> = body
            .get(8..)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| (i32::from(i16::from_be_bytes([p[2], p[3]])) - x0, i32::from(i16::from_be_bytes([p[0], p[1]])) - y0))
            .collect();
        if pts.len() < 2 {
            return Some(());
        }
        let (pts, wide, narrow) = match op & 7 {
            0 => {
                if !self.outline()? {
                    return Some(());
                }
                let (dx, dy) = (self.pen.0 / 2, self.pen.1 / 2);
                (pts.iter().map(|p| (p.0 + dx, p.1 + dy)).collect(), EMR_POLYLINE, EMR_POLYLINE16)
            }
            1 | 2 | 4 => {
                let c = match op & 7 {
                    1 => self.pen_color(),
                    2 => self.erase_color(),
                    _ => self.fill_color(),
                };
                self.fill_with(c)?;
                (pts, EMR_POLYGON, EMR_POLYGON16)
            }
            _ => return Some(()),
        };
        self.drawn += 1;
        self.out.rec_poly(&pts, wide, narrow)
    }

    /// LongText, DHText, DVText, DHDVText: a Pascal string drawn on its baseline.
    fn text_op(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let (x, y) = self.text_loc;
        let at = match op {
            0x0028 => self.point(r)?,
            0x0029 => (x + i32::from(r.u8()?), y),
            0x002A => (x, y + i32::from(r.u8()?)),
            _ => {
                let dh = i32::from(r.u8()?);
                (x + dh, y + i32::from(r.u8()?))
            }
        };
        self.text_loc = at;
        let n = usize::from(r.u8()?);
        let bytes = r.take(n)?;
        self.text(at, bytes)
    }

    fn font(&self) -> FontDesc {
        let name = self.font_names.get(&self.font_id).cloned().unwrap_or_else(|| classic_font(self.font_id).to_string());
        let size = if self.size == 0 { 12 } else { i64::from(self.size) };
        let height = size * i64::from(self.ratio.0) / i64::from(self.ratio.1);
        let charset = if name.eq_ignore_ascii_case("symbol") { SYMBOL_CHARSET } else { 0 };
        FontDesc {
            name,
            height: height.clamp(1, 32767) as i32,
            weight: if self.face & 1 != 0 { 700 } else { 400 },
            italic: self.face & 2 != 0,
            underline: self.face & 4 != 0,
            charset,
            escapement: self.rot.as_ref().map_or(0, TextRot::escapement),
        }
    }

    fn text(&mut self, at: (i32, i32), bytes: &[u8]) -> Option<()> {
        let font = self.font();
        let symbol = font.charset == SYMBOL_CHARSET;
        let units: Vec<u16> =
            bytes.iter().filter(|&&b| b >= 0x20).map(|&b| if symbol { 0xF000 | u16::from(b) } else { mac_roman(b) as u16 }).collect();
        if units.is_empty() {
            return Some(());
        }
        // The picture's clip was written for readers that ignore the comments and may hide the
        // turned string, so the clip is lifted around it and set again afterwards.
        let lift = self.rot.is_some() && self.clip_saved;
        if lift {
            self.select_stock()?;
            self.out.ints(EMR_RESTOREDC, &[-1])?;
            self.clip_saved = false;
        }
        self.select(Obj::Font(font))?;
        if self.text_color != Some(self.fg) {
            self.out.ints(EMR_SETTEXTCOLOR, &[self.fg as i32])?;
            self.text_color = Some(self.fg);
        }
        let n = i32::try_from(units.len()).ok()?;
        let at = self.rot.as_ref().map_or(at, |rot| rot.origin(at));
        // Bounds (not computed), graphics mode, scales, then the EmrText: reference point, count,
        // string offset, options, an empty rectangle and no advances; the string follows at 76.
        let mut body = ints(&[0, 0, -1, -1, GM_COMPATIBLE, 0, 0, at.0, at.1, n, 76, 0, 0, 0, 0, 0, 0]);
        body.extend(units.iter().flat_map(|u| u.to_le_bytes()));
        self.drawn += 1;
        self.out.rec(EMR_EXTTEXTOUTW, &body)?;
        if lift {
            self.select_stock()?;
            self.out.rec(EMR_SAVEDC, &[])?;
            self.out.ints(EMR_INTERSECTCLIPRECT, &self.clip_rect)?;
            self.clip_saved = true;
        }
        Some(())
    }

    /// A bitmap opcode: the part of its source rectangle inside the pixels, as a 24-bit DIB
    /// stretched onto the destination rectangle.
    fn bits(&mut self, r: &mut Reader, op: u16) -> Option<()> {
        let head = pict::bits_head(r, op)?;
        let (bounds, src) = (head.bounds, head.src);
        let cl = i64::from(src.left.max(bounds.left));
        let ct = i64::from(src.top.max(bounds.top));
        let cw = i64::from(src.right.min(bounds.right)) - cl;
        let ch = i64::from(src.bottom.min(bounds.bottom)) - ct;
        if cw <= 0 || ch <= 0 {
            return head.rows(r, |_, _| {});
        }
        let (w, h) = (usize::try_from(cw).ok()?, usize::try_from(ch).ok()?);
        let stride = w.checked_mul(3)?.checked_add(3)? & !3;
        let bytes = stride.checked_mul(h)?;
        if bytes.checked_add(200)? > self.out.room() {
            return None;
        }
        let mut dib = vec![0u8; bytes];
        let skip_x = usize::try_from(cl - i64::from(bounds.left)).ok()?;
        head.rows(r, |by, rgb| {
            let Ok(row) = usize::try_from(by - ct) else { return };
            if row >= h {
                return;
            }
            let at = (h - 1 - row) * stride;
            let line = rgb.iter().skip(skip_x).take(w);
            for (px, out) in line.zip(dib.get_mut(at..at + w * 3).unwrap_or_default().as_chunks_mut::<3>().0) {
                *out = [px[2], px[1], px[0]];
            }
        })?;
        let [dl, dt, dr, db] = self.rect(head.dst);
        let (cw, ch) = (i32::try_from(cw).ok()?, i32::try_from(ch).ok()?);
        let bits_len = i32::try_from(bytes).ok()?;
        let mut body = ints(&[dl, dt, dr - 1, db - 1, dl, dt, 0, 0, cw, ch, 80, 40, 120, bits_len, 0, SRCCOPY, dr - dl, db - dt]);
        // BITMAPINFOHEADER: 24-bit, bottom-up, uncompressed, 72 dpi.
        body.extend_from_slice(&ints(&[40, cw, ch]));
        body.extend_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&24u16.to_le_bytes());
        body.extend_from_slice(&ints(&[0, bits_len, 2835, 2835, 0, 0]));
        body.extend_from_slice(&dib);
        self.drawn += 1;
        self.out.rec(EMR_STRETCHDIBITS, &body)
    }
}

impl Emf {
    /// A polygon or polyline: the 16-bit record when every point fits, else the 32-bit one.
    fn rec_poly(&mut self, pts: &[(i32, i32)], wide: u32, narrow: u32) -> Option<()> {
        let n = i32::try_from(pts.len()).ok()?;
        let fold = |f: fn(i32, i32) -> i32, pick: fn(&(i32, i32)) -> i32, init| pts.iter().map(pick).fold(init, f);
        let bounds = [
            fold(i32::min, |p| p.0, i32::MAX),
            fold(i32::min, |p| p.1, i32::MAX),
            fold(i32::max, |p| p.0, i32::MIN),
            fold(i32::max, |p| p.1, i32::MIN),
        ];
        let mut body = ints(&bounds);
        body.extend_from_slice(&n.to_le_bytes());
        let fits = pts.iter().all(|p| i16::try_from(p.0).is_ok() && i16::try_from(p.1).is_ok());
        if fits {
            body.extend(pts.iter().flat_map(|p| [(p.0 as i16).to_le_bytes(), (p.1 as i16).to_le_bytes()]).flatten());
            self.rec(narrow, &body)
        } else {
            body.extend(pts.iter().flat_map(|p| [p.0.to_le_bytes(), p.1.to_le_bytes()]).flatten());
            self.rec(wide, &body)
        }
    }
}

/// The EMF arc ends for a QuickDraw arc in `bx`: EMF arcs run counter-clockwise from start to
/// end, QuickDraw's clockwise from `start` through `arc` degrees.
/// A Fixed 16.16 at `at` in picture-comment data.
fn fixed(data: &[u8], at: usize) -> Option<f64> {
    let b = data.get(at..at.checked_add(4)?)?;
    Some(f64::from(i32::from_be_bytes([*b.first()?, *b.get(1)?, *b.get(2)?, *b.get(3)?])) / 65536.0)
}

/// Text turned by a TextBegin picture comment.
#[derive(Clone, Copy)]
struct TextRot {
    /// Where the text's +x axis points on the page (y down), a unit vector.
    dir: (f64, f64),
    /// The map of the flip then the turn, as columns `[ax, ay, bx, by]`.
    m: [f64; 4],
    /// TextCenter: the turning centre, offset from the pen, pixels.
    center: (f64, f64),
}

impl TextRot {
    /// TextBegin data: justification, flip (0 none, 1 horizontal, 2 vertical), angle in whole
    /// degrees clockwise, then two more bytes and, when present, the angle as a Fixed. `None`
    /// for plain text (no turn and no flip) or data too short to hold the angle.
    fn begin(data: &[u8]) -> Option<TextRot> {
        let flip = *data.get(1)?;
        let whole = f64::from(i16::from_be_bytes([*data.get(2)?, *data.get(3)?]));
        let deg = fixed(data, 6).filter(|_| data.len() >= 10).unwrap_or(whole).rem_euclid(360.0);
        if deg == 0.0 && flip == 0 {
            return None;
        }
        let (s, c) = deg.to_radians().sin_cos();
        // Clockwise on a y-down page: (1, 0) goes to (c, s), (0, 1) to (-s, c).
        let (fx, fy) = match flip {
            1 => (-1.0, 1.0),
            2 => (1.0, -1.0),
            _ => (1.0, 1.0),
        };
        let m = [c * fx, s * fx, -s * fy, c * fy];
        Some(TextRot { dir: (m[0], m[1]), m, center: (0.0, 0.0) })
    }

    /// The LogFont escapement: the baseline's angle in tenths of a degree counter-clockwise.
    fn escapement(&self) -> i32 {
        let tenths = (-self.dir.1).atan2(self.dir.0).to_degrees() * 10.0;
        (tenths.round() as i32).rem_euclid(3600)
    }

    /// The pen location `at` moved by the turn about `at` + centre.
    fn origin(&self, at: (i32, i32)) -> (i32, i32) {
        let (cx, cy) = self.center;
        let [ax, ay, bx, by] = self.m;
        // at - centre point = -center; turned and put back.
        let (px, py) = (-cx, -cy);
        let x = f64::from(at.0) + cx + ax * px + bx * py;
        let y = f64::from(at.1) + cy + ay * px + by * py;
        let clamp = |v: f64| v.round().clamp(-1e9, 1e9) as i32;
        (clamp(x), clamp(y))
    }
}

fn arc_ends(bx: [i32; 4], start: i16, arc: i16) -> ((i32, i32), (i32, i32)) {
    let [l, t, r, b] = bx.map(f64::from);
    let (cx, cy, rx, ry) = ((l + r) / 2.0, (t + b) / 2.0, (r - l).abs().max(1.0), (b - t).abs().max(1.0));
    let at = |deg: i32| {
        let a = f64::from(deg).to_radians();
        ((cx + rx * a.sin()).round() as i32, (cy - ry * a.cos()).round() as i32)
    };
    let (s, e) = (i32::from(start), i32::from(start) + i32::from(arc));
    if arc >= 0 { (at(e), at(s)) } else { (at(s), at(e)) }
}

/// The classic Macintosh font numbers.
fn classic_font(id: u16) -> &'static str {
    match id {
        0 => "Chicago",
        2 => "New York",
        1 | 3 => "Geneva",
        4 => "Monaco",
        20 => "Times",
        22 => "Courier",
        23 => "Symbol",
        _ => "Helvetica",
    }
}

/// Mac OS Roman: the characters of bytes 0x80-0xFF (the Unicode Consortium's ROMAN.TXT mapping).
const MAC_ROMAN_HIGH: [u16; 128] = [
    0x00C4, 0x00C5, 0x00C7, 0x00C9, 0x00D1, 0x00D6, 0x00DC, 0x00E1, 0x00E0, 0x00E2, 0x00E4, 0x00E3, 0x00E5, 0x00E7, 0x00E9, 0x00E8, //
    0x00EA, 0x00EB, 0x00ED, 0x00EC, 0x00EE, 0x00EF, 0x00F1, 0x00F3, 0x00F2, 0x00F4, 0x00F6, 0x00F5, 0x00FA, 0x00F9, 0x00FB, 0x00FC, //
    0x2020, 0x00B0, 0x00A2, 0x00A3, 0x00A7, 0x2022, 0x00B6, 0x00DF, 0x00AE, 0x00A9, 0x2122, 0x00B4, 0x00A8, 0x2260, 0x00C6, 0x00D8, //
    0x221E, 0x00B1, 0x2264, 0x2265, 0x00A5, 0x00B5, 0x2202, 0x2211, 0x220F, 0x03C0, 0x222B, 0x00AA, 0x00BA, 0x03A9, 0x00E6, 0x00F8, //
    0x00BF, 0x00A1, 0x00AC, 0x221A, 0x0192, 0x2248, 0x2206, 0x00AB, 0x00BB, 0x2026, 0x00A0, 0x00C0, 0x00C3, 0x00D5, 0x0152, 0x0153, //
    0x2013, 0x2014, 0x201C, 0x201D, 0x2018, 0x2019, 0x00F7, 0x25CA, 0x00FF, 0x0178, 0x2044, 0x20AC, 0x2039, 0x203A, 0xFB01, 0xFB02, //
    0x2021, 0x00B7, 0x201A, 0x201E, 0x2030, 0x00C2, 0x00CA, 0x00C1, 0x00CB, 0x00C8, 0x00CD, 0x00CE, 0x00CF, 0x00CC, 0x00D3, 0x00D4, //
    0xF8FF, 0x00D2, 0x00DA, 0x00DB, 0x00D9, 0x0131, 0x02C6, 0x02DC, 0x00AF, 0x02D8, 0x02D9, 0x02DA, 0x00B8, 0x02DD, 0x02DB, 0x02C7, //
];

/// A Mac OS Roman byte as a character.
fn mac_roman(b: u8) -> char {
    if b < 0x80 {
        return char::from(b);
    }
    MAC_ROMAN_HIGH.get(usize::from(b - 0x80)).and_then(|&u| char::from_u32(u32::from(u))).unwrap_or('\u{FFFD}')
}

#[cfg(test)]
#[path = "tests_pict_emf.rs"]
mod tests;

#[cfg(test)]
#[path = "tests_pict_text_rotation.rs"]
mod tests_pict_text_rotation;
