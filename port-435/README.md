Temporary port material for task D0766 (upstream storytold/deckcraft#435). DELETE this directory before you finish.
Each `<path>.diff` is the PR's full change to that file (PR base 0d45a64db2 -> PR head ef4290b4ce). The file in the tree
is OUR current version (the 3-way merge conflicted); re-apply the PR's intent to it by hand.
`crates/ui-egui/src/dialogs/body.rs` no longer exists in this tree (dialogs were reorganised): put the PR's change where
that code lives now.
