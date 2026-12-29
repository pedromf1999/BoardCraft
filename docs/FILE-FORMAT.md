# The board file: a specification

BoardCraft's own files end in **`.bcraft`** since 22 December 2026, and
Blackboard's in `.blk`. **They are the same inside**: everything below is
about both, and has to stay so. Converting is copying to the other name.
Nothing in the file tells the two apart, and nothing may depend on the name
except which program a double click opens.

- New boards are saved as `.bcraft`.
- A `.blk` that is opened is saved as `.blk`, where it is: its owner may go
  on using it in Blackboard. Save As offers both.

What a Blackboard board file holds, written so that BoardCraft can read and
write the same files without anyone reading Blackboard's source. It was put
together on 4 December 2026, from Blackboard 18.5. Two sources were used:
real files (a copy of a real board, and `amostra/sample.blk`)
and short experiments run against the running application.

`amostra/sample-rows.json` lists every row of `amostra/sample.blk`. Use
both as test fixtures.

## 1. The container

- A `.blk` file is a **SQLite 3 database**. The older extension `.bee`
  (from the upstream program) is the same format.
- `PRAGMA application_id = 2060242126` and `PRAGMA user_version = 2`.
  - Files with `user_version` 1 come from very old versions. They have a
    `filename` column instead of `data`. Blackboard migrates them by
    adding `data` and setting it to `{"filename": ...}`. BoardCraft may
    refuse them or open them read-only.
- Tables:

| Table | Always there | Purpose |
|---|---|---|
| `items` | yes | One row per element on any page |
| `sqlar` | yes | The bytes of each picture (SQLite Archive layout) |
| `blackboard_meta` | in every file Blackboard saved | Board-level key/value settings |
| `blackboard_item_sheets` | only with pages | Which page an element is on, when it is not the first page |

```sql
CREATE TABLE items (
    id INTEGER PRIMARY KEY,
    type TEXT NOT NULL,
    x REAL DEFAULT 0, y REAL DEFAULT 0, z REAL DEFAULT 0,
    scale REAL DEFAULT 1, rotation REAL DEFAULT 0, flip INTEGER DEFAULT 1,
    data JSON
);
CREATE TABLE sqlar (
    name TEXT PRIMARY KEY,
    item_id INTEGER NOT NULL UNIQUE,
    mode INT, mtime INT default current_timestamp, sz INT, data BLOB,
    FOREIGN KEY (item_id) REFERENCES items (id)
        ON DELETE CASCADE ON UPDATE NO ACTION
);
CREATE TABLE IF NOT EXISTS blackboard_meta (
    key TEXT PRIMARY KEY, value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS blackboard_item_sheets (
    item_id INTEGER PRIMARY KEY, sheet_id INTEGER NOT NULL
);
```

## 2. The compatibility rules (most important part)

These rules have each cost the owner data once. They are not optional.

1. **Never read elements by a list of known types.**
   - Read the elements that have a `sqlar` row (pictures) and then
     *every other* row, whatever its `type`.
   - An element of a type BoardCraft does not know is shown as a
     placeholder: a red box that says so.
   - On save, that element's row is left exactly as it was.
   - Listing known types once silently deleted groups and drawings: the
     unknown rows were never loaded, so the next save removed them.
2. **Additive changes only.**
   - New information goes into new JSON keys, new `blackboard_meta` keys or
     new tables. Each must have a default that means "as before".
   - Never change the meaning of an existing key.
3. **Keep what you do not understand.**
   - When rewriting a row's `data`, start from the JSON object that was
     read, change only the keys you own, and keep the rest.
   - Do the same for `blackboard_meta` keys.
4. **Pictures are written once.**
   - A save updates `items` rows in place. `sqlar` bytes are written when a
     picture is added, and again only when the row holds another picture.
   - That happens after compacting, and when two computers add a picture to
     the same board: both get the same id. The id alone never says that the
     bytes are the same.
   - Removing an element deletes its `items` row, and with it its `sqlar`
     row.
5. **Ids are stable.**
   - `items.id` is the element's identity in the file (Blackboard calls it
     the *save id*).
   - Other rows point to it: `parent_group`, line `ends`, and the pin's
     `after`.
   - Keep the ids of existing elements when saving.

## 3. The `items` row

