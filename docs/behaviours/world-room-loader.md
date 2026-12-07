# The room loader: one mechanism for every room load

Mechanisms: render::palette, types::program, types::room_cell

Vectors: [world-room-loader.toml](../../scenarios/vectors/world-room-loader.toml).

## Header

**The mechanism.** A room load turns the world from the room she was in (or none) into a
destination room: the cells she meets, the screens the view may show, the colours the screen
heads for, the room's actors, effects and music, and the view's settings. Every load performs
the same parts (§2). A load's kind (§3) is a script of `types::program` whose steps are the
loader's family steps, one per part, in the order the kind runs them; the loader is the
script's owner and answers each step (§3). A domain whose behaviour is a room load states its
rows of this mechanism and no load sequence of its own (§5).

**Area crate.** `rooms`. The loader is a module of `rooms`, beside the doors, the shaft entry,
the intro rooms and the landing load, whose load sequences become its rows (§5).

**What it reads, each in the crate that receives it.**
- A passage's calls: `rooms::doors::RoomCall`. `BuildRoom` names the doorway; the passage owns
  when each call comes (world-doors §1.5).
- A start's destination: the room and the entrance play starts at, from the file's start or
  the landing. The landing's is `types::landing_load::Destination`. A start load request is
  `rooms::RoomLoadRequest`, **to add to `rooms`** before the round uses it. Its fields: the
  room, one the content holds; and the entrance, one of that room's doorways in, or one of its
  start places, counted from 0 to the room's start places less one (the content gives the
  count).
- A flashback's start: `rooms::intro_rooms::state::RoomStart`.
- Which version of the room loads: run-progress's
  [RoomStates](run-progress.md#roomstates), asked with `session::progress::EnteredRoom` and
  answered with `session::progress::Version`.
- The room's content in our format (AF1, AF2): its size in screens, its place on the area's map,
  its aim heights, and per version its cells, screens at start, placements, tileset, species
  list (each species with its one colour row), actors (each a species and its place), effects,
  music, background, entrance rules and setup. This is the loader's own content, read
  where game's content loader gives it.
- How far the platform's work has got at a cut: `rooms::RoomLoadProgress`, **to add to
  `rooms`**. It is borrowed timing until T1, as the doors' passage turn is (world-doors'
  `PassageTime`) and the landing load's receipts are (world-landing-load's `LoadProgresses`).
  Its values, in order: `Setup` (the actors' part not begun); `Gone(n)`, the old actors in
  the first `n` slots gone, `n` from 1 to the old room's actor count; `Graphics` (every old
  actor gone and the new graphics fetched); `Done`. Precondition: it reads `Done` by the frame
  the passage's slide ends, and `Done` at once for a start, so a start's `PlaceActors` never
  holds inside its one turn.
- The carried run: her items (beam and suit, switched on) and the run's progress, as
  `session::progress::Progress` holds them.

