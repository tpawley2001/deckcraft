//! A latched plain WMF keeps its frame when the file sets a viewport or map mode after its last drawing record.

use crate::parse;

fn wrec(func: u16, params: &[i16]) -> Vec<u8> {
    let words = (3 + params.len()) as u32;
    let mut v = words.to_le_bytes().to_vec();
    v.extend(func.to_le_bytes());
    params.iter().for_each(|p| v.extend(p.to_le_bytes()));
    v
}

fn plain_wmf(records: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = records.concat();
    let eof = wrec(0, &[]);
    let total = (18 + body.len() + eof.len()) / 2;
    let mut f = Vec::new();
    for w in [1u16, 9, 0x300] {
        f.extend(w.to_le_bytes());
    }
    f.extend((total as u32).to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(0u32.to_le_bytes());
    f.extend(0u16.to_le_bytes());
    f.extend(body);
    f.extend(eof);
    f
}

#[test]
fn trailing_viewport_and_map_mode_keep_the_latched_frame() {
    let mut r = vec![
        wrec(0x0103, &[8]),
        wrec(0x020B, &[0, 0]),
        wrec(0x020C, &[758, 969]),
        // RECTANGLE (bottom, right, top, left).
        wrec(0x041B, &[658, 869, 100, 100]),
    ];
    let clean = parse(&plain_wmf(&r)).unwrap();
    r.extend([wrec(0x020E, &[-3464, 19720]), wrec(0x020D, &[27521, 1]), wrec(0x0103, &[1])]);
    let tail = parse(&plain_wmf(&r)).unwrap();
    assert_eq!((clean.width, clean.height), (969.0, 758.0));
    assert_eq!((tail.width, tail.height), (clean.width, clean.height));
    assert_eq!(format!("{:?}", tail.items), format!("{:?}", clean.items));
}
