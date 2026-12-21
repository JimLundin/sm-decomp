# Doors between rooms, part 1, the passage: behaviour spec

What the player sees happen when Samus walks into a door that leads to another room: the room
goes quiet and dark around the HUD, the view slides across into the next room with her carried
along, she lands at the door's mouth, the new room's colours come up, and play goes on with her
moving as she was. Written behaviour first, from the oracle's records over time. Vectors:
[`scenarios/vectors/world-doors.toml`](../../scenarios/vectors/world-doors.toml).

## Header

Mechanisms: render::palette

Mechanism spec: its music requests are rows of the
[music request](audio-music-request.md#the-senders-rows): `sound::MusicRequest`, with the reply
`sound::MusicReply` (`ArrivingMusic`).

Room loader: [the room loader](world-room-loader.md)'s `PassageLoad` row; §1.5's one load is
its turn, and what it loads is the loader's.

**Scope: the first of the domain's pieces.** The plan's R1, doors and elevators between rooms,
is specced in pieces. This piece is the passage from one room to the next by a door: from the
frame after she touches the door until the frame play goes on in the new room. Its doors lead
left, right, up or down. It also states that a door that leads nowhere starts no passage. Later
pieces add the elevators' ride from such a door, the door that takes her into another area, and
the passage's music and sound beyond the requests it makes here.

**What it reads from samus-movement (S1).** The cells her moves and looks reach in a frame of
play, in the order they reach them, each with its way (samus-movement's `TouchedCells`): the
passage reads which of them are door cells and which door wins (`TheTouch`, `LastDoorWins`).
Her position, `P.S` on both axes, as the frame of the touch left it.

**What it reads from the world (our `World` records, AF1).** The live door cells and the exits
of their placements, each a doorway or no passage (§1.3). For a doorway, its
arrival (§1.3): the way she leaves by, the view's place in the next room, and how fast the
passage carries her, if the doorway sets it; whether the doorway's room keeps the items dark;
and the next room, which the room's loading (R2) loads. Whether the room she is in keeps the
items dark (a room's own flag).

**What it reads from the blocks (W2, world-blocks).** [DoorCells](world-blocks.md#doorcells)
gives movement its collision answer and supplies each reached cell's door contact.
`LastDoorWins` chooses among those contacts in reach order.

**What it reads from the camera (CAM).** The camera's position, `P.S`, as the frame of the touch
left it. The passage then sets it (§1.4); the camera doesn't run during the passage.

**What it reads from the escape (B8).** Whether the escape's timer is running (`TheFades`,
`WhatRuns`).

**What it reads from audio (U1).** Whether the sound requests it waits on have all been sent
(`Quieting`), and the music request's reply, `sound::MusicReply`: whether a music request still
waits, and the set and track now current (`Arriving`, `Landing`).

**What it reads from the room's loading (R2).** The room's music, `rooms::doors::RoomMusic`,
which the round adds to this module: the set and track the next room's version names, handed
over with the room built (world-room-loader's `RoomLoadAsksMusic`). The
`rooms::doors::RoomLoadCompletion` also gives the population's pending draws
(world-room-loader's `RoomLoadPlacesActors`).

**What it reads from the platform (T1).** Its turn readiness,
`rooms::doors::PassageWork`, its `rooms::doors::ContentsProgress`, and the
frame's `rooms::doors::PassagePublication`. The recorded timing supplies them
until T1 owns them. The passage owns the counted turns, the waits,
the slide's wait and the forced finished frames (`PassageTime`, `FinishedFrames`).

**What the other domains must carry unchanged across the passage.** Samus's State in
samus-movement, but for her position, which the passage moves (§1.4): her pose, facing, speeds,
momentum, and every timer of hers; she resumes as she was (`SheKeepsHerMotion`). The camera's
State, but for the two quantities the passage sets. The HUD's and progress's State. Each enemy's
State on the frames the enemies don't run (`WhatRuns`).

**Not in this spec** (§4 names who supplies each): loading the next room: its level, tiles,
tilesets, enemies, objects, effects and music (R2, through the one load of §1.5); layer 2's
position over the arrival view (the backgrounds); the tile layers' drawing and their scroll
registers (the video encoder); the colours each domain writes while the screen is dark (the
enemies' and the room's, R2 and C1); what each running domain does on the frames it runs; which
sound she makes at the door and at the end (samus-appearance); the save station's mark of its
last use, cleared on leaving (P2).

**Notation.** A quantity written `P.S` is a pixel part and a subpixel part, each 16 bits, in hex,
as in samus-movement: `0.C800` is 0.78125 px. x grows rightward, y grows downward. A room is a
grid of screens, each 256 px square. A **frame** is a video frame; a **frame of work** is one
pass of the game's work. Its passage turn may be ready before publication (`PassageTime`). A **finished frame** is one whose
picture, sprites and colours are sent to the screen, whose pad is read and whose frame counts
step; a frame the work overruns is not one (`FinishedFrames`). A colour is 15 bits, three
channels of 5 bits: red in bits 0 to 4, green 5 to 9, blue 10 to 14.

---

## 1. What the player can tell

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| the phase | `Phase` (below), with its data | what the screen shows and how long until play goes on | every entry |
| the door she goes through | `Door`: its doorway (`DoorwayId`, our id) and whether the items are kept dark (`bool`: the room she leaves or the doorway's room keeps them dark); held from the frame of the touch until play goes on | which room is built, and whether the HUD's icons and the front layer go dark | `Squaring` (through the arrival the caller supplies for the held door's doorway, §1.3), `Building`, `TheFades`, `FinishedFrames`, `WhatRuns` |
| the doorway's arrival | `Arrival` (§1.3), held from the frame it is taken | where the view and she land | `Squaring`, `SettingOff`, `Sliding`, `Carrying`, `WhereSheLands` |
| the slide's frames | count, 0 to the slide's length | where the view is in the slide | `Sliding`, `Carrying`, `Arriving` |

**Phases**, listed alphabetically (the order means nothing; `PassageTime` gives the course):
- `Arriving { placed, n }`: she is placed in the next room and the view slides in; `placed`
  once she is; `n` from 0 to 2, the frames of work since the view set off, 2 once the work waits
  for the slide's end.
- `BeforeTheSlide(n)`, `n` from 0 to 2, the frames of work since the view was squared: the dark
  screen before the view sets off.
- `Brightening(t)`, `t` from 0 to 14: the new room's colours coming up; play goes on after it.
- `Darkening(t)`, `t` from 0 to 14: the room's colours going dark.
- `Landing(n)`, `n` from 0 to 1, the frames of work since the slide ended.
- `Music { started }`: the dark new room waiting for its track; `started` once the track has
  started.
- `Quieting { asked }`: the room falling silent; `asked` once the silence is asked for.
- `Squaring`: in the dark, the doorway's arrival taken and the view moved onto a screen's edge.

### 1.2 What it remembers: state a caller can hold

The phase with its data, the door she goes through, the arrival once taken and the slide's
frames. The arrival includes its optional authored position. Restoring before placement
retains that position. Restoring after placement retains the placed flag and continues the
carry from the restored movement position. Her position, the camera's, the screen's colours
and the colours they head for belong to their domains; the passage reads and sets them (§1.3,
§1.4). This is state the engine carries from frame to frame, saves and restores, so a caller
can build a passage in any phase this spec allows and read it back: a vector's `before` builds
it and its `after` reads it.

The passage also keeps the furthest contents opportunity reached. It starts before the
room set and keeps that progress in the live passage checkpoint. Named-field passage data
with the progress omitted also starts before the room set. The passage carries the
population's pending draw count with this progress until it first reports `Population`.
Named-field passage data with the count omitted restores with zero pending draws
and leaves the supplied shared sequence as it stands. That sequence already
includes any placement draws committed by the earlier loader
[RL-population-legacy-ready](../../scenarios/vectors/world-room-loader.toml).

### 1.3 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| the cells she reached | in a frame of play, the cells her moves and looks reach, in the order they reach them, each a cell `(x, y)` of the room with its way, `Down`, `Left`, `Look`, `Right` or `Up` (samus-movement's `TouchedCells`). A cell that stands for another comes as the cell it stands for | `TheTouch`, `LastDoorWins` |
| the room's door cells | each cell `(x, y)` of the room that is a door as the room's cells stand this frame, with where it leads: `Doorway`, with the doorway (`DoorwayId`) and whether the doorway's room keeps the items dark (`bool`); or `Nowhere` (as an elevator's does). A cell is at most one door; a cell not listed is no door. The room's content gives them; a cell made something else since, such as one a room's setup seals solid (world-shaft-entry's `ShaftDoorSeals`), is no door | `TheTouch`, `LastDoorWins` |
| the room she is in keeps the items dark | `bool` (the room's content) | `TheTouch` |
| the arrival | the held door's doorway's `Arrival`: the way she leaves, `Way` (`Down`, `Left`, `Right`, `Up`, listed alphabetically), the way the view and she move; the view's place in the next room, x and y in px, each a whole number of screens; her speed in the slide, `P.S` per frame, or none. Authored content can supply `spawn: Option<Position>`, her full x and y in the destination room in `P.S` pixels. Cartridge doorways give no authored position | `Squaring`, `WhereSheLands` |
| her position | x, y: `P.S` (samus-movement), as the frame before left it | `WhereSheLands`, `Carrying` |
| the camera | x, y: `P.S` (the camera), as the frame before left it | `Squaring`, `SettingOff` |
| the screen's colours | 256 colours as they stand (the palettes), each frame of the fade | `TheFades` |
| the new room's colours | 256 colours: what the room's loading set the screen to head for (R2) | `TheFades` |
| the HUD's colours | which of the 256 are the HUD's (content, `TheFades`): those always lit, the icon colours, and the escape timer's four | `TheFades` |
| the escape's timer running | `bool` (B8) | `TheFades`, `WhatRuns` |
| the sounds sent | `bool`: every sound request so far has been sent (U1) | `Quieting` |
| the music's reply | `sound::MusicReply`, as this frame of work finds it (U1): whether a request still waits; the current set (`sound::MusicSet`, or none); the current track (`sound::MusicHeard`). The music is ready when no request waits | `Arriving`, `Landing` |
| the room's music | `rooms::doors::RoomMusic`, the next room's, from its load on: its set (`sound::MusicSet`, or none) and its track (`sound::MusicHeard`, or none) (R2's `RoomLoadAsksMusic`) | `Arriving`, `Landing` |
| the population's placement requests | `sound::MusicRequest` in population order, given by the completed room load | `ArrivingMusic` |
| the passage turn ready | `rooms::doors::PassageWork`: `Pending` or `Ready` for a turn's completed changes, once per turn (borrowed timing until T1) | `PassageTime`, `Arriving` |
| contents progress | `rooms::doors::ContentsProgress`: before the room set, the room set reached, or population placement reached (borrowed timing until T1) | `Arriving` |
| frame publication | `rooms::doors::PassagePublication`: whether this frame publishes the prepared picture, reads the pad and counts outside the slide's forced frames (borrowed timing until T1) | `FinishedFrames` |

### 1.4 What it reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| contents opportunities | ordered `rooms::doors::ContentsOpportunity` values for newly reached room set and population placement | `ArrivingMusic` and `RoomLoadPlacesActors` |
| population draws due | the `u16` count of whole draws from `actors::PopulationReply::draws` (world-room-loader's `RoomLoadPlacesActors` bounds), reported once at `Population` | Play room work, which carries the resulting `shared_random::RandomSequence` |
| passing | `bool`: from the frame after the touch to the last frame of `Brightening`; while it holds, her motion, the camera, the blocks' run (world-blocks' `TheScriptsRun` is paused), the HUD and play time don't run | every domain; output |
| what runs | per frame of work: the enemies, their projectiles, the animated tiles, what is drawn, the escape's timer drawn, each a `bool` (`WhatRuns`) | C1, R4, samus-appearance, B8 |
| a finished frame | `bool`, per frame (`FinishedFrames`) | the Tick |
| the frame count restarts | `bool`, per frame: the HUD's frame count is 0 before this frame counts (`FinishedFrames`) | H2 |
| the slide's screen | on the frames that restart the count: what is shown below the HUD, `FrontAndSprites` or `Sprites` (`FinishedFrames`) | the video encoder (E2) |
| her position | x, y: `P.S`, set by `WhereSheLands` and `Carrying` | samus-movement; output |
| the camera | x, y: the pixel parts, set by `Squaring`, `SettingOff` and `Sliding`; the subpixel parts are kept | the camera; output |
| where the camera last saw her | x, y: the pixel parts, set to hers at each placement and slide step; the subpixel parts are kept | the camera (`Remembering`) |
| layer 2 | moved by the slide's steps with the view (`Sliding`) | the backgrounds; output |
| the prepared colours | 256 colours from a ready fade turn, or her visor's (`Arriving`), carried until frame publication | the palettes and display |
| the colours it heads for | 256: the dark colours, set on the first frame of work | the palettes; output |
| the next room's load | `load`, the held door's doorway (`DoorwayId`), once, on its frame of work (§1.5, `Building`); none on every other frame | R2 |
| the old room's line effects end | `bool`, on the frame of work that takes the arrival (`Squaring`) | world-shaft-entry's `ShaftViewEnds` |
| the room's sound requests | the silence on the first frame of work; sounds held off from then until play goes on, and let through when it does | U1 |
| the next room's music | ordered `sound::MusicRequest` values from the room, then its population, as the contents reaches each opportunity (`ArrivingMusic`); the room's track request when the music is ready (`Landing`) | U1 |
| her sound requests | `AtTheDoor` on the first frame of work, `SpinAgain` on the last (`Quieting`, `TheFades`) | samus-appearance |
| the mini-map on | `true` on the first frame of work (H2's input `the mini-map turned on`) | H2 |

### 1.5 The room's load

The passage asks the room's loading (R2) for the next room once, on the frame of work before the
view sets off: the report's `load`, the held door's doorway (`Building`). R2 makes the
next room whole on that frame (world-room-loader's `PassageLoad`), so everything the passage
does after it, and every frame the screen shows from the slide on, is of the next room. The
passage owns when; R2 owns what the room holds.

Only the step that asks for the load can take its completion. The completion gives the
passage the new population's placement requests and begins its contents before RoomSet
[building-placement-music, prepare]. The passage carries those requests from the
load through set-off and placement to the contents work [placed-music-from-load].

What else the passage asks of others on its frames is its own output, not a load: the old room's
line effects end as it takes the arrival (`Squaring`); the next room's set and then its
population's requests are published as their contents opportunities are reached
(`ArrivingMusic`); the track is requested once the music is ready (`Landing`); the animated
tiles run once and the blocks' run runs once
(`WhatRuns`).

---

## 2. The course of a passage

### TheTouch
- kind: mechanic.
- summary: reaching a door to a doorway starts the passage on the next frame, through that
  doorway; a door that leads nowhere starts none.
- params: none.
- switch: Fixed.
- A frame of play in which she reaches a door cell that leads to a doorway → that frame plays
  out as usual, and the passage is in `Quieting { asked: false }` for the next, holding the door
  she goes through: its doorway, the one `LastDoorWins` names [touch, touch-recorded-left,
  touch-recorded-right, touch-recorded-left-low, touch-recorded-morphed, touch-same-doorway]
- A cell a look reaches counts as one a move reaches [touch-look]
- The door holds the items dark when the room she is in keeps them dark, or the doorway's room
  does; otherwise not [touch-dark-here, touch-dark-there, touch]
- Reaching any active cell of a placed door selects its one exit, as world-blocks'
  [DoorCells](world-blocks.md#doorcells) states. The destination's arrival gives the direction
  of travel [touch-authored-active, touch-authored-active-2, touch-authored-active-3, slide-up].
- A frame of play in which every door cell she reaches leads nowhere → it starts no passage
  [touch-nowhere]
- Reaching a sealed cell gives no door contact [touch-authored-sealed].
- A cell that stands for a door cell, reached → it is a reach of that door: her motion follows a
  stand-in to the cell it stands for, and reports that cell [touch-stand-in]
- A frame of play in which she reaches no door cell → nothing [touch-no-door, touch-none]
- A touch while passing → nothing: nothing she touches is read while play doesn't run
  [touch-passing]
- The door is held until play goes on, and let go as it does [bright-end]
- So whether her move goes on into a door cell is world-blocks' answer, not this entry's: a door
  to a doorway lets her into it, a door that leads nowhere stops her.
- checked: oracle (18 touches over 18 cached rows: in each, the door cells beside her are one
  door's column, all with one door entry, and the door the record takes is that entry; R19 to
  R22 are four of them); constructed (the look, two doors in a frame, the doors that lead
  nowhere, the items kept dark). The touch shows only in the record after it, so the harness
  can't compare it as matched.

### LastDoorWins
- kind: quirk.
- summary: of the doors to doorways she reaches in one frame, the last she reaches names the
  doorway.
- params: none.
- switch: Fixed.
- A frame of play in which she reaches door cells to more than one doorway → the door she goes
  through is the doorway of the last such cell in the order she reaches them
  [touch-two-doors, touch-two-doors-reversed]
- The door holds the items dark by the winning doorway's room, not the others'
  [touch-two-doors-dark-loser, touch-two-doors-dark-winner]
- A door cell that leads nowhere, reached after one to a doorway → the earlier doorway's door
  stands [touch-nowhere-after]
- So the order is the order of her reach, not the cells' order in the room: the same two cells
  reached the other way round give the other doorway (touch-two-doors against
  touch-two-doors-reversed).
- So within one move the cells of her leading edge come top row first across and in the frame's
  column order down (samus-movement's `TouchedCells`), so of a door to one doorway above a door to
  another, a move across goes through the lower.
- checked: constructed. No cached row reaches two doors' cells in one frame: each of the 18
  touches reaches one door's column.

### PassageTime
- kind: timing.
- summary: advance each passage turn once when its changes are ready. The slide runs
  every frame while a turn or its picture is pending.
- params: none.
- switch: Fixed.
- A frame without a ready passage turn → hold the phase, its data and prepared colours.
  Only the placing and slide can advance [work-pending, dark-interrupted-pending,
  dark-interrupted-publish, place-pending, work-pending-slide]
- A ready passage turn → run its current phase's entry once. Keep its phase and complete
  prepared colours for following frames, including when publication is still pending
  [silence-sent, dark-step, dark-interrupted-ready, prepare, building, settle]
- `Arriving`, `n` 2 → finish the turn when the slide ends (`Arriving`)
  [slide-left, slide-end]
- The Ceres return fade reaches a ready turn on some interrupted frames. For phases
  without a separate timing observation, readiness follows frame publication. The caller
  carries the pending publication across cuts and supplies readiness once per turn.
  The slide wait still uses its own condition.
- The course, in frames of work:

Cells: phase, frames of work, next phase

| Phase | Frames of work | Next |
| --- | --- | --- |
| `Quieting` | 1, then until the sounds are sent | `Darkening(0)` |
| `Darkening(t)` | `d + 3`, 15: `t` 0 to 14 | `Squaring` |
| `Squaring` | 1 to take the arrival, then 1 per px the view moves, then 1 | `BeforeTheSlide(0)` |
| `BeforeTheSlide(n)` | 3: `n` 0 to 2 | `Arriving` |
| `Arriving` | 2: `n` 0 to 1, then the wait for the slide's end | `Landing(0)` |
| `Landing(n)` | 2: `n` 0 to 1 | `Music { started: false }` |
| `Music { started }` | until the music is ready, then 1 | `Brightening(0)` |
| `Brightening(t)` | `d + 3`, 15: `t` 0 to 14 | play |

- So with every frame of work done in its frame, she lands 65 frames after the view sets off
  for a slide left or right, and the rest of the course is 37 frames of work, plus the waits,
  each at least one: the sounds, the squaring and the music.
- The work is slow on record: in the cached rows each fade takes 37 to 45 frames, the room's
  building 7 to 18, the next frame of work 21 to 51, and the whole passage 161 to 226 frames, of
  which the slide is 64. `Arriving`'s second frame of work always ended before the slide did.
- checked: oracle (18 cached passages and the interrupted Ceres return fade); constructed.

### FinishedFrames
- kind: timing.
- summary: from the slide's own first step until she steps clear, every frame is a finished
  frame, whatever the work, and the HUD's frame count starts again at each.
- params: none.
- switch: Fixed.
- A frame of `Arriving` once she is placed, of `Landing` or of `Music` → a finished frame, whether
  the passage turn is ready or pending. The HUD's count is 1 after the frame. Below the
  HUD the screen shows the front layer and the sprites, or only the sprites when the door keeps
  the items dark [slide-right, work-pending-slide, forced-wait, clear-right, slide-dark-items]
- Any other frame of the passage → a finished frame only on frame publication. Publication
  can follow a turn whose phase and prepared colours already advanced. The count stays
  on a ready turn with publication pending [place-pending, work-pending, bright-pending,
  dark-step, dark-interrupted-ready, dark-interrupted-publish]
- So the first such frame is the one after she is placed (the slide's first step that the view
  takes on its own), and the last the one she steps clear in; the next, the fade in's first,
  counts on from 1.
- checked: oracle (the finished frames and the HUD's frame count at every frame of the 18 cached
  passages and the interrupted Ceres return fade); constructed.

### Quieting
- kind: mechanic.
- summary: the room falls silent before the screen darkens.
- params: none.
- switch: Fixed.
- `Quieting { asked: false }` → the silence is asked for, sounds are held off until play goes on,
  her sound at the door is asked for (`AtTheDoor`), the mini-map is turned on; `Quieting {
  asked: true }` [leaving]
- `Quieting { asked: true }`, the sounds sent → `Darkening(0)` [silence-sent]
- `Quieting { asked: true }`, sounds still to send → it stays [silence-waits]
- Which sound she makes at the door is samus-appearance's: the passage only asks.
- checked: oracle (the silence, the held sounds, her sound at the door and the mini-map at each
  cached passage; the sound waits of the cached rows: 1 to 4 frames of work); constructed.

### TheFades
- kind: mechanic.
- summary: the room's colours go to black but for the HUD's, and the new room's come up the same
  way; play goes on when they are up.
- params: the fade's steps, `Fading`'s.
- switch: Fixed.
- `Quieting { asked: false }` → the dark colours: each colour black, but the HUD's always-lit
  colours, which keep their colour [leaving, dark-items]
- `Quieting { asked: false }`, and the door doesn't keep the items dark → the icon colours keep
  theirs too, and so do the escape timer's four while it runs [leaving, dark-timer]
- `Quieting { asked: false }`, the door keeps the items dark → the icon colours and the
  timer's darken as well [dark-items, dark-timer-dark]
- A ready `Darkening(t)` turn → prepare every colour by `Fading`'s step `t`.
  Advance to `Darkening(t + 1)`, or `Squaring` after `t` = `d + 2`. The prepared
  colours reach the display when the frame publishes [dark-step, dark-first, dark-last,
  dark-end, dark-interrupted-ready, dark-interrupted-publish]
- `Brightening(t)` → every colour steps toward the new room's colours by `Fading`'s step `t`;
  `Brightening(t + 1)` [bright-step, bright-first]
- `Brightening(t)`, `t` = `d + 2` → play goes on: passing ends, sounds are let through again,
  and her spin's sound is asked for again (`SpinAgain`; whether she makes one is
  samus-appearance's) [bright-end]
- Which colours are the HUD's is the HUD's content, imported with it, in three groups: those
  always lit (the mini-map and the text), the icon colours (the icons and the empty tanks), and
  the escape timer's four; the vectors name invented ones.
- checked: oracle (the 256 colours at every frame of work of the cached fades, the HUD's kept
  through every fade out; the sounds let through and her spin's sound at each cached end);
  constructed.

### Fading
- kind: mechanic.
- summary: each colour of a fade moves to its goal in even steps, each channel on its own.
- params: the steps, `d` = 12.
- switch: **Parameter**, the steps (params).
- A step with `t` 0 → no colour changes [dark-first]
- A step with `t` from 1 to `d` → each channel `c` of a colour not yet at its goal `g` becomes
  `c + q`, where `q = ⌊|g − c| × 256 / (d + 1 − t)⌋`, negated if `g < c`, and the sum
  `c × 256 + q` is taken `mod 2^16` and its high byte kept (`⌊(c × 256 + q) / 256⌋`, which
  rounds down) [dark-step, bright-step, fade-half, steps-adjusted]
- A step with `t` = `d + 1` → each colour is its goal [dark-last, steps-adjusted-last]
- A step with `t` = `d + 2` → no colour changes; the fade ends [dark-end, bright-end,
  steps-adjusted-end, bright-steps-adjusted-end]
- A colour already at its goal → it stays [dark-step]
- So a fade takes `d + 3` frames of work, 15, and a colour reaches its goal at the `d + 1`-th, 13th
  (the phases' `t` 0 to 14 are for `d` = 12; with another `d`, `t` runs 0 to `d + 2`).
- checked: oracle (every colour of the cached fades); constructed (the adjusted steps).

### Squaring
- kind: mechanic.
- summary: in the dark, the doorway's arrival is taken, then the view creeps to the nearest edge
  of a screen across the way she leaves.
- params: none.
- switch: Fixed.
- `Squaring`, the arrival not yet taken → the held door's doorway's arrival is taken and held;
  the old room's line effects end [reading]
- `Squaring`, the way `Left` or `Right`: the view's y on a screen's edge (`y mod 256` = 0) →
  `BeforeTheSlide(0)`, the view stays [square-done, touch-passing]
- `Squaring`, the way `Left` or `Right`, `y mod 256` 128 or more → y + 1, it stays
  [square-down]
- `Squaring`, the way `Left` or `Right`, `y mod 256` from 1 to 127 → y − 1, it stays
  [square-up, timer-drawn]
- `Squaring`, the way `Up` or `Down` → the same, on x [square-x]
- checked: oracle (18 squarings in the cached rows, one of 14 px); constructed.

### Building
- kind: mechanic.
- summary: the view sets off on the third frame of work after the squaring, and the next room
  is asked for, whole, on the second.
- params: none.
- switch: Fixed.
- `BeforeTheSlide(0)`, the way `Up` → the slide's still frame 0 is made (the top row it shows is
  the video encoder's, E2); `BeforeTheSlide(1)` [prepare-up]
- `BeforeTheSlide(0)`, another way → a frame of work that does nothing; `BeforeTheSlide(1)`
  [prepare]
- `BeforeTheSlide(1)` → the next room is asked for (`load`), through the held door's
  doorway, and is whole from this frame on: the slide shows it, and her placing, the blocks' run,
  the animated tiles and the fade in read it; `BeforeTheSlide(2)` [building]
- `BeforeTheSlide(2)` → the view sets off (`SettingOff`) [set-off-right]
- checked: oracle (18 buildings in the cached rows, each one frame of work, 7 to 18 frames);
  constructed. The original builds the room over three frames of work (this one and `Arriving`'s
  first two); intermediate cuts are covered in the room loader's gap notes.

### SettingOff
- kind: mechanic.
- summary: the view is put one screen back from its arrival, along the way she leaves, and makes
  the slide's first step.
- params: the slide's, `Sliding`'s.
- switch: Fixed.
- `BeforeTheSlide(2)`, the way `Right` → the camera is the arrival, its x less 256 [set-off-right]
- `BeforeTheSlide(2)`, the way `Left` → the arrival, its x plus 256 [set-off-left]
- `BeforeTheSlide(2)`, the way `Down` → the arrival, its y less 224 [set-off-down]
- `BeforeTheSlide(2)`, the way `Up` → the arrival, its y plus 255, and the arrival's y is taken
  as 32 px lower from then on [set-off-up]
- Then, in the same frame, a slide frame (`Sliding`), and `Arriving { placed: false, n: 0 }`
  [set-off-right, set-off-left, set-off-down, set-off-up]
- For `Up`, the slide's frame 0 was made in `BeforeTheSlide(0)`, so this one is its frame 1
  [prepare-up, set-off-up]
- checked: oracle (the ways `Left` and `Right`, every cached passage); original only (`Up` and
  `Down`: no cached row passes a door up or down); constructed.

### Sliding
- kind: mechanic.
- summary: the view slides across into the next room by a fixed step every frame, whatever the
  game's work, and stops on its arrival.
- params: the step, `s` = 4 px; the slide's length, `n` = 64 frames left or right, 57 up or down.
- switch: **Parameter**, the step and the lengths (params).
- A slide frame, the way `Left` or `Right` → the slide's frames + 1; the view's x moves `s` px
  the way she leaves (layer 2 with it); she is carried (`Carrying`) [slide-right, slide-left,
  slide-adjusted]
- A slide frame, the way `Down`, the slide's frames 0 → only + 1: no move [slide-down-first]
- A slide frame, the way `Down` or `Up`, the slide's frames 1 or more → + 1; the view's y moves
  `s` px the way she leaves (layer 2 with it); she is carried [slide-down, slide-up,
  carry-adjusted-up]
- The slide's frames reaching `n` → the camera is the arrival, wherever the steps left it: the
  slide has ended [slide-end, slide-up-end, slide-adjusted-end, slide-adjusted-down-end,
  slide-adjusted-up-end, slide-adjusted-left-end]
- `SettingOff`'s slide frame is the slide's first (for `Up`, its second); the next runs on the
  frame after the one she is placed in, and the rest one each frame, at the frame's start,
  every frame, until it ends [slide-right, work-pending-slide, place-right]
- So left or right, 64 steps of 4 px bring the view the 256 px back onto the arrival; down, 56
  of them the 224; up, 56 of them leave it 31 px below the arrival, and the end puts it on the
  arrival taken 32 px lower (slide-up-end).
- checked: oracle (every frame of the 17 cached slides); original only (`Up`, `Down`);
  constructed (the adjusted step and lengths).

### Carrying
- kind: mechanic.
- summary: she is carried along with the slide at the doorway's speed, or the passage's own.
- params: the speeds when the doorway gives none: `0.C800` px a frame left or right, `1.8000` up
  or down.
- switch: **Parameter**, the two speeds (params).
- A slide frame that moves the view → her position along the way she leaves moves by the speed,
  `P.S` with the subpixel's carry, the way she leaves; where the camera last saw her becomes her
  pixel parts [slide-right, slide-left, slide-down, slide-up, carry-adjusted]
- The arrival with a speed → that speed [carry-own]
- The arrival with none → the passage's own speed for the way [carry-adjusted,
  carry-adjusted-down, carry-adjusted-up, slide-adjusted-left-end, slide-right]
- So she travels `64 × 0.C800` = 50 px left or right, and `56 × 1.8000` = 84 px up or down,
  over the slide.
- checked: oracle (every frame of the 17 cached slides, all at `0.C800`); original only (up,
  down, a doorway's own speed); constructed.

### Arriving
- kind: mechanic.
- summary: she is placed in the next room as the slide begins; two frames of work follow, the
  second offering the room set and population placement; she lands on the frame the slide ends.
- params: none.
- switch: Fixed.
- The cut after `SettingOff` first begins in `Arriving` with `placed` false. Its turn ready
  or pending → she is placed (`WhereSheLands`) and `placed` becomes true. This cut does
  not advance the slide [place-right, place-pending, C-authored-place-left, C-authored-place-up].
- `Arriving`, `n` 0, its turn ready → `n` 1 [place-right]
- `Arriving`, `n` 1, `PassageWork::Pending` → hold `n` 1. Report each newly
  reached `ContentsProgress` opportunity once, the room set before population
  placement. Placement can be reached on a pending cut. A repeated or earlier
  progress report keeps the held progress and gives no new opportunity. Restoring after
  the room set keeps placement pending
  [contents-set, contents-placement, contents-repeat, contents-regression].
- `Arriving`, `n` 1, `PassageWork::Ready` → the contents work has completed, so
  Population has already been reached or is reached on this cut. Report any
  remaining contents opportunities in order, then advance to `n` 2. An authored
  `Ready` with no earlier progress supplies both opportunities on that cut
  [contents-ready, contents-ready-after-placement, loading-waits, music-set-same,
  music-set-none].
- The room music reads `RoomSet`. Pending placement music reads `Population`
  (`ArrivingMusic`), as does the population's pending draw count
  ([RoomLoadPlacesActors](world-room-loader.md#roomloadplacesactors)).
- Other passage work reports no contents opportunity [contents-other-work].
- The population placement opportunity is in `Arriving` with `n` 1. Give the loader
  the positive count of work starts after the load's `BeforeTheSlide(1)` through this
  opportunity: `BeforeTheSlide(2)`, `Arriving` with `n` 0, and `Arriving` with `n` 1.
  A held cut of any of those work frames adds no start. Derive the count from the
  passage's own phases and limits, using the loader's units (`RoomLoadPlacesActors`).
- `Arriving`, `n` 2, the slide not yet ended → it stays [slide-left]
- `Arriving`, `n` 2, the slide ended this frame → the blocks' run runs once
  (`WhatRuns`); her visor's colour becomes `(0, 31, 14)` (red, green, blue) at once;
  `Landing(0)` [loading-done, slide-end, slide-adjusted-end]
- checked: oracle (17 arrivals in the cached rows); constructed.

### WhereSheLands
- kind: mechanic.
- summary: she takes the destination doorway's authored position when provided. Otherwise
  she starts at the same screen-relative position in the next room. After the slide she
  settles across and steps clear of the screen's edge columns or row.
- params: none.
- switch: Fixed.
- First cut of `Arriving`, the arrival gives a position → set her position to that x and y,
  including both fractions. The camera last saw her at the new pixel parts. The camera keeps
  its own position [C-authored-place-left, C-authored-place-up, C-authored-place-fractions].
- First cut of `Arriving`, the arrival gives no position → on each axis add her old pixel
  part `mod 256` to the camera's pixel part. Keep her old subpixel parts. The camera last
  saw her at the new pixel parts [place-right, place-left, place-pending].
- On the following cut, the authored position has already been applied. The slide carries
  her from her current position [C-authored-carry-up].
- `Landing(0)`, the way `Right` → her x's pixel part `x | 7` [land-right]
- `Landing(0)`, the way `Left` → `x & ~7`, the 16-bit pixel part [land-left]
- `Landing(0)`, the way `Up` or `Down` → she stays [land-down]
- Where the camera last saw her stays as the slide left it [land-right]
- `Music { started: true }`, her x's pixel part with `x mod 256` from 16 to 31 →
  `((x | 15) + 8)`, the middle of the next 16 px column rightward [clear-right]
- `Music { started: true }`, `x mod 256` from 224 to 239 → `(x & ~15) − 8`, the middle of the
  next column leftward [clear-left]
- `Music { started: true }`, `y mod 256` from 16 to 31 → `((y | 15) + 8)`, the middle of the row
  below [clear-down]
- Any other x or y → it stays: a screen's second-last row is never stepped from [clear-none,
  clear-bottom]
- Where the camera last saw her stays [clear-right]
- checked: oracle (17 placings and landings: one steps left); original only (the ways up and
  down); constructed.

### Landing
- kind: mechanic.
- summary: she settles across on the first frame of work after the slide and the animated tiles
  run once on the second; the first frame of work after those two that finds the music ready
  asks for the next room's track, if it names one (`ArrivingMusic`); she steps clear on the frame
  of work after it, and the fade in begins on the next.
- params: none.
- switch: Fixed.
- `Landing(0)` → she settles across (`WhereSheLands`); `Landing(1)` [land-right]
- `Landing(1)` → one run of the animated tiles (`WhatRuns`); `Music { started: false }`
  [settle]
- `Music { started: false }`, the music ready → the next room's track is asked for
  (`ArrivingMusic`); `Music { started: true }`, whether or not it asked [music-ready,
  music-track-same, music-track-no-set, music-silence, music-track-none]
- `Music { started: false }`, the music not ready → it stays [music-waits, forced-wait]
- `Music { started: true }` → she steps clear (`WhereSheLands`); `Brightening(0)` [clear-right]
- checked: oracle (17 landings; the music waits: one frame of work in 16 passages, 25 frames of
  work over 66 frames in one); constructed.

### ArrivingMusic
- kind: mechanic.
- summary: the passage gives the room's and population's requests at their contents
  opportunities, then asks for the room's track once the music is ready.
- params: the delays: `Usual` for the silence and the set; `After(8)` for the track.
- switch: Fixed.
- Here the room's music is the next room's (`rooms::doors::RoomMusic`), and the current set and
  track and whether a request waits are the music's reply as the frame of work finds it
  (`sound::MusicReply`).
- The room load supplies its population requests to the passage's pending music.
  The passage saves and restores the pending requests with the contents progress.
  A new room load replaces the requests and begins before RoomSet.
- The newly reached RoomSet opportunity, the room names a set `s` that is not current → silence
  (`Silence`, `Usual`), then `s` (`Set(s)`, `Usual`), in that order
  [loading-waits, placement-music-before-ready, placement-music-together].
- The same, the room names the current set, or no set → no room-set request is made
  [music-set-same, music-set-none, placement-music-no-set].
- `Music { started: false }`, the music ready, the room names a track `t` → `t` is asked
  (`Track(t)`, `After(8)`), unless the room's set is the current set, none being none, and `t` is
  the current track [music-ready, music-track-same, music-track-no-set, music-track-no-set-none]
- The same, the room's track silence → silence is asked (`Silence`, `After(8)`), whatever is
  current [music-silence]
- The same, the room names no track → nothing is asked [music-track-none]
- So a room that names no set finds its track already playing only while no set is current: with
  a set current, its track is asked even when it is the current one [music-track-no-set,
  music-track-no-set-none].
- The newly reached Population opportunity → give the pending placement requests once in
  population order and clear them. If the cut reaches both opportunities, give the room-set
  requests first. Population can give requests even when the room names no set or its
  current set [placement-music-resumes, placement-music-together, placement-music-no-set].
- Work completion and the opportunities are separate. A pending cut can give requests as
  it reaches either opportunity. A cut with no newly reached opportunity leaves the
  pending requests as they are [work-pending-slide, place-right, placement-music-holds,
  placement-music-repeated].
- checked: oracle (the 17 cached passages: the set asked in the one passage whose room names a
  set not current, Ridley's room; the track asked in the three whose room names a track and no
  set and in Ridley's room's silence; nothing asked in the passage into a room naming the set
  and track playing, nor in the twelve naming neither); constructed.

### SheKeepsHerMotion
- kind: mechanic.
- summary: nothing of her but her position changes across the passage.
- params: none.
- switch: Fixed.
- Every frame of the passage → her pose, facing, speeds and momentum are as the touch left them;
  play goes on with them (a harness case only: the vectors hold no pose)
- checked: original only (the oracle's harness alone: her pose, speeds and momentum at every
  frame of 18 passages).

### WhatRuns
- kind: mechanic.
- summary: the enemies go on while the room is lit; nothing else of play runs.
- params: none.
- switch: Fixed.
- A frame of work of `Quieting`, or of `Darkening(t)` with `t` up to `d + 1`, 13 → the enemies
  run, and she, her shots, the enemies and their projectiles are drawn, still, where they are [leaving,
  silence-waits, dark-step]
- A frame of work of `Brightening(t)` → the animated tiles, the enemies and their projectiles
  run, and all are drawn [bright-step]
- A frame of work of `Landing(1)` → the animated tiles run [settle]
- The frame of work `Arriving` ends in → the blocks' run runs once (world-blocks'
  `TheScriptsRun`), before the colours come up [loading-done]
- Every frame of work but the first, `Arriving`'s second frame of work (`n` 1) and its wait at
  `n` 2 until the slide ends → the escape's timer is drawn, as it stands, while it runs
  [timer-drawn, land-right, dark-interrupted-ready]
- `Arriving`'s second frame of work (`n` 1), and its wait at `n` 2 until the slide ends → the
  timer is not drawn, though it runs [loading-waits, loading-done]
- The first frame of work → the timer is drawn while it runs and the door doesn't keep the
  items dark [dark-timer, dark-timer-dark]
- Any other frame of the passage → none of them runs [square-done, dark-end, dark-interrupted-pending, dark-interrupted-publish]
- checked: oracle (the enemies' frame counts at every frame of work of the 18 cached passages);
  constructed (the tiles, the projectiles, the timer and what is drawn).

## 3. Order that matters

- The slide's frame runs at each frame's start, before the passage's frame of work, so the frame
  of work that waits for the slide ends in the frame the slide does.
- She is placed before the slide's next frame carries her.
- The touch's frame plays out whole (her motion, the camera, the enemies); the passage starts on
  the next.
- The door she goes through is settled when her frame of play has reached every cell it reaches:
  a later cell of the frame can still change it (`LastDoorWins`).
- Where the camera last saw her is set by the placing and every slide frame, not by `Landing`:
  after the passage the camera measures from her position at the slide's end.
- The queue of tracks takes its step at the start of the frame of work, before
  `Music { started: false }` reads it (U1).

## 4. Out of scope, and who supplies it

- **The room's loading (R2):** what the room's load (§1.5) loads, and the new room's colours; the
  colours it and the enemies write straight to the screen while it is dark; the HUD's `a boss
  encountered` (interface-hud), on entering the room of a boss.
- **The platform (T1):** both passage turn readiness and frame publication. The platform
  owns work still in progress inside a turn and publishes the complete prepared picture.
  Recorded timing supplies the two cut facts until T1 models them.
- **The backgrounds:** layer 2's place over the arrival view, by the room's rates; the passage
  only moves it with the slide. [Room lines entering view](world-level-exposure.md) takes the
  passage's movement opportunity and [the background picture](world-background-picture.md)
  takes its picture opportunity and the shaft departure.
- **The video encoder (E2):** the layer transfers and scroll registers, including the
  preparatory top row for the way `Up`.
- **Audio (U1):** the sound and music requests, when they are sent, the queue of tracks and the
  music's loading.
- **samus-appearance:** her sound at the door (`AtTheDoor`) and her spin's sound at the end
  (`SpinAgain`): which sound, if any, by her movement, the pad and her charge.
- **The weapons (W1):** her shots in flight, cleared by the room's load.
- **Saving (P2):** the save station's mark of its last use, cleared on the first frame of work.
- **The enemies (C1) and their families:** what each does on the frames it runs; which run when
  out of view.
- **samus-movement (S1):** which cells her moves and looks reach, and in what order; the liquid
  around her in the next room, which is read on the frame she steps clear, before her first frame
  of play (samus-movement's gaps: her liquid as a passage ends).
- **world-blocks (W2):** how a door cell answers her motion: `Air` for a door to a doorway,
  `Solid` for one that leads nowhere; the caps on doors, which change what a door cell is.
- **world-shaft-entry and the room's loading (R2):** a room setup that seals door cells solid
  (`ShaftDoorSeals`), after which they are no door cells.
- **Later pieces of R1:** the elevators, and the door that takes her into another area.

## 5. Open questions

1. No cached row passes a door up or down, or one whose doorway gives her speed: their arms are
   the original's only. A short movie through a vertical door would check them.
2. The colours that the room's loading and some enemies write straight to the screen while it is
   dark (Kraid's, the beacon of the elevator's room in Ceres) are inputs here; R2, C1 and B8 must name them.
3. The old room's line effects end as the passage takes the arrival, on a dark screen. The
   records place it (world-shaft-entry's `rS1`, gone at 293); whether a line effect shows on the
   dark screen, so that the player could tell this frame from the room's load two frames of work
   later, is not settled. It stays a rule of its own until a record settles it.
