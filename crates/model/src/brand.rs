//! The app's name, its suite, the About text and the links it shows: the one place to rename it.
//!
//! Broadside is the presentation app of Jolly Roger Office. It is based on DeckCraft (MIT OR
//! Apache-2.0); the crates keep their `deckcraft-*` names, and everything a person sees comes from
//! here. The flavour strings below are light pirate copy for the chrome only (start page, empty
//! states, About). Menus, commands, dialogs and errors stay plain English. Each flavour string has
//! a plain twin, picked when the `pirate_speak` setting is off.

/// The app's name as a literal, for `concat!` in constant labels (`concat!("About ", app_name!())`).
#[macro_export]
macro_rules! app_name {
    () => {
        "Broadside"
    };
}

/// The app's name, as it appears in window titles, the About box and the start page.
pub const APP_NAME: &str = app_name!();
/// Help ▸ About's label.
pub const ABOUT_LABEL: &str = concat!("About ", app_name!());
/// The suite the app ships in.
pub const SUITE_NAME: &str = "Jolly Roger Office";
/// The reverse-DNS application id: desktop file, icon name, window class.
pub const APP_ID: &str = "com.hillyard_tech.broadside";
/// One line under the name in About.
pub const TAGLINE: &str = "Presentations and slide shows for Jolly Roger Office.";
/// The credit the licences and good manners ask for, shown in About and the README.
pub const BASED_ON: &str = "Based on DeckCraft by the ArtCraft team (MIT OR Apache-2.0).";
/// Licence and copyright line for About.
pub const COPYRIGHT: &str = "MIT OR Apache-2.0 · © 2026 Hillyard Tech · portions © 2026 the DeckCraft contributors";
/// What the app is not.
pub const DISCLAIMER: &str = "Not affiliated with Microsoft or the ArtCraft team.";
/// Updates arrive with the suite; the app never fetches builds of its own.
pub const UPDATES_NOTE: &str =
    "Broadside is updated together with Jolly Roger Office, which wasn't found beside it. Get the newest version from hillyard-tech.com/jolly-roger.";
pub const UPDATES_OPENED: &str = "Jolly Roger Office is checking for updates.";
/// Where the original DeckCraft source lives (the credit link in About).
pub const UPSTREAM_SOURCE: &str = "https://github.com/storytold/deckcraft";

/// A chrome string with a pirate and a plain wording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flavour {
    /// The start page's greeting, above New.
    Greeting,
    /// The start page's line under the greeting.
    GreetingDetail,
    /// The Recent list when nothing has been opened yet.
    EmptyRecent,
    /// About, under the tagline.
    AboutBlurb,
    /// The title bar when no presentation is open.
    NoPresentation,
}

impl Flavour {
    /// Every flavour string, for tests and the settings preview.
    pub const ALL: [Flavour; 5] = [Flavour::Greeting, Flavour::GreetingDetail, Flavour::EmptyRecent, Flavour::AboutBlurb, Flavour::NoPresentation];

    /// The wording for `pirate_speak` on or off.
    pub fn text(self, pirate_speak: bool) -> &'static str {
        match (self, pirate_speak) {
            (Flavour::Greeting, true) => "Ahoy, Captain!",
            (Flavour::Greeting, false) => "Welcome",
            (Flavour::GreetingDetail, true) => "Run out the guns: start a new deck or haul in one you've sailed before.",
            (Flavour::GreetingDetail, false) => "Start a new presentation or open a recent one.",
            (Flavour::EmptyRecent, true) => "No decks in the hold yet. Presentations you open are logged here; use Open to browse for one.",
            (Flavour::EmptyRecent, false) => "Presentations you open show up here. Use Open to browse for one.",
            (Flavour::AboutBlurb, true) => "Load the slides, aim true, and give your audience a broadside they'll remember.",
            (Flavour::AboutBlurb, false) => "Build slides and present them, with PowerPoint files kept intact.",
            (Flavour::NoPresentation, _) => APP_NAME,
        }
    }
}

/// `flavour`'s wording for `pirate_speak`.
pub fn flavour(f: Flavour, pirate_speak: bool) -> &'static str {
    f.text(pirate_speak)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_flavour_string_has_a_plain_twin() {
        for f in Flavour::ALL {
            assert!(!f.text(true).is_empty(), "{f:?}");
            assert!(!f.text(false).is_empty(), "{f:?}");
        }
        // The plain wordings carry no pirate copy.
        for f in Flavour::ALL {
            let plain = f.text(false).to_lowercase();
            for word in ["ahoy", "captain", "hold", "broadside they", "guns"] {
                assert!(!plain.contains(word), "{f:?} plain wording says {word:?}: {plain}");
            }
        }
        assert_ne!(flavour(Flavour::Greeting, true), flavour(Flavour::Greeting, false));
    }

    #[test]
    fn the_brand_names_no_upstream_trademarks_and_keeps_the_credit() {
        for s in [APP_NAME, SUITE_NAME, APP_ID, TAGLINE] {
            assert!(!s.contains("ArtCraft") && !s.contains("DeckCraft"), "{s}");
        }
        assert!(BASED_ON.contains("DeckCraft") && BASED_ON.contains("MIT OR Apache-2.0"));
        assert!(!UPSTREAM_SOURCE.contains("getartcraft") && !UPSTREAM_SOURCE.contains("discord"));
    }
}