| Column | Meaning |
|---|---|
| `id` | Save id; see rule 5. |
| `type` | `pixmap` (picture or PDF page), `text` (note), `group`, `draw` (line or sketch), or anything else (keep it). |
| `x`, `y` | Position of the element's local origin, **in its parent's coordinates**. For a top-level element the parent is the board; for a grouped one it is the group (see `parent_group`). |
| `z` | Stacking order among siblings: higher is drawn on top. Children are drawn above their group's box. |
| `scale` | Uniform scale factor. |
| `rotation` | Degrees, `0 <= r < 360`. Positive turns **clockwise on screen**, because y points down. |
| `flip` | `1` or `-1` (mirrored left-right). |
| `data` | JSON object: the per-type keys below, plus the common keys. |

### 3.1 Coordinates are huge: use `f64` everywhere

A real board (797 elements) has these values:

| Value | Smallest | Largest |
|---|---|---|
| `x` | −1.78 × 10⁹ | 1.16 × 10⁹ |
| `y` | −6.1 × 10⁷ | 3.93 × 10⁹ |
| `scale` | 8.9 × 10⁻⁵ | 2.7 × 10⁶ |

`f32` keeps about 7 significant digits, which at 10⁹ means steps of about
100 units. So:

- Keep world coordinates, transforms and the camera in `f64`.
- Before handing anything to the GPU in `f32`, subtract the camera centre
  (in `f64`).
- `amostra/sample.blk` has two elements placed to test this: a note at
  (1e9, −3e9) with scale 1e-4, and a picture at (−1.7e9, 3.9e9) with scale
  2.7e6.

### 3.2 From local coordinates to the parent's

The `stretch` key (common keys, below) holds a non-uniform stretch
`(sx, sy)`, which defaults to `(1, 1)`. A point `p` in the element's local
coordinates maps to its parent like this:

```
1. r = rotate(p, rotation)                  # clockwise on screen, y down:
                                            # (x cos t - y sin t, x sin t + y cos t)
2. b = (r.x * flip * sx,  r.y * sy)         # flip and stretch, AFTER the rotation
3. q = (x, y) + scale * b                   # uniform scale, then the position
```

- Rotation and scale are both about the local origin `(0, 0)`.
- **The order matters, and it is not the obvious one:** the flip and
  stretch are applied after the rotation. This is how Blackboard does it.
- To reach board coordinates, repeat the mapping up the chain of
  `parent_group`s.

Test vectors, measured in Blackboard:

| Element | Local point | In parent |
|---|---|---|
| pos (10, 20), scale 2, rotation 90, flip −1, no stretch | (0, 0) | (10, 20) |
| same | (100, 0) | (10, 220) |
| same | (0, 100) | (210, 20) |
| pos (5, 7), scale 1.5, rotation 30, flip −1, stretch (2, 3) | (10, 20) | (9.0192, 107.4423) |

### 3.3 Common `data` keys (any type)

| Key | Type | Meaning |
|---|---|---|
| `parent_group` | int | Save id of the element that holds this one. Usually a group. A picture can also hold what was sketched on it. Missing: on the board. |
| `name` | string | The name the user gave it (layers panel). |
| `stretch` | [sx, sy] | Only present when not (1, 1). |

- Children may come before their parent when rows are read: pictures are
  read first. Resolve `parent_group` after everything is loaded.
- A missing parent puts the element on the board.

## 4. Types

### 4.1 `pixmap`: a picture or a PDF page

The bytes are in `sqlar`, joined on `sqlar.item_id = items.id`.

| Key | Type | Meaning |
|---|---|---|
| `filename` | string or null | Where it came from. Informational only. |
| `opacity` | float 0–1 | |
| `grayscale` | bool | Drawn in grey. The stored bytes stay in colour. |
| `crop` | [x, y, w, h] | The visible part, in **image pixel coordinates**. |
| `outline_width` | number | Width of the contour around the picture; 0 = none. |
| `outline_color` | RGBA | |
| `caption` | string | Words in a band under the picture (`""` = no band). |
| `caption_html` | string | The caption with its looks; see 4.7. Only BoardCraft writes it. |
| `caption_align` | `"left"`, `"right"` or `"center"` | Missing = centre. Only BoardCraft writes it. |
| `caption_color` | RGBA | Background of the caption band. |
| `band_scale` | float | Size factor of the caption text; only when ≠ 1. |
| `page` | int | For a PDF: which page is shown, **0-based**; only when ≠ 0. |
| `link_icon` | string | Base64 PNG of a website's icon (web link previews). |
| `link_title` | string | Title of the linked page. |
| `link_card` | bool | Drawn as a "card" (picture plus title band) instead of a picture with a caption. |
| `link_card_band` | float | Width ratio of the card's band; only when not the default. |
| `pin` | object | Pinned to the window; see 4.5. |

