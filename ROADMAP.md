# DeckCraft roadmap

> **Last updated:** 2026-12-04 · **Change:** minor (D0766 (from storytold/deckcraft#435): password-protected `.pptx` files open: MS-OFFCRYPTO standard and agile decryption, and the desktop asks for the password in a dialog that keeps the typed text and shows a wrong password under the field; protected `.ppt` files use the same dialog. Saving still writes an unencrypted copy under a new name. Scores unchanged; earlier: D0748: animated GIFs play every frame: long GIFs are scaled down to fit the frame budget instead of looping their first frames, from #2140. Scores unchanged; earlier: D0735: the slide show opens on the starting slide's transition, from black, from #2100. Scores unchanged)






**Stage: alpha** · next: beta, ~20 points and ~120–210 h away

> **Last reviewed:** 2026-11-04 · **Last updated:** 2026-11-20 · **Change:** trivial (progress log: WMF scale and offset mapping records place sub-pictures, #2069; earlier: every slide as PNG or JPEG from File › Export › Change File Type and Save As, #2019; scores unchanged; earlier: a slide the show advances to again plays its animations again, #2090; slide-list entries with missing relationships are reported as lost slides and open as repaired copies; the Opus decoder and the Ogg, MP4 and Matroska demuxers come from craft-libs; parity scores unchanged) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)

> **Last reviewed:** 2026-11-02 · **Last updated:** 2026-11-03 · **Change:** minor (community PR wave 10: PPTX and native saves keep table cell centred anchoring, text overflow, compatible line spacing, normalised character height, Thai distributed alignment, RTL table direction, alternate run language and reflection transforms; imported effects placed by parent time-node delays; Reuse Slides fits the destination size and brings custom table styles; deleted slides leave custom shows; merged shapes drop their animations; Compress Pictures measures grouped pictures at displayed size; parity scores unchanged; earlier: Microsoft 365; earlier: File › About replaces Account; product links, credits and appearance retained; parity scores unchanged)

> **Last reviewed:** 2026-11-01 · **Last updated:** 2026-11-02 · **Change:** minor (D0064: custom geometry formulas and handles retained on save; scores unchanged; earlier: slide master placeholder animation switch preserved; playback and scores unchanged; earlier: notes page slide number and slide image / notes body positions preserved; scores unchanged)


> **Last reviewed:** 2026-11-01 · **Last updated:** 2026-11-01 · **Change:** minor (copied table cells paste as cells; scores unchanged; earlier: scatter connecting lines and hidden markers; scores unchanged; earlier: Microsoft 365)

DeckCraft aims at full PowerPoint parity, and to be better: faster, open (a documented zip+JSON
format plus PPTX), scriptable by agents (CLI, JSON control channel, MCP), and available everywhere
(macOS, Windows, Linux, BSD and the web). This page is the summary; the detail is in
[docs/target-app-parity.md](docs/target-app-parity.md) and the work list in
[docs/gaps.md](docs/gaps.md).

## Headline numbers

| | Value | Kind |
|---|---|---|
| **Feature breadth** | **84%** weighted over 191 PowerPoint features (P0 92%, P1 82%, P2 55%) | measured: `cargo xtask parity` over [docs/parity-checklist.md](docs/parity-checklist.md) |
| Menu-bar coverage | 59% of 217 app-specific PowerPoint menu items matched by name (lower bound) | measured: script over the PowerPoint menu dump and the 226 commands at d556ff9 (the registry has grown since; not re-measured) |
| **Ready for real work** | **~55%** | estimated: weighted dimensions below |
| Mainstream practitioner | ~53% | estimated: weekly-use areas × discounts for interaction (×0.92), stability (×0.92) and `.pptx` exchange (×0.88), [method](docs/target-app-parity.md#mainstream-practitioner-and-essentials-user) |
| Essentials user | ~62% | estimated: core features × discounts for launch (×0.90), clarity (×0.95) and opening received files (×0.90), [method](docs/target-app-parity.md#mainstream-practitioner-and-essentials-user) |
| Hours to beta | **~120–210** Opus 5.5 agent hours (~40–70 h with 3–4 agents) | estimated, [docs/roadmap.md](docs/roadmap.md) |
| Hours to full parity | **~365–650** Opus 5.5 agent hours | estimated, [docs/target-app-parity.md](docs/target-app-parity.md) |

### Readiness by audience

| Audience | Ready | Opus 5.5 agent hours to ~95% | Work that dominates |
|---|---:|---|---|
| Full target (ready for real work) | ~55% | 340–600 (~60% parallelizes: ~120–210 h wall clock with 3–4 agents) | Feature depth across all 20 areas, legacy `.ppt`/`.odp` and video export, localization in 11+ languages, GPU raster and hardware decode, AI features |
| Mainstream practitioner | ~53% | 150–250 (~50% parallelizes: ~70–120 h with 3 agents) | `.pptx` exchange (real-deck corpus, round-trip losses, EMF/SVG, embedded fonts) 45–75 h; depth in charts, animations, pictures, text, presenting, print/vector PDF 70–110 h; interaction (menu bar, Format Shape pane, font faces, dialogs) 25–40 h; stability 10–20 h |
| Essentials user | ~62% | 50–90 (~40% parallelizes: ~30–55 h with 2–3 agents) | Opening received decks (corpus subset, EMF, SVG icons) 25–45 h; Windows launch fallback and Close prompt 6–12 h; font faces, Tab, paste, print, show navigation 12–20 h; start screen, menu bar, palette 6–10 h |

Calibration is the same as for the full number (see [docs/target-app-parity.md](docs/target-app-parity.md#calibration-how-the-hours-were-derived)): a fix is 0.5–1 h, a checklist row to PowerPoint depth 2–4 h, a subsystem 6–35 h. The sets are nested, so essentials ≤ mainstream ≤ full. The full number is an additive weighted sum over the dimension table; only mainstream and essentials use multiplicative discounts.

**Why alpha:** all six of PowerPoint's core workflows pass the alpha gate
([docs/roadmap.md](docs/roadmap.md#alpha-gate-powerpoints-core-workflows)): build, open and save
`.pptx`, present, add tables and charts, share as PDF, review. Core workflows work end to end (build a deck, open and save `.pptx`, present with
transitions, animations, media and presenter view, export PDF), but depth, fidelity and polish
have known gaps, and PPTX has never been tested on a corpus of real decks. Beta needs ~75% ready
and no blocking gap in `.pptx`: the real-deck corpus, the round-trip losses (#70, #74),
EMF/SVG pictures, the data-loss and startup-crash bugs (#60, #40, #59) and the beta list in
[docs/roadmap.md](docs/roadmap.md).

## By dimension

| Dimension | Ready | Hours to full | Doc |
|---|---:|---|---|
| Features (breadth 84% measured, with depth) | ~62% | 140–240 | [docs/parity-checklist.md](docs/parity-checklist.md) |
| UI/UX fidelity | ~60% | 30–50 | [docs/ui-parity.md](docs/ui-parity.md) |
| File formats (PPTX, PDF, legacy, export) | ~58% | 60–110 | [docs/file-format-parity.md](docs/file-format-parity.md) |
| Hardware (GPU raster, video decode, displays, pens) | ~40% | 25–45 | [docs/hardware-parity.md](docs/hardware-parity.md) |
| Localization | ~15% | 45–80 + native review | [docs/localization-parity.md](docs/localization-parity.md) |
| Performance (unmeasured) | ~55% | 10–20 | [docs/hardware-parity.md](docs/hardware-parity.md#performance) |
| Stability | ~60% | 10–20 | [docs/gaps.md](docs/gaps.md#stability) |
| Platforms | ~80% | 5–10 | [Downloads in README](README.md#downloads) |
| Ecosystem (templates; add-ins out of scope) | ~25% | 10–20 | [docs/gaps.md](docs/gaps.md#ecosystem) |
| AI features | ~10% | 20–40 | [docs/gaps.md](docs/gaps.md#ai-features) |
| Automation ✱ (CLI, control channel, MCP) | ahead | 0 | [docs/mcp.md](docs/mcp.md) |

## Features

| Area | Breadth (measured) | Ready (est.) | Hours | Doc |
|---|---:|---:|---|---|
| Application shell | 81% | ~55% | 8–14 | [ui-parity](docs/ui-parity.md) |
| Slides and sections | 92% | ~85% | 3–5 | [checklist](docs/parity-checklist.md) |
| Views | 98% | ~80% | 3–6 | [ui-parity](docs/ui-parity.md) |
| Masters and themes | 92% | ~70% | 8–14 | [checklist](docs/parity-checklist.md) |
| Shapes | 91% | ~75% | 8–14 | [ui-parity](docs/ui-parity.md) |
| Format (fill, line, effects) | 83% | ~65% | 8–14 | [ui-parity](docs/ui-parity.md) |
| Arrange | 100% | ~90% | 1–2 | [ui-parity](docs/ui-parity.md) |
| Text | 83% | ~62% | 18–30 | [gaps](docs/gaps.md#features) |
| Tables | 97% | ~75% | 3–6 | [checklist](docs/parity-checklist.md) |
| Charts | 65% | ~45% | 12–20 | [gaps](docs/gaps.md#charts-data-grid-elements-and-the-newer-chart-types) |
| SmartArt | 50% | ~35% | 8–14 | [gaps](docs/gaps.md#smartart-editing-is-shallow) |
| Pictures | 60% | ~45% | 12–20 | [file formats](docs/file-format-parity.md) |
| Media | 67% | ~60% | 8–14 | [file formats](docs/file-format-parity.md) |
| Transitions | 100% | ~80% | 4–8 | [animation-parity](docs/animation-parity.md) |
| Animations | 85% | ~65% | 10–16 | [animation-parity](docs/animation-parity.md) |
| Slide show and presenter view | 68% | ~60% | 10–16 | [slideshow-parity](docs/slideshow-parity.md) |
| Review | 70% | ~45% | 8–14 | [gaps](docs/gaps.md) |
| Draw (ink) | 50% | ~30% | 5–9 | [hardware-parity](docs/hardware-parity.md) |
| Undo and clipboard | 100% | ~75% | 3–5 | [ui-parity](docs/ui-parity.md) |
| Files (commands; formats above) | 75% | ~50% | in file formats | [file formats](docs/file-format-parity.md) |

## Languages

English and German. Interface text comes from the shared [craft-i18n](https://github.com/storytold/craft-i18n) catalogs (`locales/<lang>/deckcraft.tsv`); the interface follows the system language, or Preferences › Interface language (#15). Detail:
[docs/localization-parity.md](docs/localization-parity.md).

| Language | Code | UI strings | Status | Hours to full |
|---|---|---:|---|---|
| English | en | 100% | full | 0 |
| Simplified Chinese | zh-Hans | 0% | none | 6–10 |
| Spanish | es | 0% | none | 3–5 |
| Hindi | hi | 0% | none | 4–7 |
| Arabic | ar | 0% (slide text: bidi and shaping done) | none | 10–16 |
| French | fr | 0% | none | 3–5 |
| Portuguese | pt | 0% | none | 3–5 |
| Indonesian | id | 0% | none | 3–5 |
| Japanese | ja | 0% | none | 4–7 |
| German | de | ~80% | partial | 1–3 |
| Korean | ko | 0% | none | 4–7 |
| Vietnamese | vi | 0% | none | 3–5 |

The catalog infrastructure is in place: a new language is a `deckcraft.tsv` in craft-i18n plus one entry in `LANGUAGES` (`crates/ui-egui/src/i18n.rs`). PowerPoint for Mac
ships 26.

## Upcoming

Ranked; detail and the full beta plan in [docs/roadmap.md](docs/roadmap.md).

1. **No data loss, no startup crashes:** Close's save prompt (#60), Windows GPU crashes (#40, #59),
   image paste on Windows (#1414), editor soak tests. 10–20 h.
2. **PPTX on real decks:** the owned corpus now round-trips comments, links and actions, custom
   shows, rotated groups, inherited placeholders, text effects and body layout, theme effects,
   fills, bevels, connectors, tables, charts, animations, media, sections, masters, 3-D models
   and animation bounce end. Still open: a corpus of real decks, #70, #74, EMF+ records and
   SVG. 36–64 h.
3. **Localization:** catalog, system language (#15), zh-Hans, es, fr, de, ja with IME. 27–46 h.
4. **Output:** printing (vector PDF landed). 5–8 h.
5. **Depth that users hit:** font weights (#69), chart data and elements, Animation Pane timeline,
   presenter view on the right display, native macOS menu bar, Format Shape pane. 33–56 h.

## Agents: CLI and MCP

Every command is reachable from `deckcraft-cli` (`run`, `describe`, `commands`, `app` for the running
window, `render`, `convert`), from MCP (`deckcraft-cli mcp`, optionally `--connect PORT`), and from the
app's JSON control channel (`deckcraft --control PORT`).

## Progress log

| Date | What landed |
| 2026-12-01 | D0753: Hide Slide / Show Slide on the thumbnail pane's and Slide Sorter's right-click menu apply to every selected slide when the clicked slide is in a multi-slide selection; the row reads Show Slide only when all of them are hidden (storytold/deckcraft#2553). Scores unchanged. |
| 2026-12-04 | D0766 (from storytold/deckcraft#435): password-protected `.pptx` files open (MS-OFFCRYPTO standard and agile decryption); the desktop asks for the password in a dialog with an inline retry, the background open hands a locked file back as that prompt, and a protected `.ppt` asks the same way. Fixtures cross-validated against msoffcrypto-tool. |
| 2026-12-01 | D0749: Animation Pane: with effects picked in the pane, the Animations ribbon's Start, Duration, Delay, Trigger and Effect Options change only those effects (and show blank where they differ); Ctrl/Cmd+Click picks several, Shift+Click a range; `animation.timing` and `animation.options` take `indices` (#2526). Scores unchanged. |
| 2026-12-01 | D0741: Sections in the thumbnail pane and Slide Sorter: a section left without slides keeps its header bar and takes slides dropped into it (an empty `p14:section` round-trips through .pptx); slides dropped just under a section's header start that section instead of ending the one above, and `slide.move {section}` picks the section from the control channel and MCP; double-clicking a section name in the thumbnail pane renames it in place, one undo step (from storytold/deckcraft#2193). Scores unchanged. |
| 2026-12-01 | D0732: Save as PowerPoint Picture Presentation (from storytold/deckcraft#2097, #1927): `file.export` format `picture-presentation` and the Save As / Change File Type lists write a .pptx where every slide is one rendered PNG; hidden slides, slide names, the first slide number and document properties are kept. Tests `crates/engine/src/picture_presentation.rs`. Scores unchanged. |
| 2026-11-29 | D0691: Default keyboard shortcuts follow PowerPoint's published Windows and Mac lists: new, duplicate and move slide, group, order, rotate, nudge, resize, media play/pause, clear formatting, quit, and slide-show keys for hidden slides, the pointer and media ([audit](docs/ui-parity.md#shortcut-audit); from storytold/deckcraft#325). Scores unchanged. |
| 2026-11-29 | D0678: Zoom tiles draw their target slide as it is now, unless the picture was chosen (`imageType="cover"`); .pptx saves write a fresh picture of the slide as the fallback; in the slide show and Presenter View clicking a tile grows it into its slide over the zoom's transition duration, and Return to Zoom shrinks the slide back into its tile. Tests `crates/engine/tests/zoom_live_picture.rs`, `crates/ui-egui/src/show/tests_zoom_anim.rs`. Scores unchanged. |
| 2026-11-28 | D0670: Save of a presentation that was never saved suggests and writes PowerPoint (`<title>.pptx`), as PowerPoint does, on the desktop, the web download and `?host=parent`; Save As offers .pptx unless the file is a .deckcraft; the file pickers list PowerPoint before .deckcraft. A presentation with a file keeps saving to it in its own format; engine and automation defaults are unchanged (from #388). Tests `crates/ui-egui/tests/save_new_as_pptx.rs`. Scores unchanged. |
| 2026-11-29 | D0676: Format Shape ▸ Text Options: a text shadow inherited from the layout or master text styles can be turned off or replaced; the Text shadow checkbox is enabled and ticked while the effective shadow is on, `format.textShadow` toggles the effective state, turning an inherited shadow off writes an empty `a:effectLst` on the run (kept on save), and `format.state` reports `textShadow`. Tests `crates/engine/tests/inherited_text_shadow.rs`. Scores unchanged. |
| 2026-11-29 | Slide show: See All Slides (show and Presenter View) lists every slide instead of the first 48, scrolls, and filters by section with tabs; only visible thumbnails are cached within a pixel budget; Escape clears a typed slide number before closing the grid; a Presenter View pick closes the grid; `ui.inspect` reports `gridFilter`, `gridScroll` and `sections` (from storytold/deckcraft#1544) |
| 2026-11-28 | D0669: Reuse Slides: the picker shows each slide of the other presentation as a thumbnail beside its title. Thumbnails render only for rows in view, a few a frame, for the first 200 slides; a slide that can't be drawn shows a placeholder (from #1485). Tests `crates/ui-egui/src/reuse_picker_tests.rs`. Scores unchanged. |
| 2026-11-28 | D0668: Insert › Icons: 43 more Lucide icons from the same release (money, charts, safety, nature, energy, transport, business, learning, devices, food), 113 in the gallery (from #1650). Tests `crates/engine/tests/icons_more_lucide.rs`. Scores unchanged. |
| 2026-11-28 | D0663: Home > Paragraph gains Right-to-Left and Left-to-Right Text Direction toggle buttons after Justify (running `format.rtl`), and `format.state` reports the first paragraph's `rtl` (from #1428). Scores unchanged. |
| 2026-11-28 | D0664: in the slide show, "Hide During Show" clips inside groups are hidden until they play (from #1665), and a transition's clock starts after its first frame, so a slow render of the new slide no longer skips the transition (from #1390). Scores unchanged. |
| 2026-11-28 | D0662: Ctrl+= subscripts and Ctrl+Shift+= superscripts the selected text or shapes instead of zooming, as in PowerPoint; egui's keyboard zoom is off and Ctrl+= zooms only with nothing selected (from #1930). Tests `crates/ui-egui/tests/autocraft_regression_1926.rs`. |
| 2026-11-28 | D0657: PPTX: a picture's saturation from Format Picture is written and read as `a14:saturation` in the blip's `a14:imgLayer` ([MS-ODRAWXML] 2.3.17), beside an artistic effect when there is one, so it is still there after reopening (from storytold/deckcraft#1990) |
| 2026-11-28 | D0651 (from #1448): Format Shape ▸ Text Options: Text Fill (No fill, Solid, Gradient with its angle), Text Outline (No line, Solid line, colour, width, dash type), Text direction and Do not rotate text; `format.textFill`, `format.upright`, and `format.textOutline` takes `dash` and keeps the parts it is not given. Dashed text outlines draw, and upright text counters the shape's rotation as PowerPoint draws it. Scores unchanged. |
| 2026-11-28 | D0656: a web or email address typed before a space or tab becomes a hyperlink (AutoFormat option "Internet and network paths with hyperlinks", on by default, `text.autocorrect` `hyperlinks`), as its own undo step. Tests `crates/engine/tests/autoformat_hyperlinks.rs`. Scores unchanged. |
| 2026-11-28 | D0654: the Size and Position dialog shows and takes Height, Width, Horizontal and Vertical in the Preferences unit (cm, in, pt), with the unit in each label; inches stay the default (from #2011). Test `crates/ui-egui/tests/autocraft_regression_2010.rs`. Scores unchanged. |
| 2026-11-28 | D0653: changing slide size with Ensure Fit or Maximize scales tables with their frames: column widths and row heights by the shape factors, cell margins and cell text (default 18 pt when unset) by the text factor, on slides, layouts and masters; merged cells are kept, undo restores the table and it survives native save/reopen (from #1714). Tests `table_scale_tests` in `crates/engine/src/cmd/design/slide_setup.rs`. Scores unchanged. |
| 2026-11-27 | D0646: chart data labels take their own text properties (`c:dLbls/c:txPr`): size, bold, italic, colour and typeface are read (series, else plot group), drawn on every data label and written back when a chart is rebuilt. Scores unchanged. |
| 2026-11-27 | D0638: a chart title placed by hand (`c:title` `c:manualLayout`, edge mode) draws from its corner, text ~3 pt in as PowerPoint places it, and keeps the layout when an edited chart is saved. Tests `crates/pptx/tests/it/chart_title_manual_layout.rs`. Scores unchanged. |
| 2026-11-27 | D0637: a combo chart rebuilt from the model (after an edit, or created in the app) keeps its secondary value axis on .pptx save: series on it get their own plot groups and axis pair, with the axis' bounds, major unit, number format, direction and visibility. Tests `crates/pptx/tests/it/chart_combo_secondary_write.rs`. Scores unchanged. |
| 2026-11-27 | D0636: 66 captured PowerPoint entrance, emphasis and exit presets join the animation catalog with their preset IDs, subtypes and default durations, so decks using them import and save them by name (from #1506); without playback they stay out of the pickers |
| 2026-11-19 | D0547: WMF/EMF text in GDI's compatible mode under a non-uniform mapping keeps the font's own aspect (glyphs at the y scale on both axes, dx and reference point mapped), as PowerPoint draws chart pictures. Scores unchanged. |
| 2026-11-16 | D0543: a single-spaced line that mixes fonts (Arial + Courier New) is 1.2 x its largest size tall, as PowerPoint spaces it, not the larger ascent plus the larger descent of different faces. Scores unchanged. |
| 2026-11-16 | D0538: measured width tables now cover more punctuation, digits and accented letters: 672 additional advances in 52 style tables, measured from PowerPoint PDF exports of 140 decks. Scores unchanged. |
| 2026-11-16 | D0542: in PDF export a WMF/EMF two-colour 8 × 8 pattern brush (the dotted gridlines of OLE table previews) is a PDF tiling pattern, one cell per metafile pixel, instead of a solid line in the tile's average colour. Scores unchanged. |
| 2026-11-16 | D0539: measured Rockwell bold, Agency FB, Brush Script MT and Script MT Bold advances from PowerPoint PDF exports. Scores unchanged. |
| 2026-11-16 | D0536: a chart axis with no text size of its own and no chart-space size reads PowerPoint's 10 pt default, not the other axis's, the legend's or the title's size (measured). Tests `crates/pptx/tests/chart_axis_unsized_default.rs`. Scores unchanged. |
| 2026-11-16 | D0535: a 3-D pie's automatic right legend ends its text ~10 pt inside the frame, as a flat pie's, and the pie fills the box from the inner margins to ~15 pt before the legend keys (measured on PowerPoint's PDF export). Scores unchanged. |
| 2026-11-15 | D0530: WMF/EMF PALETTEINDEX colours resolve through the selected logical palette, so MS Graph chart pictures draw white plot areas instead of near-black boxes. Scores unchanged. |
| 2026-11-15 | D0528: Wingdings 2 bullets 0xAE, 0xBE and 0xBF (plain or U+F0xx) draw as ◈, ■ and ◆, the shapes PowerPoint's PDF export shows; they drew as • and ○. Other codes unchanged. Scores unchanged. |
| 2026-11-15 | D0527: `.ppt` text boxes with their own ruler: a bulleted paragraph whose first-line indent lies right of its left margin draws the bullet at the left margin and the text at the indent, with no automatic hang gap (`marL` = indent, `indent` = leftMargin - indent), matching PowerPoint's PDF export of a real deck. Tests `crates/ppt/src/tests_textbox_positive_indent.rs`. Scores unchanged. |
| 2026-11-15 | D0526: EMF+ pens draw their dash patterns (line styles and custom arrays, in pen widths, with the dash offset), anchor line caps and custom line caps (default fill/line paths with base inset, adjustable arrows), and EMF+ placeable-WMF images with GDI+'s 2-byte pad after the placeable header draw instead of failing. Tests `crates/metafile/src/tests_emfplus_pen_caps.rs`. Scores unchanged. |
| 2026-11-15 | D0525: flat (2-D) charts place their text from the ascent+descent box (no line gap), so value labels, category labels, legend entries and titles sit ~1 pt higher at 18 pt; a left or right legend centres its entries without the spacing after the last one. Against PowerPoint's PDF export (648 x 356.4 pt column chart, 18 pt Calibri): legend key top 145.43 pt (PowerPoint 145.68, was 143.25), value label centre 0.38 pt below its gridline (0.61, was 1.38), category label top 14.88 pt below the axis (15.31, was 15.88). 3-D and chartex charts unchanged. Scores unchanged. |
| 2026-11-15 | D0524: `.ppt` linear gradients with a raw fillAngle below -180 map to DrawingML `90 + raw` (-210 runs top-left to bottom-right as 240), matching PowerPoint's PDF export of a real deck; angles from -180 up keep their mapping. Scores unchanged. |
| 2026-11-15 | D0522: WMF META_INTERSECTCLIPRECT is parsed but not applied, matching PowerPoint measured on real decks. EMF clipping is unchanged. Scores unchanged. |
| 2026-11-15 | D0521: vector PDF export decodes three-component Adobe transform-0 JPEGs to RGB pixels instead of embedding them as CMYK; other JPEGs retain their original DCT data. Scores unchanged. |
| 2026-11-15 | D0511: SmartArt laid out from the outline with a stored 3-D quick style draws its nodes from the style label: theme fill, line and effect styles in the node colour, the label's bevel and scene, and the effect style's shadow. Scores unchanged. |
| 2026-11-15 | D0514: perspective 3-D vertical value axes choose automatic units from the projected axis length with 1.6 label-size spacing; right-angle axes, horizontal bars and explicit bounds and units retain their behavior. Scores unchanged. |
| 2026-11-15 | D0509: missing Palatino Linotype, Palatino and Book Antiqua prefer installed Domitian for their design; measured advances and fallback substitutes stay unchanged. Scores unchanged. |
| 2026-11-15 | D0507: `.ppt` non-placeholder text boxes with a line but no own or master `lineColor` outline in black instead of the drawing defaults' colour; line visibility and other properties still inherit. Scores unchanged. |
| 2026-11-20 | D0553: missing measured-width families requested in Bold Italic select a bold italic stand-in; measured advances and Regular, Bold and Italic choices are unchanged. Scores unchanged. |
| 2026-11-15 | D0504: missing Monotype Corsiva draws italic in every style, preferring EB Garamond when installed; measured widths and other families are unchanged. Scores unchanged. |
| 2026-11-15 | D0508: `.ppt` picture fill size type 8 preserves aspect ratio while covering the shape, placed by inherited fill origins; other size types retain stretch. Scores unchanged. |
| 2026-11-14 | D0496: Organization Chart boxes include half the 2 pt outline on each side of the measured fill; gaps preserve centre pitches and connectors end at shape edges. Scores unchanged. |
| 2026-11-14 | D0495: Batang uses PowerPoint-measured advance widths for regular and bold text and a closest-width serif stand-in when missing. Unmeasured characters retain ratio fallback; scores unchanged. |
| 2026-11-14 | D0494: 3-D column charts put axis labels at PowerPoint's measured distances (value labels 0.22 em further left, category labels 0.3 em lower, depth labels 0.17 em further right); a right legend on a chart with a depth axis ends at the 2-D margin and is centred without the last row's spacing. Scores unchanged. |
| 2026-11-14 | D0493: `.ppt` one-UID PICT blips (`0x542`) draw an opaque white box with a black hairline; two-UID blips (`0x543`) retain their contents. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | D0492: `.ppt` mirrored gradients use smoothstep in gamma-2.2 light when fillShadeType has sigma and bit 3 set, or is absent; explicit sigma without bit 3 retains sRGB blending. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | D0490: `.ppt` linear gradients map fillAngle -135 to DrawingML 45 and -45 to 315, matching PowerPoint PDF measurements; axis directions and stops stay unchanged. Scores unchanged. |
| 2026-11-14 | D0489: `.ppt` PICTs with non-JPEG QuickTime images draw an opaque white box with a black cosmetic hairline instead of fallback text. QuickTime JPEGs remain JPEGs; legacy import scores unchanged. |
| 2026-11-14 | D0486: Marlett size-grip codes 0x70/U+F070 use U+25E2; mapped fallback runs and bullets retain a one-em advance. Scores unchanged. |
| 2026-11-14 | D0484: a `.ppt` saved by PowerPoint 2007 or later takes its master text kerning from the `RoundTripOArtTextStyles12Atom` text styles, so title and body levels without `kern` draw unkerned as in PowerPoint; decks without the record keep the 12 pt default. Tests `crates/ppt/src/tests_kerning_roundtrip12.rs`. Scores unchanged. |
| 2026-11-14 | D0482: `.ppt` text boxes use 0.1 in horizontal and 0.05 in vertical inset defaults when neither the shape nor its master stores a value; rectangles retain drawing defaults. Top/bottom follow the same rule for consistency and remain unverified against renders. Scores unchanged. |
| 2026-11-14 | D0481: `.ppt` placeholders skip the automatic bullet hang and keep resolved margins and indents; plain text boxes retain their automatic hang. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | D0470: horizontal value axes (horizontal bar charts, scatter x axes without bubbles) allow one automatic interval per 3.0 label heights, so a scatter x axis over 0.7..2.6 draws 0..3 by 1 and a bar axis over 2.5..4.3 draws 0..5 by 1, as PowerPoint does. Scores unchanged. |
| 2026-11-14 | D0480: missing Calisto MT, Bell MT, Perpetua and Lucida Bright use Merriweather or Liberation Serif; no measured widths added. Scores unchanged. |
| 2026-11-14 | D0478: legacy .ppt mid-tone text casts a soft shadow on solid white sheet backgrounds; other backgrounds and shadow geometry stay unchanged. Scores unchanged. |
| 2026-11-14 | D0467: chart legend keys for filled series are drawn at PowerPoint's size (0.55 x the legend text, was 0.7 x) with the text 0.25 x the size after them, like PowerPoint. Scores unchanged. |
| 2026-11-14 | D0479: SmartArt node text insets follow each side of the file’s layout constraints; older organization charts without margin constraints retain body defaults. Scores unchanged. |
| 2026-11-14 | D0458: SmartArt org chart nodes laid out from the outline are sized from their words measured in the theme font, with orgChart1's font-relative margins: 16 pt like PowerPoint, not 12.5 pt. Scores unchanged. |
| 2026-11-13 | D0432: `.ppt` table rows take their stored height (`tableRowProperties`) and grow to their text, like PowerPoint, instead of the cell rectangles' height (stale rectangles drew rows up to 24 pt too tall). Scores unchanged. |
| 2026-11-13 | D0430: SmartArt connectors laid out from the outline use the quick style's theme line and the colour definition's line colour, as PowerPoint draws them. Scores unchanged. |
| 2026-11-13 | D0421: radar charts draw gridlines in the axes' own format (868686 on unformatted imported charts) and fill the plot area like PowerPoint (radius sized from the measured category labels; was ~13 % small). Scores unchanged. |
| 2026-11-13 | D0414: PDF export pattern fills paint their 8 x 8 tile as one image, as PowerPoint does, so they keep their true lightness at any zoom. Scores unchanged. |
| 2026-11-13 | D0412: old `.ppt` text shadows are soft and grow with the font size, like PowerPoint's, instead of a hard copy 2-3 pt away. Scores unchanged. |
| 2026-11-13 | D0407: old `.ppt` shapes without a fill type of their own are solid, not the drawing defaults' pattern or gradient. Scores unchanged. |
| 2026-11-13 | D0401: math characters in old equation pictures set in MT Extra (vector arrows, hats, ellipses, ℓ, ℏ, ∓, brace pieces) draw like PowerPoint, not as letters or boxes. Scores unchanged. |
| 2026-11-12 | D0377: old `.ppt` 3-D shapes and WordArt turned in perspective draw tilted, their near end larger, with their extrusion behind, as PowerPoint; the turn and depth are kept in the saved `.pptx`. Scores unchanged. |
| 2026-11-12 | D0354: `.ppt` shapes stored with a rotation and one flip turn the other way in DrawingML (360 − rot), so arrows and bent connectors point where PowerPoint points them. Scores unchanged. |
|---|---|
| 2026-12-01 | Slide show: the show opens on the starting slide's transition, from black, instead of showing the slide at once (D0735, from storytold/deckcraft#2100, #2085) |
| 2026-12-01 | Animated GIFs play every frame: long GIFs are scaled down to fit the frame budget instead of looping their first frames (from storytold/deckcraft#2140). Scores unchanged. |
| 2026-11-20 | WMF pictures that draw sub-pictures through the scale and offset mapping records (charts and clip art from older Office versions) place each one in its part of the frame (#2069) |
| 2026-11-16 | Export: every slide as its own PNG or JPEG picture from File › Export › Change File Type and File › Save As; the Export… dialog adds JPEG images (all slides) (#2019) |
| 2026-11-15 | D0519: a light rig's `a:rot rev` (60000ths of a degree) revolves its lights about the view axis, clockwise like `dir`; the camera's `a:rot` is not read for it, `lat`/`lon` are not modelled. Absent or zero `rev` renders as before. Scores unchanged. |
| 2026-11-15 | D0518: under the `legacyFlat3` rig the front face of a legacy 3-D shape is lit too, at 0.75 × its fill colour per channel with no highlight (FFFFFF draws C1C1C1), as measured on PowerPoint's PDF export; the one light of the rig is refitted so the oblique sides keep 0.58 × (top) and 0.87 × (right). Other rigs, bevelled faces, outlines and text unchanged. Tests `crates/render/src/tests_legacy_oblique_face.rs`. Scores unchanged. |
| 2026-11-15 | D0517: legacy oblique 3-D sides (`legacyOblique…` cameras) of an unfilled shape take its solid line colour, and an unfilled shape without a solid line draws no sides; under the `legacyFlat3` rig the sides are lit by one light from the right, 45° towards the viewer, with no constant lift, fitted to PowerPoint's PDF export (TopRight: top side 0.58 ×, right side 0.87 × the side colour). Front faces, other rigs and perspective / turned 3-D unchanged. Tests `crates/render/src/tests_legacy_oblique_sides.rs`. Scores unchanged. |
| 2026-11-15 | D0513: 3-D charts preserve hidden series-axis labels through PPTX saves and omit their text and reserved width when rendering. Axis lines and ticks stay unchanged. Scores unchanged. |
| 2026-11-14 | D0491: `.ppt` PICT QuickTime JPEGs too draw an opaque white box with a black hairline, like PowerPoint. Legacy import scores unchanged. |
| 2026-11-14 | D0488: `.ppt` slides use their own main or title master’s literal footer and fixed-date text; a title master with only a footer field leaves the FooterAtom text, empty when absent. Scores unchanged. |
| 2026-11-14 | D0460: kerned Tahoma, Verdana, Century Gothic and Trebuchet MS runs use measured PowerPoint PDF pair adjustments, including Trebuchet MS bold; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-14 | D0457: kerned Garamond regular and bold runs use measured PowerPoint PDF pair adjustments; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-12 | D0378: Organization Charts drawn from their data (no saved drawing) keep each assistant's own boxes, put the first assistant left of the trunk and the second right, hang leaf children in a column below the top level, and fill the frame's height, centred, as PowerPoint. Scores unchanged. |
| 2026-11-12 | D0385: `.ppt` slide numbers keep the master's text around the number ("VI - 2", not "2"), as PowerPoint. Scores unchanged. |
| 2026-11-12 | D0358: lines of subscript or superscript text are spaced for their drawn size, and their underlines sit under the shifted letters instead of through them, as PowerPoint. Scores unchanged. |
| 2026-11-12 | D0357: a line fits when its glyph advances, each rounded to 1/8 pt (PowerPoint's 1/576-inch layout unit), fit the line: "Interns are useful computer savvy individuals." in 30 pt Arial stays on one 606.6 pt line, as in PowerPoint. Drawn widths stay exact. Scores unchanged. |
| 2026-11-12 | D0352: `.ppt` elbow and curved connectors keep their adjust values, so org-chart lines bend where PowerPoint bends them. Scores unchanged. |
| 2026-11-12 | D0345: SmartArt saved without its pre-drawn shapes (Office 2007 and library decks) is drawn from its nodes with DeckCraft's layout instead of a blank frame. Scores unchanged. |
| 2026-11-12 | D0342: pie and doughnut data labels show the parts the file asks for (series name, category name, value, percentage; `c:showSerName`/`showCatName`/`showVal`/`showPercent`, `c:separator`), e.g. "Approve" over "37%" as in PowerPoint; they were missing unless the value was shown. Kept on save. Scores unchanged. |
| 2026-11-12 | D0341: short charts' value axes take PowerPoint's automatic unit: every tick label needs about 1.2 times its size (49.8 pt axis, 12 pt labels: 0..10 by 5, not 0..6 by 2). Scores unchanged. |
| 2026-11-12 | D0356: text in a missing Arial Narrow draws as Arial (Liberation Sans) condensed to 82 %, like PowerPoint, not in Calibri's shapes. Scores unchanged. |
| 2026-11-12 | D0351: text in a missing font named Bold (Arial Rounded MT Bold, Britannic Bold, Rockwell Extra Bold…) draws bold like PowerPoint, not in a regular stand-in. Scores unchanged. |
| 2026-11-12 | D0337: a chart axis without its own text size uses the whole chart's (`c:chartSpace/c:txPr`), not the other axis's; the value axis's automatic unit follows its own label size (an 18 pt axis on a small chart shows 0 and 10). Scores unchanged. |
| 2026-11-12 | D0338: `.ppt` embedded objects (Word and Excel tables) keep their preview's crop and fill their frame as in PowerPoint, on screen, in PDF and after a `.pptx` save. Scores unchanged. |
| 2026-11-12 | D0333: dark text in `.ppt` files casts a light grey shadow (black at 25%) like PowerPoint; light text keeps the hard black one. Scores unchanged. |
| 2026-11-11 | D0307: equals, plus, brackets and minus signs in equation pictures (Symbol-font WMF/EMF text) can be searched and copied in exported PDFs, like PowerPoint's |
| 2026-11-11 | D0306: PDF export keeps pattern fills of shapes and chart bars as real PDF patterns like PowerPoint, sharp at any zoom, instead of a picture of each filled area. Scores unchanged. |
| 2026-11-15 | DeckCraft v0.19.0 version preparation (#2134); the SmartArt and WordArt display names become Diagram and Decorative Text in DeckCraft's own feature labels — commands, contextual tab labels and messages — with the neutral labels guarded by tests; the wasm32 build no longer refers to the native-only opening generation (#1954); the control-protocol method reference is corrected (#2132) |
| 2026-11-14 | Slide show: a slide the show advances to again (click, →, Space, automatic advance or a loop) starts over, so its animations play again, as in PowerPoint. Back and links still show it as it was left (#2090) |
| 2026-11-11 | PPTX: a slide whose notes slide has empty text retains its notesSlide part and relationship on save and reopen (#2025); empty notes slides survive native round trips |
| 2026-11-11 | Media: the Opus decoder and the Ogg, MP4/MOV and Matroska demuxers are craft-audio and craft-media from craft-libs; DeckCraft's own copies and re-export crates are removed |
| 2026-11-11 | D0299: text in Arial Black, when the font is missing, draws heavy like PowerPoint (the stand-in's black weight), on slides and in exported PDFs, which embed the black instance by name |
| 2026-11-11 | D0298: exported PDFs are tagged for accessibility like PowerPoint's (a section per slide, title headings, paragraphs, lists, tables, links and pictures with their alt text), so screen readers can read them; `tagged: false` turns it off. Scores unchanged. |
| 2026-11-11 | D0291: PDF export draws slides as vector shapes and real, selectable text like PowerPoint's Export to PDF, instead of a 200 dpi picture of each slide; only effects, patterns and metafile pictures are pixels, per element (`vector: false` keeps the raster mode; upstream #1470) |
| 2026-11-11 | D0284: plain WMF pictures that write a placeholder 1 x 1 window before their real one draw at their real size instead of vanishing. Scores unchanged. |
| 2026-11-11 | D0285: `.ppt` footers, dates and slide numbers whose master stores no text anchor sit at the top of their box like PowerPoint, instead of centred (and often cut off at the slide edge) |
| 2026-11-11 | D0283: plain WMF pictures that save their drawing state first and restore it last (a slide-master logo, for one) keep the window they were drawn in as their frame and draw, instead of collapsing to 1 x 1. Scores unchanged. |
| 2026-11-11 | D0282: `.ppt` Macintosh PICT pictures drawn with QuickDraw lines, shapes and text (such as Excel tables pasted on a Mac) import as EMF instead of an empty frame; bitmaps inside them keep their place |
| 2026-11-11 | D0279: Symbol-font text stored as private-use U+F020–U+F0FF (as PowerPoint saves it and the `.ppt` importer produces it) draws its Symbol character (σ, Δ, ±) when no Symbol face is installed, exactly like the low-byte codes, instead of a missing-glyph box |
| 2026-11-11 | D0275: Wingdings 0x76 (four-diamond ❖) bullets draw four separate diamonds with the cross-shaped gap PowerPoint's PDF export shows, instead of one solid-looking diamond |
| 2026-11-10 | D0267: picture bullets (`a:buBlip`, `.ppt` `bulletBlipRef`) are drawn on screen, in thumbnails and in exports: 0.6875 of the bullet size tall at the bullet's place, its bottom 0.055 of the bullet size below the baseline, width following the picture, text still at the margin, as PowerPoint's PDF exports show. Before, picture-bulleted paragraphs showed no bullet |
| 2026-11-11 | D0324: `.ppt` pattern fills (dots, stripes, hatches) import as preset pattern fills in their two colours instead of solid fill colour |
| 2026-11-11 | D0318: Wingdings round dots in pasted table pictures draw at Wingdings' size (0.574 em) and place without the font; their character stays in the PDF text layer |
| 2026-11-11 | D0314: `.ppt` shapes that store their own outline (813 shapes in 53 real decks) draw it, with guide formulas and arcs, instead of a circular-arrow swoosh |
| 2026-11-11 | D0310: PDF export: Wingdings bullets (discs, squares, diamonds, arrowheads) are copied and found by search as the same characters PowerPoint's PDF writes (⚫ ◼ ❖ ▪ ➢), also when drawn as shapes without the font |
| 2026-11-11 | D0312: exported PDFs of text in a missing font with PowerPoint's measured widths (Broadway, Stencil, Elephant…) copy and search as whole words, as PowerPoint's PDF does; the embedded stand-in carries the measured widths, so readers no longer split "Text0_1" into "Tex t0_1" |
| 2026-11-11 | D0309: embedded objects (Excel charts, equations) drawn as their preview picture cast their shape's outer shadow from the preview's pixels, as a picture does, instead of none |
| 2026-11-11 | D0303: `.ppt` titles ending in a line break sit where PowerPoint puts them: each paragraph's end-of-paragraph size and font come from its paragraph mark's own character run, not its first letter's |
| 2026-11-11 | D0308: `.ppt` table cells that turn their fill on without a colour of their own are white, as PowerPoint draws them, not the drawing defaults' fill colour (often the theme's fills colour). Scores unchanged. |
| 2026-11-11 | D0300: missing Chinese and Japanese sans families (Microsoft YaHei, JhengHei, SimHei, Meiryo, MS Gothic, Yu Gothic) draw Han text in the bundled gothic, and Kai families in LXGW WenKai Lite, instead of a Japanese Mincho |
| 2026-11-10 | D0255: circular arrows (`circularArrow`, `leftCircularArrow`, `leftRightCircularArrow`) follow ECMA-376 Annex D's guide construction, so an author's adjust values draw as in PowerPoint: a zero-thickness two-headed arrow is a thin arc with two heads, not a filled ellipse, and the outline scales with the box |
| 2026-11-10 | D0256: `bracePair` fills only the area between its braces, and `verticalScroll`/`horizontalScroll` fill a body inset by the roll width with only the curled ends reaching the box edges, following presetShapeDefinitions. Scores unchanged. |
| 2026-11-10 | D0253: `.ppt` placeholder text stored in the slide list keeps the shape's own `TextRulerAtom` margins, indents, default tab and tab stops, as PowerPoint draws it, instead of the master's text style margins. Scores unchanged. |
| 2026-11-09 | D0232: password-protected `.ppt` files (RC4 CryptoAPI, [MS-PPT] 2.3.7, [MS-OFFCRYPTO] 2.3.5) open with their password through `file.open {password}` and `deckcraft-cli --password`; a wrong password says so, other encryptions are still refused. No password prompt in the app yet. Scores unchanged. |
| 2026-11-09 | D0230: `.ppt` dates, footers and slide numbers keep the typeface, size, colour, bold, italic and alignment their master placeholder's own text stores. Scores unchanged. |
| 2026-11-09 | D0207: `.ppt` slide placeholders keep their master placeholder's text anchor; the drawing defaults' `AnchorText` no longer centres bulleted bodies. Scores unchanged. |
| 2026-11-09 | D0205: `.ppt` octagons, plaques, bevels, donuts, cubes, pentagons and chevrons keep their adjust values. Scores unchanged. |
| 2026-11-09 | D0203: chart titles, axis labels, legends and data labels are searchable, selectable text in exported PDFs. Scores unchanged. |
| 2026-11-09 | D0200: `.ppt` timing-tree effects retain rotation degrees, scale factors and RGB dim after-effects; hide retains precedence. Legacy import remains partial; scores unchanged. |
| 2026-11-08 | D0199: `.ppt` date fields keep their explicit format; generic dates use the effective slide header/footer format. Scores unchanged. |
| 2026-11-08 | D0196: legacy `.ppt` motion-path animations retain their path text and timing, including after saving to `.pptx`. Scores unchanged. |
| 2026-11-08 | D0195: `.ppt` placeholders default to wrapping while retaining their own and master wrap modes; other drawing defaults still apply. Scores unchanged. |
| 2026-11-08 | D0193: `.ppt` text keeps its hard black shadow, including master text styles. Scores unchanged. |
| 2026-11-08 | D0188: `.ppt` build sounds resolve to the document’s imported media; missing sounds keep their builds silent |
| 2026-11-08 | D0186: `.ppt` Set Up Slide Show keeps its explicit RGB or master-scheme pen colour |
| 2026-11-08 | D0179: `.ppt` text keeps its ruler tab stops and default tab size (`TextRulerAtom`), so tabbed columns line up as in PowerPoint |
| 2026-11-08 | minor | D0174: legacy `.ppt` linked movies and sounds import as linked media clips, retaining poster frames and playback flags. Scores unchanged. |
| 2026-11-08 | D0178: `.ppt` entrance, emphasis and exit effects are read from the PowerPoint 2002+ timing tree (with / after previous, delays, durations, order, paragraph targets, triggers), replacing the down-level builds when present |
| 2026-11-08 | minor | D0175: legacy `.ppt` slides and notes pages show their footer row, including per-slide overrides and automatic date formats. Scores unchanged. |
| 2026-11-08 | D0173: `.ppt` WordArt keeps its words, font, size and styles, with its arch, wave or other shape as the matching preset text warp |
| 2026-11-07 | D0170: `.ppt` decks keep their custom shows and Set Up Slide Show options (show type, kiosk restart, loop, timings, slide range or custom show) from [MS-PPT] `NamedShowsContainer` and `SlideShowDocInfoAtom` |
| 2026-11-07 | D0171: `.ppt` embedded sounds (`SoundCollectionContainer`, [MS-PPT] 2.4.16) become media once, and slide transitions and shape actions keep their sound and loop (`SlideShowSlideInfoAtom.soundIdRef`, `InteractiveInfoAtom.soundIdRef`) |
| 2026-11-07 | D0169: `.ppt` text hyperlinks keep their click and hover actions, on the linked words only |
| 2026-11-08 | D0180: `.ppt` PICT (Macintosh) pictures show: their bitmaps (BitsRect, PackBitsRect, DirectBitsRect and region variants) decode to BMP and their QuickTime JPEGs open as is; vector-only PICTs still don't show. |
| 2026-11-07 | D0167: `.ppt` slide comments open as review comments (author, initials, text, date, position), read from `Comment10Container` in the slide's `___PPT10` programmable tag ([MS-PPT] PP10SlideBinaryTagExtension), and save to `.pptx`. |
| 2026-11-07 | D0165: `.ppt` shapes keep their build animations (effect, direction, on click / after previous with delay, order, by paragraph, hide after) from `AnimationInfoAtom`, so the show plays them and a `.pptx` save writes them |
| 2026-11-07 | D0164: tables in `.ppt` files open as tables (rows, columns, merged cells, cell text, fills, margins, border lines) instead of groups of rectangles and lines |
| 2026-11-07 | D0163: `.ppt` shapes keep their click and hover actions (hyperlinks, slide jumps, programs, macros, custom shows, media) from [MS-PPT] InteractiveInfo and ExObjList records |
| 2026-11-07 | D0161: notes pages keep their own colour map (`overrideClrMapping`), background (`p:bg`) and `cSld` name through PPTX and native saves; absent ones stay absent. Notes drawing and scores unchanged. |
| 2026-11-06 | D0153: PowerPoint 97–2003 `.ppt`/`.pot`/`.pps` files open, import only (upstream #1137 by OliWoly): `crates/ppt` reads the compound file, presentation records and OfficeArt drawings; saving asks for a new name |
| 2026-11-06 | D0152: an Office 2016 chart's title with no weight of its own is regular, as PowerPoint draws it, unless the style part sets `b`. Scores unchanged. |
| 2026-11-06 | D0151: a bullet (glyph or drawn-shape) casts the outer shadow of its paragraph's first run, drawn as that run's text shadow. Scores unchanged. |
| 2026-11-06 | D0140: Save/Save As keep .pptm/.potm/.ppsm macro-enabled, with their VBA project. Save As file-type list remains pending; scores unchanged. |
| 2026-11-06 | D0154: charts with a date axis (`c:dateAx`) and date-serial categories place points by date on a time scale (day, month or year slots) with labels every automatic or file-given major unit; scores unchanged. |
| 2026-11-06 | D0144: consecutive lumMod/lumOff steps retain unrounded HSL; 21 lighter-theme tint samples match within one RGB level. Scores unchanged. |
| 2026-11-06 | D0148: 3-D column and bar primary value axes omit automatic headroom; data maxima 5 and 90 end at 5 and 90. File bounds and units still win; chart scores unchanged. |
| 2026-11-05 | D0139: PPTX library retains opaque VBA projects and exports .pptm/.ppsm/.potm with macro-enabled content types; plain formats omit VBA. Engine/UI macro saves remain pending; scores unchanged. |
| 2026-11-05 | D0138: substituted Webdings filled circles in metafile previews draw one em across, centred in their advance cell and 0.30 em above the baseline. Scores unchanged. |
| 2026-11-04 | D0129: scRGB and HSL source coordinates and ordered transforms survive PPTX and native saves; RGB edits replace the source kind. Rendering parity is not assessed; scores unchanged. |
| 2026-11-04 | D0121: chilly translucentPowder and dkEdge front-face lighting fitted to measured export colours; three-point matte and freezing unchanged. Scores unchanged |
| 2026-11-04 | D0122: Carlito underline matches Calibri in PowerPoint: about 1.85 pt below baseline and 1 pt thick at 16 pt, for all styles |
| 2026-11-04 | D0128: table cell 3-D properties (`a:cell3D`) and cell property extensions (`a:tcPr/a:extLst`) are kept through PPTX saves and native JSON; cell text, margins, borders and fill stay editable. Rendering and scores unchanged |
| 2026-11-04 | D0127: gradient, pattern and explicit no-fill underline fills (`a:uFill`) survive saving; picture ones are not kept. Scores unchanged |
| 2026-11-04 | D0123: authored field IDs and relationship-free field-local paragraph properties survive native and PPTX saves; missing or invalid IDs use deterministic fallback. XML tests only; rendering and scores unchanged |
| 2026-11-04 | D0118: Wingdings 0xA8 bullets map to U+25FB hollow squares. Scores unchanged |
| 2026-11-04 | D0119: box and whisker charts below zero use automatic bounds at whole major units (-78..128 gives -100..150 by 50); file-given bounds and positive-data axes are preserved. Scores unchanged |
| 2026-11-03 | D0102: shape effect DAGs, including empty graphs, retain ordered containers, references, attributes and colour transforms through PPTX saves and native JSON; effect edits supersede the source. Rendering and scores unchanged |
| 2026-11-03 | D0095: line series honour no-line formatting; marker fills, outlines and per-point overrides read, render and round-trip, including marker-only legend keys. Scores unchanged |
| 2026-11-02 | D0076: Symbol bullets use the Symbol encoding for minus, Greek and other symbols, with printable ASCII fallback; Wingdings code 0x2D maps to the closed mailbox with raised flag. Scores unchanged |
| 2026-11-02 | D0073: series and per-point pie explosion read, drawn and saved; offsets bounded to 0–400%. Scores unchanged |
| 2026-11-02 | D0077: line-series legend keys centre the series marker on the line, capped at size 7 with the plot outline; layout and plot unchanged. Scores unchanged |
| 2026-11-02 | D0075: line-series legend keys draw a short line in the series colour and stroke width; filled keys retain their squares |
| 2026-11-02 | D0074: chart marker symbols and automatic per-series markers drawn at their point size; marker size retained on PPTX save. Scores unchanged |
| 2026-11-02 | D0070: 100% stacked line and area charts import, draw normalized to 100%, and save as percentStacked; chart commands accept percentline and percentarea. |
| 2026-11-07 | PPTX slide-list entries with missing relationships are reported in lostSlides instead of silently omitted. The engine opens the partial deck as a repaired copy with no original save path. Slide lists over 10,000 entries are explicitly refused before a partial load; exactly 10,000 remain supported. Synthetic 13-slide regression; does not establish the cause of #1910's field report. |
| 2026-11-07 | Text inside a group whose child coordinates scale its shapes is laid out for export as the slide draws it, at the shape's size in points, so the PDF text layer and the boxes of its text hyperlinks lie on the drawn text. SmartArt groups, whose child space equals their frame, are unchanged |
| 2026-11-04 | Ogg Opus recovery keeps trailing packets without granules in the total duration, matching their recovered positions; valid end trimming stays covered |
| 2026-11-03 | Web: the `?host=parent` bridge (as in GridCraft, WordCraft and PdfCraft) lets a same-origin page that frames DeckCraft send a presentation and store its saves; Save writes an opened .pptx back as .pptx under its own name, as on the desktop |
| 2026-11-02 | Slide show on Linux and the BSDs: Presenter View stays off when winit lists exactly one display, as in PowerPoint; if it lists none, the setting is kept. On one display the presenter window covered the show, and the hidden window stalled every frame: slide changes took up to ~1.7 s under Hyprland (#1156) |
| 2026-11-02 | Native and PPTX saves retain optional table right-to-left direction, including explicit false and omission; two-save round-trip tests keep labeled columns in order |
| 2026-11-02 | Text runs preserve alternate-language metadata independently from the main language through native and PPTX saves |
| 2026-11-02 | Picture compression measures displayed dimensions through nested group transforms; checklist score unchanged |
| 2026-11-02 | Deleting slides removes their IDs from every custom show; the cleanup is undoable and survives native save/reopen |
| 2026-11-02 | Reused slides scale their geometry and content dimensions to the destination slide, including kept source masters and layouts; the reuse picker still lacks thumbnails |
| 2026-11-02 | File › About replaces the unused Account page, with version, project links, contributor/model credits and appearance preferences |
| 2026-11-02 | PPTX reflection effects keep their authored start position, affine scale/skew, direction and fade, alignment, and rotation flag through native and PPTX saves |
| 2026-11-03 | Reuse Slides brings along referenced custom table styles, including grouped tables, and remaps conflicting style ids without changing destination tables |
| 2026-11-02 | Tiled picture fills in groups: a tile (`a:blipFill` with `a:tile`) keeps its size, offset and anchor in slide points whatever the group's child-coordinate scale, uniform or stretched unevenly, nested or flipped (also a group's own tile fill passed to its members, and a picture shape's own tile, with its shadow and reflection), and tiles with `rotWithShape="0"` keep their size in points at any zoom, as PowerPoint draws them (measured on its own PNG export of a synthetic probe deck: every grouped case within ~3/255 of the ungrouped control's own difference from PowerPoint, which is ~13/255 from resampling). Before, a group whose child space was ~1800 times smaller than its box showed one flat texel of the texture (a Venn diagram with paper-textured circles and a hatched intersection) |
| 2026-11-01 | Ctrl+V of a picture copied in a browser (Copy Image) pastes the picture, not a text box with its link and alt text; the link still pastes as text when no picture came with it |
| 2026-11-01 | Copy, Cut, Paste, Duplicate and Alt+drag of a title, body or other placeholder on a slide keep its look: the copy is a regular shape that takes the size, font, bullets, indents, autofit and box its layout and master gave it, instead of 18 pt unbulleted text |
| 2026-11-01 | Clipboard: Ctrl+C, Ctrl+X and Ctrl+V use the system clipboard again, so text and pictures paste from other apps and in-app copies paste back. Since the egui 0.37 migration (#1350) the desktop build had a clipboard that only worked inside the app. On native Wayland, text goes through egui's Wayland clipboard; HTML stays on X11, macOS and Windows |
| 2026-10-31 | No Fill shape interiors allow selection and editing of underlying objects, even when a quick style remains; hit-testing uses the renderer’s fill resolution. Outlines, rotation, text targets and actual fills keep their hit behaviour (#1621) |
| 2026-11-02 | D0059: text body overflow and WordArt origin retain explicit values and absence in PPTX and native saves; rendering and scores unchanged |
| 2026-11-02 | D0060: alternate language (`altLang`) and optional height normalization (`normalizeH`) survive PPTX saves on runs, paragraph defaults and paragraph ends, including false and absence. Rendering, proofing and scores unchanged |
| 2026-11-02 | D0061: table cells preserve optional horizontal overflow and centered-anchor settings through PPTX and native saves. Layout and scores unchanged |
| 2026-11-02 | D0062: PPTX photo album layout, frame and flags and each shape’s photo membership survive PPTX and native saves. Scores unchanged |
| 2026-11-02 | D0063: slide master placeholder animation switch (`p:sld/@showMasterPhAnim`) survives PPTX and native saves, preserving explicit false, true and absence. Playback and scores unchanged |
| 2026-11-02 | Chart value axes honour reversed order (`c:orientation val="maxMin"`) and where the other axis crosses (`c:crosses` min/max, `c:crossesAt`); both survive save. Scores unchanged |
| 2026-11-02 | D0069: notes slides keep their slide number placeholder and custom slide image and notes body positions through PPTX saves; a notes page with only an empty body and a slide number is still not written. Rendering and scores unchanged |
| 2026-11-02 | D0064: custom geometry formulas, handles and arcs survive PPTX/native saves and resize/rotation; model geometry edits invalidate the retained XML. Scores unchanged |
| 2026-11-01 | D0049: layout/master animations kept on PPTX save; timelines with missing shape targets are dropped. Playback and scores unchanged |
| 2026-11-01 | Text with an explicit empty effect list stays without inherited shadow or glow and keeps that list on PPTX save; a glow-only list also replaces inherited effects |
| 2026-11-01 | Text, bullet and theme fonts retain classification and charset hints in PPTX; changing a face clears its old hints. Scores unchanged |
| 2026-11-01 | Shape lock flags survive PPTX and native saves; Size and Position remembers each shape’s aspect setting (D0036). Scores unchanged |
| 2026-11-01 | Theme system colour names and RGB fallbacks survive PPTX save; editing a slot drops only its system name (D0037). Scores unchanged |
| 2026-11-01 | D0040: text iteration (`p:iterate`) preserves word/letter units, delay and direction, including paragraph builds; playback unchanged. Scores unchanged |
| 2026-11-01 | Picture imgLayer effects and opaque HD Photo originals retained on PPTX save; rendering scores unchanged |
| 2026-11-01 | Copied text ranges carry their picture bullets and run sounds: pasting into another presentation brings the media in the same undo step, remapping ids that clash (D0028) |
| 2026-11-01 | Undo right after an AutoCorrect or AutoFormat change takes back only the change and puts the typed text back; the typing stays its own step (D0029) |
| 2026-11-01 | Copied table cells paste as a new table or into a selected cell range, preserving cell formatting and plain-text clipboard output (D0026) |
| 2026-10-31 | PPTX: linked OLE objects stay linked on save (the external `oleObject` relationship is carried and re-created, never fetched) |
| 2026-11-01 | Title and body placeholders use master text defaults without presentation default italics; explicit run formatting and other-style inheritance are preserved |
| 2026-11-01 | Scatter charts draw connecting lines with series colour, width and smoothing; marker-only defaults, explicit no-fill lines and hidden markers survive chart rebuilds (D0020). |
| 2026-11-01 | Notes Page and PDF notes pages draw each slide’s own header, date, footer, slide number and extra notes text |
| 2026-11-01 | Charts from older files draw PowerPoint's implicit gridlines, axis lines, value-axis ticks and black labels where the file gives them no formatting; the file's own gridline and axis lines are drawn and kept when the chart is rebuilt |
| 2026-10-31 | Control-server refusal timing test allows half the serial drain cost, tolerating load while detecting serialized drains |
| 2026-10-31 | chart theme override colours render locally; override XML, relationships and content types survive saves and chart edits |
| 2026-10-31 | PPTX: action settings Run macro, Hyperlink to another presentation's slide, OLE verb and No action survive open and save with PowerPoint's attribute values; the show never runs them |
| 2026-10-31 | layout and master transitions survive PPTX saves and supply slide-show and preview defaults |
| 2026-11-01 | Slide show: click targets follow each shape's geometry (preset or custom path, rotation, flips, groups; no-fill outlines; line strokes), not its bounding box |
| 2026-10-31 | Broadside (Jolly Roger Office fork): rebrand through one `brand` module, no self-updater, Parchment / Midnight Sea chrome, a code-drawn icon, `pirate_speak` flavour strings, Treasure Map and Midnight Voyage slide themes, headless `ui_shot` example |
| 2026-10-31 | Missing-image pictures retain their picture kind and formatting, draw a black device hairline and round-trip as `p:pic` with empty `p:blipFill` |
| 2026-10-31 | PPTX: a master without `p:txStyles` or a presentation without `p:defaultTextStyle` (LibreOffice writes neither) is saved without them, so text keeps its size and kerning; LibreOffice-written decks now round-trip pixel-exact |
| 2026-10-31 | PPTX charts: a title's run size wins over its paragraph default (LibreOffice writes a 13 pt default around an 18 pt run) |
| 2026-10-31 | Save never writes the native format over a `.pptm`/`.ppsm`/`.potm`/`.ppt`/`.odp` it opened: Ctrl+S asks for a new name (offered as .pptx); an explicit path in such a format is refused |
| 2026-10-28 | Interface languages (#15): DeckCraft reads the craft-i18n catalogs (`CRAFT_I18N_DIR`, pinned in `craft-i18n.rev`), follows the system language and has Preferences › Interface language and `app.language`. German is the first language: ribbon, menus, command palette, status bar, File tab, dialogs and panes |
| 2026-10-30 | Print-preview tests use the URL emitted by egui and its exact file path; previews are explicitly removed before the macOS process exits |
| 2026-10-30 | `slide.actions` lists shape click and hover actions and text-run hyperlinks (including table cells and grouped shapes) for audit; listing never runs an action. The UI pane is a follow-up |
| 2026-10-29 | Slide Show: going back to the previous slide plays the transition of the slide being left, reversed, as PowerPoint does, instead of the previous slide's own entrance transition (#1531); a jump (Go to Slide, links) still plays the target slide's transition |
| 2026-10-27 | Set Up Slide Show ▸ Keep mouse cursor visible: a full-screen show no longer hides a still pointer, so the choices of a branching deck stay visible and clickable; the setting is kept with the user's preferences (`ui.json`, `showKeepCursor`), off by default (#1445) |
| 2026-10-25 | A photo in a picture placeholder is cut into the shape its layout gives the placeholder, as PowerPoint draws it: a layout's round picture placeholder keeps a slide's photo in a circle with the layout's white border, where it came out as a rectangle (the reader only passed `p:sp` placeholders to `inherit_placeholder_geometry`, not `p:pic`) |
| 2026-10-28 | CLI `run --cmd-file FILE` reads UTF-8 commands in order alongside `--cmd`, skips blank/comment lines, and reports file/line errors before final save/export (#1098) |
| 2026-10-28 | MCP accepts repeated `--automation-read-root` and `--automation-write-root` flags for access to multiple folders (#1154) |
| 2026-10-26 | Slide reorder: dragging one of several selected slides in the thumbnail pane or the Slide Sorter moves the whole selection, as one run in deck order and one undo step; the slides stay selected and join the section they land in. `slide.move {ids, to}` does the same from the control channel and MCP; dragging an unselected slide still moves only that slide |
| 2026-10-26 | A space, digit or punctuation after a symbol-font character (`a:sym`, e.g. a Wingdings arrow typed in a run) draws in the run's own font, as PowerPoint does; it stayed in the symbol font, whose space is about four times as wide (synthetic probe) |
| 2026-10-29 | Review ▸ Accessibility checks text runs in every paragraph and nested group descendants for low contrast, reporting each affected shape once; the all-black control stays clear |
| 2026-10-21 | PowerPoint 97–2003 `.ppt`, `.pot` and `.pps` files open (#239): a new `crates/ppt` reads the compound file, the presentation records and the OfficeArt drawings into the model (masters, title masters as layouts, slides, styled text, shapes, pictures, notes). Saving asks for a new name; a `.pps` from the system starts the show |
| 2026-10-25 | Windows installer: the Start menu shortcut takes the icon embedded in `deckcraft.exe` instead of an MSI `<Icon>`, so a taskbar pin keeps its icon after an update (#1114); a pin that already lost it has to be unpinned and pinned again once |
| 2026-10-29 | Picture Format: the Picture Styles row shows as many styles as leave room for the groups after it, and its arrow opens all 24. With every style in the row, Crop and Size sat past the ribbon's edge in any window narrower than about 2500 px, so Crop could not be seen without scrolling the ribbon (#1232). In the default 1440 px window Crop, Height and Width are now in view, and from 1600 px the whole tab fits |
| 2026-10-24 | AutoFormat as you type: a paragraph that starts with `*`, `-`, `--`, `>`, `<>`, `1.`, `1)`, `I.`, `i.`, `A.`, `a.` or `a)` and a space or tab becomes a bulleted or numbered list in that style; Backspace right after puts the typed text back, and Tools ▸ AutoCorrect and `text.autocorrect {lists}` turn it off |
| 2026-10-24 | Tables: while the caret is in a cell, dragging into another cell selects that range of cells (shaded, merged cells taken in whole), and Shift+arrow grows or shrinks it; formatting applies to the selected cells only, and Delete clears their text and keeps the table |
| 2026-10-24 | Preferences ▸ Measurement units: inches or centimetres. The Format pane's Size and Position fields, Shape Format ▸ Size on the ribbon, the Slide Size dialog and the ruler show and take the chosen unit; the deck still stores points (#1326) |
| 2026-10-23 | Chart text colour: `chart.options {textColor}` and Font Color on a selected chart colour its title, axes, legend and data labels; the colour is written to the chart part (`c:txPr` on the axes, legend, labels and chart, the title's run defaults) so an imported chart keeps its `txPr` colours through an edit and a save; text without a colour of its own takes PowerPoint's default, the theme's text colour at 65 % plus 35 % (595959 on a light theme, light grey on a dark one) |
| 2026-10-24 | A picture's own fill shows behind its transparent pixels, and an embedded object (an old equation, `p:oleObj`) takes the fill and outline of its fallback picture, as PowerPoint for Mac draws them (synthetic probe: a half-transparent PNG on orange and on yellow with an outline); on a private 166-deck corpus 51 slides of equations on coloured boxes move closer to PowerPoint's PDF, none further |
| 2026-10-23 | Format Background ▸ Apply to All also sets the background of the slide masters the slides use (and clears their layouts' overrides), so new slides keep it (#891) |
| 2026-10-22 | Table text takes the master's other-text style (`otherStyle`), shapes and text boxes the presentation's default text style, as PowerPoint for Mac draws them (synthetic probe: 14 pt cells under a 14 pt `otherStyle` and a 26 pt `defaultTextStyle`); a private deck's table had been drawn 20 pt instead of 18 |
| 2026-10-18 | Find (Ctrl+F): "Find what:" has the keyboard as soon as the dialog opens, and keeps it after Enter finds a match, so the search can be typed and changed without clicking the field (#951) |
| 2026-10-24 | Columns dialog: Home › Columns › More Columns… and Format Shape › Text Box › Columns… set the number of text columns (1 to 16) and the spacing between them in inches, in one undo step; `format.columns` with no fields opens it, and a key left out keeps the text box's own value |
| 2026-10-18 | Duplicate (Ctrl+D) repeats a move: duplicate a shape, move the copy, and the next Duplicate places its copy the same distance further on, as in PowerPoint (#966) |
| 2026-10-26 | Duplicate (Ctrl+D) names the copy as PowerPoint does: a shape with an automatic name ("Rectangle 1") gets the next one ("Rectangle 5", also for the shapes inside a duplicated group), and a name you chose ("Hero") stays as it is instead of becoming "Hero copy" |
| 2026-10-22 | Slide Show: while animations play, each frame draws only the slide's shapes over the slide's backdrop (background, master and layout graphics), rendered once and ahead of time. A full-slide picture with a glow in the layout re-rendered at every frame held animations to 2–3 frames a second (~390 ms a frame at 1080p); now ~28 ms |
| 2026-10-22 | Animation Pane ▸ Play From: with an effect selected, the pane's play button starts the canvas preview at that effect, with the effects before it already played. With nothing selected it is still Play All |
| 2026-10-21 | Opening a .pptx puts the text of shapes without an anchor at the top even when the theme's shape defaults (`spDef`) centre new shapes, as PowerPoint for Mac draws them; checked with a synthetic probe and on a private 166-deck corpus (51 slides closer to PowerPoint's PDF, none further) |
| 2026-10-23 | A shape with no fill and no line (a text box) no longer draws its shape-level glow as a halo round its box; the text's own glow is all PowerPoint shows |
| 2026-10-24 | Slide Show: Ctrl+wheel (Cmd+wheel on a Mac) over the slide zooms in and out around the pointer, four notches per doubling, up to 4×, as in PowerPoint; zooming back to the whole slide leaves the zoom, and the plain wheel still turns the page (#1286) |
| 2026-10-23 | Normal view: a slide zoomed past the window gets a horizontal and a vertical scroll bar on the axes that overflow; drag the thumb or click the track to reach every edge (#1157) |
| 2026-10-22 | Shape Fill and Shape Outline format the members of a selected group, including nested groups, in one undo step. Fill transparency retains each member's effective colour (#1079) |
| 2026-10-21 | 3-D contours, extrusion depths and bevels keep their size in points inside a group whose child coordinates scale its shapes: a 1 pt contour on a small extruded cube in a legacy group drew hundreds of points wide, a band across the slide |
| 2026-10-21 | Groups nest at most 32 deep (`arrange.group` refuses more), as deep as PPTX import reads and slides draw: a deck grouped 39 or more levels deep saved without complaint and then could not be opened again |
| 2026-10-21 | Review › Language has *Whole presentation*: one proofing language for every text box, table cell, note, master and layout, and the default for new text (`format.languageAll`, one undo step); the per-selection language still works |
| 2026-10-20 | Chart number formats with explicit empty positive, negative or zero sections hide the corresponding labels, including all values with three semicolons; a blank whole format still uses General. Synthetic formatter regressions |
| 2026-10-22 | Chart bars and their legend keys draw the series' own pattern fill (`a:pattFill`, now read and written) and draw nothing for `a:noFill`, with the series outline where it has one, as PowerPoint for Mac does (synthetic probe); they took the palette's colour before. Lines, areas and markers use a pattern's foreground colour |
| 2026-10-24 | Format Shape and Format Background ▸ Pattern fill: a gallery of the 48 preset patterns PowerPoint offers, drawn in the current colors, with Foreground and Background color menus. Format Shape could only set 25 % in accent 1 on background 1, and Format Background listed 10 presets by their XML names |
| 2026-10-25 | Format Shape ▸ Fill: Slide background fill shows the slide background through the shape (`shape.fill {background: true}`, saved as `useBgFill`). A shape opened from a file with this fill showed it as Automatic, and the pane offered no way to set it |
| 2026-10-21 | Reuse Slides: pick which slides of the other presentation to insert from a list (`slide.reuseList`, #1103) |
| 2026-10-21 | Slide list and slide sorter: Shift+click selects a range of slides and Ctrl+Shift+click adds it to the selection (`slide.selectRange`, #1105) |
| 2026-10-23 | Save as Picture… on a shape's right-click menu: the selected shapes as one picture cut to them, PNG (see-through around them), JPEG, GIF, TIFF or BMP by the file name; a shape inside a group is saved as the slide shows it (`shape.saveAsPicture`) (#1073) |
| 2026-10-18 | Native chart sidecar bytes move from JSON arrays into referenced ZIP entries, with shared media byte/item limits and bounded reads; older inline sidecars still load. Synthetic format regressions cover large workbooks and malformed members |
| 2026-10-18 | Slide thumbnails and the Slide Sorter render only the slides in view: on a deck of more than 600 slides they used to evict their own thumbnails, so the pane flashed white and never finished (#969) |
| 2026-10-18 | Resizing with the mouse snaps the edge being dragged to the slide, guides and other shapes: a fixed edge that already lined up used to take the snap and leave the dragged edge free, and a fixed edge near a line shifted the dragged one (#961) |
| 2026-10-18 | Slide show: a video or audio clip is looked up on the slide it belongs to, so slides whose shape ids repeat (the PPTX import numbers each slide afresh) no longer play each other's clips (#994) |
| 2026-10-18 | About: Contributors and Models get their own fixed-size block below the tab row, so the tab row is no longer squeezed into the credits and the tabs keep answering (#843) |
| 2026-10-19 | README: the Linux runtime libraries a tarball or musl install has to provide — the `dlopen`ed X11/Vulkan/GL/dialog libraries with their Alpine and Void package names, the software-Vulkan fallback, and why fontconfig and freetype are not among them (#955) |
| 2026-10-17 | Opening a file caps absurd effect sizes (glow, soft edges, shadows, reflections, on shapes, text and table text) at what Format Shape allows: a glow of 10^18 pt in a .pptx made rendering ask for 34 GB and abort |
| 2026-10-17 | Opening a .deckcraft file whose shapes repeat an id gives the repeats fresh ids (groups, layouts and masters too), so the deck validates and edits by id find one shape |
| 2026-10-24 | Edit Points: hold Shift, Ctrl or Alt while dragging a point's handle to make it a smooth, straight or corner point, as in PowerPoint (Cmd and Option work as Ctrl and Alt on the Mac); the point keeps that type for the next drag |
| 2026-10-17 | Edit Points: turning a shape into a freeform is one undo step, so Undo brings the original shape back (it used to stay a freeform) |
| 2026-10-17 | While a placeholder's text is being edited, a click on a shape in front of it selects that shape instead of moving the caret, as in PowerPoint (#931) |
| 2026-10-16 | Symbol-font characters: a run's U+F0xx symbol code (from `<a:sym typeface="Symbol"/>`) now draws from the installed Symbol face even when it has no private-use mapping — Apple's Symbol on macOS maps the glyphs to real Unicode, so the code is remapped to that character (the Adobe Symbol encoding) instead of falling to a look-alike. Bullets and metafile text take the same remap |
| 2026-10-15 | Native saves keep an imported chart's embedded workbook, drawings and relationships; headless PPTX → edit → native save/reopen → PPTX tests verify the payloads and stale-workbook rejection |
| 2026-10-18 | Charts: a series' own data-label setting is honoured — numbers PowerPoint shows on a graph no longer disappear, and a bare `c:showVal` means on (#868) |
| 2026-10-15 | Render: quick styles render on empty placeholders — the fill gate now checks for style and line overrides too (#832) |
| 2026-10-15 | Canvas: the resize cursor follows the handle's rotated diagonal — rotated shapes showed the wrong diagonal cursor (#745) |
| 2026-10-20 | Tests: the Options dialog's Cancel, Esc and close button put the settings back the way they were (#878) |
| 2026-10-20 | Tests: Ctrl+A in the slide sorter selects every slide, as in PowerPoint (#936) |
| 2026-10-18 | Thumbnails: navigating slides with the arrow keys scrolls the thumbnail pane to keep the current slide visible (#917) |
| 2026-10-15 | PPTX trigger sequences keep separate On Click steps, including paragraph builds; synthetic import/edit/save/reopen and headless show regressions |
| 2026-10-16 | Export: PNG with a transparent background — the slide background is left out, only the slide's content is drawn (Export… dialog, File › Export, web download, `file.export`/`file.render` `transparentBackground`, `deckcraft-cli render --transparent`) (#784) |
| 2026-10-16 | Arrange ▸ Align: Align to Slide and Align Selected Objects, as in PowerPoint. One object aligns to the slide and several to each other until the other choice is ticked; the choice holds for that selection and also drives Distribute |
| 2026-10-16 | Fitted canvas: discrete mouse-wheel steps navigate immediately, including rapid and batched input, while trackpad gestures retain their cooldown and zoomed slides still pan. |
| 2026-10-16 | PPTX import: a paragraph build edited in PowerPoint (paragraphs with their own start, other shapes' effects in between, builds by 2nd-level paragraphs) takes PowerPoint's clicks in the show; it used to be rebuilt as one build, 34 clicks instead of 10 on the reporter's slide. Paragraph builds with sub-points save as PowerPoint writes them (#844) |
| 2026-10-15 | CLI: .txt and .md export includes table cell text, which it used to skip silently (#814) |
| 2026-10-15 | A `.pptx` slide that can't be read is reported, not dropped in silence: `lostSlides` from `file.open`, a message and a repaired copy in the app, a warning from `deckcraft-cli` (#203) |
| 2026-10-16 | AutoFormat as you type: ordinals (1st, 22nd, 103rd) get superscript suffixes after a space or punctuation; Tools ▸ AutoCorrect and `text.autocorrect {ordinals}` turn it off |
| 2026-10-16 | A PowerPoint Show (`.ppsx`) opened from the command line or the file association starts its slide show, as in PowerPoint; File › Open still opens it for editing (#862) |
| 2026-10-15 | Canvas: the Format and Animation Painter override the cursor to show the tool is armed (#830) |
| 2026-10-24 | Edit Points: Esc pressed before the mouse button is released cancels a point or handle drag, as in PowerPoint, and leaves the shape as it was with no undo step. Edit Points stays on after the cancel |
| 2026-10-15 | Edit Points: right-click a segment for Straight/Curved Segment, a point for Open/Close Path (`shape.segmentType`, `shape.openPath`, `shape.closePath`); Delete Segment and Add Point in the menu still to come |
| 2026-10-24 | Edit Points: right-click a segment for Add Point (at the pointer), Delete Segment (a closed outline opens there; grayed out on an open one) and Open/Close Path, as in PowerPoint (`shape.deleteSegment`) |
| 2026-10-15 | Design › Browse for Themes… with a `.pptx` or `.potx` brings its slide master and layouts, not just the theme: the master the current slide uses is replaced (a preserved one stays beside it), the template stretches to the deck's slide size, and each slide moves to the layout with the same name or kind and keeps its content. One undo step (#807) |
| 2026-10-15 | Clicking the frame of a text box or placeholder selects the box whole, so it can be moved, duplicated or deleted; only a click inside puts the caret in the text (#787) |
| 2026-10-15 | Review › Compare: Reject and Reject All drop revisions without applying them (`review.reject`); Accept All skips what was rejected |
| 2026-10-15 | PDF export and rendering: `anchorCtr` centres the drawn text block — right-aligned text no longer ran past the box edge (#736) |
| 2026-10-14 | connected MCP rejects unrelated, malformed, incomplete and oversized replies without replay; buffered unsolicited bytes force a fresh connection before sending (#718) |
| 2026-10-14 | Empty bulleted and numbered paragraphs show gray markers while editing, including on first click and after Enter. Markers use the list style and stay out of slide shows and exports. |
| 2026-10-13 | Interface font fallback continues to eligible installed faces when the first covering face is colour or exceeds the 48 MiB limit; document fallback order and the CJK/IME rendering assertions are retained (#101) |
| 2026-10-13 | PDFW2: adopt the shared writer with native unwind recovery and explicit font-embedding failures; preserve app-owned export behavior and keep reader dependencies out of production |
| 2026-10-13 | Eyedropper: Shape Fill, Shape Outline, Font Color and every other colour menu end with an Eyedropper that takes the colour drawn at a point of the slide (hover shows it, a click applies it, Esc cancels); `slide.colorAt` gives the same from scripts and MCP (#367) |
| 2026-10-13 | Slide show: Honeycomb's hexagons cover the whole slide again — the bottom quarter stayed black until the endpoint (#420) |
| 2026-10-13 | Copy and Cut from the ribbon, the slide's right-click menu and the menus put the text on the system clipboard, as Ctrl+C and Ctrl+X do (#431) |
| 2026-10-13 | Video seeks and loops keep newly decoded frames and end-of-stream notifications; stale generations are filtered when consumed (upstream #416). Deterministic queue coverage and repeated seeks across H.264, HEVC, VP9 and AV1 |
| 2026-10-14 | Presenter View handles the same keyboard navigation as the audience window, consumes handled keys before focused buttons, and remains available at the end screen. Regression tests cover presenter-only input, single-step navigation and Escape |
| 2026-10-13 | EMF and WMF rectangle clip regions (`INTERSECTCLIPRECT`, `EXCLUDECLIPRECT`, `EXTSELECTCLIPRGN`) limit later drawing. EMF+ records are still skipped |
| 2026-11-29 | D0686: shapes with a 3-D bevel ignore soft edges; `rotWithShape="0"` reflections mirror the shape as drawn on the slide, below its page bounding box |
| 2026-11-29 | D0680 (from #1463): MicroType Express embedded fonts (as PowerPoint writes them) are decompressed and drawn |
| 2026-10-13 | Embedded fonts (`p:embeddedFontLst`) are read, written and used to draw. TrueType, OpenType and Embedded OpenType faces load; MicroType Express subsets are kept for the round trip and still draw in a stand-in |
| 2026-10-13 | Codec parsers (#426): H.264 and HEVC quantiser offsets, Matroska block times, Opus granule timing and QuickTime PCM frame sizes are range-checked before the arithmetic, so a hostile number is a format error instead of an overflow |
| 2026-10-13 | WordArt Transform: Shape Format ▸ Text Effects shows the 40 text warps and No Transform; `format.textWarp` applies one to the selected text. Adjust handles are still open |
| 2026-10-13 | PPTX corpus round-trip for decks we author (open → save → reopen, package parts and text). A notes master's header and footer are kept instead of being replaced by an empty notes master |
| 2026-10-13 | PPTX round trip of comments, hyperlinks and actions, custom shows, rotated groups, and placeholders that inherit from the layout. Paragraph default formatting (`defRPr`, including a link) and action sounds (the clip, stop-previous, and a custom show's "Show and return") are kept. Embedded fonts and comment threads stay open |
| 2026-10-13 | PPTX round trip of text effects, autofit, columns, vertical and RTL text, tab stops, line spacing, theme effects, gradient and pattern fills, 3-D bevels and connectors. A run keeps its inner shadow, reflection and soft edge, and a bevel preset with no kept 3-D XML is written back. Embedded fonts and #70, #74, #77 stay open |
| 2026-10-14 | PPTX: an owned corpus round-trips SmartArt and OLE kept as XML, audio and video bookmarks and trims, a section with a hidden slide, slide-number and date fields, ink (as freeform lines), 3-D models (`.glb`, including the fallback picture) and animation repeat, bounce end and triggers. Relationship-bearing SmartArt and OLE (#203), playback options (#74) and rewind (#77) stay open |
| 2026-10-14 | Chart trendlines are drawn: linear, exponential, logarithmic, polynomial, power and moving average, with forecast and the equation and R² label. The value axis grows to include the fit |
| 2026-10-14 | Chart trendlines round-trip (type, polynomial order, moving-average period, forecast, intercept, equation and R²). An owned corpus slice also checks combo charts with data labels, merged tables with diagonal borders, and text columns, autofit, vertical text and a WordArt warp |
| 2026-10-14 | Insert › Icons: a gallery of Lucide stroke icons (release 1.56.0) inserted as custom shapes, no fill, round stroke scaled from the 24-unit design |
| 2026-10-14 | Size and Position dialog: height, width, rotation, scale and lock aspect ratio in one undo step, from Shape Format › Size and the shape menu |
| 2026-10-14 | Review: Previous and Next comment walk every comment in the deck; the Comments pane lists every slide and highlights the one you landed on |
| 2026-10-13 | View › New Window opens a second window on the same presentation. The window has its own slide and shows edits made in the first window. Arrange All is not included |
| 2026-10-14 | File › New starter decks: Briefing, Lesson, Pitch, Field Notes, Quarterly and Evening Talk, original text on our themes (`file.new {template}`, `file.templates`). The large template gallery is still open |
| 2026-10-14 | Slide Sorter sections: Add Section, rename in place, collapse a section, and drag the bar to move that section and its slides |
| 2026-10-14 | Text: an input method's composition in a table cell is underlined in place, with the caret and candidate window in that cell |
| 2026-10-14 | Edit Photo Album (`insert.photoAlbumEdit`): reopen the album's slides and re-flow them in one undo step, with black and white, rotation, brightness, contrast and an album theme |
| 2026-10-14 | Photo Album dialog (`insert.photoAlbum`): pictures and text boxes become slides in the open presentation, one undo step |
| 2026-10-14 | Design › Colors › Customize Colors… opens Create New Theme Colors: the open master's scheme name and twelve theme colours, applied in one undo |
| 2026-10-14 | Design › Fonts › Customize Fonts… opens Create New Theme Fonts: the open master's scheme name and its heading and body latin faces, applied in one undo |
| 2026-10-14 | Alt Text: Mark as decorative opens checked when the selection already is, so OK no longer clears it |
| 2026-10-14 | Insert Hyperlink: address, email, slide and ScreenTip open from the selection, so OK no longer replaces them with `https://` and an empty tip |
| 2026-10-14 | Insert › Date and Time: the ribbon and Insert menu open a format list (datetime1–datetime13) with a language and Update automatically. OK inserts one field, or the shown text when Update is off. English has every format; en-GB, French, Japanese and Swedish list the numeric date and 24-hour time |
| 2026-10-14 | View: the Zoom dialog takes a percent or Fit and applies it on OK. View ▸ Zoom opens it; the arrow still lists the presets |
| 2026-10-13 | PPTX corpus round-trip for tables, charts, animations, media, sections and masters/layouts (open → save → reopen, package parts and text). A handout master's header, footer, date and slide number are kept |
| 2026-10-13 | Playback stays with its document and its clip (#415): switching decks or closing the last one stops the previous sound, replacing a clip plays the new one, and the duration and decode caches keep the bytes they are keyed by |
| 2026-10-13 | Slide show: a laser pointer (Cmd/Ctrl+L, the show's laser colour, no ink). Checklist row Partial. The presenter window does not move the dot |
| 2026-10-14 | Slide Show: Show Media Controls writes the show setting and hides the playback bar and GIF button during the show |
| 2026-10-14 | During a show, a typed slide number is shown and Enter goes to that slide |
| 2026-10-14 | A custom show plays only its slides: Show in the Custom Shows dialog, Set Up Slide Show, or a click action |
| 2026-10-14 | Presenter view pauses and resets its timer (T, R) and changes notes size (A-/A+, brackets). The clock shows local time. Second-display placement stays with #433 |
| 2026-10-14 | See All Slides and zoom during a show: a thumbnail grid (G, or All), click to jump, and click-to-zoom at 2× (Z). Presenter view has Black, White, All slides and Zoom |
| 2026-10-13 | The command palette skips commands that need a value, so searching for Export runs the export dialog (#79) |
| 2026-10-14 | PNG and JPEG slide export record their resolution. The default 2 pixels per point is 144 dpi, so Preview and print show the slide's real size instead of twice that |
| 2026-10-14 | Design ▸ Effects: named effect schemes (DeckCraft, Soft, Crisp, Lift, Glow, Plain) replace the theme's fills, lines and effects and leave colours and fonts. `design.effects` |
| 2026-10-14 | Slide Master: Preserve on the open master or layout, and Title and Footers placeholder checkboxes. Two commands (`master.preserve`, `master.placeholders`) |
| 2026-10-14 | Trim Media: start, end and fades open from the selected clip, so OK no longer resets them to zero |
| 2026-10-14 | Format Background: a solid fill's transparency, and for a picture transparency, tile, offset, scale, alignment and mirror. Apply to All copies a picture background onto every slide. The same `design.background` command; dialogs stay 27 |
| 2026-10-13 | Editor slide rasters sit on the physical pixel grid, so small text stays sharp on a Retina display instead of being blurred by a linear filter between pixels (#184) |
| 2026-10-14 | Copy and paste with other apps: bold, italic and underline travel as HTML (Pages keeps them); a shape with no text still copies as DeckCraft objects so Ctrl+V pastes it (#182) |
| 2026-10-13 | Animations ▸ Preview plays the current slide's animations on the editor canvas (Play All does the same); Escape or a click stops it. Checklist row Preview in editor re-scored done |
| 2026-10-14 | A two-finger twist on the trackpad rotates the selected shapes, as one undo step. Pinch-zoom is unchanged |
| 2026-10-14 | A trackpad swipe turns the page: sideways when the slide fits the window, and any flick during the slide show. One gesture turns one page. Pinch-zoom is unchanged |
| 2026-10-14 | Format Shape: the Fill transparency slider shows the selected solid fill, and leaving it no longer clears that transparency |
| 2026-10-13 | Web file picker: a picture, sound, video or outline finishes on the document and slide that asked for it, and is dropped if that presentation was closed or the picker dismissed (#414) |
| 2026-10-14 | Paragraph dialog (Home › Paragraph launcher): alignment, first-line and hanging indents, spacing before and after, line spacing, and a Tabs dialog, each applied in one undo step |
| 2026-10-14 | Font dialog (Home › Font, the shape menu, Cmd+T): family, size, bold, italic, underline, colour, strikethrough, baseline, caps and character spacing, applied in one undo step |
| 2026-10-13 | Grid Options: spacing, snap to grid, snap to other objects, and whether gridlines and guides are drawn; the on-screen grid uses that spacing |
| 2026-10-13 | WordArt adjust handles: a selected text warp shows one yellow handle per adjust, and dragging it sets that guide value (one undo step) |
| 2026-10-14 | Draw: pen pressure scales ink width when the pointer reports it (a mouse or a missing reading stays at the pen width; a stroke saved as a flat 0.5 still draws at the pen width). Tilt is not read |
| 2026-10-13 | Saving a presentation keeps the embedded workbook behind an unchanged chart, and the chart part's relationships (#335). Editing the chart drops that workbook instead of writing numbers that no longer match it |
| 2026-10-13 | A presentation whose object ids are used up refuses to grow instead of handing out duplicate ids (#407) |
| 2026-10-13 | macOS: a Finder double-click, Open With, a drop on the Dock icon and `open -a DeckCraft deck.pptx` open the file (#138, #347). `Info.plist` now declares the documents DeckCraft opens (`.deckcraft`, `.pptx`, `.potx`, `.ppsx`, the same set as the Windows installer and the Linux desktop file, kept equal by a test), and the `kAEOpenDocuments` Apple event is handled through the pinned `fmv-macos-events` crate as in GridCraft; the `-psn_` argument older macOS adds on a Finder launch is ignored. PowerPoint stays the default until the user picks DeckCraft |
| 2026-10-13 | Slide transitions like PowerPoint: every transition and option measured frame by frame against PowerPoint's video export and retuned (curves, directions, soft edges, 3-D perspective, contents moving over backgrounds); PowerPoint's own XML elements and defaults read and written (diagonal Wipe, Zoom, Shape In/Out, Glitter Hexagons, Shred In/Out, Page Curl Single); `deckcraft-cli render-transition` renders frames headless |
| 2026-10-13 | Wild text cases measured against PowerPoint (102 synthetic slides): bidi by run language, East Asian vertical text upright, mongolianVert/wordArtVert/wordArtVertRtl, underline styles and strikethrough at the font's metrics, centre/right/decimal tabs, East Asian, Thai, Hindi, Arabic and Hebrew numbering, small caps, all-caps "ß", transparent text, soft hyphens, kinsoku, rtlCol and just/dist anchoring, emoji presentation, fallback faces that no longer move the baseline |
| 2026-10-13 | Render matches PowerPoint more closely on wild shape, picture and table cases: even-odd custom paths, dashes and caps, arrowheads, radial and path gradients, tile rects, rotWithShape, gradient lines, shadows cast by what is drawn (group and perspective too), group fill, picture borders, tiles, reflection, recolour (biLevel, alphaInv, brightness/contrast), table borders and grid default, 20+ preset shapes by their ECMA formulas, default miter joins, and approximate 3-D bevels, cameras and face lighting |
| 2026-10-13 | Slide show for interactive decks: click-triggered animations play (one step per click, repeating, applied in click order), a slide the show returns to keeps its state and its triggered animations go on where they stopped, shapes an animation has hidden cannot be clicked, a shape without an action blocks the one beneath it, hand cursor over clickable shapes, "advance on click" off respected |
| 2026-10-12 | SmartArt import: text laid out on its `dsp:txXfrm` text rectangle, not squeezed into the shape (list layouts no longer show text in narrow columns) |
| 2026-10-12 | Title bar: Export button next to Save, opening the Export dialog on every platform (a shortcut beside File › Export) |
| 2026-10-13 | PPTX export writes modern threaded comments (`p188`) next to the flattened legacy part; replies and resolved state survive a round trip, and real PowerPoint decks stop importing their comments twice (#70) |
| 2026-10-12 | Canvas: a right click selects the shape under the pointer before the context menu opens (`contextclick` pointer kind for the control channel and MCP); in edited text the menu offers text items |
| 2026-10-12 | Canvas: dragging the frame of a text box being edited moves it (move cursor on the frame, one undo step); the caret zone follows rotated boxes |
| 2026-10-13 | Start screen: a missing Recent file is marked and its click shows the error there; entries can be removed from the list (#172) |
| 2026-10-12 | Tables: the caret and text selection show in the cell being edited; clicks and double-clicks place the caret in the clicked cell (and select the word); dragging inner column borders, the right edge and row borders resizes them in one undo step; Tab skips cells hidden under a merge |
| 2026-10-12 | Objects off the slide show and can be selected and moved around it in Normal view, as in PowerPoint; the show, exports and thumbnails still clip to the slide (#270) |
| 2026-10-12 | Korean, Japanese and Chinese input: IME composition shown in place and underlined, one undo step per composition, candidate window at the caret (slide text, notes, fields); interface text (title, notes, outline, sections, comments) borrows installed fonts for scripts the interface fonts lack (#101) |
| 2026-10-12 | Selection Pane like PowerPoint (#133): front-most first, groups fold, drag and drop restacks among siblings, Bring Forward / Send Backward, Show All / Hide All, eye, rename in place, keyboard; Lock (pane padlock, canvas menu) keeps objects from moving, sizing or rotating and round-trips PowerPoint's locking attributes |
| 2026-10-12 | Text keys like PowerPoint for Windows (#268): Ctrl+arrows and Ctrl+Shift+arrows by word (punctuation, CJK, emoji, RTL), Ctrl+Backspace/Delete with smart spacing, Ctrl+Up/Down by paragraph, Ctrl+Home/End, End on wrapped lines, Ctrl+]/[ and Ctrl+Shift+>/< font size, Shift+F3 case cycle, word and paragraph selection |
| 2026-10-12 | EMF/WMF pictures draw their text (fonts, alignment, dx advances, escapement, symbol fonts), pattern and hatch brushes, PATBLT and the XOR/AND see-through shadow; legacy OLE objects show their VML preview and ActiveX controls their pictures |
| 2026-10-12 | File tab (Backstage) like PowerPoint's (#76): File or Alt+F opens Home, New, Open, Info, Save, Save As, Print, Export, Close, Account and Options over the window, Esc or Back returns, arrows walk the side menu; the start screen is File › Home. Pages run the existing file commands; new `file.info`, print slide ranges (`"1-3, 5"`), Print through a PDF, Ctrl+P, and Close/Ctrl+W ask about unsaved changes |
| 2026-10-12 | WordArt text warps (`prstTxWarp`): all 40 presets drawn, curves fitted to PowerPoint by observation; warp adjusts round-trip |
| 2026-10-12 | Render: line widths, dashes and arrowheads inside a group no longer scale with the group's child-coordinate mapping, so a group in a small legacy child space (scale about 1600) draws thin lines instead of covering the slide (#233) |
| 2026-10-12 | `deckcraft-cli help` and each subcommand's `--help` explain the CLI to an agent; `describe` spells out a command's parameters and what it acts on; `commands` lists one command per line |
| 2026-10-11 | Animated GIF export of the deck: the Export… dialog (Animated GIF), `file.export` format `gif`, CLI and MCP (#171) |
| 2026-10-10 | Progress docs restructured; full re-measure (breadth 79%, ready ~55%, mainstream ~53%, essentials ~62%, alpha). Landed: Animation Painter (#54), Morph geometry outlines (#27), animated GIF playback (#39), hyperlink colour and following links in the show (#37, #45), date fields in their own format (#36), flipped shapes keep readable text (#35), show transition fix (#46), start screen from the Home button (#49), MCP export lists PDF (#65), OmaStore manifest (#57) |
| 2026-10-09 | v0.4.0 released. UAX #9 bidi and Arabic shaping (#4), Morph with Words and Characters (#5), tables grow to fit and PDF cell text (#14), rotating log file (#7), DX12 default on Windows (#16), H.264/HEVC overflow hardening (#2), PPTX sniffing anywhere in the zip (#19) |
| 2026-10-08 | v0.2.0 and v0.3.0 released: Windows arm64, Flatpak aarch64, AppImage zsync updates, branded DMG |
| 2026-10-07 | v0.1.0 released, signed and notarized; About window with contributor credits (#3); PrintCraft renamed PdfCraft |
| 2026-10-06 | Renamed SlideCraft to DeckCraft. PPTX import/export, PDF export, media playback with pure-Rust codecs, connectors with glue, freeform tools, merge shapes, AutoRecover, gradient editor, web build, release CI, parity catalogue |
| 2026-10-05 | M0: workspace, model, geometry, fonts, text, renderer, engine, MCP, CLI, PowerPoint-style egui UI, slide show engine |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-04 | minor | Progress log: password-protected `.pptx` and `.ppt` open through a Password dialog (#435); `docs/file-format-parity.md` encryption row `no` → `yes` for reading |
| 2026-12-01 | trivial | Progress log: Save as Picture Presentation (from storytold/deckcraft#2097); parity scores unchanged |
| 2026-11-29 | trivial | Progress log: next-slide prefetch covers slides with animated GIFs (#1657); parity scores unchanged |
| 2026-11-28 | trivial | Progress log: 43 more Lucide icons in Insert › Icons (#1650). Scores unchanged |
| 2026-11-28 | trivial | Progress log: Format Painter onto text in another box (#1216). Scores unchanged |
| 2026-11-20 | trivial | Progress log: WMF scale and offset mapping records (#2069); scores unchanged |
| 2026-11-16 | trivial | Progress log: export all slides as PNG or JPEG from the File tab (#2019); scores unchanged |
| 2026-11-16 | minor | D0538: measured width tables now cover more punctuation, digits and accented letters: 672 additional advances in 52 style tables, measured from PowerPoint PDF exports of 140 decks. Scores unchanged. |
| 2026-11-16 | minor | D0539: measured Rockwell bold, Agency FB, Brush Script MT and Script MT Bold advances from PowerPoint PDF exports. Scores unchanged. |
| 2026-11-15 | minor | D0522: WMF META_INTERSECTCLIPRECT is parsed but not applied, matching PowerPoint measured on real decks. EMF clipping is unchanged. Scores unchanged. |
| 2026-11-15 | trivial | D0519: a light rig's `a:rot rev` (60000ths of a degree) revolves its lights about the view axis, clockwise like `dir`; the camera's `a:rot` is not read for it, `lat`/`lon` are not modelled. Absent or zero `rev` renders as before. Scores unchanged. |
| 2026-11-15 | minor | D0518: under the `legacyFlat3` rig the front face of a legacy 3-D shape is lit too, at 0.75 × its fill colour per channel with no highlight (FFFFFF draws C1C1C1), as measured on PowerPoint's PDF export; the one light of the rig is refitted so the oblique sides keep 0.58 × (top) and 0.87 × (right). Other rigs, bevelled faces, outlines and text unchanged. Tests `crates/render/src/tests_legacy_oblique_face.rs`. Scores unchanged. |
| 2026-11-15 | minor | D0517: legacy oblique 3-D sides (`legacyOblique…` cameras) of an unfilled shape take its solid line colour, and an unfilled shape without a solid line draws no sides; under the `legacyFlat3` rig the sides are lit by one light from the right, 45° towards the viewer, with no constant lift, fitted to PowerPoint's PDF export (TopRight: top side 0.58 ×, right side 0.87 × the side colour). Front faces, other rigs and perspective / turned 3-D unchanged. Tests `crates/render/src/tests_legacy_oblique_sides.rs`. Scores unchanged. |
| 2026-11-15 | minor | D0514: perspective 3-D vertical value axes choose automatic units from the projected axis length with 1.6 label-size spacing; right-angle axes, horizontal bars and explicit bounds and units retain their behavior. Scores unchanged. |
| 2026-11-15 | minor | D0513: 3-D charts preserve hidden series-axis labels through PPTX saves and omit their text and reserved width when rendering. Axis lines and ticks stay unchanged. Scores unchanged. |
| 2026-11-15 | minor | D0511: SmartArt laid out from the outline with a stored 3-D quick style draws its nodes from the style label: theme fill, line and effect styles in the node colour, the label's bevel and scene, and the effect style's shadow. Scores unchanged. |
| 2026-11-15 | minor | D0509: missing Palatino Linotype, Palatino and Book Antiqua prefer installed Domitian for their design; measured advances and fallback substitutes stay unchanged. Scores unchanged. Tests `crates/fonts/tests/palatino_look_alike.rs`; text formatting remains P. |
| 2026-11-15 | minor | D0508: `.ppt` picture fill size type 8 preserves aspect ratio while covering the shape, placed by inherited fill origins; other size types retain stretch. Scores unchanged. |
| 2026-11-15 | minor | D0507: `.ppt` non-placeholder text boxes with a line but no own or master `lineColor` outline in black instead of the drawing defaults' colour; line visibility and other properties still inherit. Scores unchanged. |
| 2026-11-15 | minor | D0504: missing Monotype Corsiva draws italic in every style, preferring EB Garamond when installed; measured widths and other families are unchanged. Scores unchanged. |
| 2026-11-14 | minor | D0496: Organization Chart boxes include half the 2 pt outline on each side of the measured fill; gaps preserve centre pitches and connectors end at shape edges. Scores unchanged. |
| 2026-11-14 | minor | D0495: Batang uses PowerPoint-measured advance widths for regular and bold text and a closest-width serif stand-in when missing. Unmeasured characters retain ratio fallback; scores unchanged. |
| 2026-11-14 | minor | D0494: 3-D column charts put axis labels at PowerPoint's measured distances (value labels 0.22 em further left, category labels 0.3 em lower, depth labels 0.17 em further right); a right legend on a chart with a depth axis ends at the 2-D margin and is centred without the last row's spacing. Scores unchanged. |
| 2026-11-14 | minor | D0493: `.ppt` one-UID PICT blips (`0x542`) draw an opaque white box with a black hairline; two-UID blips (`0x543`) retain their contents. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0492: `.ppt` mirrored gradients use smoothstep in gamma-2.2 light when fillShadeType has sigma and bit 3 set, or is absent; explicit sigma without bit 3 retains sRGB blending. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0491: `.ppt` PICT QuickTime JPEGs too draw an opaque white box with a black hairline, like PowerPoint. Legacy import scores unchanged. |
| 2026-11-14 | minor | D0488: `.ppt` slides use their own main or title master’s literal footer and fixed-date text; a title master with only a footer field leaves the FooterAtom text, empty when absent. Scores unchanged. |
| 2026-11-14 | minor | D0484: a `.ppt` saved by PowerPoint 2007 or later takes its master text kerning from the `RoundTripOArtTextStyles12Atom` text styles, so title and body levels without `kern` draw unkerned as in PowerPoint; decks without the record keep the 12 pt default. Tests `crates/ppt/src/tests_kerning_roundtrip12.rs`. Scores unchanged. |
| 2026-11-14 | minor | D0482: `.ppt` text boxes use 0.1 in horizontal and 0.05 in vertical inset defaults when neither the shape nor its master stores a value; rectangles retain drawing defaults. Top/bottom follow the same rule for consistency and remain unverified against renders. Scores unchanged. |
| 2026-11-14 | minor | D0481: `.ppt` placeholders skip the automatic bullet hang and keep resolved margins and indents; plain text boxes retain their automatic hang. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0480: missing Calisto MT, Bell MT, Perpetua and Lucida Bright use Merriweather or Liberation Serif; no measured widths added. Scores unchanged. |
| 2026-11-14 | minor | D0479: SmartArt node text insets follow each side of the file’s layout constraints; older organization charts without margin constraints retain body defaults. Scores unchanged. |
| 2026-11-14 | minor | D0471: `.ppt` left/right/up/down arrow callouts keep their legacy box, shaft and head sizes; the four presets pin their adjustments as ECMA-376 does. Scores unchanged. |
| 2026-11-14 | minor | D0460: kerned Tahoma, Verdana, Century Gothic and Trebuchet MS runs use measured PowerPoint PDF pair adjustments, including Trebuchet MS bold; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-14 | minor | D0457: kerned Garamond regular and bold runs use measured PowerPoint PDF pair adjustments; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-15 | trivial | v0.19.0 version preparation; Diagram and Decorative Text naming (#1981) scoped to DeckCraft's own labels — the PowerPoint-matching empty-placeholder prompt still reads "Click icon to add SmartArt graphic" and saved control-channel identifiers keep their keys; wasm32 fix (#1954); control-protocol reference fix (#2132); parity scores unchanged |
| 2026-11-14 | trivial | Progress log: a slide the show advances to again plays its animations again (#2090); parity scores unchanged |
| 2026-11-11 | minor | Progress log: empty notes slides preserved on PPTX/native save (#2025); parity scores unchanged |
| 2026-11-11 | trivial | Opus and container code moved to craft-libs crates; parity scores unchanged |
| 2026-11-08 | minor | D0196: legacy `.ppt` motion-path animations retain their path text and timing, including after saving to `.pptx`. Scores unchanged. |
| 2026-11-07 | trivial | Progress log: text in scaled groups is placed for export where it is drawn; parity scores unchanged |
| 2026-11-06 | minor | D0152: an Office 2016 chart's title with no weight of its own is regular, as PowerPoint draws it, unless the style part sets `b`. Scores unchanged. |
| 2026-11-06 | minor | D0140: Save/Save As keep .pptm/.potm/.ppsm macro-enabled, with their VBA project. Save As file-type list remains pending; scores unchanged. |
| 2026-11-06 | minor | D0154: charts with a date axis (`c:dateAx`) and date-serial categories place points by date on a time scale (day, month or year slots) with labels every automatic or file-given major unit; scores unchanged. |
| 2026-11-06 | minor | D0144: consecutive lumMod/lumOff steps retain unrounded HSL; 21 lighter-theme tint samples match within one RGB level. Scores unchanged. |
| 2026-11-05 | minor | D0139: PPTX library retains opaque VBA projects and exports .pptm/.ppsm/.potm with macro-enabled content types; plain formats omit VBA. Engine/UI macro saves remain pending; scores unchanged. |
| 2026-11-05 | trivial | D0138: substituted Webdings filled circles in metafile previews draw one em across, centred in their advance cell and 0.30 em above the baseline. Scores unchanged. |
| 2026-11-04 | trivial | D0121: chilly translucentPowder and dkEdge front-face lighting fitted to measured export colours; three-point matte and freezing unchanged. Scores unchanged |
| 2026-11-04 | trivial | D0122: Carlito uses Calibri's measured PowerPoint underline (236/2048 em below baseline, 128/2048 em thick) in every style; other fonts keep their metrics. Scores unchanged |
| 2026-11-04 | trivial | D0127: gradient, pattern and explicit no-fill underline fills (`a:uFill`) survive saving; picture ones are not kept. Scores unchanged |
| 2026-11-04 | minor | D0123: authored field IDs and relationship-free field-local paragraph properties survive native and PPTX saves; missing or invalid IDs use deterministic fallback. XML tests only; rendering and scores unchanged |
| 2026-11-04 | trivial | D0118: Wingdings 0xA8 bullets map to U+25FB hollow squares. Scores unchanged |
| 2026-11-04 | minor | D0119: box and whisker charts below zero use automatic bounds at whole major units (-78..128 gives -100..150 by 50); file-given bounds and positive-data axes are preserved. Scores unchanged |
| 2026-11-03 | minor | D0102: shape effect DAGs, including empty graphs, retain ordered containers, references, attributes and colour transforms through PPTX saves and native JSON; effect edits supersede the source. Rendering and scores unchanged |
| 2026-11-03 | minor | D0095: line series honour no-line formatting; marker fills, outlines and per-point overrides read, render and round-trip, including marker-only legend keys. Scores unchanged |
| 2026-11-02 | minor | D0076: separate Symbol and Wingdings bullet mappings; scores unchanged |
| 2026-11-02 | minor | D0073: series and per-point pie explosion read, drawn and saved; offsets bounded to 0–400%. Scores unchanged |
| 2026-11-02 | trivial | D0077: line-series legend keys centre the series marker on the line, capped at size 7 with the plot outline; layout and plot unchanged. Scores unchanged |
| 2026-11-02 | trivial | D0075: line-series legend keys use 23/18 of the text size and the plot stroke colour and width; square keys unchanged. Scores unchanged |
| 2026-11-02 | minor | D0074: chart marker symbols and automatic per-series markers drawn at their point size; marker size retained on PPTX save. Scores unchanged |
| 2026-11-02 | minor | D0070: 100% stacked line and area charts normalize per category, use percentage axes and retain percentStacked grouping on PPTX save; aggregate scores unchanged |
| 2026-11-04 | trivial | Ogg Opus recovery duration includes its recovered tail; parity scores unchanged |
| 2026-11-02 | trivial | Progress log: run alternate-language metadata round-trips through native and PPTX formats; product parity scores unchanged |
| 2026-11-03 | trivial | Reuse Slides brings referenced custom table styles along; scores unchanged |
| 2026-11-03 | trivial | Progress log: web `?host=parent` bridge to a framing page; scores unchanged |
| 2026-11-02 | trivial | File › About replaces Account; product links, credits and appearance retained |
| 2026-11-02 | trivial | Progress log: tiled picture fills keep their size in scaled groups. Scores and milestone names unchanged |
| 2026-11-01 | trivial | Workflow-breaking regression fixed: the desktop build uses the system clipboard again (eframe `clipboard` feature) |
| 2026-10-31 | trivial | No Fill hit-testing follows resolved fill instead of the presence of a style (#1621); scores unchanged |
| 2026-11-02 | minor | D0060: alternate language (`altLang`) and optional height normalization (`normalizeH`) survive PPTX saves on runs, paragraph defaults and paragraph ends, including false and absence. Rendering, proofing and scores unchanged |
| 2026-11-02 | trivial | D0061: table cell horizontal overflow and centered-anchor attributes survive PPTX and native saves, including absent values and explicit false. Layout and scores unchanged |
| 2026-11-02 | trivial | D0062: photo album preservation progress entry; scores unchanged |
| 2026-11-02 | trivial | D0063: slide master placeholder animation switch (`p:sld/@showMasterPhAnim`) survives PPTX and native saves, preserving explicit false, true and absence. Playback and scores unchanged |
| 2026-11-02 | minor | D0064: custom geometry formulas, adjustment handles and arcs retained until geometry edits; resize/rotation retain them. Scores unchanged |
| 2026-11-01 | minor | D0049: layout/master animations kept on PPTX save; timelines with missing shape targets are dropped. Playback and scores unchanged |
| 2026-11-01 | minor | Explicit text effect lists replace inherited effects, including empty lists, and survive PPTX saves; scores unchanged |
| 2026-11-01 | minor | Text, bullet and theme fonts retain classification and charset hints in PPTX; changing a face clears its old hints. Scores unchanged |
| 2026-11-01 | minor | Shape lock flags survive PPTX and native saves; Size and Position remembers each shape’s aspect setting (D0036). Scores unchanged |
| 2026-11-01 | minor | Theme system colour names and RGB fallbacks survive PPTX save; editing a slot drops only its system name (D0037). Scores unchanged |
| 2026-11-01 | minor | D0040: text iteration (`p:iterate`) preserves word/letter units, delay and direction, including paragraph builds; playback unchanged. Scores unchanged |
| 2026-11-01 | minor | Picture imgLayer effects and opaque HD Photo originals retained on PPTX save; rendering scores unchanged |
| 2026-11-01 | minor | Copied text keeps its picture bullets when pasted into another presentation (D0028). Scores unchanged |
| 2026-11-01 | minor | Undo right after an AutoCorrect or AutoFormat change takes back only that change and puts the typed text back; the typing before it stays its own step (D0029). Scores unchanged |
| 2026-11-01 | minor | Copied table cells retain formatting and paste as a new table or into selected cells without resizing the target grid (D0026). Scores unchanged |
| 2026-11-01 | minor | Title and body-class placeholders stop at master text styles instead of inheriting presentation default italics; other-style and table behavior unchanged. Scores unchanged |
| 2026-11-01 | minor | Scatter charts draw connecting lines with series colour, width and smoothing; marker-only defaults, explicit no-fill lines and hidden markers survive chart rebuilds (D0020). |
| 2026-11-01 | trivial | Progress log: implicit chart line and text defaults for imported charts; parity scores unchanged |
| 2026-10-31 | trivial | Progress log: load-tolerant control-server refusal timing test; parity scores unchanged |
| 2026-10-31 | minor | Missing-image pictures keep their kind and formatting, render a black device hairline and save as `p:pic` with an empty `p:blipFill` and no image relationship. Scores unchanged |
| 2026-10-31 | minor | chart theme override colours drive scheme fills and the default palette; original theme override bytes, relationships and content types survive save, including chart data edits. Scores unchanged |
| 2026-10-31 | minor | preserve layout/master transitions; slides inherit layout then master, with explicit none taking precedence. Scores unchanged |
| 2026-10-28 | minor | Interface languages from craft-i18n with German (#15): Localization ~8% → ~15%, German row partial |
| 2026-10-30 | trivial | Progress log: read-only slide action inspection; parity scores unchanged |
| 2026-10-29 | trivial | Progress log: going back in the slide show reverses the left slide's transition (#1531). Scores and milestone names unchanged |
| 2026-10-29 | trivial | Progress log: the Picture Styles row leaves room for Crop and Size (#1232). Scores and milestone names unchanged |
| 2026-10-25 | trivial | Progress log: a picture in a picture placeholder takes the layout's shape. Scores and milestone names unchanged |
| 2026-10-28 | trivial | Progress log: CLI command-file input (#1098). Scores and milestone scope unchanged. |
| 2026-10-28 | trivial | Progress log: MCP accepts multiple automation read and write roots (#1154). Scores and milestone names unchanged |
| 2026-10-26 | trivial | Progress log: dragging several selected slides moves them all. Scores and milestone names unchanged |
| 2026-10-29 | trivial | Review: accessibility contrast checks all runs, paragraphs and nested group descendants; checklist score and headline figures unchanged |
| 2026-10-25 | trivial | Progress log: Windows shortcut icon survives updates (#1114). Scores and milestone names unchanged |
| 2026-10-29 | trivial | Progress log: the Picture Styles row leaves room for Crop and Size (#1232). Scores and milestone names unchanged |
| 2026-10-24 | trivial | Progress log: selecting a range of table cells by dragging. Scores and milestone names unchanged |
| 2026-10-24 | trivial | Progress log: measurement units in centimetres (#1326). Scores unchanged |
| 2026-10-22 | trivial | Progress log: Animation Pane ▸ Play From. Scores unchanged |
| 2026-10-24 | trivial | Progress log: Ctrl+wheel zoom during the slide show (#1286). Scores and milestone names unchanged |
| 2026-10-23 | trivial | Progress log: scroll bars on the zoomed slide pane (#1157). Scores and milestone names unchanged |
| 2026-10-24 | trivial | Progress log: the Columns dialog. Scores and milestone names unchanged |
| 2026-10-24 | trivial | Progress log: Edit Points handle drags with Shift, Ctrl/Cmd or Alt/Option. Scores and milestone names unchanged |
| 2026-10-20 | trivial | Explicit empty chart number-format sections hide their values; blank whole-code General fallback is retained. Synthetic formatter regressions; chart-element scores and readiness estimates unchanged |
| 2026-10-21 | trivial | Progress log: Reuse Slides picker (#1103). Scores and milestone names unchanged |
| 2026-10-21 | trivial | Progress log: slide range selection (#1105). Scores and milestone names unchanged |
| 2026-10-23 | trivial | Progress log: Save as Picture… on a shape's right-click menu (#1073) |
| 2026-10-18 | minor | Native chart payloads use referenced ZIP members and share media byte/item limits; old inline sidecars remain readable. Synthetic tests cover multi-megabyte layout, all shape owners, shared budgets, missing/corrupt members and invalid references. Scores and milestone scope unchanged |
| 2026-10-16 | minor | Symbol-font U+F0xx codes remap to the installed Symbol face's real Unicode (Apple Symbol on macOS) |
| 2026-10-15 | trivial | Progress log: chart package parts survive a native save. Scores and milestone names unchanged |
| 2026-10-18 | trivial | Progress log: thumbnails of huge decks render only the slides in view (#969) |
| 2026-10-15 | trivial | Progress log: PPTX trigger click-step round trip. Feature scores and milestone names unchanged |
| 2026-10-16 | trivial | Progress log: PNG export with a transparent background (#784) |
| 2026-10-16 | trivial | Progress log: a `.ppsx` from the system starts the slide show (#862) |
| 2026-10-26 | trivial | Progress log: spaces after symbol-font characters |
| 2026-10-24 | trivial | Progress log: picture and embedded object fills |
| 2026-10-22 | trivial | Progress log: table text takes the master's other-text style |
| 2026-10-16 | trivial | Progress log: responsive mouse-wheel navigation on the fitted canvas |
| 2026-10-21 | trivial | Progress log: theme `spDef` anchor no longer applied to a file's own shapes |
| 2026-10-21 | trivial | Progress log: 3-D sizes in scaled groups stay in points |
| 2026-10-22 | trivial | Progress log: chart series pattern and no fills |
| 2026-10-15 | trivial | Progress log: Browse for Themes applies a template's master and layouts (#807) |
| 2026-10-15 | trivial | Progress log: Compare Reject and Reject All |
| 2026-10-16 | trivial | Progress log: PPTX paragraph builds edited in PowerPoint keep their clicks (#844) |
| 2026-10-14 | trivial | remote MCP checks reply IDs, envelopes and bounded newline framing (#718) |
| 2026-10-14 | minor | Gray list markers on empty paragraphs while editing; caret keeps the list indent before typing |
| 2026-10-14 | minor | Community PR wave folded: headline breadth 84% over 191 features (P0 92%, P1 82%, P2 55%) and the feature-area breadths from `cargo xtask parity`; one row per area; Upcoming item 2 merged; per-PR count notes dropped from the progress log. Ready stays ~55%, stage alpha |
| 2026-10-13 | trivial | Progress log: Eyedropper in the colour menus, slide.colorAt (#367) |
| 2026-10-13 | trivial | Progress log: video seek frame-loss race and regression coverage |
| 2026-10-14 | minor | Presenter keyboard navigation and end-screen controls |
| 2026-10-13 | trivial | Progress log: EMF/WMF rectangle clip regions |
| 2026-10-13 | trivial | Progress log: embedded fonts |
| 2026-10-13 | trivial | Progress log: codec parsers reject overflowing numeric fields (#426) |
| 2026-10-13 | trivial | Progress log: owned PPTX corpus round-trip; notes-master header and footer |
| 2026-10-13 | trivial | Progress log: PPTX corpus for comments, links, custom shows, groups and inherited placeholders |
| 2026-10-13 | trivial | Progress log: PPTX corpus for text effects, body layout, theme effects, fills, bevels and connectors |
| 2026-10-14 | trivial | Progress log: PPTX corpus for 3-D models, media bookmarks and animation bounce end |
| 2026-10-14 | trivial | Progress log: chart trendlines are drawn |
| 2026-10-14 | trivial | Progress log: chart trendlines |
| 2026-10-14 | trivial | Progress log: Lucide icon gallery |
| 2026-10-14 | trivial | Progress log: Size and Position dialog. Breadth stays 79%, ready stays ~55% |
| 2026-10-14 | trivial | Progress log: previous and next comment |
| 2026-10-13 | trivial | Progress log: View › New Window |
| 2026-10-14 | trivial | Progress log: six original starter decks |
| 2026-10-14 | trivial | Progress log: Slide Sorter sections |
| 2026-10-14 | trivial | Progress log: IME underlines in table cells |
| 2026-10-14 | trivial | Progress log: Photo Album dialog. Breadth stays 79%, ready ~55% |
| 2026-10-14 | trivial | Progress log: Edit Photo Album. Breadth stays 79%, ready ~55% |
| 2026-10-14 | trivial | Progress log: Create New Theme Colors |
| 2026-10-14 | trivial | Progress log: Create New Theme Fonts |
| 2026-10-14 | trivial | Progress log: Alt Text decorative checkbox |
| 2026-10-14 | trivial | Progress log: Hyperlink dialog follows the selection |
| 2026-10-14 | trivial | Progress log: Insert › Date and Time dialog (28 dialogs, 226 commands; breadth and readiness unchanged) |
| 2026-10-14 | trivial | Progress log: Zoom dialog |
| 2026-10-13 | trivial | Progress log: owned PPTX corpus for more deck kinds; handout-master text |
| 2026-10-13 | trivial | Progress log: media playback follows the open document and clip (#415) |
| 2026-10-13 | trivial | Progress log: laser pointer. Headline P2 36% → 39% to match the checklist (the row moves P2 unweighted 38% → 39%; breadth stays 79%) |
| 2026-10-14 | trivial | Progress log: Show Media Controls |
| 2026-10-14 | trivial | Progress log: go to slide shows the typed number. Breadth stays 79% |
| 2026-10-14 | trivial | Progress log: custom show playback. Breadth stays 79% |
| 2026-10-14 | trivial | Progress log: presenter timer pause/reset, clock and notes size. Breadth stays 79% |
| 2026-10-14 | trivial | Progress log: See All Slides and zoom during a show. Breadth stays 79% |
| 2026-10-13 | trivial | Progress log: command palette Export (#79) |
| 2026-10-14 | trivial | Progress log: Design ▸ Effects |
| 2026-10-14 | trivial | Progress log: Slide Master Preserve and Title/Footers placeholders. Percentages unchanged |
| 2026-10-14 | trivial | Progress log: Trim Media dialog follows the selection |
| 2026-10-14 | trivial | Progress log: Format Background picture and solid options |
| 2026-10-13 | trivial | Progress log: editor rasters on the Retina pixel grid (#184) |
| 2026-10-14 | trivial | Progress log: copy and paste rich text and pictures with other apps |
| 2026-10-13 | trivial | Progress log: animation preview on the editor canvas; breadth 80%, Animations 85% |
| 2026-10-14 | trivial | Progress log: Format Shape fill transparency follows the selection |
| 2026-10-13 | trivial | Progress log: web file picker keeps its document and slide (#414) |
| 2026-10-14 | trivial | Progress log: Paragraph dialog |
| 2026-10-14 | trivial | Progress log: Font dialog |
| 2026-10-13 | trivial | Progress log: Grid Options dialog |
| 2026-10-14 | trivial | Progress log: pen pressure scales ink width |
| 2026-10-13 | trivial | Progress log: chart workbook round-trip (#335) |
| 2026-10-13 | trivial | Progress log: Finder opens presentations on macOS (#138) |
| 2026-10-13 | trivial | Progress log: wild text cases |
| 2026-10-13 | trivial | Progress log: slide show for interactive decks |
| 2026-10-12 | minor | Progress log: table cell editing and border resizing |
| 2026-10-12 | trivial | Progress log: File tab (Backstage, #76) |
| 2026-10-12 | trivial | Progress log: lines in scaled groups (#233) |
| 2026-10-11 | minor | Progress log: animated GIF export (#171); P2 breadth 36% → 37%, overall breadth stays 79% |
| 2026-10-10 | minor | Readiness-by-audience table with hours to ~95% for full, mainstream and essentials |
| 2026-10-10 | minor | Added mainstream practitioner (~53%) and essentials user (~62%); features recomputed from written area weights, ready ~56% → ~55% |
| 2026-10-10 | minor | Stage checked against the new core-workflow gate: passes, stays alpha |
| 2026-10-10 | major | Restructured: stage, two numbers, dimensions, features, languages; parity estimate moved to docs/target-app-parity.md, "Working today" to its evidence section, the alpha checklist to docs/roadmap.md |
| 2026-10-07 | major | Alpha checklist (~80% to a self-defined alpha), breadth ~80%, overall ~62%, ~190 h to full parity |
| 2026-11-14 | minor | D0483: missing Tahoma draws as DejaVu Sans condensed to Tahoma's widths (0.88 regular, 0.89 bold), the narrow sibling of its Verdana stand-in; Liberation Sans remains the stand-in without DejaVu Sans. Scores unchanged. |
| 2026-11-14 | minor | D0478: legacy .ppt mid-tone text casts a soft shadow on solid white sheet backgrounds; other backgrounds and shadow geometry stay unchanged. Scores unchanged. |
