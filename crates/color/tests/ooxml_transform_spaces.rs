//! Colour transforms (ECMA-376 Part 1 §20.1.2.3) checked against Microsoft PowerPoint's own
//! rendering of a deck with one rectangle per transform (theme accent1 156082, accent2 E97132,
//! accent4 0F9ED5, dk2 0E2841, lt2 E8E8E8). Expected values were read from PowerPoint's PDF;
//! each channel may differ by one level (PDF sampling).

use deckcraft_color::{apply, ColorTransform, Rgba};

type Row = (&'static str, u32, ColorTransform, u32);

fn rgb(x: u32) -> Rgba {
    Rgba::rgb((x >> 16) as u8, (x >> 8) as u8, x as u8)
}

fn check(rows: &[Row]) {
    let mut bad = Vec::new();
    for &(label, base, t, want) in rows {
        let got = apply(rgb(base), &[t]);
        let w = rgb(want);
        let off = [(got.r, w.r), (got.g, w.g), (got.b, w.b)].iter().map(|&(a, b)| (a as i32 - b as i32).abs()).max().unwrap();
        assert_eq!(got.a, 255, "{label}: alpha must stay opaque");
        if off > 1 {
            bad.push(format!("{label}: {base:06X} {t:?} -> {} want {want:06X}", got.hex()));
        }
    }
    assert!(bad.is_empty(), "{} of {} off by more than 1 level:\n{}", bad.len(), rows.len(), bad.join("\n"));
}

/// red/green/blue, …Off, …Mod work on linear-light channels.
#[test]
fn rgb_channel_transforms_are_linear() {
    let rows: &[Row] = &[
        ("T044", 0x156082, ColorTransform::Red(0), 0x006082),
        ("T045", 0x156082, ColorTransform::Red(50000), 0xBC6082),
        ("T046", 0x156082, ColorTransform::Red(100000), 0xFF6082),
        ("T047", 0x156082, ColorTransform::RedOff(-25000), 0x006082),
        ("T048", 0x156082, ColorTransform::RedOff(25000), 0x8B6082),
        ("T049", 0x156082, ColorTransform::RedMod(50000), 0x0C6082),
        ("T050", 0x156082, ColorTransform::RedMod(150000), 0x1B6082),
        ("T051", 0x156082, ColorTransform::Green(0), 0x150082),
        ("T052", 0x156082, ColorTransform::Green(50000), 0x15BC82),
        ("T053", 0x156082, ColorTransform::Green(100000), 0x15FF82),
        ("T054", 0x156082, ColorTransform::GreenOff(-25000), 0x150082),
        ("T055", 0x156082, ColorTransform::GreenOff(25000), 0x15A382),
        ("T056", 0x156082, ColorTransform::GreenMod(50000), 0x154482),
        ("T057", 0x156082, ColorTransform::GreenMod(150000), 0x157482),
        ("T058", 0x156082, ColorTransform::Blue(0), 0x156000),
        ("T059", 0x156082, ColorTransform::Blue(50000), 0x1560BC),
        ("T060", 0x156082, ColorTransform::Blue(100000), 0x1560FF),
        ("T061", 0x156082, ColorTransform::BlueOff(-25000), 0x156000),
        ("T062", 0x156082, ColorTransform::BlueOff(25000), 0x1560B7),
        ("T063", 0x156082, ColorTransform::BlueMod(50000), 0x15605E),
        ("T064", 0x156082, ColorTransform::BlueMod(150000), 0x15609D),
        ("T110", 0xE97132, ColorTransform::Red(0), 0x007132),
        ("T111", 0xE97132, ColorTransform::Red(50000), 0xBC7132),
        ("T112", 0xE97132, ColorTransform::Red(100000), 0xFF7132),
        ("T113", 0xE97132, ColorTransform::RedOff(-25000), 0xC67132),
        ("T114", 0xE97132, ColorTransform::RedOff(25000), 0xFF7132),
        ("T115", 0xE97132, ColorTransform::RedMod(50000), 0xAB7132),
        ("T116", 0xE97132, ColorTransform::RedMod(150000), 0xFF7132),
        ("T117", 0xE97132, ColorTransform::Green(0), 0xE90032),
        ("T118", 0xE97132, ColorTransform::Green(50000), 0xE9BC32),
        ("T119", 0xE97132, ColorTransform::Green(100000), 0xE9FF32),
        ("T120", 0xE97132, ColorTransform::GreenOff(-25000), 0xE90032),
        ("T121", 0xE97132, ColorTransform::GreenOff(25000), 0xE9AC32),
        ("T122", 0xE97132, ColorTransform::GreenMod(50000), 0xE95132),
        ("T123", 0xE97132, ColorTransform::GreenMod(150000), 0xE98832),
        ("T124", 0xE97132, ColorTransform::Blue(0), 0xE97100),
        ("T125", 0xE97132, ColorTransform::Blue(50000), 0xE971BC),
        ("T126", 0xE97132, ColorTransform::Blue(100000), 0xE971FF),
        ("T127", 0xE97132, ColorTransform::BlueOff(-25000), 0xE97100),
        ("T128", 0xE97132, ColorTransform::BlueOff(25000), 0xE97191),
        ("T129", 0xE97132, ColorTransform::BlueMod(50000), 0xE97122),
        ("T130", 0xE97132, ColorTransform::BlueMod(150000), 0xE9713E),
        ("T176", 0x0F9ED5, ColorTransform::Red(0), 0x009ED5),
        ("T177", 0x0F9ED5, ColorTransform::Red(50000), 0xBC9ED5),
        ("T178", 0x0F9ED5, ColorTransform::Red(100000), 0xFF9ED5),
        ("T179", 0x0F9ED5, ColorTransform::RedOff(-25000), 0x009ED5),
        ("T180", 0x0F9ED5, ColorTransform::RedOff(25000), 0x8A9ED5),
        ("T181", 0x0F9ED5, ColorTransform::RedMod(50000), 0x089ED5),
        ("T182", 0x0F9ED5, ColorTransform::RedMod(150000), 0x149ED5),
        ("T183", 0x0F9ED5, ColorTransform::Green(0), 0x0F00D5),
        ("T184", 0x0F9ED5, ColorTransform::Green(50000), 0x0FBCD5),
        ("T185", 0x0F9ED5, ColorTransform::Green(100000), 0x0FFFD5),
        ("T186", 0x0F9ED5, ColorTransform::GreenOff(-25000), 0x0F55D5),
        ("T187", 0x0F9ED5, ColorTransform::GreenOff(25000), 0x0FCAD5),
        ("T188", 0x0F9ED5, ColorTransform::GreenMod(50000), 0x0F73D5),
        ("T189", 0x0F9ED5, ColorTransform::GreenMod(150000), 0x0FBED5),
        ("T190", 0x0F9ED5, ColorTransform::Blue(0), 0x0F9E00),
        ("T191", 0x0F9ED5, ColorTransform::Blue(50000), 0x0F9EBC),
        ("T192", 0x0F9ED5, ColorTransform::Blue(100000), 0x0F9EFF),
        ("T193", 0x0F9ED5, ColorTransform::BlueOff(-25000), 0x0F9EAD),
        ("T194", 0x0F9ED5, ColorTransform::BlueOff(25000), 0x0F9EF5),
        ("T195", 0x0F9ED5, ColorTransform::BlueMod(50000), 0x0F9E9C),
        ("T196", 0x0F9ED5, ColorTransform::BlueMod(150000), 0x0F9EFF),
        ("T242", 0x0E2841, ColorTransform::Red(0), 0x002841),
        ("T243", 0x0E2841, ColorTransform::Red(50000), 0xBC2841),
        ("T244", 0x0E2841, ColorTransform::Red(100000), 0xFF2841),
        ("T245", 0x0E2841, ColorTransform::RedOff(-25000), 0x002841),
        ("T246", 0x0E2841, ColorTransform::RedOff(25000), 0x8A2841),
        ("T247", 0x0E2841, ColorTransform::RedMod(50000), 0x072841),
        ("T248", 0x0E2841, ColorTransform::RedMod(150000), 0x132841),
        ("T249", 0x0E2841, ColorTransform::Green(0), 0x0E0041),
        ("T250", 0x0E2841, ColorTransform::Green(50000), 0x0EBC41),
        ("T251", 0x0E2841, ColorTransform::Green(100000), 0x0EFF41),
        ("T252", 0x0E2841, ColorTransform::GreenOff(-25000), 0x0E0041),
        ("T253", 0x0E2841, ColorTransform::GreenOff(25000), 0x0E8E41),
        ("T254", 0x0E2841, ColorTransform::GreenMod(50000), 0x0E1A41),
        ("T255", 0x0E2841, ColorTransform::GreenMod(150000), 0x0E3241),
        ("T256", 0x0E2841, ColorTransform::Blue(0), 0x0E2800),
        ("T257", 0x0E2841, ColorTransform::Blue(50000), 0x0E28BC),
        ("T258", 0x0E2841, ColorTransform::Blue(100000), 0x0E28FF),
        ("T259", 0x0E2841, ColorTransform::BlueOff(-25000), 0x0E2800),
        ("T260", 0x0E2841, ColorTransform::BlueOff(25000), 0x0E2896),
        ("T261", 0x0E2841, ColorTransform::BlueMod(50000), 0x0E282D),
        ("T262", 0x0E2841, ColorTransform::BlueMod(150000), 0x0E2850),
        ("T308", 0xE8E8E8, ColorTransform::Red(0), 0x00E8E8),
        ("T309", 0xE8E8E8, ColorTransform::Red(50000), 0xBCE8E8),
        ("T310", 0xE8E8E8, ColorTransform::Red(100000), 0xFFE8E8),
        ("T311", 0xE8E8E8, ColorTransform::RedOff(-25000), 0xC5E8E8),
        ("T312", 0xE8E8E8, ColorTransform::RedOff(25000), 0xFFE8E8),
        ("T313", 0xE8E8E8, ColorTransform::RedMod(50000), 0xAAE8E8),
        ("T314", 0xE8E8E8, ColorTransform::RedMod(150000), 0xFFE8E8),
        ("T315", 0xE8E8E8, ColorTransform::Green(0), 0xE800E8),
        ("T316", 0xE8E8E8, ColorTransform::Green(50000), 0xE8BCE8),
        ("T317", 0xE8E8E8, ColorTransform::Green(100000), 0xE8FFE8),
        ("T318", 0xE8E8E8, ColorTransform::GreenOff(-25000), 0xE8C5E8),
        ("T319", 0xE8E8E8, ColorTransform::GreenOff(25000), 0xE8FFE8),
        ("T320", 0xE8E8E8, ColorTransform::GreenMod(50000), 0xE8AAE8),
        ("T321", 0xE8E8E8, ColorTransform::GreenMod(150000), 0xE8FFE8),
        ("T322", 0xE8E8E8, ColorTransform::Blue(0), 0xE8E800),
        ("T323", 0xE8E8E8, ColorTransform::Blue(50000), 0xE8E8BC),
        ("T324", 0xE8E8E8, ColorTransform::Blue(100000), 0xE8E8FF),
        ("T325", 0xE8E8E8, ColorTransform::BlueOff(-25000), 0xE8E8C5),
        ("T326", 0xE8E8E8, ColorTransform::BlueOff(25000), 0xE8E8FF),
        ("T327", 0xE8E8E8, ColorTransform::BlueMod(50000), 0xE8E8AA),
        ("T328", 0xE8E8E8, ColorTransform::BlueMod(150000), 0xE8E8FF),
    ];
    check(rows);
}

/// inv inverts the linear-light channels.
#[test]
fn inv_is_linear() {
    let rows: &[Row] = &[
        ("T008", 0x156082, ColorTransform::Inv, 0xFEF1E4),
        ("T074", 0xE97132, ColorTransform::Inv, 0x77ECFB),
        ("T140", 0x0F9ED5, ColorTransform::Inv, 0xFED49C),
        ("T206", 0x0E2841, ColorTransform::Inv, 0xFFFDF9),
        ("T272", 0xE8E8E8, ColorTransform::Inv, 0x7A7A7A),
    ];
    check(rows);
}

/// gray uses Rec.709 weights on the sRGB values.
#[test]
fn gray_uses_rec709_weights() {
    let rows: &[Row] = &[
        ("T009", 0x156082, ColorTransform::Gray, 0x535353),
        ("T075", 0xE97132, ColorTransform::Gray, 0x868686),
        ("T141", 0x0F9ED5, ColorTransform::Gray, 0x848484),
        ("T207", 0x0E2841, ColorTransform::Gray, 0x242424),
        ("T273", 0xE8E8E8, ColorTransform::Gray, 0xE8E8E8),
    ];
    check(rows);
}

/// sat/satMod/satOff: saturation is not clamped to 1 before HSL -> RGB; the channels clamp.
#[test]
fn saturation_above_one_is_not_clamped() {
    let rows: &[Row] = &[
        ("T026", 0x156082, ColorTransform::Sat(0), 0x4B4B4B),
        ("T027", 0x156082, ColorTransform::Sat(50000), 0x265A71),
        ("T028", 0x156082, ColorTransform::Sat(100000), 0x006897),
        ("T029", 0x156082, ColorTransform::SatOff(-50000), 0x3B525C),
        ("T030", 0x156082, ColorTransform::SatOff(-25000), 0x28596F),
        ("T031", 0x156082, ColorTransform::SatOff(25000), 0x026795),
        ("T032", 0x156082, ColorTransform::SatMod(50000), 0x305667),
        ("T033", 0x156082, ColorTransform::SatMod(150000), 0x006A9D),
        ("T034", 0x156082, ColorTransform::SatMod(200000), 0x0074B9),
        ("T092", 0xE97132, ColorTransform::Sat(0), 0x8E8E8E),
        ("T093", 0xE97132, ColorTransform::Sat(50000), 0xC67C55),
        ("T094", 0xE97132, ColorTransform::Sat(100000), 0xFF6A1C),
        ("T095", 0xE97132, ColorTransform::SatOff(-50000), 0xB0836B),
        ("T096", 0xE97132, ColorTransform::SatOff(-25000), 0xCD7A4E),
        ("T097", 0xE97132, ColorTransform::SatOff(25000), 0xFF6816),
        ("T098", 0xE97132, ColorTransform::SatMod(50000), 0xBB7F60),
        ("T099", 0xE97132, ColorTransform::SatMod(150000), 0xFF6304),
        ("T100", 0xE97132, ColorTransform::SatMod(200000), 0xFF5400),
        ("T158", 0x0F9ED5, ColorTransform::Sat(0), 0x727272),
        ("T159", 0x0F9ED5, ColorTransform::Sat(50000), 0x398BAB),
        ("T160", 0x0F9ED5, ColorTransform::Sat(100000), 0x00A5E4),
        ("T161", 0x0F9ED5, ColorTransform::SatOff(-50000), 0x48859C),
        ("T162", 0x0F9ED5, ColorTransform::SatOff(-25000), 0x2C91B9),
        ("T163", 0x0F9ED5, ColorTransform::SatOff(25000), 0x00ABF2),
        ("T164", 0x0F9ED5, ColorTransform::SatMod(50000), 0x4188A4),
        ("T165", 0x0F9ED5, ColorTransform::SatMod(150000), 0x00B4FF),
        ("T166", 0x0F9ED5, ColorTransform::SatMod(200000), 0x00CAFF),
        ("T224", 0x0E2841, ColorTransform::Sat(0), 0x272727),
        ("T225", 0x0E2841, ColorTransform::Sat(50000), 0x14283B),
        ("T226", 0x0E2841, ColorTransform::Sat(100000), 0x00284F),
        ("T227", 0x0E2841, ColorTransform::SatOff(-50000), 0x22282D),
        ("T228", 0x0E2841, ColorTransform::SatOff(-25000), 0x182837),
        ("T229", 0x0E2841, ColorTransform::SatOff(25000), 0x04284B),
        ("T230", 0x0E2841, ColorTransform::SatMod(50000), 0x1B2834),
        ("T231", 0x0E2841, ColorTransform::SatMod(150000), 0x01284E),
        ("T232", 0x0E2841, ColorTransform::SatMod(200000), 0x00295B),
    ];
    check(rows);
}

/// Already right today: tint/shade/lumMod/lumOff must not move.
#[test]
fn tint_shade_lum_unchanged() {
    let rows: &[Row] = &[
        ("T001", 0x156082, ColorTransform::Tint(25000), 0xE1E4E8),
        ("T002", 0x156082, ColorTransform::Tint(50000), 0xBCC5CD),
        ("T003", 0x156082, ColorTransform::Tint(75000), 0x8A9DAD),
        ("T004", 0x156082, ColorTransform::Shade(25000), 0x063043),
        ("T005", 0x156082, ColorTransform::Shade(50000), 0x0C445E),
        ("T006", 0x156082, ColorTransform::Shade(75000), 0x115472),
        ("T038", 0x156082, ColorTransform::LumOff(-25000), 0x030F14),
        ("T039", 0x156082, ColorTransform::LumOff(20000), 0x23A1DA),
        ("T040", 0x156082, ColorTransform::LumOff(40000), 0x7AC7E9),
        ("T041", 0x156082, ColorTransform::LumMod(25000), 0x051820),
        ("T042", 0x156082, ColorTransform::LumMod(50000), 0x0B3041),
        ("T043", 0x156082, ColorTransform::LumMod(75000), 0x104862),
        ("T067", 0xE97132, ColorTransform::Tint(25000), 0xFAE6E2),
        ("T068", 0xE97132, ColorTransform::Tint(50000), 0xF4C9BE),
        ("T069", 0xE97132, ColorTransform::Tint(75000), 0xEFA58F),
        ("T070", 0xE97132, ColorTransform::Shade(25000), 0x7D3916),
        ("T071", 0xE97132, ColorTransform::Shade(50000), 0xAB5122),
        ("T072", 0xE97132, ColorTransform::Shade(75000), 0xCD632B),
        ("T104", 0xE97132, ColorTransform::LumOff(-25000), 0x8C3A0F),
        ("T105", 0xE97132, ColorTransform::LumOff(20000), 0xF3B18E),
        ("T106", 0xE97132, ColorTransform::LumOff(40000), 0xFDF1EA),
        ("T107", 0xE97132, ColorTransform::LumMod(25000), 0x401A07),
        ("T108", 0xE97132, ColorTransform::LumMod(50000), 0x80350E),
        ("T109", 0xE97132, ColorTransform::LumMod(75000), 0xC04F15),
        ("T133", 0x0F9ED5, ColorTransform::Tint(25000), 0xE1ECF5),
        ("T134", 0x0F9ED5, ColorTransform::Tint(50000), 0xBCD6EB),
        ("T135", 0x0F9ED5, ColorTransform::Tint(75000), 0x8ABDE0),
        ("T136", 0x0F9ED5, ColorTransform::Shade(25000), 0x045371),
        ("T137", 0x0F9ED5, ColorTransform::Shade(50000), 0x08739C),
        ("T138", 0x0F9ED5, ColorTransform::Shade(75000), 0x0C8BBB),
        ("T170", 0x0F9ED5, ColorTransform::LumOff(-25000), 0x07465E),
        ("T171", 0x0F9ED5, ColorTransform::LumOff(20000), 0x57C8F3),
        ("T172", 0x0F9ED5, ColorTransform::LumOff(40000), 0xB6E7FA),
        ("T173", 0x0F9ED5, ColorTransform::LumMod(25000), 0x042735),
        ("T174", 0x0F9ED5, ColorTransform::LumMod(50000), 0x084F6A),
        ("T175", 0x0F9ED5, ColorTransform::LumMod(75000), 0x0B76A0),
        ("T199", 0x0E2841, ColorTransform::Tint(25000), 0xE1E1E2),
        ("T200", 0x0E2841, ColorTransform::Tint(50000), 0xBCBDC0),
        ("T201", 0x0E2841, ColorTransform::Tint(75000), 0x8A8D93),
        ("T202", 0x0E2841, ColorTransform::Shade(25000), 0x04101E),
        ("T203", 0x0E2841, ColorTransform::Shade(50000), 0x071A2D),
        ("T204", 0x0E2841, ColorTransform::Shade(75000), 0x0B2238),
        ("T236", 0x0E2841, ColorTransform::LumOff(-25000), 0x000000),
        ("T237", 0x0E2841, ColorTransform::LumOff(20000), 0x205C95),
        ("T238", 0x0E2841, ColorTransform::LumOff(40000), 0x448FD7),
        ("T239", 0x0E2841, ColorTransform::LumMod(25000), 0x030A10),
        ("T240", 0x0E2841, ColorTransform::LumMod(50000), 0x071420),
        ("T241", 0x0E2841, ColorTransform::LumMod(75000), 0x0B1E31),
        ("T265", 0xE8E8E8, ColorTransform::Tint(25000), 0xFAFAFA),
        ("T266", 0xE8E8E8, ColorTransform::Tint(50000), 0xF4F4F4),
        ("T267", 0xE8E8E8, ColorTransform::Tint(75000), 0xEEEEEE),
        ("T268", 0xE8E8E8, ColorTransform::Shade(25000), 0x7C7C7C),
        ("T269", 0xE8E8E8, ColorTransform::Shade(50000), 0xAAAAAA),
        ("T270", 0xE8E8E8, ColorTransform::Shade(75000), 0xCCCCCC),
        ("T302", 0xE8E8E8, ColorTransform::LumOff(-25000), 0xA8A8A8),
        ("T303", 0xE8E8E8, ColorTransform::LumOff(20000), 0xFFFFFF),
        ("T304", 0xE8E8E8, ColorTransform::LumOff(40000), 0xFFFFFF),
        ("T305", 0xE8E8E8, ColorTransform::LumMod(25000), 0x3A3A3A),
        ("T306", 0xE8E8E8, ColorTransform::LumMod(50000), 0x747474),
        ("T307", 0xE8E8E8, ColorTransform::LumMod(75000), 0xAEAEAE),
        ("T344", 0xE8E8E8, ColorTransform::LumMod(75000), 0xAEAEAE),
        ("T345", 0xE8E8E8, ColorTransform::LumMod(50000), 0x747474),
        ("T349", 0x0E2841, ColorTransform::LumMod(75000), 0x0B1E31),
        ("T350", 0x0E2841, ColorTransform::LumMod(50000), 0x071420),
        ("T354", 0x156082, ColorTransform::LumMod(75000), 0x104862),
        ("T355", 0x156082, ColorTransform::LumMod(50000), 0x0B3041),
        ("T359", 0xE97132, ColorTransform::LumMod(75000), 0xC04F15),
        ("T360", 0xE97132, ColorTransform::LumMod(50000), 0x80350E),
        ("T369", 0x0F9ED5, ColorTransform::LumMod(75000), 0x0B76A0),
        ("T370", 0x0F9ED5, ColorTransform::LumMod(50000), 0x084F6A),
        ("T389", 0x156082, ColorTransform::Shade(76000), 0x115472),
        ("T390", 0x156082, ColorTransform::Tint(77000), 0x8599AA),
    ];
    check(rows);
}
