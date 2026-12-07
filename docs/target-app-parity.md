# DeckCraft vs Microsoft PowerPoint: parity assessment

> **Last updated:** 2026-12-06 · **Change:** minor (D0803: percentage space before/after is measured from the largest text on the line. Scores unchanged; earlier: D0636: 66 captured PowerPoint animation presets (#1506) join the catalog with their preset IDs, subtypes and default durations, so they import and save by name; they have no playback yet, so the pickers list only effects that play. Scores unchanged; earlier: minor, D0538: measured width tables now cover more punctuation, digits and accented letters: 669 additional advances in 52 style tables, measured from PowerPoint PDF exports of 140 decks. Scores unchanged.)

The authoritative answer to "how close is DeckCraft to PowerPoint, and how much work is left?".
[ROADMAP.md](../ROADMAP.md) summarizes it; [gaps.md](gaps.md) itemizes every shortfall;
[parity-checklist.md](parity-checklist.md) is the row-by-row feature checklist behind the breadth
number.

## Headline

| Number | Value | Kind |
|---|---|---|
| 2026-11-03 | trivial | Charts: a bubble series' legend key is one 10 pt filled dot in the bubbles' paint (the theme intense gradient in styles 17-24, an explicit fill flat), no line or marker symbol, as PowerPoint draws it; other keys unchanged. Scores unchanged |
| **Feature breadth** (weighted checklist) | **84%** over 191 features (P0 92%, P1 82%, P2 55%) | **measured**: `cargo xtask parity` formula over [parity-checklist.md](parity-checklist.md); rows re-scored by the 2026-10-14 community PR wave |
| Menu-bar coverage | **59%** (128 of 217 app-specific PowerPoint menu items have a DeckCraft command or UI label of the same name) | **measured** (heuristic lower bound): script matching the 2026-10-07 PowerPoint menu dump against the 226 engine command labels of the d556ff9 snapshot (not re-measured since; the registry is 328 now) and the UI's strings; excludes the app, Window and Help menus and the subtitle language lists |
| **Ready for real work** | **~55%** | **estimated**: weighted dimension table below (was ~56% until the features row was recomputed from written area weights) |
| **Mainstream practitioner** | **~53%** | **estimated**: [method below](#mainstream-practitioner-and-essentials-user) |
| **Essentials user** | **~62%** | **estimated**: [method below](#mainstream-practitioner-and-essentials-user) |
| Stage | **alpha** (beta is ~20 points and ~120–210 h away) | judgement: ~55% is in the alpha band and all six core workflows pass the [alpha gate](roadmap.md#alpha-gate-powerpoints-core-workflows) |
| Remaining effort to beta | **~120–210 Opus 5.5 agent hours** | estimated, itemized in [roadmap.md](roadmap.md) |
| Remaining effort to full parity | **~365–650 Opus 5.5 agent hours** | estimated, by dimension below |

The menu figure is lower than the checklist figure because PowerPoint's menu bar lists every chart
type, SmartArt category, action button and media source as its own item, and many DeckCraft
equivalents are one parameterized command (`insert.chart {type}`) that the label match cannot see.
Read it as a floor, not as a second breadth number.

## Readiness by audience

| Audience | Ready | Opus 5.5 agent hours to ~95% | Work that dominates |
|---|---:|---|---|
| Full target (ready for real work) | ~55% | 340–600 (~60% parallelizes: ~120–210 h wall clock with 3–4 agents) | Feature depth across all 20 areas, legacy `.ppt`/`.odp` and video export, localization in 11+ languages, GPU raster and hardware decode, AI features |
| Mainstream practitioner | ~53% | 150–250 (~50% parallelizes: ~70–120 h with 3 agents) | `.pptx` exchange (real-deck corpus, round-trip losses, EMF/SVG, embedded fonts) 45–75 h; depth in charts, animations, pictures, text, presenting, print/vector PDF 70–110 h; interaction (menu bar, Format Shape pane, font faces, dialogs) 25–40 h; stability 10–20 h |
| Essentials user | ~62% | 50–90 (~40% parallelizes: ~30–55 h with 2–3 agents) | Opening received decks (corpus subset, EMF, SVG icons) 25–45 h; Windows launch fallback and Close prompt 6–12 h; font faces, Tab, paste, print, show navigation 12–20 h; start screen, menu bar, palette 6–10 h |

Calibration is the same as for the full number (see [Calibration](#calibration-how-the-hours-were-derived)): a fix is 0.5–1 h, a checklist row to PowerPoint depth 2–4 h, a subsystem 6–35 h. The sets are nested, so essentials ≤ mainstream ≤ full. The full number is an additive weighted sum over the dimension table; only mainstream and essentials use multiplicative discounts.

## Target and how it was measured

- **Target:** Microsoft PowerPoint for Mac **16.113.4** (build 16.113.26100421), the Microsoft 365
  build installed at `/Applications/Microsoft PowerPoint.app`. PowerPoint for Windows has a few
  more features (Ink Replay, OLE editing, more export types, Hindi and Vietnamese UI); where it
  matters this document says so.
- **The installed app, black-box** (AGENTS.md §2: names and listings only):
  - `Info.plist` `CFBundleDocumentTypes`: the formats PowerPoint opens and saves (13 roles; table in
    [file-format-parity.md](file-format-parity.md)).
  - `Contents/Resources/*.lproj`: 30 localizations plus Base (26 languages and 4 regional variants; table in
    [localization-parity.md](localization-parity.md)).
  - The menu-bar dump `plan/powerpoint/menu-tree.txt` (491 lines, observed 2026-10-07, local and
    gitignored) and the ribbon/pane observations in `plan/powerpoint/01-observed-ui.md`.
- **The code on `origin/main` at d556ff9:** 226 engine commands (`crates/engine/src/cmd/*`), 48
  transitions and 138 catalogued entrance, emphasis and exit effects, 64 with playback (`crates/model/src/anim.rs`), 504 `#[test]` functions, the
  PPTX reader/writer (`crates/pptx`, 9.0k lines), 27 dialogs and 10 ribbon tabs
  (`crates/ui-egui`).
- **User reports:** 24 GitHub issues opened 2026-10-08 to 10-10 (16 still open), the best evidence
  of depth we have.
- **Not measured:** rendering fidelity against PowerPoint (no reference renders or real-deck corpus
  exist yet), performance against PowerPoint, and any workflow end to end with a real user's deck.

## By dimension

"Ready" is how close each dimension is to what a professional who presents with PowerPoint needs.
The weights are what those users actually depend on, written down so the total can be recomputed.

| Dimension | Weight | Ready | Hours to full | Doc | Evidence |
|---|---:|---:|---|---|---|
| Features (breadth × depth) | 30% | ~62% | 140–240 | [parity-checklist.md](parity-checklist.md), [animation-parity.md](animation-parity.md), [slideshow-parity.md](slideshow-parity.md) | Breadth 84% measured. Depth lags: partial rows remain, and users found depth bugs in rows scored done within two days (#53, #60, #69, #70, #74, #77, #78) |
| File formats | 20% | ~58% | 60–110 | [file-format-parity.md](file-format-parity.md) | PPTX reads and writes every main part and keeps unknown objects; files open in PowerPoint without repair. But it has never met a corpus of real decks, EMF/WMF/SVG pictures don't decode, comments and media settings are lost on round trip, and there is no `.ppt`, `.pptm`, `.odp`, video or GIF export |
| UI/UX fidelity | 15% | ~60% | 30–50 | [ui-parity.md](ui-parity.md) | All 10 ribbon tabs and the contextual tabs exist; Format Shape pane, Animation Pane, dialogs and menus are thinner than PowerPoint's; no native macOS menu bar; user reports #17, #71, #73, #76 |
| Stability | 10% | ~60% | 10–20 | [gaps.md](gaps.md) | Never-crash rules, a panic guard round every command, PPTX fuzz/malformed tests. But startup crashes on some Windows GPUs (#40, #59) and Close discards edits without asking (#60) |
| Performance | 5% | ~55% | 10–20 | [hardware-parity.md](hardware-parity.md) | Unmeasured against PowerPoint. Slides rasterize on the CPU (`vello_cpu`); Morph aligns outlines once per transition (#67) |
| Hardware | 5% | ~40% | 25–45 | [hardware-parity.md](hardware-parity.md) | GPU-composited window (wgpu), but CPU slide raster, software-only video decode, presenter view not placed on the second display, no pen tilt, no pinch zoom |
| Platforms | 5% | ~80% | 5–10 | [ROADMAP.md](../ROADMAP.md) | Ahead in reach: macOS, Windows x64/x86/arm64, Linux (5 formats), FreeBSD and the web, all from one release workflow. Held back by the Windows GPU crashes and the Windows image-paste gap (#1414; Linux not re-checked) |
| Localization | 5% | ~8% | 55–90 + native review | [localization-parity.md](localization-parity.md) | English only; no string catalog. PowerPoint for Mac ships 26 languages. Bidi and Arabic shaping in slide text exist |
| Ecosystem (templates, add-ins) | 3% | ~25% | 10–20 | [gaps.md](gaps.md) | 8 original themes and 6 original starter decks; PowerPoint's large template gallery remains; no add-ins or VBA (out of scope by policy) |
| AI features | 2% | ~10% | 20–40 (owner decision on models) | [gaps.md](gaps.md) | No Designer, Copilot, Speaker Coach, live subtitles or Translate (all Microsoft cloud services). Agents drive every command over MCP instead |
| **Total** | 100% | **~55%** (Σ weight × ready = 55.3) | **~365–650** | | |
| Automation (✱, not weighted) | | ahead | 0 | [mcp.md](mcp.md), [control-protocol.md](control-protocol.md) | Every command is scriptable from the CLI, a JSON control channel and MCP, headless or against the running app; PowerPoint for Mac has AppleScript and VBA only |

About 60% of the hours parallelize across crates (formats, render, text, UI, media, localization
catalogs). Needs a human: native-speaker review of every translation, the owner's decision on AI
models and on legacy `.ppt` import, running PowerPoint to make reference renders and to confirm
round-tripped files open cleanly, and hardware we don't have (Windows GPUs from #40/#59, pens,
multi-display rigs).

## Mainstream practitioner and essentials user

Two narrower readings of "ready", computed the same way in every Craft app. The stage still follows the full number above and the alpha gate.

### Mainstream practitioner: ~53%

The typical professional who builds and presents decks every week: a consultant, teacher, sales or
product person. Left out: add-ins, Copilot/Designer and other cloud AI, co-authoring and admin
features, pens and recording hardware, and languages other than the user's own. Depth here is the
depth of the parts of each area this user touches (common chart types, the effects people use,
presenting rather than recording), so it's higher than the full-area numbers; exchange with
PowerPoint is taken out of the areas and charged once, as a discount.

| Area (weekly use) | Weight | Depth | Evidence |
|---|---:|---:|---|
| Text: typing, fonts, paragraphs, bullets | 18 | 70 | Every Home-tab control; font weights (#69), Tab in text boxes (#78) |
| Slides, layouts, sections, views | 10 | 82 | Checklist 90% breadth in both areas |
| Masters, themes, backgrounds | 8 | 75 | Slide Master view, 8 themes; Notes/Handout masters rarely used |
| Shapes, format, arrange | 14 | 75 | Presets, connectors, smart guides; Format Shape pane thinner |
| Pictures: insert, crop, styles | 8 | 62 | Works from file; paste fails on Windows (#1414); crop partial |
| Tables | 5 | 78 | Styles, merge/split, grow-to-fit |
| Charts: column, bar, line, pie with data | 6 | 58 | Chart Data dialog; elements partial |
| Transitions and common animations | 8 | 76 | 48/48 transitions; effects cover ~85% of use; pane has no timeline |
| Presenting: show, presenter view | 10 | 70 | Works; not auto-placed on the second display; no laser |
| Audio and video on slides | 3 | 62 | Plays; slow video in the show on Linux (#91) |
| Comments | 3 | 60 | Threads, resolve |
| Undo and clipboard | 4 | 75 | Unlimited undo; Paste Special partial |
| Open, save, PDF export | 3 | 65 | No print; raster PDF artwork |
| **Weighted depth** | 100 | **71.3** | |

| Discount | Factor | Evidence |
|---|---:|---|
| Interaction fidelity | ×0.92 | No native macOS menu bar, thinner Format Shape pane, Tab ends text entry (#78), font faces (#69), window chrome (#71) |
| Stability on real machines | ×0.92 | Startup crashes on some Windows GPUs (#40, #59); Close discards edits (#60; PR #75 was closed unmerged); video stalls in the editor on Ubuntu (#91); arrows reported dead in the show on Linux Mint (#17) |
| File exchange with PowerPoint users | ×0.88 | Harsher than VectorCraft's ×0.92 because swapping `.pptx` is daily work for this user: never tested on real decks, EMF pictures blank, icons from PowerPoint don't come through (#56), comment threads and media options lost on save (#70, #74) |

71.3 × 0.92 × 0.92 × 0.88 = **53.1 → ~53%**. This is about the same as the full number, unlike
apps where mainstream comes out well above it. The dimensions mainstream leaves out
(localization, ecosystem, AI) weigh only 10% of DeckCraft's full number, and the biggest penalty,
`.pptx` exchange, hits every mainstream user.

### Essentials user: ~62%

Someone who makes a few simple decks: open or start a deck, type, add pictures, present, export
a PDF. Leaves out advanced options, pro workflows and exchange edge cases, plus everything the
mainstream number leaves out.

| Core feature | Weight | Depth | Evidence |
|---|---:|---:|---|
| Start a deck from a theme (start screen) | 8 | 70 | Works; layout problems on the start screen (#17, #76) |
| Type titles and bullets, basic formatting | 20 | 78 | Works; #69, #78 |
| New slide, layout, reorder, duplicate | 12 | 88 | Works |
| Insert a picture | 10 | 65 | From file yes; paste fails on Windows (#1414) |
| Basic shapes and text boxes | 8 | 85 | Works |
| Theme colours and background | 6 | 80 | Works |
| Transitions | 6 | 85 | Works |
| Simple animations | 5 | 80 | Works |
| Present full screen and move through slides | 10 | 85 | Works; #17 on Linux Mint |
| Undo / redo | 5 | 95 | Works |
| Save and reopen | 6 | 85 | Works; Close doesn't ask to save (#60) |
| Export PDF / print | 4 | 70 | PDF yes, print no |
| **Weighted depth** | 100 | **80.1** | |

| Discount | Factor | Evidence |
|---|---:|---|
| Launch and stability | ×0.90 | Some Windows PCs can't start the app (#40, #59), and the workaround is an environment variable; Close loses work (#60) |
| Discoverability and UI clarity | ×0.95 | Familiar ribbon and tabs; no native menu bar, start-screen glitches |
| Opening files people send them | ×0.90 | `.pptx` opens, but real decks are untested and EMF pictures and PowerPoint icons can come in blank (#56) |

80.1 × 0.90 × 0.95 × 0.90 = **61.6 → ~62%**.

### User evidence (GitHub, 2026-10-10, maintainers excluded)

- **38 issues** from 22 reporters and **48 PRs** by people other than the owner (bidi/Arabic,
  Morph, tables, logging, packaging, a Gentoo overlay; open fix PRs for #53, #64, #70, #72, #74,
  #77). **Praise threads or "switched from PowerPoint" reports: 0**
  so far; the only comment threads are "same here" confirmations (#17, #33).
- **Open issues (27):** 13 on the core path (#91 video playback, #60 Close, #59 and #40 startup
  crashes, #53 image paste, #78 Tab in text, #69 font faces, #70/#74/#77 `.pptx` round trip, #56
  icons from PowerPoint, #17 show navigation and file menu, #76 start screen), 14 polish or niche
  (#81 and #64 browser exports, #79 palette, #72 browser comment timestamps, #73 icon consistency,
  #71 and #26 window chrome, #41 system theme, #32 text transparency, #18 desktop shortcut, #15 and
  #30 languages, #58 README link, #50 DMG signature).
- Reading: people try DeckCraft for real decks and hit the core path. Nobody has reported
  replacing PowerPoint yet, which fits ~53–55%.

## By feature area

Breadth is measured from the checklist; "ready" adds depth and is estimated. Hours are to
PowerPoint parity for that area. **Weight** is how much a PowerPoint user relies on the area
(points out of 110); the total "ready" is the weighted mean of the rows (6,905 / 110 = 62.8%; the
Features row of the dimension table keeps ~62% until the next full re-measure). Automation and Platforms are scored elsewhere.

| Area | Weight | Breadth (measured) | Ready (est.) | Hours | Main shortfalls | Doc |
|---|---:|---:|---:|---|---|---|
| Application shell | 5 | 81% | ~55% | 8–14 | No native macOS menu bar, contextual tabs and multiple-window handling thinner than PowerPoint's | [ui-parity.md](ui-parity.md) |
| Files (commands) | 4 | 75% | ~50% | see file formats | Print, passwords, legacy and macro formats, video export; reuse content now fits destination size, but the picker still lacks thumbnails | [file-format-parity.md](file-format-parity.md) |
| Slides and sections | 6 | 92% | ~85% | 3–5 | Zoom (summary/section/slide) is partial, copying slides between decks keeps formatting only partly | [parity-checklist.md](parity-checklist.md) |
| Views | 4 | 98% | ~80% | 3–6 | Arrange All (Grid Options and New Window are in) | [ui-parity.md](ui-parity.md) |
| Masters and themes | 7 | 92% | ~70% | 8–14 | Notes/Handout master view polish, effect-scheme depth, Designer suggestions | [parity-checklist.md](parity-checklist.md) |
| Shapes | 7 | 91% | ~75% | 8–14 | Edit points depth, WordArt depth (the Transform gallery and warp adjust handles are in) | [ui-parity.md](ui-parity.md) |
| Format (fill, line, effects) | 6 | 83% | ~65% | 8–14 | Format Shape pane depth, bevel and 3-D (chilly translucentPowder/dkEdge front faces fitted; broader rig calibration remains), picture/texture fill options | [ui-parity.md](ui-parity.md) |
| Arrange | 3 | 100% | ~90% | 1–2 | Arrange depth (More Rotation Options… now opens Size and Position) | [ui-parity.md](ui-parity.md) |
| Text | 15 | 83% | ~62% | 18–30 | Font weights beyond Regular/Bold/Italic (#69), true vertical CJK, dictionaries, AutoFormat as you type, thesaurus depth, equations (PR #55 open) | [localization-parity.md](localization-parity.md) |
| Tables | 5 | 97% | ~75% | 3–6 | Draw table depth, borders and cell effects depth | [parity-checklist.md](parity-checklist.md) |
| Charts | 7 | 65% | ~45% | 12–20 | Data grid editing, chart elements (line legend keys include markers capped at size 7), the `chartex` types (waterfall, funnel, treemap, sunburst, histogram, box) | [parity-checklist.md](parity-checklist.md) |
| SmartArt | 4 | 50% | ~35% | 8–14 | PowerPoint diagrams editable (read their data model), the data model on save, more layouts | [parity-checklist.md](parity-checklist.md) |
| Pictures | 7 | 60% | ~45% | 12–20 | SVG, EMF+ records, clipboard paste on Windows (#1414), remove background, artistic-effect and correction depth | [file-format-parity.md](file-format-parity.md) |
| Media | 4 | 67% | ~60% | 8–14 | WMA/WMV decode, record audio/screen, 3-D models and stock content, playback options lost on PPTX round trip (#74) | [file-format-parity.md](file-format-parity.md) |
| Transitions | 4 | 100% | ~80% | 4–8 | 3-D transitions approximated in 2-D | [animation-parity.md](animation-parity.md) |
| Animations | 6 | 85% | ~65% | 10–16 | 138 of PowerPoint's ~190 effects catalogued, 64 play | [animation-parity.md](animation-parity.md) |
| Slide show and presenter view | 8 | 68% | ~60% | 10–16 | Second-display placement, laser from presenter view, recording, subtitles, ink depth | [slideshow-parity.md](slideshow-parity.md) |
| Review | 3 | 70% | ~45% | 8–14 | Compare depth, version history, real spelling dictionaries | [file-format-parity.md](file-format-parity.md) |
| Draw (ink) | 2 | 50% | ~30% | 5–9 | Pen tilt, ink to math, lasso, ink to shape/text depth | [hardware-parity.md](hardware-parity.md) |
| Undo and clipboard | 3 | 100% | ~75% | 3–5 | Image paste on Windows (#1414) | [ui-parity.md](ui-parity.md) |
| Automation ✱ | — | 100% | ahead | 0 | | [mcp.md](mcp.md) |
| Platforms ✱ | — | 67% | ~80% | see platforms | | [ROADMAP.md](../ROADMAP.md) |
| **Total (feature areas)** | 110 | **84%** | **~62%** | **~140–240** | | |

## What works today (evidence)

Carried from the 2026-10-07 ROADMAP status and updated with what has landed since.

- **Document model:** presentations, slides, masters and 11 standard layouts with placeholder
  inheritance (slide → layout → master → theme), sections, notes, comments, custom shows,
  header/footer fields, embedded media, unlimited undo on shared slide snapshots.
- **Themes:** 8 original themes with colour and font schemes, custom colours and fonts
  (Design › Colors › Customize Colors… and Design › Fonts › Customize Fonts… open Create New
  Theme Colors and Create New Theme Fonts on the open master: its twelve theme colours, its
  heading and body latin faces; one scheme on that master, not a library of saved schemes),
  effect schemes (Design ▸ Effects: DeckCraft, Soft, Crisp, Lift, Glow, Plain), backgrounds
  (solid, gradient, picture, pattern; a solid fill's transparency; picture transparency, tile,
  offset, scale, alignment and mirror; Apply to All copies a picture), slide size presets. File ›
  New also offers 6 original starter decks (Briefing, Lesson, Pitch, Field Notes, Quarterly,
  Evening Talk).
- **Shapes:** ~180 preset geometries with adjustment handles, text boxes, pictures (crop,
  corrections, animated GIFs that play and pause), tables with styles, charts (column, bar, line,
  area, pie, doughnut, scatter and more), basic SmartArt, groups, connectors glued to sites,
  freeform/curve/scribble, merge shapes, ink, action buttons (icons at PowerPoint's size and shading), WordArt; flipped shapes keep their
  text readable.
- **Text:** in-place editing with caret, selection, keyboard and mouse; every Home-tab font and
  paragraph control; bullets and numbering (Wingdings 0xA8 and Wingdings 2 0xA4 drawn as PowerPoint-sized squares, Wingdings 0x6C as discs, Wingdings 0x77 as a small diamond, Wingdings 0xD8 as PowerPoint's 3-D arrowhead); levels; autofit; columns; vertical text; date fields in
  their own format (Insert › Date and Time picks the format and language, or inserts the sample as
  fixed text); hyperlinks drawn in the theme's hyperlink colour and followed in the show.
  Missing Monotype Corsiva draws italic in every style, preferring EB Garamond when installed;
  its measured advances are unchanged.
  Measured width tables now cover more punctuation, digits and accented letters (669 additional advances in 52 style tables).
  A missing Arial Narrow draws as Arial's metric twin condensed to 82%, as PowerPoint draws it.
  UAX #9 bidi and Arabic shaping with HarfRust, script font slots with per-cluster fallback,
  `justLow` kashida, bidi caret and selection.
- **Editing:** select, marquee, move, resize, rotate, adjust; smart guides; nudge; duplicate;
  z-order; group/ungroup; align/distribute; Format Painter; Selection pane; clipboard.
- **Transitions and animations:** 48 transitions including Morph (objects, words, characters,
  geometry outlines), 138 catalogued entrance, emphasis and exit effects (64 play), plus motion paths and media,
  triggers, by-paragraph builds, Animation Painter, on a shared timeline engine.
- **Slide show:** full screen, keyboard/mouse navigation, blank screens, go-to-slide (the typed
  number is shown), See All Slides, click-to-zoom, pen, laser pointer, presenter window (black,
  white, zoom, the slide grid, a timer that pauses and resets, a local clock, and notes size),
  rehearse timings, custom shows played on their own, Set Up Show, Reading View; links and shape
  actions followed on click.
- **Views:** Normal, Outline, Slide Sorter, Notes Page, Reading View, Slide Master (Preserve on
  the open master or layout, and Title and Footers placeholders); zoom (dialog: percent or Fit);
  Grid Options; New Window; grayscale.
- **Review:** comments with replies and resolve, previous and next across the deck, accessibility
  checker, a basic spelling list.
- **Media:** MP3, AAC/M4A, ALAC, WAV, AIFF, CAF, FLAC, Ogg Vorbis and Opus audio; H.264, HEVC,
  VP9 and AV1 video in MP4/MOV/WebM/MKV with pure-Rust decoders; poster frames, trim, fades,
  volume, loop, play across slides.
- **Files:** `.deckcraft` (zip + JSON), PPTX import/export (also opens `.potx`/`.ppsx`), PDF
  export (slides, notes, handouts 1–9 per page, text layer, links, bookmarks), PNG/JPEG, outline
  text, AutoRecover.
- **Automation:** 328 engine commands (`cmd!` registrations in `crates/engine/src/cmd/*`), every
  one reachable from `deckcraft-cli`, the JSON control channel and MCP. The menu-bar measurement
  and the d556ff9 snapshot still count 226.
- **Platforms:** signed releases for macOS (universal), Windows x64/x86/arm64, Linux
  (AppImage/deb/rpm/tar.gz/Flatpak, x86_64 and aarch64), FreeBSD and the web (v0.4.0, 2026-10-09).

## Calibration: how the hours were derived

From this repo's own history (`git log`, `gh pr list`, the 2026-10-07 ROADMAP):

- **The bulk build:** engine, model, renderer, text, UI, show engine, PPTX, PDF, media and the
  release pipeline (today 117k lines of Rust, 59k of them media codecs and containers ported from FilmCraft) took about
  **30 wall-clock hours with up to three agents**, i.e. roughly 60–90 agent hours, landing publicly
  between 2026-10-05 22:13 and 10-06 02:28. That is ~100 agent hours for today's 79% breadth / ~55%
  ready, with community PRs.
- **Catalogue rows** (connectors with glue, freeform tools, merge shapes, AutoRecover, the gradient
  editor) took **1–2 agent hours each** to reach "done" (commits 10-06 00:49–01:34, parallel agents).
- **Recent PRs** (2026-10-08 to 10-10): Animation Painter +189 lines, animated GIF playback +393,
  hyperlink fixes +474, Morph geometry +781, UAX #9 bidi and Arabic shaping +1,902. At the ~150–300
  tested lines per agent hour these suggest, that is 0.5–1 h, 1–3 h and 6–12 h respectively.
  PR open-to-merge times (often 10–30 h) measure the review queue, not the work, and were not used.

Scale used: a fix 0.5–1 h; a checklist row to presence 1–2 h; a row to PowerPoint depth 2–4 h; a
subsystem (localization infrastructure, a real-deck corpus with fixes, EMF rendering) 6–35 h. The
tail costs more per point than the bulk did: the remaining work is depth, fidelity and verification,
which the first 100 hours mostly skipped.

**Why the full-parity estimate rose from ~190 h (2026-10-07) to ~365–650 h:** the old figure
covered the checklist rows, ribbon depth and performance only (~135 h of it is comparable to this
document's 140–240 h for features plus 30–50 h for UI). New in this measure: localization (55–90 h;
there is none yet), hardware (25–45 h), legacy and missing formats including `.ppt`, `.odp`, EMF/WMF
and video export, a real-deck PPTX corpus, AI features, and the depth bugs users found in features
scored done (16 open issues).

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-06 | minor | D0803: Text: percentage space before / after (`a:spcBef`/`a:spcAft` with `a:spcPct`, `.ppt` space in lines) is measured from the largest run on the paragraph's first / last line, not its first run, so a 16 pt then 28 pt paragraph is no longer 2.9 pt too tight. Tests `crates/text/src/tests_space_pct_largest_run.rs`. Scores unchanged |
| 2026-11-30 | trivial | D0715: Text: a line may start at a `/` right after a space, so "in the /home /xmclimate/DIR.utl" wraps as "in the /home" / "/xmclimate/DIR.utl", as in PowerPoint (UAX #14 LB13 forbids it); a no-break space still keeps the slash attached. Test `crates/text/src/tests_space_slash_break.rs`. Scores unchanged |
| 2026-11-29 | trivial | Tables: `table.columnWidth`, `table.rowHeight` and border drags keep each column at least its cells' left + right margins + 2 pt and each row at least top + bottom margins + 2 pt (16.4 / 9.2 pt with default margins), the floor Office keeps ([MS-OI29500] 2.1.1416, 2.1.1427); imported widths are kept as read. Test `crates/engine/tests/table_min_size.rs`. Scores unchanged |
| 2026-11-29 | trivial | PPTX import: `a:spcPct` `val` under `a:lnSpc` and `a:spcBef` reads `150%` and `87.5%` like `150000` and `87500` ([MS-OI29500] 2.1.1386 / 2.1.1391); `fn spacing` is the only reader of `a:spcPct`. Test `spacing_percent_both_forms` in `crates/pptx/tests/it/autofit_percent_string.rs`. Scores unchanged |
| 2026-11-29 | trivial | PPTX import: `a:normAutofit` `fontScale` / `lnSpcReduction` and `a:spcPct` `val` also read the trailing-percent form (`62.5%`) beside the 1000ths form (`62500`), as Office does ([MS-OI29500] 2.1.1378); saves still write the 1000ths form. Test `crates/pptx/tests/it/autofit_percent_string.rs`. Scores unchanged |
| 2026-11-29 | trivial | Arrange: both Rotate menus end with More Rotation Options…, which opens Size and Position at the selection's rotation. Test `crates/ui-egui/src/ribbon/more_rotation_tests.rs`. Scores unchanged |
| 2026-11-27 | minor | D0636 (from #1506): 66 captured entrance, emphasis and exit presets (29/9/28) join the catalog with PowerPoint preset IDs, subtypes and default durations; the catalog has 138 entrance, emphasis and exit effects. They import and save by name but have no playback, so the gallery, Add Animation and `animation.list` show only the 64 that play (Wheel, Random Bars, Blinds, Checkerboard and Dissolve still play as fades). Scores unchanged |
| 2026-11-24 | trivial | Charts: a scatter or bubble chart with automatic layout whose axes cross strictly inside each other's range (`c:crosses autoZero` or `c:crossesAt`) draws each axis' labels next to its line inside the plot and reserves no label band for it: the Y labels sit left of the Y axis and the plot's left edge moves to a 0.67 em inset; the X labels hang under the X axis and the plot's bottom keeps the half-label inset of its top. The axes are chosen once more for the larger plot (PowerPoint PDF export: gridlines 138.5..491.5 x 125.5..414 pt in a 480 x 320 pt frame). Test `crates/render/src/tests_chart_xy_inside_crossing.rs`. Scores unchanged |
| 2026-11-24 | trivial | Charts: a vertical chart with automatic layout whose category labels sit at a crossing strictly inside the value range (reversed value axis, `c:crossesAt` between min and max) reserves no label band under the plot, flat or slanted: the plot's bottom keeps the same half-label inset as its top (PowerPoint PDF export: 125.3..413.3 pt in a 480 x 320 pt frame). Test `crates/render/src/tests_chart_mid_crossing_plot.rs`. Scores unchanged |
| 2026-11-24 | trivial | Charts: a bubble chart's automatic axes fit the bubbles as drawn (sized in plot points, largest 0.26 × the plot's shorter side): the y axis takes each drawn circle (it may cross zero), 5 % headroom above and up to 12 intervals; the x axis widens by 0.12 × the diameter ratio × `c:bubbleScale`/100 of its span; both re-chosen until stable. Scatter axes and file-given limits unchanged. Scores unchanged |
| 2026-11-16 | minor | D0538: measured width tables now cover more punctuation, digits and accented letters: 669 additional advances in 52 style tables, measured from PowerPoint PDF exports of 140 decks. Scores unchanged. |
| 2026-11-15 | minor | D0504: missing Monotype Corsiva draws italic in every style, preferring EB Garamond when installed; measured widths and other families are unchanged. Scores unchanged. |
| 2026-11-13 | trivial | D0427: Wingdings 0xD8 (3-D arrowhead, U+00D8 or U+F0D8) bullets, when the font is not installed, draw as PowerPoint's dart 0.621 x 0.720 em of the bullet size, 0.084 em right of its origin on the baseline, lower half filled and upper half outlined 0.025 em thick, not the ~27% wider look-alike glyph (measured from PowerPoint's PDF export); exported text stays U+27A2. Tests `crates/text/src/tests_wingdings_arrowhead_bullet.rs`, `crates/text/src/tests_arrowhead_shape.rs`. Scores unchanged |
| 2026-11-13 | trivial | D0420: SmartArt: organization charts and hierarchies drawn from their outline (no saved drawing) give every node box one text size, the largest at which every box's text fits (their layouts constrain the nodes' primary font size equal), as PowerPoint does; it was fitted box by box (10-20 pt). Tests `crates/engine/tests/smartart_org_chart_equal_text.rs`, `smartart_org_chart_shared_fit.rs`. Scores unchanged |
| 2026-11-13 | trivial | D0415: Text: a line whose glyph advances, each rounded to 1/8 pt, exactly fill its width counts as full, so the word that fills it wraps at the previous break (20 pt bold "…in the U.S." rounds to exactly 597.125 pt and wraps "U.S.", as in PowerPoint); a word with nowhere to break still keeps the 1/16 pt slack. Tests `crates/text/src/tests_fit_rounded_overflow.rs`. Scores unchanged |
| 2026-11-13 | trivial | D0396: Text: a tab that starts a wrapped line of a hanging-indent paragraph skips the implicit stop at `marL` (the line already starts there) and goes to the next stop, so the text sits at the next default stop (72 pt with `marL` 27 pt) as in PowerPoint; an explicit stop at the line start is still taken. Tests `crates/text/src/tests_hanging_tab_wrapped_line.rs`. Scores unchanged |
| 2026-11-12 | trivial | D0389: Text: without `latinLnBrk` a closing `)` or `]` directly followed by `(` or `[` does not break, so "(§75.19(c)(1)(iv)(C))" wraps to the next line whole, as in PowerPoint. Scores unchanged |
| 2026-11-12 | trivial | D0375: Wingdings 0x77 (small diamond) bullets, when the font is not installed, draw as one filled diamond 0.406 em of the bullet size across, its left corner 0.084 em right of the bullet origin and its bottom corner 0.145 em above the baseline, as PowerPoint's PDF exports show, not a look-alike glyph nearly twice as big. Scores unchanged |
| 2026-11-12 | trivial | D0356: Fonts: a missing Arial Narrow draws as Liberation Sans condensed to 82% in x (outlines in render and PDF, where the run carries a 0.82 horizontal scale), so its glyphs and bullets match PowerPoint's narrow Arial instead of Calibri's shapes; layout widths unchanged. Scores unchanged |
| 2026-11-12 | trivial | D0351: Fonts: a missing family whose name ends in a heavy weight (Arial Rounded MT Bold, Britannic Bold, Rockwell Extra Bold…) draws in its stand-in's bold face in every style, as PowerPoint draws it bold. Scores unchanged |
| 2026-11-12 | trivial | D0330: Fonts: a missing CG Times draws as Times New Roman and Helvetica-Narrow as full-width Arial, as PowerPoint for Windows draws them (observed in its PDF export), not in the default Calibri stand-in. Scores unchanged |
| 2026-11-12 | trivial | D0329: Fonts: the Mac system fonts Geneva and New York, when missing, draw as Arial and Times New Roman, as PowerPoint draws them (observed in its PDF export), not in the default Calibri stand-in. Scores unchanged |
| 2026-11-12 | trivial | D0328: Fonts: a missing Lucida Grande (the macOS UI font, named by Mac decks) takes Segoe UI's measured widths and stand-in faces, as PowerPoint for Windows draws it in Segoe UI; before, it drew 12% narrower in the generic sans default. Scores unchanged |
| 2026-11-11 | trivial | D0300: Fonts: a missing Chinese or Japanese sans family (Microsoft JhengHei, Microsoft YaHei, SimHei, DengXian, Meiryo, MS Gothic, Yu Gothic and their UI variants) draws its Han text in the bundled gothic (BIZ UDPGothic), and a Kai family (KaiTi, DFKai-SB, BiauKai) in LXGW WenKai Lite, as PowerPoint draws them in a sans or Kai face; before, they took the first loaded face covering Han, a Mincho. Song, Ming and Mincho families are unchanged. Scores unchanged |
| 2026-11-11 | trivial | D0299: Arial Black without the font draws in its stand-in's black (900) weight, as heavy as PowerPoint draws it, not the stand-in's regular face; PDF export embeds a variable font's instance (Montserrat Black) under its own name instead of the default Thin instance. Scores unchanged |
| 2026-11-10 | trivial | D0255: Shapes: circular arrows (`circularArrow`, `leftCircularArrow`, `leftRightCircularArrow`) are built from ECMA-376 Annex D's guide construction: the head sweep is limited where its base would miss the band's inner edge, and the head's wings are where its base meets the band edges when the band is wider. With an author's adjusts they draw as PowerPoint does (a zero-thickness two-headed arrow is a thin arc, not a filled ellipse) and scale with the box. Scores unchanged |
| 2026-11-09 | trivial | D0220: Measured-width families (`crates/fonts/src/core_widths.rs`): Comic Sans MS, Tahoma, Arial Narrow. Without the fonts, their text keeps the substitute's outlines but PowerPoint's advance widths, so lines break and centre as in PowerPoint. Scores unchanged |
| 2026-11-09 | trivial | D0215: Text: a line up to 1/16 pt wider than its box stays on one line instead of wrapping (9 pt bold "2003", 20.02 pt, in a 20 pt box no longer splits into "200"/"3"), as in PowerPoint. Scores unchanged |
| 2026-11-09 | trivial | D0202: 2-D column, bar, line and area charts with automatic layout give the room of hidden axis labels (`tickLblPos none`, deleted axis) to the plot area. Scores unchanged |
| 2026-11-06 | trivial | D0150: Wingdings 0x6C (round) bullets, when the font is not installed, draw as a filled disc 0.566 em of the bullet size across, its centre 0.375 em above the baseline, as PowerPoint's PDF exports show, instead of a smaller look-alike glyph. Scores unchanged |
| 2026-11-06 | trivial | D0141: Wingdings 0xA8 and Wingdings 2 0xA4 bullets, when the font is not installed, draw as square frames standing on the baseline (0.718 em across with a 0.072 em stroke; 0.728 em across with a 0.192 em frame), as PowerPoint's PDF exports show. Scores unchanged |
| 2026-11-05 | trivial | Charts: a bubble chart's automatic axes widen so the bubbles fit, as PowerPoint scales them: each bubble reaches 0.2 × √(size ratio) × `c:bubbleScale`/100 of the axis' largest centre past its centre, the x axis may go below zero, the y axis keeps the zero rule and 5 % headroom; the bubble x axis allows one major interval per 3.5 label heights. Scatter charts and file-given limits unchanged. Scores unchanged |
| 2026-11-04 | trivial | 2-D column, bar, line and area charts with automatic layout get PowerPoint's plot area: small fixed outer padding, a value-label gutter of label width + 0.93 x text size, title, legend and category bands sized from their text. Scores unchanged |
| 2026-11-04 | trivial | D0121: chilly translucentPowder and dkEdge front-face lighting fitted to measured export colours; three-point matte and freezing unchanged. Scores unchanged |
| 2026-11-04 | trivial | D0122: Carlito uses Calibri's measured PowerPoint underline (236/2048 em below baseline, 128/2048 em thick) in every style; other fonts keep their metrics. Scores unchanged |
| 2026-11-04 | trivial | D0118: Wingdings 0xA8 bullets map to U+25FB hollow squares. Scores unchanged |
| 2026-11-04 | trivial | Text: Wingdings 3 arrowhead bullets (`buChar` 0x7D, 0x7C), when Wingdings 3 is not installed, draw as a narrow triangle 0.8 em tall and 0.4 em wide of the bullet size, flat edge at the back, as PowerPoint's PDF exports show, instead of the wide ► / ◄ look-alike; the bullet's width, colour and size are unchanged, and an installed Wingdings 3 still draws its own glyph. Scores unchanged |
| 2026-11-03 | trivial | Text: shrink on overflow (`a:normAutofit`) leaves exact line spacing (`a:spcPts`) at its pitch and draws every run at its size × `fontScale` rounded to a whole point (halves up, at least 1 pt), as PowerPoint's PDF exports show; bullets follow the rounded size. Scores unchanged |
| 2026-11-03 | minor | D0095: line series honour no-line formatting; marker fills, outlines and per-point overrides read, render and round-trip, including marker-only legend keys. Scores unchanged |
| 2026-11-03 | trivial | 3-D text: a text body's own tilted camera (`bodyPr` `scene3d` camera `a:rot`) turns its glyphs, bullets, underlines and extrusion about the text box's centre as a shape's camera turns the shape (an orthographic tilt of 30°: the text's height × cos 30°, as PowerPoint's PDF shows); the text was drawn flat. Scores unchanged |
| 2026-11-03 | trivial | Shapes: text in 56 preset shapes (stars 6–32, corner, diagonal stripe, scrolls, braces and brackets, block and circular arrows, flowchart shapes, gears…) is laid out in the text rectangle ECMA-376's presetShapeDefinitions give, evaluated from the spec's guide formulas with the shape's adjust values, as PowerPoint does; outlines unchanged. Scores unchanged |
| 2026-11-03 | trivial | Charts: a 3-D area chart (`c:area3DChart`) is read with its `c:view3D`, drawn in the 3-D box (each series, or each band of a stack, an extruded slab: front face in the series colour, top and end faces darker; standard grouping puts series in depth rows) and saved back as `c:area3DChart` with its view and, for standard grouping, a `c:serAx`; it was drawn flat and saved as a 2-D `c:areaChart`. Scores unchanged |
| 2026-11-23 | trivial | Charts: in chart styles 17-24 automatic line, scatter and radar markers take the theme's intense fill over the marker's box and cast the intense effect's outer shadow, and a markers-only scatter series with no `c:size` draws its markers at size 10, as PowerPoint draws them; explicit marker fills and sizes win, other styles unchanged. Scores unchanged |
| 2026-11-03 | trivial | Charts: in chart styles 17-24 every 2-D bar, column and bubble casts the theme's intense effect (`a:effectStyleLst` 3rd entry) outer shadow under all of them, by the same blur and offset rule as shape shadows, as PowerPoint draws it; legend keys, other styles and themes without that shadow unchanged. Scores unchanged |
| 2026-11-03 | trivial | D0085: with chart styles 17–24 a bar or column series with no fill of its own paints its legend key with the theme's intense gradient over the key's square, as PowerPoint draws it; explicit fills stay flat. Scores unchanged |
| 2026-11-03 | trivial | Charts: pie and doughnut legend keys carry their slice's paint: the theme's intense fill laid over the key in chart styles 17-24, and a point's own `c:dPt` fill shown flat; other styles keep the flat palette colour. Scores unchanged |
| 2026-11-03 | trivial | Charts: a line series with no width of its own is drawn 3.75 pt wide in chart styles 17-24 (row 2 of the style grid), as PowerPoint draws it; other styles keep 2.25 pt and explicit widths win. Scores unchanged |
| 2026-11-02 | trivial | D0077: line-series legend keys centre the series marker on the line, capped at size 7 with the plot outline; layout and plot unchanged. Scores unchanged |
| 2026-11-02 | trivial | Charts: bubble series draw one filled circle per point (area-proportional to `c:bubbleSize`, largest 0.278 × the plot's shorter side at `c:bubbleScale` 100; `sizeRepresents="w"` and `showNegBubbles` honoured and kept on save), no connecting line. Scores unchanged |
| 2026-11-02 | trivial | Charts: a 3-D pie (`c:pie3DChart`) draws as a disc tilted by its `c:view3D` with a shaded side wall (PowerPoint's PDF at rotX 30: height/width 0.586, wall 0.114 of the width, ~0.55 × the slice colour) and is saved back as `c:pie3DChart`; it was a flat circle. Scores unchanged |
| 2026-11-02 | trivial | D0075: line-series legend keys use 23/18 of the text size and the plot stroke colour and width; square keys unchanged. Scores unchanged |
| 2026-11-02 | trivial | 3-D text and shape extrusions: the light rig stays in the scene while the camera turns, and a side's ambient light falls off as it turns edge-on. Up-facing sides under a 30° tilt and the three-point rig from the top come out at ~0.75 × the extrusion colour (PowerPoint's PDF: 0.75), not ~1.17. Percentages unchanged |
| 2026-11-15 | trivial | DeckCraft v0.19.0 version preparation; the SmartArt and WordArt display names become Diagram and Decorative Text in DeckCraft's own labels (#1981; the PowerPoint-matching empty-placeholder prompt still reads "Click icon to add SmartArt graphic"); wasm32 build fix (#1954); control-protocol method reference corrected (#2132). Parity estimates unchanged, not re-measured |
| 2026-11-02 | trivial | Reused slide content scales to the destination; picker thumbnails remain; parity estimates unchanged |
| 2026-10-22 | trivial | Animations shortfall: preview from the selected effect (Play From) is in. Percentages unchanged |
| 2026-10-17 | trivial | A word no longer breaks after `?`, `!`, `}` or `+` (a URL's query wraps at the edge as in PowerPoint 2016 for Windows), as it already didn't after `/` and `\`. Headline percentages unchanged |
| 2026-10-16 | trivial | Arrange shortfall: Align to Slide and Align Selected Objects are in the Align menu. Percentages unchanged |
| 2026-10-14 | minor | Community PR wave folded: one headline breadth row (84% over 191 features after `cargo xtask parity`; duplicate checklist rows removed), one row per feature area with the latest breadth and shortfalls, one Themes / Slide show / Views / Review / Automation bullet each (320 engine commands). SmartArt ready ~35% (Text Pane, 6e40335) moves the area mean to 62.8%; dimension and headline percentages unchanged |
| 2026-10-13 | minor | Shapes shortfall "text warp" narrowed to adjust handles: the Transform gallery applies a preset |
| 2026-10-14 | minor | Media remainder: Insert › Icons places Lucide stroke icons. 3-D models and stock content remain. Headline percentages unchanged; the checklist row stays missing |
| 2026-10-14 | trivial | Size and Position dialog. Command count 226 → 227. Breadth stays 79%, ready stays ~55%, UI stays ~60% |
| 2026-10-14 | trivial | 228 commands; Review lists previous and next comment. Breadth stays 79%; the comments checklist row stays D |
| 2026-10-14 | minor | Ecosystem evidence: six original starter decks. The dimension stays ~25% because PowerPoint's large gallery is still absent |
| 2026-10-14 | trivial | Working today: 227 commands. Breadth stays 79%, ready ~55%. The d556ff9 snapshot (226 commands, 27 dialogs) is unchanged |
| 2026-10-14 | trivial | Working today: 228 commands. Breadth stays 79%, ready ~55%. The d556ff9 snapshot (226 commands, 27 dialogs) is unchanged |
| 2026-10-14 | minor | What works today: Create New Theme Colors. The d556ff9 snapshot (226 commands, 27 dialogs) and the breadth / ready percentages are unchanged |
| 2026-10-14 | minor | What works today: Create New Theme Fonts. The d556ff9 snapshot (226 commands, 27 dialogs) and the breadth / ready percentages are unchanged |
| 2026-10-14 | trivial | Insert › Date and Time noted under what works today. The d556ff9 snapshot (226 commands, 27 dialogs) and the readiness percentages are unchanged |
| 2026-10-14 | trivial | Zoom dialog takes a percent or Fit. Breadth stays 79%; the zoom checklist row stays D |
| 2026-10-14 | trivial | Slide show evidence includes a visible go-to-slide number. Breadth stays 79% |
| 2026-10-14 | trivial | Slide show evidence includes custom show playback. Breadth stays 79% |
| 2026-10-14 | trivial | Slide show evidence includes presenter timer pause/reset, a local clock and notes size. Breadth stays 79% |
| 2026-10-14 | trivial | Slide show evidence includes See All Slides and zoom. Breadth stays 79% |
| 2026-10-13 | trivial | Essentials discoverability note: the command palette's Export failure (#79) is fixed; the ×0.95 discount stays for the menu bar and start screen |
| 2026-10-14 | minor | Design ▸ Effects noted under what works today. Percentages stay 79% / ~60% / ~55%. The d556ff9 snapshot and the menu measurement stay at 226 commands; the live registry is 227 |
| 2026-10-14 | minor | Slide Master Preserve and Title/Footers placeholders. Automation in "what works today" is 236 commands; the menu-bar measurement and the d556ff9 snapshot still count 226. Percentages unchanged |
| 2026-10-11 | minor | Animated GIF export (#171) moves the checklist's video/GIF row from missing to partial: P2 breadth 36% → 37%; overall breadth (79%), dimension scores and stage unchanged |
| 2026-10-14 | minor | Format Background picture and solid options noted under what works today. Percentages, the 226-command count and the d556ff9 dialog snapshot stay as they are |
| 2026-10-13 | trivial | Preview in editor scored done: breadth 79% → 80%, Animations area 79% → 85% |
| 2026-10-14 | trivial | Command count 227 → 229 (Paragraph dialog and Tabs). Breadth and ready percentages unchanged |
| 2026-10-14 | trivial | Command count 226 → 227 (Font dialog). Breadth and ready percentages unchanged |
| 2026-10-13 | minor | Views: Grid Options dialog landed (spacing, snap, display). Remaining in that row: New Window. Percentages unchanged |
| 2026-10-13 | minor | Shapes shortfall "text warp" narrowed: yellow adjust handles drag; the gallery and command remain |
| 2026-11-10 | trivial | Shapes blurb: action-button icons (Return, Information, Beginning, End, Document, Sound, Movie) drawn at PowerPoint's size and shading. Percentages unchanged |
| 2026-10-14 | trivial | Draw and hardware blurbs: pen pressure scales ink width when reported; percentages and hour ranges unchanged |
| 2026-10-10 | minor | Added the readiness-by-audience table: each number gets its own hours to ~95% (full 340–600, mainstream 150–250, essentials 50–90). The full number stays an additive weighted sum; no change to the percentages |
| 2026-10-10 | minor | Added the mainstream practitioner (~53%) and essentials user (~62%) numbers with written weights, discounts and user evidence. Features dimension recomputed from written area weights (66% judgement → 62.4% weighted mean), which moves ready for real work from ~56% to ~55%; stage unchanged |
| 2026-10-10 | minor | Stage checked against the core-workflow gate (all six pass); stays alpha |
| 2026-10-10 | major | Created from ROADMAP.md's "How far from full parity" and "Status" sections; full re-measure against PowerPoint for Mac 16.113.4 (Info.plist, lproj, menu dump), 226 commands, 191-row checklist (79%), weighted dimension table (~56% ready), hours recalibrated from git history |
