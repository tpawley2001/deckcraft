# D0720 port notes: our UI features on the craft-ui port (storytold/deckcraft#2449)

Work in progress. The merge commit (parents a159e94f5b, 7c5bbeda34) takes the port's structure;
follow-up commits re-apply this branch's features. Old-UI sources of a feature are in `HEAD^1` of
the merge (`git show <merge>^1:<path>`); `git log --oneline 03365c2d7f..<merge>^1 --grep '^D0NNN'`
lists a feature's commits. Delete this file in the final commit.

## Decisions taken in the merge

- No self-updater: `craft-update` and the `craft` "update" feature stay out of the build;
  `dialogs/updates_ui.rs` stays deleted; `app.checkUpdates` opens the suite launcher's update window;
  `ui.update.offer` is gone (fork branding, 1aed8cb9f0).
- `crates/fonts` keeps this branch's font database (named-instance cataloguing, condensed twins,
  measured-width tables) rather than upstream's move to `craft::font_catalog`; the render
  scoreboard depends on it. Upstream's catalogue migration is still to be reconciled.
- The fork keeps its own colour types (`deckcraft-color`); `crates/ui-egui/src/color_bridge.rs`
  converts them for craft's colour widgets.
- Branding: About, start page, Account, title bar, Find, file names, print notes, web host and
  desktop strings say Broadside; the Parchment / Midnight Sea palettes are a craft theme file
  (`crates/ui-egui/src/broadside_theme.json`) installed as the root theme. The navy band behind
  the title bar is not carried: craft's chrome draws every surface from shared tokens and the
  text on it must contrast with all of them.
- `crates/pptx/src/convert.rs` stays deleted (the fork does not use the craft-pptx bridge).

## Done on the port

D0008, D0010, D0018 (superseded by D0649), D0044 (show and preview text units; test
`preview_plays_text_by_letter`), D0045 (+ test), D0065, D0129, D0273 (+ save_as_ooxml_variants
tests), D0636, D0639, D0642 (play-media clicks and action sounds; 6 tests), D0649 (+ notes page
footer test), D0652 (the port's NumberField takes typed sizes; status message for text that is
not a size; sizefield tests ported), D0654 (+ units tests), D0655 / D0676 (inherited shape and
text effects, editable text shadow; effect_presets test), D0656, D0662 (test ported, keymap to
verify), D0663 (+ test), D0667 (+ four tests), D0670 (+ tests, host_save expectations), D0682,
D0684 (#2301 straight lines test; #2307 Start at is the port's NotesEditor `ListMarker`),
D0690 (Zoom tab), D0692 (all 22 effects listed), D0698 (+ tests).

Already in the port, ours dropped: D0153 (.ppt/.pot/.pps), D0671 (craft's FontPicker draws each
family in its own face; fontlist test ported), D0666 (tile names are craft Gallery captions,
elided to the tile; the fork's `paint_*_tile` painters and their test
`tests/autocraft_regression_1952.rs` no longer exist).

No longer exists upstream: D0011 (the control server moved into craft; its test file was deleted
by the port), D0106 / D0685 (test-only compile fixes in files the port rewrote).

## Remaining (not yet on the port)

Each needs its UI re-expressed with craft components; its tests are in `<merge>^1`.

- D0013 show click targets follow shape geometry: check `show/media.rs` hit path
  (`shapes_under_pointer`) uses `PlacedShape` hit outlines; tests in old `show/tests.rs`
  (`a_click_in_a_hexagons_corner_goes_to_the_shape_behind_it`).
- D0643 Presenter View laser (`show/tests_presenter_laser.rs`, not compiled).
- D0647 / D0687 Mouse Over actions on shapes and text runs (`show/tests_hover_action.rs`,
  `show/tests_text_hover_action.rs`, not compiled); D0687's Action Settings on selected text.
- D0648 UI part: triggered animations started by media events.
- D0651 Format Shape Text Options: text fill none/solid/gradient, text outline with dash, text
  direction, Do not rotate text.
- D0658 wheel notch = one page in the show (port uses craft `wheel_turn`; 3 tests).
- D0659 Format Shape Line: separate arrowhead width/length (the dash row now has PowerPoint's
  eight dash types).
- D0664 slow first frame keeps the transition (test `a_slow_first_frame_does_not_use_up_the_transition`);
  grouped Hide During Show clips are done (+ test).
- D0669 / D0679 Reuse Slides as a docked pane with thumbnails (`panels/reuse.rs`,
  `reuse_pane_tests.rs`, not compiled; old `reuse_picker_tests.rs` additions).
- D0672 See All Slides: every slide, scrolling, section filter (show and presenter; the port's
  `show/grid.rs` still caps at `GRID_CAP`; `sections.rs` not compiled; ~30 tests).
- D0673 next-slide GIF prefetch (tests from #1953).
- D0674 Insert > Object (`dialogs/insert_object.rs`, `insert_object_tests.rs`, not compiled).
- D0675 Review > Compare per-object accept/reject (`canvas/revisions.rs`, not compiled; test
  `an_object_change_is_listed_and_accepted_on_its_own`).
- D0677 Round Dot / Square Dot caps: the port names them sysDot / sysDash in the ribbon and
  Format Shape; the cap-aware `dash_choice` / `dash_params` and their tests remain.
- D0678 zoom tiles live and zoom-in in the show (`show/zoom_anim.rs`, `show/tests_zoom_anim.rs`,
  not compiled).
- D0691 UI part: Ctrl+Q quit, show keys (H, Cmd+., pointer hide, media keys), `ui.key`
  reaching UI shortcuts (`show/tests_shortcuts_325.rs`, not compiled).
- docs/control-protocol.md: our `ui.inspect` show fields (gridFilter, gridScroll, sections) go
  back with D0672.
- Reconcile `crates/fonts` with upstream's `craft::font_catalog` move (see above).

## Fixed after the merge

- D0142: the Linux file-types test knows the macro-enabled MIME types again (lost in the merge).
- D0652: the Home Font size box places the caret on a click (`PresetClick::Caret`; its chevron opens
  the list), so Enter applies a typed size instead of re-picking the list's current entry; text
  that is not a size reports on Enter/Tab.
- D0684 (#2301): Size and Position sends only the sides that changed, so a line of zero height
  confirms and stays straight.
- D0655: the inherited-shadow test reads the "No shadow" tile's selected state (the port's tile idiom).
- D0667: the format pane follows selection *changes*, so Format Background opened with a shape
  selected stays open (upstream's pattern_fill test) while #1909's switching tests still pass.
- Engine: `Session::replace_text_range` keeps one undo step per replacement; the AutoCorrect /
  AutoFormat step it makes folds into it (upstream's shell-w9 test). `text.insert` keeps D0029's
  separate AutoCorrect undo step.
