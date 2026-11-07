use deckcraft_model::{Kinsoku, ModifyVerifier, Presentation, defaults};

#[test]
fn verifier_kinsoku_and_kiosk_restart_survive_native_save() {
    let mut p = defaults::new_presentation(None);
    p.modify_verifier = Some(ModifyVerifier { attrs: vec![("algorithmName".into(), "SHA-512".into()), ("spinValue".into(), "100000".into())] });
    p.kinsoku = Some(Kinsoku { lang: None, inval_st_chars: "!)".into(), inval_end_chars: "([".into() });
    p.show.show_type = "kiosk".into();
    p.show.kiosk_restart_ms = Some(60000);
    let back = deckcraft_format::load(&deckcraft_format::save(&p).unwrap()).unwrap();
    assert_eq!(back.modify_verifier, p.modify_verifier);
    assert_eq!(back.kinsoku, p.kinsoku);
    assert_eq!(back.show.kiosk_restart_ms, Some(60000));
    let old: Presentation = serde_json::from_str("{}").unwrap();
    assert!(old.modify_verifier.is_none() && old.kinsoku.is_none() && old.show.kiosk_restart_ms.is_none());
}
