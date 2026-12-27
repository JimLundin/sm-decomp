# Blocks that break and come back, and the scroll cells: behaviour spec

Mechanisms: types::bounded, types::program, types::room_cell

What the player sees the room's blocks do when Samus or her weapons meet them: a crumble block
falling away under her feet, a speed block shattering as she dashes through it, shot, bomb, super
missile and power bomb blocks breaking, hidden blocks showing what they are, the blocks that grow
back a few seconds later, the cells that open and close the screens the camera may show, and which
of the blocks a step draws reach the screen, and what her motion meets of each of the room's
cells. Vectors:
[`scenarios/vectors/world-blocks.toml`](../../../scenarios/vectors/world-blocks.toml); the drawing
entries of §6 have their own section at its end. The room-load and camera continuations use
the [screen history vectors](../../../scenarios/vectors/world-room-loader.toml).

## Header

**Scope.** The first group below supplies the rules here. The other groups
need additional reactions and owners.

1. **Blocks that break and come back, and the scroll cells (this spec).** The places reactions
   run in, the scripts they run and the steps a script is made of; crumble, speed, bomb, shot,
   super missile and power bomb blocks: what starts them, how they answer her motion, how they
   break, show themselves and grow back; the scroll cells; the stand-in cells a room places;
   every kind of cell the room holds and what her motion meets of each (§9).
2. **Doors' caps and gates:** the coloured caps on doors and what opens each, the doors that
   close behind her, the caps that wait for a condition, the gates and what opens them. With the
   doors' passage (R1).
3. **Grapple blocks, spikes and hazards:** what her grapple holds, and what crumbles
   while it holds on; the spikes' hurt (with the energy domain); what enemies break; the plants.
4. **Cells the room scripts:** quicksand and falling sand, the treadmills, the stations, and the
   cells a boss or an escape changes.

Items are W3's. Each later part adds to this part's mechanism the families of reactions it
needs, the steps their scripts need, and what she meets inside its cells; its starts come to this
part as its requests, among this part's own, in the frame's order (§7).

