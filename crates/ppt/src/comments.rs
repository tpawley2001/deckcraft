//! Slide comments: `Comment10Container` records in a slide's `___PPT10` programmable tag
//! ([MS-PPT] SlideProgTagsContainer, PP10SlideBinaryTagExtension, Comment10Container).

use deckcraft_model::Comment;

use crate::record::Rec;

/// The comments of a `SlideContainer`, in file order.
pub(crate) fn slide_comments(slide: &Rec) -> Vec<Comment> {
    let _ = slide;
    vec![] // stub: the task implements this
}

#[cfg(test)]
#[path = "tests_comments.rs"]
mod tests;
