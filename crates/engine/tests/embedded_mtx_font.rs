//! A deck whose embedded font is a MicroType Express (MTX) compressed Embedded OpenType face, the
//! form PowerPoint saves `ppt/fonts/fontN.fntdata` in, opens with that face drawing its text, and
//! saves the part back unchanged. A broken MTX part opens, renders and saves without the face.
//!
//! The MTX data is built here from a small TrueType test font, following the W3C member submission
//! "MicroType Express (MTX) Font Format": the glyphs in Compact Table Format with 16-bit coordinate
//! steps, and the three streams LZCOMP coded as literals only.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_engine::Session;
use deckcraft_fonts::FontDb;
use deckcraft_model::{Presentation, defaults};
use serde_json::json;

const FONT: &[u8] = include_bytes!("../../render/tests/fixtures/colr-squares.ttf");
const FAMILY: &str = "DeckCraft Colr Squares";

// ---- reading the source font ----

fn be16(d: &[u8], at: usize) -> usize {
    u16::from_be_bytes([d[at], d[at + 1]]) as usize
}

fn be32(d: &[u8], at: usize) -> usize {
    u32::from_be_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]) as usize
}

fn tables(font: &[u8]) -> Vec<([u8; 4], &[u8])> {
    (0..be16(font, 4))
        .map(|i| {
            let e = 12 + 16 * i;
            let (off, len) = (be32(font, e + 8), be32(font, e + 12));
            (font[e..e + 4].try_into().unwrap(), &font[off..off + len])
        })
        .collect()
}

fn table<'a>(font: &'a [u8], tag: &[u8; 4]) -> Option<&'a [u8]> {
    tables(font).into_iter().find(|t| &t.0 == tag).map(|t| t.1)
}

fn glyph_count(font: &[u8]) -> usize {
    be16(table(font, b"maxp").expect("maxp"), 4)
}

/// A simple glyph's contour ends, points (absolute, on-curve flag) and instructions.
fn points(g: &[u8], n: usize) -> (Vec<usize>, Vec<(i32, i32, bool)>, &[u8]) {
    let ends: Vec<usize> = (0..n).map(|i| be16(g, 10 + 2 * i)).collect();
    let count = ends.last().map_or(0, |e| e + 1);
    let ilen = be16(g, 10 + 2 * n);
    let instr = &g[12 + 2 * n..12 + 2 * n + ilen];
    let mut at = 12 + 2 * n + ilen;
    let mut flags = vec![];
    while flags.len() < count {
        let f = g[at];
        at += 1;
        let reps = if f & 8 != 0 {
            at += 1;
            g[at - 1] as usize
        } else {
            0
        };
        flags.extend(std::iter::repeat_n(f, 1 + reps));
    }
    let mut coord = |short: u8, same: u8| {
        let mut v = 0i32;
        flags
            .iter()
            .map(|&f| {
                if f & short != 0 {
                    let d = g[at] as i32;
                    at += 1;
                    v += if f & same != 0 { d } else { -d };
                } else if f & same == 0 {
                    v += i16::from_be_bytes([g[at], g[at + 1]]) as i32;
                    at += 2;
                }
                v
            })
            .collect::<Vec<_>>()
    };
    let xs = coord(2, 0x10);
    let ys = coord(4, 0x20);
    (ends, (0..count).map(|i| (xs[i], ys[i], flags[i] & 1 != 0)).collect(), instr)
}

// ---- CTF ----

fn put255ushort(out: &mut Vec<u8>, v: usize) {
    if v <= 252 {
        out.push(v as u8);
    } else {
        out.push(253);
        out.extend((v as u16).to_be_bytes());
    }
}

/// A glyph program with no separate push data: every instruction goes to the code stream.
fn put_program(program: &[u8], glyf: &mut Vec<u8>, code: &mut Vec<u8>) {
    put255ushort(glyf, 0);
    put255ushort(glyf, program.len());
    code.extend(program);
}