**What it gives, each in the crate that receives it** (§4 states each exchange):
- the blocks (`tilemap`): `tilemap::RoomCells`, `tilemap::RoomContent`,
  `tilemap::ScreensAtStart`, `tilemap::Placement` and `tilemap::SlopeShapes`, which
  `tilemap::State` takes as the room starts (world-blocks' [RoomStart](world-blocks.md#roomstart)).
  **The round splits `tilemap::State`'s room start** into two exchanges: the screens' kinds at
  the build turn, and the placements at the contents turn (`RoomLoadLaysOutCells`,
  `RoomLoadSetsUp`);
- the camera: `camera::Room` (the room's screens, size and aim heights) and a room built, the
  camera's `room_built` lead change (world-camera's `TheLeadSetting`);
- the passage: the room's `rooms::doors::DoorCell` list, at `LayOutCells`. The doorway's
  `rooms::doors::Arrival` is not the loader's: the passage takes it from the door she touched
  before `LeaveRoom` (world-doors' `Squaring`);
- the colours, at a passage and at a start alike: `render::palette::Palettes`, its `current`
  (the screen's own colours) and its `target` (the colours the screen heads for).
  `rooms::doors::Palette` says the same thing; **the round removes it** in favour of
  `render::palette::Palettes`;
- the HUD: `hud::Room` and the area, `types::Area`;
- the actors' families: each placed actor through its family's own placing (boss-ceres-ridley's
  doors, vents and Ridley today), and the old room's actors going through the family's own
  leaving: today `boss_ceres_ridley::Clearing`, which `boss_ceres_ridley::StationActors`
  takes, `Leave(n)` for the first `n` slots gone at a cut and `Whole` for every actor gone at
  once. One hand-over type for every family is a later round's, under the actors and collision
  design issue; this mechanism adds none;
- the room's music: the music request that the music-request mechanism spec defines in `sound`
  (#1438), **to add to `sound`** there; this spec defines no shape of its own for it;
- the room's effects (world-haze, world-quake): **no receiving type yet** (Open questions).

**Leaves to others.** When each passage call comes (world-doors). What a version's setup and
an entrance's rule do (world-shaft-entry and later setup specs). How each block placement takes
its place (world-blocks). What each actor family does once placed (its own spec). Which version
loads (run-progress). The tiles' and maps' bytes in video memory and the time each upload takes
(the platform, T1, E2). The music's own timing (U1). The landing load's preface (world-landing-
load). The fades (world-doors' `TheFades`).

**Boundary.** A version whose placements include a part no clean model takes yet, or whose
actors include a family no clean model places, is the caller's typed `Unsupported`, as
world-blocks' gaps state. Content refused where it is imported never reaches the loader.

**Old code replaced.** `crates/game/src/production/room_loading.rs` (its version choice, cell,
screen, placement and slope assembly, colour layering, actor placing, map room and start),
the room assembly in `crates/game/src/production/played/intro_rooms.rs` (`Room::new`), the
load sequencing in `crates/game/src/production/played/passage.rs` (`load_with_overlay` and
`Loaded`), the start's room part in `crates/game/src/production/played/landing_site.rs`, and
the load choices in `crates/game/src/production/played/room_video.rs`, `room_bg1.rs`,
`room_tiles.rs` and `room_palette.rs`. Their byte work (uploads, tilemap words, scroll
registers) stays game's encoder.

**Notation.** A colour row is 16 colours; the screen has 16 rows, 0 to 15. Rows 0 to 7 are the
background's; row `8 + n` is sprite row `n`. A turn is one of the passage's frames of work or
one start; a cut is a frame the records compare.

### What the loader remembers

The load in progress: its kind, the destination room and version, and its script's cursor. A
caller can set each to any value this spec allows and read it back, so the engine can carry,
save and restore a load that a cut interrupts.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| load kind | `Passage`, `Start` or `Flashback` (§3) | every entry |
| destination | a room and its version, or a flashback | RoomLoadChoosesVersion, every part |
| entrance | the doorway she came by, the start's entrance, or none | RoomLoadChoosesVersion, RoomLoadSetsUp |
| where the load stands | its script's `types::program` cursor (§3), 0 to the script's length less one; and within the actors' step how far it has got, one of `rooms::RoomLoadProgress`'s values (`Setup`, `Gone(n)` with `n` from 1 to the old room's actor count, `Graphics`, `Done`) | RoomLoadOrder, every kind |

## 1. What a room load is

A room load is what lies between the last cut that shows the old room and the first cut that
plays the new one. The player sees it as the dark screen of a passage, the blank screen of a
start, or a flashback's cut to its room. At its end the new room is whole: every part of §2 is
done, and the screen comes up on the new colours.

## 2. The parts of a load

Listed alphabetically: the order is §3's and §6's.

### RoomLoadChoosesVersion
- kind: mechanic.
- summary: a load takes the destination room and asks the run which of its versions loads.
- params: none.
- switch: none.
- A passage load → the room is the doorway's room. Its version is run-progress's
  `RoomStates` choice, entered by that doorway [RL-version-default, RL-version-condition,
  RL-version-entered-by].
- A start load → the room is the request's room. Its version is run-progress's `RoomStates`
  choice, entered by the request's entrance [RL-start-version, RL-start-entered-by].
- A flashback load → the flashback names its room; a flashback room has one version
  [RL-flashback-fight].
- checked: constructed (run-progress's `RoomStates` vectors check the choice itself).

### RoomLoadLetsGo
- kind: mechanic.
- summary: what belongs to the old room goes before the new room's own starts.
- params: none.
- switch: none.
- A passage load's `LeaveRoom` → the old room's line effects go (world-shaft-entry's
  `ShaftViewEnds`, its split ending) [RL-passage-leave].
- A passage load's contents turn, or a start load → the old room's block places, enemy
  projectiles, animated tiles and colour effects go, and her shots in flight go
  [RL-passage-contents, RL-start-whole].
- A start load → its line effects go as well [RL-start-whole].
- A flashback load → nothing goes: only the cells change [RL-flashback-fight].
- checked: constructed.

### RoomLoadResetsView
- kind: mechanic.
- summary: every room a passage builds, and every start, starts with the view's turning plane
  off.
- params: none.
- switch: none.
- A passage load's build turn, or a start load → the affine view is disabled, everything else of
  the view kept, as world-shaft-entry's `ShaftViewEnds` states [RL-passage-build,
  RL-start-whole].
- checked: constructed (world-shaft-entry's R-exit-built and C-view-across-build check the
  view itself).

### RoomLoadLaysOutCells
- kind: mechanic.
- summary: the version's cells, its screens and its door exits become the room the blocks,
  her motion and the camera read.
- params: none.
- switch: none.
- A passage load's build turn, or a start load → the cells are the version's, row by row from
  the top left at the room's width in cells, `16 × w` for a room `w` screens across; each
  terrain cell takes its resolved geometry (world-blocks' `SlopeCells`); each door cell names
  its room-local door place, and each door place its exit (world-blocks' `DoorCells`)
  [RL-passage-build, RL-start-whole].
- The same → the screens take the version's screens at start as world-blocks' `RoomStart`
  states: a table of 50, or the room's own `w × h` with the rest kept from the room before
  [RL-screens-table, RL-screens-preset].
- The same → the camera reads the room's screens, its size and its two aim heights, and a room
  built [RL-passage-build, RL-start-whole].
- A flashback load → world-intro-rooms' `ShowIntroRoom`: the cells only, with its marks rule;
  no screens, placements or door exits change [RL-flashback-fight, RL-flashback-discovery].
- checked: constructed.

### RoomLoadFetchesTiles
- kind: mechanic.
- summary: the version's tileset gives the room's look and its background colours.
- params: none.
- switch: none.
- A passage load's tiles turn, or a start load → the colours the screen heads for take the
  tileset's eight colour rows as rows 0 to 7; the screen's own colours keep theirs
  [RL-passage-tiles, RL-start-whole].
- The same turn → the tileset's tiles go to the screen's memory by the platform (E2): the
  loader names the tileset and gives no tile of its own. No vector: the tiles' bytes are the
  platform's, outside the state this spec observes.
- checked: constructed.

### RoomLoadSetsUp
- kind: mechanic.
- summary: the version's block placements take their places, then the entrance's rule and the
  version's setup run.
- params: none.
- switch: none.
- A passage load's contents turn, or a start load → the version's placements take places in the
  version's order (world-blocks' `RoomStart`); then the rule of the entrance she came by runs;
  then the version's setup runs [RL-passage-contents, RL-setup-order, RL-start-whole].
- A rule or a setup the load runs → it does what its own spec states (world-shaft-entry's
  `ShaftViewStarts` is an entrance's rule, its `ShaftDoorSeals` a version's setup), on the
  cells the placements left: a setup that changes a placed cell leaves the setup's kind there
  [RL-setup-order].
- A passage load → the door cap closing behind her is placed after the setup (world-blocks,
  W2) [RL-passage-contents].
- A flashback load → nothing is set up [RL-flashback-fight].
- checked: constructed.

### RoomLoadColours
- kind: mechanic.
- summary: the sprites' colours the screen heads for are laid in one order, so a later row
  overwrites an earlier one where two name the same colours.
- params: none.
- switch: none.
- A passage load's contents turn, or a start load, at `LayColours`, before the actors → the
  colours the screen heads for take her beam's row as sprite row 6, which the screen's own
  colours take at once as well, the flashing row as sprite row 0 and the common sprites' row
  as sprite row 5; her beam's row is that of the beams she has switched on
  [RL-passage-contents, RL-actors-cut-early].
- The same, at `PlaceActors`, once the old actors are gone and the new graphics fetched → every
  species row of the version's species list is laid at that species' row, in the list's order,
  before any actor is placed; a later species row on the same row overwrites an earlier one
  [RL-actors-cut-graphics, RL-colours-layered, RL-colours-overlap].
- The same, at `PlaceActors`, as each actor is placed in the version's actor order → its
  family lays its own colours, if any, on its species' row, over the species rows
  [RL-colours-layered, RL-colours-overlap].
- The same, at `LaySuitColours`, after the actors → her suit's row as sprite row 4: the gravity
  suit's when switched on, else the varia suit's when switched on, else the power suit's; it
  overwrites a species row laid there [RL-colours-overlap, RL-colours-suit,
  RL-passage-contents].
- checked: constructed.

### RoomLoadPlacesActors
- kind: mechanic.
- summary: the old room's actors go, the new room's actors' graphics come, and the version's
  actors are placed and start, in the version's order.
- params: none.
- switch: none.
- A passage load's contents turn, or a start load → the old room's actors go, from the first
  slot on, through each family's own leaving; then the new actors' graphics are fetched and
  the species rows laid (`RoomLoadColours`); then each actor of the version is placed and
  starts, in the version's actor order, taking slots from 0 [RL-actors-order, RL-actors-cut].
- An actor whose start draws from the shared random sequence draws in that order, one family's
  rule at a time (boss-ceres-ridley's vents each draw once) [RL-actors-order].
- An actor placed → its family does what its own spec states; the loader names the family, its
  place and its slot. No vector: each family's own vectors check what it does.
- checked: constructed.

### RoomLoadAsksMusic
- kind: mechanic.
- summary: the room's music is asked for as the room's contents are fetched.
- params: none.
- switch: none.
- A passage load's contents turn, or a start load → the `AskMusic` step is done and gives
  nothing yet: the content holds no music, and `sound` no request [RL-passage-contents,
  RL-start-whole].
- The same, once the music-request mechanism spec's request lands in `sound` (#1438) → the
  version's track is asked for with it; the passage's `PlayMusic` starts it once the music is
  ready (world-doors' `Landing`). No vector yet: the gaps notes list the track assertions to add
  then.
- checked: constructed. The content holds no music yet (Open questions).

### RoomLoadMapsRoom
- kind: mechanic.
- summary: the HUD's map learns the room's place and size.
- params: none.
- switch: none.
- A passage load's build turn, or a start load → the HUD's room is the room's map place
  `(x, y + 1)` in map cells and its size in blocks, `16 × w` across and `16 × h` down, and its
  area is the room's area [RL-passage-build, RL-start-whole].
- checked: constructed.

## 3. The kinds of load

Each kind is a script of `types::program` ([TheScriptsRun](world-blocks.md#thescriptsrun)): its
steps in order, each a family step of the loader's family, and `End`. The loader owns the
script and answers each step:

- `Await(call)` → held until the passage's call, or a start's preface `Ready`, comes; on that
  turn the script goes on to the next step.
- a part's step (below) → that part is done on the same turn and the script goes on, but for
  `PlaceActors`, which is held across a cut until the platform's progress says the actors'
  part is done (§6).
- `End` → the load is done; a later call changes nothing.

The steps name §2's parts: `LetGoLines` and `LetGoRest` (`RoomLoadLetsGo`: the line effects,
and the rest); `ChooseVersion`; `ResetView`; `LayOutCells` (the cells, screens and door exits;
a flashback's cells by world-intro-rooms' rule); `MapRoom`; `FetchTiles`; `AskMusic`; `SetUp`
(the placements, the entrance's rule, the version's setup, and at a passage the cap behind
her); `LayColours` and `LaySuitColours` (`RoomLoadColours`); `PlaceActors`; `PlaceHer`
(world-intro-rooms' `PlaceSamusInIntroRoom`).

| Kind | Destination | Script | Ends in |
| --- | --- | --- | --- |
| `Passage` | the held door's doorway | `Await(LeaveRoom)`, `LetGoLines`, `Await(BuildRoom)`, `ChooseVersion`, `ResetView`, `LayOutCells`, `MapRoom`, `Await(FetchTiles)`, `FetchTiles`, `Await(FetchContents)`, `AskMusic`, `LetGoRest`, `SetUp`, `LayColours`, `PlaceActors`, `LaySuitColours`, `End` | the passage's `Landing`, then `TheFades`' brightening |
| `Start` | the request's room and entrance | `Await(PrefaceReady)`, `LetGoLines`, `ChooseVersion`, `ResetView`, `LayOutCells`, `MapRoom`, `FetchTiles`, `AskMusic`, `LetGoRest`, `SetUp`, `LayColours`, `PlaceActors`, `LaySuitColours`, `End` | the screen coming up, which Open question 3 leaves open |
| `Flashback` | the flashback's room | `LayOutCells`, `PlaceHer`, `End` | the intro's next turn |

The `Start` script is the `Passage` script's part steps in the same order, without its awaits,
after the preface's wait. No difference is kept: the start runs in one turn, so no cut and no
vector can tell another order apart.

Only the order §6 names is visible at a cut; within one turn the vectors check the turn's end.
World-landing-load's `Pending`, `Sprites` and `Ready` are steps of this same family, a start's
preface; a later repair lane states them as its script without changing that spec's behaviour.

### PassageLoad
- kind: mechanic.
- summary: a passage spreads the load over its calls; each call performs its parts in one turn.
- params: none.
- switch: none.
- The passage's `LeaveRoom` → `RoomLoadLetsGo`'s line effects [RL-passage-leave].
- `BuildRoom(doorway)` → `RoomLoadChoosesVersion`, `RoomLoadResetsView`, `RoomLoadLaysOutCells`
  and `RoomLoadMapsRoom`, all at one cut; nothing of the tiles' or contents' parts yet
  [RL-passage-build].
- `FetchTiles` → `RoomLoadFetchesTiles` [RL-passage-tiles].
- `FetchContents` → the rest of `RoomLoadLetsGo`, then `RoomLoadSetsUp`, `RoomLoadColours`,
  `RoomLoadPlacesActors` and `RoomLoadAsksMusic`; a cut can fall inside this turn (§6)
  [RL-passage-contents, RL-actors-cut].
- `DrawTopRow`, `AnimateTiles`, `PlayMusic` and `ReadLiquid` are other owners' work on the
  loaded room (the tiles' drawing, the animated tiles, the music, her liquid) and change no part
  of the load [RL-passage-other-calls].
- A call that the script does not await at its cursor, such as a repeated call, or any call
  after `End` → nothing changes [RL-passage-repeat].
- checked: constructed (world-doors' `building` and world-shaft-entry's R-exit-built,
  R-entry-setup witness the turns on records).

### StartLoad
- kind: mechanic.
- summary: a start performs every part in one turn after its preface, with the screen blank.
- params: none.
- switch: none.
- A start request, its preface `Ready` (world-landing-load's `LoadProgresses`) → the `Start`
  script runs from its first step to `End` in one turn: every part of §2, the actors' part
  done at once (`rooms::RoomLoadProgress` reads `Done`); no cut falls inside it
  [RL-start-whole].
- A start request before its preface is `Ready` → nothing of §2 yet [RL-start-waits].
- checked: constructed. How the screen comes up after a start is Open question 3, not this
  round's.

### FlashbackLoad
- kind: mechanic.
- summary: a flashback's room is its cells and her place in it, nothing more.
- params: none.
- switch: none.
- A flashback start → the `Flashback` script in one turn: world-intro-rooms' `ShowIntroRoom`
  and `PlaceSamusInIntroRoom`; no other part of §2 [RL-flashback-fight,
  RL-flashback-discovery].
- checked: constructed (world-intro-rooms' C-fight-room and C-discovery-room check the rows).

## 4. The exchanges

Each is the receiving crate's type; this spec names it and does not restate it.

| With | The loader gives | The loader takes |
| --- | --- | --- |
| `tilemap` | `tilemap::RoomCells`, `tilemap::RoomContent`, `tilemap::ScreensAtStart` and `tilemap::SlopeShapes` at `LayOutCells`; `tilemap::Placement` in order at `SetUp` (the room start the round splits in two) | the screens the room before left (`tilemap::State`'s screens) |
| the passage (`rooms::doors`) | the room's `rooms::doors::DoorCell` list, at `LayOutCells` | each `rooms::doors::RoomCall` |
| the camera | `camera::Room`, and a room built (its lead changes' `room_built`) | nothing |
| render | `render::palette::Palettes`: `current` and `target`, at a passage and a start (`rooms::doors::Palette` goes) | the colours as they stand |
| sound | the music request of the music-request mechanism spec, to add to `sound` (#1438) | nothing; the passage reads the music ready (world-doors) |
| the HUD | `hud::Room` and `types::Area` | nothing |
| the run | `session::progress::EnteredRoom` | `session::progress::Version` |
| the actor families | the old actors going, through each family's own leaving (`boss_ceres_ridley::Clearing` today: `Leave(n)` at a cut, `Whole`); each actor's place, slot and start, through its family's own placing; one hand-over type is a later round's | each placed actor's own colours |

## 5. The domain specs as rows

| Spec | Its entries | Rows of |
| --- | --- | --- |
| [world-doors](world-doors.md) | §1.5's calls, `Building`, `Arriving` | `PassageLoad`: when each call comes is the passage's; what it loads is this spec's |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftViewStarts` | `RoomLoadSetsUp`: an entrance's rule |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftViewEnds` | `RoomLoadLetsGo` (the split) and `RoomLoadResetsView` (the affine view) |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftDoorSeals` | `RoomLoadSetsUp`: a version's setup |
| [world-landing-load](world-landing-load.md) | all four | `StartLoad`: the preface of a start, for the Landing Site |
| [world-intro-rooms](world-intro-rooms.md) | `ShowIntroRoom`, `PlaceSamusInIntroRoom` | `FlashbackLoad` |
| [world-blocks](world-blocks.md) | `RoomStart`, `DoorCells`, `SlopeCells` | `RoomLoadLaysOutCells` and `RoomLoadSetsUp` give the blocks their start |
| [run-progress](run-progress.md) | `RoomStates` | `RoomLoadChoosesVersion` asks it |

## 6. Order that matters

### RoomLoadOrder
- kind: mechanic.
- summary: a cut inside a passage's contents turn shows the setup done before the actors, and
  the actors' part in its own order.
- params: none.
- switch: none.
- A cut inside the contents turn → the setup's effects are already visible (world-shaft-entry's
  sealed door and its view), while the actors' part may still be under way [RL-actors-cut].
- Within the actors' part, a cut shows a prefix of: the old actors gone from the first slots,
  then all gone, then the new actors' graphics fetched with the species rows laid, then the new
  actors placed; her suit's row is still the old one at every such cut [RL-actors-cut-early,
  RL-actors-cut-graphics, RL-actors-cut].
- A load saved and restored at such a cut goes on from where it stood [RL-actors-cut].
- The build turn's parts are all visible at one cut; so are the tiles turn's [RL-passage-build,
  RL-passage-tiles].
- checked: constructed (the records' interrupted cuts in the escape shaft witness the setup
  before the actors).

Beyond these, the order of the contents turn's parts is not visible at a cut on the records
held (Open questions), apart from the colours' layering (`RoomLoadColours`), which the colours
show once the screen is lit.

## 7. Open questions

These are this spec's gaps; [the gaps notes](world-room-loader.gaps.md) hold the evidence.

1. A start's version when the version's condition is an entrance: no recorded start loads a
   room whose versions read the entrance.
2. The order of the contents turn's parts other than the setup and the actors: no recorded cut
   falls between them.
3. How the screen comes up after a start: not this round. The original brings it up as the
   passage's brightening does; the arrival records should witness it.
4. The new game's start preface: whether it is the landing's preface with another destination.
5. The room's music has no content yet, and its request is the music-request spec's (#1438);
   the room's effects have no content and no receiving type yet.
6. Elevators, and the door into another area, are later pieces of R1 and later rows of
   `Passage`.
7. The placements and the cells: the screens take their kinds at the build turn and the
   placements their places at the contents turn. The records cannot tell the two turns apart;
   this order rests on the original.
8. A start's suit row: the start lays her suit's row as a passage does; no record settles it.
9. A start running its entrance's rule: the start runs the rule of the request's entrance as a
   passage does; game builds a start with no entrance today, so this rests on the original
   alone.
