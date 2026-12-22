# The sample board

`sample.blk` was saved by Blackboard 18.5 on 4 December 2026. It holds one
of almost everything the file format can hold. Every picture in it is a
generated gradient labelled with its size in pixels.

| File | What it is |
|---|---|
| `sample.blk` | The board (17 elements, two pages). |
| `sample-rows.json` | Every `items` row, decoded, plus `blackboard_meta` and `blackboard_item_sheets`. Use it to check a reader without needing SQLite. |

## What is in it

| id | Type | What it tests |
|---|---|---|
| 2 | pixmap | 1600×1000 JPEG at scale 0.5, with a caption. |
| 3 | pixmap | 200×200 PNG with transparency. |
| 4 | pixmap | Cropped to `[100, 50, 600, 450]`, rotation 15°, flipped, grey, outlined in orange, opacity 0.8. |
| 5 | text | Formatted note: bold, italic, underline, 20 pt, highlight, bullet list, numbered list, link; title band; blue box. |
| 6 | text | A 3×3 table with a title. |
| 11 | text | Task list: numbered, one task done, which sits last and is struck through; title. |
| 7 | draw | A line whose ends are fastened to 2 (start) and 5 (end). |
| 8 | draw | A freehand sketch. |
| 1 | group | "Outer group", holding 13 and 14. |
| 13 | group | "Inner group", inside 1, at scale 1.5 and rotation 355°, holding 15 and 16. |
| 9 | text | Far away: (1e9, −3e9), scale 1e-4. Tests precision. |
| 10 | pixmap | Far away: (−1.7e9, 3.9e9), scale 2.7e6. Tests precision. |
| 12 | text | A pinned note (`pin` key; z = 2⁴⁰). |
| 17 | text | On the second page (`blackboard_item_sheets`: 17 → 2). |

The board also has:

- a legend with two lines ("Ideas", "To do");
- two pages, "Page 1" and "Page 2";
- a thumbnail.

## How to use it

- **Reading:** the board from `sample.blk` must match the rows in
  `sample-rows.json`.
- **Writing:**
  1. Read the board.
  2. Change one thing.
  3. Save to a copy.
  4. Every row and key you did not change must come out byte-for-byte the
     same, JSON key order aside.
  5. Then open the copy in Blackboard.
