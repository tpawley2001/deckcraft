//! Bulleted paragraphs in plain .ppt text boxes whose level has no hanging room (left margin 0,
//! indent 0) get PowerPoint's automatic hang: the bullet stays at the text area's left edge and the
//! text, with its wrapped lines, starts to its right.
//!
//! Measured from PowerPoint's PDF export (bullet left -> text left, Arial "•" at 100%):
//! 10 pt -> 9.2 pt, 16 pt -> 13.8-14.2 pt, 24 pt -> 17.76 pt (= 142 master units).
//!
//! TODO(worker): build the synthetic decks described in the task spec, document the rule, and
//! replace this stub with the real assertions.
#![allow(clippy::unwrap_used)]

#[test]
#[ignore = "stub: the worker replaces it with the real tests from the spec"]
fn bulleted_textbox_paragraph_without_hang_gets_powerpoints_automatic_hang() {}