/// The font in Compact Table Format, with its instruction stream.
fn to_ctf(font: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let get = |tag: &[u8; 4]| table(font, tag).expect("table");
    let long = be16(get(b"head"), 50) == 1;
    let loca = get(b"loca");
    let at = |i: usize| if long { be32(loca, 4 * i) } else { 2 * be16(loca, 2 * i) };
    let (mut glyf, mut code) = (vec![], vec![]);
    for i in 0..glyph_count(font) {
        let g = &get(b"glyf")[at(i)..at(i + 1)];
        if g.is_empty() {
            glyf.extend([0, 0]);
            continue;
        }
        let n = be16(g, 0) as i16;
        if n < 0 {
            glyf.extend(&g[..10]);
            let (mut p, mut instructions) = (10, false);
            loop {
                let f = be16(g, p);
                instructions |= f & 0x100 != 0;
                let scale = if f & 8 != 0 {
                    2
                } else if f & 0x40 != 0 {
                    4
                } else if f & 0x80 != 0 {
                    8
                } else {
                    0
                };
                let len = 4 + if f & 1 != 0 { 4 } else { 2 } + scale;
                glyf.extend(&g[p..p + len]);
                p += len;
                if f & 0x20 == 0 {
                    break;
                }
            }
            if instructions {
                let l = be16(g, p);
                put_program(&g[p + 2..p + 2 + l], &mut glyf, &mut code);
            }
            continue;
        }
        let (ends, pts, instr) = points(g, n as usize);
        // The stored bounding box is kept as is.
        glyf.extend(0x7FFFu16.to_be_bytes());
        glyf.extend(&g[..10]);
        for (k, e) in ends.iter().enumerate() {
            put255ushort(&mut glyf, if k == 0 { *e } else { e - ends[k - 1] });
        }
        let (mut flags, mut data) = (vec![], vec![]);
        let (mut px, mut py) = (0, 0);
        for &(x, y, on) in &pts {
            let (dx, dy) = (x - px, y - py);
            // Flags 124..127: a 16-bit step in each direction, the low two bits the signs.
            flags.push(124 | (dx >= 0) as u8 | ((dy >= 0) as u8) << 1 | if on { 0 } else { 0x80 });
            data.extend((dx.unsigned_abs() as u16).to_be_bytes());
            data.extend((dy.unsigned_abs() as u16).to_be_bytes());
            (px, py) = (x, y);
        }
        glyf.extend(flags);
        glyf.extend(data);
        put_program(instr, &mut glyf, &mut code);
    }
    let cvt = table(font, b"cvt ").map(|raw| {
        let mut out = ((raw.len() / 2) as u16).to_be_bytes().to_vec();
        let mut last = 0i16;
        for c in raw.chunks(2) {
            let v = i16::from_be_bytes([c[0], c[1]]);
            out.push(238);
            out.extend(v.wrapping_sub(last).to_be_bytes());
            last = v;
        }
        out
    });
    let kept: Vec<_> = tables(font).into_iter().filter(|t| !matches!(&t.0, b"hdmx" | b"VDMX")).collect();
    let mut ctf = font[..4].to_vec();
    ctf.extend((kept.len() as u16).to_be_bytes());
    ctf.extend([0; 6]);
    let mut off = 12 + 16 * kept.len();
    let mut body: Vec<u8> = vec![];
    for (tag, data) in &kept {
        let data: &[u8] = match tag {
            b"glyf" => &glyf,
            b"cvt " => cvt.as_deref().unwrap_or_default(),
            b"loca" => &[],
            _ => data,
        };
        ctf.extend(tag);
        ctf.extend([0; 4]);
        ctf.extend((if data.is_empty() { 0 } else { off } as u32).to_be_bytes());
        ctf.extend((data.len() as u32).to_be_bytes());
        body.extend(data);
        off += data.len();
    }
    ctf.extend(body);
    (ctf, code)
}

// ---- LZCOMP, literals only ----

