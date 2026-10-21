<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/com.hillyard_tech.broadside.png" width="128" height="128" alt="Broadside icon: a ship's cannon firing at a slide, on deep-sea navy">
</p>

<h1 align="center">Broadside</h1>

<p align="center">
  <b>The presentation app of Jolly Roger Office.</b>
</p>

<p align="center">
  Build decks with themes, layouts, shapes, pictures, tables, charts, transitions and animations,
<<<<<<< HEAD
  open and save .pptx presentation files, and present them full screen. Native on Linux, Windows,
  macOS and FreeBSD, and in the browser. Every button is also a command that the CLI and AI agents
=======
  open and save .pptx presentation files, open PowerPoint 97–2003 .ppt files, and present them full
  screen. Native on macOS, Windows, Linux
  and FreeBSD, and in the browser. Every button is also a command that the CLI and AI agents
>>>>>>> 1f70ad7c (#239: open PowerPoint 97-2003 .ppt/.pot/.pps files)
  (through MCP) can drive.
</p>

> Based on DeckCraft by the ArtCraft team (MIT OR Apache-2.0). Broadside is a local fork with its
> own name, icon and Parchment / Midnight Sea look; behaviour, shortcuts and file formats follow
> DeckCraft. It is not affiliated with the ArtCraft team or with Microsoft.

<p align="center">
  <img alt="Broadside editing the sample deck: navy title bar and tabs, parchment ribbon, slide thumbnails, notes" src="docs/images/broadside-edit.png" width="900">
</p>

## What works today

Broadside inherits everything DeckCraft does today (alpha, heading for beta; see the
[roadmap](ROADMAP.md)). It can:

- **Make decks**: slide masters and eleven layouts with placeholders that inherit position and
  formatting, ten original themes (including Broadside's pirate themes Treasure Map and Midnight Voyage) with colour and font schemes, sections, notes, comments,
  headers and footers, custom slide sizes.
- **Draw**: 150+ preset shapes with adjust handles, connectors that stay glued to shapes, freeform,
  curve and scribble tools, merge shapes (union, combine, fragment, intersect, subtract), gradient,
  picture and pattern fills, outlines with dashes and arrowheads, shadows, glow, soft edges and
  reflections.
- **Write**: in-place text editing with full font and paragraph formatting, bullets and numbering,
  columns, autofit, vertical text, fields and hyperlinks.
- **Add content**: pictures with crop and corrections, tables with styles, charts, SmartArt basics,
  audio and video (MP3, AAC, FLAC, ALAC, Ogg, Opus, WAV, AIFF; H.264, HEVC, VP9, AV1).
- **Present**: transitions (including Morph), entrance/emphasis/exit and motion-path animations,
  by-paragraph builds, full-screen slide show, presenter view, pen, rehearse timings, media playback.
- **Exchange files**: open and save .pptx presentations, open PowerPoint 97–2003 .ppt/.pps files, export PDF (slides, notes pages, handouts
  with selectable text), PNG/JPEG, an animated GIF of the deck and outlines. Unsaved work is kept by AutoRecover.
- **Automate**: 200+ commands with undo, all scriptable from the CLI, a JSON control channel and an
  MCP server for AI agents.

<table>
  <tr>
    <td width="50%"><img alt="The start page with its greeting" src="docs/images/broadside-start.png"><br><sub>Start page (Pirate speak on)</sub></td>
    <td width="50%"><img alt="The sample deck in the Treasure Map theme" src="docs/images/broadside-pirate-theme.png"><br><sub>Treasure Map slide theme</sub></td>
  </tr>
  <tr>
    <td width="50%"><img alt="Midnight Sea dark appearance" src="docs/images/broadside-dark.png"><br><sub>Midnight Sea (dark appearance)</sub></td>
    <td width="50%"><img alt="The About box" src="docs/images/broadside-about.png"><br><sub>About</sub></td>
  </tr>
</table>

## Pirate speak

A little pirate flavour lives in the chrome only: the start page greeting, empty states and About.
Menus, commands, dialogs and errors stay plain English. Turn it off in Preferences, on the File ▸
Account page, or with the `view.pirateSpeak {"on": false}` command. The names and flavour strings
live in one place, `crates/model/src/brand.rs`.

## Updates

Broadside never updates itself: the upstream self-updater (craft-update) is not built in, and the
AppImage carries no update channel. New versions come with Jolly Roger Office.

## Getting started

```sh
cargo run --release -p deckcraft -- --sample               # the app, with the sample deck
cargo run --release -p deckcraft-cli -- render --sample --all --scale 1 out/
cargo run -p deckcraft-ui-egui --example ui_shot -- shots/  # headless screenshots of the window
cargo xtask ci                                             # the quality gate before every commit
```

The crates and binaries keep their `deckcraft` names; everything a person sees says Broadside.

On Linux, the build also needs the ALSA library for slide-show sound (`libasound2-dev` on Debian and
Ubuntu). Fonts come from [craft-fonts](https://github.com/storytold/craft-fonts) (OFL and other open
licences): point `CRAFT_FONTS_DIR` at a checkout, or put one at `../craft-fonts`; without it the app
uses your system fonts.

### Logs

The desktop app writes its `log` records to standard error and to `logs/deckcraft.log` in the
settings directory, beside `ui.json` and `prefs.json` (Linux `~/.config/broadside/logs/`, or
`$XDG_CONFIG_HOME/broadside/logs/`; macOS `~/Library/Application Support/Broadside/logs/`; Windows
`%APPDATA%\Broadside\logs\`). A start from a desktop menu or the Dock has no terminal, so this file
is what to attach to a bug report: the crash guard's panic report, a failed crash-recovery save,
Parts skipped on import and audio output problems land there. Each launch moves the
previous log to `deckcraft.1.log` (and that one to `deckcraft.2.log`), so the log of a run that
crashed survives the next start. The file stops growing at 16 MiB. `--version` writes no file.

| Variable | Effect |
|---|---|
| `RUST_LOG` | Log levels for standard error and the log file. Default: `info` for Broadside's own crates, `warn` for everything else. env_logger-style directives replace that, e.g. `RUST_LOG=debug`, `RUST_LOG=warn,deckcraft_pptx=trace` or `RUST_LOG=info,wgpu_core=warn`; a directive ending in `*` covers every target starting with it (`deckcraft*=debug`). |

The logger is `apps/deckcraft/src/logging.rs`; the realtime audio callback does not log. The web
app logs to the browser console instead.

## Agents, CLI and MCP

Every action in Broadside is a command with a stable id, so people, scripts and AI agents use the
same verbs:

```sh
deckcraft-cli commands format.          # list commands
deckcraft-cli run --sample --cmd 'slide.new={"layout":"titleOnly","title":"Hello"}' --save hello.deckcraft
deckcraft-cli mcp                       # MCP server over stdio (headless)
deckcraft-cli mcp --connect 7990        # drive the running app (broadside --control 7990)
deckcraft-cli mcp --automation-read-root DIR --automation-write-root DIR   # confine the headless agent to folders
```

## Roadmap

See [ROADMAP.md](ROADMAP.md), [docs/gaps.md](docs/gaps.md) and
[docs/parity-checklist.md](docs/parity-checklist.md) (inherited from DeckCraft).

## License and credits

Broadside is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Copyright (c) 2026 Hillyard Tech; portions Copyright (c) 2026 ArtCraft Team and the DeckCraft
contributors. Required notices are in [NOTICE](NOTICE).

**Based on DeckCraft by the ArtCraft team (MIT OR Apache-2.0):** <https://github.com/storytold/deckcraft>.

Bundled fonts, icons, images and other assets keep their own open licenses; each one is listed
with its author, source and license in [ATTRIBUTION.md](ATTRIBUTION.md). Broadside's icon and
pirate themes are original work drawn or defined in code. The ArtCraft name, wordmark and logos are
trademarks of the ArtCraft Team; Broadside does not use them.