About crop and local coordinates:

- The element's local coordinates are the image's pixel coordinates.
- The visible rectangle is `crop`, sitting at its own pixel position. Local
  point `(crop.x, crop.y)` is the visible top-left corner; it is not
  `(0, 0)`.
- For an uncropped picture, `crop` is `[0, 0, width, height]`.

About `sqlar`:

- `name` is `NNNN.ext` or `NNNN-originalname.ext`, where `NNNN` is the
  save id, zero-padded to 4 digits.
- `mode` is 420 (0o644), and `sz` is the length of the data.
- Blackboard writes `data` uncompressed. Per the SQLite Archive convention,
  `data` is zlib-compressed when `sz != length(data)`; handle that case too.

What `data` holds:

- Formats seen: `jpg`, `png` and `pdf`. A `pdf` row holds the **whole PDF
  file**, and `page` picks the page.
- On that board: 505 jpg, 49 png and 4 pdf, 183 MB in total.

Missing `sqlar` row: if a `pixmap` row has none, show the placeholder and
keep the row.

#### Layers of a sketch page

Only BoardCraft writes these. A page whose object in `blackboard_meta` has a
`sketch` key is a sheet of paper:

| Key of `sketch` | Type | Meaning |
|---|---|---|
| `size` | [w, h] | The paper in pixels, at most 8192 each. Its top left is at 0, 0. |
| `paper` | [r, g, b] | Its colour. |
| `clear` | bool | The background is transparent; only when true. |

Its layers are the `pixmap` elements of the page, from the lowest `z` to the
highest. What is outside the paper is not shown. Each has a `layer` object:

| Key of `layer` | Type | Meaning |
|---|---|---|
| `name` | string | |
| `blend` | string | How it mixes with those below: `normal`, `darken`, `multiply`, `color-burn`, `linear-burn`, `lighten`, `screen`, `color-dodge`, `add`, `overlay`, `soft-light`, `hard-light`, `difference`, `hue`, `saturation`, `color`, `luminosity`. |
| `painted` | bool | It is paint, and no longer a picture that is only placed. |
| `hidden`, `opacity` | bool, float | A hidden layer has an `opacity` of 0 in `data`, so that no program shows it; its own is here. |
| `locked`, `keeps_alpha`, `clips` | bool | Nothing on it changes; only what is there is painted over; it shows only where the layer below has something. |
| `active` | bool | The one in use. |

A program that knows nothing of this shows the layers as pictures on the
page, one over the other.

### 4.2 `text`: a note

| Key | Type | Meaning |
|---|---|---|
| `text` | string | Plain text of the note. Always written, so simple readers can show it. |
| `html` | string | The formatted text, as **Qt rich-text HTML** (see 4.2.1). |
| `box_color` | RGBA | Note background. |
| `title` | string | Title band text (`""` = no band). |
| `title_html` | string | The title with its looks; see 4.7. Only BoardCraft writes it. |
| `title_align` | `"center"` or `"left"` | Anything else means centre. BoardCraft also has `"right"`, which Blackboard shows in the centre. |
| `header_color` | RGBA or null | Title band colour; null = derived from the box colour. |
| `title_size` | float | Title text size, when the user changed it. |
| `text_width` | float | Wrap width in local units. Missing = the note grows to fit its longest line. |
| `tasks_numbered` | bool | Task lines show numbers (finished tasks are not counted). |
| `tasks_collapsed` | bool | Only written as `false`: the finished tasks are shown. They are hidden by default. |
| `own_scale` | float | Only while the board has a `text_size` (see 5): the `scale` the note had before, to go back to. Only BoardCraft writes it. |
| `pin` | object | See 4.5. |

- The local origin is the top-left of the note's text area.
- The default font is **Segoe UI 9 pt**, measured at 96 dpi.
- On a Mac, Blackboard draws notes with an embedded copy of *Selawik*,
  metric-compatible with Segoe UI, so that lines wrap identically.
  BoardCraft needs the same guarantee on every OS.
  - Selawik is under the SIL Open Font License; take it from its own
    source, not from Blackboard.
  - ArtCraft rule 25 says font files go in `storytold/craft-fonts`.

