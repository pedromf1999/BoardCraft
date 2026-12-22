# Fitting into the ArtCraft ecosystem

Gathered on 4 December 2026 from ArtCraft's public pages; the sources are
listed at the end. The ecosystem is in early alpha and changes quickly.
**Check each point against the live repositories before relying on it**,
above all the files marked *not read*. The rules, versions and standards
(sections 4, 5 and 5.1) were checked again on 21 December 2026.

## 1. What ArtCraft is

- **"Crafting Apps"**: about 17 official desktop apps, plus approved
  community apps.
- **Stack:** pure Rust, with the UI in egui/eframe drawn by wgpu.
- **Platforms:** Windows, macOS and Linux, and often the web as well.
- **Licence:** MIT OR Apache-2.0.
- **Launcher:** `storytold/craft-launcher` installs and updates the apps.
- **Shared code:** `storytold/craft-libs`.

| Status | Apps |
|---|---|
| Early alpha | PhotoCraft, PdfCraft, AniCraft, FigCraft, Craft Anything |
| In development | VectorCraft, FilmCraft, LightCraft, EffectCraft, DesignCraft, TextureCraft, MaterialCraft, SoundCraft, WordCraft, DeckCraft, CADCraft, GridCraft |
| Community | SolidCraft (`tangency-labs/solidcraft`), MailCraft (`UCSLabs/mailcraft`), NoteCraft (`AlienTechSoftware/notecraft`) |

**None of them is a reference board or moodboard.** That is BoardCraft's
place.

## 2. How the launcher installs an app

- **Where apps come from.** Community apps are installed from their own
  GitHub repository's releases. Each is pinned in the launcher's catalogue
  (`CraftApp::repo`, `AppKind::Community`).
- **How to get listed.** A community app must be **approved**, and **no
  submission process is documented**. Ask the ArtCraft team, on their
  Discord or in a GitHub discussion, before counting on it.
- **Checksums.** Every download is checked against the release's
  `SHA256SUMS.txt`.
- **macOS.** The launcher installs only apps signed with the app team's own
  Developer ID (`CraftApp::mac_team`). An unsigned app is "open-only" on
  macOS.
- **Release assets.** These are the launcher's own names; copy the pattern:
  - Windows: `<name>-<ver>-windows-x64.msi` (also arm64 and x86), and
    `<name>-<ver>-windows-x64-portable.zip`.
  - macOS: `<name>-<ver>-macos-universal.dmg`, signed and notarized.
  - Linux: `.AppImage`, `.deb`, `.rpm`, `.flatpak` and `.tar.gz`.
- **App id.** A reverse-DNS id such as `io.github.<owner>.boardcraft`.
  The icon goes at
  `assets/app-icon/hicolor/256x256/apps/<id>.png`.
- **Install paths.** Windows: `C:\Program Files\ArtCraft\<App>`, or
  per-user `%LOCALAPPDATA%\Programs\ArtCraft\<App>`. macOS:
  `/Applications/<App>.app`.

## 3. Automation: what every app is expected to offer

These come from the AGENTS.md shared by their repositories.

| Rule | What it says |
|---|---|
| 18 | `<app>-cli mcp` "MUST refuse to start without `--automation-read-root` and `--automation-write-root`", and must refuse any file access outside those folders. |
| 14 | Panels should change state only through **registered commands**. Every feature should also work without the window, through the automation interface. |
| 15 | Never present partial or placeholder behaviour as success. |

PhotoCraft's layout is the model to follow:

- **Binaries:** `photocraft` (the window) and `photocraft-cli` (headless).
- **CLI subcommands:** `run`, `batch` and `mcp`.
- **Control channel:** the window also accepts `--control`, a loopback-only
  channel with authentication.
- **Commands:** command ids live in one registry, and the menus map to
  them.
- **Workspace:** `apps/<app>`, `apps/<app>-cli` and `xtask/`.

For BoardCraft, this means a `boardcraft-cli` that can work on `.blk`
files without the window. Examples:

- list elements;
- add a picture or a note;
- export a page to PNG or PDF;
- search text;
- `mcp` for AI agents.

Design the command registry in from the start; adding it later is a
rewrite.

## 4. Shared crates (`storytold/craft-libs`, tag `v0.1.0`)

- **Toolchain.** Rust **1.95+**, edition 2024, and **egui 0.37** (it was
  0.36 on 4 December). craft-libs and PhotoCraft replace it with their own
  copy, `storytold/egui`, through `[patch]`. BoardCraft uses the plain 0.37
  from crates.io until a craft-libs crate needs that copy.
- **Pinning.** Depend through git, with every craft-libs crate on one
  `rev` that is merged on their `main` (rule 10).
- **Lockfile.** Commit `Cargo.lock` and build with `--locked`.

