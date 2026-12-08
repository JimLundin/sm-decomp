# The room loader: one mechanism for every room load

Mechanisms: render::palette, types::program, types::room_cell

Vectors: [world-room-loader.toml](../../scenarios/vectors/world-room-loader.toml).

## Header

**The mechanism.** A room load turns the world from the room she was in (or none) into a
destination room: the cells she meets, the screens the view may show, the colours the screen
heads for, the room's actors, effects and music, and the view's settings. Every play load
performs the same parts (§2). A load's kind (§3) is a script of `types::program` whose steps
are the loader's family steps, one per part, in the order the kind runs them; the loader is the
script's owner and answers each step (§3). A flashback's room is a load of its own, with its
own small state (`FlashbackLoad`). A domain whose behaviour is a room load states its rows of
this mechanism and no load sequence of its own (§5).

**Area crate.** `rooms`. The loader is a module of `rooms`, beside the doors, the shaft entry,
the intro rooms and the landing load, whose load sequences become its rows (§5).

**What it reads, each in the crate that receives it.**
- A passage's calls: `rooms::doors::RoomCall`. `BuildRoom` names the doorway; the passage owns
  when each call comes (world-doors §1.5).
- What the passage runs on the contents turn's frame: whether its report lists the block
  scripts (`rooms::doors::Activity`'s `Blocks`), which `RoomLoadSetsUp` reads.
- A start's request: `rooms::RoomLoadRequest`. Either a room, a `rooms::RoomId` the content
  holds, with its entrance: a doorway into that room or one of the room's start places, counted
  from 0 to the room's start places less one (the content gives the count); or a named start,
  `rooms::NamedStart`: `LandingSite`, `StationStart` (the new game's station start) or
  `Elsewhere` (a save's own start place). The content's named starts map each to a room and
  start place (§ The content), so no caller chooses the room. world-landing-load's own
  destination is that spec's; a caller turns it into this type.
- A start's preface: world-landing-load's `LoadProgresses` phase. Every start waits on its
  preface, the new game's included.
- How far the platform's work has got at a cut: `rooms::RoomLoadProgress`. It is
  borrowed timing until T1, as the doors' passage turn is (world-doors' `PassageTime`) and the
  landing load's receipts are (world-landing-load's `LoadProgresses`). Its values, in order: `Setup`
  (the actors' part not begun); `Gone(n)`, the old actors in the first `n` slots gone, `n` from 1 to
  the old room's actor count; `Graphics` (every old actor gone and the new graphics fetched);
  `Placed(n)`, the first `n` entries of the population placed, `n` from 1 to the population's count
  less one (every entry placed reads `Done`); `Done`. Precondition: it reads `Done` by the frame the
  passage's slide ends, and `Done` at once for a start, so a start's `PlaceActors` never waits
  on the platform inside its one turn. It arrives as this type; §4 states how it is read at a cut.
- Which version of the room loads: run-progress's
  [RoomStates](run-progress.md#roomstates), asked with `session::progress::EnteredRoom` and
  answered with `session::progress::Version`.
- The loader's content (§ The content): rooms, versions, doorways, start places, tilesets,
  species rows, her colours, slope shapes and the flashbacks' rooms, read where game's content
  loader gives it.
- The carried run: her items (beam and suit, switched on) and the run's progress, as
  `session::progress::Progress` holds them, and the station's stage (boss-ceres-ridley §1.3),
  from which the loader derives the families' `actors::ceres::StationProgress` (§4).
- What the families give back for each increment of the population: their answer, either their
  reply, `actors::PopulationReply` (their colours and the shared random number after their
  draws), or `Unsupported`. The answer is `actors::FamiliesAnswer` (`Reply` or `Unsupported`),
  **to add to `actors`** (§4).

**What it gives, each in the crate that receives it** (§4 states each exchange):
- the blocks (`tilemap`): `tilemap::RoomCells`, `tilemap::RoomContent`,
  `tilemap::ScreensAtStart` and `tilemap::SlopeShapes` at `LayOutCells`, and
  `tilemap::Placement` in order at `SetUp` (world-blocks' [RoomStart](world-blocks.md#roomstart):
  `tilemap::State`'s start of the screens at `LayOutCells` and of the placements at `SetUp`);
- the camera: `camera::Room` (the room's screens, size and aim heights) and a room built, the
  camera's `room_built` lead change (world-camera's `TheLeadSetting`). The camera keeps the
  room it is given; the loader keeps none of it;
- the passage: the room's `rooms::doors::DoorCell` list, at `LayOutCells`. The doorway's
  `rooms::doors::Arrival` is not the loader's: the passage takes it from the door she touched
  before `LeaveRoom` (world-doors' `Squaring`);
- the shaft entry: its room view (`rooms::shaft_entry::state::RoomView`), its door placement,
  and the room's packed slopes (§ What the load leaves);
- the colours, at a passage and at a start alike: `render::palette::Palettes`, its `current`
  (the screen's own colours) and its `target` (the colours the screen heads for);
- the HUD: `hud::Room` and the area, `types::Area`;
- the actors: the old room's clearing (`actors::Clearing`) and the new room's population,
  `actors::Population` (its entries `actors::PopulationEntry`, each with its family
  `actors::ActorFamily` and slot `actors::ActorSlot`), with the run and the shared random number
  (§4). `actors::population` hands each family's entries to that family's module; the Ceres
  family is `actors::ceres`, whose answer is boss-ceres-ridley's §22.5;
- a start's places: her place in the room, a gap with samus-movement as owner (no receiving
  type yet); the view's place, `camera::ViewPosition` (world-camera);
- the room's music: `sound::music_request::MusicRequest`, the music-request mechanism's, once
  the content holds the room's track; this spec defines no shape of its own for it;
- what the old room leaves behind: one `LetGo` cue per belonging, each its owner's own clearing
  (`RoomLoadLetsGo`);
- the platform's uploads, named at `FetchTiles`: the tileset by its `rooms::TilesetId` (its
  tile sheet and door tiles) and the version's starting tile patches by their content ids; the
  bytes are the platform's;
- the door cap behind her: an event naming the doorway she came in by; what the cap is and
  where it goes is world-blocks' (a gap, owner world-blocks);
- the room's effects (world-haze, world-quake): **no receiving type yet** (Open questions).

**Leaves to others.** When each passage call comes (world-doors). What a version's setup and
an entrance's rule do (world-shaft-entry and later setup specs). How each block placement takes
its place (world-blocks). What each actor family does once placed (its own spec). Which version
loads (run-progress). The tiles' and maps' bytes in video memory and the time each upload takes
(the platform, T1, E2). The music's own timing (U1). The landing load's preface (world-landing-
load). The fades (world-doors' `TheFades`). How the screen shows the shaft's turned view (the
display, E4, world-shaft-entry's Out of scope).

**Boundary.** A load refuses rather than doing less: the turn that meets one of these gives
its typed refusal, `rooms::RoomLoadRefusal`, changes nothing and keeps its cursor
(`RoomLoadRefuses`). Where a turn meets more than one, it gives the first in this list's order.
A refusal another owner's result gives is that result, carried in the refusal as its owner gives
it; the loader restates none of its owner's conditions, and where one owner's result can name
more than one fault, the first that owner's result gives is the turn's. On the turn that chooses
the version the loader asks the owners in the list's order, each on the version's own content,
never on the room before: the camera; the blocks' screens; the placements; the packed slopes;
`tilemap`'s door contacts over every cell of the version, in cell order (row by row from the top
left); then the door cells' list, `rooms::doors::DoorCell::of_room`, in cell order. So a door
cell `tilemap` refuses anywhere in the room is given before an exit to an unknown doorway at an
earlier cell:
- `UnsupportedStart`: a named start the content maps to no room and start place (`Elsewhere`
  always: owner the save-file and import side);
- `UnknownDoorway`: the passage's doorway, the start's doorway or its start place's doorway is
  not in the content;
- `OtherDoorway`: a `BuildRoom` call names a doorway other than the load's;
- `UnknownRoom`: the doorway's or the request's room is not in the content;
- `DoorwayIntoOtherRoom`: a start's doorway, or its start place's, leads into another room;
- `UnknownStartPlace`: the request's start place is not one of the room's;
- `UnknownVersion`: the chosen version is not one of the room's;
- `UnknownTileset`: the version's tileset is not in the content;
- `UnknownSpecies`: a species of the version's list has no row in the content;
- `ScreensNotRoomSize`: a preset version's own screens are not `w × h` for the room's size;
- `CameraRoom`: `camera::Room` refuses the room built from the version's screens, the room's
  size and its aim heights; it carries `camera::RoomError`;
- `ScreensNotHeld`: `tilemap::ScreensSize` refuses the room's size;
- `PlacementOutside`: `tilemap`'s check of the placements against the version's cells refuses
  one; it carries `tilemap::Refused` (its `OutsideTheRoom`). The check reads the version's cells
  and changes nothing: a check apart from `tilemap::State`'s start of the placements, which reads
  the state's own cells (the room before, on this turn), **to add to `tilemap`**;
- `SlopeNotPlaced`: `tilemap`'s placing of the version's packed slopes (`tilemap::SlopeShapes`
  with `tilemap::PackedSlopes`), on the version's cells, refuses one: its shape is not among the
  content's slope shapes, or its cell is outside the version's cells. It carries
  `tilemap::SlopeRefusal`, **to add to `tilemap`**: `MissingShape(shape)` or `Outside(cell)`, the
  first slope in the version's order that fails. The placing checks every slope before it stamps
  any, so a refused placing leaves no cell half laid (today it gives `tilemap::MissingShape`
  after stamping the slopes before it, and passes over a slope outside the cells);
- `DoorCellRefused`: `tilemap`'s door contacts over every cell of the version, in cell order,
  refuse one: a door cell with no door mark, or one whose door place no exit lists; it carries
  `tilemap::DoorRefusal`;
- `ExitWithoutDoorCell`: an exit of the version's door exits has no door cell in its cells;
- `ExitToUnknownDoorway`: the door cells' list (`rooms::doors::DoorCell::of_room`), in cell
  order, meets an exit whose doorway is not in the content (its `Beyond` arm);
- `NoBeamRow`: the content has no beam row for the beams she has switched on;
- `PartNotTaken`: a placement is of a part no clean model takes yet (world-blocks' gaps);
- `FamilyNotTaken`: the population holds an entry whose family is `actors::ActorFamily`'s
  `Other(species)`;
- `FamilyUnsupported`: the families answer an increment of the population `Unsupported`
  (`RoomLoadPlacesActors`). It is met inside `PlaceActors`, after every check above has passed,
  so the turn keeps what its earlier steps did and `PlaceActors` holds.

Content refused where it is imported never reaches the loader.

**Old code replaced.** `crates/game/src/production/room_loading.rs` (its version choice, cell,
screen, placement and slope assembly, colour layering, actor placing, map room and start), the room
assembly in `crates/game/src/production/played/intro_rooms.rs` (`Room::new`), the load sequencing in
`crates/game/src/production/played/passage.rs` (`load_with_overlay` and `Loaded`), the new game's
room start in `crates/game/src/production/played/start.rs` (the station start, through
`room_loading::start`), and the load choices in `crates/game/src/production/played/room_video.rs`,
`room_bg1.rs`, `room_tiles.rs` and `room_palette.rs`. Their byte work (uploads, tilemap words,
scroll registers) stays game's encoder. Production builds no Landing Site room:
`crates/game/src/production/played/landing_site.rs` runs only the landing load's preface
(world-landing-load), so the `LandingSite` start replaces no game code.

**Notation.** A colour row is 16 colours; the screen has 16 rows, 0 to 15. Rows 0 to 7 are the
background's; row `8 + n` is sprite row `n`. A turn is one of the passage's frames of work or
one start; a cut is a frame the records compare.

### What the loader remembers

A play load in progress: its kind, the destination room and version, and its script's cursor.
This is all the room state the loader keeps; every other quantity a load sets is handed to its
owner, which keeps it (§ What the load leaves). The loader's state, and every value of the
exchanges (§4), is carried, saved and restored as it stands: a caller can set each to any value
this spec allows and read it back, so the engine can carry, save and restore a load that a cut
interrupts, with what each owner was handed. A flashback's load remembers less
(`FlashbackLoad`).

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| load kind | `Passage` with its doorway, or `Start` with its request (§3) | every entry |
| destination | a room (`rooms::RoomId`) and its version | RoomLoadChoosesVersion, every part |
| entrance | the doorway she came by; or the start's entrance, a doorway or a start place | RoomLoadChoosesVersion, RoomLoadSetsUp |
| where the load stands | its script's `types::program` cursor (§3), 0 to the script's length less one; and within the actors' step how far it has got, one of `rooms::RoomLoadProgress`'s values (`Setup`, `Gone(n)` with `n` from 1 to the old room's actor count, `Graphics`, `Placed(n)` with `n` from 1 to the population's count less one, `Done`); and the population's entries given so far, and whether their answer has come | RoomLoadOrder |

### What the load leaves

The room state a play load sets, the step that sets it, and the owner it is handed to. The
owner keeps it; the loader keeps only the first three rows, its own. Nothing else of the room
changes. Each value handed over is carried, saved and restored with its owner's state.

| Room state | Set by | Handed to, which keeps it |
| --- | --- | --- |
| the room's id, `rooms::RoomId` | `ChooseVersion` | the loader's own; the doors read it |
| the version | `ChooseVersion` | the loader's own |
| the doorway she came in by, or the start's entrance | the load's kind, from its first turn | the loader's own; the passage reads its own held door |
| the cells, the door exits and the slopes resolved | `LayOutCells` | `tilemap` (`tilemap::State`, `tilemap::RoomContent`) |
| the room's packed slopes, which the shaft's turning reads | `LayOutCells` | the shaft entry: `tilemap::PackedSlopes` (world-shaft-entry states no row for it: a gap) |
| the screens' kinds | `LayOutCells` | `tilemap` |
| the camera's room, a room built | `LayOutCells` | the camera: `camera::Room`, and the room built as its lead change. Its run of screens is a second copy of the screens' kinds `tilemap` keeps; a scroll placement changes only `tilemap`'s (a gap, owners the camera and world-blocks) |
| the door cells | `LayOutCells` | the passage: `rooms::doors::DoorCell` list |
| the HUD's room and area | `MapRoom` | the HUD: `hud::Room` and `types::Area` |
| the tileset, `rooms::TilesetId` | `FetchTiles` | the platform, named for its uploads; nothing kept |
| the background colour rows | `FetchTiles` | render: `render::palette::Palettes` |
| the block places, emptied | `LetGoRest` | `tilemap` |
| the placements' places | `SetUp` | `tilemap` |
| the shaft entry's view and door placement | `SetUp` | the shaft entry |
| the sprite colour rows | `LayColours`, `PlaceActors`, `LaySuitColours` | render: `render::palette::Palettes` |
| the population | `PlaceActors` | `actors` (each family keeps its own actors) |
| the shared random number after the population's draws | `PlaceActors` | the run's random number (`shared_random`), which the loader carries only from an increment to its answer |
| her place and the view's place, at a start | `LayOutCells` | her place: no receiving type yet (a gap, owner samus-movement); the view's: the camera, `camera::ViewPosition` |
| the door cap behind her, at a passage | `SetUp` | an event naming the doorway; world-blocks places it (a gap, owner world-blocks) |

### The content

The loader's content is the table an importer writes from the room assets. Each quantity is
stated once.

| Table | Each row holds |
| --- | --- |
| rooms | its id; its area; its map place, `(x, y)` in map cells; its size, `w × h` screens, the one statement of it; its two aim heights in px; its conditional versions in order, each with its run-progress condition; its usual version; its start places in order |
| versions | its cells; its terrain cells (each cell, shape number, flip and flag); its door exits (`tilemap::RoomContent`); its screens at start, the kinds only: a table of 50, or the room's own `w × h`; its block placements in order; its tileset; its starting tile patches; its species list in order (each species with its one sprite row, 0 to 7); its population in order (each entry its family, `actors`' closed enum with an `Other(species)` arm; its slot, which is its index in the population; its place, x and y in px; and the family's own parameter); its setup (none, or the shaft's setup with its version and the top cell of its door); its music (none yet: the content holds no track); its effects (later) |
| doorways | its id; the room it leads into; its rule (world-shaft-entry's rules, or none); whether the items show dark beyond it, which the passage reads through each door cell's leads (world-doors) |
| start places | its room and number; the doorway it enters by, or none; her place and the view's place in the room |
| tilesets | its id; its eight background colour rows; its tile sheet and its door tiles, which the platform uploads |
| species rows | each species' colour row |
| her colours | a beam row for each set of beams switched on; the power, varia and gravity suit rows; the flashing row; the common sprites' row |
| slope shapes | world-blocks' `SlopeCells` shapes |
| flashback rooms | world-intro-rooms' two rooms' cells |

**Named starts.** A start may be asked by name; the content maps each name to a room and a start
place, so no caller chooses the room. A name the content maps to none is `UnsupportedStart`.

| Named start | Room and start place |
| --- | --- |
| `LandingSite` (`rooms::NamedStart::LandingSite`) | the Landing Site room and its landing start place, the one the gunship lands at |
| `StationStart` (`rooms::NamedStart::StationStart`), the new game's station start | the station's elevator shaft room and the start place the new game begins at: she enters by the one doorway into the shaft room, the one from the hall before it, whose rule is the shaft's entry rule; her place is 128 px across and 72 px down, the view's place `(0, 0)` |
| `Elsewhere` (`rooms::NamedStart::Elsewhere`) | none: a save's own start place, which the content does not map (`UnsupportedStart`; owner the save-file and import side) |

The start places are content the importer writes, one for each of the original's start places
of each area, with its room, its doorway, her place and the view's place; the named starts
`LandingSite` and `StationStart` name two of them. Until the importer writes them, the content
maps neither and both are `UnsupportedStart`.

**Mounted vents.** A content fact, which the loader does not check: the only version whose
population holds a vent mounted on the shaft's turning wall (`ShaftLeft` or `ShaftRight`) is
the shaft room's escape version, and every way into it runs the shaft's entry rule. One doorway
leads into the shaft room, and it runs that rule; the one start place into the shaft room, the
station start's, enters by that doorway and so runs it too (`RoomLoadSetsUp`), and loads the
shaft's calm version, Ridley not yet beaten. So a mounted vent is always placed in a room whose
view the entry rule turns; the family reads no view, and game decides nothing. A future content
that broke the fact would meet the family's own `Unsupported` (boss-ceres-ridley's
`PopulationUnsupported`) only where it also lacked the escape or the overlay; the importer's
check of the fact is a gap (gaps: when a mounted vent may be placed).

## 1. What a room load is

A room load is what lies between the last cut that shows the old room and the first cut that
plays the new one. The player sees it as the dark screen of a passage, the blank screen of a
start, or a flashback's cut to its room. At its end the new room is whole: every part of §2 is
done, and the screen comes up on the new colours.

## 2. The parts of a load

Listed alphabetically: the order is §3's and §6's.

### RoomLoadAsksMusic
- kind: mechanic.
- summary: the room's music is asked for as the room's contents are fetched.
- params: none.
- switch: none.
- A passage load's contents turn, or a start load → the `AskMusic` step is done and gives
  nothing yet: the content holds no music [RL-passage-contents, RL-start-whole].
- The same, once the content holds the version's track → the track is asked for with
  `sound::music_request::MusicRequest`; the passage's `PlayMusic` starts it once the music is
  ready (world-doors' `Landing`). No vector yet: the gaps notes list the track assertions for
  then.
- checked: constructed. The content holds no music yet (Open questions).

### RoomLoadChoosesVersion
- kind: mechanic.
- summary: a load takes the destination room and asks the run which of its versions loads.
- params: none.
- switch: none.
- A passage load → the room is the doorway's room. Its version is run-progress's
  `RoomStates` choice, entered by that doorway [RL-version-default, RL-version-condition,
  RL-version-entered-by].
- A start load, its entrance a doorway → the room is the request's room. Its version is
  run-progress's `RoomStates` choice, entered by that doorway [RL-start-version,
  RL-start-entered-by].
- A start load, its entrance a start place → the same, entered by the place's doorway, or by
  none when the place names none [RL-start-place, RL-start-place-plain].
- A start load by a named start → the room and start place the content's named starts give it,
  then as a start place [RL-start-named].
- checked: constructed (run-progress's `RoomStates` vectors check the choice itself).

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
- The same, at `PlaceActors`, as the families reply to the population → each colour run of
  the reply is laid on the sprite rows and from the first colour it names, in the reply's
  order, over the species rows [RL-colours-layered, RL-colours-overlap].
- The same, at `LaySuitColours`, after the actors → her suit's row as sprite row 4: the gravity
  suit's when switched on, else the varia suit's when switched on, else the power suit's; it
  overwrites a species row laid there [RL-colours-overlap, RL-colours-suit,
  RL-passage-contents].
- checked: constructed.

### RoomLoadFetchesTiles
- kind: mechanic.
- summary: the version's tileset gives the room's look and its background colours.
- params: none.
- switch: none.
- A passage load's tiles turn, or a start load → the colours the screen heads for take the
  tileset's eight colour rows as rows 0 to 7; the screen's own colours keep theirs
  [RL-passage-tiles, RL-start-whole].
- The same turn → the loader names to the platform the tileset (its tile sheet and door tiles)
  and the version's starting tile patches; the platform uploads them (E2). No vector: the
  bytes are the platform's, outside the state this spec observes.
- checked: constructed.

### RoomLoadLaysOutCells
- kind: mechanic.
- summary: the version's cells, its screens and its door exits become the room the blocks,
  her motion and the camera read.
- params: none.
- switch: none.
- A passage load's build turn, or a start load → the cells are the version's, row by row from
  the top left at the room's width in cells, `16 × w` for a room `w` screens across; each
  terrain cell takes its resolved geometry (world-blocks' `SlopeCells`); each door cell names
  its room-local door place, and each door place its exit (world-blocks' `DoorCells`); the
  shaft entry's packed slopes are the cells' slopes [RL-passage-build, RL-start-whole].
- The same → the screens take the version's screens at start as world-blocks' `RoomStart`
  states, at the room's size: a table of 50, or the room's own `w × h` with the rest kept from
  the room before [RL-screens-table, RL-screens-preset].
- The same → the camera is handed its room, `camera::Room`, built from the version's screens,
  the room's size and its two aim heights (the room the turn's checks built, `CameraRoom`), and
  a room built [RL-passage-build, RL-start-whole].
- The same, the version's packed slopes → each takes its cell's geometry from the content's
  slope shapes, as `tilemap` places it; a slope `tilemap` refuses is the turn's
  `SlopeNotPlaced`, so no cell is half laid [RL-refuse-slope-shape, RL-refuse-slope-outside].
- The same → the passage is handed the room's door cells, each with where it leads, as
  `rooms::doors::DoorCell::of_room` lists them; a cell or exit it refuses is the turn's
  `DoorCellRefused` or `ExitToUnknownDoorway`, so no room is laid with its door cells missing
  [RL-refuse-door-mark, RL-refuse-door-place, RL-refuse-exit-doorway].
- A start load by a start place → the view's place is the start place's, given as
  `camera::ViewPosition`; her place is the start place's, with no receiving type yet (a gap,
  owner samus-movement). No vector: the vectors' content holds no places, and her place has no
  receiver to compare.
- checked: constructed.

### RoomLoadLetsGo
- kind: mechanic.
- summary: what belongs to the old room goes before the new room's own starts.
- params: none.
- switch: none.
- A passage load's `LeaveRoom` → the old room's line effects go (world-shaft-entry's
  `ShaftViewEnds`, its split ending) [RL-passage-leave].
- A passage load's contents turn, or a start load → the old room's block places are emptied
  (the loader's: `tilemap`'s placements then take places in an empty set); and the loader cues
  `LetGo` for the enemy projectiles, the animated tiles, the colour effects and her shots in
  flight, each its owner's own clearing [RL-passage-contents, RL-start-whole].
- A start load → its line effects go as well [RL-start-whole].
- checked: constructed.

### RoomLoadMapsRoom
- kind: mechanic.
- summary: the HUD's map learns the room's place and size.
- params: none.
- switch: none.
- A passage load's build turn, or a start load → the HUD's room is the room's map place
  `(x, y + 1)` in map cells and its size in blocks, `16 × w` across and `16 × h` down, and its
  area is the room's area [RL-passage-build, RL-start-whole].
- The HUD's room changes on the build turn's cut, while the screen is dark, not on the frame
  the passage hands back to play. **Unconfirmed**: Open question 11.
- checked: constructed.

### RoomLoadPlacesActors
- kind: mechanic.
- summary: the old room's actors go, the new room's actors' graphics come, and the version's
  population is handed to the families, which answer with their own colours, or
  `Unsupported`.
- params: none.
- switch: none.
- A passage load's contents turn, or a start load, at `PlaceActors` → on each turn the
  platform's progress has moved on, the loader gives `actors` a clearing (`actors::Clearing`) of
  the slots newly gone since the last one: `Leave(n)` with `n` the count newly gone, never the
  total, while the progress moves from one count to a higher one; `Whole`, every slot not yet
  cleared going at once, exactly once, when it moves from no count or a count to `Graphics`,
  `Placed(n)` or `Done`; then, with the graphics fetched, the species rows are laid
  (`RoomLoadColours`)
  [RL-actors-order, RL-actors-cut, RL-actors-cut-early, RL-actors-clearings,
  RL-actors-graphics-then-done, RL-start-whole].
- The same, the progress at `Placed(n)` or `Done`, with no increment awaiting its answer → the
  population's entries not yet given, up to the first `n` (every entry at `Done`), are given as
  one increment, in the population's order, with the shared random number; each entry is its
  family, its slot (its index in the population), its place and the family's own parameter. An
  entry is given once; an increment of none is not given [RL-actors-order, RL-actors-cut,
  RL-actors-placed-cut, RL-actors-placed-rest].
- An increment's answer comes, the families' reply → its colours are laid (`RoomLoadColours`)
  and the shared random number becomes the reply's; the next increment may then be given on the
  same turn. With every entry given and replied to at `Done`, the step is done
  [RL-actors-order, RL-colours-layered, RL-actors-placed-rest, RL-reply-later].
- A turn on which an increment has been given and its answer has not come → `PlaceActors` holds
  and the turn changes nothing more; no entry is given again [RL-reply-waits, RL-reply-later].
- An increment's answer comes, `Unsupported` → the turn gives `FamilyUnsupported`; no colours
  are laid, the shared random number stays as it was given, and `PlaceActors` holds with the
  increment still awaiting its answer. What the turn's earlier steps did stands. Each later turn
  on which the answer is `Unsupported` gives `FamilyUnsupported` again; no entry is given again
  and the load never ends [RL-family-unsupported, RL-family-unsupported-holds].
- An actor whose placing draws from the shared random sequence draws in the population's order,
  one family's rule at a time; the family draws, the loader gives the order and the number
  (boss-ceres-ridley's `PopulationPlaced`) [RL-actors-order, RL-colours-overlap].
- An entry placed → its family does what its own spec states (boss-ceres-ridley §22.5 for the
  Ceres family); the loader names the entry. No vector here: the family's own vectors check
  what it does.
- checked: constructed.

### RoomLoadRefuses
- kind: mechanic.
- summary: a load that meets content it cannot load whole refuses on that turn and changes
  nothing.
- params: none.
- switch: none.
- Any turn of a play load → before any step, it checks what it can know on that turn: the
  passage's doorway and its room, or the request's room and entrance; on the turn that chooses
  the version, that version and everything it names (the Boundary's list). One fails → the
  turn gives that refusal, changes nothing, and the cursor stays where it was; a later turn
  checks again. Where more than one fails, the first in the Boundary's order is given
  [RL-refuse-doorway, RL-refuse-passage-room, RL-refuse-room, RL-refuse-start-doorway,
  RL-refuse-start-place-doorway, RL-refuse-start-other-room, RL-refuse-start-place,
  RL-refuse-tileset, RL-refuse-species, RL-refuse-screens, RL-refuse-camera,
  RL-refuse-screens-held, RL-refuse-passage-version, RL-refuse-placement,
  RL-refuse-slope-shape, RL-refuse-slope-outside, RL-refuse-door-mark, RL-refuse-door-place,
  RL-refuse-exit, RL-refuse-exit-doorway, RL-refuse-beams, RL-refuse-part, RL-refuse-family,
  RL-refuse-door-order, RL-refuse-placement-first].
- A refusal another owner's result gives → the loader asks that owner on the version's own
  content, on the turn that chooses the version, and carries the owner's refusal as it is; it
  checks none of the owner's conditions itself. It asks them in the Boundary's order: the door
  contacts over every cell before the door cells' list, so a cell without a mark later in the
  room is given before an exit to an unknown doorway earlier in it [RL-refuse-camera,
  RL-refuse-screens-held, RL-refuse-slope-shape, RL-refuse-slope-outside, RL-refuse-door-mark,
  RL-refuse-door-place, RL-refuse-exit-doorway, RL-refuse-door-order,
  RL-refuse-placement-first].
- A named start the content maps to no room and start place → `UnsupportedStart`
  [RL-refuse-elsewhere].
- The families' answer `Unsupported` → `FamilyUnsupported`, met inside `PlaceActors`
  (`RoomLoadPlacesActors`) [RL-family-unsupported].
- A turn after a refused one → it checks afresh; the refusal a vector reads is the last turn's
  [RL-refused-then-built].
- A passage's `BuildRoom` naming a doorway other than the load's → `OtherDoorway`; nothing
  changes and the script still awaits `BuildRoom` [RL-build-other-doorway].
- A load whose chosen version is not one of the room's → `UnknownVersion`. No vector: the
  choice is among the room's own versions, so only a load restored against other content can
  meet it.
- checked: constructed.

### RoomLoadResetsView
- kind: mechanic.
- summary: every room a passage builds, and every start, starts with the view's turning plane
  off.
- params: none.
- switch: none.
- A passage load's build turn, or a start load → the affine view is disabled, everything else of
  the view kept, as world-shaft-entry's `ShaftViewEnds` states [RL-passage-build,
  RL-start-entered-by].
- checked: constructed (world-shaft-entry's R-exit-built and C-view-across-build check the
  view itself).

### RoomLoadSetsUp
- kind: mechanic.
- summary: the version's block placements take their places, then the entrance's rule and the
  version's setup run.
- params: none.
- switch: none.
- A passage load's contents turn, or a start load → the version's placements take places in the
  version's order (world-blocks' `RoomStart`); then the rule of the entrance's doorway runs (at
  a start, the request's doorway or its start place's); then the version's setup runs
  [RL-passage-contents, RL-setup-order, RL-start-whole, RL-start-place-rule].
- A rule or a setup the load runs → it does what its own spec states (world-shaft-entry's
  `ShaftViewStarts` is an entrance's rule, its `ShaftDoorSeals` a version's setup), on the
  cells the placements left: a setup that changes a placed cell leaves the setup's kind there
  [RL-setup-order].
- The shaft's setup run by a passage → its first block-script turn is the same turn when the
  passage's report for the contents turn's frame lists the block scripts, and later otherwise
  (world-shaft-entry's `ShaftDoorSeals`) [RL-setup-order, RL-setup-same-turn].
- The shaft's setup run by a start → its first block-script turn is later: the first frame of
  play after the start [RL-start-version].
- A passage load → the door cap closing behind her is placed after the setup, at the door cell
  of the doorway she came in by (world-blocks, W2) [RL-passage-contents].
- checked: constructed.

## 3. The kinds of load

Each play kind is a script of `types::program`
([TheScriptsRun](world-blocks.md#thescriptsrun)): its steps in order, each a family step of the
loader's family, and `End`. The loader owns the script and answers each step:

- `Await(call)` → held until the passage's call, or a start's preface `Ready`, comes; on that
  turn the script goes on to the next step.
- a part's step (below) → that part is done on the same turn and the script goes on, but for
  `PlaceActors`, which is held across a cut until the platform's progress says the actors'
  part is done (§6).
- `End` → the load is done; a later call changes nothing.

The steps name §2's parts: `LetGoLines` and `LetGoRest` (`RoomLoadLetsGo`: the line effects,
and the rest); `ChooseVersion`; `ResetView`; `LayOutCells` (the cells, screens and door exits);
`MapRoom`; `FetchTiles`; `AskMusic`; `SetUp` (the placements, the entrance's rule, the
version's setup, and at a passage the cap behind her); `LayColours` and `LaySuitColours`
(`RoomLoadColours`); `PlaceActors`.

| Kind | Destination | Script | Ends in |
| --- | --- | --- | --- |
| `Passage` | the held door's doorway | `Await(LeaveRoom)`, `LetGoLines`, `Await(BuildRoom)`, `ChooseVersion`, `ResetView`, `LayOutCells`, `MapRoom`, `Await(FetchTiles)`, `FetchTiles`, `Await(FetchContents)`, `AskMusic`, `LetGoRest`, `SetUp`, `LayColours`, `PlaceActors`, `LaySuitColours`, `End` | the passage's `Landing`, then `TheFades`' brightening |
| `Start` | the request's room and entrance | `Await(PrefaceReady)`, `LetGoLines`, `ChooseVersion`, `ResetView`, `LayOutCells`, `MapRoom`, `FetchTiles`, `AskMusic`, `LetGoRest`, `SetUp`, `LayColours`, `PlaceActors`, `LaySuitColours`, `End` | the screen coming up, which Open question 3 leaves open |

The `Start` script is the `Passage` script's part steps in the same order, without its awaits,
after the preface's wait. No difference is kept: the start runs in one turn, so no cut and no
vector can tell another order apart. This holds while the families read only the run and the
population, never the view or the cells the setup leaves. The original's start places the
actors before it runs the setup; a family that read the view (as a mounted vent's mount might,
boss-ceres-ridley's gap) would tell the two orders apart, and the order would then need its own
vector.

Only the order §6 names is visible at a cut; within one turn the vectors check the turn's end.
World-landing-load's `Pending`, `Sprites` and `Ready` are steps of this same family, a start's
preface; a later repair lane states them as its script without changing that spec's behaviour.

### PassageLoad
- kind: mechanic.
- summary: a passage spreads the load over its calls; each call performs its parts in one turn.
- params: none.
- switch: none.
- The passage's `LeaveRoom` → `RoomLoadLetsGo`'s line effects [RL-passage-leave].
- `BuildRoom(doorway)`, the load's doorway → `RoomLoadChoosesVersion`, `RoomLoadResetsView`,
  `RoomLoadLaysOutCells` and `RoomLoadMapsRoom`, all at one cut; nothing of the tiles' or
  contents' parts yet [RL-passage-build, RL-screens-table].
- `FetchTiles` → `RoomLoadFetchesTiles` [RL-passage-tiles].
- `FetchContents` → `RoomLoadAsksMusic`, the rest of `RoomLoadLetsGo`, then `RoomLoadSetsUp`,
  `RoomLoadColours` and `RoomLoadPlacesActors`; a cut can fall inside this turn (§6)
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
- A start request, its preface `Ready` (world-landing-load's `LoadProgresses`; every start
  waits on its preface) → the `Start` script runs from its first step to `End` in one turn:
  every part of §2, the actors' part done at once (`rooms::RoomLoadProgress` reads `Done`); no
  cut falls inside it [RL-start-whole].
- A start by name → as a start by the room and start place the content maps it to: the new
  game's `StationStart` enters the shaft room by its doorway, so the shaft's entry rule runs
  [RL-start-named, RL-start-station].
- A start whose families answer `Unsupported` → it holds at `PlaceActors` with
  `FamilyUnsupported` (`RoomLoadPlacesActors`), the one way a start does not end in its turn
  [RL-family-unsupported].
- A start request before its preface is `Ready` → nothing of §2 yet [RL-start-waits].
- checked: constructed. How the screen comes up after a start is Open question 3, not this
  spec's.

### FlashbackLoad
- kind: mechanic.
- summary: a flashback's room is its cells and her place in it, nothing more; it is a load of
  its own.
- params: none.
- switch: none.
- A flashback start → in one turn, world-intro-rooms' `ShowIntroRoom` opens the flashback's
  grid (`rooms::intro_rooms::state::CollisionGrid`) from the content's flashback rooms, with its
  marks rule, then `PlaceSamusInIntroRoom` places her in it; no part of §2 and no play room
  changes [RL-flashback-fight, RL-flashback-discovery].
- The grid is the load's to open: the load needs no grid before it, and gives the opened grid
  and her place to the intro. Whatever grid the intro held before is not read
  [RL-flashback-fight].
- Its state is its own: which flashback (`rooms::intro_rooms::state::RoomStart`) and whether
  it is done. It gives the intro's room only, and a play load a play room only, so a load of
  one kind cannot be given the other's world: no such load can be built. No vector: the types
  rule it out.
- checked: constructed (world-intro-rooms' C-fight-room and C-discovery-room check the rows).

## 4. The exchanges

Each is the receiving crate's type; this spec names it and does not restate it.

| With | The loader gives | The loader takes |
| --- | --- | --- |
| `tilemap` | `tilemap::RoomCells`, `tilemap::RoomContent`, `tilemap::ScreensAtStart` (the version's kinds at the room's size) and `tilemap::SlopeShapes` at `LayOutCells`; the block places emptied at `LetGoRest`; `tilemap::Placement` in order at `SetUp` | the screens the room before left (`tilemap::State`'s screens); its refusals: of the size (`tilemap::ScreensSize`), of a placement (`tilemap::Refused`), of a packed slope, of a door cell (`tilemap::DoorRefusal`) |
| the passage (`rooms::doors`) | the room's `rooms::doors::DoorCell` list, at `LayOutCells` | each `rooms::doors::RoomCall`; whether the contents turn's frame runs the block scripts; the door cells' refusal of an exit to a doorway the content lacks |
| the shaft entry | its room view after `LetGoLines`, `ResetView` and the entrance's rule; its door placement after the setup, with its first block-script turn; the room's packed slopes | nothing |
| the camera | `camera::Room`, and a room built (its lead changes' `room_built`); at a start by a start place, `camera::ViewPosition` | `camera::Room`'s refusal, `camera::RoomError` |
| render | `render::palette::Palettes`: `current` and `target`, at a passage and a start | the colours as they stand |
| sound | `sound::music_request::MusicRequest`, once the content holds the room's track | nothing; the passage reads the music ready (world-doors) |
| the HUD | `hud::Room` and `types::Area` | nothing |
| the run | `session::progress::EnteredRoom` | `session::progress::Version` |
| `actors` | the clearing (`actors::Clearing`) of the old room's slots newly gone; the population (`actors::Population`), in order, in increments, each with the run and the shared random number | for each increment, the families' answer (`actors::FamiliesAnswer`): their reply (`actors::PopulationReply`), their own colours and the shared random number after their draws; or `Unsupported` |
| each belonging's owner | `LetGo(belonging)` | nothing |
| the platform | the tileset and the starting tile patches to upload | `rooms::RoomLoadProgress` |

**Carried across a cut.** Every value of these exchanges derives serde's `Serialize` and
`Deserialize`, so a load carried across a cut carries what it handed over and what it awaits. Those
that do not yet, each **to add** on its own type: `camera::Room` and `camera::RoomError`;
`hud::Room`; `rooms::doors::DoorCell` and `rooms::doors::RoomCall`; `tilemap::ScreensAtStart`,
`tilemap::Refused`, `tilemap::DoorRefusal`, `tilemap::Placement`, `tilemap::SlopeShapes` and
`tilemap::MissingShape` (and the new `tilemap::SlopeRefusal`); `actors::Population`,
`actors::PopulationEntry`, `actors::ActorFamily` (with the Ceres family's parameter,
`actors::ceres`' entry types), `actors::ActorSlot`, `actors::Species`, `actors::Clearing`,
`actors::PopulationReply`, `actors::ColourRun` and `actors::ceres::StationProgress` (and the new
`actors::FamiliesAnswer`). `rooms::RoomLoadRefusal` already derives them, and so must each owner's
refusal it carries. Those that do already: `rooms::RoomLoadState` and its parts,
`rooms::RoomLoadRequest`, `rooms::RoomLoadProgress`, `tilemap::PackedSlopes`,
`tilemap::ScreensSize`.

**The actors' hand-over is data.** `actors` defines these types; the Ceres family is its
module `actors::ceres`.
- The clearing, `actors::Clearing`: `Leave(n)`, the `n` slots newly gone since the last
  clearing, counted from the first slot still held; or `Whole`, every slot still held. The
  family's leaving drains from the front, so the loader sends only increments.
- The population, `actors::Population`: the version's entries in its order, given in increments
  as the platform places them (`Placed(n)`, then the rest at `Done`), each entry once, each with
  its family (`actors::ActorFamily`, the closed enum of the families the clean models take, with
  an `Other(species)` arm, which the loader refuses as `FamilyNotTaken` on the turn the version
  is chosen); its slot, its index in the population (`actors::ActorSlot`); its place, x and y in
  px; and the family's own parameter. With it travel the run as the families read it, and the
  shared random number as it stands when the increment is given. The run reaches the families
  as `actors::ceres::StationProgress` (the station's stage and Ridley beaten), which the loader
  derives from the run at each giving and keeps no copy of: Ridley beaten from
  `session::progress::Progress`'s defeated bosses, the stage from the run's station stage
  (boss-ceres-ridley §1.3), which the loader's turn reads beside `Progress`. `actors` reads no
  `session` type; the derived `StationProgress` is the one Ridley beaten the families see.
- The station's stage between increments: the run carries it, and
  `actors::ceres::StationProgress` carries it across each hand-over. An increment's answer leaves
  the stage its placing set (a placed Ridley sets `Calm`, boss-ceres-ridley's `PopulationStage`);
  the engine carries it into the run's station stage as it carries a frame's turns' results
  (boss-ceres-ridley §22.4), and the next increment's `StationProgress` is derived from the run
  as it then stands. The loader holds no stage between turns.
- The answer, one for each increment, `actors::FamiliesAnswer` (**to add to `actors`**):
  `Reply(actors::PopulationReply)`, the families' own colours, each a run of colours naming its
  sprite row or rows and its first colour, in the population's order, and the shared random
  number after their draws; or `Unsupported`, when a family refuses a population its rows don't
  show (boss-ceres-ridley's `PopulationUnsupported`). The loader lays a reply's colours
  (`RoomLoadColours`) as it comes, takes the number, and goes on; on `Unsupported` it gives
  `FamilyUnsupported` and holds (`RoomLoadPlacesActors`). Each answer is awaited inside
  `PlaceActors`; no increment is given while one awaits its answer.
- The families' part, a row each: `actors` takes the population, and `actors::population` hands
  each family's entries, with their slots, to that family's module. That dispatch is a row of the
  actors' population mechanism per family, so another family costs one row. Each family answers
  only for its own entries, and a second family's entries never reach the Ceres placing. An
  `Other(species)` entry reaches no family: the loader has refused it as `FamilyNotTaken` when the
  version was chosen, so the dispatch has no refusal of its own.
- What the answer leaves: the actors a family places are `actors`' own State, which the next
  frame's turns read; for the Ceres family, the station's actors in slot order
  (boss-ceres-ridley's `PopulationPlaced`). The loader keeps none of them and no caller
  assembles them.

What is the loader's: the order, the slots, the clearing's increments, the species rows,
laying the reply, carrying the random number. What is the family's is its own spec's: for the
Ceres family, boss-ceres-ridley §22.5 (`PopulationStage`, `PopulationPlaced`,
`PopulationColours`, `PopulationUnsupported`): a door's kind and facing and the colours its
stage gives; Ridley placed or not by the run, and the stage he sets; a vent's facing, mount and
draw; the shaft's overlay, an actor with its own slot; the station's actors its answer leaves
as `actors`' State; and its `Unsupported`, for a mounted vent outside the escape.

**The platform's progress at a cut.** The platform reports `rooms::RoomLoadProgress` itself,
read at the cut from where the actors' part stands: no old slot cleared → `Setup`; the first
`n` slots cleared → `Gone(n)`; the graphics being fetched, or no entry of the population yet
placed → `Graphics`; inside the placing of the population, its first `n` entries placed and
fewer than all → `Placed(n)`; any other cut, or the passage's `Arriving` with its fetching done
→ `Done`. No conversion is needed outside.

**The belongings' owners.** Each `LetGo` is its owner's own clearing: her shots
(weapons-projectiles), the enemy projectiles (the C1 collision and actor specs, per #1441), the
colour effects (world-palette-effects), the animated tiles (no spec yet), the line effects
(world-shaft-entry, done by the loader on the room view). Where the owner's spec does not state
its clearing, that is a gap with that spec as owner.

## 5. The domain specs as rows

| Spec | Its entries | Rows of |
| --- | --- | --- |
| [world-doors](world-doors.md) | §1.5's calls, `Building`, `Arriving` | `PassageLoad`: when each call comes is the passage's; what it loads is this spec's |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftViewStarts` | `RoomLoadSetsUp`: an entrance's rule |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftViewEnds` | `RoomLoadLetsGo` (the split) and `RoomLoadResetsView` (the affine view) |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftDoorSeals` | `RoomLoadSetsUp`: a version's setup, with its first block-script turn |
| [world-landing-load](world-landing-load.md) | all four | `StartLoad`: the preface of every start, the Landing Site's and the new game's station start alike |
| [world-intro-rooms](world-intro-rooms.md) | `ShowIntroRoom`, `PlaceSamusInIntroRoom` | `FlashbackLoad` |
| [world-blocks](world-blocks.md) | `RoomStart`, `DoorCells`, `SlopeCells` | `RoomLoadLaysOutCells` and `RoomLoadSetsUp` give the blocks their start |
| [run-progress](run-progress.md) | `RoomStates` | `RoomLoadChoosesVersion` asks it |
| [boss-ceres-ridley](boss-ceres-ridley.md) | §22.5's `PopulationStage`, `PopulationPlaced`, `PopulationColours`, `PopulationUnsupported`; `ActorsLeave`, `ActorsArrive` | `RoomLoadPlacesActors`: the Ceres family's answer to the population and the clearing |

## 6. Order that matters

### RoomLoadOrder
- kind: mechanic.
- summary: a cut inside a passage's contents turn shows the setup done before the actors, and
  the actors' part in its own order.
- params: none.
- switch: none.
- A cut inside the contents turn → the setup's effects are already visible (world-shaft-entry's
  sealed door and its view), while the actors' part may still be under way [RL-actors-cut,
  RL-setup-order].
- Within the actors' part, a cut shows a prefix of: the old actors gone from the first slots,
  then all gone, then the new actors' graphics fetched with the species rows laid, then the
  first entries of the population placed with their reply's colours laid, then every entry
  placed; her suit's row is still the old one at every such cut [RL-actors-cut-early,
  RL-actors-cut-graphics, RL-actors-placed-cut, RL-actors-cut].
- A load saved and restored at such a cut goes on from where it stood, giving only the
  entries not yet given [RL-actors-cut, RL-actors-placed-rest].
- The build turn's parts are all visible at one cut; so are the tiles turn's [RL-passage-build,
  RL-passage-tiles].
- checked: constructed (the records' interrupted cuts in the escape shaft witness the setup
  before the actors).

Beyond these, the order of the contents turn's parts is not visible at a cut on the records
held (Open questions), apart from the colours' layering (`RoomLoadColours`), which the colours
show once the screen is lit.

## 7. Open questions

These are this spec's gaps, each with its owner; [the gaps notes](world-room-loader.gaps.md)
hold the evidence.

1. A start's version when the version's condition is an entrance: no recorded start loads a
   room whose versions read the entrance. Owner: this spec, on a record.
2. The order of the contents turn's parts other than the setup and the actors: no recorded cut
   falls between them. Owner: this spec, on a record.
3. How the screen comes up after a start: not stated here. The original brings it up as the
   passage's brightening does; the arrival records should witness it. Owner: world-doors'
   `TheFades`.
4. The start places: the named starts load once the importer writes the content's start
   places (§ The content); until then both map to none and are `UnsupportedStart`. Owner: the
   importer. `Elsewhere` is `UnsupportedStart` until the save-file and import side maps a save's
   start place. Her place at a start has no receiving type yet: owner samus-movement.
5. The room's music has no content yet, and its request is the music-request spec's (#1438);
   the room's effects have no content and no receiving type yet. Owners: `sound` and
   world-haze, world-quake; the haze's colour after Ridley is beaten is world-haze's.
6. Elevators, and the door into another area, are later pieces of R1 and later rows of
   `Passage`. Owner: R1.
7. The placements and the cells: the screens take their kinds at the build turn and the
   placements their places at the contents turn. The records cannot tell the two turns apart;
   this order rests on the original. Owner: this spec, on a record.
8. A start's suit row: the start lays her suit's row as a passage does; no record settles it.
   Owner: this spec, on the arrival records.
9. A start running its entrance's rule: decided, the start runs the rule of its entrance's
   doorway, a request's doorway or its start place's, as the original's start runs its entry's
   door. The new game's station start is the recorded start that witnesses it: its doorway's
   rule is the shaft's entry rule. Game builds that start with no entrance, so no comparison has
   yet read it. Owner: this spec, on the new game's arrival records.
10. What the animated tiles' clearing is: owner the animated tiles' later spec. When a
    mounted vent may be placed beyond the escape shaft is boss-ceres-ridley's `Unsupported`.
11. When the HUD's room changes on a passage: this spec reads it as the build turn's cut
    (`RoomLoadMapsRoom`), as the original's room loading sets the HUD's room fields there; game
    changes it when the doors hand back to play. **Unconfirmed**: no record was read for it.
    The gaps notes name the record fields that settle it. Owner: this spec, on the passage
    records.
12. The platform's progress at the boss room's placing: the reading is `Placed(1)` on the
    boss record's frame 183 (Ridley's slot placed, his door's not) and `Done` on frame 184.
    **Unconfirmed**: no record was read for it; the gaps notes name the fields. Owner: this
    spec, with boss-ceres-ridley's S-arrive-ridley-first.
13. Where the run's station stage lives: the loader's turn reads it beside
    `session::progress::Progress`, which holds no stage, and derives
    `actors::ceres::StationProgress` from both at each giving (§4). The engine carries the stage
    beside `Progress` until P1 gives it a place in the run. Owners: boss-ceres-ridley and P1.
14. Two copies of the screens' kinds: the loader hands the room's screens to `tilemap` and, as
    `camera::Room`'s run, to the camera. A scroll placement changes `tilemap`'s alone, so the
    camera's copy can go stale within the room. Which owner keeps the one copy the other reads
    is not stated. Owners: the camera and world-blocks.
