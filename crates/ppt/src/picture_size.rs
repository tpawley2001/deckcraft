//! Raster header dimensions, without decoding or allocating pixel storage.

pub(crate) fn read(data: &[u8]) -> Option<(f64, f64)> {
    let le16 = |at: usize| Some(u16::from_le_bytes(data.get(at..at.checked_add(2)?)?.try_into().ok()?));
    let le32 = |at: usize| Some(u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let be32 = |at: usize| Some(u32::from_be_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let (w, h) = if data.starts_with(b"\x89PNG\r\n\x1a\n") && data.get(12..16)? == b"IHDR" {
        (be32(16)?, be32(20)?)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        (u32::from(le16(6)?), u32::from(le16(8)?))
    } else if data.starts_with(b"BM") {
        match le32(14)? {
            12 => (u32::from(le16(18)?), u32::from(le16(20)?)),
            n if n >= 40 => {
                let w = le32(18)? as i32;
                let h = le32(22)? as i32;
                (u32::try_from(w).ok()?, h.unsigned_abs())
            }
            _ => return None,
        }
    } else if data.starts_with(&[0xff, 0xd8]) {
        jpeg(data)?
    } else {
        return None;
    };
    (w > 0 && h > 0).then_some((f64::from(w), f64::from(h)))
}

fn jpeg(mut data: &[u8]) -> Option<(u32, u32)> {
    data = data.get(2..)?;
    loop {
        if *data.first()? != 0xff {
            return None;
        }
        while data.first() == Some(&0xff) {
            data = data.get(1..)?;
        }
        let marker = *data.first()?;
        data = data.get(1..)?;
        match marker {
            0xd9 | 0xda | 0x00 => return None,
            0x01 | 0xd0..=0xd8 => continue,
            _ => {}
        }
        let len = usize::from(u16::from_be_bytes(data.get(..2)?.try_into().ok()?));
        if len < 2 {
            return None;
        }
        let segment = data.get(..len)?;
        if matches!(marker, 0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf) {
            let h = u16::from_be_bytes(segment.get(3..5)?.try_into().ok()?);
            let w = u16::from_be_bytes(segment.get(5..7)?.try_into().ok()?);
            return Some((u32::from(w), u32::from(h)));
        }
        data = data.get(len..)?;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::read;

    #[test]
    fn headers_and_truncation() {
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x28\0\0\0\x64";
        let gif = b"GIF89a\x28\0\x64\0";
        let jpeg = b"\xff\xd8\xff\xe0\0\x04ab\xff\xc0\0\x07\x08\0\x64\0\x28";
        let mut bmp = vec![0; 26];
        bmp[..2].copy_from_slice(b"BM");
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&40i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&(-100i32).to_le_bytes());
        for data in [png.as_slice(), gif.as_slice(), jpeg.as_slice(), bmp.as_slice()] {
            assert_eq!(read(data), Some((40.0, 100.0)));
            for end in 0..data.len() {
                assert_eq!(read(&data[..end]), None);
            }
        }
        assert_eq!(read(b"GIF89a\0\0\x64\0"), None);
        assert_eq!(read(b"\xff\xd8\xff\xe0\0\0"), None);
    }
    #[test]
    fn cover_overflow_is_clipped_by_shape() {
        use deckcraft_engine::render::{RenderOpts, render_slide};
        use deckcraft_model::style::{Fill, PictureFill, PictureMode};
        use deckcraft_model::{Presentation, Shape, ShapeId, Xfrm};
        let pixels = image::RgbImage::from_fn(40, 100, |_, y| image::Rgb(if y < 40 { [255, 0, 0] } else { [0, 0, 255] }));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(pixels).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let mut p = Presentation::default();
        let media = p.add_media("cover.png", "image/png", bytes.into_inner()).unwrap();
        let shape = Shape {
            id: ShapeId(900),
            xfrm: Some(Xfrm::new(100.0, 100.0, 100.0, 100.0)),
            fill: Some(Fill::Picture(PictureFill { media, mode: PictureMode::Stretch { fill_rect: [0.0, 0.0, 0.0, -1.5] }, ..Default::default() })),
            ..Default::default()
        };
        std::sync::Arc::make_mut(&mut p.slides[0]).shapes = vec![shape];
        let img = render_slide(&p, 0, &RenderOpts { scale: 1.0, ..Default::default() });
        assert_eq!(&img.pixel(150, 190)[..3], &[255, 0, 0]);
        assert_eq!(&img.pixel(150, 220)[..3], &[255, 255, 255]);
    }
}