#### 4.2.1 The `html` key

This is Qt's own rich-text HTML 4 subset, not general HTML. For examples,
look at the notes in `amostra/sample-rows.json`: formatted words, lists, a
task list and a table. What appears:

- **Document head:** a `<style>` block with `p, li { white-space:
  pre-wrap; }` and, for task lists, `li.unchecked::marker` /
  `li.checked::marker`.
- **Body:** `<body style="font-family:'Segoe UI'; font-size:9pt; ...">`.
- **Paragraphs:** `<p style="margin-top:0px; margin-bottom:0px;
  margin-left:0px; margin-right:0px; -qt-block-indent:0; text-indent:0px;">`.
  An empty line is `<p style="-qt-paragraph-type:empty; ...">` and can
  carry its own font size.
- **Character formatting:** `<span style="...">` with `font-size:NNpt`,
  `font-weight:700`, `font-style:italic`, `text-decoration: underline` or
  `line-through`, `color:#rrggbb`, and `background-color:#rrggbb` (the
  highlighter).
- **Lists:** `<ul style="... -qt-list-indent: N;">` / `<ol ...>` with
  `<li>`. The nesting level is the `-qt-list-indent`.
- **Task lists:** `<li class="unchecked">` / `<li class="checked">`.
  Finished tasks are kept at the end of the list.
  - A finished one is struck through.
  - Qt writes it with **two `style` attributes** on the same `<li>`. A
    strict HTML parser keeps only one, so use a tolerant parser.
- **Tables:** `<table border="1" style="border-color:...;"
  cellspacing="0" cellpadding="4">`, with `<tr>` / `<td>`.
  - The first row's cells carry `width="NN"`.
  - Merged cells use `colspan` / `rowspan`.
  - A cell with a colour has `bgcolor="#rrggbb"`.
  - Black or white in `border-color` is only what a table starts with.
    BoardCraft draws those lines in whichever of the two is seen better.
  - A table whose lines are hidden has `border="0"` and
    `border-style:none`.
  - Each cell holds `<p>` paragraphs.
- **Margins:** a `<p>` or `<li>` can carry `margin-top:12px` and
  similar. Qt uses these for spacing between paragraphs and around lists,
  so keep them.
- **Links:** `<a href="...">`.

Recommended approach:

- Write a small parser for exactly this subset into BoardCraft's own
  document model.
- Write HTML back in the same shape, so that Blackboard reads BoardCraft's
  notes.
- Always write `text` too.
- Check the round trip against the sample: read → write → open in
  Blackboard.

### 4.3 `group`

| Key | Type | Meaning |
|---|---|---|
| `box_color` | RGBA | The box behind the grouped elements. |
| `locked` | bool | Locked: its contents cannot be moved separately. |
| `created`, `modified` | string | Local time, `YYYY-MM-DDTHH:MM:SS`, no time zone. |
| `title`, `title_html`, `title_align`, `header_color` | | As for notes: the band on top of the box. |
| `band_scale` | float | Title size factor; only when ≠ 1. |

- The group's box is **not stored**. It is the bounding box of its
  children, plus a margin of `max(20, 0.05 × shorter side)` in the group's
  local units. The title band sits above that box and does not overlap the
  contents.
- Groups nest: a group can have `parent_group`.
- The group's own `x`, `y`, `scale`, `rotation` and `flip` transform
  everything inside it.

### 4.4 `draw`: lines and sketches

| Key | Type | Meaning |
|---|---|---|
| `kind` | `"sketch"`, `"line"` or `"spline"` | Freehand, a polyline, or a smooth curve through the points. |
| `color` | RGBA | |
| `width` | float | Stroke width in local units. It scales with the element. |
| `fill` | RGBA or null | Optional (from 0.3.6 on). What a closed `line` without hollows is filled with, under its stroke. |
| `points` | [[x, y], ...] | Local coordinates. |
| `ends` | `{"start": {"item": id}, "end": {"item": id}}` | Optional. A line end fastened to another element, which follows it when that element moves. Either end may be missing. An end may also have `"corner"`: `"top_left"`, `"top_right"`, `"bottom_right"` or `"bottom_left"`, or the middle of a side: `"top"`, `"right"`, `"bottom"` or `"left"` (from 0.3.6 on), of the box around the element with its title or caption. Without it, or with a name that is not known, the line leads to the middle of that box and stops at its edge. |
| `bezier` | `{"start": [dx, dy], "end": [dx, dy]}` | Optional, on a `spline` (from 0.3.6 on). A curve with one handle at each end, given from that end in local coordinates. A missing handle is placed by the program: straight out of the side that the end holds on to, 0.42 times as long as the way between the ends. Only the first and the last of the `points` count then; the others are the curve as it was last seen, for versions that do not know this key. |

