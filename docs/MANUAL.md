# Build Order Studio manual

**English** · [Español](MANUAL.es.md)

This manual explains Build Order Studio from start to finish: what each part of the window is, what
each button and menu does, and the steps for each task. Read it in order and you will know how to use
the whole application.

## Contents

1. [Basic concepts](#1-basic-concepts)
2. [The window](#2-the-window)
3. [Getting started](#3-getting-started)
4. [The viewer](#4-the-viewer)
5. [Build orders (.bo)](#5-build-orders-bo)
6. [The editor](#6-the-editor)
7. [Variations](#7-variations)
8. [Studies](#8-studies)
9. [Databases](#9-databases)
10. [Printing](#10-printing)
11. [Menus](#11-menus)
12. [Keyboard shortcuts](#12-keyboard-shortcuts)
13. [Frequently asked questions](#13-frequently-asked-questions)

---

## 1. Basic concepts

| Term | What it is |
| --- | --- |
| **Build order** | The order in which a player builds workers, units and buildings, and researches upgrades, at the start of a game. |
| **Replay (`.rep`)** | The recording of a StarCraft game. Build Order Studio reads each player's build order from it. A replay is never changed. |
| **Build order (`.bo`)** | The application's own format: a text file with the steps of a build order, which can be edited, saved and printed. |
| **Step** | One order of the build order: a Pylon, a Zealot, an upgrade. Each step has its time, its supply and, when needed, a note. |
| **Supply** | Population used over maximum population (`9/17`). |
| **Variation** | An alternative path that leaves a build order at a given step (for example, the answer to a 9 Pool). |
| **Main line** | The build order without variations, the reference path. |
| **Study (`.bos`)** | A repertoire: a set of build orders organised in folders, usually one per matchup (PvZ, PvT, PvP). |
| **Database** | A collection of build orders with names, aliases and counters. The official one is Build Order Base. |
| **Frame** | The game's unit of time. At Fastest speed, a frame lasts 42 ms (about 24 per second). |

## 2. The window

```
┌──────────────────────────────────────────────────────────────────────────┐
│ Menu bar: File · Edit · Study · Database · View · Language · Help        │
├──┬───────────────┬──────────────────────────────────────┬────────────────┤
│A │ Side          │ Document tabs                         │ Editor panel   │
│c │ panel         ├──────────────────────────────────────┤ (Steps,        │
│t │ (Explorer,    │ Header: title, buttons, players       │  Properties,   │
│i │  Study or     ├──────────────────────────────────────┤  Help)         │
│v │  Database)    │ Viewer toolbar                        │                │
│i │               ├──────────────────────────────────────┤                │
│t │ Details       │ Viewer: the timeline                  │                │
│y │               │                                       │                │
├──┴───────────────┴──────────────────────────────────────┴────────────────┤
│ Status bar                                                               │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Activity bar** (far left): five icons that switch the side panel between **Explorer**, **Study**,
  **Database**, [**Maps**](#the-maps-space) and [**Players**](#the-players-space).
- **Side panel**: shows files, the open study or the databases. Its buttons are at the top; at the
  bottom, a box with the **details** of the selected item and the **Open in viewer** button. `Ctrl+B`
  shows or hides it, and its edge can be dragged to change its width.
- **Tabs**: each open replay or build order has a tab with two halves: its timeline and its
  [map](#the-big-map). The `×` (or `Ctrl+W`) closes it; a dot `●`
  marks unsaved changes.
- **Document header**: the title, matchup, length and origin of the build order; the **Save**,
  **Print** and **Save as…** buttons, and one chip per player.
- **Viewer toolbar**: view, orientation, filters, durations, time limit and zoom.
- **Viewer**: the timeline with the cards of the steps.
- **Editor panel** (right, only with a `.bo` open): the **Steps**, **Properties** and **Help** tabs.
  `F4` shows or hides it, and its edge can be dragged.
- **Status bar**: the number of items, mouse reminders and drawing and parsing times.

## 3. Getting started

### Install and run

1. Download `buildorderstudio-…-windows-x64.zip` from the
   [Releases](https://github.com/cketiel/buildorderstudio/releases) page.
2. Unzip it anywhere and run `buildorderstudio.exe`. Nothing needs installing.
3. If Windows SmartScreen warns, choose **More info → Run anyway**.

### The start page

With no documents open, the window shows the start page:

- **Recent**: the last files opened; one click opens them.
- **Start**: open a replay, browse the replays folder, create a build order, open a study or create one.

### Open a replay

There are several ways:

1. In the **Explorer**, which shows StarCraft's replays folder: select a replay to see its details
   (map, matchup, length, date and players) and open it with a double click, `Enter` or **Open in viewer**.
2. **File → Open…** (`Ctrl+O`) for a replay in any folder. It also opens [map files](#map-files).
3. Drag one or more replays onto the window.
4. From Windows File Explorer, with **Open with…**.

To show another folder in the Explorer: **File → Change the replays folder…**.

### Change the language

**Language** menu. The change applies at once and is remembered.

## 4. The viewer

### The timeline

In the **shared view**, a central axis marks the time (`0:00`, `1:00`, `2:00`…) and each player is on one
side. Each step is a **card** joined to its moment on the axis, where the time and, in brackets, the
frame are written.

### The cards

Each card shows:

- The item's **image**: the game's sprite in the player's colour for units and buildings; the console's
  yellow icon for research and upgrades.
- A **numbered badge** on the image: which one it is (the second Gateway, the third Zealot). For
  upgrades it is the **level**, always shown, level 1 included.
- The **name**, the **time** and the **supply**.
- Beside the card, in small grey text, the **step number** (`#7`). It counts the cards shown: hide the
  workers and the numbers follow. The coloured discs further out are the variations.
- A small coloured shape for the kind of item: ring = worker, dot = unit, square = building, outlined
  square = technology, chevron = upgrade.

Pointing at a card shows its details: when it was ordered, how long it takes, when it finishes, supply,
cost, source, status and player.

**Scouting** is drawn without a card: the worker in a dashed circle with "Scout · 0:48 (1146)" and a
number (1, 2) when there was more than one.

### The player chips

In the header, each player has a chip with their colour, name, race icon (the race's worker, with the
race's name on hover) and the number of steps shown.

- **Click** a chip: shows or hides that player.
- **Ctrl + click**: shows only that player.
- Keys `1`–`8`: the same from the keyboard.

### The toolbar

| Control | What it does | Key |
| --- | --- | --- |
| **Shared** / **Columns** | One shared axis, or one column per player. | `V` |
| Orientation arrows | Vertical or horizontal timeline. | `O` |
| **Workers**, **Units**, **Buildings**, **Research** | Show or hide each kind. Workers start hidden. | `W`, `U`, `B`, `R` |
| **Cancelled**, **Failed** | Show cancelled orders and those that could not be paid for. | `C`, `F` |
| **Durations** | A line with how long each item takes. | `D` |
| **Full game** | Opens **How far**: show up to a time (`m:ss`) or the first steps. | `T` |
| `−`, percentage, `+` | Zoom. | `Ctrl` + wheel, `+`, `−`, `0` |

`Ctrl + click` on a filter keeps only that filter. The **View** menu also turns on **Show queues and
clicks** (when each unit entered the queue and where the player clicked) and **Show scouting**.

### Scrolling

Mouse wheel, arrows, `Page Up`, `Page Down`, `Home` and `End`, or drag the scroll bar.

### The map

The panel at the right of a replay shows its **minimap**, on any map: the ground, the minerals (blue) and geysers
(green), every start location (a white ring) and where each player started, in its colour. On the maps
whose trips were measured it also draws the scouts, in their player's colour: a solid line for the way between
the bases each scout was sent to, as the game's units walk it, and in a 1v1 a dashed line for the straight
trip to the enemy, when the scout did not make it. The replay records clicks, so the exact steps of the scout are
not known.

When the replay was played on one of the maps the program knows ([MAPS.md](MAPS.md)), the panel at the right shows,
under **Map**, what the measured travel times tell of the game:

- **Where each player starts**, as a clock position, and how the two lie: horizontal, vertical or diagonal.
- **Scouting from each player**: how long a worker takes to see each other main, the fastest order to look at
  them and how long finding the enemy takes on average. Then the replay's first scout: when it left, where it
  went, and when it saw the enemy main against going straight there.
- **Scouts in each player's main**: how long an enemy worker takes to get in from each base. When two bases
  are less than a second apart, the panel says that the time cannot tell them apart.
- **Attack**, in a 1v1: how long each unit of the two races takes from natural to natural and from main to
  main.

A time made of several trips, one after the other, is marked as approximate: a scout that has seen a main
walks on from short of it. A trip the measurement could not time shows **no reliable time** or **to be checked
in the game**, never a number. On a map that is not in the table the section says so.

### The big map

Press the **Map** half of the tab, the minimap or **View on the map →** (or `M`). It is the same game, seen from above:

- **Buildings**: each one on the tile where it was placed, at its real size and in its player's colour. While it is
  being built it is translucent, with a dashed border and a green bar.
- **Units**: each soldier, caster, transport or Overlord where it was sent when it was made: the rally point of its
  building or, without one, beside it. Workers are not shown. From a dozen units in one place, one of each kind is
  drawn with how many there are.
- **Step numbers**: each building and unit has the number of its card in the timeline.
- **Scouts**: the worker moves along its way, on the maps whose ways are recorded, with when it left, when it arrives
  and how far it goes. It has the number of its step, and a second scout is shown too. When it arrives it leaves the
  map, because the replay does not tell what it did next: **click its line** and it appears at the end, with its number
  and its details; click anywhere else and it hides again. Where two scouts go the same way, each click gives the next.
- **Moving around**: the wheel zooms towards the pointer, dragging moves the map, and the buttons `+`, `−` and
  the last one, which shows the whole map, are at the top right.
- **What to show**: at the top, each player, **Units**, **Scouting**, **Distances**, **Names** and **Grid**.
- **Details**: click a building or a unit, or a row of the list at the right (**Built up to…**, with the same
  numbers), to see when it started, when it was ready
  and its tile. **← See in the timeline** goes to its card; double clicking a card goes to its building.
- **Time bar**: play, drag to any moment or change the speed. Each mark is a building, in its player's colour.

**Side by side**, at the right of the tabs, shows the timeline and the map at once (also `Ctrl`+click on a half
of the tab). Both share the moment and the selection.

With StarCraft: Remastered installed, the map is drawn with the game's own graphics. They are read from the
installation and nothing is copied. Without it, the map is simplified.

A replay records orders, so a building the enemy destroyed stays on the map unless something later shows that it
was gone, and a unit stays where it was sent when it was made: the replay does not say where it went later, or when
it died.

**A build order saved before files kept the tiles** names its replay: if the replay is in the folder of the build
order or in the replays folder, its buildings and units go in their exact places. If it is not there, they are not
drawn, and the map says which replay is missing.

#### Distances

**Distances** opens a form beside the map to know how far apart the mains and the naturals are, and how long a unit
takes:

1. **Distances from**: whose point of view you take. Each button is a start position, by its clock number: first the
   players', in their colour and with their name, then the free ones in grey. Below, choose its **main** or its
   **natural**.
2. **To**: every other main and natural of the map, each with its tiles and its time. Click one to draw its way on the
   map; point at another to compare it. **Swap** goes from the second place to the first.
3. **The unit**: choose the race and the unit. The ones that walk are in the first row, in amber; the ones that fly, in
   the second, in light blue. The way of a ground unit is a solid line and that of a flyer a dashed one. If the unit has
   a speed upgrade, tick the box to see it with it.
4. **Exact** or **Top speed only**: exact counts everything (starting, speeding up and turning); the other one is the
   length of the way at top speed.
5. **The result**: the unit's speed (pixels a frame and tiles a second), the time, the length of the way, how much
   starting and turning add, and where it leaves and arrives.

Times are game time at Fastest speed, with the frames in brackets: `45.5 s (1083)`. Places carry their coordinates in
pixels, in square brackets: `Main [288, 272]`; a tile is 32 pixels.

Trips were measured beforehand on each map: one unit alone, with one move order (or, on the ground, through the
naturals or the centre when that is faster), to the edge of the base. When a trip has no reliable measure, the form uses
the one made the other way round and says so, or shows no time. On a map that has not been measured, units that fly are
worked out from their speed, and ground units have no times.

#### Map files

A map file (`.scx` or `.scm`) opens in its own tab, from the Explorer, with **File → Open…** or by dragging it onto the
window. It shows only the map: the ground, the resources, the start positions with their coordinates, the grid and the
distances. On a map that has not been measured, only its start positions are shown, without naturals.

#### The Maps space

The fourth icon of the activity bar (or **View → Show the Maps space**) fills the window with the 125 known maps. There are two
ways to see them, at the top right:

- **Gallery**: the picture of each map with its start positions, its author, its size and how far apart the two nearest mains
  are, in tiles for a unit that walks. They are sorted by the ladder (this season's, those of earlier seasons and the rest), by
  name or by the distance between mains. With StarCraft installed the pictures use the game's own graphics.
- **Table**: a row for each map. Click a title to sort by it, and again to turn the order round. A narrow window hides the least
  important columns.

On the left are the search, by name or author, and the filters by players, ladder and terrain. Each one tells how many maps it
would leave with the others in use. Under them are the maps you opened last.

A click opens a map: large on the left, with a column on the right that has two tabs. In a narrow window the column goes under
the map.

- **Distances**: the form of [distances](#distances). On the map, a click on a main or a natural makes it the destination, and a
  right click, the origin.
- **Information**: the description the author wrote in the map, its facts (original name, author, size, terrain, ladder seasons
  and the two nearest mains), the coordinates of its places, and its file with **Copy the link**.

The wheel zooms and dragging moves the map; the buttons over it also zoom, show it whole and draw a **grid**, with a line every 8
tiles from afar and one for each tile from near. At the top:

- **‹** and **›**, or Left and Right, go to the map before or after, among those found.
- **Open in a tab** leaves it in a tab, next to your replays, without needing its file.
- **Download** saves the file where you choose. Ladder maps are on the game's server: StarCraft does not have to be open, or
  installed. Maps that were never on the ladder have no file to download.

`Esc` or **‹ All maps** goes back to the maps, where they were. With the keyboard, the arrows choose a map and `Enter` opens it. Some
maps have several editions with the same name: each is a map of its own, and Information says which one it is.

#### The Players space

The fifth icon of the activity bar, the cup (or **View → Show the Players space**), fills the window with a ranking. Choose
which one at the top left:

- **Korean**: the known Korean professionals, by their 1v1 rating (MMR) on ShieldBattery, with their real name, games and
  percentage won. Those without a rating go last.
- **BSL**: the active players of the Bombastic Starleague, by their rating in it, with their country's flag, last change and record.

The last two columns tell which accounts of each one are known on ShieldBattery and Battle.net. There are 25 players a page: the
buttons at the end, or Left and Right, go from one to another. A narrow window hides the least important columns.

The search and the filters are on the left too: by race and, in the BSL ranking, by region. The search finds a player by name,
real name or any of their known nicks. When the one you want is not there, **Look for the nick** looks for whoever has it on both
servers; `Enter` does the same. The players **seen lately** stay below.

A click on a player (or Up, Down and `Enter`) opens their **card**:

- A box for each server with their rating, record and nicks. With the mouse over a Battle.net nick you see the regions it exists
  in.
- Their **latest games**, 25 a page, on both servers or on one. The card opens on the games of two players (**1v1**); the
  **2v2**, **3v3** and **4v4** buttons show the team games, and **All**, any of them. The 1v1 games are also filtered by the rival's
  race; the team games show the races of both sides, the rivals and the allies. When none is found and there are more to
  read, **Look in older games** goes on with the earlier ones.
- **Open** opens the replay of a game in a tab, and **Download .rep** saves the file where you choose. The cup of the activity bar
  brings the card back.

In the card, Up and Down change the player, Left and Right change the page, and `Esc` or **Back to the ranking** go back to the list.

Good to know:

- **Battle.net games need StarCraft open** and signed in to Battle.net, since the application asks the game for them. The card
  says so when it is closed. ShieldBattery games and the rankings do not need it.
- Battle.net gives the latest 25 games of each nick and keeps their replays for about 30 days. A game whose replay is no
  longer kept, there or on ShieldBattery, is shown without buttons.
- In some Battle.net games the server gives neither the date nor who was only watching: an observer appears as one more rival.
- Battle.net does not tell the teams either. The type of its games is worked out from how many played (two, 1v1; four, 2v2...),
  so a 1v1 with observers may not be under **1v1**: look for it in **All**.
- An account can be marked as **worked out** (it has one of the player's Battle.net nicks) or **not confirmed**. Nicks can
  belong to someone else: when nothing is certain, the card says that the accounts are not known.
- **What is downloaded**: nothing until you open the space. Then, the two rankings, at most every 12 hours or with the refresh
  button; and the games of a player when you choose them. Only the name looked for is sent. Rankings and the replays you
  open are kept in `%APPDATA%\Build Order Studio\players`, which can be deleted at any time.

## 5. Build orders (.bo)

### Save a replay's build order

1. Open the replay.
2. Press **Save as…** in the header (or `Ctrl+Shift+S`).
3. Choose **whose**: one player or both.
4. Choose **where**: on your PC, in a folder of the open study or in your database.
5. Type the name and press **Save**.

If it was a 1v1 on a map of the season, each building also keeps its place (main, natural...). On any map, it keeps its exact
tile, which the [big map](#the-big-map) shows.

The file starts **faithful to the replay**: it keeps the orders as they happened. As soon as you change
it, it becomes **edited**; a build order written by hand is **written step by step**. The origin is shown
in the header.

### Create a build order from scratch

1. **File → New build order** (`Ctrl+N`).
2. Choose **One player** or **Two players**.
3. For each player: name (it can stay generic), race and colour.
4. Press **Create**. It opens empty, with the editor on the right, ready for steps.

### Save

- **Save** (`Ctrl+S`) writes the changes to the file.
- **Save as…** saves it under another name or elsewhere.
- When you close a tab with changes, the application asks: **Yes** saves, **No** closes without saving
  and **Cancel** goes back.

### Add an opponent

With a one-player build order: **+ Opponent** in the header, **+ Add opponent…** in the Steps tab or
**Edit → Add opponent**. Choose name, race and colour, and press **Add**.

## 6. The editor

The editor appears on the right when the document is a `.bo`. It has four tabs.

### Steps tab

**Players.** One row per player, with:

- The **colour dot**: click it to open **Colour of…** and choose one of the game's 16 colours. Press
  **Apply** to use it.
- The **name**.
- A **padlock** for a reference line, shown but not edited here (for example, the opponent's build
  order taken from the database).
- The **race icon** in the player's colour.

Click a player to edit their steps.

**Step.** Click a card in the viewer to select it. The panel shows its image, its number (the one beside the card: what
the filters hide does not count) and its fields:

| Field | What it is |
| --- | --- |
| **Time** | The step's time (`m:ss`). Changing it changes the frame. |
| **Frame** | The exact value behind the time. Changing it changes the time. |
| **Supply** | The supply at that step. |
| **Note** | Free text: what the player should know at that step. |
| **Place** | Only for a building: main, natural, middle of the map, enemy natural or enemy main. The Map tab uses it. |

**Delete** (`Del`) removes the step and **Duplicate** repeats it. `Esc` clears the selection.

**Moving a step later** pushes back, by the same amount, every step that depends on it: the units of a
building, whatever needs it finished, the next unit of the same building, and what depends on those in
turn. The bar at the bottom lists what moved (`Zealot 3:27 (+200 frames, 8.4 s)`). **Moving a step
earlier** moves it alone.

**The game's rules.** Under the step, a red box says when it breaks one, and by how many frames:

- Its **requirements** are not finished (a Dragoon before its Cybernetics Core; a Protoss building
  counts the 71 frames of its warp-in).
- **No building of its kind is finished and free.** Any of them counts: the first one free. A building
  makes one thing at a time, and the next order starts one frame after the previous one ends (a Probe
  takes 301 frames, so the next can start 302 frames later).
- **No larva**, for Zerg units: 3 at most per Hatchery, a new one about every 342 frames.

The box gives the exact fix: how many frames earlier to put the **earlier step that holds it back**
(what depends on it follows), or the frame from which this step is allowed. The step that holds it back
shows the same problem from its side. Nothing is ever refused: the build order is saved as it is.

Under the players, a box tells whether the build order **follows the game's rules** (green) or names the
steps that do not (amber).

**Frames ⇄ seconds.** At the end of the tab, type frames (`200`), seconds (`8.4s`) or a time (`1:30`)
to see the other units. One frame is 42 ms: a second is about 23.8 frames, a minute (60 s) about 1 429.

**Add a step.** The palette has three tabs: **Units**, **Buildings** and **Research**. Each cell tells
whether it can be ordered at that moment:

- **In colour**: available now.
- **Grey with an hourglass**: waiting for a building to finish.
- **Grey with a padlock**: a requirement is missing.

Pointing at a cell explains why in the box below, how long it takes and what it is like:

- **A unit**: its speed without upgrades, in pixels a frame and tiles a second, and its size.
- **A research**: what it changes, unit by unit, and what it ends at: the Zealot's speed with Leg Enhancements, the
  Dragoon's range with Singularity Charge, or how much a level of weapons adds to each attack and the attack at level 3.

A click adds the step. The
last cell of Units adds a **scout**.

**Recalculate times** (**Edit → Recalculate times**) works out the time of every step again with the game's production
rules: workers, queues and walking.

### Map tab

Shows the build order on one of the maps the program knows. Choose the **Map** and where **You** and the **Enemy** start, by
the clock; choosing the other player's base swaps the two. It starts with the map the build order names, if it
is one of them.

- **On the map**: you in your colour, the enemy in red, and the buildings placed outside your main. The solid
  line is the fastest order to look for the enemy and the dashed one the straight way.
- **Scouting**: when each scout sees each base, counted from its Scouting step.
- **First units in the enemy main**: when the first unit of each kind is ready and when it can arrive, leaving
  its main at once and without speed upgrades.
- **Buildings by place**, and how many have none: choose it in the Steps tab.

**View on the map →** opens the [big map](#the-big-map). A build order saved from a replay shows its exact tiles; one
written by hand shows each building near its place, marked with `≈`.

A few maps have no ground or lines recorded ([MAPS.md](MAPS.md)): they show their bases and times. The choice changes nothing in the file.

### Properties tab

The build order's data: **title**, **matchup**, **tags** and **notes**, and the database fields: `id`,
type, difficulty, era, aliases, counters, the build it is played against (`main-vs`), strong and weak
maps, checkpoints, scouting and references. The credits come last and are not edited.

### Help tab

The build order's help page: how to play it and why. Build orders from the official database come with
one written; **Database → Edit help page** opens yours in your text editor.

### Undo

**Undo** (`Ctrl+Z`) and **Redo** (`Ctrl+Y`) work for every change made in the editor.

## 7. Variations

A variation is another path leaving a step of the main line.

### See them

In the viewer, the **numbered circles** next to the axis mark where each variation leaves. Pointing at
one shows its name and first steps; a click opens it next to the main line:

- The steps it shares with the main line are **faded**.
- A line from the axis marks **"Variation N (vs …) starts here"**.
- If the variation answers an opponent's build, that build is shown on the left, in red, and is not
  edited.

To go back, choose **Main line**.

### Create and change them

| Action | Where |
| --- | --- |
| Create a variation at the selected step | **Edit → Add variation here** |
| Move its starting point to the selected step | **Edit → Variation starts here** |
| Make the variation the main line | **Edit → Promote variation to main line** |
| Delete the variation | **Edit → Delete variation** (`Ctrl+Z` brings it back) |

Inside a variation only its own steps are edited; the shared ones are changed in the line it leaves.

## 8. Studies

A study is your repertoire: build orders organised by race and matchup. On disk it is a `.bos` file
with a real folder per matchup.

### Create a study

1. **Study → New study** (or the Study panel's button).
2. Choose the race: Protoss, Terran, Zerg or **Any race**.
3. The folders of its matchups are created (for example, PvP, PvT and PvZ).

### Add build orders

**Study → Add a build order to the study…** offers three ways:

- **Existing build order (.bo)…**: copies a file you already have.
- **New build order…**: creates an empty one in the selected folder (the opponent comes from the folder).
- **From a replay…**: saves one player's build order from a replay.

It is added to the folder selected in the panel.

### Use it

- The **Study** panel shows the folders and their build orders; a double click opens one.
- **Save study**, **Save study as…** and **Close study** are in the **Study** menu.
- **Export as .bosz…** gathers the whole study into one file to share. Whoever receives it opens it with
  **Open study…**.

The application remembers the last study and opens it again at start-up.

## 9. Databases

The **Database** panel shows two collections, grouped by race and matchup:

- **The official database**, [Build Order Base](https://github.com/cketiel/buildorderbase): build orders
  with names, aliases, counters and a help page.
- **Your database**: the build orders you add, marked as not official.

### Steps

1. **Download the official database**: the panel's download button or **Database → Download or update
   the official database**. It is downloaded only when you ask and its SHA-256 checksum is verified.
2. **Search**: type a name, an alias or a matchup in the search box.
3. **Open**: double-click a build order.
4. **Add to your database**: with a build order open, **Database → Add this build order to my database**.
5. **See your folder**: **Database → Open my database folder**.

**Identify replays…** compares a folder of replays with the database and tells which build order each
player played. The options to propose changes to the official database are disabled for now.

## 10. Printing

Printing makes a black-and-white sheet to play with beside you: the step's number, the same as in the viewer, supply, each item's icon, its
hotkey (`Pylon (BP)`) and the pro's time as a reference.

1. Press **Print** in the header, or **File → Print…** (`Ctrl+P`).
2. **Whose**: one player, the other or **All players**.
3. **Lines** (only on the main line of a build order with variations): **Main line only** or **Every
   variation**. Inside a variation only that variation is printed.
4. **Up to**: **To the end**, **A time** (`m:ss`) or **The first steps**.
5. Press **Print**. The sheet opens in the browser, which prints it or saves it as PDF.

## 11. Menus

Commands that cannot be used at that moment are greyed out.

### File

| Command | What it does |
| --- | --- |
| New build order | Creates an empty build order. |
| Open… | Opens a replay, a build order or a map. |
| Recent files | The last files opened. |
| Change the replays folder… | Chooses the folder the Explorer shows. |
| Save / Save as… | Saves the active document. |
| Print… | Opens the print window. |
| Print preview | Not available yet. |
| Open in a new window | Opens the document in another window. |
| Close / Exit | Closes the tab or the application. |

### Edit

Undo, Redo, Delete step, Add opponent, Recalculate times and the variation commands (section 7).

### Study

New study, Open study…, Show the Study panel, Save study, Save study as…, Export as .bosz…, the three
ways to add build orders and Close study (section 8).

### Database

Show the panel, download or update the official database, add to my database, edit help page,
identify replays and open my database folder. The options to collaborate with the official database are
disabled for now.

### View

Explorer, Build order editor, Refresh the explorer, **Show the Maps space**, **Show the Players space**, shared or separate view, orientation, filters,
durations, queues and clicks, scouting, time limit, **How far…** and zoom.

### Language

English or Spanish.

### Help

**Keyboard shortcuts** (`F1`) and **About Build Order Studio**, with the version, the repository and the
contact.

## 12. Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Open, close the tab | `Ctrl+O`, `Ctrl+W` |
| New build order, save | `Ctrl+N`, `Ctrl+S` |
| Save a player's build order as `.bo` | `Ctrl+Shift+S` |
| Print | `Ctrl+P` |
| Undo, redo | `Ctrl+Z`, `Ctrl+Y` |
| Delete the step, clear the selection | `Del`, `Esc` |
| Show or hide the editor | `F4` |
| Show or hide the side panel | `Ctrl+B` |
| Refresh the explorer | `F5` |
| Next, previous tab | `Ctrl+Tab`, `Ctrl+Shift+Tab` |
| Shared or separate view, orientation | `V`, `O` |
| Filters | `W`, `U`, `B`, `R`, `C`, `F` |
| Durations, time limit | `D`, `T` |
| Show or hide a player | `1`–`8` |
| Zoom | `Ctrl` + wheel, `+`, `−`, `0` |
| Timeline or map | `M` |
| On the map: play or pause | `Space` |
| On the map: 5 seconds, 30 seconds | `←` `→`, `Page Up` `Page Down` |
| On the map: start, end of the game | `Home`, `End` |
| Open the menus | `F10`, `Alt` + letter |
| List of shortcuts | `F1` |

## 13. Frequently asked questions

**Why can't I edit a replay?**
A replay is the recording of a game and is kept as it is. Save a player's build order as a `.bo` and
edit that file.

**What do "faithful to the replay", "edited" and "written step by step" mean?**
They are the build order's origin: taken unchanged from a game, taken from a game and changed, or
written by hand.

**Why is there a red line I can't edit?**
It is a reference line: the opponent's build order taken from the database by its `id`. It is shown for
comparison; it is edited in its own file.

**Are the times exact?**
A replay's times are the game's real orders. **Recalculate times** estimates the rest with the game's production
rules.

**Do I need StarCraft installed?**
No. The application carries everything it needs. If you have it, the big map is drawn with the game's own graphics.