Crates likely to be useful:

| Crate | What it does |
|---|---|
| `craft-ui` | Docking layout, theme |
| `craft-dialogs` | Native file dialogs that do not block |
| `craft-settings` | `config.toml` with backup and migrations |
| `craft-atomic` | Crash-safe file replacement |
| `craft-keymap`, `craft-menu` | Shortcuts and menus |
| `craft-automation`, `craft-ipc` | Control channel, single instance |
| `craft-color-ui` | Colour picker and eyedropper |
| `craft-gpu-device` | wgpu device choice |
| `craft-i18n` | Translations, with English as the key |
| `craft-xtask` | `cargo xtask` helpers, icon packing |

The list is partly from a summary, not read line by line; check before
using a crate.

## 5. Rules that bind a contributor

| Rule | What it says |
|---|---|
| 23 | "You MUST NOT copy another product's code, assets or wording, and MUST NOT read GPL, LGPL or AGPL source." It is a MUST, with no exceptions. BoardCraft follows it: see CLAUDE.md, "Origin and licence". |
| 24 | Every asset and fixture must be our own work, with its provenance recorded in the same change. |
| 26 | A new dependency's licence must be on their `standards/licences.md` (list in §5.1). Check it before adding any crate. |
| 22 | No other company's trademarked product or feature names for our features (`standards/naming.md`). Naming another program truthfully is allowed, so the feature is "Music Player" and its button that starts Spotify says "Open Spotify". No logos of others. |
| — | The ArtCraft name, logo and "A" mark are **not** licensed: do not use them. |
| 10 | Git dependencies should come only from `storytold`. |
| 21 | **Accessibility:** keyboard focus moves egui focus; contrast 4.5:1 for text and 3:1 for controls; colour is never the only signal. |
| 14 | **Theme:** colours, sizes and fonts come from theme tokens. |
| — | **Text:** user-facing strings go through `craft-i18n`, in English. Translations live in `storytold/craft-i18n`. |
| — | `unsafe` is forbidden in their workspaces, apart from listed exceptions: small crates that wrap a system call which has no safe way (`craft-win32`, `craft-font-os-windows`, checked on 22 December 2026). BoardCraft has none, since 22 December 2026. |

### 5.1 The standards (`craft-contrib/standards/`)

Read on 21 December 2026: `clean-room.md`, `licences.md`, `naming.md`,
`accessibility.md`, `pull-requests.md`, and the first half of `testing.md`.
Not read: the rest of `testing.md`, the other standards, the RFCs, and each
app's `docs/`.

- **Licences allowed:** ISC, MIT, MIT-0, BSD-2-Clause, BSD-3-Clause,
  Apache-2.0 (also with the LLVM exception), Unicode-3.0,
  Unicode-DFS-2016, Zlib, BSL-1.0, 0BSD, Unlicense, IJG, NCSA,
  CDLA-Permissive-2.0, CC0-1.0, CC-BY-4.0, CC-BY-SA-4.0, OFL-1.1,
  Ubuntu-font-1.0, Bitstream-Vera, public domain. MPL-2.0 is allowed for
  crates used unmodified.
- **Fonts** belong in `storytold/craft-fonts`, not in an app's repository,
  and come from the font's own open-source release. This affects Selawik
  in phase 3. A font installed on the machine (Segoe UI) may be read at
  run time, but not shipped, and should not appear in published
  screenshots.
- **Attribution:** every asset is recorded in the change that adds it.
  Their file is `ATTRIBUTION.md`; ours is `docs/PROVENIENCIA.md` for now.
- **Test files** must be ours, with where they came from recorded.
- **Names:** a visible feature must not carry another company's product or
  feature name.
- **Accessibility:** everything works from the keyboard; a drawn surface
  such as our board publishes its elements to screen readers (AccessKit);
  whatever is done by dragging can also be done without dragging.
- **Tests** guard behaviour that a plausible change could break. No tests
  for constants, defaults, wiring or library behaviour.

The picture of Blackboard's window that came with the sample board is not
part of the repository: their rules want only our own app in published
screenshots.

## 6. Sources

- [ArtCraft – apps](https://getartcraft.com/apps)
- [craft-launcher](https://github.com/storytold/craft-launcher) and its [AGENTS.md](https://github.com/storytold/craft-launcher/blob/main/AGENTS.md), [install-sources.md](https://github.com/storytold/craft-launcher/blob/main/docs/install-sources.md)
- [PhotoCraft](https://github.com/storytold/photocraft) and its [AGENTS.md](https://github.com/storytold/photocraft/blob/main/AGENTS.md)
- [craft-libs](https://github.com/storytold/craft-libs) and its [AGENTS.md](https://github.com/storytold/craft-libs/blob/main/AGENTS.md)
