# The room loader: sources and harness note

Companion to [the room loader](world-room-loader.md). Observer and integrator material; the
implementer's export holds none of it.

## Sources, by entry

The original has two load paths, the door transition's functions and the start of gameplay,
and a third, the intro's demo rooms, that writes the collision grid alone.

| Entry | Original source |
| --- | --- |
| PassageLoad, `LeaveRoom` | `$82:E2F7` loads the door header and deletes the HDMA objects (`$88:82AC`). |
| PassageLoad, `BuildRoom` | `$82:E36E`: map explored for an elevator (`$82:DF99`, `$82:DFB6`), the room header (`$82:DE6F`), the state header (`$82:DEF2`, which runs the state conditions), the room's special effects (`$88:82C1`, which clears the mode 7 bit), and the level, scroll and CRE data (`$82:EA73`). |
| PassageLoad, `FetchTiles` | `$82:E3C0` places Samus, then decompresses the tileset's tiles to `$7E:2000` and its palettes to the target palettes, and uploads the tiles and the standard BG3 tiles. |
| PassageLoad, `FetchContents` | `$82:E4A9`: enemy graphics, the room's music data queued, enemy projectiles, animated tiles, palette FX and PLMs cleared, then `$82:EB6C` (the room's PLMs in order, the door ASM, the room setup ASM), the FX header, the door closing PLM, the beam's tiles and palette, the common sprites', beams' and flashing target colours, enemies loaded and initialised, projectiles reset, Samus's suit target colours, the FX tilemap and the library background; then the wait for the slide at `$82:E526`. |
| StartLoad | `$82:8000` (game states 6, 1Fh, 28h) runs the preface world-landing-load covers, then `$80:A07B` (start gameplay): `$82:E76B` (headers, tiles, palette), animated tiles cleared, `$88:82C1`, PLMs, projectiles and palette FX cleared, the beam, the common colours, enemies loaded, music queued and waited for, `$82:E7D3` (level, CRE, scrolls, PLMs, door ASM, room setup ASM), FX, library background, layer 2 and the visible room, then door transition function `$82:E737`, the passage's fade in. NMI is disabled from `$80:A09B` to `$80:A106`, so no cut falls inside. |
| RoomLoadChoosesVersion | `$82:DEF2` through the state header list; run-progress's decode note holds the conditions. |
| RoomLoadColours | The call at `$82:E4CC` (beam tiles and palette; it writes both palette buffers, which game's `room_loading::contents` follows), `$82:E4D0` (common, beam, flash target rows), `$A0:8A1E` (each enemy's palette to its population row), enemy init AI (Ceres doors and Ridley, boss-ceres-ridley's decode note), the call at `$82:E4E0` (suit). |
| RoomLoadPlacesActors and RoomLoadOrder | `$82:E4D4` and `$82:E4D8` (enemies loaded, then initialised). Game's `passage::ActorFetch::Clearing`, `Graphics` and `Place` are the stages its harness reads from the records; which routine clears the old slots one by one is not pinned here (gaps). Interrupted cuts inside `$82:E4A9` on `chain-any-0011-DF45` (rS2 cut 222 in world-shaft-entry's decode note) show the setup's sealed cells with the actors still loading. |
| RoomLoadMapsRoom | The room header's map X and Y (`$07A1`, `$07A3`) and size; game's `room_loading::map_room` adds one to Y for the HUD's map row. |
| FlashbackLoad | world-intro-rooms' decode note. |

