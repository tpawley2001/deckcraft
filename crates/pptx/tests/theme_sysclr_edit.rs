//! System colour metadata follows theme edits through the model API.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_color::{Rgba, SchemeSlot};
use deckcraft_model::{defaults, theme::theme_variants};

#[test]
fn editing_one_slot_keeps_other_system_slots_in_every_master_theme() {
    let mut p = defaults::new_presentation(None);
    let master = Arc::make_mut(&mut p.masters[0]);
    master.theme.colors.set_system(SchemeSlot::Dk1, "windowText".into(), Rgba::rgb(31, 31, 31));
    master.theme.colors.set_system(SchemeSlot::Lt1, "window".into(), Rgba::WHITE);
    p.notes_master = Some(p.masters[0].clone());
    p.handout_master = Some(p.masters[0].clone());
    let bytes = deckcraft_pptx::export(&p).expect("initial export");
    let mut p = deckcraft_pptx::import(&bytes).expect("import system colours");
    let edit = |master: &mut Arc<deckcraft_model::Master>| {
        let scheme = &mut Arc::make_mut(master).theme.colors;
        // Reapplying an unchanged colour retains its system identity.
        scheme.set(SchemeSlot::Lt1, Rgba::WHITE);
        assert_eq!(scheme.system_color(SchemeSlot::Lt1), Some("window"));
        scheme.set(SchemeSlot::Dk1, Rgba::rgb(0x10, 0x20, 0x30));
        assert_eq!(scheme.system_color(SchemeSlot::Dk1), None);
    };
    for master in &mut p.masters {
        edit(master);
    }
    edit(p.notes_master.as_mut().expect("notes master"));
    edit(p.handout_master.as_mut().expect("handout master"));
    let bytes = deckcraft_pptx::export(&p).expect("edited export");
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
    let mut themes = 0;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("entry");
        if entry.name().starts_with("ppt/theme/theme") && entry.name().ends_with(".xml") {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).expect("theme xml");
            assert!(xml.contains(r#"<a:dk1><a:srgbClr val="102030"/></a:dk1>"#), "{xml}");
            assert!(xml.contains(r#"<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>"#), "{xml}");
            themes += 1;
        }
    }
    assert_eq!(themes, p.masters.len() + 2);
}

#[test]
fn dark_variant_clears_system_names_only_for_changed_slots() {
    let mut theme = deckcraft_model::theme::Theme { name: "Imported".into(), ..Default::default() };
    theme.colors.set_system(SchemeSlot::Dk1, "windowText".into(), Rgba::BLACK);
    theme.colors.set_system(SchemeSlot::Lt1, "window".into(), Rgba::WHITE);
    let variants = theme_variants(&theme);
    assert_eq!(variants[1].system_color(SchemeSlot::Dk1), Some("windowText"));
    assert_eq!(variants[3].get(SchemeSlot::Dk1), Rgba::WHITE);
    assert_eq!(variants[3].system_color(SchemeSlot::Dk1), None);
    assert_eq!(variants[3].system_color(SchemeSlot::Lt1), None);
}

#[test]
fn system_names_serialize_and_old_schemes_still_load() {
    let mut scheme = deckcraft_model::theme::Theme::default().colors;
    let old = serde_json::to_value(&scheme).expect("serialize default");
    assert!(old.get("systemColors").is_none());
    assert_eq!(serde_json::from_value::<deckcraft_color::ColorScheme>(old).expect("legacy scheme"), scheme);
    scheme.set_system(SchemeSlot::Dk1, "windowText".into(), Rgba::rgb(31, 31, 31));
    let value = serde_json::to_value(&scheme).expect("serialize system colours");
    assert_eq!(serde_json::from_value::<deckcraft_color::ColorScheme>(value).expect("system scheme"), scheme);
}
