# PowerPoint feature checklist

> **Last updated:** 2026-12-04 · **Change:** minor (D0766 (from storytold/deckcraft#435): Password protection re-scored M → P: password-protected `.pptx` and `.ppt` open through a Password dialog; no encryption on save; earlier: D0514: perspective 3-D vertical value axes choose automatic units from the projected axis length with 1.6 label-size spacing; right-angle axes, horizontal bars and explicit bounds and units retain their behavior. Scores unchanged.)

> **Last updated:** 2026-11-14 · **Change:** minor (D0482: `.ppt` text boxes use 0.1 in horizontal and 0.05 in vertical inset defaults when neither the shape nor its master stores a value; rectangles retain drawing defaults. Top/bottom follow the same rule for consistency and remain unverified against renders. Scores unchanged.)

> **Last updated:** 2026-11-14 · **Change:** minor (D0481: `.ppt` placeholders skip the automatic bullet hang and keep resolved margins and indents; plain text boxes retain their automatic hang. Legacy import remains partial; scores unchanged.)

> **Last updated:** 2026-11-14 · **Change:** minor (D0460: kerned Tahoma, Verdana, Century Gothic and Trebuchet MS runs use measured PowerPoint PDF pair adjustments, including Trebuchet MS bold; distinct italic styles remain unkerned. Scores unchanged.)

> **Last updated:** 2026-11-12 · **Change:** minor (D0353: Wingdings bullets with no measured mapping draw their standard Unicode symbol (droplet, star, check box, arrows), not a round dot. Scores unchanged; earlier: D0291: Export to PDF P → D: slides export as vector shapes and real text, upstream #1470. P0 92 → 93 %, Files 78 → 82 %; earlier: D0275: Wingdings 0x76 bullets draw four diamonds with PowerPoint's gap between them. Scores unchanged; earlier: D0273: Save As, Change File Type and Export list .pptm, .potx, .potm, .ppsx and .ppsm after .pptx. Scores unchanged)

> **Last updated:** 2026-11-06 · **Change:** minor (D0140: Save/Save As keep .pptm/.potm/.ppsm macro-enabled, with their VBA project. Save As file-type list remains pending; scores unchanged; earlier: D0144: consecutive lumMod/lumOff steps retain unrounded HSL; 21 lighter-theme tint samples match within one RGB level. Scores unchanged; earlier: D0148: 3-D column and bar primary value axes omit automatic headroom; data maxima 5 and 90 end at 5 and 90. File bounds and units still win; chart scores unchanged)

> **Last updated:** 2026-11-13 · **Change:** trivial (D0421: radar charts draw their rings and spokes in the axes' own gridline format, else 868686 on an unformatted imported chart, and size the radius from the measured category labels with PowerPoint's small gaps (108.9 pt measured, ~108 now; was ~95). Scores unchanged; earlier: D0139: PPTX library retains opaque VBA projects and exports .pptm/.ppsm/.potm with macro-enabled content types; plain formats omit VBA. Engine/UI macro saves remain pending; scores unchanged; earlier: D0138: substituted Webdings filled circles in metafile previews draw one em across, centred in their advance cell and 0.30 em above the baseline. Scores unchanged)

> **Last updated:** 2026-11-05 · **Change:** minor (D0133: marker-style radar charts draw automatic series markers and retain their radar style on PPTX save. Scores unchanged; earlier: D0129: scRGB and HSL source coordinates and ordered transforms survive PPTX and native saves; RGB edits replace the source kind. Rendering parity is not assessed; scores unchanged)

> **Last updated:** 2026-11-04 · **Change:** minor (D0119: box and whisker charts below zero use automatic bounds at whole major units (-78..128 gives -100..150 by 50); file-given bounds and positive-data axes are preserved. Scores unchanged)


> **Last updated:** 2026-11-10 · **Change:** minor (D0258: Wingdings 0x76 bullets draw as PowerPoint-sized four diamonds. Scores unchanged; earlier: D0121: chilly translucentPowder and dkEdge front-face lighting fitted to measured export colours; three-point matte and freezing unchanged. Scores unchanged; earlier: D0122: Carlito uses Calibri's measured PowerPoint underline (236/2048 em below baseline, 128/2048 em thick) in every style; other fonts keep their metrics. Scores unchanged)

> **Last updated:** 2026-11-02 · **Change:** minor (D0075: line legend keys use series strokes; chart elements remain P and scores unchanged; earlier: D0074: chart marker symbols drawn and sizes kept; scores unchanged; earlier: slide master placeholder animation switch preserved; playback and scores unchanged)
> **Generated:** 2026-10-14 (Pictures styles and borders reviewed 2026-10-31 after the missing-image framing fix, remains D; bullets/numbering remain D after empty-line marker review; summary by `cargo xtask parity`; rows re-scored by the 2026-10-14 community PR wave, duplicate Thesaurus, AutoCorrect, Artistic effects and Corrections rows folded; Preview in editor re-scored 2026-10-13; earlier rows re-scored 2026-10-10 against PowerPoint for Mac 16.113.4; video/animated GIF row re-scored 2026-10-11, #171) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)
> **Generated:** 2026-10-14 (chart styles and colours reviewed 2026-10-31, remain P; bullets/numbering remain D after empty-line marker review; summary by `cargo xtask parity`; rows re-scored by the 2026-10-14 community PR wave, duplicate Thesaurus, AutoCorrect, Artistic effects and Corrections rows folded; Preview in editor re-scored 2026-10-13; earlier rows re-scored 2026-10-10 against PowerPoint for Mac 16.113.4; video/animated GIF row re-scored 2026-10-11, #171) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)

> **Last updated:** 2026-10-31 · transition inheritance covered; existing D scores unchanged.

> **Last updated:** 2026-11-09 · Legacy `.ppt` import (#239): the row moves from M to P and lists what the import leaves out, as `docs/gaps.md` does. Files 76% → 78%.
>
> **Previously (2026-11-03):** Community PR wave 10: reflection transforms survive resaves (row stays P, rendering partial); Reuse Slides fits the destination size and brings referenced custom table styles (row stays P, picker has no thumbnails); Compress Pictures measures grouped pictures at displayed size (stays D). Scores unchanged.
>
> **Previously (2026-11-02):** Tiled picture fills keep their size in scaled groups and upright tiles (#1693); Picture and texture fill row remains P. Scores unchanged.
>
> **Previously (2026-11-01):** Locked-shape and no-outline regressions added for #1621; fill row re-assessed: remains D; No Fill hit-testing now follows resolved appearance. Scores unchanged.

The summary between `<!-- SUMMARY -->
**Weighted breadth parity: 84%** over 196 features.

| Priority | Features | Done | Partial | Missing | Parity |
|---|---|---|---|---|---|
| P0 | 73 | 63 | 10 | 0 | 93% |
| P1 | 66 | 45 | 17 | 4 | 81% |
| P2 | 57 | 19 | 29 | 9 | 59% |

| Area | Parity |
|---|---|
| Application shell | 81% |
| Files | 84% |
| Slides | 92% |
| Views | 98% |
| Masters & themes | 92% |
| Shapes | 91% |
| Format | 83% |
| Arrange | 100% |
| Text | 83% |
| Tables | 97% |
| Charts | 69% |
| SmartArt | 50% |
| Pictures | 60% |
| Media | 67% |
| Transitions | 100% |
| Animations | 85% |
| Slide show | 68% |
| Review | 70% |
| Draw | 50% |
| Undo & clipboard | 100% |
| Automation (✱) | 100% |
| Platforms (✱) | 67% |

Open P0 items: Contextual tabs (Shape Format, Picture Format, Table Design/Layout, Chart Design), Format Shape pane, Font, size, bold, italic, underline, strikethrough (Carlito underline matches Calibri; only Regular/Bold/Italic faces, #69), Edit chart data, Crop (and crop to shape, aspect ratio), Paste image from clipboard (fails on Windows, #1414, re-test after the 2026-11-01 OS-clipboard fix), Audio/video playback in the show (WMA/WMV not decodable yet), Animation pane (reorder, timing), Presenter view (notes, next slide, timer), macOS, Windows, Linux builds.

**Headless ([RFC-0052](https://github.com/storytold/craft-contrib/blob/main/rfcs/0052-headless-reach.md)): 0 yes, 0 no (window 0, os 0, engine-gap 0), 0 partial, 196 unknown.** The rows name no command ids yet, so none can be `yes`. A row may add a fifth `Headless` cell, `no (<reach>)` or `partial (<reach>)` with a reach of `window`, `os` or `engine-gap`; a row without one is `unknown`.

## Rows

| Area | Feature | Priority | Status | Headless |
|---|---|---|---|---|
| Application shell | Start screen (new, templates/themes, recent) | P0 | D |
| Application shell | Ribbon with Home/Insert/Draw/Design/Transitions/Animations/Slide Show/Review/View tabs | P0 | D |
| Application shell | Contextual tabs (Shape Format, Picture Format, Table Design/Layout, Chart Design) | P0 | P |
| Application shell | Quick Access toolbar / title bar commands | P1 | D |
| Application shell | Native menu bar (macOS) with every command | P1 | M |
| Application shell | Command palette / Tell me search | P1 | D |
| Application shell | Keyboard shortcuts for every common command | P0 | D |
| Application shell | Status bar (slide counter, notes, comments, views, zoom) | P0 | D |
| Application shell | Light and dark appearance | P1 | D |
| Application shell | Multiple open presentations | P1 | P |
| Application shell | Preferences (autosave, units, defaults) | P2 | P |
| Files | New blank presentation | P0 | D |
| Files | Native file format (open/save; chart package parts retained, `crates/engine/tests/it/chart_native.rs`) | P0 | D |
| Files | Open PowerPoint .pptx | P0 | D |
| Files | Save as PowerPoint .pptx | P0 | D |
| Files | Open/save .potx/.ppsx/.pptm variants (.potx/.ppsx open and save; .pptm/.ppsm/.potm engine saves retain VBA and write their content types; Save As, Change File Type and Export list all six) | P2 | P |
| Files | Legacy .ppt (binary) import (`crates/ppt`; includes motion-path animations, text-box inset defaults, title-master footer text and gamma-2.2 mirrored gradients; import remains partial) | P2 | P |
| Files | Legacy .ppt (binary) import (`crates/ppt`; includes motion-path animations and placeholder bullet positioning; import remains partial) | P2 | P |
| Files | Save as template | P1 | D |
| Files | Autosave and crash recovery | P0 | D |
| Files | Document properties | P2 | D |
| Files | Export to PDF (slides, notes pages, handouts; vector artwork and real text, links, bookmarks) | P0 | D |
| Files | Export slides as PNG/JPEG | P0 | D |
| Files | Export outline / RTF | P2 | D |
| Files | Save as Picture Presentation (.pptx where each slide is one picture) | P2 | D |
| Files | Export video (MP4) / animated GIF (GIF: one frame per slide, no transitions; no video) | P2 | P |
| Files | Print (slides, handouts, notes, outline) | P1 | M |
| Files | Password protection (open only; no encryption on save) | P2 | P |
| Files | Reuse slides from another file | P1 | P |
| Files | Drag and drop files onto the window | P1 | D |
| Files | OpenDocument .odp open/save | P2 | P |
| Slides | New slide by layout | P0 | D |
| Slides | Duplicate, delete, hide slides | P0 | D |
| Slides | Reorder slides (thumbnails, sorter) | P0 | D |
| Slides | Sections (add, rename, remove, move, collapse) | P1 | D |
| Slides | Slide layouts (11 standard) | P0 | D |
| Slides | Reset slide | P1 | D |
| Slides | Slides from outline | P2 | D |
| Slides | Copy/paste slides between decks | P1 | P |
| Slides | Zoom (summary, section and slide zoom) | P2 | P |
| Views | Normal view (thumbnails, slide, notes) | P0 | D |
| Views | Outline view | P1 | D |
| Views | Slide Sorter | P0 | D |
| Views | Notes Page | P1 | D |
| Views | Reading View | P1 | D |
| Views | Zoom, fit to window | P0 | D |
| Views | Rulers, gridlines, guides | P1 | D |
| Views | Smart guides | P1 | D |
| Views | Grayscale / black and white view | P2 | D |
| Views | New window / arrange windows | P2 | P |
| Masters & themes | Slide Master view (edit master and layouts; title/body text inheritance corrected) | P0 | D |
| Masters & themes | Insert/rename/delete layouts, insert placeholders | P1 | D |
| Masters & themes | Handout and Notes masters | P2 | M |
| Masters & themes | Built-in themes (original designs) | P0 | D |
| Masters & themes | Theme variants | P1 | D |
| Masters & themes | Colour schemes (built-in and custom; system colours retained on save; chained luminance tints retain precision) | P0 | D |
| Masters & themes | Font schemes (built-in and custom) | P0 | D |
| Masters & themes | Effect schemes / background styles | P2 | P |
| Masters & themes | Format background (solid, gradient, picture, pattern) | P0 | D |
| Masters & themes | Hide background graphics | P1 | D |
| Masters & themes | Slide size (16:9, 4:3, presets, custom) | P0 | D |
| Masters & themes | Header & footer (date, slide number, footer) | P1 | D |
| Masters & themes | Browse themes from .pptx/.thmx | P2 | D |
| Masters & themes | Designer layout suggestions (offline) | P2 | M |
| Shapes | Preset shapes (lines, rectangles, basic, arrows, equation, flowchart, stars, callouts) | P0 | D |
| Shapes | Action buttons | P2 | D |
| Shapes | Adjustment handles | P0 | D |
| Shapes | Connectors (straight, elbow, curved) | P0 | D |
| Shapes | Connector glue to connection sites | P1 | D |
| Shapes | Freeform, curve and scribble tools | P1 | D |
| Shapes | Edit points | P1 | P |
| Shapes | Merge shapes (union, combine, fragment, intersect, subtract) | P1 | D |
| Shapes | Change shape | P1 | D |
| Shapes | Text boxes | P0 | D |
| Shapes | WordArt | P1 | P |
| Shapes | Text warp transforms | P2 | P |
| Shapes | Shape quick styles | P1 | D |
| Shapes | Set as default shape | P2 | D |
| Format | Solid fill and transparency (No Fill interiors pass clicks through, #1621) | P0 | D |
| Format | Gradient fill (linear, radial, rectangular, path) | P0 | D |
| Format | Picture and texture fill | P1 | P |
| Format | Pattern fill | P2 | P |
| Format | Line colour, width, dash, compound, cap, join | P0 | D |
| Format | Arrowheads | P0 | D |
| Format | Shadow (outer, inner, presets) | P1 | D |
| Format | Reflection, glow, soft edges (shape effect DAG retention reviewed 2026-11-03; graph rendering pending) | P2 | P |
| Format | Bevel and 3-D rotation | P2 | P |
| Format | Format Painter | P1 | D |
| Format | Format Shape pane | P0 | P |
| Arrange | Size and position (exact), lock aspect ratio | P0 | D |
| Arrange | Rotate and flip | P0 | D |
| Arrange | Bring forward / send backward / to front / to back | P0 | D |
| Arrange | Align and distribute | P0 | D |
| Arrange | Group, ungroup, regroup | P0 | D |
| Arrange | Selection pane (names, visibility, order) | P1 | D |
| Arrange | Nudge, duplicate with repeat offset | P1 | D |
| Arrange | Lock shapes | P2 | D |
| Arrange | Alt text | P1 | D |
| Text | In-place text editing (caret, selection, mouse, keyboard) | P0 | D |
| Text | Font colour, highlight (scRGB/HSL source identity reviewed 2026-11-04; remains D) | P0 | D |
| Text | Font, size, bold, italic, underline, strikethrough (Carlito underline matches Calibri; only Regular/Bold/Italic faces, #69) | P0 | P |
| Text | Superscript, subscript, caps, character spacing | P1 | D |
| Text | Change case, grow/shrink font, clear formatting | P1 | D |
| Text | Text outline and text effects | P2 | P |
| Text | Paragraph alignment, indents, spacing, line spacing | P0 | D |
| Text | Bullets and numbering (including gray empty-line markers while editing; Wingdings 0xA8 / Wingdings 2 0xA4 squares, Wingdings 0x6C discs, Wingdings 0x76 four diamonds; other Wingdings codes draw their Unicode equivalents) | P0 | D |
| Text | Picture bullets, custom bullet symbols | P2 | P |
| Text | List levels (Tab / Shift+Tab) | P0 | D |
| Text | Tab stops | P2 | D |
| Text | Columns | P2 | D |
| Text | Vertical anchor, margins, wrap | P0 | D |
| Text | Autofit (shrink on overflow, resize shape) | P0 | D |
| Text | Text direction (rotated, stacked) | P1 | D |
| Text | Find and replace, replace fonts | P1 | P |
| Text | Spelling check | P1 | P |
| Text | AutoCorrect and smart quotes | P2 | P |
| Text | Thesaurus | P2 | P |
| Text | Symbols and emoji | P1 | D |
| Text | Equations | P2 | M |
| Text | Hyperlinks (URL, slide, email) | P1 | D |
| Text | Date/time and slide number fields (authored IDs and field-local paragraph XML retained; D0123) | P1 | D |
| Text | Right-to-left and complex scripts | P1 | P |
| Text | East Asian text (CJK fonts, line breaking) | P1 | P |
| Tables | Insert table (grid picker, dialog) | P0 | D |
| Tables | Draw table | P2 | P |
| Tables | Table styles and style options | P0 | D |
| Tables | Insert/delete rows and columns | P0 | D |
| Tables | Merge and split cells | P1 | D |
| Tables | Distribute rows/columns, sizes | P1 | D |
| Tables | Cell fill, borders, margins, alignment | P1 | D |
| Tables | Keyboard navigation between cells | P0 | D |
| Charts | Insert chart (column, bar, line, area, pie, doughnut, scatter; exploded pie slices drawn and retained) | P0 | D |
| Charts | Insert chart (column, bar, line, area, pie, doughnut, scatter; 100% stacked line and area read/save/draw) | P0 | D |
| Charts | Other chart types (radar incl. lines-with-markers automatic symbols, stock, combo, waterfall, funnel, treemap, sunburst, histogram, box with automatic negative bounds at major units) | P2 | P |
| Charts | Edit chart data | P0 | P |
| Charts | Chart elements (title, legend with series-stroke line keys and capped markers, labels, axes without 3-D column/bar headroom, with hidden depth labels and with projected perspective value-axis spacing, gridlines on the value and category/X axes) | P1 | P |
| Charts | Chart styles and colours (chart theme override colours read, drawn and kept) | P2 | P |
| Charts | Chart elements (title, legend, labels, axes, gridlines) | P1 | P |
| Charts | Chart styles and colours (chart theme override colours read, drawn and kept; marker symbols, sizes, fills, outlines and per-point overrides read/save/draw) | P2 | P |
| SmartArt | Insert SmartArt (lists, processes, cycles, hierarchy) | P1 | P |
| SmartArt | Text pane and layout switching | P2 | P |
| Pictures | Insert picture (PNG, JPEG, GIF, WebP, BMP, TIFF) | P0 | D |
| Pictures | SVG pictures | P1 | M |
| Pictures | Crop (and crop to shape, aspect ratio) | P0 | P |
| Pictures | Corrections, colour, transparency (recolor and Set Transparent Color done; sharpen/soften and colour temperature rendering pending; imported imgLayer effects and originals retained, reviewed 2026-11-01) | P1 | P |
| Pictures | Artistic effects | P2 | P |
| Pictures | Remove background | P2 | M |
| Pictures | Picture styles and borders | P1 | D |
| Pictures | Change / reset picture | P1 | D |
| Pictures | Compress pictures | P2 | D |
| Pictures | Paste image from clipboard (fails on Windows, #1414, re-test after the 2026-11-01 OS-clipboard fix) | P0 | P |
| Pictures | Insert screenshot | P2 | M |
| Media | Insert audio (any common format) | P0 | D |
| Media | Insert video | P1 | D |
| Media | Audio/video playback in the show (WMA/WMV not decodable yet) | P0 | P |
| Media | Trim, fade in/out, volume, loop, play across slides | P2 | D |
| Media | Record audio / screen recording | P2 | M |
| Media | Icons, 3-D models, stock content | P2 | M |
| Media | Embedded objects (OLE): insert; foreign objects kept on round trip | P2 | P |
| Transitions | Transition gallery (fade, push, wipe, split, cover, uncover, zoom, morph…) | P0 | D |
| Transitions | Effect options and duration, including layout/master inheritance | P0 | D |
| Transitions | Advance on click / after time, apply to all | P0 | D |
| Transitions | Transition sounds | P2 | D |
| Transitions | Morph | P1 | D |
| Animations | Entrance, emphasis, exit effects | P0 | D |
| Animations | Motion paths | P1 | P |
| Animations | Effect options, start (on click/with/after), duration, delay | P0 | D |
| Animations | Animation pane (reorder, timing) | P0 | P |
| Animations | By-paragraph text builds (layout/master timing and slide master placeholder animation switch kept on save; playback unchanged) | P1 | D |
| Animations | Triggers (separate click steps and paragraph builds round-trip; `crates/pptx/tests/it/trigger_steps.rs`) | P2 | D |
| Animations | Animation Painter | P2 | D |
| Animations | Preview in editor | P1 | D |
| Slide show | Full-screen show from start / current | P0 | D |
| Slide show | Navigation (keys, click, go to slide, blank screen) | P0 | D |
| Slide show | Presenter view (notes, next slide, timer) | P0 | P |
| Slide show | Pen and highlighter ink during the show | P1 | P |
| Slide show | Laser pointer | P2 | P |
| Slide show | Rehearse timings | P2 | D |
| Slide show | Custom shows | P2 | D |
| Slide show | Set up show (loop, kiosk, without animation) | P1 | D |
| Slide show | Record slide show (narration) | P2 | M |
| Slide show | Multi-monitor presenting | P1 | M |
| Review | Comments (add, reply, resolve, delete) | P1 | D |
| Review | Accessibility checker | P2 | D |
| Review | Compare presentations | P2 | P |
| Review | Track changes / version history | P2 | M |
| Draw | Ink pens, highlighter, eraser | P1 | P |
| Draw | Ink to shape / text | P2 | P |
| Undo & clipboard | Unlimited undo/redo | P0 | D |
| Undo & clipboard | Cut, copy, paste shapes and slides | P0 | D |
| Undo & clipboard | Paste special (keep formatting, picture, text only) | P1 | D |
| Automation (✱) | Every command scriptable (CLI, control channel, MCP; remote reply IDs, envelopes and framing validated, #718) | P0 | D |
| Automation (✱) | Headless rendering and conversion | P0 | D |
| Platforms (✱) | macOS, Windows, Linux builds | P0 | P |
| Platforms (✱) | Web (WASM) build | P1 | D |
| Platforms (✱) | BSD build | P2 | P |

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-12-01 | minor | D0743: chart series lines, borders, gridlines and axes draw their `a:prstDash`/`a:custDash` dash and keep it on save (storytold/deckcraft#2463); chart elements remain P |
| 2026-12-01 | minor | D0732: Save as Picture Presentation added (P2, done; from storytold/deckcraft#2097) |
| 2026-11-29 | trivial | D0686: bevelled shapes draw no soft edge, and `rotWithShape="0"` reflections mirror below the shape's page bounding box, as PowerPoint draws them; row stays P |
| 2026-11-15 | minor | D0514: perspective 3-D vertical value axes choose automatic units from the projected axis length with 1.6 label-size spacing; right-angle axes, horizontal bars and explicit bounds and units retain their behavior. Scores unchanged. |
| 2026-11-15 | minor | D0513: hidden 3-D series-axis labels are preserved and omitted from rendering; chart elements remain P. |
| 2026-11-15 | minor | D0512: missing Impact prefers installed Anton for its heavy condensed design; measured advances and fallback substitutes (Arial Black included) stay unchanged. Scores unchanged. Tests `crates/fonts/tests/impact_look_alike.rs`; text formatting remains P. |
| 2026-11-15 | minor | D0509: missing Palatino Linotype, Palatino and Book Antiqua prefer installed Domitian for their design; measured advances and fallback substitutes stay unchanged. Scores unchanged. Tests `crates/fonts/tests/palatino_look_alike.rs`; text formatting remains P. |
| 2026-11-15 | trivial | D0506: shape reflections draw at `stA` strength and mirror the shape's outline, lines/connectors and text; row stays P (blurred and picture reflections not re-measured) |
| 2026-11-14 | minor | D0496: Organization Chart boxes include half the 2 pt outline on each side of the measured fill; gaps preserve centre pitches and connectors end at shape edges. Scores unchanged. |
| 2026-11-14 | minor | D0492: `.ppt` mirrored gradients use smoothstep in gamma-2.2 light when fillShadeType has sigma and bit 3 set, or is absent; explicit sigma without bit 3 retains sRGB blending. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0488: `.ppt` title slides take literal footer text from their own master, leaving an absent FooterAtom empty. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0482: `.ppt` text boxes use 0.1 in horizontal and 0.05 in vertical inset defaults when neither the shape nor its master stores a value; rectangles retain drawing defaults. Top/bottom follow the same rule for consistency and remain unverified against renders. Scores unchanged. |
| 2026-11-14 | minor | D0481: `.ppt` placeholders skip the automatic bullet hang and keep resolved margins and indents; plain text boxes retain their automatic hang. Legacy import remains partial; scores unchanged. |
| 2026-11-14 | minor | D0460: kerned Tahoma, Verdana, Century Gothic and Trebuchet MS runs use measured PowerPoint PDF pair adjustments, including Trebuchet MS bold; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-14 | minor | D0457: kerned Garamond regular and bold runs use measured PowerPoint PDF pair adjustments; distinct italic styles remain unkerned. Scores unchanged. |
| 2026-11-13 | trivial | D0421: radar charts draw their rings and spokes in the axes' own gridline format, else 868686 on an unformatted imported chart, and size the radius from the measured category labels with PowerPoint's small gaps (108.9 pt measured, ~108 now; was ~95). Scores unchanged |
| 2026-11-12 | trivial | D0353: Wingdings bullet codes with no measured mapping draw their standard Unicode equivalent (the Unicode 7.0/13.0 Wingdings compatibility characters: droplet, snowflake, star, check boxes, wide arrows…) instead of a round dot; measured mappings unchanged. Tests `crates/text/tests/wingdings_unicode_bullets.rs`. Scores unchanged |
| 2026-11-11 | minor | D0291: Export to PDF P → D (vector artwork and real text, upstream #1470); P0 92 → 93 %, Files 78 → 82 %; other rows and scores unchanged |
| 2026-11-11 | trivial | D0275: Wingdings 0x76 (four-diamond ❖) bullets draw four separate diamonds, each 0.405 of the ornament box, with a cross-shaped gap 0.19 of the box between them, as PowerPoint's PDF export shows, instead of four half-box diamonds meeting at the centre. Tests `crates/text/src/tests_diamond_gap.rs`. Scores unchanged |
| 2026-11-10 | minor | D0273: Save As, Change File Type and Export list .pptm, .potx, .potm, .ppsx and .ppsm after .pptx. Scores unchanged. |
| 2026-11-10 | trivial | D0258: Wingdings 0x76 (four-diamond ❖) bullets, when the font is not installed, draw as four diamonds in an ink box 0.718 x 0.722 em of the bullet size, 0.088 em right of the bullet origin with its bottom on the baseline, as PowerPoint's PDF exports show, instead of the larger fallback glyph hanging below the baseline. Scores unchanged |
| 2026-11-09 | minor | D0200: `.ppt` timing-tree effects retain rotation degrees, scale factors and RGB dim after-effects; hide retains precedence. Legacy import remains partial; scores unchanged. |
| 2026-11-08 | minor | D0196: legacy `.ppt` motion-path animations retain their path text and timing, including after saving to `.pptx`. Scores unchanged. |
| 2026-11-08 | minor | D0174: legacy `.ppt` linked movies and sounds import as linked media clips, retaining poster frames and playback flags. Scores unchanged. |
| 2026-11-08 | minor | D0175: legacy `.ppt` slides and notes pages show their footer row, including per-slide overrides and automatic date formats. Scores unchanged. |
| 2026-11-06 | minor | D0153: Legacy .ppt (binary) import M → P (`crates/ppt`, upstream #1137). |
| 2026-11-06 | minor | D0140: Save/Save As keep .pptm/.potm/.ppsm macro-enabled, with their VBA project. Save As file-type list remains pending; scores unchanged. |
| 2026-11-06 | minor | D0148: 3-D column and bar primary value axes omit automatic headroom; data maxima 5 and 90 end at 5 and 90. File bounds and units still win; chart scores unchanged. |
| 2026-11-06 | trivial | D0150: Wingdings 0x6C (round) bullets, when the font is not installed, draw as a filled disc 0.566 em of the bullet size across, its centre 0.375 em above the baseline, as PowerPoint's PDF exports show, instead of a smaller look-alike glyph. Scores unchanged |
| 2026-11-06 | trivial | D0141: Wingdings 0xA8 and Wingdings 2 0xA4 bullets, when the font is not installed, draw as square frames standing on the baseline (0.718 em across with a 0.072 em stroke; 0.728 em across with a 0.192 em frame), as PowerPoint's PDF exports show. Scores unchanged |
| 2026-11-06 | minor | D0144: consecutive lumMod/lumOff steps retain unrounded HSL; 21 lighter-theme tint samples match within one RGB level. Scores unchanged. |
| 2026-11-05 | minor | D0139: PPTX library retains opaque VBA projects and exports .pptm/.ppsm/.potm with macro-enabled content types; plain formats omit VBA. Engine/UI macro saves remain pending; scores unchanged. |
| 2026-11-05 | trivial | D0138: substituted Webdings filled circles in metafile previews draw one em across, centred in their advance cell and 0.30 em above the baseline. Scores unchanged. |
| 2026-11-05 | trivial | D0133: marker-style radar charts draw automatic series markers and retain their radar style on PPTX save. Scores unchanged |
| 2026-11-04 | minor | D0129: scRGB and HSL source coordinates and ordered transforms survive PPTX and native saves; RGB edits replace the source kind. Rendering parity is not assessed; scores unchanged. |
| 2026-11-04 | trivial | D0121: chilly translucentPowder and dkEdge front-face lighting fitted to measured export colours; three-point matte and freezing unchanged. Scores unchanged |
| 2026-11-04 | trivial | D0122: Carlito uses Calibri's measured PowerPoint underline (236/2048 em below baseline, 128/2048 em thick) in every style; other fonts keep their metrics. Scores unchanged |
| 2026-11-04 | minor | D0123: authored field IDs and relationship-free field-local paragraph properties survive native and PPTX saves; missing or invalid IDs use deterministic fallback. XML tests only; rendering and scores unchanged |
| 2026-11-04 | trivial | D0118: Wingdings 0xA8 bullets map to U+25FB hollow squares. Scores unchanged |
| 2026-11-04 | minor | D0119: box and whisker charts below zero use automatic bounds at whole major units (-78..128 gives -100..150 by 50); file-given bounds and positive-data axes are preserved. Scores unchanged |
| 2026-11-03 | minor | D0102: shape effect DAGs, including empty graphs, retain ordered containers, references, attributes and colour transforms through PPTX saves and native JSON; effect edits supersede the source. Rendering and scores unchanged |
| 2026-11-03 | minor | D0095: line series honour no-line formatting; marker fills, outlines and per-point overrides read, render and round-trip, including marker-only legend keys. Scores unchanged |
| 2026-11-02 | minor | D0073: series and per-point pie explosion read, drawn and saved; offsets bounded to 0–400%. Scores unchanged |
| 2026-11-02 | trivial | D0077: line-series legend keys centre the series marker on the line, capped at size 7 with the plot outline; layout and plot unchanged. Scores unchanged |
| 2026-11-02 | trivial | D0075: line-series legend keys use 23/18 of the text size and the plot stroke colour and width; square keys unchanged. Scores unchanged |
| 2026-11-02 | minor | D0074: chart marker symbols and automatic per-series markers drawn at their point size; marker size retained on PPTX save. Scores unchanged |
| 2026-11-02 | minor | D0070: 100% stacked line and area charts normalize per category, use percentage axes and retain percentStacked grouping on PPTX save; aggregate scores unchanged |
| 2026-11-02 | trivial | Reflection transform/fade serialization retained; its P score stays because rendering remains partial |
| 2026-11-03 | trivial | Reuse Slides transfers referenced custom table styles; row remains P because other reuse behavior is still partial, summary scores unchanged |
| 2026-11-02 | trivial | Tiled picture fills keep their size in scaled groups and upright tiles (#1693); Picture and texture fill row remains P and summary scores are unchanged |
| 2026-11-02 | trivial | Picture compression uses displayed dimensions through nested group transforms; Compress pictures remains D and summary scores are unchanged |
| 2026-10-31 | trivial | No Fill interior hit-testing follows resolved fill (#1621); fill row remains D and summary scores are unchanged |
| 2026-11-02 | trivial | D0063: slide master placeholder animation switch (`p:sld/@showMasterPhAnim`) survives PPTX and native saves, preserving explicit false, true and absence. Playback and scores unchanged |
| 2026-11-01 | minor | D0049: layout/master animation timing kept on save; missing targets drop the timeline. Existing D score and playback unchanged |
| 2026-11-01 | minor | Shape lock flags survive PPTX and native saves; Size and Position remembers each shape’s aspect setting (D0036). Scores unchanged |
| 2026-11-01 | minor | Theme system colour names and RGB fallbacks survive PPTX save; editing a slot drops only its system name (D0037). Scores unchanged |
| 2026-11-01 | minor | Title and body-class placeholders stop at master text styles instead of inheriting presentation default italics; other-style and table behavior unchanged. Scores unchanged |
| 2026-10-31 | trivial | Missing-image pictures retain their kind and draw a device hairline. Picture styles and borders remains D; summary scores unchanged |
| 2026-10-31 | minor | chart theme overrides read, rendered and retained. Chart styles and colours remains P; summary scores unchanged |
| 2026-10-31 | minor | layout/master transition inheritance covered; scores unchanged |