[Bank 80](https://patrickjohnston.org/bank/80) · [Bank 82](https://patrickjohnston.org/bank/82)

## Harness note

No replay case compares the loader as its own scope yet. Its parts are compared today through
the domains whose rows they are: world-doors' passage cases (the build, tiles and contents
turns), world-shaft-entry's `rS1` and `rS2` rows (the view reset, the entrance's rule, the setup
and the interrupted contents cuts), world-landing-load's `any-zebes-arrival` cut 0, and
world-intro-rooms' `any-intro-2219` starts. The integrator wires the loader's witnesses on those
rows: the cells and marks (`$7F:0002`, `$7F:6402`), the scroll table (`$7E:CD20`), the target
palette (`$7E:C200..C3FF`), the enemy population and its slots (`$0F78` onward), and the HUD map
place, at each cut of the build, tiles and contents turns. The colours the loading writes
straight to the palette while the screen is dark (the beam's row) are compared with the
palette, not masked. Music is not compared: no content holds it (gaps).

## Reference model

The reference model, model.py in the lane's collab folder under the temporary directory
(room-loader-r1), runs each play kind's script of family steps, the turn's refusal checks in the
Boundary's order (the owners' refusals as each owner's own condition: `camera::Room`'s side of 0,
side past 256 or screens fewer than `w × h`; `tilemap::ScreensSize`'s 50; the placements', the
packed slopes' and the door cells'), the named starts, the population's increments and their
answers, `Unsupported` among them, and the flashback's own load over the vector file's content
table, and compares every `after` field. On the 67 vectors it agrees with all 294 compared fields; a
model that does nothing disagrees with 159 of them. It also runs boss-ceres-ridley's 10
`[[population]]` vectors (§22.5, the Ceres family's answer) and agrees with all 29 of their fields;
a family that places nothing and replies nothing disagrees with 18. Each of these changed rules
fails a vector: an `Unsupported` answer taken as a reply (RL-family-unsupported,
RL-family-unsupported-holds); the camera's refusal restated as the loader's own 50-screen check
(RL-refuse-screens-held, RL-refuse-passage-version); a slope outside the cells passed over
(RL-refuse-slope-outside); the station start unmapped (RL-start-station); the door cells' list asked
in one pass in cell order, before the door contacts over every cell (RL-refuse-door-order); the
slopes asked before the placements (RL-refuse-placement-first); a door cell with no mark passed
over, or an `Other` entry placed by the Ceres family (the model cannot run); clearings sent as
totals (RL-actors-clearings); a second `Whole` after `Graphics` (RL-actors-graphics-then-done); the
reply not awaited (RL-reply-waits); a late reply never taken (RL-reply-later); the random number not
carried through the reply (RL-actors-order, RL-actors-cut, RL-actors-placed-cut,
RL-actors-placed-rest, RL-reply-later, RL-colours-overlap); `Placed(n)` read as `Graphics`, or as
`Done`, or the population given whole at `Done` only (RL-actors-placed-cut, RL-actors-placed-rest);
entries given again after a restore (RL-actors-placed-rest); a refusal kept after a later turn
succeeds (RL-refused-then-built); named starts ignored (RL-start-named, RL-refuse-elsewhere); the
version's checks before what the turn knows (RL-refuse-start-other-room); a passage's room unchecked
(RL-refuse-passage-room); a passage's version unchecked (RL-refuse-passage-version); a start's
doorway, or its start place's, unchecked (the model cannot run); the first block-script turn always
later (RL-setup-same-turn); a start place's doorway ignored (RL-start-place, RL-start-place-rule).
For §22.5, one per entry: `PopulationStage`, a placed Ridley setting no stage (P-ridley-stage);
`PopulationPlaced`, a vent's wait `r mod 32` without the 1 (P-vents-draw, P-vent-mounted);
`PopulationColours`, a calm `RidleyDoor` on row 7 (P-ridley-beaten); `PopulationUnsupported`, a
mounted vent placed outside the escape (P-vent-unsupported, P-vent-mounted). The mutation runner is
the lane's scratch mut4.py. Slots are each entry's index in the population, as the importer gives
them (`crates/import/src/actors.rs`). No recorded scope compares the loader alone yet: the rows the
records witness are the domain specs' (world-doors, world-shaft-entry, world-landing-load,
world-intro-rooms, boss-ceres-ridley), whose own reference models and harnesses hold them. The
shared random values follow shared-random's rule (19, 368, 2113).

## Script order and the original

The `Passage` script's contents steps follow `$82:E4A9`'s order (music queued, clears,
`$82:EB6C`, colours, enemies, suit). The species rows are `$A0:8A1E`'s, laid as the enemies
load and before any enemy's init AI lays its own colours. The `Start` script takes the
`Passage` script's order, not `$80:A07B`'s (which fetches the tiles and colours, places the
enemies, and only then lays out the level and runs the setup): the start is one turn with NMI
off, so no cut or vector tells the two orders apart. Only the setup before the actors and the
actors' own stages are seen at a cut (gaps). The old slots going is
`boss_ceres_ridley::Clearing` today (`Leave(n)` at an interrupted cut, `Whole` otherwise).

## Further sources

