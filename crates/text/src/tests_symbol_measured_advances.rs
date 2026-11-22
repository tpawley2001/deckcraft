//! Symbol font: advances measured from PowerPoint's PDF export, used when no Symbol face is installed.

use crate::symbol_advance;

const MEASURED: &[(u32, f64)] = &[
    (0x2a, 0.500),
    (0x2c, 0.250),
    (0x2e, 0.250),
    (0x2f, 0.278),
    (0x30, 0.500),
    (0x31, 0.500),
    (0x32, 0.500),
    (0x33, 0.500),
    (0x34, 0.500),
    (0x35, 0.500),
    (0x39, 0.500),
    (0x3c, 0.549),
    (0x3e, 0.549),
    (0x40, 0.549),
    (0x41, 0.722),
    (0x44, 0.612),
    (0x47, 0.603),
    (0x4b, 0.722),
    (0x4c, 0.686),
    (0x53, 0.592),
    (0x54, 0.611),
    (0x57, 0.768),
    (0x59, 0.795),
    (0x5b, 0.333),
    (0x5d, 0.333),
    (0x61, 0.631),
    (0x62, 0.549),
    (0x63, 0.549),
    (0x64, 0.494),
    (0x65, 0.439),
    (0x66, 0.521),
    (0x67, 0.411),
    (0x68, 0.603),
    (0x6a, 0.603),
    (0x6b, 0.549),
    (0x6c, 0.549),
    (0x6d, 0.576),
    (0x6e, 0.521),
    (0x70, 0.549),
    (0x71, 0.521),
    (0x72, 0.549),
    (0x73, 0.603),
    (0x74, 0.439),
    (0x77, 0.686),
    (0x78, 0.493),
    (0x79, 0.686),
    (0x7b, 0.480),
    (0x7d, 0.480),
    (0x7e, 0.549),
    (0xa2, 0.247),
    (0xa3, 0.549),
    (0xa5, 0.713),
    (0xa8, 0.753),
    (0xab, 1.042),
    (0xad, 0.603),
    (0xaf, 0.603),
    (0xb0, 0.400),
    (0xb1, 0.549),
    (0xb3, 0.549),
    (0xb4, 0.549),
    (0xb5, 0.713),
    (0xb6, 0.494),
    (0xb9, 0.549),
    (0xba, 0.549),
    (0xbb, 0.549),
    (0xd1, 0.713),
    (0xd6, 0.549),
    (0xd7, 0.250),
    (0xdb, 1.042),
    (0xde, 0.987),
    (0xe5, 0.713),
    (0xe6, 0.384),
    (0xe7, 0.384),
    (0xe8, 0.384),
    (0xe9, 0.384),
    (0xf2, 0.274),
    (0xf6, 0.384),
    (0xf7, 0.384),
    (0xf8, 0.384),
    (0xf9, 0.384),
];

#[test]
fn every_measured_code_plain_and_private_use() {
    for &(code, em) in MEASURED {
        let plain = char::from_u32(code).unwrap().to_string();
        let pua = char::from_u32(0xF000 + code).unwrap().to_string();
        assert_eq!(symbol_advance(Some("Symbol"), &plain), Some(em), "code {code:#x}");
        assert_eq!(symbol_advance(Some(" symbol "), &pua), Some(em), "code {code:#x}");
    }
}

#[test]
fn unmeasured_codes_and_other_fonts_are_none() {
    assert_eq!(symbol_advance(Some("Symbol"), "\u{F075}"), None);
    assert_eq!(symbol_advance(Some("Wingdings"), "\u{F06D}"), None);
    assert_eq!(symbol_advance(None, "\u{F06D}"), None);
    assert_eq!(symbol_advance(Some("Symbol"), "\u{3BC}"), None);
}
