//! Windows lists a variable font's named instances other than Regular, Italic, Bold and Bold Italic
//! as families of their own ("Segoe UI Variable Display Semibold", "Ubuntu Sans Medium"), and
//! documents name them that way. Bundled variable fonts already answer to those names; a variable
//! font found by the installed-font scan (not compiled in) must too, instead of the document drawing
//! in the missing-family stand-in.
//!
//! Fixture: tests/fixtures-var/variable-wght.ttf, family "DeckCraft Var", `wght` 100..900, named
//! instances Thin 100, Regular 400, Medium 500, SemiBold 600, ExtraBold 800 (built by
//! make_variable_font.py next to it, CC0).

#![cfg(not(target_arch = "wasm32"))]

use deckcraft_fonts::FontDb;

fn db() -> FontDb {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures-var");
    let db = FontDb::with_font_dirs(vec![dir]);
    db.set_system_fallback(false);
    db
}

#[test]
fn installed_variable_font_family_resolves() {
    // Guard: the family itself is found by the scan today.
    let db = db();
    assert!(db.has_family("DeckCraft Var"));
    let f = db.face("DeckCraft Var", "Regular");
    assert_eq!((f.family.as_str(), f.weight), ("DeckCraft Var", 400.0));
}

#[test]
fn installed_variable_font_instances_answer_to_their_windows_names() {
    for (name, style, weight, italic) in [
        ("DeckCraft Var Medium", "Regular", 500.0, false),
        ("DeckCraft Var SemiBold", "Regular", 600.0, false),
        ("DeckCraft Var Semibold", "Regular", 600.0, false),
        ("DeckCraft Var ExtraBold", "Regular", 800.0, false),
        ("DeckCraft Var Thin", "Regular", 100.0, false),
    ] {
        // A fresh database per name: the first lookup of a Windows name must work before anything
        // else has loaded the file.
        let db = db();
        assert!(db.has_family(name), "{name}");
        let f = db.face(name, style);
        assert_eq!((f.family.as_str(), f.weight, f.italic), ("DeckCraft Var", weight, italic), "{name} {style}");
        assert_eq!(db.document_face(name, style).family, "DeckCraft Var", "{name}: installed, so not the stand-in");
    }
}

#[test]
fn regular_and_bold_are_not_families_of_their_own() {
    let db = db();
    assert!(!db.has_family("DeckCraft Var Regular"));
    assert!(!db.has_family("DeckCraft Var Bold"));
    assert!(!db.has_family("DeckCraft Var Black"), "no Black instance in the file");
}
