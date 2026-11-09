//! Master text styles: an unset field at master level N comes from level N-1 (and so on down to
//! level 0), as PowerPoint resolves a `TextMasterStyleAtom`'s levels.

use super::*;

/// A body `TextMasterStyleAtom` body shaped like a real deck's: level 0 no bullet, 28 pt, font 1;
/// level 1 bullet on, bullet font 2, bullet size 75 %, 24 pt; level 2 only bullet char, bullet
/// size 100 %, left margin 544 and indent 400 (master units).
fn body_master_bytes() -> Vec<u8> {
    let mut b = Vec::new();
    let u16le = |b: &mut Vec<u8>, v: u16| b.extend_from_slice(&v.to_le_bytes());
    let u32le = |b: &mut Vec<u8>, v: u32| b.extend_from_slice(&v.to_le_bytes());
    u16le(&mut b, 3); // cLevels
    // Level 0 PF: hasBullet in mask (bit 0) with flag off; bulletChar (bit 7).
    u32le(&mut b, 0x0000_0081);
    u16le(&mut b, 0x0000); // bulletFlags
    u16le(&mut b, 0x2022); // bulletChar
    // Level 0 CF: font (bit 16) and size (bit 17).
    u32le(&mut b, 0x0003_0000);
    u16le(&mut b, 1); // fontRef
    u16le(&mut b, 28); // size
    // Level 1 PF: hasBullet, bulletHasFont, bulletHasSize (bits 0,1,3), bulletChar (7),
    // bulletFontRef (4), bulletSize (6).
    u32le(&mut b, 0x0000_00DB);
    u16le(&mut b, 0x000B); // bulletFlags: hasBullet, hasFont, hasSize
    u16le(&mut b, 0xF0B7); // bulletChar
    u16le(&mut b, 2); // bulletFontRef
    u16le(&mut b, 75); // bulletSize
    // Level 1 CF: size only.
    u32le(&mut b, 0x0002_0000);
    u16le(&mut b, 24);
    // Level 2 PF: bulletChar (7), bulletSize (6), leftMargin (8), indent (10).
    u32le(&mut b, 0x0000_05C0);
    u16le(&mut b, 0xF02D); // bulletChar
    u16le(&mut b, 100); // bulletSize
    u16le(&mut b, 544); // leftMargin
    u16le(&mut b, 400); // indent
    // Level 2 CF: nothing.
    u32le(&mut b, 0);
    b
}

fn sheet(bytes: &[u8]) -> StyleSheet {
    let rec = Rec { ver: 0, instance: ty::BODY as u16, kind: rt::TEXT_MASTER_STYLE, data: bytes, offset: 0 };
    let mut s = StyleSheet { types: vec![None; 9], ..Default::default() };
    s.types[ty::BODY as usize] = Some(read_master_style(&rec));
    s
}

#[test]
fn level_two_takes_bullet_and_size_from_level_one() {
    let bytes = body_master_bytes();
    let (pf, cf) = sheet(&bytes).resolve(ty::BODY, 2);
    assert_eq!(pf.has_bullet, Some(true), "bullet on, from level 1");
    assert_eq!(pf.bullet_font, Some(2), "bullet font from level 1");
    assert_eq!(cf.size, Some(24), "24 pt from level 1, not level 0's 28 pt");
}

#[test]
fn level_two_keeps_its_own_fields() {
    let bytes = body_master_bytes();
    let (pf, _) = sheet(&bytes).resolve(ty::BODY, 2);
    assert_eq!(pf.bullet_char, Some(0xF02D));
    assert_eq!(pf.bullet_size, Some(100));
    assert_eq!(pf.left_margin, Some(544));
    assert_eq!(pf.indent, Some(400));
}

#[test]
fn fields_no_level_above_sets_come_from_level_zero() {
    let bytes = body_master_bytes();
    let (_, cf) = sheet(&bytes).resolve(ty::BODY, 2);
    assert_eq!(cf.font, Some(1));
}

#[test]
fn levels_zero_and_one_are_unchanged() {
    let bytes = body_master_bytes();
    let s = sheet(&bytes);
    let (pf, cf) = s.resolve(ty::BODY, 0);
    assert_eq!((pf.has_bullet, pf.bullet_char, cf.size), (Some(false), Some(0x2022), Some(28)));
    let (pf, cf) = s.resolve(ty::BODY, 1);
    assert_eq!((pf.has_bullet, pf.bullet_char, pf.bullet_size, cf.size), (Some(true), Some(0xF0B7), Some(75), Some(24)));
}

#[test]
fn levels_beyond_the_atom_inherit_the_deepest_defined_level() {
    // The atom defines levels 0-2 only; level 4 resolves like level 2.
    let bytes = body_master_bytes();
    let s = sheet(&bytes);
    let (pf4, cf4) = s.resolve(ty::BODY, 4);
    assert_eq!((pf4.has_bullet, pf4.bullet_char, pf4.left_margin, cf4.size), (Some(true), Some(0xF02D), Some(544), Some(24)));
}
