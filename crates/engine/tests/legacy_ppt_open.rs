//! A PowerPoint 97–2003 `.ppt` opens through the engine's normal `file.open` path (#239).
//!
//! The bytes are the one-slide deck that `crates/ppt`'s own test helper (`tests::file()`) builds
//! from records, written as its non-zero runs; it was never made by PowerPoint.
#![allow(clippy::unwrap_used)]

use deckcraft_engine::Session;
use serde_json::json;

const LEN: usize = 4608;

/// (offset, hex) runs of non-zero bytes; everything else is zero.
const RUNS: &[(usize, &str)] = &[
    (0, "d0cf11e0a1b11ae1"),
    (
        24,
        concat!(
            "3e000300feff090006000000000000000000000001000000060000000000000000000000feffffff00000000feffffff",
            "0000000007000000ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffff0000f60f14000000140000005fc091e39206",
        ),
    ),
    (
        1024,
        concat!(
            "0f00e803880100000000e9032800000080160000e0100000e01000008016000001000000020000000000000000000000",
            "01000000000000000f00f203a00000000f00d507980000000000b70f4400000041007200690061006c",
        ),
    ),
    (1172, "1000b70f44000000570069006e006700640069006e00670073"),
    (1248, "0f000b043c0000000f0000f0340000001f0001f02c000000600007f0240000000606"),
    (1300, "6f"),
    (
        1316,
        concat!(
            "1f00f00f1c0000000000f3031400000002000000000000000000000001000080000000000f00f00f1c0000000000f303",
            "1400000003000000000000000000000000010000000000002f00f00f1c0000000000f303140000000400000000000000",
            "0000000001010000000000000f00f8033e0100000000ef031800000001",
        ),
    ),
    (
        1464,
        concat!(
            "1000f00720000000ffffff0000000000808080000000990000cc00000000ff0000ff0000ff0000000000a30f18000000",
            "0100010800000000010001000700010000002c00112233fe1000a30f1800000001000108000001000000010007000000",
            "00001c00000000fe0f000c04ae0000000f0002f0a60000000f0003f0720000000f0004f028000000100009f010",
        ),
    ),
    (
        1626,
        concat!(
            "0af00800000000040000050000000f0004f03a00000010000af00800000002040000000a000030000bf0120000008101",
            "04000008bf0110001000ff0100000800000010f00800000000000000801690010f0004f02400000010000af008000000",
            "01040000000c000020000bf00c0000008101ff000000bf01100010000f00ee03580200000000ef031800000001000000",
            "00000000000000000100008000000000070000000000f90310000000000000000000000000000400000000000f000c04",
            "180200000f0002f0100200000f0003f0080200000f0004f028000000100009f010",
        ),
    ),
    (
        1872,
        concat!(
            "0af00800000000040000050000000f0004f07800000010000af00800000001080000000a000010000bf0060000008700",
            "01000000000010f0080000009001f4018c14b0040f0011f0100000000000c30b08000000000000000d0000000f000df0",
            "2a00000000009f0f04000000000000000000a00f16000000480065006c006c006f000d0057006f0072006c0064000f00",
            "04f02e000000b0040af00800000002080000000a000010000bf006000000040101000000000010f00800000040062003",
            "600960090f0003f0840000000f0004f038000000100009f0100000000000000000000000e8030000e803000000000af0",
            "080000000308000001020000000010f0080000004006b80ba00f800c0f0004f03c00000030000af00800000004080000",
            "0200000020000bf00c000000810100ff0000cb013863000000000ff010000000f401000000000000e8030000f4010000",
            "0f0004f08e000000a00c0af00800000005080000000a0000000010f008000000a00ff401d00768100f000df066000000",
            "00009f0f04000000040000000000a00f0c000000500061006700650020002a000000a10f320000000700000000000108",
            "0000000002000400000001000700010001000c00abcdeffe0300000001000700000001000c00abcdeffe0000d80f0400",
            "0000050000000f00f003380100000000f1030800000000010000000000000f000c04200100000f0002f0180100000f00",
            "03f0100100000f0004f028000000100009f010",
        ),
    ),
    (
        2440,
        concat!(
            "0af00800000000040000050000000f0004f05600000010000af008000000010c0000000a0000000010f0080000000000",
            "0000640064000f0011f0100000000000c30b0800000000000000080000000f000df01600000000009f0f040000000200",
            "00000000a00f020000002a000f0004f07a00000010000af008000000020c0000000a0000000010f00800000064000000",
            "a00fa00f0f0011f0100000000000c30b08000000000000000c0000000f000df03a00000000009f0f0400000002000000",
            "0000a00f260000005300610079002000680065006c006c006f000d005400680065006e00200077006100760065000000",
            "721714000000010040000000000090010000d6020000360500000000f50f1c00000000000000f4030003000000007606",
            "00000100000005",
        ),
    ),
    (3073, "6e1ef067"),
    (
        3097,
        concat!(
            "89504e470d0a1a0a0000000d494844520000000200000002080600000072b60d240000001d494441547801011200edff",
            "00ff0000ffff0000ff00ff0000ffff0000ff47ca07f983acbddb0000000049454e44ae426082",
        ),
    ),
    (3584, "52006f006f007400200045006e007400720079"),
    (3648, "16000500ffffffffffffffff03"),
    (3700, "feffffff0000000000000000430075007200720065006e007400200055007300650072"),
    (3776, "1a000200ffffffff02000000ffffffff"),
    (3832, "1c0000000000000050006f0077006500720050006f0069006e007400200044006f00630075006d0065006e0074"),
    (3904, "28000200ffffffffffffffffffffffff"),
    (3956, "01000000b606000000000000500069006300740075007200650073"),
    (4032, "12000200ffffffff01000000ffffffff"),
    (
        4084,
        concat!(
            "050000006f00000000000000feffffff020000000300000004000000fefffffffefffffffefffffffdffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        ),
    ),
];

fn lecture_ppt() -> Vec<u8> {
    let mut out = vec![0u8; LEN];
    for (off, hex) in RUNS {
        for (k, pair) in hex.as_bytes().chunks(2).enumerate() {
            let s = std::str::from_utf8(pair).unwrap();
            out[off + k] = u8::from_str_radix(s, 16).unwrap();
        }
    }
    out
}

#[test]
fn a_legacy_ppt_opens_through_file_open() {
    let bytes = lecture_ppt();
    assert!(deckcraft_ppt::sniff(&bytes), "the fixture is a .ppt");
    let dir = std::env::temp_dir().join(format!("deckcraft-legacy-ppt-open-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Lecture.ppt");
    std::fs::write(&path, &bytes).unwrap();

    let mut s = Session::new();
    let r = s.execute("file.open", &json!({"path": path.to_string_lossy()})).unwrap();
    assert_eq!(r["slides"], 1);
    let st = s.doc().unwrap();
    assert_eq!(st.title(), "Lecture");
    let p = &st.doc;
    assert_eq!(p.slides.len(), 1);
    let title = p.slides[0].shapes.iter().find_map(|sh| sh.text.as_ref()).unwrap();
    assert_eq!(title.text(), "Hello\nWorld");
    std::fs::remove_dir_all(&dir).ok();
}
