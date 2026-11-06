//! The installers offer the desktop app for macro-enabled PowerPoint decks (.pptm, .potm,
//! .ppsm), which it opens and saves back with their VBA project, on every desktop.

const PLIST: &str = include_str!("../../../packaging/macos/Info.plist.in");
const WXS: &str = include_str!("../../../packaging/windows/deckcraft.wxs");
const DESKTOP: &str = include_str!("../../../packaging/linux/com.hillyard_tech.broadside.desktop");

const MACRO: [(&str, &str); 3] = [
    ("pptm", "application/vnd.ms-powerpoint.presentation.macroEnabled.12"),
    ("potm", "application/vnd.ms-powerpoint.template.macroEnabled.12"),
    ("ppsm", "application/vnd.ms-powerpoint.slideshow.macroEnabled.12"),
];

#[test]
fn linux_desktop_file_lists_the_macro_enabled_mime_types() {
    let mimes: Vec<&str> =
        DESKTOP.lines().find_map(|l| l.strip_prefix("MimeType=")).expect("MimeType= line").split(';').filter(|m| !m.is_empty()).collect();
    for (ext, mime) in MACRO {
        assert!(mimes.contains(&mime), ".{ext}: {mime} missing from MimeType= {mimes:?}");
    }
    // The existing PowerPoint types stay.
    assert!(mimes.contains(&"application/vnd.openxmlformats-officedocument.presentationml.presentation"));
}

#[test]
fn windows_installer_offers_open_with_for_macro_enabled_decks() {
    // "Open with" uses the same ProgId the .pptx association names.
    let pptx_progid = WXS
        .lines()
        .find(|l| l.contains(r"Software\Classes\.pptx\OpenWithProgids"))
        .and_then(|l| l.split("Name=\"").nth(1)?.split('"').next())
        .expect(".pptx OpenWithProgids line");
    for (ext, _) in MACRO {
        assert!(WXS.lines().any(|l| l.contains(r"\SupportedTypes") && l.contains(&format!("Name=\".{ext}\""))), ".{ext} missing from SupportedTypes");
        assert!(
            WXS.lines().any(|l| l.contains(&format!(r"Software\Classes\.{ext}\OpenWithProgids")) && l.contains(&format!("Name=\"{pptx_progid}\""))),
            ".{ext} has no OpenWithProgids entry for {pptx_progid}"
        );
    }
}

#[test]
fn macos_bundle_declares_macro_enabled_document_types() {
    for (ext, mime) in MACRO {
        let ext_tag = format!("<array><string>{ext}</string></array>");
        assert!(PLIST.matches(&ext_tag).count() >= 2, ".{ext}: expected a document type and an imported UTI tagging it");
        assert!(PLIST.contains(&format!("<string>{mime}</string>")), ".{ext}: CFBundleTypeMIMETypes {mime} missing");
        let uti = format!("<string>com.microsoft.powerpoint.{ext}</string>");
        assert!(PLIST.matches(&uti).count() >= 2, ".{ext}: {uti} must be both an LSItemContentType and a UTTypeIdentifier");
    }
}
