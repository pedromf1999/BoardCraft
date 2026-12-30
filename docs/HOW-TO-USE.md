# BoardCraft: how to use it

## Install on Windows

There are two files for Windows on the
[Releases](https://github.com/pedromf1999/BoardCraft/releases) page:

- **The installer** (`boardcraft-0.3.8-windows-x64.msi`): installs for your
  user only, without asking for an administrator, and puts BoardCraft in the
  Start menu. A double click opens `.bcraft` files in BoardCraft. `.blk` files
  **still open in Blackboard**; BoardCraft is listed under "Open with".
- **The zip** (`…-portable.zip`): unpack it and run it, without installing.

Neither is signed, so Windows may warn that it does not know the program.

## Update

The first time, BoardCraft asks whether it may look for new versions once a
day. It asks only GitHub, and sends nothing about you or your boards. Change
this in **File → Settings → General**. **Help → Look for a New Version** looks
right away.

When there is one, a notice appears at the bottom. Press **Update**:

1. The installer is downloaded, and kept only if it arrived intact.
2. If the board has changes, the program asks whether to save them.
3. The window closes, the new version is installed, and the same board opens
   again.

Close the other BoardCraft windows first; the program tells you if there are
any. Your AI app can stay open: it uses the new version the next time you
open it.

On a Mac, on Linux and in the portable version, the notice opens the page to
download from.

The first time a new version runs, a window says in a few lines what changed.
**Help → What Is New** shows it again.

## Install on a Mac

It needs macOS 11 or newer, and works on both Apple and Intel processors.

1. Open the `.dmg` and drag BoardCraft to the **Applications** folder.
2. Open it. The app is not signed, so the Mac refuses the first time.
3. Go to **System Settings → Privacy & Security**, scroll down to the message
   about BoardCraft and press **Open Anyway**.

To open a board, use **File → Open** or drag it to the window. A double click
on the file does not work yet. Where this guide says **Ctrl**, press **Cmd**
on a Mac.

## Install on Linux

- **Ubuntu 22.04, Debian 12 or newer:** `sudo apt install ./boardcraft-…-linux-x64.deb`.
- **Others:** unpack the `.tar.gz` and run the `boardcraft` inside.

The music player and the SpaceMouse are not available on Mac and Linux.

## Before you use it on your own boards

BoardCraft also opens and saves `.blk` files. Work on a **copy** at first,
until you have checked that Blackboard opens it as you expect.

If the same file is open in both programs, each one tells you when the other
saves it.

**If the power goes out in the middle of a save**, open the board as always: it
goes back to how it was before that save, and the program tells you. If there
is a file next to it that ends in `-journal`, do not delete it: that file is
what makes the recovery possible.

## Automatic saving

A board that already has a file saves itself every 5 minutes, if there are
changes. The program waits for a pause, so as not to interrupt you. In
**File → Settings → General** you can change the minutes or turn it off.

- You have to save a new board yourself the first time.
- If the file was changed on another computer, or is no longer where it was,
  it is not saved over.
- Closing without saving no longer takes you back to what you had when you
  opened the board. To try things out, make a copy first, or turn automatic
  saving off.

## Your last boards

When you open the program you see your last 12 boards, each with a picture of
what was in view when it was saved. The picture is kept inside the file itself,
also in `.blk` files; the list stays on your computer. A board that is only on
OneDrive shows no picture, so that it does not have to be downloaded.

## `.bcraft` and `.blk`

New boards are saved as **`.bcraft`**. Inside, they are the same as
Blackboard's `.blk` files, so nothing is lost going from one to the other.

- A `.blk` opened in BoardCraft **stays a `.blk`** when you save, so that you
  can open it in Blackboard.
- **To convert:** use **File → Save As** and choose "BoardCraft" or
  "Blackboard". This makes a new file, and you carry on in that one; the old
  one stays as it was.
- Blackboard does not know `.bcraft` files: convert them first.

After converting you have two separate boards. What you change in one does not
show up in the other.

## Tutorial

**Help → Tutorial**, or the button on an empty board, shows the tools one by one
on an example board. A card points at each tool and says what it does. Where it
says **Try it**, you can do it right there.

- **Next** and **Back** go through the 20 steps, and **Skip** passes one. The
  number at the top of the card lists them all, to go straight to one.
- **Skip the Tutorial** ends it at any time and brings back the board you had
  open.
- What you change on the example is not saved. To go on with it, press **Keep
  This Board** in the last step.

## Find the commands

- **F1** shows the main shortcuts. You can change them in **File → Settings**.
- Drag the toolbar by its grip. The bar of an element appears when you choose
  it, and a right click has the rest.
- The **magnet** in the toolbar (or **Shift+G**) snaps what you move or resize
  to the grid. The button to its left shows the grid.
- **Fast Reading**, the button to the right of the magnet (or **Ctrl+Shift+B**),
  makes the beginning of each word in your notes bold, so you read them faster.
  It only changes what you see: the board stays the same.
- **Ctrl+=** and **Ctrl+-** (or **Ctrl** with **+** and **−**) zoom the board in
  and out. With text or notes selected, they change the size of the letters.
- **Space** picks up the last tool you used: a stamp, a line, a shape or the
  text tool. Press it again to put the tool down.
- Buttons and menus grow and shrink with the window. In **File → Settings →
  General** you can choose a fixed size.
- **File → Settings** has everything else, in tabs: general, board, elements,
  language, mouse, pen and touch, 3D mouse and shortcuts.

Your settings are kept in `%APPDATA%\BoardCraft`, outside the program's folder.
Installing a new version over the old one does not touch them.

To start over: **File → Settings → Reset…**, and choose only that page or all of
them. Your boards, the list of recent ones and the words you added to the
dictionary stay.

## Dark, light or your own theme

In **File → Settings → General**, choose **Dark**, **Light** or **Custom**. It
changes at once, without closing the program.

- **Custom** starts out the same as the theme you were using. You can change the
  colour of the panels, the text, the highlights, the background of the board
  and the grid.
- **Each theme keeps its own background and grid.** If you switch to light and
  back, your dark background is as you left it.
- **Boards do not change.** The theme belongs to this computer and is not saved
  in the file. The letters of notes without a background turn black or white, so
  that you can read them.
- If the colours of the text and the panels are almost the same, the program
  uses black or white for the text.

## Layers and legend

Both are in the same panel, on the right: the layers at the top and the legend
below. Drag the line between them, or the edge of the panel, to change the size;
the program remembers it. Each has its own button in the toolbar, and when only
one is open it takes the whole panel. The PDF library goes below both.

## PDF library

**View → PDF Library**, or the button with the sheets in the toolbar, shows all
the PDFs on the board, from every page, with the first sheet of each. A PDF that
is in several places is listed once, with the names of the pages.

- **One click** opens it in a window. Turn the sheets with the arrow keys or the
  mouse wheel, and drag a corner of the window to see it larger.
- **The eye** shows it on the board, also on another page. If it is in several
  places, another click goes to the next one.
- **A right click** also lets you save the original file.

The library does not appear on sketch pages.

## Colours

Every colour button opens the same palette. The colours of the page's legend
come first: hold the mouse over one to see what it means. Then come the greys,
from white to black, and one family of colours in each column, from the lightest
to the darkest. Once there is a colour, you choose its opacity at the bottom.

## Make a group

Choose two or more elements: hold **Shift** and click each one, or drag a box
around them. In the bar that appears above them, the first button, **Group**,
puts them in a group. **Ctrl+G** does the same.

## Write

- **T** turns the cursor into the text tool. One click on a note, a title, a
  picture or its caption puts the cursor right there. On an empty spot it makes
  a new note. **T** again, or **Esc**, puts the tool down.
- **Ctrl+T** makes a note where the mouse is, without a click.
- A double click still opens the text without any tool.
- **Ctrl+V** pastes words at the cursor. A **right click** on the text has cut,
  copy, paste and select all.
- **Ctrl+A** and **Ctrl+C** copy the whole note, with its title above it. Cutting
  takes only the text: the title stays on the note.
- A picture you copied does not go into the text: it is placed on the board,
  below the note.

## Tables

The table button in the toolbar asks for the size. **Alt+T** makes one of 3 × 3
right away. With the cursor in a cell, the bar of the note gets buttons to add a
row or a column. The rest is in the table button of that bar, or in a **right
click** inside the cell.

- **Colour of a cell:** click it until it has the blue outline, and use the
  colour square in the bar. Or, without opening the note, **right-click** the
  cell → **Cell colour**.
- **Colour of the note:** the same square, when no cell is chosen. **Esc** leaves
  the table.
- **Choose several cells:** drag from one to another. The rectangle between them
  is chosen, as in a spreadsheet. The menu also chooses the row, the column or
  the table.
- Colours, bold, alignment, deleting and copying apply to all chosen cells.
- **Border colour** changes the colour of the lines of the table, or hides them.
- **Heading Row** and **Striped Rows** give it a heading and stripes.
- **Move** swaps the row or column with the one next to it. It does not cross the
  heading or joined cells.

## Languages

The language of the menus and those of the spelling are separate choices, both in
**File → Settings → Language**. You can have the program in English and write in
Portuguese, with English as your second language.

BoardCraft starts in the language of your computer. There are 30, and changing
takes effect at once. This guide uses the English names.

The translations were made with the help of AI, and have not yet been checked by
people who speak each language. If you see a mistake, tell us: each language is a
text file in `locales/`.

## Connect with arrows and lines

With an arrow or a line in hand, move over a note or a picture. **Nine points**
appear, and the one that will be used turns blue:

- **At the four corners and the middle of the four sides:** the end is fastened
  to that point.
- **In the centre:** the end points at the middle and stops at the edge. It moves
  by itself when you move the elements apart or closer together.

To change an end later, choose the line and drag the end to another point. Arrows
stop at the title of a note and at the caption of a picture, and do not go over
them.

**The curve and the curved arrow** are drawn from one end to the other: press,
drag and let go. They leave and arrive straight at the side of the element, and
the curve adjusts itself when the elements move.

**To change its shape,** choose the curve and drag the **blue handles**, one at
each end. A handle you have dragged stays where you put it. To make it automatic
again, drag it to the end of the line.

## Shapes with a fill colour

The circle, square, triangle, pentagon and hexagon can have two colours: one for
the **fill** and one for the **outline**. Both buttons are in the drawing bar, for
new shapes, and in the bar that appears when you choose a shape. **No Fill** makes
it empty again. A shape with a fill can also be grabbed by its inside.

## Pictures and PDFs: where they are kept and how to send them

When you drop a picture or a PDF on the board, the **whole file** is kept inside
the board, with all its pages. You can move or delete the original: the board does
not need it. If you change the original later, what is on the board does not
change.

**To send one to someone:** choose it and press **Save the Original File…**, in
the bar that appears above it or with a right click. It comes out just as it went
in, without the crop or the changes you made on the board.

**To get all those of the page:** **File → Export Pictures to a Folder…**.

## Pages

- **Ctrl+→** and **Ctrl+←** go to the next and the previous page, also on sketch
  pages. **Ctrl+PgDn** and **Ctrl+PgUp** do the same. While you write, the arrow
  keys move the cursor.
- **Duplicate:** right-click the tab → **Duplicate Page**, or **Insert → Duplicate
  Page**. The copy goes next to it, with everything on the page: groups, arrows,
  pinned notes, legend and, for a sketch, the layers. Changing one does not change
  the other.

## Sketch pages

A sketch page is a sheet to draw on by hand, with layers, inside the same board.
Press the **+** next to the tabs and choose the size of the sheet. Sketch pages
have a pencil on their tab.

**To pass the drawing to an AI or another program:** press **Copy the Sketch**, at
the top right, or **Ctrl+C**, and paste it there. The whole sheet is copied as you
see it, at its real size. If a part is selected, only that part is copied.
**Ctrl+Shift+C** copies only the layer you are on, without a background.

**Tools**, on the left:

| Key | Tool | Key | Tool |
|---|---|---|---|
| **P** | Pencil | **G** | Fill |
| **N** | Pen | **I** | Pick a Colour |
| **K** | Marker | **L** | Straight Line |
| **B** | Brush | **U** | Rectangle |
| **A** | Airbrush | **O** | Ellipse |
| **S** | Smudge | **M** | Select a Rectangle |
| **E** | Eraser | **Q** | Lasso |
| **V** | Move and Resize | **Y** | Paint Both Sides |

- **At the top** you change the colour, the size, the opacity, the hardness and
  the steady hand, which smooths the line. **[** and **]** change the size of the
  brush. Each brush remembers what you chose.
- **Pen pressure:** the last two buttons say whether pressing harder makes the
  line wider and the colour stronger. The back end of the pen erases.
- **Shift** makes straight lines, squares and circles. **Alt** and a click pick a
  colour from the sheet.
- **Space** and dragging move the sheet; a tap on **Space** goes back to the
  previous tool. **Comma** and **period** turn the sheet, **F** shows it mirrored
  and **0** sets it upright. The drawing does not change.

**Layers**, on the right:

- Click one to use it, drag to change the order, double-click to rename it. The
  eye hides it.
- Above the list you choose the **blend mode** (Multiply, Screen, Overlay, Soft
  Light and others) and the **opacity**.
- The three buttons lock the layer, let you paint only where there is something
  already, and show the layer only where the one below has something.
- At the bottom you change the colour of the paper, or make the background
  transparent.

**Reference pictures:** paste them, drag them to the sheet, or use the picture
button in the layers. Each goes on a new layer. With **V**, drag to move; the
corners resize it and, just outside them, it turns. With **Shift**, a corner
stretches it freely. As long as you do not paint on it, you can change its size as
often as you like without losing quality.

**File → Export Board as Picture…** saves the sheet as a PNG. Each sketch page has
its own **Ctrl+Z**, which lasts only while the board is open. In Blackboard, each
layer appears as a separate picture.

## Task lists

When you move the mouse over a task, **six dots** appear before the circle. Drag
them to move the task to another place in the list.

**Numbered tasks:** the buttons for numbers and for tasks, in the text bar, can be
on at the same time. Each task then has its circle and its number, and each button
takes away only its own. Finished tasks are not counted.

## Titles and captions

When you write the title of a note or a group, or the caption of a picture, the
text bar appears:

- **Bold, italic, underline, strikethrough, colour and highlight** change the
  chosen letters. When you open it, everything is chosen.
- **The size and the side** change the whole title or caption.
- The last colours are those of the strip and, for a title, those of the note or
  group.

Letters turn black or white by themselves, depending on the colour behind them,
unless you choose a colour for them.

A new note can start with its title: press the title button, write it, and press
**Enter** to go on to the text. If you write neither a title nor text, the note
disappears.

**Enter** keeps what you wrote. **Esc** leaves everything as it was, colours
included. In Blackboard, the words, the size and the colours of the strip are the
same, but bold, highlight and the other styles of the letters do not show.

## One text size

Normally, a new note gets letters of the size at which you are seeing the board. If
you prefer everything at one fixed size: **Text → One Text Size…**, tick the first
option and type the size.

- **It applies to** notes and the captions of pictures. The titles of notes and
  groups are always twice as large. This goes for all pages of the board, and also
  for what you paste and what an AI adds.
- **A note** only changes in width, by its sides. Stretching a group or a picture
  does not stretch the letters. **A+** and **A−** disappear.
- **It is saved in the board.** With **New boards too**, your next boards start
  out like this.
- **When you turn it off**, each note, title and caption goes back to the size it
  had. **Ctrl+Z** does not undo this choice.
- Notes stay where they are, so a larger size may put them on top of each other.
  Pinned notes have the panel's own size.

## Pen and touch

- **One finger** moves the board; if an element is chosen, it moves that. A tap
  chooses, and holding your finger still opens the right-click menu.
- **Two fingers** zoom in, zoom out and move.
- **The pen** does what the mouse does. When you draw, more pressure gives a
  thicker line. The pen's eraser takes drawings away.

In **File → Settings → Pen and Touch** you see whether the computer has a touch
screen and a pen, and change what one finger, the button on the pen and the eraser
do. **Larger, easier to touch** makes the buttons larger.

## Music

**Ctrl+Shift+M**, the button with the musical note or **View → Music Player** show
a small player on top of the board, with what is playing on the computer: Spotify,
or a video in the browser. If there are several, Spotify wins.

- It has buttons for the previous song, pause and the next song. Drag the line to
  move through the song, when the program that is playing allows it.
- Drag it anywhere on the board, and it stays there for the next time.
- It needs no account and no internet: it asks Windows.
- Change the volume on the computer or in Spotify itself.

## Calculator

Open it with the calculator button in the bar at the top, or with **View →
Calculator**. Drag it wherever you like. It has four tabs:

- **Classic:** does one step at a time, in the order you press the keys: 2 + 3 × 4
  gives 20. You can also type on the keyboard; click the display first. 200 + 10 %
  gives 220.
- **Percentages:** fill in the two numbers and the result appears at once.
- **Rule of Three:** 3 is to 12 as 5 is to… 20. Choose **Inverse** when more of one
  is less of the other, like people and days of work.
- **Conversions:** choose length, volume, or weight and mass, type the number and
  say which unit it is in. The list shows it at once in all the others; a click on
  a row copies the result. Newtons and kilonewtons (N and kN) are the weight on
  Earth.

You can write decimals with a comma or a point. A click on a result copies it; in
**Classic**, use the copy button or **Ctrl+C**.

**Size:** change it in **File → Settings → General**, from 70 to 200 %. In a low
window, it shrinks until it fits.

## Clock

**View → Clock**, or the clock button in the toolbar, opens a panel with three tabs.
You can drag it anywhere, like the calculator, and everything keeps counting with
the panel closed or the window minimised.

- **Timer:** type the hours, minutes and seconds, or choose one of the ready-made
  times, and press **Start**. You can pause it.
- **Stopwatch:** **Lap** notes the time of each lap without stopping the count.
- **Alarm:** type the time and press **Add**. You can have several, and turn each
  one off without deleting it. They ring once.

**Compact mode:** the **−** button, next to the close button, leaves only the time
and the pause button. If the timer and the stopwatch are both running, one appears
below the other. **+** shows everything again.

**Size:** change it in **File → Settings → General**, from 70 to 200 %. It also
applies to the compact mode.

When the time is up, a notice appears in the middle of the board and a sound plays,
until you press **Stop** or for one minute. Hold the mouse over the button in the
toolbar to see how much time is left.

They ring only while BoardCraft is open and the computer is awake. The timer and the
stopwatch are lost when you close the program; alarms are kept, and if one passes
while the program is closed, it tells you when you open it again.

## SpaceMouse

Plug the SpaceMouse into the computer; BoardCraft finds it by itself, even when it is
already open.

- **Sideways, up and down:** the board follows your hand.
- **Pull towards you or push away:** zooms in or out, from the middle of the window.
- **The harder you push, the faster it goes.** A light touch is slow and precise.

In **File → Settings → 3D Mouse** you see whether it is connected, and change the two
speeds, the direction of each movement, and whether you zoom by pushing and pulling
or by lifting and pressing. For now, only on Windows.

## Outlook emails

- **A link to the original email:** in Outlook, copy the link of the email and paste
  it on the board with **Ctrl+V**. This makes a note with an envelope, which opens the
  email in the browser or in Outlook, depending on what Windows is set to use for those
  links. In the web version, the link is the address of the page with the email open.
  If the link does not carry the subject, the note is called "Email"; double-click the
  title to change it.
- **A saved email:** save it as `.eml` and drag the file to the board. The note shows
  who sent it, the text and the attachments, and the envelope opens that copy in your
  email program.

Dragging an email straight from Outlook does not work: Outlook does not hand over a
file. The `.msg` files of classic Outlook are not read.

## Spelling

English is included. For another language, a notice with an **Install** button appears
in the first note you write, and downloads its dictionary once per computer
(Portuguese is 1.6 MB). If you press **Not Now**, there are no underlines or
corrections, and the notice comes back the next time you open the program.

- Unknown words are underlined only while you are writing in the note.
- **Right-click** an underlined word for suggestions and **Add to Dictionary**. Your
  words are kept in `%APPDATA%\BoardCraft\words.txt`.
- Common slips ("nao", "teh") are corrected when you finish the word. **Ctrl+Z** right
  after that gives back what you wrote.
- The two languages and the two switches are in **File → Settings → Language**.

## Command line

`boardcraft-cli.exe`, which comes with the installer and in the zip, works with boards
without opening the window. Type just `boardcraft-cli` to see everything it does.

```powershell
boardcraft-cli read board.bcraft
```

```powershell
boardcraft-cli find board.bcraft screws
```

```powershell
boardcraft-cli export board.bcraft board.svg
```

```powershell
boardcraft-cli convert board.blk
```

The last one makes a `board.bcraft` next to it, or the other way round if you give it
a `.bcraft`. It never writes over a file that already exists.

The commands that change a board (`add-note`, `add-picture`, `change`, `compact`) need
it to be closed in every window.

## Ask an AI

Use the **balloon with the star**, at the end of the toolbar, or **Help → Connect to
AI…**. Any AI works, in one of three ways.

**AI apps with MCP.** MCP is the common way to connect a program to an AI, and many
apps already have it. The AI then reads the boards by itself and sees the pictures.

1. Choose the folder with your boards.
2. Under **On this computer** are the AI apps that BoardCraft found. Press **Add** next
   to yours.
3. Close that app completely and open it again.

**Add** only puts the connection in the settings of the app: the rest stays the same,
and the original version is kept next to it, in a file that ends in
`.before-boardcraft`. Later changes keep the previous version in another one, which ends
in `.before-boardcraft-2`. **Remove** takes the connection out. **Update** appears when
the app is reading another folder, or when you changed whether it may change the boards,
and sets it to what you chose.

**Other AI apps with MCP.** If yours is not in the list, press **Copy Settings** and
paste them in the settings of the app, where it says MCP. If the app asks for a command
instead, use **Copy Command**.

**Any other AI.** Press **Copy Board Text** and paste it in the conversation. It has
everything written on the open board, without the pictures.

Then ask what you like. The panel has examples: a click copies them.

What an app connected through MCP can see:

- **The map of the board:** pages, groups, how much there is in each, what the colours of
  the legend mean and in which months there was work on it.
- **Everything written:** notes, titles, captions, tasks, tables.
- **The record of dates:** what was made and edited, day by day, with the time. Old
  elements have no date of their own, but groups do.
- **The connections:** what each arrow and each line joins. Only those fastened to the
  elements are certain. For a loose arrow, the AI gets a guess, from what is nearest, and
  knows that it is a guess.
- **The pictures**, to describe them or read what is in them. It sees up to 8 at a time,
  cropped as on the board, without what was drawn on top. It can also look closer at one
  area, at the original resolution. Even so, it can get dimensions and small print wrong.

**Presentations.** Ask the app for a presentation about the board. BoardCraft gives it the
texts, the connections and the pictures, which go in a folder next to the board. It is the
app that makes the presentation, if it can create files.

**Let the AI change the boards.** This is off at first. Tick **Let the AI change the boards
too**, press **Add** or **Update** next to the app, and open the app again. The board has to
be open in BoardCraft. The AI can then:

- add notes, tasks, groups and arrows;
- add pictures from the internet, or files that are in the folder of the boards;
- change titles and words, add text and finish tasks;
- move and arrange elements, without putting them on top of others;
- arrange everything as a mind map: the idea in the middle and the subjects around it,
  joined by arrows.

It cannot delete elements, or touch what is in a locked group.

**Pictures.** Ask for them with the rest: "make a board about this idea, with reference
pictures". The AI looks for them with its own search, gives the addresses to BoardCraft,
looks at each one before choosing it, and puts them on the board with the site they come
from written below. A click on the site opens the page. If a site refuses, the AI looks for
another one. Almost all of them are under copyright: use them as reference. BoardCraft goes
only to the addresses the AI asks for, and never to other computers on your network.

The changes appear on the board at once, with a notice that says on which pages the AI made
them, and **nothing is saved until you save**. If you do not like them, **Undo** in the
notice takes back the AI's last request on all pages, whichever page you are on. If you have
already changed something on one of those pages after the AI did, the program asks you to undo
that first. **Ctrl+Z** undoes only on the page that is open. You can also close the board
without saving. That also loses what you did since the last save, so save before you ask.

While there are changes of the AI that are not saved, automatic saving waits. It starts again
when you save or undo them. If you are writing or dragging, the AI waits a few seconds and then
asks you to finish.

The AI sees the open board as it is in the window, saved or not. Only pictures you have just
added need to be saved first.

All of this happens only inside the folder you chose. What the AI reads goes to the company
behind it, like anything you write there.

If you pasted the connection by hand in an app that is not in the list, delete "boardcraft"
there to undo it. On the command line, `boardcraft-cli ai-apps` shows the apps it found,
`connect FOLDER --app NAME` connects one, `disconnect NAME` disconnects it, and
`connect FOLDER` shows what to paste in the others. With `--allow-editing` at the end, the app
can also change the boards.

On Windows, the app uses a copy of `boardcraft-cli.exe`, in `%LOCALAPPDATA%\BoardCraft`. That
way it does not have to be closed for BoardCraft to update. Connections made up to 0.3.1 still
use the original: press **Update** next to the app once to change them.
