# The room loader: one mechanism for every room load

Mechanisms: render::palette, types::room_cell, types::suit

The [room loader vectors](../../scenarios/vectors/world-room-loader.toml) cover single loads and
screen history continuations.
## Header

**The mechanism.** A room load turns the world from the room she was in (or none) into a
destination room: the cells she meets, the screens the view may show, the colours the screen
heads for, the room's actors, effects and music, and the view's settings. Every play load
makes the same parts of the room ready (§2), all in one turn: a passage's on the passage's one
load, a start's once its preface is ready (§3). Within the turn no order is the spec's but the
rules §6 states, each one the player can see. A flashback's room is a load of its
own, with its own small state (`FlashbackLoad`). A domain whose behaviour is a room load states
its rows of this mechanism and no load sequence of its own (§5).

**What the player meets.** A passage's load happens while the screen is dark, on the frame of work
before the view sets off (world-doors' `Building`): from the slide's first frame the view slides
into the whole new room on the dark colours, she and the room's actors are still, and the screen
comes up on it (world-doors' `TheFades`, `WhatRuns`). Its actors first act on the fade in's first
frame (world-doors' `WhatRuns`, `Brightening`), and she moves when play goes on after it. The
passage asks for the room's music on its own frames (world-doors' `Arriving`, `Landing`). The
room's actors take their draws at `Arriving`'s `Population` opportunity
(`RoomLoadPlacesActors`). Of the
load itself the screen shows only her beam's colours, which the screen takes at once
(`RoomLoadColours`). However many frames the original's work takes, the frames are the passage's:
the slide runs on, and nothing of the room's contents shows before the fade in.

**Area crate.** `rooms`. The loader is a module of `rooms`, beside the doors, the shaft entry,
the intro rooms and the landing load, whose load sequences become its rows (§5).

**What it reads, each in the crate that receives it.**
- A passage's load: the passage report's `load`, the doorway it names (`types::DoorwayId`); the
  passage owns when it comes (world-doors §1.5). A load the loader refuses is a fault of the
  frame: the engine reports it and plays no further frame, so the passage never slides into a room
  that is not whole.
- A start's request: `rooms::RoomLoadRequest`. Either a room, a `rooms::RoomId` the content
  holds, with its entrance: a doorway into that room or one of the room's start places, counted
  from 0 to the room's start places less one (the content gives the count); or a named start,
  `types::NamedStart`: `LandingSite`, `StationStart` (the new game's station start) or
  `Elsewhere` (a save's own start place). The content's named starts map each to a room and
  start place (§ The content), so no caller chooses the room. world-landing-load's own
  destination is that spec's; a caller turns it into this type.
- A start's preface: world-landing-load's `LoadProgresses` phase. Every start waits on its
  preface, the new game's included.
- When the passage's load comes: on the frame its turn is ready (world-doors' `PassageTime`,
  borrowed timing until T1). The loader reads no progress of the platform's work: every part is
  ready together on that frame.
- Which version of the room loads: run-progress's
  [RoomStates](run-progress.md#roomstates), asked with `session::progress::EnteredRoom` and
  answered with `session::progress::Version`.
- The loader's content (§ The content): rooms, versions, doorways, start places, tilesets,
  species' colours, her colours, slope shapes and the flashbacks' rooms, read where game's content
  loader gives it.
- The carried run supplies version conditions and her switched-on beams and suit through
  `session::progress::Progress`.
- The installation's `play::RoomEntry` receives the preceding playable room's live
  `tilemap::Screens` for world-blocks' [RoomStart](world-blocks.md#roomstart). The round adds a
  runtime
  start input that admits absence before a playable room has left kinds. A scoped start
  with earlier play supplies its carried run. Each version supplies its own
  `tilemap::ScreensAtStart` as content.
- The suit at the load opportunity is the `types::suit::Suit` through
  [EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin).
  The loader selects the `render::SeenColours` row from
  the loader's content.
- The room setup supplies an `effects::haze::HazeColour` for versions that place haze.
- Actor placement returns the new population and an `actors::PopulationReply` with its colours,
  draw count and music requests. A missing answer means `FamilyUnsupported` (§4).

**What it gives, each in the crate that receives it** (§4 states each exchange):
- the blocks (`tilemap`): `tilemap::RoomCells`, `tilemap::RoomContent`,
  `tilemap::ScreensAtStart` and `tilemap::SlopeShapes` with the room built, and
  `tilemap::Placement` in order with the contents (world-blocks'
  [RoomStart](world-blocks.md#roomstart): `tilemap::State`'s start of the screens with the room
  built and of the placements with the contents);
- the camera: `camera::Room` (the checked size and aim heights) and a room built, the
  camera's `room_built` lead change (world-camera's `TheLeadSetting`). Each follow borrows the live
  screen kinds from world-blocks after that turn's block work;
- the passage: the room's `rooms::doors::DoorCell` list, with the room built. The
  `rooms::doors::RoomLoadCompletion` also carries the population's pending draw count.
  The doorway's `rooms::doors::Arrival` is not the loader's: the passage takes it from the door
  she touched
  before it asks for the room (world-doors' `Squaring`);
- the shaft entry: its room view (`rooms::shaft_entry::state::RoomView`), its door placement,
  and the room's packed slopes (§ What the load leaves);
- the room's working current and goal colours, `render::Palettes`, at a passage and a start.
  [RoomLoadColours](#roomloadcolours) states when the screen takes them. Each set belongs to
  the room's tiles, her beam, her suit, the
  flashing sprites, the common sprites, each species of the room, and each family's own colours
  (`RoomLoadColours`), each named by its owner, `render::palette::ColourOwner`: `Tiles`,
  `Beam`, `Suit`, `Flashing`, `Common`, or `Actor(n)` (`render::palette::ActorOwner`), an owner
  the content names for a species or a family's own colours, `n` the content's owner id, from 0
  to the content's actor owners less one and independent of the set the owner takes. `render`'s
  content holds which set each owner takes (`render::palette::OwnerSets`). `Beam`, `Suit`,
  `Flashing` and `Common` each take one of eight `render::palette::SpriteSet`s, numbered 0 to 7.
  `Tiles` takes all eight sets of the room's tiles. Each `Actor` takes a
  `render::palette::ActorSet`, either one `SpriteSet` or one of the eight
  `render::palette::TileSet`s. `render` owns two rules: owners
  that share a set show the colours laid last, and an owner's colours are the colours its set
  shows, which `render` lays where the set shows them (MECHANISMS' `render::palette` row);
- the haze: the colour in which the room places a haze, `effects::haze::HazeColour`;
- the HUD: `hud::Room` and the area, `types::Area`;
- the actors: the new room's population, `actors::Population` (its entries
  `actors::PopulationEntry`, each with its family `actors::ActorFamily`, in the population's order),
  whole, with the number the families draw from (§4). Its giving is the old room's
  actors' going. They all go as the population is given. `actors::population` owns admission
  and placement order. The station roster follows boss-ceres-ridley §22.5.
- a start's places: her place in the room, a gap with samus-movement as owner (no receiving
  type yet); the view's place, `camera::ViewPosition` (world-camera);
- the room's music, to the passage, with the room built: `rooms::doors::RoomMusic`, **which the
  round adds** to `rooms::doors`, the passage's module: the version's set (`sound::MusicSet`,
  or none) and its track (`sound::MusicHeard`, the music-request mechanism's track or silence,
  or none), as the content holds them (`RoomLoadAsksMusic`). The passage asks for them on its
  own frames (world-doors' `Arriving`, `Landing`); the loader asks for nothing;
- what the old room leaves behind: one `LetGo` cue per belonging, each its owner's own clearing
  (`RoomLoadLetsGo`);
- the platform's uploads, named with the tiles: the tileset by its `rooms::TilesetId` (its
  tile sheet and door tiles) and the version's starting tile patches by their content ids; the
  bytes are the platform's;
- the door cap behind her: an event naming the doorway she came in by; what the cap is and
  where it goes is world-blocks' (a gap, owner world-blocks);
- the room's effects (world-haze, world-quake): **no receiving type yet** (Open questions).

**Leaves to others.** When the passage's load comes, and when and whether its set and track are
asked for (world-doors). Which music a start asks for, and when (the start's own spec; Open
question 5). The old room's line effects at a passage, which end as the passage takes its
arrival (world-doors' `Squaring`, world-shaft-entry's `ShaftViewEnds`). What a version's setup and
an entrance's rule do (world-shaft-entry and later setup specs). How each block placement takes
its place (world-blocks). What each actor family does once placed (its own spec). Which version
loads (run-progress). The tiles' and maps' bytes in video memory and the time each upload takes
(the platform, T1, E2). The music's own timing (U1). The landing load's preface (world-landing-
load). The fades (world-doors' `TheFades`). How the screen shows the shaft's turned view (the
display, E4, world-shaft-entry's Out of scope).

**Boundary.** A load refuses rather than doing less: the turn that meets one of these gives its
typed refusal, `rooms::RoomLoadRefusal`, and changes nothing (`RoomLoadRefuses`); the families'
answer included, every refusal is met before the turn changes anything. Where a turn meets more than
one, it gives the first in this list's order. A refusal another owner's result gives is that result,
carried in the refusal as its owner gives it; the loader restates none of its owner's conditions,
and where one owner's result can name more than one fault, the first that owner's result gives is
the turn's. Content preparation checks each version's fixed geometry once in the list's
order and keeps the result with that version. It checks the preset's extent, camera
geometry, room screen size, placements, packed slopes, and `tilemap`'s door contacts in cell
order (row by row from the top left); then the door cells' list in cell order. The load reads
the selected version's result and asks the families last. Live screen history enters at
installation, using the prepared dimensions and the chosen version's content. Each load
of that version reuses its prepared result. A door cell `tilemap` refuses anywhere in the room is
given before an exit to an unknown doorway at an
earlier cell:
- `UnsupportedStart`: a named start the content maps to no room and start place (`Elsewhere`
  always: owner the save-file and import side);
- `UnknownDoorway`: the passage's doorway, the start's doorway or its start place's doorway is
  not in the content;
- `UnknownRoom`: the doorway's or the request's room is not in the content;
- `DoorwayIntoOtherRoom`: a start's doorway, or its start place's, leads into another room;
- `UnknownStartPlace`: the request's start place is not one of the room's;
- `UnknownVersion`: the chosen version is not one of the room's;
- `UnknownTileset`: the version's tileset is not in the content;
- `UnknownSpecies`: a species of the version's list has no colours in the content;
- `UnknownColourOwner`: an owner colours are laid over has no set in `render`'s content
  (`render::palette::OwnerSets`): a species' owner in the version's list, checked as the version
  is chosen; or an owner the families' reply names, checked with the families' answer
  (`RoomLoadPlacesActors`);
- `ScreensNotRoomSize`: a preset version's own screens are not `w × h` for the room's size;
- `CameraRoom`: the camera's geometry check refuses the version's dimensions or the number
  of supplied kinds for its own rows. It carries `camera::RoomError`;
- `ScreensNotHeld`: `tilemap::ScreensSize` refuses the room's size (at least one
  screen across and down, at most 50 positions in the room);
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
- `NoBeamColours`: the content has no beam colours for the beams she has switched on, Charge
  aside;
- `PartNotTaken`: a placement is of a part no clean model takes yet (world-blocks' gaps);
- `FamilyNotTaken`: the population holds an entry whose family is `actors::ActorFamily`'s
  `Other { species, parameters }` variant, which retains both placement parameters;
- `FamilyUnsupported`: the families answer the population `Unsupported`
  (`RoomLoadPlacesActors`), asked after every check above has passed.

Content refused where it is imported never reaches the loader.

**Old code replaced.** `crates/game/src/production/room_loading.rs` (its version choice, cell,
screen, placement and slope assembly, colour layering, actor placing, map room and start), the room
assembly in `crates/game/src/production/played/intro_rooms.rs` (`Room::new`), the load sequencing in
`crates/game/src/production/played/passage.rs` (`load_with_overlay` and `Loaded`, and the
load cues it hands the loader), the new game's
room start in `crates/game/src/production/played/start.rs` (the station start, through
`room_loading::start`), and the load choices in `crates/game/src/production/played/room_video.rs`,
`room_bg1.rs` and `room_palette.rs`. Game encodes uploads, tilemap words and scroll registers.
`crates/game/src/exact/encode/room/shaft.rs` owns the shaft background uploads.
The haze row replaces the room setup's presence and
colour selection in `crates/game/src/production/shaft_entry.rs` (`State::fetched`).
`crates/game/src/production/played/landing_site.rs` runs only the landing load's preface
(world-landing-load), so the `LandingSite` start replaces no game code.

**Notation.** Colours are named by their owner (`render::palette::ColourOwner`): the room's
tiles (the tileset's), her beam, her suit, the flashing sprites, the common sprites, a species,
a family's own. An owner's colours are the colours its set shows. Which set an owner takes,
that owners sharing a set show the colours laid last, and where in its set an owner's colours
show are `render`'s (MECHANISMS' `render::palette` row). A turn is the passage's load or
one start; a cut is a frame the records compare.

### What the loader remembers

Nothing between turns. A play load is one turn: it reads its request (the passage's doorway, or
a start's request) and the owners' state as they stand, and hands every quantity it sets to its
owner, which keeps it (§ What the load leaves). Every value of the exchanges (§4) is carried,
saved and restored with its owner's state. A flashback's load is its own (`FlashbackLoad`).

### What the load leaves

The room state a play load sets in its turn, and the owner it is handed to, which keeps it.
Nothing else of the room changes. Each value handed over is carried, saved and restored with its
owner's state.

| Room state | Handed to, which keeps it |
| --- | --- |
| the room's id, `rooms::RoomId`, and its version | the request's doorway or start names the room, and the run chooses the version in the turn; the loader keeps neither |
| the doorway she came in by, or the start's entrance | the request's; the passage keeps its own held door |
| the cells, the door exits and the slopes resolved | `tilemap` (`tilemap::State`, `tilemap::RoomContent`) |
| the room's packed slopes, which the shaft's turning reads | the shaft entry: `tilemap::PackedSlopes` (world-shaft-entry states no row for it: a gap) |
| the screens' kinds | world-blocks keeps `tilemap::Screens` for camera following and the next play load |
| the camera's room, a room built | the camera receives the prepared size and aim heights in `camera::Room` and the room built as its lead change. Each follow reads the live screen kinds from world-blocks |
| the door cells | the passage: `rooms::doors::DoorCell` list |
| the room's music, its set and track | the passage: `rooms::doors::RoomMusic` |
| the HUD's room and area | the HUD: `hud::Room` and `types::Area` |
| the tileset, `rooms::TilesetId` | the platform, named for its uploads; nothing kept |
| the room's tile colours, heading for | render (the colours by owner, §4) |
| the block places, emptied | `tilemap` |
| the placements' places | `tilemap` |
| the shaft entry's view and door placement | the shaft entry |
| her beam's, her suit's, the flashing and common sprites', each species' and each family's own colours | render (the colours by owner, §4) |
| the population | `actors` (each family keeps its own actors) |
| the shared random number at a start, stepped once per number the families drew | the run's `shared_random::RandomSequence` |
| pending draws at a passage, `actors::PopulationReply::draws` (§4) | the passage keeps them with `rooms::doors::RoomLoadCompletion`; `RoomLoadPlacesActors` reads them at `Population` |
| her place and the view's place, at a start | her place: no receiving type yet (a gap, owner samus-movement); the view's: the camera, `camera::ViewPosition` |
| the door cap behind her, at a passage | an event naming the doorway; world-blocks places it (a gap, owner world-blocks) |

### The content

The loader's content is the table an importer writes from the room assets. Each quantity is
stated once.

| Table | Each row holds |
| --- | --- |
| rooms | its id; its area; its map place, `(x, y)` in map cells; its size, `w × h` screens, the one statement of it; its two aim heights in px; its conditional versions in order, each with its run-progress condition; its usual version; its start places in order |
| versions | its cells; its terrain cells (each cell, shape number, flip and flag); its door exits (`tilemap::RoomContent`); its screens at start, the kinds only: a table of 50, or the room's own `w × h`; its block placements in order; its tileset; its starting tile patches; its species list in order (each species with its colours' owner, a `render::palette::ColourOwner`; the set the owner takes is `render`'s content, which the importer writes); its population in order (each entry its family, `actors`' closed enum with an `Other(species)` arm; its place, x and y in px; and the family's own parameter); its setup (none, or the shaft's setup with its version and the top cell of its door); its music: its set (none, or a set) and its track (none, silence, or a track) (`RoomLoadAsksMusic`); its effects (later) |
| doorways | its id; the room it leads into; its rule (world-shaft-entry's rules, or none); whether the items show dark beyond it, which the passage reads through each door cell's leads (world-doors) |
| start places | its room and number; the doorway it enters by, or none; her place and the view's place in the room |
| tilesets | its id; the room's tile colours, eight sets; its tile sheet and its door tiles, which the platform uploads |
| species colours | each species' colours |
| her colours | her beam's colours for each set of beams switched on; the power, varia and gravity suits' colours; the flashing sprites' colours; the common sprites' colours |
| slope shapes | world-blocks' `SlopeCells` shapes |
| flashback rooms | world-intro-rooms' two rooms' cells |

**Named starts.** A start may be asked by name; the content maps each name to a room and a start
place, so no caller chooses the room. A name the content maps to none is `UnsupportedStart`.

| Named start | Room and start place |
| --- | --- |
| `LandingSite` (`types::NamedStart::LandingSite`) | the Landing Site room and its landing start place, the one the gunship lands at |
| `StationStart` (`types::NamedStart::StationStart`), the new game's station start | the station's elevator shaft room and the start place the new game begins at: she enters by the one doorway into the shaft room, the one from the hall before it, whose rule is the shaft's entry rule; her place is 128 px across and 72 px down, the view's place `(0, 0)` |
| `Elsewhere` (`types::NamedStart::Elsewhere`) | none: a save's own start place, which the content does not map (`UnsupportedStart`; owner the save-file and import side) |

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
- summary: the load names the version's music, its set and its track, for the passage to ask
  for; the loader asks for nothing itself.
- params: none.
- switch: none.
- A passage's load, or a start load → the room's music is the version's: its set, a
  `sound::MusicSet` or none, and its track, a `sound::MusicHeard` (a track, or
  silence) or none, as the content holds them [RL-music-named, RL-music-silence, RL-music-none,
  RL-passage-whole, RL-start-whole].
- A version's none says the music goes on as it is: no set, or no track, is asked for by it.
  Silence is a track the room asks for, which stops the music [RL-music-silence].
- The room's music is handed to the passage with the room built. Its set and track are the
  version's own imported content. A version may name either independently. The passage asks for it
  (world-doors' `Arriving` for the set, `Landing` for the track), on its frames, whatever frame
  the room was loaded on. At a start the loader names it and asks for nothing: which music a
  start asks for is the start's (Open question 5) [RL-start-whole].
- checked: oracle (the 17 cached passages: twelve rooms name neither, three a track and no
  set, one the set and track already playing, one a set and silence); constructed.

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
- summary: the room's colours are laid by owner in one order; where `render` puts two owners
  in one set, both show the colours laid later (`render`'s rule).
- params: none.
- switch: none.
- The tileset gives the room's initial goal colours for its tiles (`RoomLoadFetchesTiles`).
- Each owner's colours, a species' and a family's included, are the colours its set shows;
  `render` lays them where the set shows them [RL-colours-layered].
- A passage's load, or a start load → the room's goal takes the colours of her equipped
  beams, the flashing sprites and the common sprites. The room's working current colours
  also take her beam colours [RL-passage-whole, RL-colours-layered].
- Her beam's colours are those of her beams other than Charge: Charge switched on changes none
  of them, so Wave and Charge show the Wave beam's colours [RL-colours-charge].
- The same, then → each species of the version's species list lays its colours, in the list's
  order [RL-colours-layered, RL-colours-overlap].
- The same, then → each family's own colours, as the families' reply gives them, are laid over
  the owner each names, in the reply's order [RL-colours-layered, RL-colours-overlap].
- The same, last → lay the colours for the suit selected by
  [EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin)
  over `render::palette::ColourOwner::Suit` [RL-colours-overlap, RL-colours-suit,
  RL-passage-whole].
- A family replies with colours for an `Actor` whose set is a tile set → lay those colours
  over the tileset's goal colours for that set, starting at colour 1. Keep colour 0 and any
  colours beyond the reply. The sprite set with the same number keeps its own goal colours,
  and the reply leaves the working current colours for both sets as they stand after her
  beam colours are laid. A reply over a sprite set applies the same rule to its goal colours
  [RL-family-tile-set, RL-family-sprite-set-control].
- So the screen comes up on the colours laid last in each set: by `render`'s rule, a species
  that `render` puts in her suit's set shows her suit's colours, and two species in one set show
  the later one's, with the family's own colours over them [RL-colours-overlap].
- A passage load → the screen takes her beam colours at once, while the room is dark
  [RL-passage-whole].
- A blanked start → changes to the working current colours occur under the blank
  [RL-start-whole].
- A scoped new-game start → the loader updates the working colours and leaves the room's
  goal for Arrival. [ANewGameBegins](screens-arrival.md#anewgamebegins) owns when the
  renderer takes the new picture [RL-start-whole].
- checked: constructed.

### RoomLoadFetchesTiles
- kind: mechanic.
- summary: the version's tileset gives the room's look and its tile colours.
- params: none.
- switch: none.
- A passage's load, or a start load → the colours the screen heads for first take the
  tileset's colours, before any actor-owner colours on those tiles (`RoomLoadColours`).
  The working current tile colours stay as they were [RL-passage-whole, RL-start-whole].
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
- A passage's load, or a start load → the cells are the version's, row by row from
  the top left at the room's width in cells, `16 × w` for a room `w` screens across; each
  terrain cell takes its resolved geometry (world-blocks' `SlopeCells`); each door cell names
  its room-local door place, and each door place its exit (world-blocks' `DoorCells`); the
  shaft entry's packed slopes are the cells' slopes [RL-passage-whole, RL-start-whole].
- The same → the screens take their kinds from world-blocks'
  [RoomStart](world-blocks.md#roomstart). An opening without a preceding play room
  supplies no previous kinds, including after either flashback or Flight. A passage
  supplies the preceding play room's live kinds, including changes from its block turns.
  A scoped continuation can supply the kinds carried at its seed
  [RL-first-preset, RL-first-table, RL-smaller-preset-open, RL-retained-room-resume,
  RL-scroll-kept-by-smaller-preset].
- The same → the camera is handed its `camera::Room` with the checked size, the version's
  two aim heights and a room built. For each follow it reads the live kinds in
  `tilemap::Screens`, including any scroll change that has run
  [RL-passage-whole, RL-start-whole, RL-screens-table, RL-screens-preset,
  RL-smaller-preset-closed, RL-table-replaces-history, RL-flashbacks-keep-history,
  RL-scroll-cell-runs, RL-scroll-cell-held].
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
- A passage's load, or a start load → the old room's block places are emptied
  (the loader's: `tilemap`'s placements then take places in an empty set); and the loader cues
  `LetGo` for the enemy projectiles, the animated tiles, the colour effects and her shots in
  flight, each its owner's own clearing [RL-passage-whole, RL-start-whole].
- A start load → its line effects go as well [RL-start-whole]. At a passage they have gone
  already: the passage gives its line-effects end to the old room view as it takes the arrival
  (world-doors' `Squaring`, world-shaft-entry's `ShaftViewEnds`).
- checked: constructed.

### RoomLoadMapsRoom
- kind: mechanic.
- summary: the HUD's map learns the room's place and size.
- params: none.
- switch: none.
- A passage's load, or a start load → the HUD's room is the room's map place
  `(x, y + 1)` in map cells and its size in blocks, `16 × w` across and `16 × h` down, and its
  area is the room's area [RL-passage-whole, RL-start-whole].
- The HUD's room changes on the load's cut, while the screen is dark, not on the frame the
  passage hands back to play. **Unconfirmed**: Open question 11.
- checked: constructed.

### RoomLoadPlacesActors
- kind: mechanic.
- summary: the old room's actors go, and the version's population is handed to the families
  whole, in its order; they answer in the same turn with their own colours, or `Unsupported`.
- params: none.
- switch: none.
- A passage's load, or a start load → the population is given, every entry once, in
  the population's order, with the number the families draw from; each entry is
  its family, its place and the family's own parameter. The giving is the old room's actors'
  going: they all go as it is given [RL-actors-order, RL-start-whole, RL-passage-whole].
- A passage's load → the families draw from the shared random number at the passage's
  `Population` opportunity (world-doors' `Arriving`). The passage gives the number
  of work starts (`rooms::loader::PopulationWorkStarts`, 1 to 65,535 starts)
  from its load to that opportunity, excluding the load's own start and
  including the work that reaches the opportunity. The projection admits a passage
  that carries the sequence from `Building` to the first `Population` opportunity.
  Every opening after the load through that opportunity uses the carried sequence.
  Only the admitted, counted `Began` openings in [RoomClock](room-work.md#roomclock)
  draw, once per start, and each `Continues` opening holds the number. The first
  `Population` opportunity is the next consumer. The load's own opening may take an
  admitted supplied sequence.
  Prepare the families' number by projecting one draw per counted start from
  the load's number after its own opening draw. Leave the shared number as that
  draw left it [RL-actors-order, RL-passage-whole, RL-population-work-starts,
  RL-population-commit-held, RL-population-commit-same-cut].
- A family giving a placement music request → hand its `sound::MusicRequest` to the passage
  with the new population, in population order. The passage gives it to the music queue at
  the population's opportunity (world-doors' `ArrivingMusic`), which may be later than the
  turn that built the room [RL-placement-requests-ordered]. A start's requests have their
  own timing (Open question 5).
- A start load → the number the families draw from is the shared random number as the start's
  turn holds it [RL-colours-overlap, RL-start-whole, RL-actors-draw-start].
- The population's order is the room's actors' own order from then on: the first entry acts
  first and draws first, one family's rule at a time; the family draws, the loader gives the
  order and the number (boss-ceres-ridley's `PopulationPlaced`) [RL-actors-order,
  RL-colours-overlap].
- The families' reply → lay its colours (`RoomLoadColours`) and take the draw count
  [RL-actors-order, RL-colours-overlap, RL-colours-layered].
- A start load with a reply → advance its shared number once per reported draw within
  the load [RL-start-whole, RL-actors-draw-start].
- A passage load with a reply → give the count of pending draws to the passage, whose live
  random sequence continues to take the work-start draws
  [RL-actors-order, RL-passage-whole, RL-population-commit-held].
- A cut first reaching the passage's population placement opportunity → report
  the pending count and clear it. For a passage prepared by this rule, the shared
  number at this opportunity, after any opening draw on this cut, is the number the
  families were given. Advance the carried number once per reported draw. The
  resulting number is the families' last draw.
  With a zero count it holds at its value after the opening
  [RL-population-commit-held, RL-population-commit-same-cut, RL-population-legacy-ready].
- A cut before placement → keep the pending count. A repeated report of
  placement spends nothing. A restored passage carries the count and progress
  through those cuts [RL-population-commit-held, RL-population-legacy-ready].
- The answer `Unsupported` → the turn gives `FamilyUnsupported` and changes nothing: no part of
  the room is made ready, no actor goes and the shared random number stays [RL-family-unsupported].
- The families' reply names an owner that has no set in `render`'s content → the turn gives
  `UnknownColourOwner` and changes nothing [RL-refuse-reply-owner].
- An entry placed → its own vectors check its behaviour. See boss-ceres-ridley §22.5 for the
  station roster and [actor-shutter](actor-shutter.md) for the supplementary slot.
- checked: oracle (the 17 cached passages' terminal placement numbers and all 27 initial
  vent waits from them; the three vent populations commit on interrupted placement cuts
  during Ceres's return); constructed.

### RoomLoadRefuses
- kind: mechanic.
- summary: a load that meets content it cannot load whole refuses on that turn and changes
  nothing.
- params: none.
- switch: none.
- A play load's turn → before it makes anything ready, it checks the passage's doorway and its
  room, or the request's room and entrance, then the version it chooses and everything the
  version names, then the families' answer (the Boundary's list). One fails → the turn gives that
  refusal and changes nothing. Where more than one fails, the first in the Boundary's order is
  given
[RL-refuse-doorway, RL-refuse-passage-room, RL-refuse-room, RL-refuse-start-doorway,
  RL-refuse-start-place-doorway, RL-refuse-start-other-room, RL-refuse-start-place,
  RL-refuse-tileset, RL-refuse-species, RL-refuse-owner, RL-refuse-screens, RL-refuse-camera,
  RL-refuse-screens-held, RL-refuse-passage-version, RL-refuse-placement,
  RL-refuse-slope-shape, RL-refuse-slope-outside, RL-refuse-door-mark, RL-refuse-door-place,
  RL-refuse-exit, RL-refuse-exit-doorway, RL-refuse-beams, RL-refuse-part, RL-refuse-family,
  RL-refuse-door-order, RL-refuse-placement-first].
- Preparation checks each version's geometry and keeps the result until a load selects that
  version. At load time the loader checks the tileset, species and their colour owners before
  it uses that result. It checks the beam, parts, families and reply afterwards. Geometry
  checks follow the Boundary's order. Door contacts over every cell come before the door
  cells' list, so a cell without a mark later in the
  room is given before an exit to an unknown doorway earlier in it [RL-refuse-camera,
  RL-refuse-screens-held, RL-refuse-slope-shape, RL-refuse-slope-outside, RL-refuse-door-mark,
  RL-refuse-door-place, RL-refuse-exit-doorway, RL-refuse-door-order,
  RL-refuse-placement-first].
- A named start the content maps to no room and start place → `UnsupportedStart`
  [RL-refuse-elsewhere].
- The families' answer `Unsupported` → `FamilyUnsupported`, asked last, after every check
  above (`RoomLoadPlacesActors`) [RL-family-unsupported].
- A species' owner with no set in `render`'s content → `UnknownColourOwner`, as the version is
  chosen, after `UnknownSpecies` [RL-refuse-owner]; an owner the families' reply names with no
  set → `UnknownColourOwner`, with the answer (`RoomLoadPlacesActors`) [RL-refuse-reply-owner].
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
- A passage's load, or a start load → the affine view is disabled, everything else of
  the view kept, as world-shaft-entry's `ShaftViewEnds` states [RL-passage-whole,
  RL-start-entered-by].
- checked: constructed (world-shaft-entry's R-exit-built and C-view-across-build check the
  view itself).

### RoomLoadSetsUp
- kind: mechanic.
- summary: the version's block placements take their places, then the entrance's rule and the
  version's setup run.
- params: none.
- switch: none.
- A passage's load, or a start load → the version's placements take places in the
  version's order (world-blocks' `RoomStart`); then the rule of the entrance's doorway runs (at
  a start, the request's doorway or its start place's); then the version's setup runs
  [RL-passage-whole, RL-setup-order, RL-start-whole, RL-start-place-rule].
- A rule or a setup the load runs → it does what its own spec states (world-shaft-entry's
  `ShaftViewStarts` is an entrance's rule, its `ShaftDoorSeals` a version's setup), on the
  cells the placements left: a setup that changes a placed cell leaves the setup's kind there
  [RL-setup-order].
- A play load whose version places a Ceres haze and whose run has Ceres Ridley undefeated →
  place a blue haze [RL-haze-blue, RL-haze-sealed].
- The same load with Ceres Ridley defeated → place a red haze [RL-haze-red, RL-haze-unsealed].
- A play load whose version supplies no Ceres haze → place none, regardless of progress
  [RL-haze-none, RL-haze-none-defeated, RL-haze-seal-only].
- The room's haze is part of its setup on the load's turn and independent of whether its setup
  seals the door. The Ceres setup reads Ridley's defeat status from the same snapshot used for
  actor placement. [Ceres haze](world-haze.md) takes the chosen colour and runs its fade.
- The shaft's setup run by a passage → its first block-script turn is the blocks' run the
  passage runs as the slide ends (world-doors' `Arriving`, `WhatRuns`; world-shaft-entry's
  `ShaftDoorSeals`) [RL-setup-order].
- The shaft's setup run by a start → its first block-script turn is later: the first frame of
  play after the start [RL-start-version].
- A passage load → the door cap closing behind her is placed after the setup, at the door cell
  of the doorway she came in by (world-blocks, W2) [RL-passage-whole].
- checked: constructed for setup order and oracle for the room's haze.

## 3. The kinds of load

A kind says when its one turn comes. A passage's turn is the passage's load, on the frame of
work before the view sets off (world-doors §1.5, `Building`); a start's comes once its preface is
ready. Either way every part of §2 is ready together on the turn's frame, and the loader keeps
nothing after it.

| Kind | Destination | Its turn | Ends in |
| --- | --- | --- | --- |
| `Passage` | the load's doorway | the passage's `load` (`PassageLoad`) | the passage's `Landing`, then `TheFades`' brightening |
| `Start` | the request's room and entrance | once the preface is `Ready` (`StartLoad`) | the screen coming up, which Open question 3 leaves open |

Within a turn no order is the spec's but the rules of §6: a turn's
vectors read the turn's end. The original's start makes its parts ready in another order than a
passage (it places the actors before it runs the setup); no cut falls inside a start and no
family reads the view or the cells the setup leaves, so the two orders show the same room. A
family that read the view (as a mounted vent's mount might, boss-ceres-ridley's gap) would tell
them apart, and that order would then be a rule of §6 with its own vector.

World-landing-load's `Pending`, `Sprites` and `Ready` are a start's preface; a later repair lane
states them as this mechanism's rows without changing that spec's behaviour.

### PassageLoad
- kind: mechanic.
- summary: a passage's room is whole on the frame the passage asks for it.
- params: none.
- switch: none.
- The passage's `load` (its doorway) → every part of §2 is ready in that turn: the doorway's room,
  its version, the view reset, its cells, screens and door cells, the camera's room and the
  map's, its tiles and tile colours, the old room's belongings let go, the placements, rule and
  setup, the colours and the actors with the families' answer (`RoomLoadChoosesVersion`,
  `RoomLoadResetsView`, `RoomLoadLaysOutCells`, `RoomLoadMapsRoom`, `RoomLoadFetchesTiles`,
  `RoomLoadLetsGo`, `RoomLoadSetsUp`, `RoomLoadColours`, `RoomLoadPlacesActors`,
  `RoomLoadAsksMusic`) [RL-passage-whole, RL-actors-order, RL-screens-table].
- The room's actors draw at world-doors' population placement opportunity (`Arriving`).
  The passage's work schedule gives the distance from load to placement
  (`RoomLoadPlacesActors`) [RL-actors-order]. The load prepares the population and its replies.
  The passage gives the placement music and the pending draw count at that opportunity,
  including on a restored cut [RL-population-commit-held, RL-population-commit-same-cut].
- So from that frame on the room is whole: the slide shows it, and her placing, the blocks'
  run as the slide ends, the animated tiles and the fade in read it (world-doors' `Building`).
  The original builds it over three frames of work; the cuts between them are the integration
  register's ("a
  passage's room whole on one frame").
- checked: constructed (world-doors' `building` and world-shaft-entry's R-exit-built,
  R-entry-setup witness the load on records).

### StartLoad
- kind: mechanic.
- summary: a start makes every part ready in one turn after its preface.
- params: none.
- switch: none.
- A start request, its preface `Ready` (world-landing-load's `LoadProgresses`; every start
  waits on its preface) → every part of §2 is ready in one turn [RL-start-whole].
- A start by name → as a start by the room and start place the content maps it to: the new
  game's `StationStart` enters the shaft room by its doorway, so the shaft's entry rule runs
  [RL-start-named, RL-start-station].
- A start whose families answer `Unsupported` → `FamilyUnsupported`, and the turn changes
  nothing (`RoomLoadPlacesActors`) [RL-family-unsupported].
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
  marks rule, then `PlaceSamusInIntroRoom` places her in it. Ordinary play state stays as it
  was, including absent or carried screen history [RL-flashback-fight, RL-flashback-discovery,
  RL-first-preset, RL-flashbacks-keep-history].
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
| `tilemap` | `tilemap::RoomCells`, `tilemap::RoomContent`, and `tilemap::SlopeShapes` with the room built. The chosen version supplies `tilemap::ScreensAtStart`, and the installation supplies the previous `tilemap::Screens` when present. The block places are emptied and `tilemap::Placement` arrives in contents order. | The resulting `tilemap::Screens` for camera following. Its refusals of the size (`tilemap::ScreensSize`), a placement (`tilemap::Refused`), a packed slope, or a door cell (`tilemap::DoorRefusal`). |
| the passage (`rooms::doors`) | the room's `rooms::doors::DoorCell` list; the room's music, `rooms::doors::RoomMusic` (to add), for the passage to ask for; `rooms::doors::RoomLoadCompletion` with the pending draws | its `load`, the doorway; the door cells' refusal of an exit to a doorway the content lacks |
| the shaft entry | its room view after the line effects go, the view's reset and the entrance's rule; its door placement after the setup, with its first block-script turn; the room's packed slopes | nothing |
| the camera | `camera::Room`, and a room built (its lead changes' `room_built`); at a start by a start place, `camera::ViewPosition` | `camera::Room`'s refusal, `camera::RoomError` |
| render | the room's working `render::Palettes`, with each owner's colours laid over the set `render::palette::OwnerSets` gives it (`RoomLoadColours`). A passage takes its current beam colours at load. Arrival consumes the room's goal under [ANewGameBegins](screens-arrival.md#anewgamebegins). | the colours as they stand; which owners have a set, for `UnknownColourOwner` |
| sound | nothing: the passage asks for the room's music (world-doors' `Arriving`, `Landing`), reading `sound::MusicReply` | nothing |
| the haze | a room setup's `effects::haze::HazeColour` when it places a haze; no request otherwise | nothing |
| the HUD | `hud::Room` and `types::Area` | nothing |
| the run | `session::progress::EnteredRoom` | `session::progress::Version` |
| `actors` | the population (`actors::Population`), whole and in order, with the number the families draw from (`RoomLoadPlacesActors`); its giving clears the old room's actors | the placement and its `actors::PopulationReply` with colours, draw count and placement requests in population order, or no answer |
| each belonging's owner | `LetGo(belonging)` | nothing |
| the platform | the tileset and the starting tile patches to upload | nothing |

**Carried across a cut.** A load is one turn, so no cut falls inside it. Each value it hands
over is its owner's state from then on, carried, saved and restored with that owner's State.

**The actors' hand-over is data.** `actors::population` defines the types and combines
the placements.
- The old room's actors: the population's giving is their going. They all go as it is given,
  and none is left; the loader gives no event of its own for it.
- The population, `actors::Population`: the version's entries in its order, given once, whole,
  each with its family (`actors::ActorFamily`, the closed enum of the families the clean models
  take, with an `Other` arm, which the loader refuses as `FamilyNotTaken` on the turn
  the version is chosen); its place, x and y in px; and the family's own parameter. An entry's
  place in the population's order is the actors' order: which acts and draws first
  (`RoomLoadPlacesActors`). It carries the number the families draw from. At a passage,
  `RoomLoadPlacesActors` projects that number from the carried sequence under its work-start
  contract. At a start, it is the shared random number as it stands. The engine supplies
  `actors::population::roster::StationProgress`
  separately for placement. Its stage comes from the station's carried state (boss-ceres-ridley
  §1.3) and its Ridley outcome comes from the run's defeated bosses before placement.
- The station's stage after the answer: the answer leaves the stage the placing set (a placed
  Ridley sets `Calm`, boss-ceres-ridley's `PopulationStage`), and an entry after him in the
  population reads that stage; the engine carries it into the run's station stage as it carries
  a frame's turns' results (boss-ceres-ridley §22.4). The loader holds no stage between turns.
- The families answer the population once during the turn. Their `actors::PopulationReply`
  carries their colours, each naming the owner whose set it
  lays over (a `render::palette::ColourOwner`: its species', or one the family names, such as the
  Ceres doors' shared colours), how many numbers the families drew, and their placement
  `sound::MusicRequest` values in the population's order. An absent answer means a family
  refused a population it can't show
  (boss-ceres-ridley's `PopulationUnsupported`). The loader lays a reply's colours
  (`RoomLoadColours`) and handles the draw count as `RoomLoadPlacesActors` specifies.
  It hands the requests to the passage in order. With no reply it gives `FamilyUnsupported` and
  the turn changes nothing (`RoomLoadPlacesActors`).
- `actors::population` owns admission. It reads the typed entries in order, places the
  station roster and admits [Shutters](actor-shutter.md) to their own slots. A refusal
  leaves the old occupants in place. The loader has already refused `Other` entries at
  version selection. The next frame takes the station turns before the supplementary
  turns. The loader keeps no roster.

The loader supplies the population, its starting random number and the species' colours.
It lays the reply's colours and hands on the draw count as `RoomLoadPlacesActors` specifies.
The station roster's rules are in boss-ceres-ridley §22.5 (`PopulationStage`,
`PopulationPlaced`, `PopulationColours`, `PopulationUnsupported`). These cover door facing
and colours, Ridley placement and stage, vent facing, mount and draw, and the shaft overlay.
A mounted vent requires an escape shaft with its overlay.

**The reply's draws.** `actors::PopulationReply::draws` counts whole draws in a
`u16`. The Ceres families draw once per vent on placement, so an admitted Ceres
population can give zero through its number of vent entries, at most 32 station
slots (`RoomLoadPlacesActors`).

**Types the round reshapes in `actors`.** It drops the entry's slot (`actors::ActorSlot`) and
`actors::Population`'s first slot, since the entries' order is the population's order;
`actors::Clearing`, since the population's giving clears the old room's actors; and the
colour run's sprite row and first colour (`actors::ColourRun`), which become the owner the
colours lay over (`render::palette::ColourOwner`). A run's colours are the colours its owner's
set shows, and `render` lays them where they show (MECHANISMS' `render::palette` row), so the
run names no place in the set.

**The belongings' owners.** Each `LetGo` is its owner's own clearing: her shots
(weapons-projectiles), the enemy projectiles (the C1 collision and actor specs, per #1441), the
colour effects (world-palette-effects), the animated tiles (no spec yet), the line effects
(world-shaft-entry: at a start the loader ends them on the room view; at a passage the passage's
report does, as it takes the arrival). Where the owner's spec does not state
its clearing, that is a gap with that spec as owner.

## 5. The domain specs as rows

| Spec | Its entries | Rows of |
| --- | --- | --- |
| [world-doors](world-doors.md) | §1.5's load, `Building` | `PassageLoad`: when the load comes is the passage's; what it loads is this spec's |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftViewStarts` | `RoomLoadSetsUp`: an entrance's rule |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftViewEnds` | `RoomLoadLetsGo` (the split) and `RoomLoadResetsView` (the affine view) |
| [world-shaft-entry](world-shaft-entry.md) | `ShaftDoorSeals` | `RoomLoadSetsUp`: a version's setup, with its first block-script turn |
| [world-landing-load](world-landing-load.md) | all four | `StartLoad`: the preface of every start, the Landing Site's and the new game's station start alike |
| [world-intro-rooms](world-intro-rooms.md) | `ShowIntroRoom`, `PlaceSamusInIntroRoom` | `FlashbackLoad` |
| [world-blocks](world-blocks.md) | `RoomStart`, `DoorCells`, `SlopeCells` | `RoomLoadLaysOutCells` and `RoomLoadSetsUp` give the blocks their start |
| [run-progress](run-progress.md) | `RoomStates` | `RoomLoadChoosesVersion` asks it |
| [boss-ceres-ridley](boss-ceres-ridley.md) | §22.5's `PopulationStage`, `PopulationPlaced`, `PopulationColours`, `PopulationUnsupported`; `ActorsLeave`, `ActorsArrive` | `RoomLoadPlacesActors`: the Ceres family's answer to the population, whose giving clears the old room's actors |

## 6. Order that matters

### RoomLoadOrder
- kind: mechanic.
- summary: a load's parts are ready together; within them, the orders the player can see are
  the placements before the setup, the colours' layering and the population's order.
- params: none.
- switch: none.
- A passage's load → every part is ready together on its frame [RL-passage-whole].
- A load's contents → the placements take their places, then the entrance's rule and the
  version's setup run (`RoomLoadSetsUp`): a cell a setup changes shows the setup's kind
  [RL-setup-order].
- The same → the colours are laid in `RoomLoadColours`' order, which the screen shows once it is
  lit: a later owner in a shared set shows over an earlier one [RL-colours-layered,
  RL-colours-overlap].
- The same → the old room's actors are gone before the new room's are placed, and the new
  room's actors act and draw from the shared random sequence in the population's order
  [RL-actors-order, RL-colours-overlap].
- checked: constructed.

The original builds a passage's room over three frames of work, the building and `Arriving`'s
first two, and its contents work can run over several lag frames of the slide. Those frames are
the passage's: the slide runs on (world-doors' `FinishedFrames`), the room's colours are dark but
for the HUD's and its actors neither act nor show (`WhatRuns`), so the player sees none of the
work's progress, and no lag shows beyond the passage's own course, which world-doors states. The
room is whole from the load's frame; the original's part-way state at the cuts after it, up to
the end of its contents work, is a documented gap in room loading.

## 7. Open questions

These are this spec's gaps, each with its owner; [the gaps notes](world-room-loader.gaps.md)
hold the evidence.

1. A start's version when the version's condition is an entrance: no recorded start loads a
   room whose versions read the entrance. Owner: this spec, on a record.
2. The order of the contents' parts beyond §6: settled, none is the spec's. The player sees
   the contents only whole, at the fade in; an order a family or a later owner could see (such
   as a mounted vent reading the view) becomes a rule of §6 with its vector. Owner: this spec.
3. How the screen comes up after a start: not stated here. The original brings it up as the
   passage's brightening does; the arrival records should witness it. Owner: world-doors'
   `TheFades`.
4. The start places: the named starts load once the importer writes the content's start
   places (§ The content); until then both map to none and are `UnsupportedStart`. Owner: the
   importer. `Elsewhere` is `UnsupportedStart` until the save-file and import side maps a save's
   start place. Her place at a start has no receiving type yet: owner samus-movement.
5. Which music a start asks for, and when, is not stated. A start loads the version's
   set within its turn and starts the track later, with her start. The version's set and
   track come from the importer. Owner: world-landing-load. The room's quake effects
   have no imported content or receiving type yet. Owner: world-quake.
6. Elevators, and the door into another area, are later pieces of R1 and later rows of
   `Passage`. Owner: R1.
7. The placements and the cells: settled, both are ready in the load's one turn, the
   placements after the cells (§6). The original places them two frames of work apart, under
   the dark screen; the room loader's gap notes identify the intermediate cuts.
8. A start's suit colours: the start lays her suit's colours as a passage does; no record settles
   it. Owner: this spec, on the arrival records.
9. A start running its entrance's rule: decided, the start runs the rule of its entrance's
   doorway, a request's doorway or its start place's, as the original's start runs its entry's
   door. The new game's station start is the recorded start that witnesses it: its doorway's
   rule is the shaft's entry rule. Game builds that start with no entrance, so no comparison has
   yet read it. Owner: this spec, on the new game's arrival records.
10. What the animated tiles' clearing is: owner the animated tiles' later spec. When a
    mounted vent may be placed beyond the escape shaft is boss-ceres-ridley's `Unsupported`.
11. When the HUD's room changes on a passage: this spec reads it as the load's cut
    (`RoomLoadMapsRoom`), as the original's room loading sets the HUD's room fields there; game
    changes it when the doors hand back to play. **Unconfirmed**: no record was read for it.
    The gaps notes name the record fields that settle it. Owner: this spec, on the passage
    records.
12. The boss room's actors at frames 183 and 184 of the boss record: the original's placing
    runs over both frames, inside the passage's contents work, where the player sees nothing.
    The spec places the population in a single load. The gap notes record both cuts. Owner:
    this spec, with boss-ceres-ridley's S-arrive-ridley.
13. Where the station stage lives: the engine carries it in the station's state alongside
    `session::progress::Progress` and supplies both to Ceres placement (§4).
14. Screen history's integration follows `RoomLoadLaysOutCells` and world-blocks'
    `RoomStart` and `ScrollCells`. The gap notes track the current camera and first-room
    wiring. Owners are room loading, world-blocks and the camera.
15. The colours by owner: `render::palette::ColourOwner`, `render::palette::SpriteSet` and
    `render`'s sharing rule are to add; the round adds the owner-keyed input to `render` first,
    and #1450's palette item covers the rest of `render::palette`. Owner: `render`.
16. The work-start draws in the interval between the load and the population are stated in
    shared-random's `PassageWorkStarts`. No room setup or object draws in that interval in
    the 17 cached passages. A passage with an earlier consumer would need its draw ordered
    before the population's first draw. Owner: the frame's order.

## Source references

- Starts and passages use the same [Play builder](../../crates/clean/play/src/entry.rs).
  Rooms selects one version, validates the parts and asks for that population. Play builds
  the room from those parts and the previous view and screens. Game installs it after
  checking the [platform inputs](../../crates/game/src/production/played/passage.rs).
  Refusal preserves the previous room.
- `RoomLoadColours` uses `HerColours::beam` for the equipped key and `RowColours::seen` for
  its visible row. [Loader colours](../../crates/clean/rooms/src/loader/content.rs) and
  [render palette](../../crates/clean/render/src/palette.rs).
- `RoomLoadRefuses` prepares geometry before play and applies the selected version's result
  in refusal order. [Preparation](../../crates/clean/rooms/src/loader/geometry.rs) and
  [selection](../../crates/clean/rooms/src/loader/resolve.rs).
- `RoomLoadSetsUp` takes its haze colour from the Ceres setup. `RoomLoadPlacesActors` gives
  Actors the population and draw in one call.
  [Ceres setup](../../crates/clean/rooms/src/ceres_setup.rs) and
  [load turn](../../crates/clean/rooms/src/loader/turn.rs).
