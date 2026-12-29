# BoardCraft: a free reference board and moodboard

BoardCraft is an open-source reference board for Windows, macOS and Linux, on an
infinite canvas. Collect reference pictures and PDFs, write notes and task lists,
draw, make a moodboard or a mind map, and connect it all with arrows. Everything
is saved in one file on your computer, without an account.

![A board for designing a desk lamp: groups of pictures, a brief, a task list, a table, a sketch and arrows between them](docs/images/boardcraft.png)

BoardCraft is written in Rust, with egui and wgpu, and contains no `unsafe`
code of its own. It opens large boards quickly and stays smooth: a board of
900 elements and 200 MB is on the screen in under a second.

## What it does

- **Pictures and PDF pages:** drop or paste them, crop, turn, flip, grey,
  outline, caption.
- **Notes:** formatted text, lists, tables, and task lists that reorder by
  dragging. Spelling in seven languages.
- **Drawings and arrows** whose ends stay fastened to what they point at.
- **Sketch pages:** paper with layers, blend modes, brushes that feel the
  pressure of a pen, and one button that copies the sketch as a picture.
- **Groups, pages, a colour legend, pins and stamps.**
- **At hand:** a library of the PDFs on the board, a calculator that also
  converts units, and a clock with timer, stopwatch and alarms.
- **Links and emails** as cards that open the original.
- **Mouse, pen, touch and 3D mouse.**
- **30 languages.**
- **Without the window:** `boardcraft-cli` reads, searches, converts and
  exports boards, and lets AI assistants read them over MCP. They
  change a board only when you switch that on.

## Install

Download the newest version from
[Releases](https://github.com/pedromf1999/BoardCraft/releases). Nothing is
signed yet, so Windows and macOS may warn that they do not know the program.

- **Windows:** `…-windows-x64.msi` installs it for your user, without
  administrator rights. `…-portable.zip` runs without installing.
- **macOS 11 or newer:** `…-macos-universal.dmg`, for Apple and Intel
  processors.
- **Linux:** `…-linux-x64.deb`, or `…-linux-x64.tar.gz` to run it without
  installing.

How to use it: [docs/HOW-TO-USE.md](docs/HOW-TO-USE.md).

## Files

Boards are `.bcraft` files. The format is an SQLite database, described in
[docs/FILE-FORMAT.md](docs/FILE-FORMAT.md). BoardCraft also opens and saves
the `.blk` files of [Blackboard](https://github.com/pedromf1999/Blackboard_Software),
which are the same inside. BoardCraft is new code: Blackboard's source was not
read to write it (see [docs/PROVENIENCIA.md](docs/PROVENIENCIA.md)).

## Build

Rust 1.95 or newer:

```
cargo run --release -p boardcraft
```

## Translations

Each language is a text file in `locales/`. They were written with the help of
AI and have not been checked by native speakers yet. Corrections are welcome.

BoardCraft is an independent project. It uses open-source libraries of the
[ArtCraft](https://getartcraft.com) apps but is not made or endorsed by them.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), whichever you prefer. The
dictionaries and fonts that come with it have their own licences, listed in
[docs/PROVENIENCIA.md](docs/PROVENIENCIA.md).
