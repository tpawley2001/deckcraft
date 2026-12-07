# Where DeckCraft falls short of PowerPoint

> **Last updated:** 2026-12-06 · **Change:** minor (D0803: percentage space before/after is measured from the largest text on the line. Earlier: D0799: text with a picture or texture fill (Text Fill › Picture, `.ppt` textured WordArt) draws the picture inside the letters. Earlier: D0796: `.odp` chart colours, value-axis scale, bar gap/overlap and data labels open and save. Earlier: D0794: Save As `.odp` keeps dotted and textured patterns as a tiled two-colour bitmap instead of one blended colour. Earlier: D0766 (from storytold/deckcraft#435): password-protected `.pptx` and `.ppt` open through a Password dialog; encrypting on save is still missing. Earlier: D0772: `.odp` save writes layouts as real master pages. Earlier: D0771: `.odp` freeform custom shapes open with their `draw:enhanced-path` outline instead of as rectangles. Earlier: D0765: OpenDocument `.odp` entrance, exit and motion-path animations open. Earlier: D0769: OpenDocument `.odp` charts open as editable charts. Earlier: D0768: legacy `.ppt` colour emphasis effects keep their to-colour. Earlier: D0729: Interactive decks: media-bookmark triggers are read, saved and played in the show. Earlier: D0764: `.odp` hatch fills open as pattern fills. Scores unchanged) Earlier: D0795: `.odp` keeps effects started by clicking a shape (interactive sequences) on save and open. Earlier: D0793: `.odp` save keeps mirrored (axial) gradients and solid gradient borders. Earlier: D0791: `.odp` master title/body text styles open and save as presentation styles. Earlier: D0790: `.odp` list headers and `none` list levels open without a bullet; item start values restart numbering. Earlier: D0789: `.odp` custom shapes with equations, modifiers and arcs keep their outline. Earlier: D0787: `.odp` pictures keep crop, flips, transparency, greyscale/washout and brightness/contrast on open and save. Earlier: D0786: `.odp` fill and line transparency, line caps and joins open; caps and joins also save. Earlier: D0785: `.odp` table cell borders and padding open from `.odp`. Earlier: D0781: `.odp` save writes charts as native ODF chart objects. Earlier: D0780: `.odp` footer, date and slide-number placeholders open and survive Save As `.odp`. Earlier: D0779: `.odp` slide comments open and save. Earlier: D0778: `.odp` hyperlinks and slide-number/date fields survive open and save. Earlier: D0766 (from storytold/deckcraft#435): password-protected `.pptx` and `.ppt` open through a Password dialog; encrypting on save is still missing. Earlier: D0772: `.odp` save writes layouts as real master pages. Earlier: D0771: `.odp` freeform custom shapes open with their `draw:enhanced-path` outline instead of as rectangles. Earlier: D0765: OpenDocument `.odp` entrance, exit and motion-path animations open. Earlier: D0769: OpenDocument `.odp` charts open as editable charts. Earlier: D0768: legacy `.ppt` colour emphasis effects keep their to-colour. Earlier: D0729: Interactive decks: media-bookmark triggers are read, saved and played in the show. Earlier: D0764: `.odp` hatch fills open as pattern fills. Scores unchanged)











> **Last reviewed:** 2026-10-30 · **Last updated:** 2026-11-06 · **Change:** minor (D0146: Wingdings 0x6E bullets draw as PowerPoint-sized filled squares on the baseline. Scores unchanged; earlier: Microsoft 365; earlier: D0150: Wingdings 0x6C bullets draw as PowerPoint-sized discs. Scores unchanged)

Every known shortfall, one entry each, ranked by how much it stops someone who presents with
PowerPoint from switching. This is the work list: pick from the top. Numbers are summarized in
[target-app-parity.md](target-app-parity.md); the feature-by-feature scores are in
[parity-checklist.md](parity-checklist.md). Hours are Opus 5.5 agent wall-clock hours including
tests (calibration in [target-app-parity.md](target-app-parity.md#calibration-how-the-hours-were-derived)).
`B` marks a gap that blocks **beta**. None blocks **alpha**: all six core workflows pass the
[alpha gate](roadmap.md#alpha-gate-powerpoints-core-workflows).

When a gap closes, delete its entry, update the parity doc it points to, and add a line to the
revision history.

## Ranked: the top 13

| # | Gap | Category | Beta | Hours | Doc |
|---|---|---|:-:|---|---|
| 1 | PPTX corpus is only decks we author (no PowerPoint reference renders) | File format | B | 20–35 | [file-format-parity.md](file-format-parity.md) |
| 2 | Startup crashes on some Windows GPUs (#40, #59) | Stability | B | 4–8 | this file |
| 3 | SVG pictures don't render (EMF/WMF do) | File format | B | 4–8 | [file-format-parity.md](file-format-parity.md) |
| 4 | Localization: English and German only | Localization | B (4 more languages) | 45–80 | [localization-parity.md](localization-parity.md) |
| 5 | No printing | Feature | B | 5–8 | [file-format-parity.md](file-format-parity.md) |
| 6 | Fonts: faces beyond Regular/Bold/Italic resolve ("Calibri Light", "Segoe UI Semibold", "Roboto Black": the installed family's nearest weight, CSS rules) and the Font dialog has a Style list; the ribbon font list still shows families only (#69) | Feature | B | 1–2 | [ui-parity.md](ui-parity.md) |
| 7 | Image paste fails on Windows (#1414); Linux not re-checked | Feature | B | 2–4 | [ui-parity.md](ui-parity.md) |
| 8 | Presenter view isn't placed on the second display | Hardware | B | 3–5 | [slideshow-parity.md](slideshow-parity.md) |
| 9 | Animation Pane: 138 of ~190 effects catalogued, 74 with native playback (imported ones without it play from their kept behaviours), effect options (timeline and Play From done) | Feature | B (pane) | 7–13 | [animation-parity.md](animation-parity.md) |
| 10 | Charts: data grid editing, elements, `chartex` types | Feature | B (data, elements) | 12–20 | [parity-checklist.md](parity-checklist.md) |
| 11 | Format Shape pane thinner than PowerPoint's | UI/UX | B | 6–10 | [ui-parity.md](ui-parity.md) |
| 12 | No native macOS menu bar | UI/UX | B | 3–5 | [ui-parity.md](ui-parity.md) |
| 13 | Slides rasterize on the CPU; no performance baseline | Performance / hardware | | 15–30 | [hardware-parity.md](hardware-parity.md) |

## Stability

### Startup crashes on some Windows GPUs (#40, #59)
- **Evidence:** #59 (Intel UHD, access violation in `igvk64.dll` during Vulkan enumeration), #40
  (WordCraft, GridCraft and DeckCraft all fail on one Windows 11 PC). The DX12 default (#16) fixed
  AMD's `atio6axx.dll` crash only.
- **Impact:** the app never opens for those users.
- **Estimate:** 4–8 h (backend probing outside the process or a safe-mode fallback, a software
  renderer path). Needs a tester with the hardware. **Beta blocker.**

### Soak memory budgets run in CI on Linux only
- **Evidence:** `crates/engine/src/soak_tests.rs` runs seeded random command sequences over a
  ~100-slide deck (validity, selection, undo/redo exactness, bounded undo, save/reopen in both
  formats every 100 steps); `DECKCRAFT_SOAK_STEPS` runs it long. It found a chart `clamp` panic
  that blanked whole slides. `crates/ui-egui/src/ui_soak_tests.rs` drives the whole window with
  seeded random clicks, drags, keys (plain, Ctrl, Shift), typing and scrolling over the sample
  deck, checking document validity, bounded undo/journal/thumbnail/texture caches, zero caught
  command and render panics (`Session::panics_caught`, `deckcraft_render::panics_caught`) and a
  mean frame under 250 ms; 4 × 3000-action runs are clean. Both soaks also sample resident memory
  (`memory-stats`: `/proc` on Linux, `GetProcessMemoryInfo` on Windows, Mach task info on macOS)
  after a quarter of the run and fail if it then grows by more than 256 MiB.
- **Impact:** long-session crash rate is sampled in CI; the RSS budget is only exercised on Linux
  (`ci.yml`), and the Windows and macOS code paths have never run in CI. The engine soak has no
  wall-time budget.
- **Estimate:** 1 h (a Windows and macOS test job; a timing budget).

## File formats

DrawingML scRGB and HSL colours retain original integer coordinates, including out-of-gamut scRGB channels, through PPTX and native saves (D0129). Rendering comparison remains unassessed.

Run alternate language and optional height normalization now survive PPTX saves in their original scope (D0060); rendering and proofing support are unchanged.
Slide master placeholder animation switches survive PPTX and native saves (D0063); applying
them during rendering and playback remains pending.

Theme `sysClr` slots retain their system names and RGB fallbacks on save; editing a slot writes RGB for that slot.

Table cell horizontal overflow and centered-anchor settings now survive PPTX and native saves
(D0061); their layout behavior remains unchanged.

Detail in [file-format-parity.md](file-format-parity.md).

Title and body placeholder text no longer inherits presentation default italics; the master
title/body styles now end that inheritance chain. The corpus coverage gap below remains open.

Word/letter text iteration and its delay now survive PPTX saves, including paragraph builds
(D0040), and the slide show and preview play them word by word or letter by letter.

### PPTX corpus is only decks we author
- **Evidence:** every PPTX test (`crates/pptx/tests`) uses decks built in this repo; the
  2026-10-07 alpha checklist already listed this as open, and no reference renders from PowerPoint
  exist to compare against. The owned corpus checks open → save → reopen (package parts and text):
  `corpus.rs` (a talk with a table, chart, picture, link and comment; a notes master's header and
  footer), `corpus_kinds.rs` (tables, charts, animations, media, sections, several masters and
  layouts; a handout master's header, footer, date and slide number), `corpus_elements.rs`
  (comments, hyperlinks and actions, custom shows, grouped rotated objects, placeholders that
  inherit from the layout), `corpus_style.rs` (text effects, autofit, columns, vertical and RTL
  text, tab stops, line spacing, theme effects, gradient and pattern fills, 3-D bevels,
  connectors), `corpus_themes.rs` (PowerPoint-shaped themes and two masters with their layouts,
  effects, text and shape hyperlinks and actions), `corpus_charts.rs` (a combo chart with data
  labels and trendlines, a merged table with diagonal borders, text columns, autofit, vertical
  text, a WordArt warp) and `corpus_media.rs` (SmartArt and OLE kept as XML, with no diagram or
  embedding parts, which stay with #203; audio and video bookmarks and trims; a section holding a
  hidden slide; slide-number and date fields; ink as freeform lines; `.glb` 3-D models, in the content-part and graphic-frame (`am3d:model3d`, camera, rotation and lights kept) forms; animation
  repeat, bounce end and triggers). Losses these checks found are fixed: notes- and handout-master
  text, authored field IDs and relationship-free field-local paragraph properties (D0123), paragraph default run properties (`defRPr`, including a link), action sounds, a run's
  inner shadow, reflection and soft edge, a bevel preset with no kept `sp3d`, and text Mouse Over
  actions. Explicit text effect lists, including empty lists, replace inherited effects and survive saving. Media playback options are kept (a `p14:trim` with a fractional millisecond is rounded to whole ms). Still open: a corpus of decks from
  outside this repo. Missing-image pictures now retain their kind and formatting, draw a black
  device hairline and save without a fabricated image relationship. Shape lock flags now survive saving
  and the editor enforces each one (noMove, noResize, noRot, noSelect, noTextEdit, ...).
  Custom geometry now retains guide formulas, XY/polar handles and arcs until geometry edits;
  resizing and rotation keep them. Adjustment-handle editing remains unimplemented (D0064).
  inner shadow, reflection and soft edge, a bevel preset with no kept `sp3d`, text Mouse Over
  actions, and the Run macro, Other presentation, OLE verb and No action settings (kept, never
  run). Still open: a corpus of decks from
  outside this repo.
- **Impact:** the main reason to switch is "open my PowerPoint decks". Fidelity on real decks
  (corporate templates, SmartArt, `chartex` charts, embedded fonts, EMF) is still mostly unknown.
- **Estimate:** 20–35 h: grow the owned corpus in `storytold/photocraft-corpus` style, add render checks, have the owner open outputs in PowerPoint, fix
  what breaks. **Beta blocker.**

### SVG pictures don't render
- **Evidence:** `crates/render/src/images.rs` decodes through `image` 0.25 (PNG, JPEG, WebP, GIF,
  TIFF, BMP), and EMF/WMF through `deckcraft-metafile` (ported from WordCraft: paths, fills, pens,
  pattern and hatch brushes, bitmaps and text; rectangle clip regions are applied except WMF META_INTERSECTCLIPRECT;
  shapes drawn with the XOR / black mask / XOR mix-mode idiom are clipped to the mask; EMF+ only
  pictures play their EMF+ records; substituted Webdings filled-circle markers use one-em discs).
  Nothing reads SVG; PowerPoint's Insert Icons stores SVG with a PNG fallback. The SVG part and its
  `asvg:svgBlip` extension are kept through open + save (from storytold/deckcraft#1195).
- **Impact:** SVG icons show only their raster fallback, and SVG files can't be inserted.
- **Estimate:** 4–8 h (an SVG renderer through `resvg`-style crates).

### Legacy `.ppt` import is partial
One-UID PICT blips (`0x542`) show a white box with a black hairline; only two-UID blips (`0x543`) draw their contents (D0493).
Mirrored sigma gradients blend in gamma-2.2 light by default; explicit sigma without bit 3 retains sRGB blending (D0492).
Masters with round-trip DrawingML text styles take their kerning from them (D0484).
- Text boxes without own or master insets now use the property defaults; other autoshapes retain drawing defaults.
Bulleted placeholders retain their resolved margins and indents without a synthetic hang (D0481).
- **Evidence:** `crates/ppt` opens PowerPoint 97–2003 files (slides, masters, text and styles, shapes,
  pictures, notes, slide transitions with their speed and advance timing, shape and text click/hover actions with their sounds, transition sounds, custom shows and Set Up Slide Show options, tables,
  build animations from each shape's `AnimationInfoAtom`, including dim after the build and by-word /
  by-letter text, slide comments, WordArt text with its font and preset warp, and PowerPoint 2002+ entrance, emphasis, exit and motion-path animations and media commands (Play, Pause, Stop), with spin degrees, grow/shrink scale, the colour of colour emphasis effects (an RGB or scheme-index to-colour or, without one, a scheme-index `colorBy`)
  and the dim-after colour (RGB or scheme index)) but leaves out from colours and RGB/HSL `colorBy` offsets of emphasis colours,
  chart element builds (they play as one object) and video; OLE objects and charts arrive as their preview pictures, WordArt warps lose their adjust values; PICT
  pictures show their bitmaps and QuickDraw vector drawing (as EMF); all QuickTime images, including JPEGs, show a white outlined box. The document's header and footer settings are read, but the automatic date
  pictures, notes, slide transitions with their speed and advance timing, shape click/hover actions, tables,
  build animations from each shape's `AnimationInfoAtom`, slide comments, and PowerPoint 2002+ entrance, emphasis, exit and motion-path animations and media commands) but leaves out
  emphasis amounts, dim
  colours, chart element builds (they play as one object), text hyperlinks, sounds (including transition
  sounds) and video; OLE objects and charts arrive as their preview pictures, WordArt as plain text; PICT
  pictures show their bitmaps, all QuickTime images (including JPEGs) as white outlined boxes, and their QuickDraw vector drawing as EMF (invert drawing, regions and fill patterns are approximated or left out). The document's header and footer settings are read, but the automatic date
  format (`formatId`) is not mapped to `datetimeN`, and a per-slide `PerSlideHeadersFootersContainer`
  override is ignored. Only checked against decks built in tests and one outside lecture deck.
- **Impact:** old decks open and read correctly but lose some motion.
- **Estimate:** 6–12 h (extended timing, a corpus).

### OpenDocument `.odp` opens and saves a subset
- **Evidence:** PowerPoint opens and saves `.odp`. `crates/pptx/src/odp.rs` imports pages, text
  frames (fonts, bold/italic/underline, colour, lists incl. headers, `none` levels and item restarts, paragraph spacing, line spacing and indents, no-wrap), rectangles, ellipses, preset custom shapes,
  freeform custom-shape outlines (`draw:enhanced-path` with equations, modifiers, arcs and quadrants),
  lines, pictures, tables (widths, fills, merges), groups, rotation and notes; master
  pages become layouts with their background and decorative shapes, and the first master page's
  title and outline presentation styles become the master's title and body text styles. Solid, gradient, picture
  and hatch (as line patterns) fills and backgrounds, slide transitions and outer shadows
  (`draw:shadow*`), web and slide hyperlinks and slide-number/date/time fields are read (links and fields also save), as are slide comments (`office:annotation`; also saved); pictures keep crop, flips, transparency, greyscale/washout and brightness/contrast (also saved); footer, date and page-number declarations open as Footer / Date / Slide Number placeholders (saved back as classed frames). Embedded charts (bar, column, line, area,
  pie, doughnut, scatter, radar) open as editable charts from the object's local data table, with
  title and legend position but default styling; other chart classes and charts without a local
  table open as their replacement picture. The main sequence's entrance, exit and motion-path
  effects (order, start, delay, duration, target, wipe direction) are read, and click-triggered
  effects from interactive sequences (`smil:begin="<id>.click"`); other emphasis effects and
  trigger events are dropped on open. Arrowheads (`draw:marker-start`/`-end`) and dashed
  lines open and save. `crates/pptx/src/odp_write.rs` saves (`file.saveAs`, `convert`, Save As):
  slides, text, shapes, connectors, groups, pictures with crops, flips, transparency, greyscale and brightness/contrast, tables, gradients (two-colour linear, mirrored axial
  and radial, with a solid border band; other multi-stop gradients keep their first and last colour), dashes, hatches, dotted and textured patterns (a tiled 8×8 two-colour bitmap; they
  reopen as tiled picture fills), picture fills, transitions, notes, media, ink, outer shadows
  (offset, colour, opacity; no blur), entrance, exit and motion-path animations, and each layout
  in use as a master page (background and graphics written once; slides point at it) with the
  master's title and body text styles as presentation styles, and bar, line, area, pie, doughnut,
  scatter, bubble and radar charts as editable ODF chart objects. Lost on save: other chart kinds
  become pictures, other effects (inner shadows, glow, soft edges, reflection), emphasis other than Spin, Grow/Shrink, Transparency and Fill Color,
  triggers other than a shape click, gradient middle stops, master list
  styles (bullets).
- **Impact:** LibreOffice users and public-sector exchange.
- **Estimate:** 5–9 h (charts as ODF charts, effects, emphasis animations (read and write), master list styles).

### No printing
- **Evidence:** checklist row "Print" is missing; PR #66 (browser print) is open.
- **Impact:** handouts and speaker notes are printed in many workplaces.
- **Printer choice:** on Linux and macOS File › Print lists the CUPS printers (`lpstat`), preselects
  the default and sends the PDF with the chosen number of copies (`lp`); Windows and the web still
  print through the PDF viewer or a download.
- **Estimate:** 5–8 h (print through the PDF path and each OS's print dialog). **Beta blocker.**

### No video export; the animated GIF has no transitions or builds
- **Evidence:** checklist row "Export video (MP4) / animated GIF" is partial: `file.export` writes
  an animated GIF with one frame per slide (#171), but there is no MP4/MOV export, and the GIF
  doesn't animate transitions or build animations.
- **Impact:** sharing a talk as a video is a common request.
- **Estimate:** 10–16 h (render the timeline frame by frame, which the GIF can then reuse for
  transitions and builds; an H.264 encoder is the hard part, FilmCraft has one to copy).

### Windows core fonts we can't ship lay out by measured widths, forty-nine families so far
- D0538 fills 672 missing advances in 52 style tables for punctuation, digits and accented letters; unmeasured characters still use substitute advances.
- **Evidence:** PowerPoint always has the fonts Windows installs. When one is missing here and has no
  metric-compatible twin, its text is drawn in Calibri (Carlito), which can be 15 % narrower: centred
  titles shift and lines that wrap in PowerPoint don't. `crates/fonts/src/core_widths.rs` holds
  advance widths measured from PowerPoint's PDF export (1/1000 em, regular and bold, plus italic
  tables where PowerPoint's italic widths differ; other italics share the upright widths). Text in such a family keeps the substitute's outlines, centred in PowerPoint's advance, so
  breaking, alignment, tabs, autofit and carets use PowerPoint's widths. Covered: Comic Sans MS
  (39 govdocs/POI decks; `crates/text/tests/comic_sans_widths.rs`), Verdana (44 decks;
  `crates/fonts/tests/verdana_widths.rs`), Arial Black (48 decks; one table for every style, as
  PowerPoint embeds only the regular face; `crates/fonts/tests/arial_black_widths.rs`), Tahoma (78
  reference PDFs; drawn in DejaVu Sans condensed to 88 % (bold 89 %), or Liberation Sans without it, `crates/fonts/tests/tahoma_dejavu_condensed.rs`) and Arial Narrow (31; drawn in the
  generic fallback, far wider before; now Liberation Sans condensed to 82 %, its glyphs as well as
  its advances, `crates/fonts/tests/arial_narrow_condensed.rs`), pinned by `crates/fonts/tests/tahoma_narrow_widths.rs`, and
  Garamond (with measured regular/bold pair kerning for kerned runs; italic styles remain unkerned),
  Georgia, Book Antiqua, Century Gothic, Trebuchet MS and Aptos (with italic tables),
  with measured regular kerning for Tahoma, Verdana, Century Gothic and Trebuchet MS, plus
  Trebuchet MS bold kerning (distinct italic styles remain unkerned),
  Aptos Display and Arial Rounded MT Bold, pinned by `crates/fonts/tests/serif_modern_widths.rs`,
  and Palatino Linotype and Bookman Old Style (with italic tables), Monotype Corsiva and Microsoft
  Sans Serif (one table for every style), pinned by `crates/fonts/tests/palatino_bookman_widths.rs`,
  and Segoe UI and Lucida Sans (with italic tables), Lucida Sans Unicode, Impact and Franklin Gothic
  Medium (one table for every style), pinned by `crates/fonts/tests/segoe_lucida_widths.rs`,
  and Calibri Light (the default theme's heading font; Carlito has no Light weight), Cambria (Caladea
  1.001 drew it 3–5 % narrower; `crates/text/tests/table_cambria_word_widths.rs` now matches
  PowerPoint within 0.4 pt), Consolas, Gill Sans MT and Tw Cen MT (with italic tables) and Lucida
  Console, pinned by `crates/fonts/tests/office_family_widths.rs`, and Berlin Sans FB, Tempus Sans
  ITC, Footlight MT Light, Lucida Handwriting, Felix Titling and Century Schoolbook, pinned by
  `crates/fonts/tests/rare_family_widths.rs`, and Lucida Sans Typewriter, Elephant, Franklin Gothic
  Book, Copperplate Gothic Bold, Broadway, Mistral, Stencil, Haettenschweiler and Century (one table
  for every style), pinned by `crates/fonts/tests/display_family_widths.rs`, and Lucida Fax (bold by its
  Demibold face) and Rockwell (regular and bold), pinned by
  `crates/fonts/tests/fax_rockwell_widths.rs`; Agency FB (regular and bold), Brush Script MT and Script MT Bold (one table for every style) are pinned by `crates/fonts/tests/measured_rockwell_agency_script_cases.rs`.
  Some tables are sparse (only the characters PowerPoint's PDFs used); the rest scale the substitute.
  A measured family is drawn in the closest-width stand-in among its substitutes, Carlito, Liberation
  Sans and the default family (smallest |ln| of the width ratio), not in narrow Carlito, so Verdana
  and Comic Sans MS no longer look letter-spaced (`crates/fonts/tests/measured_stand_in.rs`).
  Verdana lists DejaVu Sans (the Bitstream Vera design, within ~1.1 % of its widths) first, so it
  draws in DejaVu Sans where that is installed (`crates/fonts/tests/verdana_dejavu_stand_in.rs`).
  Arial Black, black (900) in every style, takes its stand-in's black face or weight-900 instance
  (`crates/fonts/tests/heavy_family_stand_in.rs`). A missing family whose name ends in a heavy
  weight (Arial Rounded MT Bold, Britannic Bold, Rockwell Extra Bold…) takes its stand-in's bold
  face in every style (`crates/fonts/tests/family_name_weight_stand_in.rs`).
  Measured serif families without other substitutes (Century Schoolbook, Century, Bookman Old Style,
  Lucida Fax, Rockwell, Elephant, Footlight MT Light, Felix Titling, Batang) choose only between Merriweather
  and Liberation Serif, so they stay serif (`crates/fonts/tests/serif_measured_stand_in.rs`); so do
  Georgia, Garamond, Book Antiqua and Palatino Linotype, which list those among their substitutes
  (`crates/fonts/tests/serif_substitutes_stay_serif.rs`). Where installed, Comic Relief (built to
  Comic Sans MS's widths) and EB Garamond (a Garamond revival) draw those two families instead
  (`crates/fonts/tests/comic_garamond_stand_ins.rs`).
  Missing Palatino Linotype, Palatino and Book Antiqua prefer Domitian when installed,
  retaining measured advances and existing fallbacks (`crates/fonts/tests/palatino_look_alike.rs`).
  Missing Impact prefers Anton when installed, likewise keeping its measured advances and
  substitutes (`crates/fonts/tests/impact_look_alike.rs`).
  Missing Monotype Corsiva draws italic in every style, preferring EB Garamond when installed
  while retaining its measured advances (`crates/fonts/tests/corsiva_italic_stand_in.rs`); missing
  Lucida Handwriting, Lucida Calligraphy, Brush Script MT/Std, Script MT Bold (bold) and Mistral
  likewise draw in their stand-in's italic face (`crates/fonts/tests/script_families_italic.rs`).
  Unmeasured Calisto MT, Bell MT, Perpetua and Lucida Bright retain ordered serif stand-ins
  (`crates/fonts/tests/office_serif_substitutes.rs`); their original advance widths remain unmeasured.
- **Impact:** other missing Windows core families without a twin still wrap and centre on Carlito's widths.
- **Estimate:** under 1 h per family once its widths are measured from a PowerPoint PDF.

## Features

### Font weights beyond Regular, Bold and Italic (#69)
- **Evidence:** #69; the font database maps a family to four faces.
- **Impact:** Light, Medium and Semibold headings (common in modern templates) render wrong.
- **Progress:** an installed variable font's named instances answer to their Windows names ("Ubuntu Sans Medium") from the first lookup, as bundled ones do.
- **Estimate:** 3–5 h. **Beta blocker.**

### Image paste fails on Windows (#1414)
- **Evidence:** #53 is closed (PR #88 pastes an image-only clipboard as a picture); #1414 (Ctrl+V fails to paste external images on Windows) is open. From the egui 0.37 migration (#1350, v0.11.1) to 0.15.0 the desktop build left out eframe's `clipboard` feature, so egui simulated a clipboard inside the app and Ctrl+V never read the system clipboard on any platform. Fixed 2026-11-01, as is a browser's Copy Image on Linux, which pasted its link because Ctrl+V preferred any text over the picture. #1414 may have either cause: re-test on Windows.
- **Impact:** copy-paste of screenshots is a core workflow.
- **Estimate:** 2–4 h. **Beta blocker.**

### Charts: data grid, elements and the newer chart types

- D0593: scatter and bubble series draw their data labels (the Y value), placed by `c:dLblPos` (r default, l, t, b, ctr; 11 / 11.5 pt from the point centre as PowerPoint's PDF export places 18 pt labels) with per-point `c:dLbl` positions and deletions; position and overrides round-trip. With `c:showCatName` a label shows the point's X value first ("82, 8.5", D0604). A point label's own text (`c:dLbl/c:tx/c:rich`, with `VALUE`, `CATEGORYNAME`, `SERIESNAME` and `PERCENTAGE` fields resolved) is drawn on bar, line, scatter, bubble and pie labels and written back (D0645). Cell-linked label text (`c:tx/c:strRef`), per-label fonts and manual label layout remain open.
- D0513: hidden 3-D series-axis labels (`tickLblPos="none"` or `delete="1"`) now import, save and render without depth labels or their width reservation.
- 3-D column and bar primary value axes omit 5% headroom, rounding the data maximum to the
  major unit while keeping its existing automatic choice; 2-D charts and secondary axes
  retain their existing scaling (D0148).
- Series and per-point pie explosion now draws and survives saves, including doughnuts. Imported
  pie3D and of-pie series retain explosion but still use the flat pie renderer; separate 3-D pie
  geometry and of-pie layouts remain open. Existing chart scores are unchanged.
- Line-series legend keys use the series stroke, 23 pt long at 18 pt text, with the series marker centred and capped at size 7 (D0077); a chart style 17-24 markers-only scatter key with no `c:size` is the plot marker, size 10 in the style's intense fill (D0600).
- Perspective 3-D vertical value-axis automatic units use the projected label span and 1.6 label-size pitch (D0514); explicit bounds and units still win.
- A 3-D pie's automatic right legend sits against the frame's right margin and the pie fills the box left of its keys, measured on one 480 x 320 pt chart (D0535); other legend positions and text sizes are not measured for 3-D pies.
- 3-D column/bar axis labels stand at PowerPoint's measured distances from their axes and a right legend beside a depth axis ends at the 2-D margin (D0494); the 3-D box's depth still runs ~3 pt long on PowerPoint's default 3-D clustered column.
- Filled-series legend keys (bar, column, area, pie) are squares 0.5493 x the legend text size with the text 0.25 x the size after them, as PowerPoint's PDF export draws them (D0467). In a combo bar + line legend the bar and line keys share one slot and every row's text starts 0.02 x the size after it, as PowerPoint's PDF export shows (D0603).
- Flat-chart text is placed from its ascent+descent box and a side legend centres its entries without the trailing spacing (D0525): keys, value and category labels within 0.5 pt of PowerPoint at 18 pt. An automatic chart title is drawn 0.135 x its size below its band's top (D0534; 2.5 pt at 18 pt, matching PowerPoint's ink); other title sizes are not yet measured.
- A date category axis (`c:dateAx`) draws its tick marks at the major unit its labels use, from the first date, not at every base unit: a 51-day daily chart with a 7-day major unit gets 8 ticks, as PowerPoint's PDF export draws them (D0598).
- A bottom or top legend leaves PowerPoint's space after each entry: `size x (0.28 + 0.045 x min(n, 6)) + 0.163 x mean text width`, one value per row, fitted to 12 PowerPoint PDF exports within 0.26 pt; the row is centred with 0.6 x size after each entry, as PowerPoint keeps its first entry there (D0533).

100% stacked line and area charts now import, normalize and save with percentStacked grouping (D0070).
- Chart-local theme overrides now supply scheme colours and the default palette; original XML
  (including fonts and effects) survives saves and chart data edits.
- Imported charts whose gridlines, axes or text have no formatting of their own (older Office,
  Open XML SDK, python-pptx) draw PowerPoint's implicit look: #868686 0.75 pt gridlines and axis
  lines, outside value-axis tick marks, `tx1` text. Their own `c:spPr/a:ln` lines are drawn and
  written back when the chart is rebuilt; charts made in DeckCraft save their D9D9D9 / BFBFBF
  lines and grey text explicitly, so they reopen unchanged. Tick-mark style (`c:majorTickMark`) is not yet read.
- A vertical value axis without a fixed unit allows PowerPoint's number of major intervals (one per
  1.3 label heights, at most 10): a tall chart of 1.8..5.0 draws 0..6 in steps of 1, not halves.
  A bar chart's horizontal value axis allows one interval per 3.1 label heights along the plot's
  width, at most 10 (an 18 pt axis 274 pt long draws 0, 2, 4, 6, not 0, 5, 10).
- A category axis hidden in the file (`c:tickLblPos val="none"` or `c:delete`) draws no labels and saves
  `tickLblPos none`; the empty label band is not yet reclaimed for the plot (D0134). The same holds for
  the horizontal value axis of a scatter or bubble chart, and a hidden axis saves `c:delete val="1"` (D0616).
- Box and whisker charts include the lowest whisker or outlier in automatic axis scaling;
  negative bounds align with the major unit, while file-given bounds are kept (D0119).
- 2-D column, bar, line, area and scatter charts (automatic layout, no `c:manualLayout`) place the plot as PowerPoint does: 6.5 pt
  outer padding (10.5 pt right), a value-label gutter of the widest label plus 0.93 x the text size,
  half a label above the top gridline, a 1.84 x text-size category band and a 0.82 x gap to the
  legend (fitted to two PowerPoint PDF exports). Horizontal bar charts keep their older gutters;
  bubble, stock and surface charts, and charts that draw axis labels with no text size
  of their own, keep the older 4 % inset until measured. A legend key that is a marker without its
  line sits centred in the 23 pt line-key slot with its text right after the slot (D0424).
- A manual plot-area layout (`c:manualLayout`, edge mode) places the plot: an inner target bounds the
  plot inside its axes, an outer one includes the tick labels; a pie is fitted in it. Factor-mode
  positions (offsets from the automatic layout) still fall back to the automatic layout (D0537).
- A chart title placed by hand (`c:title` `c:manualLayout`, edge mode) draws its text from that corner and keeps the layout through saves; factor-mode title positions stay automatic (D0638).
- Line series with no line draw markers only; marker fill/outline and per-point hiding or restyling survive PPTX rebuilds (D0095).
- Chart markers draw their symbols and point sizes; automatic series begin diamond, square,
  triangle. Sizes survive chart rebuilds. Picture marker artwork remains unsupported.
- **Evidence:** checklist rows "Edit chart data" (P0, partial), "Chart elements" (partial), "Other
  chart types" (partial); `chartex` parts (waterfall, funnel, treemap, sunburst, histogram, Pareto,
  box & whisker) are read, drawn, inserted, edited and saved as `chartEx` (kept unchanged, else
  written from the model, with a plain chart fallback). Waterfalls float and total, funnels,
  treemaps (squarified, nested by level with group banners) and sunbursts (one ring per level, largest first, rings in the branch colour)
  have their own layouts, histograms and Paretos bin their data (count, width or Scott's rule),
  and box & whisker charts use exclusive or inclusive quartiles with 1.5 IQR whiskers. Region maps are kept
  (their cached geography too, also through edits) and drawn as value-coloured tiles with a
  colour scale, since DeckCraft ships no map boundaries. Radar charts are drawn polar (filled
  or lines), stock charts as high-low lines with close dashes or up/down bars and saved as
  `c:stockChart`, and combo charts start as columns with a line. Trendlines round-trip
  (`corpus_charts.rs`) and are drawn: linear, exponential, logarithmic, polynomial, power and
  moving average, with forecast and the equation and R² label. A moving average is drawn with
  neither label. A combo chart's secondary value axis is read (`y2_*`,
  `Series.secondary_axis`) and written back when the chart is rebuilt (its own `c:valAx` on
  the right and hidden `c:catAx`).
  An unchanged chart's embedded workbook now survives save (#335). An edited chart updates the
  cells of its own workbook in place (other sheets, styles and formulas kept) while the data
  fits the original ranges, and a new chart, or one whose series or points changed, gets a
  generated workbook (Sheet1, categories in column A, series from column B), so PowerPoint's
  Edit Data opens the chart's data (#241). Office 2016 (`chartEx`) charts rebuilt from the model
  still save without one. The workbook and other retained chart parts
  also survive `.deckcraft` save/reopen (`crates/engine/tests/it/chart_native.rs`), with binary
  payloads in bounded ZIP entries sharing the media load budget (`crates/format` tests).
- **Impact:** most business decks have charts; editing their data is routine.
- **Estimate:** 12–20 h. Data and elements are **beta blockers** (6–10 h).

### SmartArt editing is shallow
- **Evidence:** a SmartArt graphic keeps its outline (`Shape.diagram`) and has a Text Pane, Add
  Shape, Promote, Demote, Remove and layout switching (`crates/engine/src/cmd/smartart.rs`). On
  `.pptx` the outline is written as a real diagram (data, layout, quick style, colours and the
  cached drawing; `crates/pptx/src/dgm.rs`), and PowerPoint diagrams read their outline from the
  data model, so they get the Text Pane too. 15 layouts (bullet and block lists, five process, two cycle and
  a radial, hierarchy, two pyramids, two matrices), four SmartArt Styles and Change Colors
  (colourful or one accent). Still missing: DeckCraft's own layout definitions are simple (not yet
  checked in PowerPoint itself); PowerPoint has ~200 layouts, picture layouts and 3-D styles; editing an
  imported diagram's outline redraws it with DeckCraft's layout; a diagram with no cached drawing
  isn't drawn (a drawing part named by `dsp:dataModelExt` that holds no shapes falls back to the
  slide's other `diagramDrawing` part).
- Organization Chart boxes without a drawing part include the centred 2 pt outline; connectors meet shape edges (`smartart_org_chart_outline_box.rs`). Node words are fitted inside the outline, so the shared text size stays at PowerPoint's 16 pt (`smartart_org_chart_equal_text.rs`).
- Imported layout font-relative text margins are respected per side; older organization charts without them use body defaults (`smartart_layout_margins.rs`).
- **Impact:** a PowerPoint diagram edited in DeckCraft changes look.
- **Estimate:** 6–10 h.

### Animation Pane, effect count and preview
Animations ▸ Preview and the pane's Play All play the current slide's animations on the editor
canvas (Escape or a click stops them); with an effect selected the pane's button reads Play From
and starts at that effect. The pane has an advanced timeline with draggable bars
(`crates/ui-egui/src/panels/animtimeline.rs`). Still open: most of the effect gallery. Detail in
[animation-parity.md](animation-parity.md). 7–13 h; the pane is a
**beta blocker**.

### Interactive decks: media-action links, hover sounds and media-event triggers other than clip start and end
- **Evidence:** the slide show plays click-triggered animations, keeps each slide's state across
  visits and ignores shapes an animation has hidden (`crates/anim/src/interact.rs`). Still open,
  found by running three classroom game decks (Jeopardy-style boards, hide-and-reveal, score
  counters): two decks have 126 and 486 shapes whose action plays their clip
  (`ppaction://media`) and were seen doing nothing. A clip directly on the slide already played
  when clicked, and those decks have not been run again, so why is not known. What the show does
  now (`crates/ui-egui/src/show/`): a media action plays its clip also inside a group, an
  action's sound (`a:snd`) plays with the action, and Stop Previous Sound stops the sounds and
  audio clips that are playing. A shape's Mouse Over action (`a:hlinkHover`) plays its sound and runs
  once each time the pointer moves onto the shape (pen, laser and open menus hold it); a text
  run's Mouse Over action (`a:hlinkMouseOver`) runs the same way when the pointer moves onto that
  text, ahead of its shape's own, and Insert › Action (`shape.action`) on selected text sets the
  runs' Mouse Over or Mouse Click action. A sequence's trigger event
  (`p:cond@evt`) is read and saved; sequences started by a clip starting (`onBegin`) play when the show
  starts the clip, and those started by a clip ending (`onEnd`) when the show's clip plays to its
  end (not when it is stopped or loops); those started by a clip's bookmark (`p14:bmkTgt`) are read,
  saved and play when the show's clip plays past the bookmark (`trigger_bookmark.rs`); those started by `onStopAudio`, double-click or hover only round-trip
  (`crates/pptx/tests/it/trigger_events.rs`). Slide-show click targets follow each shape's geometry (preset or custom
  path, after rotation, flips and group transforms; a shape without a fill still takes clicks
  inside its outline; lines take clicks within their stroke), not its bounding box, and follow
  animated translations and scales, including text links.
  Trigger sequences now keep their separate
  click steps on PPTX save, including paragraph builds (`crates/pptx/tests/it/trigger_steps.rs`).
- **Impact:** games built around sound effects on buttons or audio-triggered effects do not play
  as authored.
- **Estimate:** 4–8 h.

### Notes and Handout masters
- **Evidence:** View ▸ Handout Master and View ▸ Notes Master edit both masters (placeholders,
  background, a slides-per-page preview for handouts) and PPTX keeps them. Notes pages (view and
  PDF) place the slide and notes where the notes master does and print its header, date, footer
  and page number in their own fonts, sizes and colours; each slide’s own notes placeholders
  override the master and added notes text shapes print too. PDF handouts print the handout master's.
  Notes Master view previews the slide in its slide-image placeholder. PDF pages lay master text
  out with the text engine (wrapping, mixed formatting), and the Notes Page view draws the same
  layout with the slide renderer, in each run's own typeface, weight and colour.
- **Estimate:** done for beta.

### Edit points, text warp, 3-D
- **Evidence:** checklist rows "Edit points" (P1 partial: Edit Points converts a shape to a
  freeform, vertices drag, Ctrl/Cmd-click adds or deletes, smooth/straight/corner points and Bézier
  handles, Add Point, Delete Segment (closed outlines), Straight/Curved Segment and Open/Close Path
  on a segment, and Open/Close Path on a point), "Text warp transforms" (partial: all 40
  `prstTxWarp` presets render, their adjusts round-trip, Shape Format ▸ Text Effects ▸ Transform
  applies one with `format.textWarp`, and a selected warp shows a yellow handle per adjust that
  dragging sets; arc/circle placement can differ from PowerPoint by 1–3 % of the path length),
  "Bevel and 3-D rotation" (partial: bevels, camera presets and rotations and face lighting render
  as approximations and `scene3d`/`sp3d` round-trip as raw XML; extrusions draw their sides under
  turned cameras, each lit for its own normal; the preset light rigs, rig directions and materials
  shade bevels and sides approximately (three-point/matte and chilly translucentPowder/dkEdge
  front faces fitted to PowerPoint; a rig's `a:rot rev` revolves its lights, `lat`/`lon` are
  ignored, and the one-light three-point model cannot light both side bevels of a revolved rig as
  PowerPoint does); contours draw as a band round the face outline (not round the extruded silhouette); Format Shape ▸
  Effects has 3-D Format and 3-D Rotation).
- **Estimate:** 1–2 h (fitting the other rigs and materials to PowerPoint renders).

### Proofing: spelling, thesaurus, AutoCorrect
- **Evidence:** `review.spelling` checks with Hunspell-format dictionaries the system already has
  (`crates/engine/src/spell.rs`: affixes, cross products, one level of continuation, compounds,
  case rules, suggestions), each run in its own language (`lang` from PPTX), with a user dictionary
  for Add to Dictionary. Red squiggles on the current slide come from a worker thread, with a
  context menu to correct, ignore or add; table cells and speaker notes are squiggled too, each
  with a right-click menu; repeated words (`the the`) are flagged with Delete Repeated Word;
  Review › Language marks the selection's proofing language or Do Not Check Spelling, or the
  whole presentation's (`format.languageAll`: every run, notes, masters, layouts and the default
  text style) (`lang`/`noProof` round-trip in PPTX). No grammar checking. The web build checks on the UI
  thread a few milliseconds per frame. No dictionaries ship with DeckCraft, so without one
  installed (always on Windows and the web) only a short list of common misspellings is found.
  `review.thesaurus` looks up the selected word (checklist row partial). AutoCorrect has
  PowerPoint's options (two initial capitals, sentence and day capitals, caps lock, fractions, an
  editable replace list), and AutoFormat superscripts ordinals (1st) and starts bulleted and
  numbered lists (`* `, `1. `) as you type, each automatic change its own undo step: Undo right
  after a correction puts back what was typed, as PowerPoint does. Automatic lists start
  independently of Replace text as you type, and Backspace right after one puts the typed lead
  back, which PowerPoint does not. A web or email address typed before a space or tab becomes a
  hyperlink (AutoFormat's "Internet and network paths with hyperlinks"), as do network paths
  (`\\server\share`) and `file://` addresses, linked as typed.
- **Estimate:** 1–2 h (bundle openly licensed dictionaries).

### Equations
- **Evidence:** checklist row missing; PR #55 (OMML editor, +10.5k lines) is open.
- **Estimate:** 3–6 h to review, land and round-trip.

### Smaller missing rows
remove
background (6–10 h; needs a model or a classical matte), insert screenshot (2–3 h), record
audio/screen and record slide show (8–12 h), compare presentations beyond accepting and rejecting each slide's or object's revision, or all (#850; text-run revisions inside one text box, merging comments: 3–5 h), password protection on save (2–4 h; reading encrypted
decks works, writing one or setting a password is still missing), ink to text and math beyond Ink to Shape (6–10 h), 3-D models and stock content
(6–10 h; Insert › Icons places a Lucide stroke set).

## UI/UX

Detail in [ui-parity.md](ui-parity.md).

- **No native macOS menu bar.** 3–5 h. **Beta blocker.**
- **Format Shape pane thinner than PowerPoint's** (Fill/Line/Effects/Size/Text Box pages, picture
  and texture options, 3-D; Text Options has Text Fill, Text Outline with dash, Text direction and
  Do not rotate text, but no Text Effects page). 6–10 h. **Beta blocker.**
- **File tab depth** (#76 landed the Backstage): no online templates, cloud places,
  printer choice on Windows, video/GIF/CD exports or document protection. 4–8 h for the parts that need no cloud.
- **Window chrome** (#71 macOS controls misaligned, #26 GNOME title bar, #41 system light/dark).
  2–4 h.
- **Icon consistency across Craft apps** (#73, #56). 2–4 h.
- **Dialogs**: 43 dialogs vs PowerPoint's ~60. In since the d556ff9 count of 27: Font, Paragraph
  and Tabs, Columns, Bullets and Numbering, Find and Replace, Replace Fonts, Action Settings, Size and
  Position, Date and Time, Insert Object (Create from file only: Word, Excel and PowerPoint files, shown as an icon), Photo Album (Edit Photo Album reopens it), Create New Theme Colors and
  Create New Theme Fonts (each edits the open master's scheme, not a saved library; theme fonts
  are latin only), Grid Options, AutoCorrect and Paste Special. Format Background picture options
  are pane controls on `design.background`, not another dialog. Still missing: Print…. 4–8 h.

## Hardware

Detail in [hardware-parity.md](hardware-parity.md).

- **Presenter view isn't placed on the second display**; the show doesn't pick the projector. 3–5 h.
  **Beta blocker.**
- **CPU slide rasterization** (`vello_cpu`); PowerPoint renders on the GPU. 12–20 h (vello hybrid
  or wgpu path).
- **Software-only video decode**; PowerPoint uses VideoToolbox/Media Foundation. 8–14 h (copy
  FilmCraft's hardware decode).
- **No pen tilt and no pinch-zoom** (it does not keep the point under the pointer). Pen pressure
  scales ink width when the pointer reports it (a mouse or a missing reading stays at the pen
  width; a stroke saved as a flat `0.5` still draws at the pen width). A two-finger twist rotates
  the selected shapes, and a trackpad swipe turns the page when the slide fits the window and
  during the show. 2–4 h.

## Localization

Detail in [localization-parity.md](localization-parity.md).

- **English and German only** (#15, #30; Ukrainian PR #34 open). The interface reads the shared
  craft-i18n catalogs and follows the system language; German covers the ribbon, menus, palette,
  status bar, File tab, dialogs and panes. PowerPoint for Mac ships 26 languages: 3–16 h per
  language plus native review. Beta needs at least Simplified Chinese, Spanish, French and Japanese
  as well (~25–40 h).
- **Hangul in the interface needs an installed Korean font** (#101). craft-fonts has no Korean face
  (Noto CJK is excluded by the asset policy), so the web build draws Korean file names, notes and
  outline text as boxes; desktop borrows Malgun Gothic, Apple SD Gothic Neo or Noto Sans CJK.
  Adding an openly licensed Korean face (e.g. Nanum Gothic, OFL) to craft-fonts: 1–2 h.
- **UI isn't mirrored for right-to-left languages.** 6–10 h.
- **Browser build draws Arabic and Hebrew as missing-glyph boxes in exports** (#81). 1–2 h.

## Performance

- **Baseline measured, not compared.** `cargo xtask bench` (and `deckcraft-cli bench FILE`) times
  open, per-slide render, save, PPTX round trip and PDF export, and peak memory, against a saved
  baseline; show frame rate isn't measured and there are no PowerPoint numbers to set beside it.
  2–4 h.

## Ecosystem

- **Six original starter decks; PowerPoint's large template gallery remains.** File › New and the
  start screen offer Briefing, Lesson, Pitch, Field Notes, Quarterly and Evening Talk
  (`file.new {template}`), each a few slides on one of our themes. Dozens of further offline
  designs, and any online gallery, are still absent. 4–8 h for a larger original set (asset policy:
  our own designs only).
- **No add-ins or VBA.** Out of scope by policy; MCP/CLI automation is the alternative.

## AI features

- **No Designer, Copilot, Speaker Coach, live subtitles or Translate.** All are Microsoft cloud
  services; an offline rule-based Designer is in the catalogue (P2). Local models (speech-to-text
  for subtitles, translation) need an owner decision on licensed models. 20–40 h.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-06 | minor | D0803: Text: percentage space before / after (`a:spcBef`/`a:spcAft` with `a:spcPct`, `.ppt` space in lines) is measured from the largest run on the paragraph's first / last line, not its first run, so a 16 pt then 28 pt paragraph is no longer 2.9 pt too tight. Tests `crates/text/src/tests_space_pct_largest_run.rs`. Scores unchanged |
| 2026-12-06 | minor | D0799: text runs with a picture fill (`a:rPr/a:blipFill`; `.ppt` textured WordArt) draw the picture inside the glyphs, stretched or tiled over each line's text box as gradient text is, on pixels and in vector export; pattern-filled runs draw in the pattern's foreground colour. Tests `crates/render/src/tests_text_picture_fill.rs`. Scores unchanged |
| 2026-12-05 | minor | D0794: Save As `.odp` writes dotted and textured preset patterns (`pct5`..`pct90`, confetti, dots, shingles, ...) as a tiled 8×8 two-colour PNG bitmap fill (6 pt tile, one image per pattern and colour pair) instead of one blended colour; line patterns stay hatches. Tests `crates/pptx/tests/odp_pattern_save.rs`. Scores unchanged |
| 2026-12-05 | minor | D0795: `.odp` click triggers: effects started by clicking a shape are written as one `interactive-sequence` per click group (`smil:begin="shape{N}.click"`, the trigger shape gets a `draw:id`) and read back with their trigger. Other trigger events still dropped. Tests `crates/pptx/tests/it/odp_triggers.rs`. Scores unchanged |
| 2026-12-05 | minor | D0793: `.odp` save writes mirrored linear gradients as `draw:style="axial"` and a solid run at a gradient's start (linear) or outer edge (radial, rectangular) as `draw:border` (ODF 1.3 Part 3 §20.152, §20.140) instead of the first and last colour only. Tests `crates/pptx/tests/odp_gradient_save.rs`. Scores unchanged. |
| 2026-12-05 | minor | D0792: legacy `.ppt` animations: the "dim after" colour of a sub-effect also resolves a scheme index (model 2) against the slide's scheme, and a colour emphasis effect with only a by-colour takes a scheme-index `colorBy` as its colour ([MS-PPT] 2.8.55); RGB and HSL `colorBy` offsets are still not read. Tests `crates/ppt/src/tests_pp10_dim_scheme.rs`. Scores unchanged |
| 2026-12-05 | minor | D0791: `.odp` save writes the master's title and body text styles (levels 1-9: size, bold, italic, colour, latin font, alignment, indents, point spacing) as `presentation`-family styles `<mp>-title` / `<mp>-outline1..9` that the master page's placeholders name (ODF 1.3 Part 3 §16.2); open reads them back into the master. Master bullets still lost. Tests `crates/pptx/tests/odp_master_text_styles.rs`. Scores unchanged |
| 2026-12-05 | minor | D0790: `.odp` import: `text:list-header` paragraphs and `text:list-level-style-none` levels get an explicit no-bullet (ODF 1.3 Part 3 §5.3.3, §16.33); a `text:list-item text:start-value` restarts the numbering for that item and the rest of the list (§19.880). Tests `crates/pptx/tests/odp_list_headers.rs`. Scores unchanged |
| 2026-12-05 | minor | D0789: `.odp` import: `draw:enhanced-path` custom shapes evaluate `draw:modifiers` (`$N`) and `draw:equation` formulas (`?name`; operators, view-box identifiers, `abs sqrt sin cos tan atan atan2 min max if`) and turn arcs (`T U A B W V`) and quadrants (`X Y`) into cubic Béziers (ODF 1.3 Part 3 §19.145, §19.170, §19.171); cycles, unknown names and unknown commands still open as rectangles. Tests `crates/pptx/tests/odp_custom_equations.rs`, `crates/pptx/tests/it/odp_enhanced_arcs.rs`. Scores unchanged |
| 2026-12-05 | minor | D0787: `.odp` pictures: crop (`fo:clip`, on the picture's 96 dpi size), flips (`style:mirror`), transparency (`draw:image-opacity`), greyscale and washout (`draw:color-mode`) and brightness/contrast (`draw:luminance`, `draw:contrast`) are read on open and written on save (washout as brightness/contrast). Test `crates/pptx/tests/odp_picture_props.rs`. Scores unchanged |
| 2026-12-05 | minor | D0780: OpenDocument `.odp` footer, date and slide number (`presentation:footer-decl`, `date-time-decl`, the drawing-page `display-*` flags and `presentation:class` frames) open as Footer / Date / Slide Number placeholders and set Header & Footer; Save As `.odp` writes them as classed frames with the display flags. Test `crates/pptx/tests/odp_header_footer.rs`. Scores unchanged |
| 2026-12-05 | minor | D0778: `.odp` text hyperlinks open as web links or, for `#page-name` targets, slide links (unknown pages drop the link); `text:page-number`/`text:date`/`text:time` open as slide-number and date fields; Save As .odp writes slide links and both fields. Tests `crates/pptx/tests/odp_links_fields.rs`. Scores unchanged |
| 2026-12-05 | minor | D0774: `.odp` arrowheads (`draw:marker` line ends, kind from the marker name, size from its width) and dashed lines (`draw:stroke-dash`) open, and Save As `.odp` writes the arrowheads. Tests `crates/pptx/tests/odp_line_ends.rs`. Scores unchanged |
| 2026-12-04 | minor | D0772: `.odp` save writes each layout in use as one `style:master-page` (background, master and layout graphics written once, title/outline placeholders); slides point at it, keep their own background only when they have one, and a slide hiding master graphics round-trips. Tests `crates/pptx/tests/odp_masters_roundtrip.rs`. Scores unchanged |
| 2026-12-04 | minor | D0766 (from storytold/deckcraft#435): password-protected `.pptx` (MS-OFFCRYPTO standard and agile encryption) and `.ppt` files open through a Password dialog; a wrong password is shown under the field. Encrypting on save is still missing. Scores unchanged. |
| 2026-12-04 | minor | D0773: an animation effect's Stop Previous Sound (`Animation::stop_sound`) is read from `.ppt` builds (`fStopSound`) and saved to and read from `.pptx` as the `onstopaudio` event command; the legacy `.ppt` entry no longer lists build sounds as left out. Scores unchanged |
| 2026-12-04 | minor | D0771: `.odp` import: a freeform `draw:custom-shape` (no or unknown `draw:type`, e.g. `non-primitive`) keeps its `draw:enhanced-path` outline (`M L C Q Z`, `N`, `F`, `S`; ODF 1.3 Part 3 §19.145) as custom geometry; paths with equations, modifiers or arcs still open as rectangles. Tests `crates/pptx/tests/odp_custom_path.rs`. Scores unchanged |
| 2026-12-04 | minor | D0769: OpenDocument `.odp` import: a `draw:object` chart frame of class bar, line, area, circle, ring, scatter, radar or filled-radar opens as an editable chart (type, stacked/percent/horizontal variants, series, categories, scatter X values, title, legend position) built from the object's local table (ODF 1.3 Part 3 §11); other classes keep the replacement picture. Tests `crates/pptx/tests/odp_chart_import.rs`. Scores unchanged |
| 2026-12-04 | minor | D0768: legacy `.ppt` colour emphasis effects (Fill, Line and Font Color, Color Pulse) keep the `colorTo` of their `TimeColorBehaviorAtom`, RGB or a scheme index resolved against the slide's scheme; by/from and HSL colours are not read. Tests `crates/ppt/src/tests_pp10_emphasis_color.rs`. Scores unchanged |
| 2026-12-02 | minor | D0763: `.odp` outer shadows: a shape's, picture's or connector's outer shadow is saved as the ODF 1.3 `draw:shadow*` graphic properties (offset, colour, opacity) and read back from them on open (blur from a `shadow-blur` attribute when present). Other effects are still lost. Tests `crates/pptx/tests/it/odp_shadow.rs`. Scores unchanged |
| 2026-12-05 | minor | D0786: `.odp` fill transparency (`draw:opacity`, also on gradient stops), line transparency (`svg:stroke-opacity`), line caps (`svg:stroke-linecap`) and joins (`draw:stroke-linejoin`) open; caps and joins are also saved for shapes and connectors. Test `crates/pptx/tests/odp_opacity_caps.rs`. Scores unchanged |
| 2026-12-04 | trivial | D0770: `.odp` grouped drawings (`draw:g`) open as one group shape (nested groups nest; children keep their positions) instead of being flattened, so they move as a unit and save as `p:grpSp`. Test `crates/pptx/tests/odp_groups.rs`. Scores unchanged |
| 2026-12-05 | minor | D0785: `.odp` table cells open with their own borders (`fo:border`, `fo:border-left/right/top/bottom`: width, solid/dashed/dotted/double style, colour; `none` = no border) and padding (`fo:padding*`) as cell margins, so Save As `.odp` -> reopen keeps them. Test `crates/pptx/tests/odp_table_cells.rs`. Scores unchanged |
| 2026-12-01 | minor | D0743 (storytold/deckcraft#2463): dashed and dotted chart lines (`a:prstDash`, `a:custDash`) on series lines, bar/area/pie/bubble borders, gridlines, axes, the chart frame, marker outlines and line legend keys draw dashed, in multiples of the line width as shapes do, and are read and saved with the chart. Tests `crates/render/src/tests_chart_dash.rs`, `crates/pptx/tests/it/chart_line_dash.rs`. Scores unchanged |
| 2026-12-04 | minor | D0765: `.odp` open reads the main sequence's entrance, exit and motion-path effects (order, start, delay, duration, target, wipe direction), so Save As `.odp` and reopen keeps them; the writer saves wipe directions (`t`/`b`/`l`/`r`) and exit effects under their own names. Emphasis still dropped. Tests `crates/pptx/tests/it/odp_anim_import.rs`. Scores unchanged |
| 2026-12-01 | minor | D0733 (from storytold/deckcraft#241): edited and new charts save an embedded workbook (cells updated in place when the data still fits, else a generated Sheet1), so Edit Data works in PowerPoint; rebuilt `chartEx` charts still save without one |
| 2026-12-01 | trivial | D0739 (from storytold/deckcraft#1494): a chart made here is saved with the label size it is drawn at (frame-scaled) on its axes and legend and its title at the drawn size, besides its gridline, axis-line and text colours, so PowerPoint does not draw it at 10 pt; imported charts keep their file's styling or none (`crates/pptx/tests/chart_saved_styling.rs`). Scores unchanged. |
| 2026-12-01 | trivial | D0738 (from storytold/deckcraft#487): Insert › Chart and Chart Design › Change Chart Type show the main chart types as tiles with a sample of each type drawn in theme series colours (Change Chart Type marks the current type); the other types stay listed by name. Test `chartgallery`. Scores unchanged |
| 2026-12-01 | trivial | D0737 (from storytold/deckcraft#493): Font and Size picked for a selected empty text box show in the ribbon; picked with nothing selected they set the font and size new text boxes start with (this session); the rotation handle shows and turns a text box while typing in it. Tests `an_empty_text_box_takes_and_shows_a_font`, `a_font_picked_with_nothing_selected_starts_the_next_text_boxes`, `a_text_box_being_edited_moves_by_its_edge_and_rotates`. Scores unchanged |
| 2026-12-05 | minor | D0796: `.odp` charts keep series and slice colours, the value axis' fixed scale, bar gap and overlap and data labels on open and Save As `.odp`; a saved chart reopens as a chart. Tests `crates/pptx/tests/odp_chart_style.rs`. Scores unchanged |
| 2026-12-05 | minor | D0781: `.odp` save writes bar, line, area, pie, doughnut, scatter, bubble and radar charts as embedded, editable ODF chart objects with a local data table (and the rendered picture as replacement image); other chart kinds stay pictures. Tests `crates/pptx/tests/odp_chart_write.rs`. Scores unchanged |
| 2026-12-05 | minor | D0779: OpenDocument `.odp` slide comments (`office:annotation` on a page) open as slide comments and are written on Save As `.odp` (replies as separate annotations; ODF has no threads). Test `crates/pptx/tests/odp_comments.rs`. Scores unchanged |
| 2026-12-04 | minor | D0764: OpenDocument `.odp` hatch fills (`draw:hatch`) open as pattern fills (preset by style, angle and line distance; background from the solid fill or transparent) instead of their background colour. Test `crates/pptx/tests/it/odp_hatch.rs`. Scores unchanged |
| 2026-12-01 | minor | D0729: Interactive decks: sequences started when a clip reaches a bookmark (`onMediaBookmark`, `p14:bmkTgt`) no longer save as click triggers: they are read, saved inside `mc:AlternateContent` and played when the show's clip plays past the bookmark. Tests `crates/pptx/tests/it/trigger_bookmark.rs`. Scores unchanged |
| 2026-12-01 | minor | D0728: Boomerang and Basic Zoom (In, In Slightly) entrances play PowerPoint's preset timing and save it to PPTX; row #9 counts 74 effects with native playback. Scores unchanged |
| 2026-11-30 | minor | D0726 (from storytold/deckcraft#2002): a family name ending in a weight word that is not itself a family ("Roboto Light", "Open Sans Semibold Italic") draws in the installed base family's nearest weight (CSS Fonts 4 rules); names that resolved before, and names whose base is missing, resolve as before. Font dialog Style list; `format.font`/`format.fontDialog` take `style`. Tests `crates/fonts/src/tests.rs`, `font_dialog_tests.rs`. Gap 6 narrowed to the ribbon list |
| 2026-11-30 | minor | D0724: OpenDocument `.odp` save (from storytold/deckcraft#568, #576, #581): `file.saveAs`/`file.export` with a `.odp` path, `convert x.pptx y.odp` and Save As write an ODF 1.3 package (slides, text, shapes, pictures, tables, fills, dashes, transitions, notes, media, ink, animations; charts as pictures). Tests `crates/pptx/tests/odp_write.rs`, engine `exports_odp_with_text_shapes_pictures_and_notes`. Scores unchanged |
| 2026-11-30 | trivial | D0727 (from storytold/deckcraft#1448): Format Shape › Text Options shows Text Fill (none, solid, gradient angle), Text Outline (colour, width, dash), Text direction and Do not rotate text again on the pane rebuilt from shared UI components (#2449 had dropped them); they read the selected run and inherited body. Test `text_options_set_fill_outline_direction_and_upright`. Scores unchanged |
| 2026-11-30 | minor | File › Print chooses a printer and copies on Linux and macOS (CUPS `lpstat` / `lp`; from storytold/deckcraft#561); `app.print` takes `printer` and `copies`. Tests `crates/ui-egui/src/printing.rs`, `crates/ui-egui/src/backstage/tests.rs`. Scores unchanged |
| 2026-11-30 | minor | D0723: OpenDocument `.odp` presentations open (from storytold/deckcraft#524, #527, #529): pages, text, shapes, pictures, tables, master pages as layouts, solid/gradient/picture fills and backgrounds, transitions, rotation and notes; recognised by the `mimetype` entry or manifest, whatever the file name. Save, charts and animations still to do. Tests `crates/pptx/tests/odp.rs`, `crates/engine/tests/it/odp_open.rs`. Scores unchanged |
| 2026-11-30 | minor | D0721: legacy `.ppt` media commands (Play, Pause, Stop) are read from the PowerPoint 2002+ timing tree as media animations; action verbs and the stop-all-sounds event stay left out. Tests `crates/ppt/src/tests_pp10_media.rs`. |
| 2026-11-30 | minor | D0719: Interactive decks: sequences started by a clip ending (`onEnd`) play a step each time the show's clip plays to its natural end; stopping, pausing or looping does not end it. Tests `crates/anim/src/tests_media_end.rs`. Scores unchanged |
| 2026-11-30 | trivial | D0714: WMF pictures: the see-through shadow written as an R2_NOP shape, an R2_MASKPEN checker and one R2_XORPEN fill draws the checker's black cells in that XOR fill's colour, as PowerPoint does; an XOR colour no longer carries over to a later, unrelated pattern. Tests `crates/metafile/src/tests_wmf_nop_mask_xor.rs`. |
| 2026-11-29 | minor | D0694: Proofing: typed network paths (`\\server\share`) and `file://` addresses become hyperlinks as you type, linked as typed |
| 2026-11-29 | minor | D0693: the single `a:spLocks` flags are enforced: noMove, noResize, noRot, noAdjustHandles, noChangeShapeType, noEditPoints, noCrop and noTextEdit refuse their edit (mixed targets leave the shape out); noSelect shapes are skipped by clicks, marquee and Select All but `selection.select` still picks them |
| 2026-11-29 | minor | Artistic effects: all 22 of PowerPoint's gallery offered, in its order (Marker, Pencil Sketch, Chalk Sketch, Paint Strokes, Paint Brush, Glow Diffused, Light Screen, Watercolor Sponge, Mosaic Bubbles, Glass, Cement, Texturizer, Crisscross Etching, Pastels Smooth, Plastic Wrap added, approximated); the smaller-rows item drops |
| 2026-11-29 | minor | D0690: Zoom tab (`zoom.options`): Change Image / Reset Image, Zoom Background (`showBg="0"`: the target's background is left out, the slide behind shows through), Return to Zoom and Duration change a zoom after inserting it; the smaller row drops Zoom. Scores unchanged |
| 2026-11-29 | minor | D0691 (from #325): default shortcuts follow PowerPoint's Windows and Mac lists (Ctrl+M, Ctrl/Cmd+Shift+D, Ctrl/Cmd+Up/Down slide moves, Ctrl+G group keys, Mac order and animation painter keys, Alt+Left/Right rotate, Ctrl/Cmd+arrow nudge, Shift+arrow resize, Ctrl+Alt+5, media Space, Ctrl+Shift+Z, Ctrl+Q, show H, Cmd+., pointer and media keys); audit in ui-parity.md. Scores unchanged |
| 2026-11-29 | minor | D0687: Interactive decks: pointing at text with a Mouse Over action (`a:hlinkMouseOver`) runs it once per entry in the show, ahead of its shape's own; `shape.action` on selected text sets the runs' hover or click action. Scores unchanged |
| 2026-11-29 | minor | D0685 (from #2063): PPTX chart animations built by series, category or element keep their `a:chart` targets and `p:bldGraphic` group on save. Scores unchanged |
| 2026-11-29 | minor | Compare lists each object's change on a changed slide (`shapes`), accepted or rejected on its own (`review.accept`/`review.reject {index, shape}`), with a marker on each changed object; the #850 entry now keeps text-run revisions and comment merging. Scores unchanged |
| 2026-11-29 | minor | Insert › Object (`insert.object`): a Word, Excel or PowerPoint file embedded (`/ppt/embeddings/`) or linked as an OLE object shown as an icon; dialogs 42 → 43, Print is the dialog still named missing. No OLE Package for other file types |
| 2026-11-28 | trivial | D0671 (from #808): Home › Font list draws each family name in its own typeface in a wider list (280 pt; field 160 pt); long names end in "…". Scores unchanged |
| 2026-11-28 | trivial | D0669: Reuse Slides picker shows each slide's thumbnail (from #1485); the smaller row keeps only a docked pane |
| 2026-11-28 | minor | D0651 (from #1448): Format Shape › Text Options: Text Fill (none, solid, gradient), Text Outline (colour, width, dash), Text direction and Do not rotate text (`a:bodyPr upright`); row #11 notes Text Effects still missing. Scores unchanged |
| 2026-11-28 | minor | D0656: Proofing: typed web and email addresses become hyperlinks as you type (AutoFormat option, its own undo step); network paths are not linked |
| 2026-11-28 | minor | D0649: Notes and Handout masters: the Notes Page view draws the header, date, footer, page number and extra notes-page text with the slide renderer (own typeface, weight, colour), not the interface font |
| 2026-11-28 | minor | D0650: imported effects without native playback (Basic Zoom, Boomerang and the other captured presets) play from the behaviours kept from their file instead of fading; row #9 counts 72 effects with native playback. Scores unchanged |
| 2026-11-28 | trivial | D0645: a data label's own text (`c:dLbl/c:tx/c:rich`) is read, drawn instead of the automatic label (fields show the live value, category, series name or percentage) and written when the chart is rebuilt. Tests `crates/pptx/tests/chart_label_own_text.rs`, `crates/render/tests/chart_label_own_text.rs`. Scores unchanged |
| 2026-11-28 | minor | D0648: Interactive decks: triggered sequences keep their start event (`onBegin`, `onStopAudio`, …) on read and save instead of becoming click triggers; clip-start sequences play when the show starts the clip. Stop-audio, end, double-click and hover triggers stay open |
| 2026-11-27 | trivial | D0643: laser pointer from the presenter window removed from the smaller missing rows (Presenter View has a Laser button and points the audience dot) |
| 2026-11-27 | minor | D0642 (from #1209): Interactive decks: media actions play clips, also in groups; action sounds play with their action and Stop Previous Sound stops sounds and audio clips. The two game decks were not run again, so the entry stays open with hover sounds and audio-started triggers |
| 2026-11-27 | minor | D0640: Stretch, Crawl, Spiral and Ease In (and their exits) play PowerPoint's preset motion and return to the pickers; row #9 now counts 72 effects with playback. Scores unchanged |
| 2026-11-27 | minor | D0636 (from #1506): 66 captured entrance, emphasis and exit presets (29/9/28) join the catalog with PowerPoint preset IDs, subtypes and default durations; the catalog has 138 entrance, emphasis and exit effects. They import and save by name but have no playback, so the gallery, Add Animation and `animation.list` show only the 64 that play (Wheel, Random Bars, Blinds, Checkerboard and Dissolve still play as fades). Scores unchanged |
| 2026-11-27 | trivial | D0632: document properties survive .pptx open + save: a Strict file's extended properties (Company; relationship type `.../extendedProperties`), Manager and HyperlinkBase, and core lastPrinted, language, contentStatus, version and identifier. Tests `crates/pptx/tests/doc_properties_kept.rs`. Scores unchanged |
| 2026-11-27 | minor | D0628: closed two fixed gaps. Close and Ctrl+W ask before closing a presentation with unsaved changes (#60, closed 2026-11-06; `crates/ui-egui/src/app/files.rs`, tests in `crates/ui-egui/src/backstage/tests.rs`). Media playback options (trim, fades, bookmarks, volume, mute, autoplay, loop, rewind, play across slides, hide while not playing, full screen) round-trip, checked on 14 real media decks; only a fractional-ms `p14:trim` is rounded (fixed here; issue #74 still open upstream). Stability row now 4–8 h; ranked rows renumbered to 13. Scores unchanged |
| 2026-11-27 | minor | D0627: the installed-font scan catalogs each variable font's named instances (other than Regular, Italic, Bold, Bold Italic) under their Windows family ("Ubuntu Sans Medium"), so such a name finds the instance on its first lookup instead of Calibri's stand-in; names some file already uses resolve as before. Tests `crates/fonts/tests/variable_system_instances.rs`. Scores unchanged |
| 2026-11-27 | trivial | SVG pictures (`asvg:svgBlip`) and SVG-only pictures survive .pptx open + save; rendering them is still open |
| 2026-11-27 | trivial | D0625: a 3-D model PowerPoint 365 writes as a graphic frame (`am3d:model3d`) opens as one model shape and saves back with its `.glb`, camera, rotation, lights and rendered view kept, at its current frame, with the poster picture as fallback. Test `crates/pptx/tests/it/model3d_frame.rs`. Scores unchanged |
| 2026-11-24 | trivial | D0617: Wingdings codes 0x42 (0.793 em), 0x43/0x44 thumbs (0.674 em) and arrows 0xE9/0xEA (0.891 em) advance by Wingdings' own widths when the font is absent; a run whose Latin font is an absent Wingdings (no `a:sym`) maps its private-use codes like an `a:sym` run. Tests `crates/text/src/tests_wingdings_hand_advances.rs`. Scores unchanged |
| 2026-11-24 | trivial | D0613: a chart title whose runs differ in weight, slant or size (`c:title/c:tx/c:rich`) keeps each run's own style: each paragraph is drawn as one centred line of its runs, a smaller second paragraph as a smaller line; read and written back (`Chart::title_runs`). A mixed line wider than the chart falls back to the single-style title. Scores unchanged |
| 2026-11-24 | trivial | D0610: a chart title is drawn in its own text colour (its first run, else its paragraph defaults, else its `c:txPr`), not the axes' or the chart's; read and written |
| 2026-11-24 | trivial | D0609: automatically slanted category labels that would crowd a small column chart's plot are cut to a prefix plus "…" and the plot keeps PowerPoint's height (tuned on two PowerPoint-measured charts; tests `crates/render/src/tests_chart_cat_label_ellipsis.rs`). Scores unchanged |
| 2026-11-23 | trivial | D0604: a legend with its own `c:txPr` size is drawn and laid out at it (the axes keep theirs); scatter and bubble data labels show the series name, X value and Y value their parts ask for ("82, 8.5"); an italic chart title (`i` on its first run or paragraph defaults) is drawn italic. Legend size and title italic are read and written. Scores unchanged |
| 2026-11-23 | trivial | D0603: a combo bar + line legend starts every row's text 0.02 x the legend size after the shared key slot (was 0.25-0.3 x), so bar and line rows align and the legend is ~5 pt narrower, as PowerPoint's PDF export shows; bar-only, pie and pure line legends unchanged. Scores unchanged |
| 2026-11-23 | trivial | D0600: a chart style 17-24 markers-only scatter legend key with no `c:size` is drawn as the plot marker (size 10, the style's intense gradient), as PowerPoint's PDF export shows (10.4 pt, was 7.9 pt flat); explicit sizes and other styles unchanged. Scores unchanged |
| 2026-11-23 | trivial | D0598: date category axes draw tick marks every major unit (the labels' step) instead of every base unit; text axes unchanged. Tests `crates/render/tests/chart_date_axis_ticks.rs`. Scores unchanged. |
| 2026-11-23 | minor | D0597: outside-end value labels on 2-D clustered bars and columns sit 0.215 em further from the bar end (2 pt + 0.215 em), matching PowerPoint's PDF export at 18 pt: bar gap to label ink 6.7 - 7.0 pt (was ~3), column top to digit ink ~9.3 pt (was 5.2). Stacked, 3-D and line labels unchanged. |
| 2026-11-22 | minor | D0593: scatter and bubble data labels draw, placed by `c:dLblPos` and per-point `c:dLbl` (position, delete); both are read and written. Tests `crates/render/tests/chart_scatter_data_labels.rs`, `crates/pptx/src/read/chart_label_pos_tests.rs`. Scores unchanged. |
| 2026-11-22 | minor | D0590: EMF/WMF shapes drawn with R2_XORPEN, a solid black R2_COPYPEN mask, then the same shapes XORed again draw as those shapes clipped to the mask (a new `Item::Clipped`, raster and PDF), not a black shape; a lone XOR pair or a mask without a second XOR run draws as before. Tests `crates/metafile/src/tests_wmf_xor_mask.rs`, `crates/render/src/tests_metafile_xor_mask.rs`. |
| 2026-11-22 | trivial | Charts with no series draw only the chart area's fill, outline and an explicit title (no axes, gridlines or legend), as PowerPoint exports them; histogram, Pareto and box & whisker views follow the view drawn. Model and round-trip unchanged |
| 2026-11-20 | minor | D0555: `.ppt` texture and picture fills on shapes keep `fillOpacity` ([MS-ODRAW] 0x0182) as `PictureFill.alpha`; backgrounds remain unchanged. Tests `crates/ppt/src/tests_fill_picture_opacity.rs`. Scores unchanged. |
| 2026-11-20 | minor | D0554: missing Lucida Handwriting, Lucida Calligraphy, Brush Script MT/Std, Script MT Bold and Mistral draw in an italic stand-in on every fallback path, as PowerPoint embeds them as italic faces; Script MT Bold stays bold, the width-based family choice is unchanged, other Lucida families stay upright. Tests `crates/fonts/tests/script_families_italic.rs`. Scores unchanged. |
| 2026-11-20 | minor | D0553: missing measured-width families requested in Bold Italic select a bold italic stand-in; measured advances and Regular, Bold and Italic choices are unchanged. Scores unchanged. |
| 2026-11-20 | minor | D0549: metafile LOGFONT widths for Arial and Times New Roman substitutes use the legacy weighted average of lowercase Latin and space advances; Courier New remains unchanged. Tests `crates/render/src/tests_metafile_lfwidth_avg.rs`. Scores unchanged. |
| 2026-11-19 | minor | D0548: mirrored focus on diagonal `.ppt` shaded fills swaps the edge and centre colours, matching PowerPoint. |
| 2026-11-19 | minor | D0545: `.ppt` import takes the final hardening from storytold/deckcraft#1137: an object listed again is converted once, formatting runs are found by binary search, decoded pictures share a 2 GiB budget, a damaged Current User or broken edit chain is recovered from the edits in the stream, and slides whose objects are missing are reported as lost (`import_checked`), as damaged `.pptx` slides are. Tests `crates/ppt/src/tests_upstream_1137.rs`. Scores unchanged. |
| 2026-11-16 | minor | D0543: a single-spaced line that mixes fonts (Arial + Courier New) is 1.2 x its largest size tall, as PowerPoint spaces it, not the larger ascent plus the larger descent of different faces. Scores unchanged. |
| 2026-11-16 | minor | D0538: measured width tables now cover more punctuation, digits and accented letters: 672 additional advances in 52 style tables, measured from PowerPoint PDF exports of 140 decks. Scores unchanged. |
| 2026-11-16 | minor | D0539: measured Rockwell bold, Agency FB, Brush Script MT and Script MT Bold advances from PowerPoint PDF exports. Scores unchanged. |
| 2026-11-16 | minor | D0537: charts honour an edge-mode manual plot-area layout (from storytold/deckcraft#1523); factor mode stays automatic |
| 2026-11-16 | minor | D0535: a 3-D pie's automatic right legend and the pie's box measured against PowerPoint |
| 2026-11-16 | minor | D0534: an automatically placed chart title is drawn 0.135 x its size lower in its band (2.5 pt at 18 pt), matching the ink of PowerPoint's PDF export on Calibri column and line charts; the plot, legend and bands below it do not move. Measured at 18 and 18.62 pt only. Scores unchanged. |
| 2026-11-16 | trivial | D0533: a bottom or top legend's space between entries follows PowerPoint's measured gap (grows with mean text width and entry count, capped at six); was 0.6 x the text size, 3-4 pt short per entry; the first entry keeps its place (the row is centred with the old spacing). Side legends unchanged. Scores unchanged. |
| 2026-11-15 | minor | D0525: flat (2-D) charts place their text from the ascent+descent box (no line gap), so value labels, category labels, legend entries and titles sit ~1 pt higher at 18 pt; a left or right legend centres its entries without the spacing after the last one. Against PowerPoint's PDF export (648 x 356.4 pt column chart, 18 pt Calibri): legend key top 145.43 pt (PowerPoint 145.68, was 143.25), value label centre 0.38 pt below its gridline (0.61, was 1.38), category label top 14.88 pt below the axis (15.31, was 15.88). 3-D and chartex charts unchanged. Scores unchanged. |
| 2026-11-15 | minor | D0522: WMF META_INTERSECTCLIPRECT is parsed but not applied, matching PowerPoint measured on real decks. EMF clipping is unchanged. Scores unchanged. |
| 2026-11-15 | trivial | D0519: a light rig's `a:rot rev` revolves its lights about the view axis (clockwise, like `dir`). Scores unchanged. |
| 2026-11-15 | minor | D0514: perspective 3-D vertical value axes choose automatic units from the projected axis length with 1.6 label-size spacing; right-angle axes, horizontal bars and explicit bounds and units retain their behavior. Scores unchanged. |
| 2026-11-15 | minor | D0513: 3-D charts preserve hidden series-axis labels through PPTX saves and omit their text and reserved width when rendering. Axis lines and ticks stay unchanged. Scores unchanged. |
| 2026-11-15 | minor | D0512: missing Impact prefers installed Anton for its heavy condensed design; measured advances and fallback substitutes (Arial Black included) stay unchanged. Scores unchanged. Tests `crates/fonts/tests/impact_look_alike.rs`; text formatting remains P. |
| 2026-11-15 | minor | D0511: SmartArt laid out from the outline with a stored 3-D quick style (a style label whose `dgm:sp3d` has a top bevel) draws each node from the label the layout names (`node1`/`asst0` in organization charts, else `node0`): the theme fill, line and effect styles it references in the node colour, the label's own scene and bevel as DrawingML 3-D, and the theme effect style's shadow with them. No stored part and flat quick styles unchanged. Tests `crates/engine/tests/smartart_stored_3d_quick_style.rs`, `smartart_stored_3d_effect_style.rs`. Scores unchanged. |
| 2026-11-15 | minor | D0509: missing Palatino Linotype, Palatino and Book Antiqua prefer installed Domitian for their design; measured advances and fallback substitutes stay unchanged. Scores unchanged. Tests `crates/fonts/tests/palatino_look_alike.rs`; text formatting remains P. |
| 2026-11-15 | minor | D0508: `.ppt` picture fill size type 8 preserves aspect ratio while covering the shape, placed by inherited fill origins; other size types retain stretch. Scores unchanged. |
| 2026-11-15 | minor | D0506: shape reflections start at `stA` opacity (no extra 0.6 damping), fade to `endA` at `endPos` and stop there, and mirror the shape's outline, connector/line geometry and text as well as its fill; pictures unchanged. Tests `crates/engine/tests/shape_reflection_parity.rs`. Scores unchanged. |
| 2026-11-15 | minor | D0505: ArialMT and TimesNewRomanPSMT and their listed bold/italic PostScript names resolve to Arial and Times New Roman, preserving run styles; other names remain unmapped. Scores unchanged. |
| 2026-11-15 | minor | D0504: missing Monotype Corsiva draws italic in every style, preferring EB Garamond when installed; measured widths and other families are unchanged. Scores unchanged. |
| 2026-11-15 | minor | D0503: Organization Chart nodes whose `dgm:hierBranch` is `std` (an empty element) lay their children in a row, parent centred over them, and a width-limited chart spreads its rows like PowerPoint; `init` or no branch style keeps the hanging column. Scores unchanged. |
| 2026-11-14 | minor | D0496: Organization Chart boxes include half the 2 pt outline on each side of the measured fill; gaps preserve centre pitches, connectors end at shape edges, and node words are fitted inside the outline. Scores unchanged. |
| 2026-11-14 | minor | D0495: Batang uses PowerPoint-measured advance widths for regular and bold text and a closest-width serif stand-in when missing. Unmeasured characters retain ratio fallback; scores unchanged. |
| 2026-11-14 | minor | D0494: 3-D column/bar axis labels at PowerPoint's measured distances; a right legend beside a depth axis ends at the 2-D margin. Scores unchanged. |
| 2026-11-14 | minor | D0493: `.ppt` one-UID PICT blips (`0x542`) draw an opaque white box with a black hairline; two-UID blips (`0x543`) retain their contents. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0492: `.ppt` mirrored gradients use smoothstep in gamma-2.2 light when fillShadeType has sigma and bit 3 set, or is absent; explicit sigma without bit 3 retains sRGB blending. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0491: `.ppt` PICT QuickTime JPEGs too draw an opaque white box with a black hairline, like PowerPoint. Legacy import scores unchanged. |
| 2026-11-14 | minor | D0489: `.ppt` PICTs with non-JPEG QuickTime images draw an opaque white box with a black cosmetic hairline instead of fallback text. QuickTime JPEGs remain JPEGs; legacy import scores unchanged. |
| 2026-11-14 | minor | D0488: `.ppt` slides use their own main or title master’s literal footer and fixed-date text; a title master with only a footer field leaves the FooterAtom text, empty when absent. Scores unchanged. |
| 2026-11-14 | minor | D0501: missing Comic Sans MS and Garamond draw in their open look-alikes Comic Relief and EB Garamond when installed; otherwise unchanged. Scores unchanged. |
| 2026-11-14 | minor | D0486: Marlett size-grip codes 0x70/U+F070 use U+25E2; mapped fallback runs and bullets retain a one-em advance. Scores unchanged. |
| 2026-11-14 | minor | D0483: missing Tahoma draws as DejaVu Sans condensed to Tahoma's widths (0.88 regular, 0.89 bold), the narrow sibling of its Verdana stand-in; Liberation Sans remains the stand-in without DejaVu Sans. Scores unchanged. |
| 2026-11-14 | minor | D0484: a `.ppt` saved by PowerPoint 2007 or later takes its master text kerning from the `RoundTripOArtTextStyles12Atom` text styles, so title and body levels without `kern` draw unkerned as in PowerPoint; decks without the record keep the 12 pt default. Tests `crates/ppt/src/tests_kerning_roundtrip12.rs`. Scores unchanged. |
| 2026-11-14 | minor | D0482: `.ppt` text boxes use 0.1 in horizontal and 0.05 in vertical inset defaults when neither the shape nor its master stores a value; rectangles retain drawing defaults. Top/bottom follow the same rule for consistency and remain unverified against renders. Scores unchanged. |
| 2026-11-14 | minor | D0481: `.ppt` placeholders skip the automatic bullet hang and keep resolved margins and indents; plain text boxes retain their automatic hang. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0480: missing Calisto MT, Bell MT, Perpetua and Lucida Bright use Merriweather or Liberation Serif; no measured widths added. Scores unchanged. |
| 2026-11-14 | minor | D0479: SmartArt node text insets follow each side of the file’s layout constraints; older organization charts without margin constraints retain body defaults. Scores unchanged. |
| 2026-11-14 | minor | D0470: horizontal value axes (horizontal bar charts, scatter x axes without bubbles) allow one automatic interval per 3.0 label heights, so a scatter x axis over 0.7..2.6 draws 0..3 by 1 and a bar axis over 2.5..4.3 draws 0..5 by 1, as PowerPoint does. Scores unchanged. |
| 2026-11-14 | trivial | D0467: filled-series legend keys are 0.5493 x the legend text size (9.89 pt at 18 pt, was 12.6) and the text starts 0.25 x the size after them (was 0.3); layout uses the same widths, and beside a side legend with square keys the plot keeps its PowerPoint-fitted edge (the gap takes the 0.2 x size the slot lost). Line, marker and bubble keys unchanged. Scores unchanged. |
| 2026-11-14 | minor | D0460: kerned Tahoma, Verdana, Century Gothic and Trebuchet MS runs use measured PowerPoint PDF pair adjustments, including Trebuchet MS bold; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-14 | minor | D0457: kerned Garamond regular and bold runs use measured PowerPoint PDF pair adjustments; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-13 | trivial | D0430: SmartArt connectors laid out from the outline carry a shape style: line width and dash from the quick style's `a:lnRef@idx` into the theme's line styles, colour from the colour definition's `dgm:linClrLst` (default accent 1 shaded 60%). Tests `crates/engine/tests/smartart_connector_style.rs`. Scores unchanged |
| 2026-11-13 | minor | D0424: scatter charts with automatic layout (`c:plotArea/c:layout` empty) use the measured automatic layout instead of a 4 % inset, and a legend key that is a marker without its line is centred in the 23 pt line-key slot with the text right after it. With the body font PowerPoint used, the value axis, markers and right-legend key land within 2 pt of its PDF export (axis 32.0 pt was 46.0; key 420.8 pt, PowerPoint 422.5, was 383.5). Column, bar and line charts unchanged; scores unchanged |
| 2026-11-13 | trivial | D0418: 3-D column and bar charts shade bar tops darker than the front (×0.75) and sides darker still (×0.635), as measured in PowerPoint's export; tops were lighter. Scores unchanged |
| 2026-11-13 | trivial | D0405: a hyphen-minus between two digits allows a break after it, so `1998-1999` wraps as `1998-` / `1999` and `281-483-0304` as `281-` / `483-0304`, as in PowerPoint's PDFs (65 decks), where UAX #14 LB25 keeps `-1` together; D0408 extends this to a letter before the hyphen (`CP-` / `526,555`, `NASA-STD-` / `8719.8`; 32 decks). Tests `crates/text/src/tests_digit_hyphen_digit_break.rs`. Scores unchanged. |
| 2026-11-12 | minor | D0371: a hanging indent's `marL` (`indent` < 0, `marL` > 0) is an implicit left tab stop, so the first tab on the first line of `1.\tText` lands at `marL` and later tabs at the next stops, as PowerPoint lays them out, instead of jumping to the next default stop; an explicit stop within 0.5 pt of `marL` is not duplicated. Tests `crates/text/src/tests_hanging_indent_tab.rs`. Scores unchanged. |
| 2026-11-12 | trivial | D0363: a hyphen-minus after a space and before a digit allows a break after it, so `9/1/87 -7/4/94` wraps as `9/1/87 -` / `7/4/94` as in PowerPoint's PDF, where UAX #14 LB25 keeps `-7` together; the break at the space stays. Tests `crates/text/src/tests_hyphen_digit_break.rs`. Scores unchanged. |
| 2026-11-12 | trivial | D0356: a missing Arial Narrow draws as Liberation Sans condensed to 82 % in x (render and PDF), as PowerPoint draws narrow Arial, instead of in Carlito's shapes. Line breaks unchanged. Scores unchanged. |
| 2026-11-12 | minor | D0357: line breaking decides fit on the sum of glyph advances each rounded to the nearest 1/8 pt (PowerPoint's 1/576-inch layout unit), plus the 1/16 pt slack, as measured on PowerPoint's PDF export: "Interns are useful computer savvy individuals." in 30 pt Arial (606.958 pt exact, 606.125 pt rounded) stays on one 606.6 pt line instead of wrapping its last word. Glyph positions, widths and alignment keep exact advances. Tests `crates/text/src/tests_fit_576.rs`. Scores unchanged. |
| 2026-11-12 | trivial | D0351: a missing family named for a heavy weight (Arial Rounded MT Bold, Britannic Bold, Copperplate Gothic Bold, Rockwell Extra Bold…) draws in its stand-in's bold face in every style, as PowerPoint draws it bold, not regular. Scores unchanged. |
| 2026-11-12 | minor | D0358: a line whose text is all superscript or subscript is as tall as its drawn size (24 pt at -25 % spaces 19.2 pt, as plain 16 pt), and underlines and strikethroughs follow the shifted, smaller glyphs instead of crossing them at the unshifted baseline, as measured on PowerPoint's PDF export. Lines mixing full-size text keep the full-size height. Tests `crates/text/src/tests_subscript_line_height.rs`. Scores unchanged. |
| 2026-11-12 | minor | D0344: vector PDF export writes tiled picture fills (`a:blipFill` + `a:tile`) as one PDF tiling pattern over the picture embedded once (mirrored tiles in a 2-tile cell), as PowerPoint's PDF does, instead of one image per tile or, past 4000 tiles, a raster of the whole fill. Tests `crates/pdf/src/tests_vector_tile.rs`. Scores unchanged. |
| 2026-11-12 | minor | D0339: an inner shadow over a see-through fill (alpha `a`) is one layer at `a` times the blurred inverse coverage (1 outside the outline, `1 - a` inside), as measured on PowerPoint's PDF export (edge `a(1 - a/2)`, plateau `a(1 - a)`); edges were drawn at full strength before. Opaque fills unchanged; gradients use the mean stop alpha. Tests `crates/render/tests/inner_shadow_see_through.rs`. Scores unchanged. |
| 2026-11-12 | minor | D0336: vector PDF export keeps the fill and outline of a shape with an inner shadow (alone or with an outer shadow/glow) vector; the inner shadow alone is a local picture drawn between the fill and the outline, as in PowerPoint's own PDF. Pictures with an inner shadow, soft edge, reflection, fill overlay and bevel/3-D still rasterize the whole shape. Tests `crates/pdf/src/tests_vector_inner_shadow.rs`. Scores unchanged. |
| 2026-11-12 | minor | D0334: vector PDF export writes rectangle path gradients (`a:path path="rect"`) as up to four axial shadings meeting at the focus rectangle instead of a local raster; the D0291 row now lists only outline ("shape") path gradients among what rasterizes. Scores unchanged. |
| 2026-11-12 | minor | D0332: vector PDF export keeps the fill, outline and text of a shape whose only blur effects are an outer shadow and/or glow as vectors; only the blurred effect is a local picture, placed behind the shape. Inner shadow, soft edge, reflection, fill overlay and bevel/3-D still rasterize the whole shape; the D0291 row says so. Scores unchanged. |
| 2026-11-11 | trivial | D0325: Verdana without the font draws in DejaVu Sans (closest widths, ~1.1 %) where installed, instead of narrower Inter. Scores unchanged. |
| 2026-11-11 | minor | D0306: vector PDF export writes shape and chart pattern fills (`a:pattFill`) as PDF tiling patterns instead of a local raster; the D0291 row no longer lists them among what rasterizes. Scores unchanged. |
| 2026-11-11 | minor | D0299: Arial Black without the font draws in its stand-in's black (900) weight, as heavy as PowerPoint draws it, not the stand-in's regular face; PDF export embeds a variable font's instance (Montserrat Black) under its own name instead of the default Thin instance. Scores unchanged. |
| 2026-11-11 | minor | D0294: `.ppt` import reads title, author and the other document properties from `\u{5}SummaryInformation` / `\u{5}DocumentSummaryInformation`, so exported PDFs and saved `.pptx` carry them as PowerPoint's do. Scores unchanged. |
| 2026-11-11 | minor | D0291: closed "PDF export rasterizes slide artwork" (upstream #1470): slides export as vector paths, real text in embedded font subsets and embedded pictures; only blur effects, fill overlays, outline ("shape") path gradients, colour emoji and metafile pictures rasterize, per element (pattern fills did until D0306, rectangle path gradients until D0334; since D0332 a shape with only an outer shadow and/or glow keeps its fill and outline vector and only the blurred effect is a picture; since D0336 an inner shadow is a picture alone between the vector fill and outline). `vector: false` keeps the whole-slide raster |
| 2026-11-11 | minor | D0282: `.ppt` PICT pictures drawn with QuickDraw vector opcodes import as EMF (bitmaps among them as `EMR_STRETCHDIBITS`); the vector-only PICT part of the `.ppt` entry closes. Scores unchanged. |
| 2026-11-11 | trivial | D0275: Wingdings 0x76 (four-diamond ❖) bullets draw four separate diamonds, each 0.405 of the ornament box, with a cross-shaped gap 0.19 of the box between them, as PowerPoint's PDF export shows, instead of four half-box diamonds meeting at the centre. Tests `crates/text/src/tests_diamond_gap.rs`. Scores unchanged |
| 2026-11-10 | minor | D0273: Save As, Change File Type and Export list .pptm, .potx, .potm, .ppsx and .ppsm after .pptx. Scores unchanged. |
| 2026-11-10 | minor | D0267: picture bullets (`Bullet::Picture`, from `.pptx` `a:buBlip` and `.ppt` `bulletBlipRef`) are drawn on screen, in thumbnails and in exports: 0.6875 of the bullet size tall, at the bullet's position (mirrored for right-to-left paragraphs), the bottom 0.055 of the bullet size below the first baseline, the width following the picture's aspect ratio and the text still at the margin, as measured in PowerPoint's PDF export. Missing or undecodable pictures draw nothing. Tests `crates/text/src/tests_picture_bullet.rs`, `crates/render/src/tests_picture_bullet.rs`. Scores unchanged |
| 2026-11-10 | minor | D0259: rotated text (`vert`, `eaVert`, `vert270`…) keeps the `bodyPr` insets on the shape's own sides, as PowerPoint draws it: `tIns`/`bIns` shorten a turned line and `lIns`/`rIns` sit across it, so a rotated axis label that fits stays on one line. Table cells now rely on the text engine for this. Scores unchanged. |
| 2026-11-10 | trivial | D0258: Wingdings 0x76 (four-diamond ❖) bullets, when the font is not installed, draw as four diamonds in an ink box 0.718 x 0.722 em of the bullet size, 0.088 em right of the bullet origin with its bottom on the baseline, as PowerPoint's PDF exports show, instead of the larger fallback glyph hanging below the baseline. Scores unchanged |
| 2026-11-10 | minor | D0253: `.ppt` placeholder text stored in the slide list (`OutlineTextRefAtom`) keeps the shape's own `TextRulerAtom` ([MS-PPT] 2.9.42) margins, indents, default tab and tab stops, so bullet levels sit where PowerPoint draws them instead of at the master's text style margins. Tests `crates/ppt/src/tests_outline_ruler.rs`. Scores unchanged |
| 2026-11-10 | trivial | D0257: a closing (or ASCII) quote followed by spaces no longer glues the next opening bracket to it, so `“Resiliency”   (Nassif: 3246A)` wraps at the `(` as in PowerPoint (UAX #14 15.1 LB15a/b), not mid-word. Scores unchanged. |
| 2026-11-10 | minor | D0244: Arial Unicode MS without the font draws in the Arial stand-in (Liberation Sans), as PowerPoint draws it in Arial. Scores unchanged. |
| 2026-11-10 | trivial | D0250: centred lines are centred on their width without trailing spaces (before a line break or at the paragraph end), as PowerPoint's PDF exports show; no-break spaces and tabs still count, right-to-left centred lines are centred on their visible text too (their trailing spaces sit at the visual left), and left, right and justified lines are unchanged. Tests `crates/text/src/tests_center_trailing_space.rs` and `rtl_centred_line_is_centred_on_its_visible_text`. Scores unchanged |
| 2026-11-10 | trivial | D0238: Wingdings bullets 0x74, 0x75, 0xE0, 0xE8, 0xAC, 0x6F and 0x70, when the font is not installed, draw as the diamonds, arrows, six-pointed star and hollow squares PowerPoint's PDF exports show (⧫ ◆ → ➔ ✶ □), not round dots. Scores unchanged |
| 2026-11-09 | minor | D0232: password-protected `.ppt` files (RC4 CryptoAPI, [MS-PPT] 2.3.7, [MS-OFFCRYPTO] 2.3.5) open with their password through `file.open {password}` and `deckcraft-cli --password`; a wrong password says so, other encryptions are still refused. No password prompt in the app yet. Scores unchanged. |
| 2026-11-09 | trivial | D0226: `.ppt` array properties (freeform vertices, segments, connection sites, handles, guides) whose FOPT length leaves out the 6-byte array header are read whole, so old masters keep their freeform frame and bevel lines. Scores unchanged |
| 2026-11-09 | minor | D0207: `.ppt` slide placeholders keep their master placeholder's text anchor; `AnchorText` comes from the shape or its `hspMaster`, not the drawing defaults, so bulleted bodies are top-anchored as PowerPoint draws them. Scores unchanged. |
| 2026-11-09 | minor | D0224: missing families with measured PowerPoint widths draw in the closest-width stand-in instead of Carlito. Scores unchanged. |
| 2026-11-09 | minor | D0209: `.ppt` shapes and text boxes without their own (or master shape's) wrap mode wrap their text, ignoring the drawing defaults' `msowrapNone`. Tests `crates/ppt/src/tests_default_wrap.rs`. Scores unchanged. |
| 2026-11-09 | minor | D0200: `.ppt` timing-tree effects retain rotation degrees, scale factors and RGB dim after-effects; hide retains precedence. Legacy import remains partial; scores unchanged. |
| 2026-11-08 | minor | D0199: .ppt date fields keep their format: explicit text date indices and generic dates using the effective slide header/footer settings. Scores unchanged. |
| 2026-11-08 | minor | D0196: legacy `.ppt` motion-path animations retain their path text and timing, including after saving to `.pptx`. Scores unchanged. |
| 2026-11-08 | minor | D0195: `.ppt` placeholders default to wrapping while retaining their own and master wrap modes; other drawing defaults still apply. Scores unchanged. |
| 2026-11-08 | minor | D0193: `.ppt` text keeps its hard black shadow, including master text styles. Scores unchanged. |
| 2026-11-08 | minor | D0189: `.ppt` notes master and handout master are read (placeholders, background, colours); listed as read in the legacy `.ppt` entry. Scores unchanged. |
| 2026-11-08 | minor | D0188: `.ppt` builds keep their sound from `AnimationInfoAtom`, resolved through the document sound collection; unknown or absent sounds leave the build silent. Scores unchanged. |
| 2026-11-08 | minor | D0186: `.ppt` Set Up Slide Show reads explicit RGB and first-main-master scheme pen colours; undefined indices keep the default. Scores unchanged. |
| 2026-11-08 | minor | D0183: `.ppt` pictures keep Grayscale, Black and White and Set Transparent Color (`fPictureGray`, `fPictureBiLevel`, `pictureTransparent`); listed as read in the legacy `.ppt` entry. Scores unchanged. |
| 2026-11-11 | minor | D0292: Georgia, Garamond, Book Antiqua and Palatino Linotype without the fonts draw in Merriweather or Liberation Serif (the closer by width), not Inter or Liberation Sans. Scores unchanged. |
| 2026-11-11 | minor | D0290: Century Schoolbook, Bookman Old Style and other measured serif families without the fonts draw in Merriweather or Liberation Serif (the closer by width), not a sans face. Scores unchanged. |
| 2026-11-09 | minor | D0222: Palatino Linotype, Bookman Old Style, Monotype Corsiva and Microsoft Sans Serif without the fonts lay out with PowerPoint's measured advance widths. Scores unchanged. |
| 2026-11-09 | minor | D0218: Verdana without the font lays out with PowerPoint's measured advance widths. Scores unchanged. |
| 2026-11-09 | minor | D0219: Arial Black without the font lays out with PowerPoint's measured advance widths (one table for every style). Scores unchanged. |
| 2026-11-09 | minor | D0220: Tahoma and Arial Narrow without the fonts lay out with PowerPoint's measured advance widths. Scores unchanged. |
| 2026-11-09 | minor | D0210: Comic Sans MS without the font lays out with PowerPoint's measured advance widths; new entry for the measured-width approach to missing Windows core fonts. Scores unchanged. |
| 2026-11-08 | minor | D0174: legacy `.ppt` linked movies and sounds import as linked media clips, retaining poster frames and playback flags. Scores unchanged. |
| 2026-11-08 | minor | D0178: legacy `.ppt` entrance, emphasis and exit effects are read from the PowerPoint 2002+ timing tree; the entry now lists its motion paths, media commands and emphasis amounts as left out. Scores unchanged. |
| 2026-11-08 | minor | D0175: legacy `.ppt` slides and notes pages show their footer row, including per-slide overrides and automatic date formats. Scores unchanged. |
| 2026-11-07 | minor | D0170: `.ppt` custom shows and Set Up Slide Show options are read (`NamedShowsContainer`, `SlideShowDocInfoAtom`); listed as read in the entry. |
| 2026-11-07 | minor | D0171: `.ppt` embedded sounds become media and transitions and actions keep their sound and loop; sounds dropped from the legacy `.ppt` entry. Scores unchanged. |
| 2026-11-07 | minor | D0169: `.ppt` text hyperlinks are read onto their runs (click and hover); the legacy `.ppt` entry drops them. Scores unchanged. |
| 2026-11-08 | minor | D0180: legacy `.ppt` PICT pictures show their bitmaps and QuickTime JPEGs; vector-only PICTs remain in the entry. Scores unchanged. |
| 2026-11-07 | minor | D0166: legacy `.ppt` header and footer settings are read from the document's `SlideHeadersFootersContainer`; the automatic date format and per-slide overrides are not. Scores unchanged. |
| 2026-11-08 | minor | D0173: `.ppt` WordArt imports with its words, font, size, styles and preset warp; the legacy `.ppt` entry lists only warp adjust values as left out. Scores unchanged. |
| 2026-11-07 | minor | D0165: `.ppt` shapes keep their build animations (effect, direction, on click / after previous with delay, order, by paragraph, hide after); the legacy `.ppt` entry now lists extended timing, build sounds, dim colours and chart element builds as left out. Scores unchanged. |
| 2026-11-07 | minor | D0163: `.ppt` shapes keep their click and hover actions (hyperlinks, slide jumps, programs, macros, custom shows, media) from [MS-PPT] InteractiveInfo and ExObjList records; the legacy `.ppt` entry drops them. Scores unchanged. |
| 2026-11-07 | minor | D0162: `.ppt` slide transitions, speeds and advance timing are read (`SlideShowSlideInfoAtom`); transitions dropped from the entry. |
| 2026-11-06 | trivial | D0155: waterfall connector lines are drawn unless the file sets `cx:visibility@connectorLines="0"`, in `tx1` lumMod 15% lumOff 85% (D9D9D9) at 0.75 pt, and the flag is written back. Scores unchanged. |
| 2026-11-06 | minor | D0153: legacy `.ppt`/`.pot`/`.pps` import landed (upstream #1137); the entry now lists what it leaves out; checklist row M → P. |
| 2026-11-07 | minor | D0164: `.ppt` tables open as tables (rows, columns, merges, fills, borders); removed from the legacy `.ppt` entry, estimate 10–18 h → 9–16 h. |
| 2026-11-07 | minor | D0152: a rebuilt `chartEx` part keeps its theme override and its style part's title weight together; a title that sets `b="0"` stays regular over a bold style part. Scores unchanged. |
| 2026-11-06 | minor | D0152: an Office 2016 chart's title with no weight of its own is regular, as PowerPoint draws it, unless the style part sets `b`. Scores unchanged. |
| 2026-11-06 | minor | D0158: clustered horizontal bar charts place each category's series bottom-up (Series 1 nearest the axis origin) and list them in reverse in a side legend, as PowerPoint does. Scores unchanged. |
| 2026-11-06 | minor | D0140: Save/Save As keep .pptm/.potm/.ppsm macro-enabled, with their VBA project. Save As file-type list remains pending; scores unchanged. |
| 2026-11-06 | trivial | D0145: text in a preset whose text rectangle has no width between its insets (a thick `frame`) is set on one line per paragraph, centred on the rect, as PowerPoint draws it, instead of one letter per line. Scores unchanged |
| 2026-11-06 | trivial | D0146: Wingdings 0x6E bullets, when the font is not installed, draw as filled squares 0.573 em across standing on the baseline, as PowerPoint's PDF exports show, not the larger fallback-font square. Scores unchanged |
| 2026-11-06 | minor | D0157: table cells with vertical text (`vert`, `vert270`, `eaVert`, `mongolianVert`) keep marL/marR/marT/marB on the cell's physical sides; a horizontal-text cell spanning rows grows the last spanned row until its text fits, as PowerPoint's PDF exports show. Scores unchanged |
| 2026-11-06 | minor | D0147: scatter and bubble series with absent or non-numeric X cells use positions 1..n on a value axis; scatter X axes leave headroom (1..4 gives 0..5 by 1). Numeric strings and empty numeric cells are preserved; scores unchanged |
| 2026-11-06 | minor | D0148: 3-D column and bar primary value axes omit automatic headroom; data maxima 5 and 90 end at 5 and 90. File bounds and units still win; chart scores unchanged. |
| 2026-11-06 | trivial | D0150: Wingdings 0x6C (round) bullets, when the font is not installed, draw as a filled disc 0.566 em of the bullet size across, its centre 0.375 em above the baseline, as PowerPoint's PDF exports show, instead of a smaller look-alike glyph. Scores unchanged |
| 2026-11-06 | trivial | D0141: Wingdings 0xA8 and Wingdings 2 0xA4 bullets, when the font is not installed, draw as square frames standing on the baseline (0.718 em across with a 0.072 em stroke; 0.728 em across with a 0.192 em frame), as PowerPoint's PDF exports show. Scores unchanged |
| 2026-11-06 | minor | D0144: consecutive lumMod/lumOff steps retain unrounded HSL; 21 lighter-theme tint samples match within one RGB level. Scores unchanged. |
| 2026-11-05 | minor | D0139: PPTX library retains opaque VBA projects and exports .pptm/.ppsm/.potm with macro-enabled content types; plain formats omit VBA. Engine/UI macro saves remain pending; scores unchanged. |
| 2026-11-05 | trivial | D0138: substituted Webdings filled circles in metafile previews draw one em across, centred in their advance cell and 0.30 em above the baseline. Scores unchanged. |
| 2026-11-05 | trivial | D0134: hidden category axes (`tickLblPos none`, `delete`) draw no labels and keep `none` on save. Scores unchanged |
| 2026-11-04 | minor | D0129: scRGB and HSL source coordinates and ordered transforms survive PPTX and native saves; RGB edits replace the source kind. Rendering parity is not assessed; scores unchanged. |
| 2026-11-04 | minor | 2-D column, bar, line and area charts with automatic layout get PowerPoint's plot area: small fixed outer padding, a value-label gutter of label width + 0.93 x text size, title, legend and category bands sized from their text. Scores unchanged |
| 2026-11-04 | trivial | D0121: chilly translucentPowder and dkEdge front-face lighting fitted to measured export colours; three-point matte and freezing unchanged. Scores unchanged |
| 2026-11-04 | trivial | D0122: Carlito uses Calibri's measured PowerPoint underline (236/2048 em below baseline, 128/2048 em thick) in every style; other fonts keep their metrics. Scores unchanged |
| 2026-11-04 | minor | D0123: authored field IDs and relationship-free field-local paragraph properties survive native and PPTX saves; missing or invalid IDs use deterministic fallback. XML tests only; rendering and scores unchanged |
| 2026-11-04 | trivial | D0118: Wingdings 0xA8 bullets map to U+25FB hollow squares. Scores unchanged |
| 2026-11-04 | minor | D0119: box and whisker charts below zero use automatic bounds at whole major units (-78..128 gives -100..150 by 50); file-given bounds and positive-data axes are preserved. Scores unchanged |
| 2026-11-04 | trivial | Sunbursts draw siblings largest first and every ring in its top-level branch colour, as PowerPoint does. Scores unchanged |
| 2026-11-03 | minor | D0095: line series honour no-line formatting; marker fills, outlines and per-point overrides read, render and round-trip, including marker-only legend keys. Scores unchanged |
| 2026-11-02 | minor | D0073: series and per-point pie explosion read, drawn and saved; offsets bounded to 0–400%. Scores unchanged |
| 2026-11-02 | trivial | D0077: line-series legend keys centre the series marker on the line, capped at size 7 with the plot outline; layout and plot unchanged. Scores unchanged |
| 2026-11-02 | trivial | D0075: line-series legend keys use 23/18 of the text size and the plot stroke colour and width; square keys unchanged. Scores unchanged |
| 2026-11-02 | minor | D0074: chart marker symbols and automatic per-series markers drawn at their point size; marker size retained on PPTX save. Scores unchanged |
| 2026-11-02 | minor | D0070: 100% stacked line and area charts normalize per category, use percentage axes and retain percentStacked grouping on PPTX save; aggregate scores unchanged |
| 2026-10-26 | trivial | The engine and UI soaks fail if resident memory grows by more than 256 MiB after warm-up (through `memory-stats`: Linux, Windows and macOS; only Linux runs in CI) |
| 2026-11-02 | trivial | Run alternate-language metadata now survives native and PPTX saves; UI and proofing gaps remain; scores unchanged |
| 2026-11-02 | trivial | PPTX reflection geometry is retained through native and PPTX resaves; no rendering parity claim |
| 2026-11-02 | trivial | Reused slide geometry and content scale to the destination; picker thumbnails remain the reuse gap |
| 2026-11-01 | trivial | Workflow-breaking regression: image paste entry: the OS clipboard was off from #1350 to 0.15.0; Linux re-checked, Windows #1414 to re-test |
| 2026-10-31 | trivial | No Fill hit-testing follows resolved fill instead of the presence of a style (#1621); scores unchanged |
| 2026-11-02 | minor | D0060: alternate language (`altLang`) and optional height normalization (`normalizeH`) survive PPTX saves on runs, paragraph defaults and paragraph ends, including false and absence. Rendering, proofing and scores unchanged |
| 2026-11-02 | trivial | D0061: table cell horizontal overflow and centered-anchor attributes survive PPTX and native saves, including absent values and explicit false. Layout and scores unchanged |
| 2026-11-02 | trivial | D0063: slide master placeholder animation switch (`p:sld/@showMasterPhAnim`) survives PPTX and native saves, preserving explicit false, true and absence. Playback and scores unchanged |
| 2026-11-04 | trivial | D0130: notes page master shape and placeholder animation switches (`p:notes/@showMasterSp`, `@showMasterPhAnim`) survive PPTX and native saves, preserving explicit false, true and absence independently of the slide's own switches. Notes rendering, playback and scores unchanged |
| 2026-11-02 | minor | D0064: custom geometry formulas, adjustment handles and arcs retained until geometry edits; resize/rotation retain them. Scores unchanged |
| 2026-11-01 | minor | D0049: layout/master animations kept on PPTX save; timelines with missing shape targets are dropped. Playback and scores unchanged |
| 2026-11-01 | minor | Explicit text effect lists replace inherited effects, including empty lists, and survive PPTX saves; scores unchanged |
| 2026-11-01 | minor | Text, bullet and theme font hints now survive PPTX saves; substitution and rendering gaps remain |
| 2026-11-01 | minor | Shape lock flags survive PPTX and native saves; Size and Position remembers each shape’s aspect setting (D0036). Scores unchanged |
| 2026-11-01 | minor | Theme system colour names and RGB fallbacks survive PPTX save; editing a slot drops only its system name (D0037). Scores unchanged |
| 2026-11-01 | minor | Text animated by word or by letter plays unit by unit in the slide show and preview. Scores unchanged |
| 2026-11-01 | minor | D0040: text iteration (`p:iterate`) preserves word/letter units, delay and direction, including paragraph builds; playback unchanged. Scores unchanged |
| 2026-11-01 | minor | Picture imgLayer effects and opaque HD Photo originals retained on PPTX save; rendering scores unchanged |
| 2026-11-01 | minor | Removed "Copying text and cell ranges": a copied text range carries the media it references, so picture bullets survive pasting into another deck (D0028). Scores unchanged |
| 2026-11-01 | minor | Undo right after an AutoCorrect or AutoFormat change takes back only the change, not the typing (D0029). Scores unchanged |
| 2026-11-01 | minor | Copied table cells retain formatting and paste as a new table or into selected cells without resizing the target grid (D0026). Scores unchanged |
| 2026-11-01 | minor | Title and body-class placeholders stop at master text styles instead of inheriting presentation default italics; other-style and table behavior unchanged. Scores unchanged |
| 2026-11-01 | minor | Scatter charts draw connecting lines with series colour, width and smoothing; marker-only defaults, explicit no-fill lines and hidden markers survive chart rebuilds (D0020). |
| 2026-11-01 | minor | Notes Page and PDF notes pages use each slide’s own header, date, footer, number and extra text shapes; shape graphics remain pending |
| 2026-11-01 | minor | Imported charts without their own gridline, axis or text formatting draw PowerPoint's implicit #868686 lines, value-axis ticks and `tx1` text; the file's own gridline and axis lines are kept. Scores unchanged |
| 2026-10-31 | trivial | Removed the control-server timing-test gap: the refusal bound is half the serial drain cost, allowing load while detecting serialized drains |
| 2026-10-31 | minor | Missing-image pictures keep their kind and formatting, render a black device hairline and save as `p:pic` with an empty `p:blipFill` and no image relationship. Scores unchanged |
| 2026-11-01 | minor | 3-D column and bar charts (`c:bar3DChart`) drawn in 3-D: walls, floor, wall gridlines, box bars with lighter tops and darker sides, `standard` series in depth rows labelled on the right. Cylinders, cones and pyramids draw as boxes; walls and floor take no fill of their own; other 3-D chart types are still flat |
| 2026-11-02 | minor | Vertical value axes without a fixed unit pick PowerPoint's gridline spacing (at most 10 intervals, one per 1.3 label heights); measured on three PowerPoint renders. Scores unchanged |
| 2026-11-02 | minor | 3-D column and bar charts fill the plot area as PowerPoint does (box height fitted to the area, depth rows counted against a category band, PowerPoint's perspective) and draw their category, value and series axis lines with outward tick marks. Scores unchanged |
| 2026-10-31 | minor | Cambria text drawn with Caladea 1.001 is narrower than PowerPoint: font-input gap recorded |
| 2026-10-31 | minor | chart theme override colours drive scheme fills and the default palette; original theme override bytes, relationships and content types survive save, including chart data edits. Scores unchanged |
| 2026-10-31 | trivial | Action settings Run macro, Hyperlink to another presentation's slide, OLE verb and No action round-trip with PowerPoint's attribute values; the show never runs them, and Action Settings shows them read-only |
| 2026-10-31 | minor | preserve layout/master transitions; slides inherit layout then master, with explicit none taking precedence. Scores unchanged |
| 2026-10-30 | minor | Slide-show click targets use each shape’s own animation state; scale and rotation test added |
| 2026-10-28 | trivial | Automatic lists now run independently of Replace text as you type; proofing gap description updated |
| 2026-10-27 | minor | Refreshed against merged PRs: removed the Morph alignment entry (#67 merged 2026-10-14); #77 (animation rewind, PR #83) is fixed, leaving #74 in the round-trip gap; #75 was closed unmerged, so #60 stays open with no fix PR; #53 is closed and the image-paste gap is now Windows #1414; Reuse Slides (#1103) and Compare reject (#850) noted in the smaller rows; the duplicate header line is gone |
| 2026-10-25 | trivial | New entries: copying text and cell ranges (no media, no table), a control-server timing test that may fail under load; Proofing notes that automatic lists follow Replace text as you type and that Backspace puts the typed lead back |
| 2026-10-24 | trivial | AutoFormat starts bulleted and numbered lists as you type (`* `, `-- `, `> `, `1. `, `a) ` and the rest), with an AutoCorrect option to turn it off |
| 2026-10-22 | minor | Animation Pane ▸ Play From starts the preview at the selected effect; gap 10 keeps the effect gallery (7–13 h) |
| 2026-10-24 | trivial | Columns dialog (number and spacing of text columns); dialog count 41 → 42 |
| 2026-10-20 | trivial | Explicit empty chart number-format sections hide their values; blank whole-code General fallback is retained. Synthetic formatter regressions; chart-element scores and readiness estimates unchanged |
| 2026-10-18 | minor | Native chart payloads use referenced ZIP members and share media byte/item limits; old inline sidecars remain readable. Synthetic tests cover multi-megabyte layout, all shape owners, shared budgets, missing/corrupt members and invalid references. Scores and milestone scope unchanged |
| 2026-10-15 | trivial | Native saves retain chart package parts and relationships, including charts in groups; edited chart data still does not export a stale source workbook. Chart editing gaps and scores remain unchanged |
| 2026-10-15 | trivial | PPTX trigger sequences keep later On Click steps instead of converting them to After Previous; mixed starts, independent buttons and paragraph builds have synthetic round-trip regressions |
| 2026-10-16 | trivial | AutoFormat superscripts ordinals (1st, 22nd) as you type, with an AutoCorrect option to turn it off; automatic bulleted lists remain |
| 2026-10-15 | minor | Edit Points: Straight/Curved Segment on a right-clicked segment and Open/Close Path on a point (`shape.segmentType`, `shape.openPath`, `shape.closePath`); left: Delete Segment and Add Point in the menu |
| 2026-10-15 | trivial | Compare: slide-level Reject and Reject All landed; the entry keeps per-object accept and reject and the slide markers |
| 2026-10-14 | trivial | Fixed #718: remote MCP no longer accepts unrelated or buffered stale success; loopback regressions cover invalid envelopes, incomplete and oversized frames |
| 2026-10-14 | minor | Community PR wave folded: one entry each for the soak tests (engine and UI), the PPTX corpus (seven owned corpus files), edit points / text warp / 3-D, proofing (Hunspell spelling, thesaurus, AutoCorrect), the smaller missing rows, dialogs (41 vs ~60; Print and Insert Object left) and pen/trackpad input; ranked rows 3, 4 and 10 de-duplicated (comment threads #70 and the pane timeline are done); the fixed command-palette entry (#79) removed |
| 2026-10-13 | minor | EMF/WMF rectangle clip regions (`INTERSECTCLIPRECT`, `EXCLUDECLIPRECT`, `EXTSELECTCLIPRGN`) limit later drawing. EMF+ records remain |
| 2026-10-13 | minor | Embedded fonts are read, written and drawn (TrueType, OpenType, Embedded OpenType). The gap is now MicroType Express subsets, which are kept but not drawn |
| 2026-11-29 | minor | D0680 (from #1463): MicroType Express embedded fonts are decompressed and drawn; the gap is closed |
| 2026-10-13 | minor | WordArt Transform gallery: Shape Format ▸ Text Effects lists the 40 presets and No Transform; `format.textWarp` applies one (adjust handles still open) |
| 2026-10-13 | minor | Edit Points: smooth/straight/corner point types, Bézier handle dragging, right-click point menu, no selection box while editing |
| 2026-10-13 | minor | Edit Points: convert to freeform, drag, add and delete vertices (`shape.editPoints`, `shape.movePoint`, `shape.addPoint`, `shape.deletePoint`); left: point types and control handles |
| 2026-10-13 | minor | Owned PPTX corpus round-trip (parts and text). Notes-master header and footer text is kept; the corpus gap is now a larger set and PowerPoint reference renders |
| 2026-10-13 | minor | Owned PPTX corpus for comments, links and actions, custom shows, rotated groups and inherited placeholders. Paragraph `defRPr` and action sounds kept. Embedded fonts and #70/#74/#77 stay open |
| 2026-10-13 | minor | Owned PPTX corpus for text effects, body layout, theme effects, fills, bevels and connectors. A run's inner shadow, reflection and soft edge, and a bevel preset with no kept 3-D XML, are kept. #70, #74, #77 and embedded fonts stay open |
| 2026-10-13 | minor | Benchmark suite (`cargo xtask bench`, `deckcraft-cli bench`): the performance gap is now frame rate and a PowerPoint comparison |
| 2026-10-14 | minor | Owned corpus `corpus_media.rs`: 3-D model parts and animation bounce end now round-trip. The real-deck corpus and #70/#74/#77 stay open |
| 2026-10-14 | trivial | Corpus slice: themes, masters, effects and links; text Mouse Over actions round-trip |
| 2026-10-14 | trivial | A moving average trendline is drawn without an equation or an R² label |
| 2026-10-14 | minor | Chart trendlines are drawn (six types, forecast, equation and R²). The charts gap stays open for the data grid, chartex and secondary-axis export; the real-deck corpus gap stays open |
| 2026-10-14 | minor | Chart trendlines round-trip. The real-deck corpus gap stays open; secondary-axis export and drawing trendlines stay in the charts gap |
| 2026-10-14 | trivial | 3-D contours |
| 2026-10-14 | trivial | 3-D light rigs and materials; extrusion sides lit per side |
| 2026-10-14 | trivial | 3-D extrusions draw their sides under turned cameras |
| 2026-10-14 | minor | Insert › Icons places Lucide 1.56.0 stroke icons as custom shapes. The checklist row stays missing until 3-D models and stock content exist |
| 2026-10-14 | minor | Size and Position dialog landed (position, size, rotation, scale, lock aspect, one undo). The dialog gap remains Font, Bullets and Numbering, Find/Replace, Replace Fonts, Action Settings, Print, Insert Object and the rest of the ~60 |
| 2026-10-14 | minor | File › New has six original starter decks; a large template gallery is still open |
| 2026-10-14 | minor | An IME composition in a table cell is underlined in place, and the caret and candidate window sit in that cell |
| 2026-10-14 | trivial | Photo Album dialog counted (28 vs ~60). Font, Bullets, Find, Replace Fonts, Action Settings, Print and Insert Object remain |
| 2026-10-14 | trivial | Edit Photo Album reuses the Photo Album dialog (still 28 vs ~60). Font, Bullets, Find, Replace Fonts, Action Settings, Print and Insert Object remain |
| 2026-10-14 | minor | Create New Theme Colors is in (dialogs 27 → 28). Font, Bullets and Numbering, Find/Replace, Replace Fonts, Action Settings, Print and Insert Object stay open |
| 2026-10-14 | minor | Create New Theme Fonts is in (dialogs 27 → 28): heading and body latin on the open master. Font, Bullets and Numbering, Find/Replace, Replace Fonts, Action Settings, Print and Insert Object stay open |
| 2026-10-14 | minor | Insert › Date and Time dialog. Dialog count 27 → 28; Font, Bullets and Numbering, Find/Replace, Replace Fonts, Action Settings, Print and Insert Object are still missing |
| 2026-10-13 | minor | Artistic effects: 7 of 22 (blur, pencil grayscale, line drawing, film grain, cutout, glow edges, photocopy) applied, removed and round-tripped (`a14:imgLayer`) |
| 2026-10-14 | trivial | Notes Page view draws master text wrapped, as the PDF does |
| 2026-10-14 | trivial | PDF master header/footer text wraps and keeps mixed formatting |
| 2026-10-14 | trivial | Notes Master slide preview; master header/footer text keeps its formatting |
| 2026-10-14 | minor | Notes pages and PDF handouts follow the notes and handout masters |
| 2026-10-14 | minor | Notes Master view: the masters gap is now notes pages and PDF handouts following the masters |
| 2026-10-14 | minor | Handout Master view: the masters gap is now the Notes Master view and handout text in PDF |
| 2026-10-13 | minor | Owned PPTX corpus for tables, charts, animations, media, sections and masters. Handout-master text is kept; the corpus gap is now a larger set and PowerPoint reference renders |
| 2026-10-13 | minor | Laser pointer in the slide show (checklist row Partial). Highlighter, eraser and a laser driven from presenter view remain |
| 2026-10-13 | trivial | Command palette skips commands that need a value, so Export opens the dialog (#79) |
| 2026-10-14 | minor | Design ▸ Effects applies a named effect scheme. The checklist row stays P, so breadth stays 79%. Dialogs stay 27 |
| 2026-10-14 | minor | Slide Master Preserve and Title/Footers placeholders. Checklist letters unchanged (breadth stays 79%); dialogs stay 27 |
| 2026-10-14 | minor | Format Background picture and solid options are in the existing pane. Dialogs stay 27 |
| 2026-10-13 | minor | AutoCorrect options: case rules, fractions, ellipsis, a larger built-in list and your own entries (`text.autocorrect`, Tools ▸ AutoCorrect) |
| 2026-10-14 | trivial | Notes spelling menu, Review › Language with Do Not Check Spelling, repeated words |
| 2026-10-14 | trivial | Spelling squiggles in table cells and notes, and on the web |
| 2026-10-14 | minor | Spelling squiggles while typing, Add to Dictionary, per-run language editing and compounds; run language metadata now round-trips |
| 2026-10-14 | minor | Spelling checks with installed Hunspell dictionaries and suggests corrections |
| 2026-10-13 | minor | Animation preview plays the current slide on the editor canvas; the pane gap keeps the timeline, preview from the selected effect, and the remaining effects |
| 2026-10-14 | minor | A two-finger twist rotates the selected shapes. Pinch-zoom is still open |
| 2026-10-14 | minor | A trackpad swipe (and the mouse wheel, in the show) turns the page. Pinch-zoom remains |
| 2026-10-14 | minor | Paragraph dialog sets alignment, indentation, spacing and line spacing in one step; its Tabs… button opens a standalone Tabs dialog |
| 2026-10-14 | minor | Font dialog sets typeface, size, style, underline, colour, strikethrough, baseline, caps and character spacing in one step |
| 2026-10-13 | minor | Grid Options dialog sets spacing, snap and whether gridlines and guides show; the on-screen grid follows that spacing |
| 2026-10-13 | minor | WordArt adjust handles: a selected text warp shows one yellow handle per adjust, and dragging it sets that guide value (gallery and command still open) |
| 2026-10-14 | minor | Pen pressure scales ink width when the pointer reports it; tilt, pinch-zoom and other trackpad gestures remain |
| 2026-10-13 | trivial | Chart workbook round-trip (#335) noted under the charts gap; editing chart data is still open |
| 2026-10-13 | minor | Shape, picture and table rendering checked against PowerPoint on ~150 synthetic edge-case slides; 3-D bevels, cameras and face lighting now render approximately (gap narrowed to extrusion, rigs and the 3-D pane) |
| 2026-10-13 | minor | Interactive decks: triggers, return-to-slide state and click rules landed in the slide show; the remaining pieces are one new entry under Features |
| 2026-10-12 | minor | IME composition in slide text and notes, and CJK interface text with real glyphs (#101): the IME gap is now Korean on the web and table-cell underlines |
| 2026-10-12 | minor | EMF/WMF text, pattern and hatch brushes drawn; legacy OLE and ActiveX previews shown; the SVG gap keeps only EMF clip regions |
| 2026-10-12 | minor | Text warps render (all 40 presets, adjusts round-trip); the warp gap is now the gallery, command and handles |
| 2026-10-11 | minor | Removed "Tab inside a text box ends text entry" (#78, fixed) |
| 2026-10-11 | minor | Animated GIF export landed (#171); the entry now covers video export and animating transitions in the GIF |
| 2026-10-10 | minor | Noted that no gap blocks alpha (core-workflow gate passes) |
| 2026-10-10 | major | Created: every gap from the 2026-10-10 re-measure and the 16 open GitHub issues, ranked, with beta blockers marked |
