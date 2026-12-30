# BoardCraft

## What this is

BoardCraft is an infinite reference board for design work. You collect
pictures, notes, task lists, tables, drawings and groups on one canvas,
saved as a single `.bcraft` file. It is written in **pure Rust** to fit the
**ArtCraft "Crafting Apps"** ecosystem: egui/eframe, wgpu and shared
`craft-libs`.

It does what **Blackboard** does, and also opens and saves its `.blk`
files. Blackboard is the owner's earlier app in Python + PyQt6, used on a
board of about 900 elements and 200 MB. BoardCraft is **new code**,
written from Blackboard's *behaviour*, not translated from its source.

The owner is a product/industrial designer, not a programmer.
Explain what you change and why in plain terms, and prefer clear code over
clever code. The app itself is the test: after every change it must still
start and behave normally.

## Read first

| File | What it is |
|---|---|
| `docs/PLANO.md` | Phases, the order of work, and what the owner sees at the end of each. Start here. |
| The owner's private notes | On the owner's computer only, not in the repository: where the real board and the private files are. |
| `docs/DOCUMENTO-DE-DESIGN.md` **in the Blackboard repository** | Blackboard's design document, in Portuguese: every feature, how it behaves, why, and the traps already fallen into. **This is the specification.** It is not copied here. |
| `docs/FILE-FORMAT.md` | The `.bcraft` and `.blk` format, the same inside, including the compatibility rules that have each cost data once. |
| `docs/ARTCRAFT.md` | What the ecosystem expects: CLI/MCP, packaging, rules, crates. |
| `docs/PROVENIENCIA.md` | Where everything that is not our own code came from. See "Origin and licence". |
| `amostra/` | `sample.blk` (one of everything) and `sample-rows.json` (its rows). Test fixtures. |
| `locales/` | The words of the program in 29 languages, with English as the key. A new phrase in the code goes into every one of them; a test checks it. |

## Origin and licence (a rule, not advice)

Blackboard is a fork of BeeRef and therefore **GPL-3**. BoardCraft is meant
to be **MIT OR Apache-2.0**, like ArtCraft, and must stay clear of being a
derivative work. The owner decided the following on 4 December 2026:

- **The Blackboard repository is on this computer for reference only.**
  - Never modify it, commit to it or build from it.
  - Its `docs/` folder may be read freely.
  - The installed app (`%LOCALAPPDATA%\Programs\Blackboard\Blackboard.exe`)
    may be run to watch how something behaves. Use copies of boards only.
- **Its source code (`.py` files, tests included) is never read.** The
  owner decided this on 21 December 2026. ArtCraft forbids reading GPL
  source without exception (rule 23), so one look could keep BoardCraft
  out. The same goes for BeeRef and any other GPL, LGPL or AGPL source.
  - Settle a question about behaviour from the design document, by running
    Blackboard, or by asking the owner.
  - When searching the Blackboard repository, search only its `docs/`.
- **Never translate** Python into Rust, line by line or structure by
  structure.
- **Never copy** Blackboard's or BeeRef's assets: icons, cursors, fonts,
  pictures, wording of messages.
  - Make new ones, and record their provenance (ArtCraft rule 24).
  - One exception: the program's icon, the slanted "B". The owner drew it
    and gave it to BoardCraft too, on 22 December 2026.
  - The note font for Mac and Linux, Selawik, came from Selawik's own
    release, under its SIL Open Font License.
- **`docs/FILE-FORMAT.md` already describes the file format.** Reading or
  writing the same format is interoperability, not copying.
- **Do not use** the ArtCraft name or logo as BoardCraft's own.
- Before every dependency, check its licence against ArtCraft's allowed
  list (see `docs/ARTCRAFT.md`, rule 26).

## Environment

- **Shell:** Windows, PowerShell.
- **Toolchain:**
  - Rust stable **1.95 or newer**, edition 2024, MSVC toolchain. That
    needs Visual Studio Build Tools with "Desktop development with C++".
  - Install tools only with the owner's OK.
- **Tools:** `git` and `gh`.
- **Remote:** `pedromf1999/BoardCraft`, **public** since 22 December 2026.
  - Everything pushed is for anyone to read: no names of real boards,
    clients, people or folders, also not in commit messages.
  - Commits use GitHub's no-reply address. Create nothing else on GitHub
    without asking.
