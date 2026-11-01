//! A copied text range carries the media its paragraphs and runs reference (picture bullets), so
//! pasting it into another presentation keeps them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::text::Bullet;
use deckcraft_model::{MediaId, ShapeId};
use serde_json::json;

/// Insert a two-paragraph box and give its second paragraph a picture bullet; returns (shape, media).
fn source(s: &mut Session) -> (ShapeId, MediaId) {
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 10, 300, 80], "text": "one\ntwo"})).unwrap();
    let id = ShapeId(u32::try_from(r["id"].as_u64().unwrap()).unwrap());
    let media = s.edit(|doc, _| Ok(doc.add_media("bullet.png", "image/png", vec![9, 8, 7]).unwrap())).unwrap();
    s.edit(|doc, sel| {
        let shapes = deckcraft_engine::shapes_mut(doc, sel).unwrap();
        let sh = deckcraft_model::find_shape_mut(shapes, id).unwrap();
        sh.text.as_mut().unwrap().paragraphs[1].props.bullet = Some(Bullet::Picture { media });
        Ok(())
    })
    .unwrap();
    (id, media)
}

fn copy_second_paragraph(s: &mut Session, id: ShapeId) {
    s.execute("text.edit", &json!({"id": id.0})).unwrap();
    s.execute("text.select", &json!({"anchor": [0, 3], "caret": [1, 3]})).unwrap();
    s.execute("edit.copy", &json!({})).unwrap();
    s.execute("edit.deselect", &json!({})).unwrap();
}

/// Open `dest` as a new document and start editing a fresh, empty text box in it.
fn open_and_edit(s: &mut Session, dest: deckcraft_model::Presentation) -> ShapeId {
    s.add_document(deckcraft_engine::DocState::new(dest, None, "Destination".into()));
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 10, 300, 80], "text": ""})).unwrap();
    let id = ShapeId(u32::try_from(r["id"].as_u64().unwrap()).unwrap());
    s.execute("text.edit", &json!({"id": id.0})).unwrap();
    id
}

fn picture_bullets(s: &Session, id: ShapeId) -> Vec<MediaId> {
    let body = s.doc().unwrap().shape(id).unwrap().text.clone().unwrap();
    body.paragraphs
        .iter()
        .filter_map(|p| match &p.props.bullet {
            Some(Bullet::Picture { media }) => Some(*media),
            _ => None,
        })
        .collect()
}

#[test]
fn copy_puts_the_bullet_picture_on_the_clipboard() {
    let mut s = Session::with_new();
    let (id, media) = source(&mut s);
    copy_second_paragraph(&mut s, id);
    let m: Vec<_> = s.clipboard.media.iter().map(|m| (m.id, m.data.as_slice().to_vec())).collect();
    assert_eq!(m, vec![(media, vec![9, 8, 7])]);
}

#[test]
fn paste_into_another_deck_brings_the_picture() {
    let mut s = Session::with_new();
    let (id, _) = source(&mut s);
    copy_second_paragraph(&mut s, id);
    let dst = open_and_edit(&mut s, deckcraft_model::defaults::new_presentation(None));
    s.execute("edit.paste", &json!({})).unwrap();
    let bullets = picture_bullets(&s, dst);
    assert_eq!(bullets.len(), 1);
    let item = s.doc().unwrap().doc.media(bullets[0]).expect("bullet picture is in the destination deck");
    assert_eq!(item.data.as_slice(), &[9, 8, 7]);
}

#[test]
fn colliding_media_id_is_remapped_and_destination_item_kept() {
    let mut s = Session::with_new();
    let (id, media) = source(&mut s);
    copy_second_paragraph(&mut s, id);
    let mut dest = deckcraft_model::defaults::new_presentation(None);
    dest.media.push(deckcraft_model::MediaItem {
        id: media,
        name: "other.png".into(),
        content_type: "image/png".into(),
        data: std::sync::Arc::new(vec![1, 1, 1]),
        link: None,
    });
    dest.next_id = dest.next_id.max(media.0);
    let dst = open_and_edit(&mut s, dest);
    s.execute("edit.paste", &json!({})).unwrap();
    let bullets = picture_bullets(&s, dst);
    assert_eq!(bullets.len(), 1);
    assert_ne!(bullets[0], media);
    let doc = &s.doc().unwrap().doc;
    assert_eq!(doc.media(bullets[0]).unwrap().data.as_slice(), &[9, 8, 7]);
    assert_eq!(doc.media(media).unwrap().data.as_slice(), &[1, 1, 1]);
}

#[test]
fn paste_in_the_same_deck_adds_no_media() {
    let mut s = Session::with_new();
    let (id, media) = source(&mut s);
    copy_second_paragraph(&mut s, id);
    let before = s.doc().unwrap().doc.media.len();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [10, 200, 300, 80], "text": ""})).unwrap();
    let dst = ShapeId(u32::try_from(r["id"].as_u64().unwrap()).unwrap());
    s.execute("text.edit", &json!({"id": dst.0})).unwrap();
    s.execute("edit.paste", &json!({})).unwrap();
    assert_eq!(s.doc().unwrap().doc.media.len(), before);
    assert_eq!(picture_bullets(&s, dst), vec![media]);
}

#[test]
fn undo_removes_the_pasted_text() {
    let mut s = Session::with_new();
    let (id, _) = source(&mut s);
    copy_second_paragraph(&mut s, id);
    let dst = open_and_edit(&mut s, deckcraft_model::defaults::new_presentation(None));
    let before = s.doc().unwrap().shape(dst).unwrap().text.as_ref().map(deckcraft_model::text::TextBody::text).unwrap_or_default();
    s.execute("edit.paste", &json!({})).unwrap();
    s.execute("edit.undo", &json!({})).unwrap();
    let after = s.doc().unwrap().shape(dst).unwrap().text.as_ref().map(deckcraft_model::text::TextBody::text).unwrap_or_default();
    assert_eq!(after, before);
}