**The shared programs.** [TheScriptsRun](#thescriptsrun) owns step execution for
`types::program`. Other domains provide their program rows. The block owner and native
import witness receive the same rows.

**Shared room cells.** [Shared checked ranges](../cleanroom/MECHANISMS.md#checked-ranges)
describe the program counts and the reaction place number. `DoorCells` and `SlopeCells`
describe live room cells.
Movement reads their answers through the shared `GridCell`, `Span` and `World` interface.
Room loading supplies placed doors and oriented terrain. The live grid also supplies door contacts.

**The room answers her motion.** Her motion's question is a `types::Span`, and the room
answers it as `types::World`, area crate `tilemap`, with the corresponding room cell and
the `types::Block` it meets in each `types::SpanCell` answer, in span order. Outside the room is
the one reason it refuses a span cell (`PastTheEdges`); a door mark past the room's list is solid
to her (`DoorCells`).

**Room admission.** The movement-world caller owns the first movement check at construction
and restoration and keeps its existing saved-world diagnostic for a movement loop. If that check
passes, the caller supplies its `tilemap::RoomCells` to the block owner, `tilemap`. The block owner
returns any physical stand-in refusal as `tilemap::RoomLinkFault` (to add in `tilemap`), under
[StandIns](#standins). The caller uses its existing layout refusal when opening or reopening the
[flashback's room](world-room-loader.md#flashbackload). The
[selected scroll continuation](../game/selected-room-continuation.md#ordinaryroomcontinuation)
owns its own admission.

**What samus-movement supplies.** [TouchedCells](../samus/samus-movement.md#touchedcells) gives the
ordered `types::InsideTouch` and `types::ReachedTouch` reports. The requests use the room cells
that answered those spans, after resolving stand-ins. Her motion also asks how each reacting cell
meets it (`AnswersToHerMotion`). The answer is
per touch and may differ from one touch of a cell to the next.

**What her weapons must export** (the beams, missiles and bombs domain, W1): each frame, the cells
her weapons reach, in the order they reach them, each with its weapon: a beam, a missile, a super
missile, a bomb's blast or a power bomb's blast; a stand-in reached is reported as the cell it
stands for, as her motion reports her touches. Which cells a beam's flight or a blast reaches is
W1's; what a cell then does is this domain's.

**What her grapple must export** (the grapple beam, S6): each frame, the cells the grapple beam
reaches, in order, each as a hit by `Grapple`, a stand-in already resolved.

**What every other part must export:** each start of one of its reactions that takes a place, as
a request in the frame's order (§7): the plants and the quicksand she is inside, the stations and
the quicksand she touches, the blocks the enemies break.

**What the room schedule supplies.** Ordinary play gives `tilemap::Run` to
`TheScriptsRun` through [Play](../game/selected-room-continuation.md). Room loading and doors
(R1, R2) supply the block opportunities of their own visits. A play room's version supplies
`tilemap::ScreensAtStart`. At the turn that installs that room, `RoomStart` receives
the preceding `tilemap::Screens` as live state. A start can also supply no previous screens. The
camera receives its existing `camera::Room` with the
screen kinds the blocks hold when it follows.

**What the camera must export** (C): each frame, the view the run draws against: the top-left of
the screen in the room, in pixels, as the camera left it at the end of the frame before
(`LinesInView`).

**What the frame's other parts must export:** each frame, how many transfers to the screen they
queue before the run (the enemies and their shots take their turns before it); and, for each place
that holds another part's reaction and takes transfers or blocks in the run, the transfers and the
blocks it takes at its place in the run: the lines its reaction draws, in the same form as a
step's, and a count of any other transfers it queues there (`QueueLimits`, `DrawBuffer`). This
domain weighs those lines as it weighs its own, so a part supplies them without knowing this
domain's counts. A transfer is one piece of the screen's memory sent at a frame's end; every part
counts its own. The transfers a part queues after the run never change a draw; they matter only to
the frame's other parts.

**Not in this spec** (§8 names who supplies each): the other three parts; where a drawn line lands
in the screen's memory, and how its transfers are laid out there (the tile encoder, E2); the
lines of blocks the camera brings into view as it scrolls (the camera, C); the sound queue and what
happens to a request it can't hold (audio, U1); the room's loading, which supplies its cells,
marks and placements (R2), and supplies the block opportunities of its own visits.

**Notation.** A cell is one 16 px square of the room, at `(x, y)` counted in cells from the room's
top-left, x rightward, y downward. A look is the picture a cell shows: one of the room's tileset's
pictures, by its index in hex (`310`), with `:x`, `:y` or `:xy` when it is flipped across, down or
both. Which picture a number is belongs to the room's tileset; this domain only sets the number
and the flips.

---

## 1. What the player can tell

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| each cell's kind | one of the room's kinds (§9.1), which the kinds below group | whether she and her shots pass it, and what reacts | every entry; samus-movement (her moves) |
| each cell's mark | `Mark` (below) | which reaction a reacting cell has, and whether it holds a place when she is inside it; how far a stand-in reaches | `PatternCells`, every block entry, `BlocksMarkedNothing`, `ScrollCells`; samus-movement (stand-ins) |
| each cell's look | `Look`: the picture's index, `000` to `3FF`, and whether it is flipped across, down, both or neither (Notation) | the picture it shows | output (`WhatTheScreenRedraws`; the backgrounds draw every cell's look as it scrolls into view) |
| the places | 40 `Place`s, numbered 0 to 39, each free or holding one of: a running reaction, a scroll reaction, another part's reaction, or a hold until the run | how many reactions can run at once; which runs first | `Places`, `TheScriptsRun`, `ScrollCells`, `RoomStart` |
| a running reaction's reaction | the name of an imported reaction (§2) | which pictures it shows | `TheScriptsRun`, `Regrowing` |
| its script | `broken`, `revealed` or `touched` (§2) | which pictures and sounds | `TheScriptsRun` |
| its cell | `(x, y)` in cells | where it shows | `PatternCells`, `Regrowing` |
| where its script stands | before a step, or on the step that holds: the index of a step in its script, from 0 (§2) | which picture comes next | `TheScriptsRun` |
| the frames it still holds, its wait | frames, 1 to 65,535: no frame ends with a hold of 0. The game's content gives holds of 1 to 32,767 (§2), so a running reaction of the game's holds no more | when the next picture comes | `TheScriptsRun` |
| the count left of a repeat it is in | a count, 1 to 65,535, or none | how many more times a stretch of its script plays | `TheScriptsRun` |
| what it grows back as | one of the six reacting kinds (`BombAir`, `BombBlock`, `ShotAir`, `ShotBlock`, `TouchAir`, `TouchBlock`; §9.1), for a reaction whose script has a `Regrow` step: the kind its cell had when it started, kept for as long as it runs; none for a script without one | whether the regrown block stops her | `Regrowing` |
| a scroll reaction | its cell `(x, y)`, its changes to the kinds of listed screens, and `tilemap::Touched`. `Yes` means a touch is waiting for a run. `No` means no touch is waiting. | which screens open or close when she touches the cell, and when | `ScrollCells` |
| a place held until the run | `tilemap::Place::HeldUntilRun`. It becomes `tilemap::Place::Free` on the next `Runs` turn. | which place a later start in the frame takes | `Places`, `TheScriptsRun` |
| the room's screens | `tilemap::Screens`, with the checked size `tilemap::ScreensSize` and 50 positions of `types::ScreenKind`, the capacity of a complete room screen table. The room's own rows come first, followed by the run after the last screen ([BelowTheRoom](world-camera.md#belowtheroom)). | what the view may show | the camera and the next `RoomStart`; `ScrollCells` changes them |

`tilemap::ScreensSize` takes the room's width and height in whole screens. Both are at
least one, and together they cover at most 50 screen positions. Room loading compares
those dimensions with the version's screen content under its
[Boundary](world-room-loader.md#header).

**Cell kinds**, listed alphabetically (the order means nothing). The entries of §§2 to 7 read a
cell's kind as one of these; §9.1 lists every kind the room holds, and which of these each is. A
kind none of these names (slopes, spikes, doors, ...) is samus-movement's or another part's, and
this domain keeps it as the room gives it.
- `Air`: nothing stops her or her shots.
- `Block`: a reacting block (`BombBlock`, `ShotBlock` or `TouchBlock`), solid by its body; its
  mark says how it reacts.
- `ReactingAir` (`BombAir`, `ShotAir` or `TouchAir`): a reacting cell with an air body: she and her
  shots pass it, and its mark says how it reacts.
- `Solid`: a plain solid block.
- `StandInAcross`, `StandInDown`: a cell that stands for another along its row or its column
  (samus-movement's `OtherBlockKinds`); its mark is how far, in cells.

**Marks.** The room gives each cell its mark, and a caller that builds the room's cells and
reads them back gets every mark as it gave it. By the kind (§9.1):
- `Air`, `PlainAir`, `Solid`: a number, 0 to 255, that nothing in this spec reads; kept.
- `AirWithSpikes`, `GrappleBlock`, `Spikes`: a number, 0 to 255, that their part reads (part 3);
  kept.
- `Door`: its placed door's room-local key (`DoorCells`), and a flag kept with the cell.
- `Slope`: its oriented collision geometry (`SlopeCells`). The room keeps the supplied flag
  independently of collision.
- `StandInAcross`, `StandInDown`: its reach, −128 to 127 cells (`StandIns`).
- The six reacting kinds: the room's number for the mark, 0 to 255, kept, and what the mark is,
  which the room's loading gives with it (R2) and the rest of this section states.

For a reacting kind the mark is one of:
- an imported reaction of §2;
- `Scroll`: a scroll cell (`ScrollCells`);
- `Nothing`: a cell that reacts to nothing but holds a place, with the family whose blocks it is
  met as, `Bomb`, `Crumble` or `Shot` (`BlocksMarkedNothing`);
- `Inert`: a cell that reacts to nothing and takes no place (`BlocksMarkedNothing`);
- `Other`: a cell of another part (a door's cap, an item, a station, quicksand). This part keeps
  its mark; its part answers it, and its starts come here as that part's requests. A block marked
  `Other` may also be met as crumble blocks by the hits, as a station's access cells and a save
  station are by a blast (`BlocksMarkedNothing`).

A mark that names a reaction always names one of the room's reactions: the room's loading refuses a
room with a mark that names none (R2), so this domain never meets one. A reacting cell's mark may
also say that she holds a place when she is inside it, whatever else it says, `Other` included; it
holds one only while the cell is reacting air (`BlocksMarkedNothing`). A scroll cell's mark never
says so (`RoomStart`). A step changes a cell's kind and look, never its mark, so a block that has
crumbled into air still carries its mark and grows back as the same block.

### 1.2 What it remembers: state a caller can hold

Everything in §1's table, and nothing else: the cells' kinds, marks and looks (one cell type, kind,
mark and look, which the other domains that read or write the room's grid share); each place, free
or with what it holds and every field of it; and the screens. This is state another part of the game
carries from one frame to the next, saves and restores, and sets when play starts part-way, so a
caller can build each part at any value this spec allows and read each part back: a vector's
`before` builds it and its `after` reads it. A scroll reaction's touch and a hold until the run both
last to the next run that isn't paused, so a paused frame carries them to the next frame
(`TheScriptsRun`, `ScrollCells`).
The checkpoint carries the live door and terrain cells, including a cell changed since room
load. The caller restores them with the same room content (`DoorCells`, `SlopeCells`).

A running reaction holds where its script stands as a program's cursor does (§2): before a step or
on the step that holds, the frames it still holds, and the count left of a repeat it is in, or
none. That is its saved form too. A caller may set any hold or count of 1 to 65,535.

**The vectors' places.** The vector file gives a running reaction's place in its script as `next`
and `wait`, and its reader reads them as the cursor and back:
- the script stands on step `next − 1` when that step holds (a show, or a `Regrow`), and before
  step `next` otherwise; the hold is `wait`, and the count is none;
- a cursor on step `k` is `next = k + 1`, and one before step `k` is `next = k`; the hold is
  `wait`.

A script starts only at its first step or past its leading `Sound` step, and a step that holds
leaves it on that step. So a script stands before a step only from its start to its first walk,
before step 0 or step 1, and the step before step 1 is then a `Sound`, which doesn't hold: the map
is one to one. A start past the leading `Sound` is a cursor before step 1, and a start's first
wait is its hold.
The blocks' content repeats nothing, so the count is none in every vector.

### 1.3 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| the frame's requests | one list of `tilemap::Request` values in the frame's order (§7). Each request may be **inside**, `types::InsideTouch` from samus-movement; **touch**, from the room cell and way in samus-movement's `types::ReachedTouch`; **hit**, a cell and what reaches it, `Beam`, `Bomb` (a bomb's blast), `Grapple` (the grapple beam), `Missile`, `PowerBomb` (a power bomb's blast) or `SuperMissile`; **another part's start**. A movement request names the answered room cell, following stand-ins and the counting rule of `PastTheEdges`. Motion refusals remain with samus-movement's `TheRoomRefuses`. What her weapons meet is theirs (§8) | `Places`, every block entry, `ScrollCells`, `AnswersToHerMotion`, `BlocksMarkedNothing` |
| how she moves | a set of `tilemap::Motion` values at the touch: `Dashing` means [appearance's boost stage](../samus/samus-appearance.md#1-what-the-player-can-tell-about-her-animation) is 4. `Shinesparking` and `ScrewAttacking` are the active shinespark and screw attack poses | `SpeedBlocks`, `BombBlocks` |
| whether block reactions run | `tilemap::Run::{Runs, Paused}`, as supplied by the room schedule. A scoped room cut may supply this opportunity separately from player work and camera follow | `TheScriptsRun` |
| the room's placements | when the room starts, in the room's order: scroll cells with their changes, stand-ins with their way and reach, and the other parts' placements | `RoomStart` |
| the version's screens | `tilemap::ScreensAtStart`. A **table** supplies all 50 screen kinds. A **preset** supplies the room's own `w × h` kinds for the prepared `tilemap::ScreensSize`. | `RoomStart` |
| the screens before a start | the preceding live `tilemap::Screens`, or absence before a playable room has left them, supplied for the installation turn | `RoomStart` |
| the reactions | the imported reactions (§2), one per mark that names a reaction | every block entry, `TheScriptsRun` |
| the view | the screen's top-left in the room, `(x, y)` in pixels, 0 or more, as the camera left it the frame before | `LinesInView` |
| the other parts' transfers | a count: the transfers the frame's other parts queue before the run | `QueueLimits` |
| the other parts' draws | each frame, for each place that holds another part's reaction and takes transfers or blocks in the run, the transfers and the blocks it takes at its place in the run: the place; a count, 0 or more, of the transfers it queues there other than its lines; and the lines its reaction draws, in order, each as a step's line (first cell, way, looks), none or more. A frame gives at most one draw for a place, and only for a place that holds another part's reaction; a frame that gives any other is refused (`DrawsByPlace`) | `LinesInView`, `OutOfViewEndsTheDraw`, `QueueLimits`, `DrawBuffer`, `DrawsByPlace` |
| the room's doors | for each place among the room's doors, the placement's exit or no passage (R1) | `DoorCells` |
| terrain shapes | the shapes used by placed cells, resolved at room loading (R2) | `SlopeCells` |
| her motion's questions | spans of her body: each its first cell `(x, y)`, each 0 to 4,095; the way it steps, `Down` (down a column), `Left` (leftward along a row) or `Right` (rightward along a row); and its length, 1 or more cells (`PastTheEdges`) | `WhatHerMotionMeets`, `PastTheEdges` |
| the room's size | 1 to 255 cells across, 1 or more down, at most 12,800 cells | `PastTheEdges`, `StandIns` |

### 1.4 What it reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| each touch's answer | in order, one per touch: `Air`, `Solid`, or `Other` for a cell marked `Other`, which its part answers (`AnswersToHerMotion`, `BlocksMarkedNothing`) | samus-movement, in the same frame |
| the cells written | in order, each cell `(x, y)` a step wrote, whether or not its look changed (`WhatTheScreenRedraws`) | output: the harness |
| the lines drawn | each frame, the lines its run draws, in order, the other parts' kept lines included at their places: each line's first cell `(x, y)`, its way, and its cells' looks, first cell first (`ShownAtTheFramesEnd`) | output: the tile encoder (E2), which places each in the screen's memory |
| the sounds asked for | in order, each a sound (the script's) and its queue limit, a count (`Sounds`) | output: audio (U1) |
| the screens | the carried `tilemap::Screens` after this turn's `ScrollCells`. The camera receives these live kinds with its prepared `camera::Room` | the camera, in the same frame |
| what her motion meets of a span | for each of its cells, in its order, one of: air; solid; answered per touch; a stepped cell, its four quarters each solid or open; a sloped floor or ceiling, its 16 depths and its walk factor; a stand-in, with the cell `(x, y)` it stands for or none. `types::World` gives a `types::SpanCell` with that `types::Block` and its corresponding room cell for each accepted span element, up to the requested length. It refuses any cell whose count is outside the room (§9) | samus-movement, whenever it asks |

---

## 2. Reactions and their scripts: the imported assets

A **reaction** is what a reacting cell does, as the game's content gives it. The reactions are
imported from the player's ROM by an importer outside the clean room, into this format; they are
never written into the model. A reaction holds:

| Field | Holds |
| --- | --- |
| family | `Bomb`, `Crumble`, `PowerBomb`, `Shot`, `Speed` or `SuperMissile` (alphabetical; the order means nothing): which rules of §5 start it |
| whole look | the picture the block has when whole, by its index (Notation), never flipped: its start gives the cell that picture and growing back restores it; none for the shot blocks that keep their own look. A reaction whose scripts have a `Regrow` step always has one: in the game's content every reaction that grows back gives its whole look at its start, and the shot blocks that keep their own look never grow back. The importer refuses a reaction with a `Regrow` step and no whole look, so this domain never meets one |
| first wait | the frames from its start to its first step, 1 to 32,767 (the content's bound, below), for a start of its `broken` or `touched` script; a `revealed` script's start always waits 1 |
| scripts | `broken`, what it does when it breaks; `touched`, for a bomb block broken by her touch; `revealed`, what a bomb that doesn't break it does |

A **script** is a program of the shared kind (Header): a list of steps, numbered from 0, run in
order (`TheScriptsRun`). A program belongs to a family, which says what its shows show, how its
holds are given, what its signals hand over, what its spawns ask for, and which steps of its own it
has; the program's owner, the part that runs it, answers those. The steps of any program:

| Step | Holds | Does |
| --- | --- | --- |
| a show | what it shows, and its hold | what it shows begins, and the program holds on it for its hold, which its owner turns into frames |
| a signal | what it hands over | hands it to the owner, and goes on to the next step in the same frame |
| a spawn | what it asks for | asks the owner to start it, and goes on to the next step in the same frame |
| the family's own step | the family's | its owner carries it out and answers where the program goes, as in [TheScriptsRun](#thescriptsrun) |
| go on from | a step `k` | goes on from step `k` in the same frame |
| repeat | a step `k` and a count `n`, 1 to 65,535 | plays the stretch from step `k` to this one `n` times in all, keeping one count of the times left, then goes on past it, in the same frame |
| end | nothing | the program ends |

A step past the program's last ends it as an end does, and so does a walk that never reaches a
step that holds (content that does so is the importer's to refuse). The blocks' family:

| Step | Holds | Does |
| --- | --- | --- |
| `Sound`, its signal | a sound and its queue limit | asks for the sound and goes straight on to the next step |
| `Show`, its show | a pattern and a number of frames, 1 to 32,767 | the pattern's cells take their kinds and looks; the reaction holds that many frames |
| `Regrow`, its own step | nothing | the cell grows back as it was, with the whole look (`Regrowing`); its owner answers a hold of one frame |
| `End` | nothing | the reaction ends and its place is free |

A blocks hold is given in frames, and its owner takes it as it is. The blocks have no spawn; the
importer follows each of the game's go-ons to its step and writes none, and the blocks' content
repeats nothing. A vector's script has no go on from or repeat step either, so the cases under
"The shared steps' cases" check those steps.

The shared program's `Frames` and `Times` each use a
[checked range](../cleanroom/MECHANISMS.md#checked-ranges). They hold positive words for,
respectively, frames of a hold and repetitions. A hold of 1 is spent by the next run. A
repeat with 1 left goes on without a count (`TheScriptsRun`).

**The content's bound.** The model takes any hold of 1 to 65,535 frames. 1 to 32,767 frames is
the bound of the blocks' content, for a show's frames and a first wait. The vector file's reader
keeps it on both, refusing a wait, a first wait or a show's frames outside it, as the file's
header says. The importer checks a show's frames and the first wait before admitting a
reaction. A default first wait is one frame. The revealed script still waits one frame.

A **pattern** is a list of lines, drawn in order. A line is a row of cells rightward (`Across`)
or a column of cells downward (`Down`) from its first cell, an offset from the reaction's cell
(0, 0 is the cell itself), with one or more cells, each with what it becomes and its look. The
pattern's cells are its lines' cells, in order; how they split into lines matters only to what
reaches the screen (§6), never to the cells' kinds:

| Becomes | The cell becomes |
| --- | --- |
| `Air` | air |
| `BombBlock`, `ShotBlock`, `TouchBlock` | that reacting block (§9.1), whatever it was (reacting air included), its mark unchanged |
| `StandInAcross` | a stand-in along its row, reaching as its mark says |
| `StandInDown` | a stand-in along its column, reaching as its mark says |

- Cells: Air, BombBlock, ShotBlock, TouchBlock, StandInAcross, StandInDown.

So a crumble block's `broken` script may be: a sound; air showing one picture for some frames,
then another; grow back; end. A 2x1 block's patterns name both its cells, and its last show may
put back the block and the stand-in beside it rather than grow back. Which scripts the game's
blocks have is the importer's output; the vectors use invented reactions in this format. A
room never places a reacting cell whose patterns reach past the room's edge: the room's loading
refuses such a room (R2), so this domain never meets one.

**The boundary between assets and the spec.** What a reaction's script shows, for how long, and
with which sound is game content: the importer writes it, and changing it changes the game's
content, not its rules. What makes a reaction start, how its start changes the cell, how a block
answers her motion and how the steps run are rules: they are the arms below and the model's code.
The family names the rules a reaction follows; it is the only part of a reaction the code
decides on.

A block show has a write and a look for each cell. Its write gives what the cell becomes.
A replacement look names an existing show, line and cell in that line. Replacements can change
the picture and flip of any named slot. Each slot keeps the original write, offset and line
direction. The program keeps the same steps, holds and signals. An absent replacement keeps the
imported look. Each slot takes at most one replacement. An absent slot or duplicate
replacement is refused.

**The rules' rows.** What her touches and each hit ask of a family's blocks, and of the cells
marked `Nothing` met as each family, is one row of the rules: six rows for the families and three
for the cells marked `Nothing`. A caller may adjust any part of a row, which makes an adjusted
game; the reference rules hold the rows the entries of §5 state, and those are what the vectors
check unless a vector says otherwise. So those entries' switch is `parameter`; every other entry's
is `none`. A row holds:

- **her touches:** either none of them asks the cell to react, so she meets it by its body; or the
  touches that do, which are every touch, the touches by one way (`Down`, `Left`, `Look`, `Right` or
  `Up`), or the touches by any way while she is in one of a list of motions (dashing,
  shinesparking, screw attacking). With every place taken, a touch of a cell whose row's touches
  ask it to react lets her through, by any way and in any motion (`FullPlacesLetHerThrough`).
  Otherwise a touch the row names acts, and any other meets the cell by its body.
- **its hits:** a list, each naming what reaches the cell (some of `Beam`, `Bomb`, `Grapple`,
  `Missile`, `PowerBomb` and `SuperMissile`), the bodies it acts on (a block and reacting air, or a
  block only) and its act. A hit acts by the first item of the list that names both what reaches
  the cell and the cell's body; a hit that no item names in both does nothing.
- **the act** of each touch and hit that acts. In a family's row it is a start: which script runs
  (`broken`, `touched` or `revealed`), from its first step or past its leading `Sound` step if it
  has one, and how the cell changes at once. It stops reacting (a block becomes `Solid`, reacting
  air `Air`), it becomes `Air`, or it is left as it is until the script's show; a cell that changes
  takes the whole look if its reaction has one and keeps its own otherwise. A touch that starts a
  block meets it as the start leaves it. In a row for the cells marked `Nothing` the act is always
  the same: the request takes the highest free place until this frame's run, and a touch that
  takes one meets the cell as `Air`.

A cell marked `Other` and met as crumble blocks follows the hits of the row for the cells marked
`Nothing` met as crumble blocks, as that row has them; the row's touches never govern it, for a
touch of a cell marked `Other` is its part's, with places free or none. No other row governs a
cell marked `Other`.

The reference rows name five starts: **breaks**, the `broken` script from its first step, the
cell stopping reacting; **breaks quietly**, the same past its leading `Sound` step; **shatters**,
the `broken` script from its first step, the cell becoming `Air`; **bursts**, the same with the
`touched` script; **reveals**, the `revealed` script from its first step, the cell left as it is.
"Every hit" is any of the six.

| Row | Her touches | Its hits | Entries |
| --- | --- | --- | --- |
| bomb blocks | while she dashes, shinesparks or screw attacks: bursts | a bomb's blast, either body: breaks quietly; a power bomb's blast, either body: breaks | `BombBlocks` |
| crumble blocks | a move down: breaks | a bomb's blast, a block only: reveals | `CrumbleBlocks`; its hits also `BombsReveal` |
| power bomb blocks | by its body | a power bomb's blast, either body: breaks; a bomb's blast, either body: reveals | `PowerBombBlocks` |
| shot blocks | by its body | every hit, either body: breaks | `ShotBlocks` |
| speed blocks | while she dashes or shinesparks: shatters | a bomb's blast, a block only: reveals | `SpeedBlocks`; its hits also `BombsReveal` |
| super missile blocks | by its body | a super missile, either body: breaks; a bomb's blast, either body: reveals | `SuperMissileBlocks` |
| `Nothing` met as bomb blocks | every touch | every hit, either body | `BlocksMarkedNothing` |
| `Nothing` met as crumble blocks | every touch | a bomb's or a power bomb's blast, a block only | `BlocksMarkedNothing` |
| `Nothing` met as shot blocks | by its body | every hit, either body | `BlocksMarkedNothing` |

A vector at other rows names its entry and gives the rows it changes in its `rules` table, in the
form the vector file's header states.

---

## 3. Running reactions

### Places
- kind: mechanic.
- summary: at most 40 reactions run at once; each one started takes the highest free place.
- params: 40 places.
- switch: none.
- `PlaceNumber` is a checked byte from 0 through 39. `Places`, `TheScriptsRun`, and
  `DrawsByPlace` read it. With no places occupied, 39 is the first place taken
  [C-place-refused-frees].
- A script ends → its place becomes free. The next start can take it under the same highest-free
  rule [C-run-end, C-place-highest].
- A current-build checkpoint restores each occupant at its numbered place. Continuing with the
  same requests preserves the answers, cell changes, and places on the following cuts.
- A reaction starts → it takes the highest-numbered free place [C-place-highest,
  C-place-two]
- A reaction would start with every place taken → it doesn't start, and the cell is left as it was
  [C-place-full, C-place-full-shot, C-place-last]
- A touch or a hit that starts no reaction → it takes no place [C-place-refused-frees,
  C-crumble-twice]
- Another part's start → it takes the highest free place, which its part holds [C-order-other]
- So two blocks started in one frame take places in the order they started (C-place-two,
  C-order-hit-then-touch); a block started while another of the same cell still runs takes a
  place of its own (C-regrow-touch-again).
- checked: oracle (the places of every start on record, 111 starts over 44 rows, each seen to
  start, as the harness cases r04:110, r06:39, r11:120, item-charge-beam:53 and 122 show; the
  refused starts the oracle saw take none, r03 and r11);
  constructed (the full places, the order).

### TheScriptsRun
- kind: mechanic.
- summary: every frame, after her weapons and her moves, each running reaction counts down its
  wait; when the wait runs out its next steps run; a paused frame runs none of it.
- params: none.
- switch: none.
- Each frame, for each running reaction from the highest place down → its script runs one frame
  [C-run-wait, C-run-order]
- A script whose hold `h` is over 1 → the hold `h − 1`; it stands where it stood, with its count
  [C-run-wait, C-pb-first-wait, PR-before-counts, PR-own-hold-counts]
- A script whose hold is 1 → it walks on in this frame, from the step after the one it is on, or
  from the step it stands before, through the steps that take no time, until it holds, defers
  or ends [C-run-sound-then-show, C-run-order, PR-own-next-opportunity]
- A show → what it shows begins, and the script stands on it, holding for its hold, which the
  owner turns into frames; a blocks show's pattern's cells change (`PatternCells`), and its hold
  is its frames [C-run-sound-then-show, C-pattern-1x2-air, C-pattern-2x1-regrow,
  PR-hold-by-owner]
- A signal → it is handed to the owner, and the next step runs at once; a blocks signal is a
  `Sound`, whose sound is asked for (`Sounds`) [C-run-sound-then-show, C-bomb-by-power-bomb]
- A spawn → the owner is asked to start what it names, and the next step runs at once [PR-spawn]
- "Go on from step `k`" → step `k` runs at once [PR-go-on]
- "Repeat from step `k`, `n` times in all", its count left `c` (`n` if none yet) over 1 → the
  count `c − 1`, and step `k` runs at once [PR-repeat-starts, PR-repeat-again, PR-repeat-no-hold]
- "Repeat from step `k`", its count left 1 → the count none, and the step after it runs at once
  [PR-repeat-last, PR-repeat-once]
- The family's own step → the owner carries it out once and answers, and the script:
  - goes on to the next step at once [PR-own-next];
  - finishes this step and stops before the next with a hold of 1 and the same repeat count.
    The next admitted run starts there [PR-own-next-opportunity, PR-own-next-opportunity-resumes];
  - goes on from the step `k` it names, at once [PR-own-goto];
  - stands on the step, holding the frames it names as they are, which the owner doesn't turn as
    it turns a show's hold [PR-own-hold, C-regrow-air];
  - waits before the step for this frame, and tries it again in the next [PR-own-stay,
    PR-own-stay-again];
  - or ends [PR-own-end].
- The blocks' own step, `Regrow` → its cell grows back (`Regrowing`), and the script stands on it,
  holding one frame [C-regrow-air, C-regrow-hold]
- An `End` step → the script ends: the reaction ends and its place is free [C-run-end,
  C-regrow-hold, C-reveal-ends]
- The walk reaches a step past the script's last, or goes on from one → the script ends as at an
  `End` [PR-past-last, PR-go-on-past-end]
- A walk that never reaches a step that holds, going round for ever → the script ends. What it
  handed out before it ended is not behaviour: content that does so is the importer's to refuse
  [PR-never-holds]
- What a script shows where it stands → the show it stands on; nothing when it stands before a
  step, or on a step that isn't a show [PR-showing-show, PR-showing-before, PR-showing-own]
- A reaction started this frame → it stands before its first step, or past its leading `Sound`,
  holding its first wait, and that hold counts down in this frame's run, so a first wait of 1 runs
  its first step in the frame it starts and a first wait of 3 two frames later [C-place-highest,
  C-shot-regrows, C-shot-blast, C-pb-first-wait, C-bomb-by-bomb, C-bomb-quiet]
- The run paused → every running reaction keeps where its script stands, its hold and its count,
  and each place held until the run, and each scroll reaction touched, stays so until the next run
  that isn't paused; the requests start reactions and take places as on any frame [C-run-paused,
  C-scroll-paused, C-scroll-after-pause, RL-scroll-cell-held].
- A `Runs` turn with a touched scroll cell → the change takes effect under `ScrollCells`
  and the place held by the touch is freed
  [C-scroll-after-pause, RL-scroll-cell-runs, RL-scroll-kept-by-smaller-preset].
- So a crumble block she lands on stays solid for those frames, then shows the crumble pictures as
  air (C-place-highest, C-run-sound-then-show), and two reactions that show in one frame write
  their cells highest place first (C-run-order). The count stays as a script holds or stays, so a
  repeat's stretch may hold (PR-repeat-again, PR-own-stay).
- checked: oracle (every running reaction of the 44 recorded rows, 603 frames, with the game's
  reactions: the harness cases r04:111, 113, 115, 159 and 160, r06:42 and 55, area-norfair:26,
  29, 33 and 38); constructed (the paused run: the records pause it only while no reaction of this
  part runs; the steps no blocks content has, in "The shared steps' cases", and screens-intro's
  `ScriptSteps`, whose recorded cases check the go-ons and the repeat on the intro's scripts).

### The shared steps' cases

The following cases exercise shared program steps that no block uses. Each is one frame of a program
of
an invented family: its shows are the letters `A` and `B`, its holds are frames (taken as they are
unless the case says), its signal is `s`, its spawn is `x`, and it has one step of its own, `own`,
which the owner answers as the case says (`any` where the case never asks it). A program is its
steps from 0; a cursor is where it stands (`on k` or `before k`), its hold and its count, or none; a
hold, a count and a repeat's `n` are each 1 to 65,535. The result is the cursor after the frame, or
"ended"; what was handed out, in order (`A@k`: the show at step `k` began); and how many times the
owner was asked to carry out `own`. A program named in a row (`R`, `O`) is the same in the rows that
name it. The next-opportunity pair carries the first result into the second run.

| Case | Program | Cursor | Owner | After | Handed out | `own` |
| --- | --- | --- | --- | --- | --- | --- |
| PR-go-on | 0 show `A` 2; 1 go on from 0 | on 0, 1, 1 | any | on 0, 2, 1 | `A@0` | 0 |
| PR-go-on-past-end | 0 show `A` 1; 1 go on from 5 | on 0, 1, none | any | ended | nothing | 0 |
| PR-past-last | 0 show `A` 1 | on 0, 1, none | any | ended | nothing | 0 |
| PR-never-holds | 0 show `A` 1; 1 go on from 2; 2 go on from 1 | on 0, 1, none | any | ended | nothing | 0 |
| PR-repeat-starts | R: 0 show `A` 1; 1 signal `s`; 2 repeat from 0, 3 times; 3 show `B` 4 | on 0, 1, none | any | on 0, 1, 2 | `s`, `A@0` | 0 |
| PR-repeat-again | R | on 0, 1, 2 | any | on 0, 1, 1 | `s`, `A@0` | 0 |
| PR-repeat-last | R | on 0, 1, 1 | any | on 3, 4, none | `s`, `B@3` | 0 |
| PR-repeat-once | 0 show `A` 1; 1 repeat from 0, 1 time; 2 show `B` 4 | on 0, 1, none | any | on 2, 4, none | `B@2` | 0 |
| PR-repeat-no-hold | 0 show `A` 1; 1 repeat from 1, 65,535 times; 2 show `B` 2 | on 0, 1, none | any | on 2, 2, none | `B@2` | 0 |
| PR-spawn | 0 show `A` 1; 1 spawn `x`; 2 show `B` 2 | on 0, 1, none | any | on 2, 2, none | `x`, `B@2` | 0 |
| PR-own-next | O: 0 show `A` 3; 1 `own`; 2 repeat from 0, 2 times; 3 show `B` 2 | on 0, 1, 1 | on to the next | on 3, 2, none | `B@3` | 1 |
| PR-own-next-opportunity | O | on 0, 1, 1 | on to the next on the next opportunity | before 2, 1, 1 | nothing | 1 |
| PR-own-next-opportunity-resumes | O | the result of PR-own-next-opportunity | any | on 3, 2, none | `B@3` | 0 |
| PR-own-goto | O | on 0, 1, none | on from 3 | on 3, 2, none | `B@3` | 1 |
| PR-own-hold | O | on 0, 1, 1 | a hold of 5; a hold is twice its frames | on 1, 5, 1 | nothing | 1 |
| PR-own-hold-counts | O | on 1, 5, 1 | any | on 1, 4, 1 | nothing | 0 |
| PR-own-stay | O | on 0, 1, 1 | a stay | before 1, 1, 1 | nothing | 1 |
| PR-own-stay-again | O | before 1, 1, 1 | on to the next | on 3, 2, none | `B@3` | 1 |
| PR-own-end | O | on 0, 1, 1 | the end | ended | nothing | 1 |
| PR-hold-by-owner | 0 show `A` 1; 1 show `B` 3 | on 0, 1, none | a hold is twice its frames | on 1, 6, none | `B@1` | 0 |
| PR-before-counts | 0 signal `s`; 1 show `A` 2 | before 1, 3, none | any | before 1, 2, none | nothing | 0 |

Worked by hand:
- **PR-go-on:** the hold 1 runs out; the walk starts after step 0, at step 1, which goes on from 0;
  step 0 shows `A` and holds 2. The go-on keeps the count 1.
- **PR-go-on-past-end, PR-past-last:** the walk reaches step 5, or step 1, past the last: ended.
- **PR-never-holds:** steps 1 and 2 go on from each other for ever: ended, and nothing was handed.
- **R** plays steps 0 to 2 three times in all. **PR-repeat-starts:** after step 0, `s`; the repeat
  finds no count, takes `n` = 3, leaves 2 and goes on from 0, which shows `A`.
  **PR-repeat-again:** `s`; the count 2 is over 1, so it leaves 1 and goes on from 0.
  **PR-repeat-last:** `s`; the count 1: the count none, on to step 3, which shows `B` for 4.
- **PR-repeat-once:** one time in all: the repeat finds no count, takes 1, so goes past it to `B`.
- **PR-repeat-no-hold:** step 1 repeats itself, a stretch that holds nothing, 65,535 times in all:
  it goes on from itself 65,534 times, then past itself to `B`. The walk is long, never endless,
  so it isn't cut.
- **PR-spawn:** after step 0, `x` is asked for, and step 2 shows `B` for 2.
- **O** asks the owner at step 1, inside the stretch from 0 that plays twice.
  **PR-own-next:** on to step 2, the repeat with count 1: the count none, on to `B`.
  **PR-own-next-opportunity:** step 1 finishes. The walk stands before step 2 and leaves
  the repeat count at 1. **PR-own-next-opportunity-resumes:** the next run starts at step 2.
  The repeat then clears its count and step 3 shows `B` for 2.
  **PR-own-goto:** on from 3, past the repeat, with no count: `B`.
  **PR-own-hold:** the script stands on step 1, holding 5 as the owner named it, not 10, with its
  count 1.
  **PR-own-hold-counts:** the hold 5 is over 1: the hold 4, and the owner isn't asked.
  **PR-own-stay:** the script waits before step 1, holding 1, with its count 1.
  **PR-own-stay-again:** the next frame's walk starts at step 1, so the owner is asked again; it
  answers on to the next, and the repeat with count 1 goes on to `B`.
  **PR-own-end:** the script ends at step 1.
- **PR-hold-by-owner:** step 1 shows `B`, whose hold of 3 its owner turns into 6 frames.
- **PR-before-counts:** a start past a leading signal, with a first wait of 3, counts down to 2;
  nothing runs.

What a program shows where its cursor stands, over `O` (no frame runs):

| Case | Cursor | Shows |
| --- | --- | --- |
| PR-showing-show | on 0, 2, none | `A` |
| PR-showing-before | before 0, 1, none | nothing |
| PR-showing-own | on 1, 5, 1 | nothing |

Worked by hand: step 0 is a show of `A`, so a cursor on it shows `A`; a cursor before step 0
stands on no step; step 1 is the family's own step, not a show.

### PatternCells
- kind: mechanic.
- summary: a show changes each of its pattern's cells to what the pattern says, keeping its mark.
- params: none.
- switch: none.
- A pattern cell → the cell at the reaction's cell plus its offset takes the pattern's kind and look,
  and keeps its mark [C-pattern-1x2-air, C-pattern-2x1-regrow]
- A show with replacement looks → use those looks for the cell writes and the draw, with the
  same kinds, marks, written cells and wait [C-pattern-replaced-looks]
- A pattern cell that becomes `BombBlock`, `ShotBlock` or `TouchBlock` → the cell becomes that
  reacting block, whatever it was, so a broken block's own cell comes back as the block its pattern
  names [C-pattern-2x1-regrow, C-pb-by-bomb, C-reveal-crumble-2x1]
- A pattern cell that becomes `StandInAcross` or `StandInDown` → the cell becomes that stand-in,
  reaching as its mark says [C-pattern-2x1-regrow, C-pb-by-bomb]
- checked: oracle (a 1x2 shot block breaking: the harness cases area-norfair:25, 29 and 33);
  constructed (the patterns that put blocks back).

### Regrowing
- kind: quirk.
- summary: a block that grows back takes its kind's whole look, not the look it had, so a hidden
  block shows itself once it has grown back.
- params: none.
- switch: none.
- A `Regrow` step → the cell becomes the reacting kind the reaction remembers, the one it was when
  the reaction started (`BombBlock`, `ShotBlock` or `TouchBlock`, or `BombAir`, `ShotAir` or
  `TouchAir` for one that was air to her), with its
  reaction's whole look [C-regrow-air]
- So a crumble block that showed another picture, or a flipped one, before its start grows back
  showing its reaction's whole look (C-place-highest, C-regrow-air); and the reaction remembers
  what it grows back as until it ends, past its `Regrow` step (C-regrow-air, C-regrow-hold).
- checked: oracle (one crumble block's start, growing back and end: the harness cases r04:110,
  159 and 160).

### RoomStart
- kind: mechanic.
- summary: when a room starts, its placements take places in the room's order: the scroll cells
  keep theirs, the stand-ins leave theirs at once; and its screens take their kinds.
- params: none.
- switch: none.
- Each placement takes a place as any start does (`Places`).
- A scroll cell placed → its cell becomes `TouchAir` (`ReactingAir`) marked `Scroll`, keeping its
  look, and its mark holds no place when she is inside it, whatever it held before; its reaction
  holds its place with its changes [C-room-scroll, C-room-stand-in, C-room-scroll-over-hold]
- A stand-in placed → its cell becomes that stand-in, `StandInAcross` or `StandInDown`, marked with
  its reach, and its place is free
  again at once [C-room-stand-in, C-room-down]
- Another part's placement → it holds its place, as its part says [C-room-others]
- A room whose screens come as a table → all 50 positions take the table's kinds
  [C-room-screens-table, RL-first-table, RL-table-replaces-history].
- A preset room when no playable room has left screen kinds → its own `w × h` screens
  take the preset's kinds, and every following position through the 50th is Closed
  [RL-first-preset, RL-scroll-cell-runs, RL-scroll-cell-held].
- A preset room with preceding screen kinds → its own `w × h` screens take the preset's
  kinds. Each following position through the 50th keeps the kind at the same position
  in the preceding run. Keep the positions in order when the room gets narrower,
  including screens that were within the old room and now lie beyond the new room
  [C-room-screens-preset, C-room-smaller-preset, RL-smaller-preset-open,
  RL-smaller-preset-closed, RL-flashbacks-keep-history, RL-scroll-kept-by-smaller-preset].
- A continuation with saved screen kinds → a subsequent preset start uses the saved run
  as its preceding run. Following in a restored room uses its carried kinds after any
  changes from the current block turn [RL-retained-room-resume, RL-scroll-cell-held].
- checked: constructed (the block vectors and the room-loader screen history vectors).

---

## 4. Scroll cells

### ScrollCells
- kind: mechanic.
- summary: touching a scroll cell changes screens the camera may show, in the same frame.
- params: none.
- switch: none.
- A scroll cell reached by any move or look, or she is inside it at her centre → its reaction is
  touched [C-scroll-move, C-scroll-look, C-scroll-centre]
- She is inside a scroll cell only at her top or her bottom edge → it isn't touched
  [C-scroll-bottom]
- A scroll cell touched → it takes the highest free place until the next run, so a reaction
  started after it in the frame takes the next one down [C-scroll-holds-place, C-scroll-paused]
- A scroll cell touched with every place taken → it isn't touched [C-scroll-full]
- A touched scroll reaction, in the next run that isn't paused → each of its changes sets its
  screen's kind, in the order the changes are listed, and it is no longer touched [C-scroll-move,
  C-scroll-after-pause, C-scroll-list-order, C-scroll-opens-below,
  RL-scroll-cell-runs, RL-scroll-cell-held, RL-scroll-kept-by-smaller-preset].
- So a second touch of a scroll cell before its run leaves it touched, and the run sets its
  screens as for one touch (C-scroll-twice, C-scroll-paused); one touched on every frame she stays
  in it sets screens that already have their kinds, which shows nothing; and of two scroll cells
  touched in one frame whose changes name the same screen, the lower place's change stays
  (C-scroll-order), as the later change stays of a list that names a screen twice
  (C-scroll-list-order).
- A scroll cell is air to her (`ReactingAir`), so she passes through it as she touches it.
- A room never has a scroll cell without a scroll reaction on it: the room's loading refuses such a
  room (R2), so this domain never meets one. Nor does it meet a scroll cell whose mark holds a place
  when she is inside it: the room's start makes a scroll cell's mark hold none (`RoomStart`), so at
  her centre she touches it and holds no other place (C-room-scroll-over-hold).
- checked: oracle (197 scroll touches over 44 rows, as the harness cases show: the Morph Ball
  Room's shaft opening and closing a screen as she climbs and falls, area-brinstar:92 and 391 and
  item-morph-ball:92 and 391; touches every frame, area-brinstar:93 and r02:47; at her centre,
  item-charge-beam:139); constructed (the points, the looks, the full places, the paused run).

---

## 5. Blocks that break

In this section a block's start is its reaction starting (`Places`), with the reaction its mark
names; "the whole look" is that reaction's (§2).

### CrumbleBlocks
- kind: mechanic.
- summary: a crumble block falls away a few frames after she lands on it.
- params: the first wait (the reaction's).
- switch: parameter, the crumble blocks' row of §2: its touches, a move down that breaks one, and
  its hits, which never break one; the reference rules hold the row this entry states
  [C-adj-crumble-side].
- A crumble block reached by a move down → it starts: it becomes `Solid` (`Air` if it was air to
  her) with the whole look, remembering what it was, and its `broken` script waits its first wait
  [C-place-highest, C-crumble-air, C-crumble-2x1]
- A crumble block reached by a move left, right or up, or by a look → it doesn't start
  [C-crumble-side, C-crumble-up, C-crumble-look]
- So a second touch of the same block in the frame meets a plain solid block (C-crumble-twice), and
  a 2x1 block's stand-in, which stands for its first cell, starts the block from either cell.
- checked: oracle (two rows' crumble bridges: the harness cases r04:110 and r06:39); constructed
  (the other ways).

### SpeedBlocks
- kind: mechanic.
- summary: a speed block shatters as she dashes or shinesparks into it, and stops her otherwise.
- params: none.
- switch: parameter, the speed blocks' row of §2: its touches, while she dashes or shinesparks,
  that shatter one, and its hits, which never shatter one; the reference rules hold the row this
  entry states [C-adj-speed-screw].
- A speed block reached while she is dashing or shinesparking, by any way → it starts: it
  becomes `Air` with the whole look, remembering what it was [C-speed-dash, C-speed-spark,
  C-speed-look]
- A speed block reached otherwise → it doesn't start [C-speed-walk, C-speed-screw]
- checked: constructed (no cached row dashes through one).

### BombBlocks
- kind: mechanic.
- summary: a bomb block breaks under a bomb's or a power bomb's blast, or as she dashes,
  shinesparks or screw attacks into it.
- params: none.
- switch: parameter, the bomb blocks' row of §2: its touches, while she dashes, shinesparks or
  screw attacks, that burst one, and its hits, a bomb's blast that breaks one quietly and a power
  bomb's that breaks one; the reference rules hold the row this entry states
  [C-adj-bomb-by-missile].
- A bomb block reached while she is dashing, shinesparking or screw attacking, by any way →
  its `touched` script starts: it becomes `Air` with the whole look, remembering what it was
  [C-bomb-screw, C-bomb-dash, C-bomb-spark]
- A bomb block reached otherwise → it doesn't start [C-bomb-walk, C-bomb-air-walk]
- A bomb's blast reaches a bomb block → its `broken` script starts without its leading `Sound`
  step, if it has one: it becomes `Solid` (`Air` if it was air to her) with the whole look,
  remembering what it was [C-bomb-by-bomb, C-bomb-quiet]
- A power bomb's blast reaches a bomb block → its `broken` script starts from its first step,
  the same way [C-bomb-by-power-bomb]
- A beam, a missile of either kind or the grapple reaches it → it doesn't start
  [C-bomb-by-missile, C-grapple-others]
- So a bomb breaks a bomb block without the sound its `broken` script begins with (the bomb's own
  blast is heard), and her touch breaks it with the `touched` script's sound (C-bomb-by-bomb,
  C-bomb-screw).
- checked: oracle (the harness cases item-reserve-tank:572, a bomb's blast, and
  item-charge-beam:122, a power bomb's; and r03's frames 185, 458, 460 and 461, where the oracle
  saw a shot and her touches meet one and start nothing); constructed (her touches that break
  one, the refusals).

### ShotBlocks
- kind: mechanic.
- summary: a shot block breaks under any of her weapons and under the grapple.
- params: none.
- switch: parameter, the shot blocks' row of §2: its touches, which meet one by its body, and its
  hits, every hit, which breaks one; the reference rules hold the row this entry states
  [C-adj-shot-touch].
- Any weapon or the grapple reaches a shot block → it starts: it becomes `Solid` (`Air` if it
  was air to her), with the whole look if its reaction has one and its own look otherwise, and one
  that grows back remembers what it was [C-shot-regrows, C-shot-blast, C-shot-air, C-shot-grapple]
- So a shot block whose reaction has no whole look keeps its own look as it turns solid, until
  its first show replaces it (C-shot-blast).
- checked: oracle (area-norfair's and the Morph Ball Room's shot blocks: the harness cases
  area-norfair:25 and item-morph-ball:1236); constructed.

### SuperMissileBlocks
- kind: mechanic.
- summary: a super missile breaks a super missile block; a bomb shows it for what it is.
- params: none.
- switch: parameter, the super missile blocks' row of §2: its touches, which meet one by its body,
  and its hits, a super missile that breaks one and a bomb's blast that reveals it; the reference
  rules hold the row this entry states [C-adj-super-by-missile].
- A super missile reaches a super missile block → it starts: it becomes `Solid` (`Air` if it was
  air to her) with the whole look, remembering what it was [C-super-by-super, C-super-regrows]
- A bomb's blast reaches it, a block or air to her → its `revealed` script starts, leaving the cell
  as it is until the script's show [C-super-by-bomb, C-super-air-by-bomb]
- Any other weapon or the grapple reaches it → it doesn't start [C-super-by-missile,
  C-grapple-others]
- checked: oracle (one broken on item-charge-beam's way: the harness case item-charge-beam:53);
  constructed (the bomb, the other
  weapons).

### PowerBombBlocks
- kind: mechanic.
- summary: a power bomb's blast breaks a power bomb block; a bomb shows it for what it is.
- params: none.
- switch: parameter, the power bomb blocks' row of §2: its touches, which meet one by its body,
  and its hits, a power bomb's blast that breaks one and a bomb's blast that reveals it; the
  reference rules hold the row this entry states [C-adj-pb-by-bomb].
- A power bomb's blast reaches a power bomb block → it starts: it becomes `Solid` (`Air` if it was
  air to her) with the whole look, remembering what it was [C-pb-first-wait]
- A bomb's blast reaches it, a block or air to her → its `revealed` script starts, leaving the cell
  as it is until the script's show [C-pb-by-bomb, C-pb-air-by-bomb]
- Any other weapon or the grapple reaches it → it doesn't start [C-pb-by-super,
  C-grapple-others]
- So a super missile or power bomb block that is air to her is a block once its revealed show puts
  it back as a `ShotBlock` (C-super-air-by-bomb, C-pb-air-by-bomb).
- checked: oracle (two power bomb blocks broken by one blast: the harness case r11:120);
  constructed.

### BombsReveal
- kind: mechanic.
- summary: a bomb's blast shows a hidden crumble or speed block for what it is.
- params: none.
- switch: parameter, the hits in two rows of §2, the crumble row and the speed row: a bomb's blast
  reveals the cell where it is a block to her, and no other hit acts; the reference rules hold the
  rows this entry states [C-adj-reveal-power-bomb].
- A bomb's blast reaches a crumble or speed block that is a block to her → its `revealed` script
  starts, leaving the cell as it is until the script's show [C-reveal-crumble, C-reveal-crumble-2x1,
  C-reveal-speed]
- A power bomb's blast, a beam, a missile of either kind or the grapple reaches one, or a bomb
  reaches one that is air to her → its reaction doesn't start [C-reveal-power-bomb,
  C-speed-by-weapons, C-reveal-air, C-reveal-speed-air, C-grapple-others]
- So the revealed script shows the block's whole look as its block for a frame and ends
  (C-reveal-ends): the block is unchanged but for its look.
- checked: constructed; on record with no vector, r11's frames 140 to 158, where the oracle saw a
  power bomb's blast meet crumble blocks ten times and start none.

### AnswersToHerMotion
- kind: mechanic.
- summary: how each reacting cell meets her motion, touch by touch.
- params: none.
- switch: none.
- A touch of a `ReactingAir` cell → `Air` [C-scroll-move, C-crumble-air, C-bomb-air-walk]
- A touch that starts a speed or a bomb block → `Air`; one that starts a crumble block → `Solid`
  [C-speed-dash, C-bomb-screw, C-place-highest]
- A touch of a crumble, speed or bomb block that doesn't start → `Solid` [C-crumble-side,
  C-speed-walk, C-bomb-walk]
- A touch of a shot, super missile or power bomb block, by any way and however she moves, with
  places free or none → `Solid` [C-shot-touch, C-shot-touch-look, C-shot-touch-full]
- A touch of a cell marked `Nothing` or `Other` is answered as `BlocksMarkedNothing` says
  (C-nothing-touch, C-nothing-shot-touch, C-other).
- The answer is for that touch: a later touch in the frame meets the cell as the earlier ones left
  it (C-crumble-twice).
- checked: constructed (her motion's records show the answers only through her moves).

### BlocksMarkedNothing
- kind: quirk.
- summary: a cell marked `Nothing` reacts to nothing, but what would ask a block of its family to
  react still takes a place until the run, and a touch of one passes through; a cell marked
  `Inert` takes none; a cell marked `Other` is its part's, but for the place its mark may hold
  when she is inside it, and for the hits of the row for cells marked `Nothing` met as crumble
  blocks, which govern one met as them (at the reference rows, a blast on a block).
- params: none.
- switch: parameter, the three rows of §2 for the cells marked `Nothing`, one for each family they
  are met as: the touches and the hits that take a place; the crumble row's hits also govern a
  cell marked `Other` met as crumble blocks; the reference rules hold the rows this entry states
  [C-adj-nothing-shot-touch, C-adj-other-crumble-by-beam].
- A touch of a cell marked `Nothing`, met as crumble or bomb blocks, by any way → `Air`, and the
  touch takes the highest free place until this frame's run [C-nothing-touch,
  C-nothing-bomb-touch]
- A touch of one met as shot blocks → it meets her by its body, as a shot block does, and takes no
  place [C-nothing-shot-touch]
- Any weapon or the grapple reaching one met as shot blocks or as bomb blocks (a block or
  reacting air), or a bomb's or a power bomb's blast reaching a block met as crumble blocks, marked
  `Nothing` or `Other` → it takes the highest free place until this frame's run [C-nothing-hit,
  C-nothing-hit-air, C-nothing-blast, C-nothing-grapple, C-other-blast]
- A beam, a missile or the grapple reaching one met as crumble blocks, or any blast reaching
  reacting air met as them → it takes no place [C-nothing-beam-crumble, C-nothing-blast-air,
  C-nothing-grapple]
- She is inside reacting air whose mark holds a place when she is inside it, whatever else the
  mark says → at each point it takes the highest free place until this frame's run
  [C-nothing-inside, C-inside-any-mark, C-other]
- A block whose mark holds a place when she is inside it, with her in it → it takes no place
  [C-nothing-block-holds-none]
- With every place taken → it takes none, and nothing else changes [C-nothing-full,
  C-nothing-inside-full, C-other-blast-full]
- A cell marked `Inert`, touched or hit → it takes no place, and she meets it by its body
  [C-inert]
- A touch or any other hit of a cell marked `Other`, or she inside one whose mark holds no place
  when she is inside it → the touch is answered `Other`, for its part answers it, and the cell and
  the places stay as they were [C-other, C-other-blast]
- So a later start in the same frame takes the place below the one it holds (C-nothing-touch,
  C-nothing-hit, C-other-blast); a power bomb set off in a room with a station or a save station
  holds a place for each of their cells it reaches.
- checked: constructed (no recorded frame meets one; no room of the game holds a place when she
  is inside it, or is marked `Inert`; no harness case shows a blast on a station's or a save
  station's cells, whose place is free again by the frame's end).

### FullPlacesLetHerThrough
- kind: quirk.
- summary: with every place taken, a cell whose row's touches ask it to react lets her through
  when she touches it.
- params: none.
- switch: none.
- A touch of a cell whose row's touches ask it to react (§2), by any way and in any motion, with
  every place taken → `Air`, and nothing starts or takes a place; at the reference rows these
  are the crumble, speed and bomb blocks and the cells marked `Nothing` met as crumble or bomb
  blocks [C-place-full, C-place-full-side, C-place-full-speed, C-place-last,
  C-adj-shot-touch-full]
- So with 40 reactions running (a room full of crumbling bridges and doors), she falls through a
  crumble block or walks through a speed block without breaking it, while a block whose row asks
  nothing of her touches still stops her: at the reference rows a shot, super missile or power
  bomb block (C-shot-touch-full), but a shot block whose row breaks it at a touch lets her
  through (C-adj-shot-touch-full).
- checked: constructed.

---

## 6. What it reports

### WhatTheScreenRedraws
- kind: output.
- summary: the cells a step writes, in order, for the screen.
- params: none.
- switch: none.
- A `Show` or a `Regrow` step → each cell it writes is reported written, in the pattern's order,
  whether or not its look changed [C-run-order, C-pattern-2x1-regrow, C-speed-dash]
- So a start's own change is not reported: the screen shows the block's old look until the first
  show (C-place-two), unless the cell scrolls into view first.
- checked: constructed (the written cells reach the screen through the lines the entries below
  draw).

### What reaches the screen

A `Show` step draws its pattern's lines, in order; a `Regrow` step draws one line, `Across`, of its
one cell with the whole look. Another part's reaction draws its own lines at its place (§1.3).
Which of those lines reach the screen, and when, is the five entries below. The cells change at
once either way (`PatternCells`): a line dropped leaves the screen showing the cell's old look until
the camera brings the cell into view again.

### LinesInView
- kind: mechanic.
- summary: a drawn line keeps only its cells near the screen.
- params: none.
- switch: none.
- The screen's rows are 16 rows from the row the view's top edge lies in (`top`, the first).
- A row's window is 18 columns, from the column just left of the first column that starts at or
  right of the view's left edge (`start`, the first, and `end`, the last).
- A column's window is 17 columns, from the column the view's left edge lies in.
- A line `Across` in a row outside the screen's rows, or whose cells all lie left of `start`, or
  whose first cell lies right of `end` → nothing of it is kept [C-row-below, C-row-above,
  C-row-columns, C-row-left-rounds-up]
- A line `Across` otherwise → its cells within the row's window are kept, with their looks
  [C-row-in-view, C-row-clipped-left, C-row-clipped-right, C-row-clipped-both]
- A line `Down` whose column lies outside the column's window, or whose first cell lies under the
  screen's last row, or whose cells all lie above its first → nothing of it is kept
  [C-column-columns, C-column-under-ends-draw, C-out-of-view-mid-draw]
- A line `Down` otherwise → its cells within the screen's rows are kept [C-column-clipped-below,
  C-column-clipped-above]
- So a row may show a column at each side that the screen shows only in part, or not at all,
  and a column one fewer: at `vx = 256` a row keeps columns 15 to 32 and a column 16 to 32
  (C-row-columns, C-column-columns).
- checked: constructed (the records' draws agree per frame in the harness).

### OutOfViewEndsTheDraw
- kind: quirk.
- summary: a line that isn't drawn ends its step's draw; the step's later lines are dropped.
- params: none.
- switch: none.
- A line of which nothing is kept (`LinesInView`), or which the queue or the buffer refuses
  (`QueueLimits`, `DrawBuffer`) → it and every later line of the same step are dropped, though
  they may be in view [C-out-of-view-ends-draw, C-out-of-view-mid-draw, C-column-under-ends-draw,
  C-queue-ends-draw, C-buffer-full]
- The next step's draw is drawn as its own lines decide [C-out-of-view-ends-draw, C-buffer-full]
- Another part's lines at its place → the same: a dropped line ends the rest of that place's lines,
  and the next place's draw is drawn as its own lines decide [C-others-draw-in-place-order]
- checked: constructed.

### QueueLimits
- kind: quirk.
- summary: when many transfers are already queued for the frame's end, a line is dropped.
- params: `row` = 68, `crossing_row` = 32, `column` = 34 (transfers waiting).
- switch: parameter.
- A kept line `Across` within one of the room's screens (its kept cells all in one span of 16
  columns that starts at a multiple of 16) → drawn only while the transfers waiting are at most
  `row`; it adds 2 [C-queue-row-68, C-queue-row-69, C-queue-ends-draw, C-queue-adjusted-row]
- A kept line `Across` that crosses from one of the room's screens into the next (`first kept
  column mod 16 + kept length > 16`) → drawn only while the transfers waiting are at most `row`
  and at most `crossing_row`; it adds 4 [C-queue-crossing-33, C-queue-crossing-32,
  C-queue-crossing-takes-four, C-queue-crossing-after-clip, C-queue-adjusted-crossing-column,
  C-queue-adjusted-row-before-crossing]
- A kept line `Down` → drawn only while the transfers waiting are at most `column`; it adds 2
  [C-queue-column, C-queue-adjusted-crossing-column]
- The transfers waiting, when a line is weighed → the other parts' transfers before the run, then
  every higher place's transfers in this run, the other parts' included; then, at another part's
  place, the transfers it queues there other than its lines; then the lines drawn before it at its
  own place [C-queue-ends-draw, C-others-draw-in-place-order]
- checked: constructed (the records never come near a limit).

### DrawBuffer
- kind: quirk.
- summary: a frame's draws hold at most 64 blocks; a line that would pass them is dropped.
- params: `buffer_blocks` = 64 (blocks).
- switch: parameter.
- Each frame's run starts with no blocks drawn [C-buffer-per-frame]
- A kept line of `n` cells → drawn only if `n` is at most `buffer_blocks` less the blocks drawn
  before it in this run; it adds `n` [C-buffer-full, C-buffer-adjusted]
- The blocks drawn before a line → the blocks of every higher place's lines in this run, the other
  parts' included, then of the lines drawn before it at its own place [C-buffer-full,
  C-others-draw-in-place-order]
- checked: constructed (the records never come near the limit).

### ShownAtTheFramesEnd
- kind: timing.
- summary: the lines a frame draws reach the screen at the frame's end, in the order drawn.
- params: none.
- switch: none.
- A frame's run draws lines → each reaches the screen at the frame's end with its own looks, in
  the order drawn [C-row-in-view, C-queue-ends-draw, C-others-draw-in-place-order]
- So a frame whose end lags shows its lines at the next end that shows the screen, as it shows
  every part's picture (the borrowed lag).
- checked: oracle (759 cuts of the cached rows with drawn lines waiting show them at the next cut
  with their own looks, 16 of them across a lag: chain-0232-D5A7, boss-kraid-defeated,
  boss-phantoon); constructed.

### Sounds
- kind: output.
- summary: the sounds a script asks for, in order, each with its queue limit.
- params: none (the sounds and limits are the scripts').
- switch: none.
- A `Sound` step → its sound is reported with its queue limit [C-run-sound-then-show,
  C-bomb-screw, C-bomb-by-power-bomb]
- checked: constructed (the audio domain checks the queue).

---

## 7. Order that matters

- A frame's requests are answered one at a time, in the order the frame gives them; then the
  run of every reaction from the highest place down (C-order-as-given, C-order-other,
  C-scroll-holds-place).
- In the game, the order is the order in which the game meets the cells: the cells she is inside,
  her top edge last; the grapple's hits, then her weapons' hits, in their order (C-nothing-grapple);
  the enemies'; her touches, in her motion's order; the enemies' shots. Another part's start comes
  where its asker meets the room: a plant or quicksand she is inside among the cells she is inside,
  a station she touches among her touches (C-order-hit-then-touch).
- Some parts start after the run: the enemies' shots meeting her or her shots, the enemies a power
  bomb's blast meets, and the room's own script. Such a start comes as a request at the head of
  the next frame's list, in the order they started. It takes the place it took in the game, for
  nothing frees a place between the run and that frame's first request.
- A start changes its cell at once, so a later request in the frame meets the changed cell
  (C-crumble-twice).
- Speed and bomb blocks read the boost stage and active pose when each touch happens.
  Ordinary travel can touch before the clip advances. A later pose or aim look reads the
  stage as it stands after that advance. A boost lost before a touch is already gone
  when that touch is answered. `C-speed-look` checks that a look can break a speed block.
- The run comes before the camera's turn, so the camera reads the changed kinds in the same
  turn. A scoped camera sample while the block run is paused reads the kinds already
  there. The run draws against the view the camera left the frame before
  [C-scroll-opens-below, C-scroll-holds-below, RL-scroll-cell-runs, RL-scroll-cell-held].
- The steps draw in the run's order, from the highest place down, each its lines in the pattern's
  order; another part's reaction takes its place in that order: first the transfers it queues
  there other than its lines, then its lines, each weighed as a step's line is (`LinesInView`,
  `OutOfViewEndsTheDraw`, `QueueLimits`, `DrawBuffer`), its kept lines drawn at that place. The
  queue weighs each line after the other parts' transfers before the run and every higher place's
  transfers (`QueueLimits`); the buffer weighs it after every higher place's blocks
  (`DrawBuffer`).

## 8. Out of scope, and who supplies it

- **The other three parts of W2** (Header) and **items** (W3): their reactions take places like
  these; in this spec they hold their place and do nothing else. Which place another part's start
  takes, and how its part frees it, are added to this part's outputs and requests by each part
  that starts reactions: part 2 first, with the doors' caps, then parts 3 and 4, and W3's items.
  Until then nothing here frees another part's place.
- **Her motion:** the touches, their ways, the cells she is inside and their points; how a stand-in
  is followed to the cell it stands for ([samus-movement](../samus/samus-movement.md)'s
  `HerMotionAsksSpans`); what she meets past the room's edge, since every request names a cell of
  the room: the room refuses such a cell, and her frame is refused (samus-movement's
  `TheRoomRefuses`).
- **Her weapons (W1):** which cells of the room a beam, a missile or a blast reaches; how a shot
  block stops a shot (by its body: `Block` stops it, `ReactingAir` doesn't).
- **The grapple beam (S6):** which cells it reaches, and what holds it.
- **The other parts:** their reactions, what she meets inside their cells, and their requests in
  the frame's order.
- **The tile encoder (E2):** where each line drawn lands in the screen's memory, and how its
  transfers are laid out there (the screen's memory holds 32 columns of blocks around the view).
- **The camera (C):** the view, and drawing every cell's look as the view scrolls.
- **The other parts:** the transfers they queue before the run, and at each of their places in
  the run, the lines their reactions draw and the count of any other transfers they queue there.
- **Audio (U1):** the sound queue and its limits.
- **Room loading (R2):** the cells, their marks and looks (the cells other parts' placements write
  when the room starts, a station's or a save station's, included), the placements and their
  order; a room with a scroll cell no scroll placement covers, a reacting cell whose patterns reach
  past its edge, a reacting cell that isn't one mark to every asker, or a mark that names no
  reaction of the room, is refused there.
- **Room loading and the doors (R1, R2):** block opportunities during their respective turns;
whether each door leads to
  another room.
- **Room loading (R2), §9:** resolved terrain geometry. A room whose terrain cell names no shape
  is refused there. See [StandIns](#standins) for room links. A room that places another part's
  placement no part yet takes is the caller's typed Unsupported.
- **Her motion, §9:** the spans of her body she asks about, each named by samus-movement's
  `HerMotionAsksSpans` and handed to this domain unchanged; and a cell this domain reports outside
  the room, which the room refuses, so her frame is refused with that question and the reason
  (samus-movement's `TheRoomRefuses`).
- **The grapple (weapons-projectiles' grapple), §9:** what her motion meets of the cells just after
  the grapple lets her go, which reads the room's kinds another way (every air kind and
  `StandInAcross` air, a slope by its shape, every other kind solid).
- **The elevators (R1):** the signal an elevator takes from a door cell that leads nowhere as she
  meets it.
- **Items (W3):** an item's cell, and what she meets of it.

## 9. The room's cells to her motion

The room's grid gives each cell one kind, its mark and its look (§1). This section states every kind
the grid holds, in player terms, and what her motion meets of each: the answer to her motion's
question "what is in this span of my body" (samus-movement's world), as the room starts and after
every change this domain makes. It also states which cell she meets past the room's edges. Its
vectors are the motion vectors of the vector file.

### 9.1 The room's kinds

Listed alphabetically; the order means nothing. "This domain" says how the entries of §§2 to 7
read the kind: `Block` and `ReactingAir` (§1) each group three of the room's kinds, and a kind
this domain doesn't name is another part's, which this domain keeps as the room gives it.

| Kind | What it is | This domain | Her motion meets it |
| --- | --- | --- | --- |
| `Air` | open air | `Air` | air |
| `AirWithSpikes` | air with spikes in it | another part's (part 3) | air |
| `BombAir` | air her bombs act on | `ReactingAir` | air |
| `BombBlock` | a block her bombs break | `Block` | answered per touch |
| `Door` | a door's cell; its mark names its placed door | another part's (part 2) | `DoorCells` |
| `GrappleBlock` | a block her grapple holds | another part's (part 3) | solid |
| `PlainAir` | a second kind of open air, which nothing in the game tells from `Air` (below) | another part's | air |
| `ShotAir` | air her shots act on | `ReactingAir` | air |
| `ShotBlock` | a block her shots break, a door's cap among them | `Block` | solid |
| `Slope` | a sloped or stepped cell; its geometry gives the depth profile or solid quarters | another part's (samus-movement) | `SlopeCells` |
| `Solid` | a plain solid block | `Solid` | solid |
| `Spikes` | a solid block with spikes | another part's (part 3) | solid |
| `StandInAcross` | a cell that stands for another along the room's rows; its mark is its reach | `StandInAcross` | `StandIns` |
| `StandInDown` | a cell that stands for another along its column; its mark is its reach | `StandInDown` | `StandIns` |
| `TouchAir` | air her touches act on: the scroll cells, the plants, quicksand | `ReactingAir` | air |
| `TouchBlock` | a block her touches act on: the crumble and speed blocks, the stations' cells, the items' cells | `Block` | answered per touch |

A cell's kind is kept exactly: a caller that builds the room's cells and reads them back gets every
kind as it gave it, `PlainAir` included. **`PlainAir`**: no room of the 63 cached rows holds one
(the 48 rooms they enter hold 131,328 cells), so no record shows her meet it; it is air to her by
the rule below, and the gaps record that no observation tells it from `Air`.

### WhatHerMotionMeets
- kind: mechanic.
- summary: each cell meets her motion as its kind says.
- params: none.
- switch: none.
- `Air`, `AirWithSpikes`, `BombAir`, `PlainAir`, `ShotAir` or `TouchAir` → air
  [C-meets-air-kinds]
- `GrappleBlock`, `ShotBlock`, `Solid` or `Spikes` → solid, by any way, whatever its mark
  [C-meets-solid-kinds]
- `BombBlock` or `TouchBlock` → answered per touch: her motion asks this domain at each touch
  (`AnswersToHerMotion`, `BlocksMarkedNothing`, `FullPlacesLetHerThrough`) [C-meets-answered]
- A `TouchBlock` marked `Other` → its part answers it, as `BlocksMarkedNothing` says; an item's
  cell belongs to Items (W3), which receives the touch and the cell [C-meets-answered]
- `Door` → `DoorCells`; `Slope` → `SlopeCells`; `StandInAcross` or `StandInDown` → `StandIns`
  [C-door-leads, C-slope-stepped, C-stand-in-across]
- So she meets a cell as its kind is now: a block a start or a step changed is met as it was
  left, from her motion's next question on.
- checked: oracle (her motion over these kinds on every frame of the replay baseline, where game's
  table answers her motion today; the harness's cases); constructed (every kind).

### DoorCells
- kind: mechanic.
- summary: each active cell of a placed door gives movement and passage the door's contact.
- params: none.
- switch: none.
- A placement owns its footprint in the source room and one exit. Each active cell in that
  footprint in the selected room version names the placement by its room-local key. Door contact
  reads the key. The key is a zero-based `DoorPlace` and can address the 129th entry
  [C-door-wide].
- Room admission lays out the selected version's footprint in the live cells once.
  Checkpoints carry the keyed exits and live cells. Each live door cell gives its own
  placement key [C-door-wide].
- An active cell whose door leads to a doorway → air to movement and that doorway to passage.
  Changing the placement's exit changes the doorway selected from every active cell
  [C-door-leads, C-door-wide].
- For cells reached in order → report each cell's door contact in the same order. Each answer
  gives its doorway, no passage, or no door. A reached cell outside this grid gives no door
  to passage. An unlisted door mark remains a refusal. Passage applies
  [LastDoorWins](world-doors.md#lastdoorwins) to those contacts [C-door-wide].
- An active cell whose door has no passage → solid and no passage. An elevator's signal when
  she meets it is R1's (§8) [C-door-nowhere].
- A cell replaced with solid → solid and no door contact. Other cells of the placement keep
  their exit. Replacing the sealed cell with its door cell makes it active again [C-door-wide].
- A door mark that names no door of the room's list → solid to her motion, wherever it lies in
  a span, and the room doesn't refuse it; its door contact is refused
  [C-door-past-the-list,
  C-door-past-the-list-span].
- Restoring a current-build checkpoint restores the live cells that determine door contact.
  The same subsequent questions and inputs give the same collision and passage at the
  following cuts [C-door-wide].
- checked: oracle (listed doors in the harness's cases); constructed.

### SlopeCells
- kind: mechanic.
- summary: a terrain cell gives movement the geometry resolved for its live placement.
- params: the room's terrain shapes, each either a square of four 8 px quarters or a surface
  with a depth in pixels at each of 16 columns and a walk factor in 1/256ths.
- switch: none.
- Room loading resolves a placed shape and its orientation. An authored shape reference is a
  key in the terrain catalog. Room loading reads it and can resolve the 33rd entry
  [C-terrain-wide].
- A square → four solid or open quarters in upper-left, upper-right, lower-left, lower-right
  order. Mirroring across swaps left and right. Mirroring down swaps upper and lower
  [C-slope-stepped, C-slope-stepped-flipped, C-terrain-wide].
- A surface placed as a floor or ceiling → that face with 16 depths from its open side, in
  left-to-right column order. Mirroring across reverses the depths. Mirroring down exchanges
  floor and ceiling and preserves the depths. The walk factor follows the shape
  [C-slope-floor, C-slope-ceiling, C-slope-across, C-terrain-wide].
- A depth of 17 or more → 17, a column far past the cell. A depth of 16 is an empty column
  [C-slope-deep].
- A cell replaced with new geometry → the next movement query gives that geometry. Restoring
  a current-build checkpoint restores the live geometry and the subsequent movement cuts for
  the same inputs [C-terrain-wide].
- A reference with no catalog entry → room loading refuses it (R2) [C-terrain-missing].
- checked: oracle (listed shapes in the harness's cases); constructed.

### StandIns
- kind: mechanic.
- summary: a stand-in stands for the cell its reach names, counted in the room's reading order.
- params: none.
- switch: none.
- The room's reading order: row by row from the top, each row left to right; a cell's index in it
  is `y × width + x`.
- A `StandInAcross` cell of reach `r`, not 0 → it stands for the cell `r` places on in the reading
  order (onward for `r > 0`, back for `r < 0`), so one at a row's end can stand for a cell of the
  next or the previous row [C-stand-in-across, C-stand-in-across-next-row]
- A `StandInDown` cell of reach `r`, not 0 → it stands for the cell `r` rows down its column (up
  for `r < 0`) [C-stand-in-down]
- A stand-in of reach 0 → it stands for none, and is air to her [C-stand-in-zero]
- A span reads a stand-in whose target is outside the backed cells or cannot be given as a
  `types::GridCell` → the movement answer gives no target
  [C-admission-row-outside, C-admission-row-backed]. Her motion follows each stand-in answer with
  a target until a cell of another kind or a stand-in whose answer gives no target.
- At movement-world construction or restore, the caller checks starting cells that fit
  `types::GridCell` in the room's reading order. For each it reads a one-cell movement span under
  [PastTheEdges](#pasttheedges). Each stand-in answer with a movement cell starts a fresh span at
  that cell. An outside answer, a stand-in without a movement cell or any other kind → end the
  movement check for that origin [C-admission-mixed, C-admission-zero, C-admission-low-chain,
  C-admission-row-256].
- Movement follows a chain that revisits a movement cell → refuse the room at the first starting
  cell whose chain loops, including a starting cell that only leads into the loop. This check
  takes precedence over physical link faults anywhere in the room
  [C-admission-low-loop, C-admission-loop-origin, C-admission-wrapped-loop, C-admission-mixed].
- All movement origins pass → the caller asks `tilemap` to check the stand-ins of the whole
  backed room in its reading order, counting each target as above using its physical room cell.
  A chain that revisits a room cell → physical loop refusal. A link outside the backed cells
  → a distinct physical outside refusal
  [C-admission-physical-loop, C-admission-high-loop, C-admission-row-outside,
  C-admission-down-tall].
- Both checks pass → the links admit the room. A chain may terminate at a room cell in row 256 or
  higher, including a target beyond the movement coordinate range
  [C-admission-zero, C-admission-low-chain, C-admission-row-256, C-admission-row-backed,
  C-admission-across-tall].
- Opening the flashback's room or reopening its cached movement world encounters a link refusal
  → the caller reports its existing layout refusal.
- checked: oracle (stand-in answers in the harness's cases); constructed (link admission,
  including rooms taller than those in the records). Game integration checks opening and cache
  reopening and their layout refusals.

### PastTheEdges
- kind: quirk.
- summary: her motion asks about a span of her body; its cells are found by counting along the
  room's rows from its first cell, so past the room's edges she can meet cells of another row, and
  one the count takes past the room's cells is outside it.
- params: none.
- switch: none.
- Her motion asks about one span at a time: its first cell `(x, y)`, each 0 to 4,095 (a pixel
  position, 0 to 65,535, divided by 16, so a position left of the room or above it counts down
  from 4,095); the way it steps; and its `types::SpanLength`, 1 to 4,096 cells
  [C-admission-row-backed, C-admission-row-outside].
- A room is 1 to 255 cells across; a cell of the room has the count `y × width + x`, row by row
  from the top, each row left to right.
- The span's first cell → the count `((y mod 256) × width + x) mod 32,768` [C-past-right,
  C-past-top-wraps]
- Each next cell → the count before it plus 1 (`Right`), less 1 (`Left`) or plus the width
  (`Down`), mod 32,768: the count goes on from the cell before, and never starts again where
  `x` or `y` passes the edge of its range [C-span-left-edge-right, C-span-left-edge-left,
  C-span-left-past-zero, C-span-top-edge-down, C-span-top-wraps-down]
- A count below `width × height` → she meets the room's cell at that count, `(count mod width,
  count div width)`. The room's answer identifies that cell for `TouchedCells`. One cell past
  the right edge is the next row's first [C-past-right, C-span-past-the-row,
  C-scroll-centre-across-edge], and one left of the room can be a cell far below
  [C-past-left-far, C-scroll-touch-across-wrap].
- A count of `width × height` or more → the cell is outside the room: this domain reports it
  outside, and the room refuses it, so her frame is refused
  ([samus-movement](../samus/samus-movement.md)'s
  `TheRoomRefuses`) [C-past-left, C-past-top, C-past-bottom]
- Outside the room is the one reason the room refuses a cell of a span [C-span-past-the-row,
  C-door-past-the-list-span]
- In a one-column room, the last count of a down span of 4,096 cells starting on row 1 is
  4,096. It reaches row 4,096 if the room backs it, and is outside otherwise. The starting cell
  must still fit `types::GridCell`
  [C-admission-row-backed, C-admission-row-outside].
- So a span above a wide room can count into the room: at width 144, `(0, 4095)` counts
  `255 × 144 = 36,720`, which wraps to 3,952, the cell `(64, 27)` [C-past-top-wraps]; and a
  span leftward from a row's first cell goes on at the row above's last [C-span-left-edge-left].
- checked: constructed (whether a cached frame asks about one is the harness's check).

### DrawsByPlace
- kind: mechanic.
- summary: another part's draw comes with its place, and is drawn at that place in the run's
  order.
- params: none.
- switch: none.
- Another part's draw names a place that holds another part's reaction → it is drawn at that
  place, from the highest place down among this domain's steps (§7), whatever order the frame
  gives them in [C-draws-by-place]
- A draw that names a place holding no other part's reaction, or two draws naming one place →
  the frame is refused: the caller is told, and nothing of the frame changes [C-draws-place-free,
  C-draws-place-own, C-draws-place-twice]
- checked: constructed.

## 10. Open questions

1. The speed blocks, the bomb blocks broken as she dashes or screw attacks into them, the reveals
   that start, the cells marked `Nothing`, the full places, the paused run and the room's start
   have constructed vectors only: no cached row meets them. Chain rows of the 100% route that
   dash through speed blocks, screw attack through bomb blocks and bomb hidden crumble blocks
   would check them against the game's reactions in the harness; they need caching.
2. The drawing entries' limits (`QueueLimits`, `DrawBuffer`) have constructed vectors only: in
   the cached rows at most 4 transfers are queued at a frame's end, and a frame draws at most 13
   blocks. A row that fills the queue (many reactions at once beside an enemy that sends tiles)
   would check them; none is known.
3. `PastTheEdges` and a door's mark past the room's doors have constructed vectors only. A cell
   this domain reports outside the room is refused, and game refuses her frame as typed
   Unsupported ([samus-movement](../samus/samus-movement.md)'s `TheRoomRefuses`). In the recorded
   cases no
   held frame asked about one.
## Source references

- [clean/types/src/program.rs](../../../crates/clean/types/src/program.rs)
  - `TheScriptsRun` (`LONGEST_HOLD`, `MOST_TIMES`)
- [clean/types/src/room_cell.rs](../../../crates/clean/types/src/room_cell.rs)
  - `DoorCells` (`DoorPlace`)
  - `SlopeCells` (`ShapeNumber`, `TerrainGeometry`)