- A start's entrance: `$82:E7D3` runs the door ASM of the load station entry's door pointer
  (`$078D`), and the state header's door condition reads that same pointer, so a start's version
  and its rule follow the start place's doorway. The new game into Ceres runs the preface as
  every start does (this note's StartLoad row).
- The station start (`StationStart`). `$82:8000`'s new-game branch (`$82:8041..804A`) sets the
  area to Ceres (6) and the load station `$078B` to 0; `$82:805B` calls `$80:C437`, which reads
  the entry `[$80:C4B5 + area × 2] + station × Eh`: Ceres's list at `$80:CB2B`, entry 0 =
  `DF45, AB58, 0000, 0000, 0000, 0048, 0000` (the bank 80 log: "Ceres elevator shaft (from Ceres
  pre elevator hall)"). So the room is `$DF45`, the elevator shaft; the door `$078D` = `$AB58`,
  the one doorway into it ("Falling Tile Room to Ceres Elevator Room", whose door code is the
  shaft's entry rule `$E4E0`); the layer 1 place `(0, 0)`, the view's place; her place `x = 0 +
  0 + 80h`, `y = 48h + 0`, so `(80h, 48h)` = (128, 72) px, which `any-ceres-arrival` cut 3 shows
  (screens-arrival's decode, `0AF6`/`0AFA`). `$82:E7D3` then runs `$AB58`'s door code: the start
  runs the shaft's entry rule. The importer's `crates/import/src/start.rs` reads the same entry
  for `data::assets::start::NewGame` (room, view, her place) but not its door word (offset 2);
  the loader's start places need it. The Landing Site's named start is Crateria's entry 12h
  (`91F8, 88FE, 0000, 0400, 0000, 0080, 0000`, "Gunship landing sequence"), which
  `$82:8032..803B` selects (screens-departure's decode, EntryDoorForgotten).
- The owners' refusals. `camera::Room::new` refuses a side of 0 (`NoScreens`), a side past 256
  (`TooLarge`) and a run of screens shorter than `w × h` (`MissingScreens`);
  `tilemap::ScreensSize::new` refuses a side of 0 and more than 50 screens; `tilemap::State`'s
  start of the placements refuses a cell outside (`Refused::OutsideTheRoom`); the slope shapes'
  `place_packed` refuses a missing shape (`MissingShape`) and passes over a slope outside the
  cells (the spec makes that a refusal: `tilemap` takes the arm); `tilemap`'s door contact
  refuses a door cell with no door mark (`MissingMark`) or a door place no exit lists
  (`Unlisted`); `rooms::doors::DoorCell::of_room` gives an exit whose doorway the content lacks
  as its `Beyond` arm. Game's loader (round 2's `turn.rs`) dropped each of these with
  `unwrap_or_default` or `if let Ok`, laying a room with no door cells or half its slopes, or
  keeping the previous room's camera. In the original none can happen: the room data is whole.
- The HUD's room on a passage (Open question 11). The original writes the room's map X and Y
  and its width and height in blocks (`$07A1`, `$07A3`, `$07A5`, `$07A7`) in the room header
  load `$82:DE6F` (`$82:DE8F..DEB8`), which the door transition's `$82:E36E` calls at
  `$82:E376`, on the build turn, under the dark screen. Game sets its `hud::Room` when the doors
  reach `Doors::Play` (`crates/game/src/production/played/passage.rs`, `map_room`). The HUD
  reads the four fields only while the mini-map runs, in play, so the screen cannot tell the two
  apart; the HUD's state can. **Unconfirmed, no record read.** What settles it: on a passage row
  of world-doors' cases, `$07A1`, `$07A3`, `$07A5` and `$07A7` at the cut whose door transition
  function has just run `$82:E36E` (the build turn) and at each later cut to the first of play:
  the spec's reading holds when they hold the new room's values from the build turn's cut on.
- The boss room's placing at frames 183 and 184 (Open question 12): the reading below, `Placed(1)`
  at 183 and `Done` at 184, is **unconfirmed, no record read**. What settles it, on
  `chain-any-0005-E06B` frames 183 and 184: the interrupted address and the stack (a return into
  `$A0:8B8F` with `$0E54` = 0 means Ridley's initialisation AI is running, `Graphics`; a PC in
  `$A0:8B90..8BB6`, or `$A0:8BB7..8BCE` with Y = 40h, means it has returned, `Placed(1)`); slot 0's
  fields from `$0F78` (its species and the variables his initialisation `$A6:A0F5` writes, the
  baby's state among them); whether that initialisation's call of `$90:A7E2` at `$A6:A122` has run
  (interface-hud's decode, a boss encountered); and slot 1's fields from `$0FB8` (his door),
  unwritten at 183 and written at 184 by the reading. If his initialisation has not returned at 183,
  the frame reads `Graphics` and boss-ceres-ridley's S-arrive-ridley-first, which lists him there,
  is the one to change.
- The platform's progress: the harness reads it from where the cut interrupted `$A0:8A1E`'s
  neighbours: inside the slot clear loop (`$A0:8A7F..8A87`, the slot from X, 64 bytes a slot)
  `Gone(n)`, `n` the slots cleared so far, or `Setup` when none; inside the enemy graphics load
  (`$A0:8AA9..8AB0`) `Graphics`; inside Initialise enemies' population loop (`$A0:8AF3..8BCE`,
  which writes each slot's species at `$A0:8B2A` and runs its initialisation AI through
  `$A0:8BE9`'s `JML [$1784]` from `$A0:8B8C`), `Placed(n)` with `n` the entries whose
  initialisation AI has returned: Y / 40h at `$A0:8AF3..8B8F` and at `$A0:8BB7..8BCE` (Y already
  advanced), `$0E54` / 40h while the AI runs (any bank, with the return into `$A0:8B8F` on the
  stack), `$0E54` / 40h + 1 at `$A0:8B90..8BB6`; `n` = 0 reads `Graphics` (as
  does `$A0:8AB2..8AF2`), `n` equal to the population's count reads `Done`; elsewhere `Done`.
  Game's `passage::ActorFetch` is this reading under other names (`Clearing(0)` `Setup`,
  `Clearing(n)` `Gone(n)`, `Graphics`, `Place` `Done`) and has no `Placed(n)`: it reads a cut
  inside the population loop as `Place`. Its `Clearing(n)` is a total, which game turns into
  increments (`station::cleared_before`); the spec's clearing carries the increment itself. The
  boss record `chain-any-0005-E06B` frame 183 has Ridley's slot (slot 0, initialised) and not his
  door's, frame 184 both: by this reading `Placed(1)` then `Done`. **Unconfirmed**: whether
  Ridley's initialisation has run by frame 183 is not settled (the fields that settle it are
  under "The boss room's placing" below). The boss vector S-arrive-ridley-first's comment says
  his own placing has not run there, which this reading would make `Graphics` (nobody placed)
  while `ActorsArrive` lists him. The loop addresses are from the bank A0 log, not yet from a
  record's interrupted address.
- The first block-script turn: game retires the shaft's door placement when the doors' report
  for the contents frame lists `Blocks` (`passage::finish_passage`); a start's PLM handler first
  runs on the first gameplay frame after `$80:A07B`.
- The population: each enemy population entry's slot is its index in the population (`$A0:8A1E`
  loads them in order; the importer's `ceres_doors` and `ceres_vents` keep that index). The
  overlay is a door entry with its own index. Game's `room_loading::placed` and `actors_of` are
  replaced by boss-ceres-ridley §22.5. Game's guard on mounted vents (the escape, with the shaft's
  view turned: `room_loading::ceres_actors`' `mount_vents`) is split: the escape and the overlay
  are the family's `PopulationUnsupported`; the turned view is the content fact the spec's § The
  content states (Mounted vents), which nobody checks at run time. An `Other` entry never
  reaches a family: the loader refuses it as `FamilyNotTaken` when the version is chosen, and
  `actors::population` hands each family only its own entries (#1441's correction, 2026-12-07;
  the root's ruling on #1437, 2026-12-08). Round 2's `answer_population` passed over an `Other`
  entry and the loader waited on an `Unsupported` answer for ever; the loader now gives
  `FamilyUnsupported` each turn it meets that answer.
- A mounted vent in a later increment: the steam's placing (`$A6:EFB1..EFF4`) sets the wait from
  one draw and picks the clip and turn by the entry's parameter (subtypes 4 and 5 take the left
  and right clips and the turning function `$A6:F019`); it reads no stage, no overlay and no
  other slot. So the platform's split of the population changes nothing a vent's placing
  shows, and an overlay placed in an earlier increment counts as the population's overlay
  (`PopulationPlaced`, P-vent-mounted-later). The refusal without one stays the family's own,
  for a case no row shows (P-vent-unsupported-later).
- The content fact's evidence. Doorways: the importer's registry
  (`crates/data/src/assets/world/doorways.rs`) holds every doorway of the rooms imported; one leads
  into the Ceres elevator room, "Falling Tile Room to Ceres Elevator Room" (header `$83:AB58`), and
  the importer's test `each_doorway_names_the_rule_its_door_code_runs`
  (`crates/import/src/world/tests.rs`) asserts it alone runs `DoorRule::ToCeresElevatorShaft` (door
  code `$E4E0`, `crates/import/src/world.rs` `DOOR_RULES`). Mounted vents: parameter 4 and 5 vents
  (`ShaftLeft`, `ShaftRight` in `crates/import/src/actors.rs`) are placed in the passage from the
  falling tile room into the elevator room (boss-ceres-ridley's decode, Drawing the shaft's mounted
  vents: room-2 cut 225 of `chain-any-0010-DF8D`, first run at cut 239), in its escape version.
  Starts: no save station is in Ceres; the only start into the elevator room is the new game's (its
  load station entry, the elevator room's calm version), which enters by `$AB58` and so runs the
  shaft's entry rule (the station start, above). The importer does not assert which versions hold
  mounted vents; with no ROM in this lane, that half rests on the records and the bank logs, and an
  importer check is a gap (gaps: when a mounted vent may be placed).
- The named start's type: `types::landing_load::Destination` was the round's first choice; the
  loader now owns `rooms::NamedStart` (`LandingSite`, `StationStart`, `Elsewhere`), so the landing
  load's own destination stays world-landing-load's.
