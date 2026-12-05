# Transitions and animations: parity with PowerPoint

> **Last updated:** 2026-12-01 · **Change:** minor (D0735: the slide show opens on the starting slide's transition, from black, from #2100. Scores unchanged; earlier: D0685: chart animations built by series, category or element keep their element targets and build `grpId` on PPTX save, from #2063. Scores unchanged; earlier: D0650: imported effects without native playback (Basic Zoom, Boomerang, Float, Pinwheel and the other captured presets) play from the behaviours kept from their file, as PowerPoint does. Scores unchanged)

> **Last reviewed:** 2026-11-01 · **Last updated:** 2026-11-01 · **Change:** minor (text animated by word or letter plays unit by unit in the slide show and preview; earlier: layout and master transitions round-trip and supply slide defaults; scores unchanged; earlier: Microsoft 365)

Transitions and animations are what make a deck a presentation, and the part of PowerPoint people
notice first when it's missing. Scores roll up into [target-app-parity.md](target-app-parity.md)
(Transitions ~80% ready, Animations ~65%); gaps are in [gaps.md](gaps.md).

Layout and master transitions round-trip, including unknown effect XML. Slides use their own
transition, then the layout’s, then the master’s; an explicit None overrides inherited effects.
The show, timing, sound and previews use the same resolution.

## Transitions: 48 of 48

`crates/model/src/anim.rs` `TRANSITIONS` lists every transition in PowerPoint's gallery, in its
three groups, with its Effect Options (now also Page Curl Single, Glitter Hexagons, Shred In/Out
and Zoom and Rotate). All 48 round-trip through PPTX with the elements, attributes and defaults
PowerPoint itself writes (`every_transition_kind_round_trips`,
`transition_xml_matches_powerpoints_elements`, `transition_defaults_read_like_powerpoint`): 145 of
145 PowerPoint-built test slides reopen in PowerPoint with the same effect after a DeckCraft
save.

**Measured against PowerPoint (2026-10-13).** Synthetic two-colour decks with asymmetric markers
were built in PowerPoint for Windows over COM with every transition and option (150 variants,
2 s each), exported with `CreateVideo` at 30 fps, and compared frame by frame with
`deckcraft-cli render-transition` at the same progress (`plan/powerpoint/tools/synth_transitions.ps1`,
`trans_compare.py`). Mean absolute difference over all variants at t = 0.1…0.9 (0–255): **35.7
before, 15.0 after**. Curves (fades are a smoothstep, moves ease in-out; Cover, Uncover and Pan
have their own measured curves), directions and option meanings (e.g. Glitter starts on the
option's side, Ripple's corner is where the wave heads, Wind/Airplane/Origami "Left" is `invX`),
soft edges (Wipe, Split, Shape, Clock, Ripple) and the Dynamic Content transitions moving the
slides' contents over cross-fading backgrounds now follow PowerPoint. 3-D transitions are
perspective-projected cards (`crates/anim/src/transition_geom.rs`) drawn with
perspective-correct subdivided meshes.

| Group | PowerPoint | DeckCraft | Fidelity |
|---|---|---|---|
| Subtle (Morph, Fade, Push, Wipe, Split, Reveal, Cut, Random Bars, Shape, Uncover, Cover, Flash) | 12 | 12 | Matches PowerPoint's frames (mean diff 1–8; Random Bars and Reveal Through Black ~15) |
| Exciting (Fall Over, Drape, Curtains, Wind, Prestige, Fracture, Crush, Peel Off, Page Curl, Airplane, Origami, Dissolve, Checkerboard, Blinds, Clock, Ripple, Honeycomb, Glitter, Vortex, Shred, Switch, Flip, Gallery, Cube, Doors, Box, Comb, Zoom, Random) | 29 | 29 | Perspective 3-D cards with measured motion; cloth, paper and particle effects (Curtains, Peel Off, Page Curl, Airplane, Origami, Fracture, Crush, Honeycomb, Vortex, Shred) are flat approximations of PowerPoint's meshes |
| Dynamic Content (Pan, Ferris Wheel, Conveyor, Rotate, Window, Orbit, Fly Through) | 7 | 7 | Contents move over cross-fading backgrounds, as in PowerPoint (mean diff 5–17) |

| Transition feature | PowerPoint | DeckCraft |
|---|---|---|
| Effect Options per transition | yes | yes |
| Duration, advance on click / after time, Apply To All | yes | yes |
| Transition sounds | yes | yes: Transitions › Sound offers six built-in sounds (synthesised, no sound files shipped), Other Sound…, [Stop Previous Sound] and Loop Until Next Sound; they play in the show and round-trip |
| Preview in the editor | yes | yes |
| Going back in the show plays the left slide's transition in reverse | yes | yes (#1531); a jump (Go to Slide, links) plays the target slide's own transition |
| The show opens playing the starting slide's transition, from black | yes | yes (#2085) |
| Morph: objects move, resize, recolour; unmatched text boxes fade in place; a picture's crop morphs | yes | yes (#119, #118) |
| Morph: Words and Characters | yes | yes (#5) |
| Morph: geometry (circle to star) | yes | yes (#27) |
| Morph: `!!` name forcing, pictures, 3-D models, ink | yes | names partly; no 3-D or ink |
| Frame-by-frame comparison with PowerPoint | | done (Windows, 2026-10-13); headless frames: `deckcraft-cli render-transition` |

## Animations: 138 of ~190 effects catalogued, 74 play natively

Imported effects without native playback play from the behaviours kept from their file (`p:set`, `p:animEffect` filters, `p:anim` keyframes and formulas on `ppt_x`/`ppt_y`/`ppt_w`/`ppt_h`/`r`/`style.opacity`, `p:animScale`, `p:animRot`, `p:animMotion`, `p:animClr`), parsed once per show (`crates/anim/src/kept.rs`); unsupported behaviours are skipped, and an effect with nothing usable still fades. Effects added in DeckCraft have no kept behaviours, so the pickers still list only the 74.

| Class | PowerPoint (gallery + More Effects) | DeckCraft | Missing (examples) |
|---|---:|---:|---|
| Entrance | ~50 | 57 catalogued, 30 play (Stretch, Crawl, Spiral and Ease In follow the preset's linear `ppt_x`/`ppt_y`/`ppt_w`/`ppt_h` motion; Boomerang and Basic Zoom (In, In Slightly) follow the preset's timing, Boomerang's eased halves included; Wheel, Random Bars, Blinds and Checkerboard reveal through their pattern) | Playback for Dissolve In and the other captured presets (Plus, Wedge, Center Revolve, Credits, Flip, Float, Pinwheel, Whip, Unfold, Fold…); Compress, Curve Up, Drop, Ascend, Descend not catalogued |
| Emphasis | ~25 | 28 catalogued, 17 play | Playback for Change Font Size, Blast, Brush Color, Color Wave, Complementary Color 2, Contrasting Color, Grow With Color, Style Emphasis, Vertical Grow; Bold Reveal, Flicker, Blink not catalogued |
| Exit | ~50 | 53 catalogued, 27 play | Playback for the exit mirrors of the entrance effects above; Circle as an exit not catalogued |
| Motion paths | 64 presets + custom | 40 + Custom Path (Lines, Arcs, Turns, Loops, Basic shapes such as stars, heart, moon, teardrop; Lines & Curves such as zigzag, waves, S curves, spirals, bounces; Special such as figure 8, bean, peanut, neutron) | Remaining ~24 presets (some Basic shapes, Lines & Curves variants) |
| Media (Play, Pause, Stop) | 3 (+ Seek) | 3 | Seek |

By how often people use them, the effects present cover nearly all real decks (Appear, Fade, Fly
In, Wipe, Zoom, Float In, Grow/Shrink, Pulse, Spin, motion lines): weighted, ~85% of use; by count,
~34%.

| Animation feature | PowerPoint | DeckCraft |
|---|---|---|
| Start On Click / With Previous / After Previous, duration, delay | yes | yes |
| Effect Options (direction, sequence by paragraph) | yes | yes; every gallery option has a readable label while retaining its stored code |
| Effect dialog: sound, after-animation dim/hide, animate text by word/letter, smooth start/end, bounce end, repeat, rewind | yes | partly; the effect's sound plays in the slide show when the effect starts; repeat, bounce end, rewind, word/letter iteration with delay and the effect sound (`p:subTnLst`) round-trip; by-word/by-letter playback: yes (per-unit visibility, fade and motion; wipe, zoom and spin clip or scale at shape level) |
| By-paragraph text builds, sub-bullets follow parents | yes | yes; builds edited in PowerPoint (own start per paragraph, other effects in between, by 2nd-level paragraphs) import as one effect per paragraph and keep their clicks (#844); so do builds with an automatic first paragraph, several paragraphs per click, only some paragraphs or interleaved groups, and sub-bullets save on their parent's click (`paragraph_builds.rs`, #991). Paragraph build level, reverse, UI expansion and automatic background options survive rebuilt timing and native saves, including explicit false and absence; playback unchanged (D0105) |
| Triggers (on click of a shape) | yes | yes; played in the show: a step per click, the sequence starts over after its last step, a click completes a playing step. Separate click steps, mixed starts and paragraph builds survive PPTX save (`trigger_steps.rs`) |
| Triggers on a media bookmark | yes | yes: read and saved (`p14:bmkTgt` in `mc:AlternateContent`, `trigger_bookmark.rs`); the show plays the sequence when the clip plays past the bookmark |
| Animation Painter | yes | yes (#54) |
| Animation Pane: list, reorder, remove | yes | yes |
| Animation Pane: advanced timeline (bars you drag) | yes | yes: bars from the show schedule, drag the body for delay, the right edge for duration, seconds ruler (`animpane_tests`) |
| Animation Pane: edit the picked effect(s) only | yes | yes: Timing, Trigger and Effect Options apply to the effects picked in the pane (blank where they differ), else to every effect of the selected shapes; Ctrl/Cmd+Click and Shift+Click pick several; `indices` param (`tests_anim_indices_2526`) |
| Preview on the editor canvas (the current slide) | yes | yes |
| Preview from the selected effect | yes | yes: with an effect selected the pane's button reads Play From and starts at that effect, earlier effects already played (`animpane_tests`) |
| Motion path editing (edit points, reverse, lock) | yes | partly (no edit points) |
| Multiple animations on one object | yes | yes |
| Round trip of the timing tree | yes | flattened to the pane list on read, rebuilt on write (`every_animation_effect_survives`); an unedited effect writes back its own behaviours, so presets without a native model keep playing as authored instead of as a Fade (`anim_kept_behaviours.rs`, `anim_kept_edits.rs`). A paragraph build read as one by-paragraph effect keeps its paragraphs' behaviours (aimed at each paragraph) while it animates the same paragraphs; paragraph effects whose behaviours differ beyond their paragraph stay separate effects (`anim_paragraph_build_kept.rs`). Chart and SmartArt builds (as one object, by series/category/element, by level) keep their `p:bldGraphic` and the `grpId` they were read with (`graphic_build_kept.rs`); each chart effect's element target (`p:graphicEl` `a:chart` series, category, step) is kept even after the effect is edited, and the Animation Painter copies it only onto the same chart (`chart_animation.rs`); they still play as one object in the show |
| Build animations in PowerPoint 97–2003 `.ppt` files | yes | yes: each shape's `AnimationInfoAtom` becomes an entrance effect (direction, on click / after previous with delay, build order, by paragraph, by word / by letter, dim after the build, hide after); the 2002+ extended timing tree and build sounds are not read (D0165, D0176) |

## Estimates

| Work | Hours |
|---|---|
| Effect dialog depth | 3–5 |
| The remaining ~126 effects (most are parameter variations of existing ones) | 3–6 |
| Transition sounds: the rest of PowerPoint's built-in list (Applause, Arrow, Bomb…) | 1 |
| Morph across pictures, `!!` names | 2–4 |
| Cloth, paper and particle transitions as real meshes (Curtains, Peel Off, Page Curl, Airplane, Origami, Vortex, Shred, Honeycomb) | 4–8 |
| **Total** | **~14–26** (the Transitions and Animations rows of the feature table; part of the Features dimension's 140–240 h) |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-05 | minor | D0776: `p:attrName` values match case-insensitively as in PowerPoint ([MS-OI29500] 2.1.1144): `PPT_X`, `Style.Visibility`, `Style.FontSize` play and import like the lowercase spelling (kept behaviours, Change Font Size, PPT hide-after). Tests `crates/anim/src/tests_attr_case.rs`, `crates/pptx/tests/it/anim_attr_name_case.rs`. Scores unchanged |
| 2026-12-01 | minor | D0749 (#2526): the ribbon's Timing, Trigger and Effect Options edit only the effects picked in the Animation Pane; Ctrl/Shift+Click picks several; new row. Scores unchanged |
| 2026-12-01 | minor | D0735 (from #2100): the slide show opens on the starting slide's transition, from black, instead of showing the slide at once (#2085); new row in the transition features. Scores unchanged |
| 2026-12-01 | trivial | D0734: tests for PPTX paragraph builds of other patterns (#991); they already import as one effect per paragraph and keep their clicks. Scores unchanged |
| 2026-12-01 | minor | D0729: sequences started when a clip reaches a bookmark (`onMediaBookmark`, `p14:bmkTgt`) are read as such instead of as click triggers, saved inside `mc:AlternateContent` (the fallback leaves them out) and played in the show when the clip plays past the bookmark (not on a seek). Tests `crates/pptx/tests/it/trigger_bookmark.rs`, `crates/anim/src/tests_media_bookmark.rs`. Scores unchanged |
| 2026-12-01 | minor | D0728: Boomerang (rotation, width, centre and fade over its two eased halves) and Basic Zoom In / In Slightly (new option, subtype 272; size from 0 or 2/3, linear, no fade) entrances play PowerPoint's preset timing and save it to PPTX; imported ones keep writing their kept behaviours, and Basic Zoom Out and both exits are unchanged (not measured). 74 effects play. Scores unchanged |
| 2026-11-29 | minor | D0697: Change Font Size saves to PPTX as a `p:anim` on the text's `style.fontSize` (150% Larger, 50% Smaller or the set factor, held) instead of a 110% scale of the whole shape, and reads back unchanged. Scores unchanged |
| 2026-11-29 | minor | D0696: Pulse and Wave save to PPTX as a scale out and back (`autoRev`; Pulse 105%, Wave 110% or the set amount), so PowerPoint returns the shape to size; Underline and Bold Flash save as text-style `p:set`s (`style.textDecorationUnderline` held, `style.fontWeight` bold for its duration) instead of a scale. All four read back unchanged. Scores unchanged |
| 2026-11-29 | minor | D0695: Stretch, Crawl, Spiral, Ease In and Spinner made or edited in DeckCraft save to PPTX with the behaviours PowerPoint writes for them (size/centre keyframes, Spiral's `fmla` path, Ease In's soft wipe, Spinner's turn and deceleration) instead of a Fade; their exits write the same swapped. Scores unchanged |
| 2026-11-29 | minor | D0685 (from #2063): PPTX chart builds by series, category or element keep each effect's `a:chart` target and their read `grpId`; new builds number around them. Animation Painter drops chart targets and builds on other shapes. Scores unchanged |
| 2026-11-28 | minor | D0650: imported effects without native playback (the captured presets such as Basic Zoom, Boomerang, Float, Pinwheel; any unmodelled preset) play from their kept behaviours: visibility sets, fade/wipe and pattern filters, `p:anim` keyframes with `fmla`, scale, rotation, motion paths and colour, each at its own delay, duration, easing and fill, scaled to the effect's duration. Native effects keep their own playback. Scores unchanged |
| 2026-11-27 | minor | D0639: Blinds (6 slats), Checkerboard (8 × 8, odd rows offset), Random Bars (128 lines in a fixed shuffled order) and Wheel (1–8 spokes from 12 o'clock) entrances and exits reveal the shape through their pattern at full opacity in the show, preview and export, instead of fading (`AnimState::reveal`). Dissolve still fades. Scores unchanged |
| 2026-11-27 | minor | D0640: Stretch (horizontal/vertical), Crawl (four directions), Spiral and Ease In play as PowerPoint's preset timing describes (linear centre/size motion; Ease In's wipe drawn with a hard edge); their exits play them backwards. All eight return to the gallery, Add Animation and `animation.list`: 72 effects play. Scores unchanged |
| 2026-11-27 | minor | D0636 (from #1506): 66 captured entrance, emphasis and exit presets (29/9/28) join the catalog with PowerPoint preset IDs, subtypes and default durations; the catalog has 138 entrance, emphasis and exit effects. They import and save by name but have no playback, so the gallery, Add Animation and `animation.list` show only the 64 that play (Wheel, Random Bars, Blinds, Checkerboard and Dissolve still play as fades). Scores unchanged |
| 2026-11-27 | trivial | D0630: by-paragraph builds of presets without a native model (e.g. scale/move/rotate tracks) keep each paragraph's own behaviours on PPTX save instead of a regenerated Fade; edits or a changed paragraph count regenerate them. Scores unchanged |
| 2026-11-07 | minor | D0165: `.ppt` build animations (`AnimationInfoAtom`) import as entrance effects with their direction, start, delay, order, by-paragraph build and hide-after; the 2002+ extended timing tree is not read. Scores unchanged |
| 2026-11-03 | minor | D0105: paragraph build level, reverse, UI expansion and automatic background options survive rebuilt PPTX timing, including false and absence. Playback, rendering and scores unchanged |
| 2026-10-30 | trivial | Animation Effect Options show readable, effect-aware labels for all gallery option codes; stored values and command parameters stay unchanged |
| 2026-11-01 | minor | Text animated by word or by letter plays word by word / letter by letter in the slide show and preview, each unit the effect's full duration, the delay apart; the shape body plays with the first unit. Scores unchanged |
| 2026-11-01 | minor | The slide show plays an effect's sound (Effect Options › Sound) when the effect starts, once per effect. Scores unchanged |
| 2026-11-01 | minor | D0040: text iteration (`p:iterate`) preserves word/letter units, delay and direction, including paragraph builds; playback unchanged. Scores unchanged |
| 2026-11-01 | trivial | PPTX: an effect's sound (Effect Options › Sound) is read from and written to the effect's `p:subTnLst` (`p:audio`/`p:sndTgt`), independent of the transition sound; it does not play in the show yet. Scores unchanged |
| 2026-11-01 | trivial | PPTX: chart and SmartArt builds keep their `p:bldGraphic` (`a:bldChart`/`a:bldDgm`, `uiExpand`) and one shared `grpId` on save. Scores unchanged |
| 2026-11-01 | trivial | PPTX: an unedited effect writes back the behaviours it was read with (ids renumbered, targets remapped), so unmodelled presets no longer save as a Fade; editing the effect, option, duration or target regenerates them. Scores unchanged |
| 2026-10-31 | minor | preserve layout/master transitions; slides inherit layout then master, with explicit none taking precedence. Scores unchanged |
| 2026-10-29 | minor | Going back in the show plays the transition of the slide being left, reversed, instead of the previous slide's entrance transition (#1531); new row in the transition features. Scores unchanged |
| 2026-10-22 | minor | Animation Pane ▸ Play From: with an effect selected, the preview starts at that effect on the play-all clock; the row says yes and the estimate drops to ~14–26 h |
| 2026-10-15 | trivial | PPTX interactive sequences preserve later On Click effects and one click per paragraph; no change to playback or feature scores |
| 2026-10-16 | trivial | PPTX paragraph builds edited in PowerPoint keep their clicks; sub-points save With Previous of their parent (#844) |
| 2026-10-14 | trivial | Community PR wave folded: the Animation Pane timeline row says yes (it landed), preview split into canvas (yes) and from the selected effect (no); estimates drop the timeline and transition sounds (~15–27 h) |
| 2026-10-14 | trivial | Repeat and bounce end round-trip through PPTX; rewind is still lost (#77) |
| 2026-10-13 | minor | Animations ▸ Preview and Animation Pane ▸ Play All play the current slide's animations on the editor canvas; preview from the selected effect is still open |
| 2026-10-13 | major | Transitions measured frame by frame against PowerPoint's video export and retuned (mean diff 35.7 → 15.0); PowerPoint's XML defaults and option meanings; new options |
| 2026-10-13 | minor | Triggers now play in the slide show (they were read and written but never started), effects of different triggers apply in the order they were clicked |
| 2026-10-11 | minor | Morph leaves unrelated text boxes unpaired: they fade in place (#119) |
| 2026-10-11 | minor | Morph animates a changed picture crop (#118) |
| 2026-10-10 | major | Created: 48/48 transitions, 64 of ~190 animation effects, pane and option depth, estimates |
