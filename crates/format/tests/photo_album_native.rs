use deckcraft_model::{PhotoAlbum, Presentation, Shape, ShapeId, defaults};
use std::sync::Arc;

#[test]
fn album_and_individual_photo_flags_survive_json_and_native_saves() {
    let mut p = defaults::new_presentation(None);
    p.photo_album = Some(PhotoAlbum { layout: Some("4pic".into()), frame: Some("frameStyle3".into()), bw: Some(true), show_captions: Some(false) });
    Arc::make_mut(&mut p.slides[0]).shapes = [Some(true), Some(false), None]
        .into_iter()
        .enumerate()
        .map(|(i, flag)| Shape { id: ShapeId(1000 + i as u32), is_photo: flag, ..Default::default() })
        .collect();
    let json = serde_json::to_vec(&p).unwrap();
    let from_json: Presentation = serde_json::from_slice(&json).unwrap();
    assert_eq!(p, from_json);
    let from_native = deckcraft_format::load(&deckcraft_format::save(&from_json).unwrap()).unwrap();
    assert_eq!(p.photo_album, from_native.photo_album);
    assert_eq!(from_native.slides[0].shapes.len(), 3);
    let flags: Vec<_> = from_native.slides[0].shapes.iter().map(|s| s.is_photo).collect();
    assert_eq!(flags, [Some(true), Some(false), None]);
    let old: Presentation = serde_json::from_str("{}").unwrap();
    assert!(old.photo_album.is_none());
    let old: Shape = serde_json::from_str("{}").unwrap();
    assert!(old.is_photo.is_none());
}