#[derive(Clone, Copy, Default)]
struct Node {
    up: usize,
    left: usize,
    right: usize,
    code: i32,
    weight: u32,
}

/// The format's adaptive Huffman code, on the encoding side.
struct Ahuff {
    tree: Vec<Node>,
    leaf: Vec<usize>,
}

impl Ahuff {
    fn new(range: usize) -> Self {
        let mut tree = vec![Node { code: -1, ..Node::default() }; 2 * range];
        for (i, n) in tree.iter_mut().enumerate().skip(2) {
            n.up = i / 2;
            n.weight = 1;
        }
        for (i, n) in tree.iter_mut().enumerate().take(range).skip(1) {
            n.left = 2 * i;
            n.right = 2 * i + 1;
        }
        let mut leaf = vec![0; range];
        for (i, l) in leaf.iter_mut().enumerate() {
            tree[range + i].code = i as i32;
            *l = range + i;
        }
        for i in (1..range).rev() {
            tree[i].weight = tree[2 * i].weight + tree[2 * i + 1].weight;
        }
        let mut t = Ahuff { tree, leaf };
        if range > 256 && range < 512 {
            for (sym, times) in [(256, 1), (257, 1), (range - 3, 12), (range - 2, 6)] {
                for _ in 0..times {
                    t.update(t.leaf[sym]);
                }
            }
        } else {
            for _ in 0..2 {
                for sym in 0..range {
                    t.update(t.leaf[sym]);
                }
            }
        }
        t
    }

    fn swap(&mut self, a: usize, b: usize) {
        let (upa, upb) = (self.tree[a].up, self.tree[b].up);
        self.tree.swap(a, b);
        self.tree[a].up = upa;
        self.tree[b].up = upb;
        for n in [a, b] {
            if self.tree[n].code < 0 {
                let (l, r) = (self.tree[n].left, self.tree[n].right);
                self.tree[l].up = n;
                self.tree[r].up = n;
            } else {
                self.leaf[self.tree[n].code as usize] = n;
            }
        }
    }

    fn update(&mut self, mut a: usize) {
        while a > 1 {
            let w = self.tree[a].weight;
            if self.tree[a - 1].weight == w {
                let mut b = a - 1;
                while b > 1 && self.tree[b - 1].weight == w {
                    b -= 1;
                }
                if b > 1 {
                    self.swap(a, b);
                    a = b;
                }
            }
            self.tree[a].weight = w + 1;
            a = self.tree[a].up;
        }
        self.tree[1].weight += 1;
    }

    fn write(&mut self, sym: usize, out: &mut Bits) {
        let leaf = self.leaf[sym];
        let (mut a, mut path) = (leaf, vec![]);
        while a != 1 {
            let up = self.tree[a].up;
            path.push((self.tree[up].right == a) as usize);
            a = up;
        }
        path.iter().rev().for_each(|&b| out.bit(b));
        self.update(leaf);
    }
}

#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    n: usize,
}

impl Bits {
    fn bit(&mut self, b: usize) {
        if self.n.is_multiple_of(8) {
            self.bytes.push(0);
        }
        let last = self.bytes.len() - 1;
        self.bytes[last] |= (b as u8) << (7 - self.n % 8);
        self.n += 1;
    }
}

/// One version-1 LZCOMP stream (no run-length layer) holding `data` as literals.
fn pack(data: &[u8]) -> Vec<u8> {
    let mut out = Bits::default();
    (0..24).rev().for_each(|i| out.bit(data.len() >> i & 1));
    let mut ranges = 1;
    while 1usize << (3 * ranges) < data.len() {
        ranges += 1;
    }
    let mut sym = Ahuff::new(256 + 8 * ranges + 3);
    data.iter().for_each(|&b| sym.write(b as usize, &mut out));
    out.bytes
}

