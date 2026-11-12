# Where DeckCraft falls short of PowerPoint

> **Last updated:** 2026-11-12 · **Change:** minor (D0339: an inner shadow on a see-through fill is drawn at the fill's strength, as measured in PowerPoint's export: lighter edges, a uniform interior tint. Scores unchanged.)
> **Last updated:** 2026-11-12 · **Change:** minor (D0334: PDF export writes rectangle path gradients as axial shadings; only outline path gradients rasterize. Scores unchanged.)
> **Last updated:** 2026-11-12 · **Change:** minor (D0332: in vector PDF export a shape with an outer shadow or glow keeps its fill, outline and text vector; only the blurred effect is a picture. D0336: an inner shadow is likewise a picture alone, between the vector fill and the vector outline. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** trivial (D0325: Verdana without the font draws in DejaVu Sans, its closest-width look-alike, where installed. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** minor (D0299: Arial Black without the font draws in its stand-in's black (900) weight, as heavy as PowerPoint draws it, not the stand-in's regular face; PDF export embeds a variable font's instance (Montserrat Black) under its own name instead of the default Thin instance. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** minor (D0291: closed "PDF export rasterizes slide artwork": slides export as vector shapes and real text, upstream #1470; the ranked list is now 14.)
> **Last updated:** 2026-11-11 · **Change:** minor (D0292: Georgia, Garamond, Book Antiqua and Palatino Linotype without the fonts draw in the closest serif stand-in, not a sans face. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** minor (D0290: measured serif families without the fonts draw in the closest serif stand-in, not a sans face. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** trivial (D0289: bullets and text in Zapf Dingbats without the font draw the Adobe ZapfDingbats encoding's shapes (◆ for "u", ✓ for "3"), as PowerPoint draws them, instead of the ASCII letters. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** trivial (D0278: Lucida Fax and Rockwell text lays out by PowerPoint's measured widths. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** minor (D0277: Lucida Sans Typewriter, Elephant, Franklin Gothic Book, Copperplate Gothic Bold, Broadway, Mistral, Stencil, Haettenschweiler and Century without the fonts take PowerPoint's measured advance widths. Scores unchanged.)
> **Last updated:** 2026-11-11 · **Change:** trivial (D0275: Wingdings 0x76 bullets draw four diamonds with PowerPoint's gap between them. Scores unchanged)
> **Last updated:** 2026-11-10 · **Change:** minor (D0273: Save As, Change File Type and Export list .pptm, .potx, .potm, .ppsx and .ppsm after .pptx. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** trivial (D0271: a tab that starts a line, including a wrapped one, takes a tab stop at that line's start position, so a stop at 0 puts the word after it at the left margin, as PowerPoint draws it. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** minor (D0270: `.ppt` footer and header metacharacters (`FooterMCAtom`, `HeaderMCAtom`) draw nothing, so master footers show no stray "*", and slide footers take the formatting of the text's own run, as PowerPoint draws them. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** trivial (D0269: Latin, Greek and Cyrillic text draws no contextual alternates, so "--" stays two hyphens and "->" stays a hyphen and greater-than, as PowerPoint draws them; so does text of punctuation alone such as "<-->". Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** minor (D0268: Calibri Light, Cambria, Consolas, Gill Sans MT, Lucida Console and Tw Cen MT without the fonts take PowerPoint's measured advance widths, with italic tables for Gill Sans MT and Tw Cen MT; the Cambria-narrower entry closes. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** minor (D0267: picture bullets are drawn, sized and placed as PowerPoint draws them; before, picture-bulleted paragraphs showed no bullet. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** minor (D0263: `.ppt` slides show no date or footer when their main master stores no date or footer placeholder, as PowerPoint draws them; the slide number still shows. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** trivial (D0258: Wingdings 0x76 bullets draw as PowerPoint-sized four diamonds on the baseline. Scores unchanged)
> **Last updated:** 2026-11-10 · **Change:** minor (D0253: `.ppt` slide-list placeholder text keeps the shape's own ruler margins, indents and tabs. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** trivial (D0257: a closing quote and spaces before an opening bracket allow a line break, as in PowerPoint and UAX #14 15.1 LB15a/b. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** minor (D0244: Arial Unicode MS without the font draws in the Arial stand-in, as PowerPoint draws it, instead of Carlito. Scores unchanged.)
> **Last updated:** 2026-11-10 · **Change:** trivial (D0250: centred lines are centred on their visible text, without trailing spaces before a line break or at the paragraph end, as PowerPoint draws them, in left-to-right and right-to-left paragraphs. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0232: RC4 CryptoAPI password-protected `.ppt` files open with their password from `file.open` and the CLI; no prompt in the app yet. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0225: `.ppt` paragraphs take picture bullets and numbering from their master's own `___PPT9` tag (`TextMasterStyle9Atom`), falling back to the document's. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0224: missing families with measured widths draw in the closest-width stand-in instead of Carlito. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0223: Segoe UI, Lucida Sans, Lucida Sans Unicode, Impact and Franklin Gothic Medium without the fonts take PowerPoint's measured advance widths, with italic tables for Segoe UI and Lucida Sans. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0222: Palatino Linotype, Bookman Old Style, Monotype Corsiva and Microsoft Sans Serif without the fonts take PowerPoint's measured advance widths. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0221: Garamond, Georgia, Book Antiqua, Century Gothic, Trebuchet MS, Aptos, Aptos Display and Arial Rounded MT Bold without the fonts take PowerPoint's measured advance widths, with italic tables where they differ. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0218: Verdana without the font takes PowerPoint's measured advance widths, like Comic Sans MS. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0219: Arial Black without the font takes PowerPoint's measured advance widths. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0207: `.ppt` slide placeholders keep their master placeholder's text anchor instead of taking the drawing defaults' `AnchorText`, so bullet lists start at the top as PowerPoint draws them. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0210: Comic Sans MS without the font takes PowerPoint's measured advance widths; new entry for the other Windows core fonts. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0220: Tahoma and Arial Narrow without the fonts take PowerPoint's measured advance widths. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0209: `.ppt` shapes and text boxes without their own (or master shape's) wrap mode wrap their text, ignoring the drawing defaults' `msowrapNone`. Tests `crates/ppt/src/tests_default_wrap.rs`. Scores unchanged.)
> **Last updated:** 2026-11-09 · **Change:** minor (D0200: `.ppt` timing-tree effects retain rotation degrees, scale factors and RGB dim after-effects; hide retains precedence. Legacy import remains partial; scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0199: .ppt date fields keep their format; scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0196: legacy `.ppt` motion-path animations retain their path text and timing, including after saving to `.pptx`. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0195: `.ppt` placeholders default to wrapping while retaining their own and master wrap modes; other drawing defaults still apply. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0193: `.ppt` text keeps its hard black shadow, including master text styles. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0189: `.ppt` decks keep their notes master and handout master; the legacy `.ppt` entry lists them as read. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0188: `.ppt` builds keep their sound from `AnimationInfoAtom`, resolved through the document sound collection; unknown or absent sounds leave the build silent. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0186: `.ppt` Set Up Slide Show reads explicit RGB and first-main-master scheme pen colours; undefined indices keep the default. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0183: `.ppt` pictures keep Grayscale, Black and White and Set Transparent Color; listed as read in the legacy `.ppt` entry. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0174: legacy `.ppt` linked movies and sounds import as linked media clips, retaining poster frames and playback flags. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0178: `.ppt` entrance, emphasis and exit effects are read from the PowerPoint 2002+ timing tree. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0175: legacy `.ppt` slides and notes pages show their footer row, including per-slide overrides and automatic date formats. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0176: `.ppt` builds keep their dim colour after the build and their by-word / by-letter text; the legacy `.ppt` entry drops dim colours. Scores unchanged.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0170: legacy `.ppt` import reads custom shows and Set Up Slide Show options; the entry lists them as read. Scores unchanged.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0171: `.ppt` embedded sounds become media and transitions and actions keep their sound and loop; sounds dropped from the legacy `.ppt` entry. Scores unchanged.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0169: `.ppt` text hyperlinks are read onto their runs (click and hover); the legacy `.ppt` entry drops them. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0180: legacy `.ppt` PICT pictures show their bitmaps and QuickTime JPEGs; the entry now lists only vector-only PICTs. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0167: legacy `.ppt` import reads slide comments (author, initials, text, date, position) from the slide's `___PPT10` tag; the entry lists them. Scores unchanged.)
> **Last updated:** 2026-11-08 · **Change:** minor (D0173: `.ppt` WordArt keeps its text, font and warp; the legacy `.ppt` entry now lists only its adjust values as left out. Scores unchanged.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0165: `.ppt` build animations are read; the legacy `.ppt` entry lists what stays out. Scores unchanged.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0163: `.ppt` shapes keep their click and hover actions (hyperlinks, slide jumps, programs, macros, custom shows, media) from [MS-PPT] InteractiveInfo and ExObjList records; the legacy `.ppt` entry drops them. Scores unchanged.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0162: legacy `.ppt` import reads slide transitions, their speed and click/timed advance; the entry no longer lists transitions. Scores unchanged.)
> **Last updated:** 2026-11-06 · **Change:** trivial (D0155: waterfall connector lines are drawn unless the file sets `connectorLines="0"`, in `tx1` lumMod 15% lumOff 85% (D9D9D9) at 0.75 pt. Scores unchanged.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0166: legacy `.ppt` header and footer settings are read; the automatic date format and per-slide overrides are not. Scores unchanged.)
> **Last updated:** 2026-11-06 · **Change:** minor (D0153: legacy `.ppt`/`.pot`/`.pps` import landed (upstream #1137); its entry now lists what it leaves out; checklist row M → P.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0164: `.ppt` tables open as tables; dropped from the legacy `.ppt` entry.)
> **Last updated:** 2026-11-07 · **Change:** minor (D0152: a rebuilt `chartEx` part keeps its theme override and its style part's title weight together; a title that sets `b="0"` stays regular over a bold style part. Scores unchanged.)

> **Last updated:** 2026-11-06 · **Change:** minor (D0140: Save/Save As keep .pptm/.potm/.ppsm macro-enabled, with their VBA project. Save As file-type list remains pending; scores unchanged.)
> **Last updated:** 2026-11-06 · **Change:** minor (D0144: consecutive lumMod/lumOff steps retain unrounded HSL; 21 lighter-theme tint samples match within one RGB level. Scores unchanged.)
> **Last updated:** 2026-11-06 · **Change:** minor (D0148: 3-D column and bar primary value axes omit automatic headroom; data maxima 5 and 90 end at 5 and 90. File bounds and units still win; chart scores unchanged.)

> **Last updated:** 2026-11-05 · **Change:** minor (D0139: PPTX library retains opaque VBA projects and exports .pptm/.ppsm/.potm with macro-enabled content types; plain formats omit VBA. Engine/UI macro saves remain pending; scores unchanged.)
> **Last updated:** 2026-11-05 · **Change:** trivial (D0138: substituted Webdings filled circles in metafile previews draw one em across, centred in their advance cell and 0.30 em above the baseline. Scores unchanged.)

> **Last updated:** 2026-11-04 · **Change:** minor (D0129: scRGB and HSL source coordinates and ordered transforms survive PPTX and native saves; RGB edits replace the source kind. Rendering parity is not assessed; scores unchanged.)

> **Last updated:** 2026-11-04 · **Change:** minor (D0123: authored field IDs and relationship-free field-local paragraph properties survive native and PPTX saves; missing or invalid IDs use deterministic fallback. XML tests only; rendering and scores unchanged)
> **Last reviewed:** 2026-10-30 · **Last updated:** 2026-11-06 · **Change:** trivial (D0146: Wingdings 0x6E bullets draw as PowerPoint-sized filled squares on the baseline. Scores unchanged) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)
> **Last reviewed:** 2026-10-30 · **Last updated:** 2026-11-06 · **Change:** trivial (D0150: Wingdings 0x6C bullets draw as PowerPoint-sized discs. Scores unchanged) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)
> **Last reviewed:** 2026-10-30 · **Last updated:** 2026-11-04 · **Change:** trivial (workflow-breaking regression fixed: Ctrl+C/X/V use the system clipboard again; #1414 to re-test on Windows; previous: trivial, run alternate language and reflection transforms survive saves; reused slide contents scale to the destination, picker thumbnails remain a gap; previous: trivial (locked No Fill and no-outline click-through regression coverage added; No Fill hit-testing follows resolved fill instead of the presence of a style (#1621); scores unchanged)) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)
> **Last reviewed:** 2026-10-30 · **Last updated:** 2026-11-04 · **Change:** trivial (D0121: chilly translucentPowder and dkEdge front-face lighting fitted to measured export colours; three-point matte and freezing unchanged. Scores unchanged) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)
> **Last updated:** 2026-11-04 · **Change:** minor (D0119: box and whisker charts below zero use automatic bounds at whole major units (-78..128 gives -100..150 by 50); file-given bounds and positive-data axes are preserved. Scores unchanged)
> **Last reviewed:** 2026-10-30 · **Last updated:** 2026-11-04 · **Change:** trivial (D0122: Carlito uses Calibri's measured PowerPoint underline (236/2048 em below baseline, 128/2048 em thick) in every style; other fonts keep their metrics. Scores unchanged) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)
> **Last reviewed:** 2026-10-30 · **Last updated:** 2026-11-04 · **Change:** trivial (D0128: table cell `a:cell3D` and `a:tcPr/a:extLst` survive saves. Scores unchanged) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)

Every known shortfall, one entry each, ranked by how much it stops someone who presents with
PowerPoint from switching. This is the work list: pick from the top. Numbers are summarized in
[target-app-parity.md](target-app-parity.md); the feature-by-feature scores are in
[parity-checklist.md](parity-checklist.md). Hours are Opus 5.5 agent wall-clock hours including
tests (calibration in [target-app-parity.md](target-app-parity.md#calibration-how-the-hours-were-derived)).
`B` marks a gap that blocks **beta**. None blocks **alpha**: all six core workflows pass the
[alpha gate](roadmap.md#alpha-gate-powerpoints-core-workflows).

When a gap closes, delete its entry, update the parity doc it points to, and add a line to the
revision history.

## Ranked: the top 14

| # | Gap | Category | Beta | Hours | Doc |
|---|---|---|:-:|---|---|
| 1 | PPTX corpus is only decks we author (no PowerPoint reference renders) | File format | B | 20–35 | [file-format-parity.md](file-format-parity.md) |
| 2 | Data loss and crashes on common paths (#60, #40, #59) | Stability | B | 6–12 | this file |
| 3 | PPTX round trip drops media playback options (#74) | File format | B | 2–4 | [file-format-parity.md](file-format-parity.md) |
| 4 | SVG pictures don't render (EMF/WMF do) | File format | B | 4–8 | [file-format-parity.md](file-format-parity.md) |
| 5 | No localization: English only | Localization | B (infra + 5 languages) | 55–90 | [localization-parity.md](localization-parity.md) |
| 6 | No printing | Feature | B | 5–8 | [file-format-parity.md](file-format-parity.md) |
| 7 | Fonts: only Regular, Bold and Italic faces (#69) | Feature | B | 3–5 | [ui-parity.md](ui-parity.md) |
| 8 | Image paste fails on Windows (#1414); Linux not re-checked | Feature | B | 2–4 | [ui-parity.md](ui-parity.md) |
| 9 | Presenter view isn't placed on the second display | Hardware | B | 3–5 | [slideshow-parity.md](slideshow-parity.md) |
| 10 | Animation Pane: 64 of ~190 effects, effect options (timeline and Play From done) | Feature | B (pane) | 7–13 | [animation-parity.md](animation-parity.md) |
| 11 | Charts: data grid editing, elements, `chartex` types | Feature | B (data, elements) | 12–20 | [parity-checklist.md](parity-checklist.md) |
| 12 | Format Shape pane thinner than PowerPoint's | UI/UX | B | 6–10 | [ui-parity.md](ui-parity.md) |
| 13 | No native macOS menu bar | UI/UX | B | 3–5 | [ui-parity.md](ui-parity.md) |
| 14 | Slides rasterize on the CPU; no performance baseline | Performance / hardware | | 15–30 | [hardware-parity.md](hardware-parity.md) |

## Stability

### Close discards an edited presentation without asking (#60)
- **Evidence:** issue #60 is open; quitting prompts, `file.close` doesn't. PR #75 was closed without merging.
- **Impact:** silent data loss on a common path. The worst kind of bug for a presentation app.
- **Estimate:** 0.5–1 h (a new prompt and its tests, since #75 was not merged). **Beta blocker.**

### Startup crashes on some Windows GPUs (#40, #59)
- **Evidence:** #59 (Intel UHD, access violation in `igvk64.dll` during Vulkan enumeration), #40
  (WordCraft, GridCraft and DeckCraft all fail on one Windows 11 PC). The DX12 default (#16) fixed
  AMD's `atio6axx.dll` crash only.
- **Impact:** the app never opens for those users.
- **Estimate:** 4–8 h (backend probing outside the process or a safe-mode fallback, a software
  renderer path). Needs a tester with the hardware. **Beta blocker.**

### Soak testing has no memory or timing budgets
- **Evidence:** `crates/engine/src/soak_tests.rs` runs seeded random command sequences over a
  ~100-slide deck (validity, selection, undo/redo exactness, bounded undo, save/reopen in both
  formats every 100 steps); `DECKCRAFT_SOAK_STEPS` runs it long. It found a chart `clamp` panic
  that blanked whole slides. `crates/ui-egui/src/ui_soak_tests.rs` drives the whole window with
  seeded random clicks, drags, keys (plain, Ctrl, Shift), typing and scrolling over the sample
  deck, checking document validity, bounded undo/journal/thumbnail/texture caches, zero caught
  command and render panics (`Session::panics_caught`, `deckcraft_render::panics_caught`) and a
  mean frame under 250 ms; 4 × 3000-action runs are clean.
- **Impact:** long-session crash rate is sampled in CI; RSS is not measured directly.
- **Estimate:** 1–2 h (RSS sampling per platform).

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
  hidden slide; slide-number and date fields; ink as freeform lines; `.glb` 3-D models; animation
  repeat, bounce end and triggers). Losses these checks found are fixed: notes- and handout-master
  text, authored field IDs and relationship-free field-local paragraph properties (D0123), paragraph default run properties (`defRPr`, including a link), action sounds, a run's
  inner shadow, reflection and soft edge, a bevel preset with no kept `sp3d`, and text Mouse Over
  actions. Explicit text effect lists, including empty lists, replace inherited effects and survive saving. Still open: media options (#74) and a corpus of decks from
  outside this repo. Missing-image pictures now retain their kind and formatting, draw a black
  device hairline and save without a fabricated image relationship. Shape lock flags now survive saving;
  enforcing partial locks such as noSelect and noTextEdit in the editor remains separate work.
  Custom geometry now retains guide formulas, XY/polar handles and arcs until geometry edits;
  resizing and rotation keep them. Adjustment-handle editing remains unimplemented (D0064).
  inner shadow, reflection and soft edge, a bevel preset with no kept `sp3d`, text Mouse Over
  actions, and the Run macro, Other presentation, OLE verb and No action settings (kept, never
  run). Still open: media options (#74) and a corpus of decks from
  outside this repo.
- **Impact:** the main reason to switch is "open my PowerPoint decks". Fidelity on real decks
  (corporate templates, SmartArt, `chartex` charts, embedded fonts, EMF) is still mostly unknown.
- **Estimate:** 20–35 h: grow the owned corpus in `storytold/photocraft-corpus` style, add render checks, have the owner open outputs in PowerPoint, fix
  what breaks. **Beta blocker.**

### Round trip loses media playback options (#74)
- **Evidence:** issue #74 (filed 2026-10-10 by an automated reviewer) is open: media playback options aren't written back. Animation rewind (#77) is fixed (PR #83 merged). Comment threads left with #70: the writer now emits
  the `p188` modern part next to the legacy one.
- **Impact:** a deck opened and saved silently loses show behaviour.
- **Estimate:** 2–4 h. **Beta blocker.**

### SVG pictures don't render
- **Evidence:** `crates/render/src/images.rs` decodes through `image` 0.25 (PNG, JPEG, WebP, GIF,
  TIFF, BMP), and EMF/WMF through `deckcraft-metafile` (ported from WordCraft: paths, fills, pens,
  pattern and hatch brushes, bitmaps and text; rectangle clip regions are applied, EMF+ only
  pictures play their EMF+ records; substituted Webdings filled-circle markers use one-em discs).
  Nothing reads SVG; PowerPoint's Insert Icons stores SVG with a PNG fallback.
- **Impact:** SVG icons show only their raster fallback, and SVG files can't be inserted.
- **Estimate:** 4–8 h (an SVG renderer through `resvg`-style crates).

### Legacy `.ppt` import is partial
- **Evidence:** `crates/ppt` opens PowerPoint 97–2003 files (slides, masters, text and styles, shapes,
  pictures, notes, slide transitions with their speed and advance timing, shape and text click/hover actions with their sounds, transition sounds, custom shows and Set Up Slide Show options, tables,
  build animations from each shape's `AnimationInfoAtom`, including dim after the build and by-word /
  by-letter text, slide comments, WordArt text with its font and preset warp, and PowerPoint 2002+ entrance, emphasis, exit and motion-path animations) but leaves out
  media commands and emphasis amounts, build sounds,
  chart element builds (they play as one object) and video; OLE objects and charts arrive as their preview pictures, WordArt warps lose their adjust values; PICT
  pictures show their bitmaps, QuickTime JPEGs and QuickDraw vector drawing (as EMF). The document's header and footer settings are read, but the automatic date
  pictures, notes, slide transitions with their speed and advance timing, shape click/hover actions, tables,
  build animations from each shape's `AnimationInfoAtom`, slide comments, and PowerPoint 2002+ entrance, emphasis, exit and motion-path animations) but leaves out
  media commands and emphasis amounts, build sounds, dim
  colours, chart element builds (they play as one object), text hyperlinks, sounds (including transition
  sounds) and video; OLE objects and charts arrive as their preview pictures, WordArt as plain text; PICT
  pictures show their bitmaps and QuickTime JPEGs, and their QuickDraw vector drawing as EMF (invert drawing, regions and fill patterns are approximated or left out). The document's header and footer settings are read, but the automatic date
  format (`formatId`) is not mapped to `datetimeN`, and a per-slide `PerSlideHeadersFootersContainer`
  override is ignored. Only checked against decks built in tests and one outside lecture deck.
- **Impact:** old decks open and read correctly but lose some motion.
- **Estimate:** 6–12 h (extended timing, a corpus).

### No OpenDocument `.odp`
- **Evidence:** PowerPoint opens and saves `.odp`.
- **Impact:** LibreOffice users and public-sector exchange.
- **Estimate:** 12–20 h (read and write the common subset).

### No printing
- **Evidence:** checklist row "Print" is missing; PR #66 (browser print) is open.
- **Impact:** handouts and speaker notes are printed in many workplaces.
- **Estimate:** 5–8 h (print through the PDF path and each OS's print dialog). **Beta blocker.**

### No video export; the animated GIF has no transitions or builds
- **Evidence:** checklist row "Export video (MP4) / animated GIF" is partial: `file.export` writes
  an animated GIF with one frame per slide (#171), but there is no MP4/MOV export, and the GIF
  doesn't animate transitions or build animations.
- **Impact:** sharing a talk as a video is a common request.
- **Estimate:** 10–16 h (render the timeline frame by frame, which the GIF can then reuse for
  transitions and builds; an H.264 encoder is the hard part, FilmCraft has one to copy).

### Embedded MicroType Express font subsets aren't drawn
- **Evidence:** `p:embeddedFontLst` is read and written. A raw TrueType/OpenType face, or one inside an Embedded OpenType wrapper, is loaded and used to draw. A MicroType Express subset (`application/x-fontdata` with neither form) is kept and written back, and the text still uses a stand-in.
- **Impact:** decks that embed a MicroType subset reflow until that face is installed.
- **Estimate:** 3–5 h.

### Windows core fonts we can't ship lay out by measured widths, forty-five families so far
- **Evidence:** PowerPoint always has the fonts Windows installs. When one is missing here and has no
  metric-compatible twin, its text is drawn in Calibri (Carlito), which can be 15 % narrower: centred
  titles shift and lines that wrap in PowerPoint don't. `crates/fonts/src/core_widths.rs` holds
  advance widths measured from PowerPoint's PDF export (1/1000 em, regular and bold, plus italic
  tables where PowerPoint's italic widths differ; other italics share the upright widths). Text in such a family keeps the substitute's outlines, centred in PowerPoint's advance, so
  breaking, alignment, tabs, autofit and carets use PowerPoint's widths. Covered: Comic Sans MS
  (39 govdocs/POI decks; `crates/text/tests/comic_sans_widths.rs`), Verdana (44 decks;
  `crates/fonts/tests/verdana_widths.rs`), Arial Black (48 decks; one table for every style, as
  PowerPoint embeds only the regular face; `crates/fonts/tests/arial_black_widths.rs`), Tahoma (78
  reference PDFs; drawn in Liberation Sans, ~1.5 % off before) and Arial Narrow (31; drawn in the
  generic fallback, far wider before), pinned by `crates/fonts/tests/tahoma_narrow_widths.rs`, and
  Garamond, Georgia, Book Antiqua, Century Gothic, Trebuchet MS and Aptos (with italic tables),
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
  Demibold face) and Rockwell (one table for every style), pinned by
  `crates/fonts/tests/fax_rockwell_widths.rs`.
  Some tables are sparse (only the characters PowerPoint's PDFs used); the rest scale the substitute.
  A measured family is drawn in the closest-width stand-in among its substitutes, Carlito, Liberation
  Sans and the default family (smallest |ln| of the width ratio), not in narrow Carlito, so Verdana
  and Comic Sans MS no longer look letter-spaced (`crates/fonts/tests/measured_stand_in.rs`).
  Verdana lists DejaVu Sans (the Bitstream Vera design, within ~1.1 % of its widths) first, so it
  draws in DejaVu Sans where that is installed (`crates/fonts/tests/verdana_dejavu_stand_in.rs`).
  Arial Black, black (900) in every style, takes its stand-in's black face or weight-900 instance
  (`crates/fonts/tests/heavy_family_stand_in.rs`).
  Measured serif families without other substitutes (Century Schoolbook, Century, Bookman Old Style,
  Lucida Fax, Rockwell, Elephant, Footlight MT Light, Felix Titling) choose only between Merriweather
  and Liberation Serif, so they stay serif (`crates/fonts/tests/serif_measured_stand_in.rs`); so do
  Georgia, Garamond, Book Antiqua and Palatino Linotype, which list those among their substitutes
  (`crates/fonts/tests/serif_substitutes_stay_serif.rs`).
- **Impact:** other missing Windows core families without a twin still wrap and centre on Carlito's widths.
- **Estimate:** under 1 h per family once its widths are measured from a PowerPoint PDF.

## Features

### Font weights beyond Regular, Bold and Italic (#69)
- **Evidence:** #69; the font database maps a family to four faces.
- **Impact:** Light, Medium and Semibold headings (common in modern templates) render wrong.
- **Estimate:** 3–5 h. **Beta blocker.**

### Image paste fails on Windows (#1414)
- **Evidence:** #53 is closed (PR #88 pastes an image-only clipboard as a picture); #1414 (Ctrl+V fails to paste external images on Windows) is open. From the egui 0.37 migration (#1350, v0.11.1) to 0.15.0 the desktop build left out eframe's `clipboard` feature, so egui simulated a clipboard inside the app and Ctrl+V never read the system clipboard on any platform. Fixed 2026-11-01, as is a browser's Copy Image on Linux, which pasted its link because Ctrl+V preferred any text over the picture. #1414 may have either cause: re-test on Windows.
- **Impact:** copy-paste of screenshots is a core workflow.
- **Estimate:** 2–4 h. **Beta blocker.**

### Charts: data grid, elements and the newer chart types
- 3-D column and bar primary value axes omit 5% headroom, rounding the data maximum to the
  major unit while keeping its existing automatic choice; 2-D charts and secondary axes
  retain their existing scaling (D0148).
- Series and per-point pie explosion now draws and survives saves, including doughnuts. Imported
  pie3D and of-pie series retain explosion but still use the flat pie renderer; separate 3-D pie
  geometry and of-pie layouts remain open. Existing chart scores are unchanged.
- Line-series legend keys use the series stroke, 23 pt long at 18 pt text, with the series marker centred and capped at size 7 (D0077).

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
  Horizontal value axes keep the older, unmeasured rule.
- A category axis hidden in the file (`c:tickLblPos val="none"` or `c:delete`) draws no labels and saves
  `tickLblPos none`; the empty label band is not yet reclaimed for the plot (D0134).
- Box and whisker charts include the lowest whisker or outlier in automatic axis scaling;
  negative bounds align with the major unit, while file-given bounds are kept (D0119).
- 2-D column, bar, line and area charts (automatic layout, no `c:manualLayout`) place the plot as PowerPoint does: 6.5 pt
  outer padding (10.5 pt right), a value-label gutter of the widest label plus 0.93 x the text size,
  half a label above the top gridline, a 1.84 x text-size category band and a 0.82 x gap to the
  legend (fitted to two PowerPoint PDF exports). Horizontal bar charts keep their older gutters;
  scatter, bubble, stock and surface charts, and charts that draw axis labels with no text size
  of their own, keep the older 4 % inset until measured.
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
  `Series.secondary_axis`) and is not written back when the chart is rebuilt.
  An unchanged chart's embedded workbook now survives save (#335); editing the chart still
  drops it rather than writing a stale spreadsheet. The workbook and other retained chart parts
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
- **Impact:** a PowerPoint diagram edited in DeckCraft changes look.
- **Estimate:** 6–10 h.

### Animation Pane, effect count and preview
Animations ▸ Preview and the pane's Play All play the current slide's animations on the editor
canvas (Escape or a click stops them); with an effect selected the pane's button reads Play From
and starts at that effect. The pane has an advanced timeline with draggable bars
(`crates/ui-egui/src/panels/animtimeline.rs`). Still open: most of the effect gallery. Detail in
[animation-parity.md](animation-parity.md). 7–13 h; the pane is a
**beta blocker**.

### Interactive decks: media-action links, audio-triggered effects and click boxes
- **Evidence:** the slide show plays click-triggered animations, keeps each slide's state across
  visits and ignores shapes an animation has hidden (`crates/anim/src/interact.rs`). Still open,
  found by running three classroom game decks (Jeopardy-style boards, hide-and-reveal, score
  counters): a click on a shape whose action is "play sound" (`ppaction://media`, 126 and 486
  shapes in two decks) does nothing; triggers that start on `onStopAudio` or `begin` conditions are
  not read as triggers. Slide-show click targets follow each shape's geometry (preset or custom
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
  layout. Left: the view draws it in the interface font (sizes, colours and weights kept).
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
  front faces fitted to PowerPoint); contours draw as a band round the face outline (not round the extruded silhouette); Format Shape ▸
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
  back, which PowerPoint does not.
- **Estimate:** 1–2 h (bundle openly licensed dictionaries; under 1 h for the AutoFormat option).

### Equations
- **Evidence:** checklist row missing; PR #55 (OMML editor, +10.5k lines) is open.
- **Estimate:** 3–6 h to review, land and round-trip.

### Smaller missing rows
Zoom: live thumbnails, the zoom-in animation and the native `p166:sldZm` element (3–5 h;
`insert.zoom` makes linked pictures with Return to Zoom), reuse slides pane with thumbnails
(1–2 h; `slide.reuseList` picks which slides of a file to insert, #1103; reused content now fits the destination size), laser pointer from the presenter window (1–2 h),
artistic effects (3–6 h for the other 15 of 22; 7 approximated; all imported imgLayer effects and opaque originals round-tripped), remove
background (6–10 h; needs a model or a classical matte), insert screenshot (2–3 h), record
audio/screen and record slide show (8–12 h), compare presentations beyond accepting and rejecting each revision, or all (#850; per-object accept and reject, markers on the slide: 2–4 h), password protection (4–6 h, ECMA-376
agile encryption and an open-password prompt; RC4 CryptoAPI `.ppt` files already open given the password), ink to text and math beyond Ink to Shape (6–10 h), 3-D models and stock content
(6–10 h; Insert › Icons places a Lucide stroke set).

## UI/UX

Detail in [ui-parity.md](ui-parity.md).

- **No native macOS menu bar.** `menus::menu_tree()` exists but nothing installs it. 3–5 h. **Beta
  blocker.**
- **Format Shape pane thinner than PowerPoint's** (Fill/Line/Effects/Size/Text Box pages, picture
  and texture options, 3-D). 6–10 h. **Beta blocker.**
- **File tab depth** (#76 landed the Backstage): no online templates, cloud places, printer
  choice, video/GIF/CD exports or document protection. 4–8 h for the parts that need no cloud.
- **Window chrome** (#71 macOS controls misaligned, #26 GNOME title bar, #41 system light/dark).
  2–4 h.
- **Icon consistency across Craft apps** (#73, #56). 2–4 h.
- **Dialogs**: 42 dialogs vs PowerPoint's ~60. In since the d556ff9 count of 27: Font, Paragraph
  and Tabs, Columns, Bullets and Numbering, Find and Replace, Replace Fonts, Action Settings, Size and
  Position, Date and Time, Photo Album (Edit Photo Album reopens it), Create New Theme Colors and
  Create New Theme Fonts (each edits the open master's scheme, not a saved library; theme fonts
  are latin only), Grid Options, AutoCorrect and Paste Special. Format Background picture options
  are pane controls on `design.background`, not another dialog. Still missing: Print, Insert
  Object…. 4–8 h.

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

- **English only, no string catalog** (#15, #30; Ukrainian PR #34 open). PowerPoint for Mac ships
  26 languages. Infrastructure 8–14 h, then 3–16 h per language plus native review. Beta needs the
  infrastructure and at least Simplified Chinese, Spanish, French, German and Japanese (~30–45 h).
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
