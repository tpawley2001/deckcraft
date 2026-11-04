//! Synthetic author identities stay attached to their comments when names and text change.
use deckcraft_model::{Comment, CommentAuthorIdentity, defaults};
use quick_xml::{NsReader, events::Event, name::ResolveResult};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
    sync::Arc,
};

const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const MODERN: &str = "http://schemas.microsoft.com/office/powerpoint/2018/8/main";
const PRESENCE: &str = "http://schemas.microsoft.com/office/powerpoint/2012/main";

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    z.by_name(name).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn elements(xml: &str, owner: (&str, &str), child: (&str, &str)) -> Vec<BTreeMap<String, String>> {
    let mut r = NsReader::from_str(xml);
    let mut path = Vec::new();
    let mut author_id = None;
    let mut found = Vec::new();
    loop {
        let (ns, event) = r.read_resolved_event().unwrap();
        let start = matches!(event, Event::Start(_));
        match event {
            Event::Start(e) | Event::Empty(e) => {
                let ResolveResult::Bound(ns) = ns else { panic!("namespace required") };
                let here = (String::from_utf8(ns.as_ref().to_vec()).unwrap(), String::from_utf8(e.local_name().as_ref().to_vec()).unwrap());
                if here == (P.into(), "cmAuthor".into()) {
                    author_id = e
                        .attributes()
                        .map(Result::unwrap)
                        .find(|a| a.key.as_ref() == b"id")
                        .map(|a| a.normalized_value(quick_xml::XmlVersion::default()).unwrap().into_owned());
                }
                if here == (child.0.into(), child.1.into()) && path.last() == Some(&(owner.0.into(), owner.1.into())) {
                    let mut attrs: BTreeMap<String, String> = e
                        .attributes()
                        .map(|a| {
                            let a = a.unwrap();
                            (
                                String::from_utf8(a.key.as_ref().to_vec()).unwrap(),
                                a.normalized_value(quick_xml::XmlVersion::default()).unwrap().into_owned(),
                            )
                        })
                        .collect();
                    if let Some(id) = &author_id {
                        attrs.insert("_legacyOwnerId".into(), id.clone());
                    }
                    found.push(attrs);
                }
                if start {
                    path.push(here);
                }
            }
            Event::End(_) => {
                path.pop().unwrap();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    found
}

#[test]
fn old_native_comment_without_metadata_keeps_generated_identity() {
    let c: Comment = serde_json::from_str(r#"{"author":"Alex","initials":"AX","text":"old native"}"#).unwrap();
    assert!(c.author_identity.is_none());
    let mut p = defaults::new_presentation(None);
    Arc::make_mut(&mut p.slides[0]).comments = vec![c];
    let first = deckcraft_pptx::export(&p).unwrap();
    let q = deckcraft_pptx::import(&first).unwrap();
    let second = deckcraft_pptx::export(&q).unwrap();
    let authors = |b: &[u8]| elements(&part(b, "ppt/authors.xml"), (MODERN, "authorLst"), (MODERN, "author"));
    assert_eq!(authors(&first), authors(&second));
}

#[test]
fn legacy_identity_and_presence_follow_edited_comments_and_replies() {
    let mut p = defaults::new_presentation(None);
    let comment = |id: &str, user: &str, provider: &str| Comment {
        author: "Alex".into(),
        initials: "AX".into(),
        text: id.into(),
        author_identity: Some(CommentAuthorIdentity {
            legacy_id: Some(id.into()),
            user_id: Some(user.into()),
            provider_id: Some(provider.into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut first = comment("17", "first&user@example.invalid", "Provider<One>");
    first.replies.push(comment("99", "second@example.invalid", "ProviderTwo"));
    Arc::make_mut(&mut p.slides[0]).comments = vec![first];
    // Remove only the modern comment part, so the legacy reader must obtain presence itself.
    let bytes = deckcraft_pptx::export(&p).unwrap();
    let mut z = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        if f.name() == "ppt/comments/modernComment1.xml" {
            continue;
        }
        out.start_file(f.name(), zip::write::SimpleFileOptions::default()).unwrap();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        out.write_all(&data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    let mut q = deckcraft_pptx::import(&bytes).unwrap();
    let comments = &mut Arc::make_mut(&mut q.slides[0]).comments;
    assert_eq!(comments.len(), 2);
    assert_eq!(comments[0].author_identity.as_ref().unwrap().user_id.as_deref(), Some("first&user@example.invalid"));
    comments[0].author = "Alex edited".into();
    comments[0].text = "edited text".into();
    let reply = comments[1].clone();
    comments[0].replies.push(reply);
    let q = serde_json::from_slice(&serde_json::to_vec(&q).unwrap()).unwrap();
    let bytes = deckcraft_pptx::export(&q).unwrap();
    let authors = elements(&part(&bytes, "ppt/authors.xml"), (MODERN, "authorLst"), (MODERN, "author"));
    assert_eq!(authors.len(), 2);
    let modern = part(&bytes, "ppt/comments/modernComment1.xml");
    let threads = elements(&modern, (MODERN, "cmLst"), (MODERN, "cm"));
    let replies = elements(&modern, (MODERN, "replyLst"), (MODERN, "reply"));
    assert_eq!(threads[0]["authorId"], authors[0]["id"]);
    assert_eq!(replies[0]["authorId"], authors[1]["id"]);
    assert_ne!(authors[0]["id"], authors[1]["id"]);
    let legacy = part(&bytes, "ppt/commentAuthors.xml");
    let presence = elements(&legacy, (P, "ext"), (PRESENCE, "presenceInfo"));
    let legacy_authors = elements(&legacy, (P, "cmAuthorLst"), (P, "cmAuthor"));
    for (name, user, provider) in [("Alex edited", "first&user@example.invalid", "Provider<One>"), ("Alex", "second@example.invalid", "ProviderTwo")]
    {
        let owner = legacy_authors.iter().find(|a| a["name"] == name).unwrap();
        let owned: Vec<_> = presence.iter().filter(|p| p["_legacyOwnerId"] == owner["id"]).collect();
        assert_eq!(owned.len(), 1);
        assert_eq!(owned[0]["userId"], user);
        assert_eq!(owned[0]["providerId"], provider);
    }
    for c in elements(&part(&bytes, "ppt/comments/comment1.xml"), (P, "cmLst"), (P, "cm")) {
        let author = legacy_authors.iter().find(|a| a["id"] == c["authorId"]).unwrap();
        assert!(author["lastIdx"].parse::<u32>().unwrap() >= c["idx"].parse::<u32>().unwrap());
    }
}

#[test]
fn modern_ids_and_distinct_providers_survive_two_saves() {
    let mut p = defaults::new_presentation(None);
    let ids = ["{11111111-1111-4111-8111-111111111111}", "{22222222-2222-4222-8222-222222222222}"];
    Arc::make_mut(&mut p.slides[0]).comments = ids
        .iter()
        .zip(["ProviderOne", "ProviderTwo"])
        .map(|(id, provider)| Comment {
            author: "Alex".into(),
            initials: "AX".into(),
            text: provider.into(),
            author_identity: Some(CommentAuthorIdentity {
                id: Some((*id).into()),
                user_id: Some("alex@example.invalid".into()),
                provider_id: Some(provider.into()),
                ..Default::default()
            }),
            ..Default::default()
        })
        .collect();
    for _ in 0..2 {
        p = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        p = deckcraft_pptx::import(&deckcraft_pptx::export(&p).unwrap()).unwrap();
    }
    let bytes = deckcraft_pptx::export(&p).unwrap();
    let authors = elements(&part(&bytes, "ppt/authors.xml"), (MODERN, "authorLst"), (MODERN, "author"));
    assert_eq!(authors.len(), 2);
    let comments = elements(&part(&bytes, "ppt/comments/modernComment1.xml"), (MODERN, "cmLst"), (MODERN, "cm"));
    for ((id, provider), comment) in ids.iter().zip(["ProviderOne", "ProviderTwo"]).zip(comments) {
        let author = authors.iter().find(|a| a["id"] == *id).unwrap();
        assert_eq!(author["providerId"], provider);
        assert_eq!(author["userId"], "alex@example.invalid");
        assert_eq!(comment["authorId"], *id);
    }
}