/// The font as an MTX stream.
fn to_mtx(font: &[u8]) -> Vec<u8> {
    let (ctf, code) = to_ctf(font);
    let (a, b, c) = (pack(&ctf), pack(&[]), pack(&code));
    let mut out = vec![1, 0, 0, 0];
    out.extend(&((10 + a.len()) as u32).to_be_bytes()[1..]);
    out.extend(&((10 + a.len() + b.len()) as u32).to_be_bytes()[1..]);
    out.extend([a, b, c].concat());
    out
}

/// An Embedded OpenType wrapper around `font` with the given flags (0x4: MTX compressed).
fn eot(font: &[u8], flags: u32) -> Vec<u8> {
    let mut h = vec![0u8; 82];
    h[0..4].copy_from_slice(&((82 + font.len()) as u32).to_le_bytes());
    h[4..8].copy_from_slice(&(font.len() as u32).to_le_bytes());
    h[8..12].copy_from_slice(&0x0002_0002u32.to_le_bytes());
    h[12..16].copy_from_slice(&flags.to_le_bytes());
    h[34..36].copy_from_slice(&0x504Cu16.to_le_bytes());
    [h, font.to_vec()].concat()
}

// ---- the deck ----

fn deck_with_embedded(typeface: &str, part: Vec<u8>) -> Vec<u8> {
    let mut p: Presentation = defaults::new_presentation(None);
    let slide = Arc::make_mut(&mut p.slides[0]);
    let mut body = deckcraft_model::text::TextBody::from_text("Hello");
    body.paragraphs[0].runs[0].props.font = Some(typeface.into());
    slide.shapes[0].text = Some(body);
    let id = p.add_media("font1.fntdata", "application/x-fontdata", part).expect("media");
    p.embedded_fonts.push(deckcraft_model::EmbeddedFont { typeface: typeface.into(), regular: Some(id), ..Default::default() });
    deckcraft_pptx::export_as(&p, "pptx").expect("export")
}

fn fntdata(pptx: &[u8]) -> Vec<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(pptx)).expect("zip");
    let names: Vec<String> = zip.file_names().filter(|n| n.ends_with(".fntdata")).map(String::from).collect();
    names
        .iter()
        .map(|n| {
            let mut d = vec![];
            zip.by_name(n).expect("part").read_to_end(&mut d).expect("read");
            d
        })
        .collect()
}

/// Opens `pptx` through the normal read path, then saves it (which renders slide 1's thumbnail).
fn open_and_save(pptx: &[u8]) -> (Session, Vec<u8>) {
    let mut s = Session::with_new();
    let data = deckcraft_engine::cmd::base64_encode(pptx);
    s.execute("file.openBytes", &json!({"name": "fonts.pptx", "data": data})).expect("open");
    let saved = deckcraft_engine::cmd::file::save_bytes(&s.doc().expect("doc").doc, "pptx").expect("save");
    (s, saved)
}

#[test]
fn a_compressed_embedded_font_draws_and_saves_unchanged() {
    let db = FontDb::global();
    assert_ne!(db.face(FAMILY, "Regular").family, FAMILY, "the test font must not be installed already");
    let part = eot(&to_mtx(FONT), 0x4);
    let (_s, saved) = open_and_save(&deck_with_embedded(FAMILY, part.clone()));
    let face = db.face(FAMILY, "Regular");
    assert_eq!(face.family, FAMILY);
    assert_eq!(glyph_count(face.data()), glyph_count(FONT));
    assert_eq!(fntdata(&saved), vec![part]);
}

#[test]
fn a_corrupt_compressed_embedded_font_opens_renders_and_saves() {
    let family = "DeckCraft Broken Embedded Face";
    let mut garbage = vec![3, 0, 0, 0, 0, 0, 10, 0, 0, 12];
    garbage.extend((0..4000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8));
    for flags in [0x4, 0x1000_0004] {
        let part = eot(&garbage, flags);
        let (_s, saved) = open_and_save(&deck_with_embedded(family, part.clone()));
        assert_ne!(FontDb::global().face(family, "Regular").family, family);
        assert_eq!(fntdata(&saved), vec![part]);
    }
}
