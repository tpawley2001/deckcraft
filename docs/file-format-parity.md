# File-format parity with PowerPoint

> **Last reviewed:** 2026-11-02 · **Last updated:** 2026-11-03 · **Change:** minor (cell anchorCtr, vertOverflow/horzOverflow, compatLnSpc, normalizeH, thaiDist, table rtl, run altLang and reflection transforms round-trip; Reuse Slides brings referenced custom table styles; previous: minor (native chart payloads stored in bounded ZIP members; previous: major, community PR wave 2026-10-14: seven owned PPTX corpus files, embedded fonts, EMF/WMF clip regions, threaded comments (#70), chart trendlines and workbooks (#335), SmartArt written as a diagram, tags and custom XML kept, picture export DPI; duplicated rows and headers folded; previous: trivial, lines in scaled groups, #233)) · **Target:** Microsoft PowerPoint for Mac 16.113 (Microsoft 365)

Every format PowerPoint reads or writes, DeckCraft's support, fidelity and how it is tested.
Gaps are itemized in [gaps.md](gaps.md#file-formats). Dimension score: **~58% ready**
(estimated), **60–110 h** to parity.

Weights inside this dimension: PPTX 70%, PDF export 10%, image export 5%, legacy binary formats
5%, everything else (templates, shows, macros, ODP, video, GIF, outline) 10%.

## Documents

From `/Applications/Microsoft PowerPoint.app/Contents/Info.plist` `CFBundleDocumentTypes` (Editor =
PowerPoint opens and saves; Viewer = opens only).

| Format | PowerPoint | DeckCraft read | DeckCraft write | Fidelity / notes | Tested by |
|---|---|---|---|---|---|
| `.pptx` presentation | Editor | yes | yes | Broad (see below); an owned corpus of decks we author round-trips tables, charts, animations, media, sections, masters and layouts, comments, links and actions, custom shows, rotated groups, inherited placeholders, text effects and body layout, theme effects, fills, bevels, connectors, 3-D models and animation bounce end. Not measured against PowerPoint renders or decks from outside this repo | `crates/pptx/tests/it/corpus.rs`, `corpus_kinds.rs`, `corpus_elements.rs`, `corpus_style.rs`, `corpus_themes.rs`, `corpus_charts.rs`, `corpus_media.rs`, `roundtrip.rs`, `sample.rs`, `malformed.rs`, `sniff.rs`; opened in PowerPoint by hand 2026-10-06 |
| `.potx` template | Editor | yes (as a presentation) | yes, with the template content type | `file.saveTemplate` is Save As under another name | `crates/pptx/tests/it/roundtrip.rs` |
| `.ppsx` slide show | Editor | yes (as a presentation) | yes, with the slide-show content type | Handed over by the system (command line, file association) it starts the slide show, as in PowerPoint; File › Open opens it for editing. The macOS Finder event arrives with #432 | `crates/ui-egui/src/opening.rs` tests |
| `.pptm` / `.potm` / `.ppsm` macro-enabled | Editor | no | no | Should open and keep `vbaProject.bin` without running it | none |
| `.ppt` / `.pot` / `.pps` 97–2003 binary | Editor | no | no | Owner decision; import only would be enough | none |
| `.odp` OpenDocument | Editor | no | no | | none |
| `.thmx` Office theme | Viewer | theme only (Design › Browse for Themes…) | no | Browse for Themes takes a `.thmx`'s colours, fonts and effects; a `.pptx` or `.potx` brings its slide master and layouts as well, and slides move to the matching layouts (#807). A `.thmx`'s own master and layouts aren't read yet | `crates/pptx/src/lib.rs` (`import_theme_tests`), `crates/engine/src/cmd/design/browse_theme_tests.rs` |
| `.deckcraft` native (zip + JSON) | n/a | yes (also `.slidecraft`) | yes | Lossless for the DeckCraft model, forward compatible; optional table RTL direction survives two saves | `crates/format` tests |
| PDF | export | no | yes | Slides, notes pages, handouts (1–9); real-text layer with embedded subsets, links, bookmarks. Slide artwork is a raster image at print resolution, not vector | `crates/pdf` tests |
| Outline `.rtf` / `.txt` | export (RTF), import (outline) | `.txt` and `.rtf` outline; `.md` as Markdown (headings are slides, list items bullets) (open, drop, `slide.fromOutline`) | `.txt` and `.rtf` outline | — | format + engine tests |
| PNG / JPEG slide images | export | n/a | yes (`file.export`, `deckcraft-cli render`) | Matches the editor's renderer. PNG `pHYs` and JPEG JFIF density are `scale` × 72 dpi (default scale 2 is 144 dpi), so Preview shows the slide's real size. PNG can leave the slide background out (`transparentBackground`, Export… “Transparent background”, `deckcraft-cli render --transparent`), so only the slide's content is opaque (#784) | render, engine, UI and CLI tests |
| TIFF / BMP / GIF slide images | export | n/a | no | Easy (the `image` crate writes them) | none |
| Animated GIF of the deck | export | n/a | yes (`file.export` format `gif`, Export…, `deckcraft-cli`, MCP `export`) | One frame per slide from the slide renderer; size small/medium/large/extra large or 16–3840 px wide, 0.1–600 s per slide, loop forever or play once, slide range, hidden slides skipped; a 256-colour palette per frame (exact, or NeuQuant above 256 colours). Transitions and build animations are not animated | `crates/engine/src/gif_export.rs` tests (decoded frames, size, delay, loop, hidden slides, hostile params), MCP, CLI and export dialog tests |
| MP4 / MOV video of the deck | export | n/a | no | Needs timeline render + H.264 encode | none |
| Print | yes | n/a | no | PR #66 (browser) open | none |

## Pictures and media inside decks

Photo album `layout`, `frame`, `bw` and `showCaptions` attributes and each shape’s
`nvPr/@isPhoto` survive PPTX and native saves, including explicit false flags and absent
optional values. This preserves metadata without changing album rendering or editing.

Picture `a14:imgLayer` effects (including saturation, colour temperature, brightness/contrast,
sharpen/soften and artistic effects) retain their order and attributes. Original HD Photo
bytes, the `hdphoto` relationship and `wdp` content type survive saving without decoding.
Empty layers with a valid original are retained; missing originals drop the layer.
Compression markers (`a:blip/@cstate`, the `a14:useLocalDpi` blip extension and `blipFill/@dpi`)
are kept as data on save; images are never recompressed.
A picture's `p:cNvPicPr/@preferRelativeResize` is kept as read (true, false or absent) on save.


Native files retain a nonempty chart `kept` sidecar: relationships, part names, content types
and `nativeEntry` references live in `presentation.json`; exact binary payloads live in distinct
`chart-parts/<index>` ZIP members. This keeps workbooks and drawings through a native save before
exporting back to PPTX without expanding workbook bytes into JSON numbers. Chart parts and
media share the 4 GiB inflated-byte and 100,000-item budgets; each member is read through the
existing 2 GiB entry limit. Missing chart members are reported by `load_checked` and left empty.
A present chart member that fails decoding, CRC or its entry limit refuses the file immediately,
so later corrupt members cannot reuse the remaining inflation budget. Invalid, reused or
ambiguous references are refused. A synthetic 3 MiB payload test
checks the ZIP layout and bounded reads, alongside shared-budget and all-owner round trips.

Older native files without a sidecar still load. Earlier inline chart byte arrays are read
under the existing manifest-size limit, then charged to the shared budget; saving migrates them
to ZIP members. Builds predating chart-sidecar support ignore it and lose it on resave. The
intermediate build that required inline `bytes` cannot read the new referenced representation.

| Kind | PowerPoint | DeckCraft | Notes |
|---|---|---|---|
| PNG, JPEG, GIF (animated), BMP, TIFF, WebP | yes | yes | `image` 0.25; animated GIFs play since #39 |
| SVG | yes (with PNG fallback) | **no** | The PNG fallback shows; SVG files can't be inserted |
| EMF / WMF | yes | partial | Drawn as vectors (paths, pens, pattern and hatch brushes, bitmaps, text in the document's fonts with the file's character advances). Rectangle clip regions (`INTERSECTCLIPRECT`, `EXCLUDECLIPRECT`, `EXTSELECTCLIPRGN`) limit later drawing. EMF+ only pictures play every EMF+ drawing record (brushes incl. gradients and textures, pens, paths, curves, images, strings, transforms, clipping; see `crates/metafile/src/emfplus.rs` for the few exceptions). Legacy OLE objects (VML preview) and ActiveX controls show their pictures |
| HEIC | yes (macOS) | no | |
| Audio: MP3, AAC/M4A, ALAC, WAV, AIFF, CAF, FLAC, Ogg Vorbis, Opus | yes (Ogg/Opus partly) | yes | Pure-Rust decoders in `crates/media`, `crates/opus` |
| WMA | yes (Windows) | embedded, not playable | |
| Video: H.264, HEVC in MP4/MOV | yes | yes | Pure-Rust, software decode |
| Video: VP9, AV1 in WebM/MKV | partly (OS codecs) | yes | Ahead of PowerPoint for Mac |
| WMV | yes (Windows) | embedded, not playable | |
| Online video (YouTube embeds) | yes | no | Cloud feature |
| Embedded OLE objects | yes | kept on round trip (opaque), not insertable or editable | `ShapeKind::Opaque` |
| ActiveX controls (`p:controls`) | yes | kept on round trip (opaque) with their ActiveX part and binary, written in the PowerPoint 2010 form (`p:pic` inside, no VML); not run | `ShapeKind::Opaque`; old controls take their picture and position from the VML drawing |
| Legacy diagrams (`com:legacyDrawing`, Office 97 organization charts) | yes | kept on round trip (opaque) with the slide's VML drawing and its parts (diagram text, pictures), written once per drawing; a frame whose VML shape is missing is not written; not drawn from the VML | `ShapeKind::Opaque` (`legacy_drawing_vml_kept.rs`) |
| Linked OLE objects | yes | kept linked on round trip: the external `oleObject` relationship is re-created with its target and `TargetMode="External"`, never fetched | `ShapeKind::Opaque` `external` |
| Embedded fonts | yes | yes | `p:embeddedFontLst` read and written. TrueType, OpenType and Embedded OpenType faces are used to draw; MicroType Express subsets are kept and written back, not drawn |
| 3-D models (`.glb`) | yes | kept | The model part round-trips (`p:contentPart`, including an `mc:AlternateContent` choice and its fallback picture). Not drawn as a mesh and not inserted from the ribbon |

Layout and master `p:transition` elements are retained, including unknown effects and durations;
slides without their own transition inherit them without gaining a slide transition on save.

## PPTX coverage (PresentationML / DrawingML)

What `crates/pptx` reads and writes, from ECMA-376. "Kept" means the XML is preserved untouched for
the round trip even though DeckCraft doesn't model it.

| Part / feature | Read | Write | Notes |
|---|---|---|---|
| OPC package, content types, relationships | yes | yes | Content types found anywhere in the zip (#19); zip bombs capped; relationship cycles bounded |
| Package thumbnail (`docProps/thumbnail.jpeg`) | ignored | yes | Saving (`file.save`/`file.saveAs`) renders the first non-hidden slide, longer side 256 px, JPEG; an imported thumbnail is never written back. None for an empty deck (`crates/pptx/tests/thumbnail.rs`, `crates/engine/src/thumbnail.rs`) |
| Presentation, slide size, sections (p14), custom shows | yes | yes | |
| Slide master placeholder animation switch (`p:sld/@showMasterPhAnim`) | yes | yes | Optional boolean preserves explicit `0`, `1` and absence independently of `showMasterSp` and hidden state; native saves retain it too. Rendering and playback pending (`slide_master_animation_flag.rs`) |
| Slide masters, layouts, placeholders and inheritance | yes | yes | Title and body-class text stops at master title/body styles, bypassing presentation `defaultTextStyle`; explicit run italics still apply. Other-style placeholders and tables keep their existing defaults. Header & footer flags (`p:hf`) on masters, layouts, the notes master and the handout master are kept as written (`crates/model/tests/placeholder_default_text_style.rs`, `header_footer_flags_kept.rs`) |
| Themes: colour, font (Latin/EA/CS), effect schemes, background styles | yes | yes | Unknown theme parts kept; a theme's custom colours (`a:custClrLst`), its `objectDefaults`/`extraClrSchemeLst` and its own `a:extLst` (the `thm15:themeFamily` that names it in the Design tab) are written back in schema order (`crates/pptx/tests/theme_custom_colors_kept.rs`). System colour names (`a:sysClr`) and their last RGB values are kept until the slot is edited |
| Notes slides and notes master | yes | yes | Header, footer, date and slide-number text on the notes master is kept. A notes slide's own header, footer and date placeholders with text and its added shapes (text boxes, pictures) are kept, and a notes slide whose body is empty but has them is written (`crates/pptx/tests/notes_page_shapes.rs`); its slide number placeholder (`a:fld type="slidenum"`) and the custom position of its slide image and notes body (`p:spPr/a:xfrm`) are kept too, while a page with only an empty body and a slide number is still not written (`notes_page_placeholders_kept.rs`); their text is drawn on Notes Page and in PDF notes pages, with own placeholders overriding the master; added shape fills, lines and pictures remain pending. Edited in View ▸ Notes Master. Notes keep their run and paragraph formatting (bold, italic, underline, size, levels, indents, bullets), shown and kept when edited in the notes pane and Notes Page (`crates/pptx/tests/it/notes.rs`). PDF notes pages print them as plain text; levels and bullets inherited from a custom notes master aren't shown |
| Handout master | yes | yes | Header, footer, date and slide-number text is kept. Edited in View ▸ Handout Master |
| Shapes: preset geometry (~180 presets), custom geometry, groups, connectors | yes | yes | Presets re-derived in `crates/geom/src/preset.rs` (and `preset/extra.rs`). Outlines, dashes, arrowheads and ink inside a group, and text, keep their size in points whatever the group's child-coordinate scale (#233). Custom geometry keeps its text rectangle (`a:rect`) and connection sites (`a:cxnLst`), evaluated through its guides and stored as fractions of the shape box: text is laid out in that rectangle, connectors glue to the sites by index, and both are written back (`crates/pptx/tests/custgeom_sites.rs`); unchanged custom geometry retains its complete namespace-valid XML, including guide formula spelling, XY/polar adjustment handles and arcs. Resize and rotation retain it; path, text-rectangle or connection-site edits serialize current model geometry. Relationship references are rejected; rendering still uses evaluated paths (`custom_geometry_editability.rs`, `custom_geometry_preservation.rs`) |
| Shape locks | yes | yes | Per-shape DrawingML flags retained for shapes, pictures, connectors, groups and graphic frames; aspect setting remembered in Size and Position. Partial locks are retained without enforcing editor restrictions. |
| Fills: solid, gradient, picture (stretch/tile/crop), pattern, group | yes | yes | |
| Background black-and-white mode and shade to title (`p:bg/@bwMode`, `p:bgPr/@shadeToTitle`) | yes | yes | Kept on slide, layout, master and notes/handout master backgrounds, for direct fills and theme style references; not used when drawing (`background_metadata_kept.rs`) |
| Lines: dash, compound, caps, joins, arrowheads | yes | yes | |
| Text: runs, paragraphs, bullets, numbering, levels, autofit, columns, vertical, RTL, script fonts, fields, hyperlinks | yes | yes | Alternate language (`altLang`) and optional height normalization (`normalizeH`) retain their original run, paragraph-default or paragraph-end scope, including false and absence (`run_language_height_kept.rs`); no rendering or proofing change. Text, bullet and theme fonts keep `panose`, `pitchFamily` and `charset` on save; replacing a face clears its old hints. Round-trip tests incl. `justLow`, date fields and paragraph `defRPr` (the defaults a placeholder's runs inherit, including a link). A click or hover action keeps its sound, `endSnd`, and a custom show's "Show and return". Gradient and outline on a run, autofit, columns, vertical and RTL text, tab stops and line spacing round-trip (`corpus_style.rs`). An underline's own line (`a:uLn`) and the explicit "follow text" line and colour (`a:uLnTx`, `a:uFillTx`) are kept (`underline_line_kept.rs`); the underline line's width and dash are not drawn |
| Effects: shadow, glow, soft edges, reflection | yes | yes | Explicit text effect lists, empty included, replace inherited effects and round-trip. On a run, inner shadow, reflection and soft edges are kept along with the outer shadow and glow; a run's reflection is drawn (mirrored under the baseline, fading by `endPos`, blurred) |
| Text: runs, paragraphs, bullets, numbering, levels, autofit, columns, vertical, RTL, script fonts, fields, hyperlinks | yes | yes | Run `lang` and `altLang` are independently retained through native and PPTX saves; other round-trip tests cover `justLow`, date fields and paragraph `defRPr` (the defaults a placeholder's runs inherit, including a link). A click or hover action keeps its sound, `endSnd`, and a custom show's "Show and return". Gradient and outline on a run, autofit, columns, vertical and RTL text, tab stops and line spacing round-trip (`corpus_style.rs`) |
| Effects: shadow, glow, soft edges, reflection | yes | yes | On a run, inner shadow, reflection and soft edges are kept along with the outer shadow and glow |
| 3-D: `scene3d`, `sp3d` | kept | kept | A bevel preset with no `sp3d` of its own is written back on shapes and theme effect styles. Bevels, cameras, face lighting and extrusion sides draw approximately |
| 3-D text: `bodyPr` `scene3d`, `sp3d` / `flatTx` | kept | kept | Inherited from the layout/master placeholder. Extrusion sides under a turned camera draw behind the glyphs; text bevels are kept only |
| Text body overflow and WordArt origin | kept | kept | `bodyPr` `vertOverflow`, `horzOverflow` and `fromWordArt` retain explicit values (including false) and absence through PPTX and native saves; inherited when absent. Preservation only: no overflow layout or autofit changes (`body_overflow_kept.rs`) |
| Text warp (`prstTxWarp`) | yes | yes | All 40 presets rendered (`crates/geom/src/warp.rs`); adjust values (`avLst`) round-trip |
| Pictures without image content | yes | yes | Kind, transform, geometry, fill and line retained; black device hairline frame; empty `p:blipFill` on save (`missing_picture.rs`, `missing_picture_roundtrip.rs`) |
| Pictures with crop, recolour, duotone, alpha, luminance | yes | yes | |
| Tables with styles | yes | yes | Cell `a:tcPr/@horzOverflow` (`overflow`/`clip`) and optional `anchorCtr` (absent/false/true) survive PPTX and native saves; layout unchanged (`cell_overflow_kept.rs`). Merges and both diagonal borders round-trip; right-to-left tables (`a:tblPr rtl`) keep the flag and draw the first column on the right |
| Charts (`c:chartSpace`) | yes | yes | The chart style is a direct `c:style`, else the `c14:style` (100 + the style) or fallback `c:style` of an `mc:AlternateContent`, as Office 2010 and later write it. Series and per-point `c:explosion` read and written in schema order (0–400%); slices and labels move along the bisector with radius reduced to fit. Doughnut holes move with each slice. Imported pie3D and of-pie series use the flat pie renderer. Original XML kept in `Chart.raw`. Chart theme overrides (`a:themeOverride`) supply scheme colours and default series accents; their original XML bytes, relationship and content type survive saves and chart edits. Scatter lines use series colour, width and smoothing; marker-only defaults, no-fill lines and hidden markers round-trip. Trendlines (type, order or period, forecast, intercept, equation and R²) are read, written and drawn. Series without a fill take the colours of the chart's `c:style` (grayscale, colorful, or shades to tints of one accent) unless a `cs:colorStyle` palette is given; with styles 17–24 such 2-D bars, columns, pie and doughnut slices, area series and bubbles take the theme's intense fill (`a:fillStyleLst` idx 3, `phClr` = the series colour) laid out over each bar's, slice's, bubble's or area series' own box, and a bar or column series' legend key carries the same gradient over the key's own square; stacked area series fill only down to the series below; percent-stacked bars draw their series' value labels. Picture and texture fills (`a:blipFill`, image through the chart part's relationships) of the chart and plot areas and the chart area's outline are read, drawn and written back. A combo chart's secondary value axis is read and is not written back when the chart is rebuilt. An unchanged chart also keeps its embedded workbook and the other parts its relationships point at, under fresh `keptN` names so they never replace a part DeckCraft writes (#335); editing the chart drops that workbook instead of writing a stale one |
| Charts (`c:chartSpace`) | yes | yes | Original XML kept in `Chart.raw`. Chart theme overrides (`a:themeOverride`) supply scheme colours and default series accents; their original XML bytes, relationship and content type survive saves and chart edits. Scatter lines use series colour, width and smoothing; marker-only defaults, no-fill lines and hidden markers round-trip. Trendlines (type, order or period, forecast, intercept, equation and R²) are read, written and drawn. Series without a fill take the colours of the chart's `c:style` (grayscale, colorful, or shades to tints of one accent) unless a `cs:colorStyle` palette is given; with styles 17–24 such 2-D bars, columns, pie and doughnut slices, area series and bubbles take the theme's intense fill (`a:fillStyleLst` idx 3, `phClr` = the series colour) laid out over each bar's, slice's, bubble's or area series' own box, and a bar or column series' legend key carries the same gradient over the key's own square; stacked area series fill only down to the series below; percent-stacked bars draw their series' value labels. Picture and texture fills (`a:blipFill`, image through the chart part's relationships) of the chart and plot areas and the chart area's outline are read, drawn and written back. A reversed value axis and each axis' crossing (`c:crosses`, `c:crossesAt`) are read, drawn and written. A combo chart's secondary value axis is read and is not written back when the chart is rebuilt. An unchanged chart also keeps its embedded workbook and the other parts its relationships point at, under fresh `keptN` names so they never replace a part DeckCraft writes (#335); editing the chart drops that workbook instead of writing a stale one |
| Charts (`c:chartSpace`) | yes | yes | Original XML kept in `Chart.raw`. Chart theme overrides (`a:themeOverride`) supply scheme colours and default series accents; their original XML bytes, relationship and content type survive saves and chart edits. Scatter lines use series colour, width and smoothing; marker-only defaults, no-fill lines and hidden markers round-trip. Trendlines (type, order or period, forecast, intercept, equation and R²) are read, written and drawn. Series without a fill take the colours of the chart's `c:style` (grayscale, colorful, or shades to tints of one accent) unless a `cs:colorStyle` palette is given; with styles 17–24 such 2-D bars, columns, pie and doughnut slices, area series and bubbles take the theme's intense fill (`a:fillStyleLst` idx 3, `phClr` = the series colour) laid out over each bar's, slice's, bubble's or area series' own box, and a bar or column series' legend key carries the same gradient over the key's own square; stacked area series fill only down to the series below; percent-stacked bars draw their series' value labels. Picture and texture fills (`a:blipFill`, image through the chart part's relationships) of the chart and plot areas and the chart area's outline are read, drawn and written back. A combo chart's secondary value axis is read and is not written back when the chart is rebuilt. Categories stored as numbers with a date/time format (`c:numCache/c:formatCode`, or an unlinked `c:catAx/c:numFmt`) are labelled as dates in the 1900 or `c:date1904` system and keep their format and date system on save; a `c:dateAx` time scale is not modelled (labels only). An unchanged chart also keeps its embedded workbook and the other parts its relationships point at, under fresh `keptN` names so they never replace a part DeckCraft writes (#335); editing the chart drops that workbook instead of writing a stale one |
| 100% stacked line and area charts | yes | yes | 2-D and 3-D percentStacked groups import as distinct types; normalized drawing and percentage axes; rebuilt PPTX keeps percentStacked. |
| Charts (`c:chartSpace`) | yes | yes | Original XML kept in `Chart.raw`. Chart theme overrides (`a:themeOverride`) supply scheme colours and default series accents; their original XML bytes, relationship and content type survive saves and chart edits. Scatter lines use series colour, width and smoothing; marker-only defaults, no-fill lines and hidden markers round-trip. Trendlines (type, order or period, forecast, intercept, equation and R²) are read, written and drawn. Series without a fill take the colours of the chart's `c:style` (grayscale, colorful, or shades to tints of one accent) unless a `cs:colorStyle` palette is given; with styles 17–24 such 2-D bars, columns, pie and doughnut slices, area series and bubbles take the theme's intense fill (`a:fillStyleLst` idx 3, `phClr` = the series colour) laid out over each bar's, slice's, bubble's or area series' own box, and a bar or column series' legend key carries the same gradient over the key's own square; stacked area series fill only down to the series below; percent-stacked bars draw their series' value labels. Picture and texture fills (`a:blipFill`, image through the chart part's relationships) of the chart and plot areas and the chart area's outline are read, drawn and written back. A combo chart's secondary value axis is read and is not written back when the chart is rebuilt. An unchanged chart also keeps its embedded workbook and the other parts its relationships point at, under fresh `keptN` names so they never replace a part DeckCraft writes (#335); editing the chart drops that workbook instead of writing a stale one |
| Chart marker size (`c:ser/c:marker/c:size`) | yes | yes | Point size clamped to 2–72, rounded to an integer on save, including after chart edits (`chart_marker_size_kept.rs`) |
| Chart marker symbols (`c:symbol`) | yes | yes | Diamond, square, triangle, circle, dot and stroke symbols drawn in the series colour at the requested size; automatic series begin diamond, square, triangle. Filled symbols use the series line width; picture markers use a circle fallback (`chart_marker_symbols.rs`) |
| Tables with styles | yes | yes | Merges, both diagonal borders and optional RTL column direction round-trip; Reuse Slides transfers definitions referenced by source tables, including grouped tables, with conflicting ids remapped |
| Charts (`c:chartSpace`) | yes | yes | Original XML kept in `Chart.raw`. Trendlines (type, order or period, forecast, intercept, equation and R²) are read, written and drawn. A combo chart's secondary value axis is read and is not written back when the chart is rebuilt. An unchanged chart also keeps its embedded workbook and the other parts its relationships point at, under fresh `keptN` names so they never replace a part DeckCraft writes (#335); editing the chart drops that workbook instead of writing a stale one |
| Charts (`cx:` chartex: waterfall, funnel, treemap, sunburst, histogram, Pareto, box) | yes | yes | Unchanged parts kept, with their embedded workbook (#335); edited and new ones written from the model with a plain-chart fallback. Treemap and sunburst hierarchy levels kept; region maps kept, drawn as tiles (no map geometry) |
| Waterfall layout (`cx:catScaling@gapWidth`, `cx:visibility@connectorLines`, style part `cs:defRPr@sz`) | yes | yes | Gap is a fraction of one bar; connector lines only when set; style-part sizes are the title / legend / label / axis defaults when the chart sets none; no category data labels points 1..N; a decrease's outside-end label sits under the bar |
| Automatic category label angle (`c:catAx/c:txPr/a:bodyPr` without `rot`) | yes | n/a | Labels along a horizontal axis slant to -45° when the widest is wider than its category band, with room reserved below the axis; labels that fit stay on one line; an explicit `rot` (0 included) is kept (`tests_chart_auto_slant.rs`) |
| SmartArt (`dgm`) | the drawing part as a group (text laid out on its `dsp:txXfrm` rectangle), and the outline from the data model (Text Pane) | as a diagram: data model from the outline; layout, quick style and colour parts (the file's own kept until the layout is switched); the group as the cached drawing (shape text keeps its vertical anchor) | DeckCraft's layout definitions are simple; a diagram without a cached drawing isn't drawn. SmartArt kept only as XML, without its relationship parts, still loses the drawing and data parts (#203) |
| Equations (OMML, `a14:m`) | no | no | PR #55 open |
| Audio / video (`p14:media`, trim, fades, bookmarks) | yes | yes | Trim, fades and bookmarks kept in `p14:media`; volume, mute, loop, hide while not playing and full screen kept in the slide's media time node (#74) |
| Ink (`contentPart`) | yes | kept / as a group of freeform lines | PowerPoint's ink (`p:contentPart` → InkML part, also as an `mc:AlternateContent` `p14` choice) opens as ink strokes; unchanged, it saves back as the same InkML part with the freeform lines as fallback. Ink drawn or edited here saves as freeform lines only |
| Transitions incl. p14/p15 (Vortex, Morph…) | all 48 | all 48 | `every_transition_kind_round_trips` |
| Layout/master animations | yes (opaque timing XML) | yes (kept on save; dropped if any shape target is missing) | `layout_master_timing_kept.rs`; playback unchanged |
| Animations: timing tree, build paragraphs, triggers, motion paths | yes (flattened to the Animation Pane list) | yes (rebuilt) | `every_animation_effect_survives`; repeat, triggers, bounce end, rewind and `p:iterate` word/letter delay kept; chart/SmartArt builds keep `p:bldGraphic` and one `grpId` (`graphic_build_kept.rs`) |
| Comments: legacy | yes | yes | |
| Comments: modern threaded (`p188`) | yes | yes | Written next to the flattened legacy part; replies and resolved state round-trip (`threads_and_resolved_round_trip`) |
| Unknown slide-level elements (`graphicFrame` OLE, extensions, `mc:AlternateContent`) | kept | kept | Rendered as a labelled placeholder with the preview picture when present |
| Embedded fonts | yes | yes | MicroType Express subsets kept, not drawn |
| Object identity ids (`a16:creationId` on shapes, `p14:creationId` on slides, `p14:modId` on tables, `a16:rowId`/`a16:colId`) | yes | yes | Kept on the same object through open and save, so modern comments stay anchored; a duplicated or pasted copy, and a new table row or column, takes none (`object_ids_kept.rs`) |
| Tags (`p:custDataLst`) on the presentation, slides and shapes | yes | yes | Add-ins such as think-cell keep their identity; `tags_survive_round_trip` |
| Custom XML data, sensitivity label (`docMetadata/LabelInfo.xml`), custom document properties | kept verbatim | yes | SharePoint metadata and the label survive a save; `custom_xml_label_and_custom_properties_survive_save` |
| Presentation properties DeckCraft doesn't edit (`p:webPr`, `p:prnPr`, `p:clrMru` recent colours, `p:extLst` image size and quality) | kept as XML | yes | Written back in schema order around `p:showPr`; `pres_props_kept.rs` |
| Shape properties' extension list (`a:spPr/a:extLst`: remembered `a14:hiddenFill`/`hiddenLine`/`hiddenEffects`, other tools' `ext`s) | kept as XML | yes | Written last in `spPr`; a remembered fill/line is dropped once the shape has a fill/line again; `sp_pr_ext_kept.rs` |
| View settings DeckCraft doesn't edit (`p:viewPr` last view and comments flag, pane sizes, each view's zoom, snap and show-guides flags, grid spacing) | kept as XML | yes | Guides stay modelled; a new deck writes the old defaults; `view_props_kept.rs` |
| Zoom objects (slide `pslz`, section `psez`, summary `psuz` in `mc:AlternateContent`) | yes | yes | Read as the fallback linked picture plus the zoom (target, Return to Zoom, transition duration, other `zmPr` attributes); written back as PowerPoint writes them, and Insert ▸ Zoom saves the same way. A zoom whose slide or section is gone saves as the plain picture. A summary zoom with several sections in one object still opens as its fallback pictures (`zoom_kept.rs`) |
| Printer settings part (`ppt/printerSettings/*.bin`) | kept verbatim | yes | Opaque bytes, never interpreted; `printer_settings_survive_two_saves` |
| VBA | no | no | |
| Encryption (password to open) | no | no | |

### What would move the PPTX number

1. A larger owned corpus (corporate templates, SmartArt, chartex charts, EMF, embedded fonts,
   every transition and animation) in a corpus repo. `crates/pptx/tests/it/corpus.rs` and
   `corpus_kinds.rs` already check open → save → reopen (parts and text) for decks we author:
   tables, charts, animations, media, sections and masters/layouts among them. Still needed:
   render checks and a PowerPoint reference render for each (owner runs PowerPoint).
2. The round-trip losses above (#70, #74).
3. SVG rendering. EMF+ records inside EMF/WMF are still not drawn.

## Revision history

| Date | Change | Summary |
|---|---|---|
| 2026-11-03 | trivial | D0101: presentation reading direction (`p:presentation/@rtl`) and embedded-object zoom (`@serverZoom`, 1000ths of a percent) survive PPTX and native saves; absent stays absent and unreadable values are dropped (`presentation_direction_zoom.rs`). Not used for rendering; scores unchanged |
| 2026-11-03 | minor | D0081: chart styles 17–24 paint 2-D bars, columns and pie slices with no fill of their own with the theme's intense fill over each bar's or slice's own box (style 18 measured against PowerPoint's PDF); explicit fills stay flat. Tests in `crates/render/src/tests_chart_style_fill.rs` |
| 2026-11-03 | minor | D0084: chart styles 17–24 also shade 2-D area series (over each series' own box), bubbles and doughnut slices with the theme's intense fill; stacked area series no longer hide the series below. Tests in `crates/render/src/tests_chart_style_fill_area.rs` |
| 2026-11-03 | minor | D0085: with chart styles 17–24 a bar or column series with no fill of its own paints its legend key with the theme's intense fill over the key's square, as PowerPoint draws it (style 18 measured); explicit fills stay flat. Tests in `crates/render/src/tests_chart_style_legend.rs` |
| 2026-11-02 | minor | D0073: series and per-point pie explosion read, drawn and saved; offsets bounded to 0–400%. Scores unchanged |
| 2026-11-02 | minor | D0074: chart marker symbols and automatic per-series markers drawn at their point size; marker size retained on PPTX save. Scores unchanged |
| 2026-11-02 | minor | D0071: chart categories stored as date serials with a date format label as dates ("1/5/02", not "37261.0") on category axes, radar spokes and 3-D charts; `numfmt::format` handles Excel date/time codes; `c:date1904` is read and written (`chart_date_categories.rs`). Scores unchanged |
| 2026-11-02 | minor | D0070: 100% stacked line and area charts normalize per category, use percentage axes and retain percentStacked grouping on PPTX save; aggregate scores unchanged |
| 2026-11-02 | minor | D0068: legacy diagram frames (`com:legacyDrawing spid`) keep the slide's VML drawing and its diagram-text part on PPTX save, so the spid always names a VML shape; a frame without one is left out (`legacy_drawing_vml_kept.rs`). Rendering and scores unchanged |
| 2026-11-02 | trivial | Default paragraph properties (`a:defPPr`, with the default text language in its `a:defRPr`) survive PPTX save in `p:defaultTextStyle`, master text styles and every `a:lstStyle`, written before `a:lvl1pPr` (`defppr_kept.rs`). Rendering and scores unchanged |
| 2026-11-02 | minor | Audio and video keep volume, mute, loop until stopped, hide while not playing and play full screen on PPTX save: one `p:video`/`p:audio` media node per media shape in the slide timing (`media_node_written.rs`, #74). Scores unchanged |
| 2026-11-02 | minor | D0059: preserve text body vertical/horizontal overflow and WordArt origin, including explicit false and absence; rendering and parity scores unchanged |
| 2026-11-02 | minor | D0060: alternate language (`altLang`) and optional height normalization (`normalizeH`) survive PPTX saves on runs, paragraph defaults and paragraph ends, including false and absence. Rendering, proofing and scores unchanged |
| 2026-11-02 | trivial | D0061: table cell horizontal overflow and centered-anchor attributes survive PPTX and native saves, including absent values and explicit false. Layout and scores unchanged |
| 2026-11-02 | minor | D0062: photo album settings and individual photo flags retained through PPTX and native saves; absent metadata stays absent. Scores unchanged |
| 2026-11-02 | trivial | D0063: slide master placeholder animation switch (`p:sld/@showMasterPhAnim`) survives PPTX and native saves, preserving explicit false, true and absence. Playback and scores unchanged |
| 2026-11-02 | minor | D0064: original custom geometry survives PPTX and native saves while model geometry is unchanged, including resize/rotation; geometry edits invalidate it. No handle UI; scores unchanged |
| 2026-11-02 | trivial | Picture `cNvPicPr/@preferRelativeResize` survives saving, absent stays absent (`picture_relative_resize_kept.rs`). Scores unchanged |
| 2026-11-02 | trivial | Slide size name (`p:sldSz/@type`, kept while the size is unchanged), presentation options (`showSpecialPlsOnTitleSld`, `autoCompressPictures`, `strictFirstAndLastChars`, `removePersonalInfoOnSave`, `saveSubsetFonts`, `compatMode`, `bookmarkIdSeed`), `userDrawn` on layouts and shapes, `bwMode` and `a:bodyPr/@compatLnSpc` survive PPTX save (`pres_layout_flags_kept.rs`). Rendering and scores unchanged |
| 2026-11-01 | minor | D0049: layout/master animations kept on PPTX save; timelines with missing shape targets are dropped. Playback and scores unchanged |
| 2026-11-01 | minor | Explicit text effect lists replace inherited effects, including empty lists, and survive PPTX saves; scores unchanged |
| 2026-11-01 | minor | Slide, section and summary zooms survive open and save as zooms; Insert ▸ Zoom saves native zooms (`zoom_kept.rs`). Scores unchanged |
| 2026-11-01 | minor | ActiveX controls (media player, Flash, form controls) survive saving with their ActiveX part and binary; controls with only a VML picture (PowerPoint 2003/2007) are drawn at their VML position instead of dropped (`activex_controls_kept.rs`) |
| 2026-11-01 | minor | Text, bullet and theme font classification and charset hints survive save/reopen; scores unchanged |
| 2026-11-01 | minor | Colour transforms `a:gamma`, `a:invGamma`, `a:red`/`green`/`blue` and their `Off`s, `a:hue`, `a:sat` and `a:lum` (ECMA-376 §20.1.2.3) are drawn and kept in file order on save (`color_transforms_kept.rs`). Scores unchanged |
| 2026-11-01 | minor | Shape lock flags survive PPTX and native saves; Size and Position remembers each shape’s aspect setting (D0036). Scores unchanged |
| 2026-11-01 | minor | Ink drawn in PowerPoint (`p:contentPart` with an InkML part) opens as ink instead of its empty fallback picture and saves back as the same part (`ink_content_part.rs`). Scores unchanged |
| 2026-11-01 | minor | Theme system colour names and RGB fallbacks survive PPTX save; editing a slot drops only its system name (D0037). Scores unchanged |
| 2026-11-01 | trivial | Underline line (`a:uLn`) and "follow text" underline line and colour (`a:uLnTx`, `a:uFillTx`) survive saving (`underline_line_kept.rs`) |
| 2026-11-01 | minor | D0040: text iteration (`p:iterate`) preserves word/letter units, delay and direction, including paragraph builds; playback unchanged. Scores unchanged |
| 2026-11-02 | trivial | Notes slides keep their slide number placeholder and custom slide image and notes body positions on save (`notes_page_placeholders_kept.rs`) |
| 2026-11-02 | trivial | Picture compression markers (`cstate`, `a14:useLocalDpi`, `blipFill@dpi`) survive saving (`picture_compression_kept.rs`) |
| 2026-11-01 | minor | Picture imgLayer effects and opaque HD Photo originals retained on PPTX save; rendering scores unchanged |
| 2026-11-01 | trivial | Header & footer flags (`p:hf`) on masters, layouts, the notes master and the handout master survive saving (`header_footer_flags_kept.rs`) |
| 2026-11-01 | minor | Themes: a theme's custom colours (`a:custClrLst`) and its own `a:extLst` (`thm15:themeFamily`, which names the theme in the Design tab) survive a save, written in schema order after `objectDefaults`/`extraClrSchemeLst`. Tests in `crates/pptx/tests/theme_custom_colors_kept.rs` and `theme_ext_namespace_kept.rs` |
| 2026-11-01 | minor | Saved packages carry a fresh first-slide thumbnail (`docProps/thumbnail.jpeg`) like PowerPoint's |
| 2026-10-31 | minor | Saved packages carry a fresh first-slide thumbnail (`docProps/thumbnail.jpeg`) like PowerPoint's |
| 2026-11-01 | minor | Effects: an inner shadow (`a:innerShdw`) on a see-through fill tints the whole interior by the fill's transparency, as PowerPoint draws it; opaque fills unchanged. Synthetic test in `crates/render/tests/inner_shadow_alpha.rs` |
| 2026-11-01 | minor | Charts: picture and texture fills of the chart and plot areas (`a:blipFill` in `c:spPr`, stretched or tiled, the image resolved through the chart part's relationships) and the chart area's outline (`a:ln`) are read into `Chart.chart_fill`/`plot_fill`/`chart_line`, drawn, kept on an unchanged save and written by a rebuilt chart. Synthetic tests in `crates/pptx/tests/chart_area_picture_fill.rs` and `crates/render/src/tests_chart_area.rs` |
| 2026-11-01 | minor | Title and body-class placeholders stop at master text styles instead of inheriting presentation default italics; other-style and table behavior unchanged. Scores unchanged |
| 2026-11-01 | minor | A text run's reflection renders: the glyphs mirrored under the baseline, fading from `stA` to `endA` by `endPos` of the font size, blurred by `blurRad` |
| 2026-11-01 | minor | 3-D text: `a:bodyPr` `scene3d` and `sp3d`/`flatTx` kept on save; the text's extrusion sides draw behind its glyphs |
| 2026-11-01 | trivial | A shape's remembered fill, line and effects for No fill / No line (`a:spPr/a:extLst`) are kept on save (`sp_pr_ext_kept.rs`) |
| 2026-11-01 | trivial | View settings (last view, zoom, pane sizes, grid spacing) are kept on save (`view_props_kept.rs`) |
| 2026-11-01 | trivial | Presentation properties DeckCraft doesn't edit (web and print options, recent colours, image size and quality) are kept on save (`pres_props_kept.rs`) |
| 2026-11-01 | minor | Scatter charts draw connecting lines with series colour, width and smoothing; marker-only defaults, explicit no-fill lines and hidden markers survive chart rebuilds (D0020). |
| 2026-11-01 | minor | Custom geometry keeps its text rectangle and connection sites: text sits in it, connectors glue to them, and saving writes them |
| 2026-11-01 | minor | Notes Page and PDF notes pages draw each slide’s own placeholders and extra text shapes |
| 2026-11-01 | minor | Notes slides keep their own header, footer and date text and added shapes on save |
| 2026-10-31 | minor | Missing-image pictures keep their kind and formatting, render a black device hairline and save as `p:pic` with an empty `p:blipFill` and no image relationship. Scores unchanged |
| 2026-11-01 | minor | Tables: `a:tblPr rtl` is read and written; a right-to-left table lays its first grid column out at the right edge (fills, borders, text, hit testing and border dragging follow). Tests in `crates/pptx/tests/table_rtl.rs` |
| 2026-11-01 | minor | Charts: `c:bar3DChart` keeps its 3-D view (`c:view3D` rotation, perspective, right-angle axes, depth; `c:gapDepth`, `c:shape`, `standard` grouping) and is written back as `c:bar3DChart` with a `c:serAx` when an edited chart is rebuilt; 2-D charts are written as before. Tests in `crates/pptx/src/write/chart.rs`, `crates/render/tests/chart_3d_render.rs` |
| 2026-10-31 | minor | Charts: `c:style` 1–48 chooses grayscale, colorful or monochrome-of-accent default series colours; monochrome spreads n series from shade 58 % to tint 58 % of the accent (matches PowerPoint within 8 per channel for four series). Series value labels on stacked and percent-stacked bars are centred in their segment and show the series' value. Synthetic tests in `crates/render/src/tests_chart_style.rs` |
| 2026-10-31 | minor | chart theme override colours drive scheme fills and the default palette; original theme override bytes, relationships and content types survive save, including chart data edits. Scores unchanged |
| 2026-11-01 | trivial | The presentation's printer settings part (ECMA-376 Part 1 §13.3.11) is kept byte for byte on save |
| 2026-10-31 | minor | preserve layout/master transitions; slides inherit layout then master, with explicit none taking precedence. Scores unchanged |
| 2026-11-02 | minor | Optional table RTL direction is read and written as `a:tblPr/@rtl`; native and two PPTX saves preserve true, false and absent values with distinguishable column text |
| 2026-11-02 | minor | Text runs preserve alternate-language metadata in native and PPTX round trips |
| 2026-11-03 | trivial | Reuse Slides transfers referenced custom table styles from native and PPTX sources; grouped tables, undo, native save/reopen and style-id conflicts are covered |
| 2026-10-18 | minor | Native chart payloads use referenced ZIP members and share media byte/item limits; old inline sidecars remain readable. Synthetic tests cover multi-megabyte layout, all shape owners, shared budgets, missing/corrupt members and invalid references. Scores and milestone scope unchanged |
| 2026-11-02 | trivial | Reflection start position, affine scale/skew, direction and fade, alignment and rotation attributes survive native and PPTX saves; rendering remains partial |
| 2026-10-15 | trivial | Native `.deckcraft` files serialize a nonempty chart `kept` sidecar (relationships, part names, content types and bytes). Older files without it still load; empty sidecars are omitted. Headless PPTX → edit → native save/reopen → PPTX checks keep the workbook and drawing bytes; editing chart data still drops the stale workbook |
| 2026-11-02 | trivial | Backgrounds keep `bwMode` and `shadeToTitle` on save at every scope; rendering and scores unchanged (`background_metadata_kept.rs`) |
| 2026-11-02 | trivial | SmartArt drawing shapes keep their text anchor on save: middle-anchored text is written `anchor="ctr"` like slide shapes, instead of jumping to the top (`smartart_text_anchor_kept.rs`) |
| 2026-11-01 | trivial | PPTX chart and SmartArt builds keep their `p:bldGraphic` and one shared `grpId` per build on save (`graphic_build_kept.rs`) |
| 2026-10-15 | trivial | PPTX interactive timing sequences keep later On Click steps and paragraph click builds (`trigger_steps.rs`); mixed starts and independent buttons survive import/edit/save/reopen |
| 2026-10-15 | minor | A `.pptx` slide that can't be read is reported instead of dropped in silence: `file.open` and `file.openBytes` return `lostSlides`, the app shows a message and opens a repaired copy (Save asks for a new name), and `deckcraft-cli` warns on stderr (#203) |
| 2026-10-16 | minor | PNG slide export with a transparent background (#784) |
| 2026-11-01 | minor | Object identity ids (shape and slide `creationId`, table `modId`, row and column ids) survive saving; copies drop them |
| 2026-11-01 | trivial | Effects: a shape's `a:fillOverlay` blends with the shape's own fill only, so a see-through fill (Flow-style theme bands) no longer darkens or hides the slide behind it |
| 2026-11-01 | trivial | Legacy OLE objects find their VML preview by the shape's `o:spid` as well as its `id`, so a save keeps the preview instead of a blank placeholder |
| 2026-10-23 | minor | Chart text colour (`c:txPr` on the axes, legend, data labels and chart; the title's run defaults) is written as well as read, so an imported chart's colours survive an edit and a save; `chart.options {textColor}`, Font Color on a chart (#1015) |
| 2026-10-16 | trivial | A `.ppsx` opened from the command line or the file association starts the slide show (#862) |
| 2026-10-15 | minor | `.thmx` row: Browse for Themes reads a theme's colours, fonts and effects; a `.pptx`/`.potx` brings its slide master and layouts (#807) |
| 2026-10-14 | minor | Community PR wave folded: one row each for `.pptx` (seven owned corpus files), outline, 3-D models, embedded fonts, text, effects, 3-D (extrusion sides draw now), SmartArt (written as a diagram) and VBA (tags and custom XML are kept) |
| 2026-10-12 | minor | SmartArt import lays each shape's text out on its `dsp:txXfrm` text rectangle instead of the shape box |
| 2026-10-13 | minor | EMF/WMF rectangle clip regions limit later drawing; EMF+ records remain |
| 2026-10-13 | minor | Embedded fonts read and written; TrueType, OpenType and Embedded OpenType faces drawn |
| 2026-10-13 | minor | Owned corpus round-trip (parts and text). Notes-master header, footer, date and slide-number text is written back |
| 2026-10-13 | minor | Owned corpus for comments, links and actions, custom shows, rotated groups and inherited placeholders. Paragraph `defRPr` and action sounds (including custom-show return) survive a save |
| 2026-10-13 | minor | Owned corpus for text effects, body layout, theme effects, fills, bevels and connectors. A run's inner shadow, reflection and soft edge, and a bevel preset with no kept 3-D XML, survive a save |
| 2026-10-14 | minor | 3-D models (`.glb`) round-trip, including an alternate-content fallback picture; animation bounce end is read and written (`corpus_media.rs`) |
| 2026-10-14 | minor | Chart trendlines are drawn (linear, exponential, logarithmic, polynomial, power, moving average, forecast, equation and R²) |
| 2026-10-14 | minor | Chart trendlines round-trip (`corpus_charts.rs`); merges, diagonal borders, columns, autofit, vertical text and WordArt warp are in that slice |
| 2026-10-13 | minor | Add-in tags on the presentation, slides and shapes read and written |
| 2026-10-13 | minor | Custom XML parts, the sensitivity label and custom properties kept on save |
| 2026-10-13 | minor | Owned corpus round-trip for tables, charts, animations, media, sections and masters. Handout-master header, footer, date and slide-number text is written back |
| 2026-10-31 | minor | Linked OLE objects stay linked on save: the external relationship is carried and re-created, so PowerPoint can still update the link (`linked_ole_kept.rs`) |
| 2026-10-14 | minor | PNG and JPEG slide export record their resolution (`scale` × 72 dpi; the default 2× picture is 144 dpi) |
| 2026-10-13 | trivial | Unchanged charts keep the embedded workbook (`ppt/embeddings/`) and chart relationships (#335) |
| 2026-10-12 | minor | EMF/WMF text and pattern brushes drawn; OLE (VML) and ActiveX previews read |
| 2026-10-12 | minor | Text warps rendered; their adjust values read and written |
| 2026-10-12 | trivial | Groups with a small legacy child coordinate space draw outlines, dashes, arrowheads and ink at their own width (#233) |
| 2026-10-11 | minor | Speaker notes: formatting shown in the notes pane and Notes Page and kept when they are edited |
| 2026-10-11 | minor | Animated GIF of the deck: export yes (#171) |
| 2026-10-10 | major | Created from PowerPoint 16.113.4's `CFBundleDocumentTypes`, `crates/pptx` reader/writer and tests, and the open round-trip issues |
| 2026-10-13 | minor | Comments: the writer emits the modern threaded part (`p188`) next to the flattened legacy one; the reader prefers the modern part and scales its EMU positions (#70) |
| 2026-11-02 | minor | Charts: a reversed value axis (`c:orientation val="maxMin"`) runs from the top (left on bar charts), and the horizontal axis line and its labels sit where `c:crosses` (`min`, `max`) or `c:crossesAt` put it, as does a scatter chart's vertical axis line; both are written back. Test `crates/pptx/tests/chart_axis_crossing.rs` |
| 2026-11-03 | minor | Charts: waterfall gap width, connector lines (read and written), chart style text sizes, index category labels and decrease labels below the bar, as PowerPoint draws them. Tests `crates/pptx/tests/chartex_waterfall_fidelity.rs`, `crates/render/tests/chartex_waterfall_render.rs` |
| 2026-11-03 | minor | D0098: charts read their style from `mc:AlternateContent` (`c14:style` minus 100, else the fallback `c:style`) when `c:chartSpace` has no direct `c:style`, so Office 2010+ charts draw with their style instead of style 2. Tests `crates/pptx/tests/chart_style_alternate_content.rs` |
| 2026-11-03 | minor | Charts: category labels with no angle in the file slant to -45° when the widest does not fit its band, and stay on one horizontal line when it does, as PowerPoint draws them. Test `crates/render/src/tests_chart_auto_slant.rs` |