### 4.5 The `pin` object (pinned notes and pictures)

A pinned element is shown in a "Pins" panel fixed to the window, not on the
board. Observed fields:

```json
{"order": 0, "after": null, "board_scale": 1.0, "minimized": false,
 "corner": [0, 0], "offset": [8.0, 53.0]}
```

- `order` is its place in the panel.
- `minimized` means it is folded down to a label.
- `board_scale` is the scale it had on the board.
- `after`, `corner` and `offset` place it relative to the panel and window.
  Their exact meaning is not specified here. Ask the owner, or observe
  Blackboard, before implementing pins.
- While an element is pinned, its row is not a normal board position.
  - In the sample, the pinned note has `z` = 2⁴⁰ (1099511627776), so it
    stays above everything.
  - Its `x`, `y` and `scale` do not describe a place on the board.
- An element without `pin` is on the board as usual.

### 4.6 `error`

- Blackboard's placeholder for something it could not load. It keeps its
  message in `data.text`.
- Treat it like any unknown type: show it and keep it.

### 4.7 `title_html` and `caption_html`

`title` and `caption` stay plain words, so every reader understands them. When
some of the letters do not look the usual way, BoardCraft also writes the words
with their looks, in the HTML of 4.2.1.

- They hold one paragraph, and no lists or tables.
- Letters without `font-weight` are **not** bold. In a plain `title` all are.
- They have no letter sizes. `title_size` and `band_scale` size all of it.
- They count only while their words are the same as the plain ones. If another
  program changed those, the looks are ignored.
- When all letters look the usual way, the key is not written.

## 5. `blackboard_meta`

| Key | Value |
|---|---|
| `saved_by_version` | Blackboard version that last saved, e.g. `"18.5"`. Blackboard warns when opening a file saved by a newer version. |
| `save_mark` | A random 32-hex-digit string, new on every save. A window uses it to tell its own save from one made elsewhere (for example, a synced copy changed on the other computer). |
| `thumbnail` | Base64 PNG of the board as last seen (about 320 px). |
| `legend` | JSON list of `{"color": RGBA, "text": string}`: the colour legend of the **first** page. |
| `pins_tab` | JSON `{"corner": [cx, cy], "offset": [x, y], "minimized": bool}`: the Pins panel of the **first** page. |
| `text_size` | A number, only when all text on the board has one size: that size in points, as seen at 100 %. BoardCraft then keeps the `scale` of every note at `text_size` / 9 on the board, and draws captions as large, and the titles of notes and groups twice as large, whatever `title_size`, `band_scale` and the sizes in `html` say. Only BoardCraft writes it; Blackboard shows the notes as large, and titles and captions in their own sizes. |
| `sheets` | JSON, only when the board has more than one page. See below. |

`sheets` looks like this:

```json
{"current": 1, "sheets": [
  {"id": 1, "name": "Page 1", "color": null},
  {"id": 2, "name": "Page 2", "color": null, "legend": [],
   "pins_tab": {"corner": [1, 0], "offset": [48, 16], "minimized": false}}]}
```

- The first entry is the first page. Its legend and pins tab live in the
  keys above, where they always were.
- `color` is RGBA or null.
- `blackboard_item_sheets` maps `item_id → sheet_id` for every element
  **not** on the first page. An element with no row there is on the first
  page, so a program that knows nothing of pages still works.

**Open decision.** Should BoardCraft write `saved_by_version`? Blackboard
compares it as a version number. One option: BoardCraft leaves it alone and
records itself under a new key, such as `saved_by_app = "BoardCraft 0.1"`.
Decide this with the owner.

## 6. Colours

- RGBA is a list of four integers, 0–255: `[r, g, b, a]`.
- The board's background colour and grid are application settings, not
  part of the file.
- Blackboard's default canvas is `#272727`.