- **Suggested workspace layout:**
  - `crates/board-core`: model, `.blk` reading and writing, commands and
    undo. **No UI.**
  - `crates/board-render`: drawing the board with wgpu.
  - `crates/board-sketch`: the paint of sketch pages: layers, brushes,
    blending, undo; no UI.
  - `crates/board-web`: pictures from the internet, for pasted links and
    for an AI app that may change boards.
  - `crates/board-bell`: the sound of an alarm, played by the system.
  - `crates/board-music`: what plays on this computer, asked of Windows.
  - `crates/board-puck`: how a 3D mouse is pushed, asked of Windows.
  - `crates/board-pen`: whether a pen or a finger touches, asked of Windows.
  - `apps/boardcraft`: the window (eframe).
  - `apps/boardcraft-cli`: headless, including `mcp`.

  `unsafe` is forbidden everywhere. The owner decided on 22 December 2026
  to give up a feature rather than have it: ask before going back on that.

  The CLI and the window share `board-core`, so every feature has a
  command before it has a button (ArtCraft rule 14).
- **Checks before every commit:**
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`

## Engineering principles

These are learned from Blackboard; the reasons are in the design document.

1. **`f64` for everything in board space.** Positions reach ±4 × 10⁹ and
   scales run from 10⁻⁴ to 3 × 10⁶. Subtract the camera before going to
   `f32`/GPU.
2. **The file never loses anything.**
   - Never read elements by a list of known types.
   - Keep unknown JSON keys, unknown types and unknown meta keys.
   - Changes are additive only.
   - See `docs/FILE-FORMAT.md` §2.
3. **Pictures stay compressed in memory.**
   - Decode them at the size they are drawn, in the background.
   - Drop them when they are out of sight.
   - Blackboard once held 5.3 GB for a 126 MB board; after this rule it
     held under 1 GB. 500–700 MB is acceptable.
4. **Smoothness first.** The target is 16 ms per frame (60 fps) on the
   owner's real board, whole board in view, while panning and zooming.
   Measure before optimising and after.
5. **Undo is exact.** Every action returns exactly to the previous state:
   positions, group boxes, fastened line ends, selection.
6. **What is measured on screen stays the same size at any zoom:**
   handles, grid lines, snapping distance, pinned notes' buttons.
7. **Notes must wrap identically on every OS.** They use Segoe UI
   9 pt at 96 dpi on Windows. Mac and Linux do not have it: there they use
   Selawik (`assets/fonts`), whose letters are as wide. The owner decided
   that on 26 December 2026. A test in `board-render/src/fonts.rs` holds
   the rows of the sample; `compare_letters_on_a_board` compares the two on
   a copy of a real board. Show the owner before changing either font.

## Working with the owner

- **Language.** Talk to the owner in **European Portuguese**: short, plain,
  no jargon, with a table for numbers before and after. Code, comments and
  commit messages stay in English: plain words, saying why rather than
  what.
- **Requests come numbered** ("12 - ...").
  - Do them one at a time, each in its own commit.
  - When a request can be read more than one way and the reading changes
    the work, ask first, with two or three options and the recommended one
    first. Otherwise take the sensible reading and say which.
  - Add nothing that was not asked for without asking.
- **For every change:**
  1. Implement it.
  2. Run the three checks above.
  3. Add tests for what changed. For a bug, add a test that fails without
     the fix, and check that it does.
  4. Look at it in the real window, with screenshots.
  5. Commit, with the message written to a file: prose saying what changed
     and why. No co-author line: the owner wants no AI product named.
  6. **Start the app** so the owner can try it, without being asked.
  7. Report in Portuguese: what changed, what to look at, any numbers.
  8. Then **wait**.
- **Version number.** It goes up **only when publishing**, never per
  request or per commit, and every time then: after 0.3.8 comes 0.3.9.
- **What Is New.** The program tells what changed after an update. Every
  version needs its few lines in `apps/boardcraft/src/news.rs`; a test fails
  without them.
- **Publish only when told** ("publica"). Asking for a change is not that:
  until then nothing is pushed either. Notes for a release are in
  Portuguese: what changed in plain words, and how to install.
- **Bugs.** Reproduce a reported bug before fixing it, on a read-only copy
  of a real board.
- **Names of AI products.** Only in `board-core/src/connect/apps.rs`, which
  shows a person the AI apps on their own computer (the owner's OK of
  26 December 2026). Its tests aside, nowhere else: not in the guide, commit messages or
  release notes.
- **Dependencies.** Do not add one without asking. Each phase in
  `docs/PLANO.md` lists the crates it needs, so the owner can approve them
  once per phase.
- **The owner's own work.**
  - The owner works in Blackboard every day. Never close or touch their
    running Blackboard, and never write to their real boards.
  - Their real board is named in the private notes; without them, ask.
    Copy it to a scratch folder and open the copy read-only.
  - Never touch the owner's clipboard or move the real mouse in tests.
  - A test window must never leave a "save changes?" dialog behind.
