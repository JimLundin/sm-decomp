# The room loader: sources and harness note

Companion to [the room loader](../../world/world-room-loader.md). Observer and integrator material;
the
implementer's export holds none of it.

## Sources, by entry

The original has two load paths, the door transition's functions and the start of gameplay,
and a third, the intro's demo rooms, that writes the collision grid alone.

| Entry | Original source |
| --- | --- |
| world-doors' `Squaring` (the line effects end; not the loader's) | `$82:E2F7` loads the door header and deletes the HDMA objects (`$88:82AC`). |
| PassageLoad, the original's first frame of work (the load's frame) | `$82:E36E`: map explored for an elevator (`$82:DF99`, `$82:DFB6`), the room header (`$82:DE6F`), the state header (`$82:DEF2`, which runs the state conditions), the room's special effects (`$88:82C1`, which clears the mode 7 bit), and the level, scroll and CRE data (`$82:EA73`). |
| PassageLoad, the original's second (the room loader's gap notes on the passage) | `$82:E3C0` places Samus, then decompresses the tileset's tiles to `$7E:2000` and its palettes to the target palettes, and uploads the tiles and the standard BG3 tiles. |
| PassageLoad, the original's third, over lag frames | `$82:E4A9`: enemy graphics, the room's music data queued, enemy projectiles, animated tiles, palette FX and PLMs cleared, then `$82:EB6C` (the room's PLMs in order, the door ASM, the room setup ASM), the FX header, the door closing PLM, the beam's tiles and palette, the common sprites', beams' and flashing target colours, enemies loaded and initialised, projectiles reset, Samus's suit target colours, the FX tilemap and the library background; then the wait for the slide at `$82:E526`. |
| StartLoad | `$82:8000` (game states 6, 1Fh, 28h) runs the preface world-landing-load covers, then `$80:A07B` (start gameplay): `$82:E76B` (headers, tiles, palette), animated tiles cleared, `$88:82C1`, PLMs, projectiles and palette FX cleared, the beam, the common colours, enemies loaded, music queued and waited for, `$82:E7D3` (level, CRE, scrolls, PLMs, door ASM, room setup ASM), FX, library background, layer 2 and the visible room, then door transition function `$82:E737`, the passage's fade in. NMI is disabled from `$80:A09B` to `$80:A106`, so no cut falls inside. |
| RoomLoadChoosesVersion | `$82:DEF2` through the state header list; run-progress's decode note holds the conditions. |
| RoomLoadColours | The call at `$82:E4CC` (beam tiles and palette; it writes both palette buffers, which game's `room_loading::contents` follows), `$82:E4D0` (common, beam, flash target rows), `$A0:8A1E` (each enemy's palette to its population row), enemy init AI (Ceres doors and Ridley, boss-ceres-ridley's decode note), the call at `$82:E4E0` (suit). It reaches `$91:DEE6`, which chooses from live equipped items in `$09A2` for the target palette. [EquippedSuitAndSpin](../samus/samus-equipment.decode.md#equippedsuitandspin-sources-and-mappings) gives the equivalent suit choice. Her beam's colours: `$90:AC8D`/`$90:ACCD` and `$90:ACFC` index the beam palette pointers `$90:C3C9` by the equipped beams `$09A6` & FFFh, so Charge (bit 1000h) never changes them ([bank 90](https://patrickjohnston.org/bank/90)); `BeamColours::palette_key` clears Charge the same way. The colour sets' rows are in the RAM mapping below. |
| RoomLoadPlacesActors and RoomLoadOrder | `$82:E4D4` and `$82:E4D8` (enemies loaded, then initialised). The original clears the old slots and places the population one entry at a time, and the work can run over several frames inside `$82:E4A9`; interrupted cuts on `chain-any-0011-DF45` (rS2 cut 222 in world-shaft-entry's decode note) and `chain-any-0005-E06B` (cuts 183 and 184) show it part-way. Those frames are the passage's slide: the enemies neither run nor show (world-doors' `WhatRuns`), and the contents' work always ended before the slide did (world-doors' `PassageTime`). The spec makes the contents ready together on the call; the harness note states how the replay meets those cuts. |
| RoomLoadPlacesActors, the number the families draw from (#1451) | The main game loop steps the random number `$05E5` once at the start of every frame of work (`$82:894F`, `JSL $80:8111`), whatever the game state. The door transition runs one function a frame of work: `$82:E36E` (the load's frame), `$82:E38E` (world-doors' `BeforeTheSlide(2)`, the setting off), `$82:E3C0` (`Arriving`, `n` 0) and `$82:E4A9` (`Arriving`, `n` 1). Only `$E4A9`'s `$A0:8A9E` (enemies initialised) draws: each steam vent's init (`$A6:EFD8`, `JSL $80:8111`) once, in the population's order. So a vent's draw is the load frame's number (`$05E5` at the record after `$E36E` ran) stepped three times by the loop, then once per earlier draw. Checked on every cached passage (17): the vents' waits `$0FAE` (5 in `chain-any-0008-E021`'s passage, 11 in `chain-any-0009-DFD7`'s, 11 in `chain-any-0010-DF8D`'s) are `1 + (r & 1Fh)` of those numbers, and `$05E5` as `$E4A9` ends (`$099C` = `$E659`) is the load frame's stepped `3 + d` times, `d` the vents placed, on all 17. The model's draws from the load frame's number, one step on, gave the waits that differ at played cuts 2256 (`chain-any-0006`), 479 (`-0007`), 220 (`-0008`), 287 (`-0009`) and 235 (`-0010`), the same three passages seen from five played runs. Script: check.py in $TEMP/collab/doors-obs-1451/ (local only). |
| RoomLoadAsksMusic | The state header's music data index `$07CB` (the set; 0 none) and music track `$07C9` (0 none; `$80` plays track 0, silence, `$80:8F1D` masking it with `7Fh`). The passage reads them (world-doors' decode note); the start's `$80:A07B` queues the set (`$82:E071`), handles the music queue for 20 frames, and sets the track index only (`$82:E09B`), the track itself being queued later with her start (`$90:F236`, `$82:E118`). The 17 cached passages: `$07CB`/`$07C9` 0/0 in twelve; 0/5 (`chain-0014-96BA`, `area-norfair`) and 0/3 (`chain-0097-ACF0`); `1Bh`/6, the set and track playing (`chain-0224-D0B9`); `24h`/`80h`, Ridley's room (`chain-any-0005-E06B`). Script: music.py in $TEMP/collab/doors-obs-1451/ (local only). |
| RoomLoadMapsRoom | The room header's map X and Y (`$07A1`, `$07A3`) and size; game's `room_loading::map_room` adds one to Y for the HUD's map row. |
| FlashbackLoad | world-intro-rooms' decode note. |

[Bank 80](https://patrickjohnston.org/bank/80) · [Bank 82](https://patrickjohnston.org/bank/82)

## Harness note

No replay case compares the loader as its own scope yet. Its parts are compared today through the
domains whose rows they are: world-doors' passage cases (the load's cut and the cuts after the
original's contents work), world-shaft-entry's `rS1` and `rS2` rows (the view reset, the entrance's
rule, the setup and the interrupted contents cuts), world-landing-load's `any-zebes-arrival` cut 0,
and world-intro-rooms' `any-intro-2219` starts. The integrator wires the loader's witnesses on those
rows: the cells and marks (`$7F:0002`, `$7F:6402`), the scroll table (`$7E:CD20`), the target
palette (`$7E:C200..C3FF`), the enemy population in its order (`$0F78` onward, one 64-byte slot an
entry, slot order being the population's), and the HUD map place, at the load's cut and from the end
of the original's contents work on. The colours the loading writes straight to the palette while the
screen is dark (the beam's) are compared with the palette, not masked.
The room's music is a version content comparison. The scoped publication witness for
world-doors compares the ordered music changes separately. Older
plays borrow the music readiness and compare no requests. The
families' draws (#1451, #1153): compare the carried `$05E5` throughout the passage,
including before placement, and each installed vent's wait `$0FAE` from placement.
The 5, 11 and 11 placement draws occur on interrupted cuts `chain-any-0008-E021`
180, `chain-any-0009-DFD7` 247 and `chain-any-0010-DF8D` 225. The placement
sequence and all waits hold through slide retirement on 220, 287 and 235.
Take `ContentsProgress` from independently observed completion of family placement,
with `$82:E4DC` as the after-initialization indicator. This timing is the
platform's (#1049). The whole sequence and each wait remain expected observations.
The native tests watched the random routine's return and identified the vent
placement call as its caller, independently of that timing indicator.
Across ten pinned Ceres crossings, the caller and per-cut records show only
the three common openings from the end of `Building` to the family's
starting word. All 27 draws are on the three placement cuts above. The
projection checks 368 cuts in those ten intervals, carrying the load's
number and comparing each draw and cut independently. The prepared seed
therefore assumes the carried word between load and placement. An authored
load can take a supplied opening word. A later supplied word or additional
draw needs a separate admission rule.

**Cuts between the load and the end of the original's work.** The engine makes the whole room
on the frame the passage's load is ready: the record whose door function has just run `$E36E`.
The original fetches the tileset at `$E3C0` on the next frame of work and the contents at
`$E4A9`, whose every NMI is a lag NMI, bounded only by the slide's end (world-doors' decode,
borrowed timing). From the load's cut until `$E4A9`'s work ends (by 234, the slide's end, on
`rS2`, `chain-any-0011-DF45`), the original is part-way, and the harness leaves uncompared:
- the target palette's background rows (`$7E:C200..C2FF`) until `$E3C0` has run;
- the sprite target colours (`$7E:C300..C3FF`) and the beam's shown row (`$7E:C1C0..C1DF`)
  until `$E4A9`'s work has laid them (`$82:E4CC`/`$82:E4D0` first, the species, families and
  suit after the enemies);
- the old room's enemy slots, partly cleared (`rS2` 221 to 224: one hall vent and two hall doors
  left at 222);
- the next room's population, partly placed or not yet begun (`rS2`'s destination slots first
  written at 225; `chain-any-0005-E06B` 183, Ridley listed and his door not);
- where the work has not reached `$82:EB6C`: the placements, the setup's cells, the view the
  entrance's rule or the setup leaves (mode request, affine bit, matrix, pivot, rotation seed,
  split; `rS1` 296 to 324, the exit setup landing at 325) and the old belongings let go;
- until the work has done them, after `$82:EB6C`: the station's stage, her shots
  cleared and the door cap behind her. The shared random comparison includes this
  interval and expects the family draws at `Population`.

On `rS2` the work has reached `$82:EB6C` at 222: the setup's sealed cells, the placement and
both line programs, which world-shaft-entry's R-entry-setup compares there.

The room loader's gap notes describe this difference. A case seeded at such a cut takes the loader's
one turn whole on the observed State, so the State it carries holds the engine's
whole room.

**Each sprite set's first colour.** The integrator's comparison of the sprite colours, target
(`$7E:C300..C3FF`) and screen (`$7E:C100..C1FF`), excludes each sprite row's first colour
(every 16th word from `$C300` and from `$C100`): a sprite never shows it, and the original lays
the Ceres doors' colours from colour 1 and his room's from colour 0 where the engine lays by
owner. The room loader's gap notes describe the first colour of each sprite set.

## RAM mapping of the colours

`render` lays each set of colours into the palette rows; the harness reads them back by row.
The room's tile colours are background rows 0 to 7 (`$7E:C200..C2FF` in the target palette).
Of the sprite rows (`$7E:C300..C3FF`, sprite row `n` at palette row `8 + n`): the flashing
sprites' set is sprite row 0, her suit's 4, the common sprites' 5, her beam's 6; a species' set
is the sprite row 0 to 7 the content gives the species, which the importer writes as the
species' set. The native Ceres placement colours go to sprite sets. The later getaway also
writes tile sets. The existing loader vectors use these sprite sets: "Flashing" row 0, "D" 1,
"L" 2, "V" 3, "Suit" 4, "Common" 5, "Beam" 6.
[Ridley's placing and the doors' colours](../boss/boss-ceres-ridley.decode.md#part-3-ridleys-room-as-she-enters)

### Actor-owned tile set on load

`RoomLoadColours` has a constructed pair for a ready room start. The species owns sprite
set 1. Only the family reply owner's kind changes between the two rows, keeping set number 1.
The colours below are invented. A range is inclusive and lists the colours in order.

| Constructed vector | Tile set 1 in the goal, positions 0 through 15 | Sprite set 1 in the goal, positions 0 through 15 |
| --- | --- | --- |
| `RL-family-tile-set` | 14000, 16001 to 16003, 14004 to 14015 | 13100, 15000 to 15014 |
| `RL-family-sprite-set-control` | 14000 to 14015 | 13100, 16001 to 16003, 15003 to 15014 |

The tileset supplies 14000 to 14015, the species supplies 15000 to 15014, and the family's
placement reply supplies 16001 to 16003. The incoming goal rows hold 13000 to 13015 and
13100 to 13115. Check that the shown tile row 11000 to 11015 and sprite row 12000 to 12015 stay
unchanged in both cases. Check both complete goal rows by position so a change to the first
colour or spill past the reply fails. The existing loader fixture maps actor owners to
sprite sets. The constructed pair uses a per-case owner assignment and independent expected
rows. Both cases match the loader's 128 compared colour positions. Routing the tile reply
to the sprite set first fails at tile goal colour 1.

The common destination rule follows the original's distinct tile and sprite destinations.
Native room loading installs the tileset first, then species and family goal colours.
In the recorded Ceres load the family replies use sprite sets. The native getaway's
`WallTiles` write is a current-colour effect after room entry, and the tile set already
holds its eight wall colours. The pair supplies the loader case with distinct values.
[Bank 82, fetching tiles](https://patrickjohnston.org/bank/82#E3C0) ·
[Bank A0, placing enemies](https://patrickjohnston.org/bank/A0#8A1E) ·
[Ridley's getaway backdrop](../boss/boss-ceres-ridley.decode.md#part-4c-2-ridley-leaves-the-room)

## Reference model

The reference model, model.py in the lane's collab folder under the temporary directory
(doors-one-call), runs each play load as one turn (a passage's load, a start's once its preface is
ready), the turn's refusal checks in the Boundary's order (the owners' refusals as each owner's own
condition: `camera::Room`'s side of 0, side past 256 or screens fewer than `w × h`;
`tilemap::ScreensSize`'s 50; the placements', the packed slopes' and the door cells'), then the
families' answer, a refusal of any of them leaving the turn's state untouched; the named starts, the
population given whole, the colours laid by owner into their sets, and the flashback's own load,
over the vector file's content table, and compares every `after` field. On the 52 vectors it agrees
with all 236 compared fields; a model that does nothing disagrees with 100 of them, and round 3's
four-call model with 42. The refusals' order, the named starts and the setup are the same checks as
before, on the same vectors. The lane's population_model.py runs boss-ceres-ridley's 10
`[[population]]` vectors (§22.5, the population given once, whole) and agrees with all 47 of their
fields; a family that places nothing and replies nothing agrees with 22. Its popmut.py fails a
vector for each of: a mounted vent placed without an overlay entry (P-vent-unsupported-no-overlay);
the population placed out of its order (P-kinds, P-overlay-escape, P-ridley-stage, P-vent-mounted,
P-vents-draw); his door's colours laid over the doors' (P-ridley-beaten, P-ridley-stage). The
replies are keyed by owner (`Doors` sprite row 7, `HisDoor` 2, `Baby` 3); the original lays the
doors' colours from colour 1 and his room's from colour 0, a difference in each set's first colour,
which no sprite shows. The shared random values follow shared-random's rule (19, 368, 2113).

## Order inside a load, and the original

The original's contents work follows `$82:E4A9`'s order (music queued, clears, `$82:EB6C`, colours,
enemies, suit), which shows only in §6's rules: the placements before the setup, the colours'
layering, the population's order. The species' colours are `$A0:8A1E`'s, laid as the enemies
load and before any enemy's init AI lays its own. `$80:A07B`'s start fetches the tiles and
colours and places the enemies before it lays out the level and runs the setup; the start is
one turn with NMI off, so no cut or vector tells the orders apart. The old slots going is
`boss_ceres_ridley::Clearing` today (`Leave(n)` at an interrupted cut, `Whole` otherwise); the
spec has no such type: the population's giving clears the old room's actors, all of them.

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
  runs the shaft's entry rule. The importer in `crates/import/src/start.rs` reads
  the starting room, door word (offset 2), view and Samus's place together.
  The Landing Site's named start is Crateria's entry 12h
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
  `$82:E376`, on the load's frame, under the dark screen. Game sets its `hud::Room` when the doors
  reach `Doors::Play` (`crates/game/src/production/played/passage.rs`, `map_room`). The HUD
  reads the four fields only while the mini-map runs, in play, so the screen cannot tell the two
  apart; the HUD's state can. **Unconfirmed, no record read.** What settles it: on a passage row
  of world-doors' cases, `$07A1`, `$07A3`, `$07A5` and `$07A7` at the cut whose door transition
  function has just run `$82:E36E` (the load's frame) and at each later cut to the first of play:
  the spec's reading holds when they hold the new room's values from the load's cut on.
- The boss room's actors at frames 183 and 184 (Open question 12): on `chain-any-0005-E06B` the
  original's placing is part-way at 183 (Ridley's slot written, his door's not, by game's
  reading) and whole at 184. The spec reads both as frames of the passage's contents work; the
  harness compares the population from the end of the original's contents work on (the harness
  note). boss-ceres-ridley's S-arrive-ridley reads the list whole at 184.
- The first block-script turn: the PLM handler at `$82:E53C` runs once as the slide ends, at the
  end of `$E4A9`; world-doors' `Arriving` reports it (`Blocks`). Since the room is whole from the
  load, that run is the shaft's setup's first turn. A start's PLM handler first runs on the first
  gameplay frame after `$80:A07B`.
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
- A mounted vent's placing: the steam's placing (`$A6:EFB1..EFF4`) sets the wait from one draw
  and picks the clip and turn by the entry's parameter (subtypes 4 and 5 take the left and right
  clips and the turning function `$A6:F019`); it reads no stage, no overlay and no other slot.
  The family's refusal of a mounted vent outside the escape or without an overlay entry is the
  family's own, for a case no row shows (P-vent-unsupported, P-vent-unsupported-no-overlay).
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
- Scenes, Flow and Rooms share `types::NamedStart` (`LandingSite`, `StationStart`,
  `Elsewhere`). Game turns a scene's choice into a room load request. The landing load's
  own destination stays with world-landing-load.

## The room's haze

The station's shaft, hall and adjacent ordinary setups place a haze through
`$8F:C976`. The shaft's sealed setup (`$8F:C96E`) falls through to the same call
after placing the seal. Ridley's room setup (`$8F:C97B`) changes its background
tile base and also calls that haze placement. The tile-base effect is outside this
haze observation. The selected version's authored setup supplies whether it places
a haze. No comparison here needs the imported rooms' full content in a vector.

`$88:DDC7` reads Ceres Ridley's main boss bit (`$7E:D82E`, low bit). It chooses the
blue program (`$88:DED3`, later positions `$DEE2` and `$DEE6`) while the bit is clear
and the red program (`$88:DEEB`, later positions `$DEFA` and `$DEFE`) while set.
The programs start their fades in the colour read by `$88:DE10` and `$DE15`.
The observer reads the active entries at `$7E:18B4` and instruction positions at
`$7E:18CC`. It compares presence and the selected colour from the program identity,
without comparing line-band publication timing or changing the fade rules.

| Cached row | Cut | Observation |
| --- | --- | --- |
| `chain-any-0001-DF45` | 0 | The ordinary shaft's loaded start already has the blue haze. |
| `chain-any-0001-DF45` | 325 | The hall's setup places blue after the previous room's haze ended at 293. |
| `chain-any-0005-E06B` | 179 | Ridley's room places blue. |
| `chain-any-0010-DF8D` | 222 | The escape shaft's setup places red after the prior haze ended at 157. |

The vectors give the authored setup and the recorded boss result as inputs and
the presence and colour as outputs. The cases without a haze and the crossed
seal cases use invented content. The four cells and the pending placement are
asserted separately from the haze, following the shaft entry's seal vectors.
Do not supply the observed program or colour as a production input. The two
sides of the live setup need an indexed witness
or an existing played comparison before claiming production coverage.

## Room music content

The room version decoder already reads both music fields from each original state header.
The world importer carries them into the selected version's music. A zero set or track
field means that field makes no choice. A silence track is music content distinct from
no track. Decode each version independently and map authored identifiers through the
same music catalogue the reply uses. Keep the original source identifiers in import
and oracle decoding, with model-facing set and track names shared across both paths.
The version's metadata controls the request. Actual playback and start music have
their own owners.

Use the room's decoded fields as an import comparison. The placement witness uses the
passage's ordered music changes as replay outputs. For `chain-any-0005-E06B`, it compares the
changes at cuts 179, 184 and 279, using the sites in
[world-doors' decode](world-doors.decode.md).
The cached controls are outside the admitted Ceres production rooms. At cut 336 of
`chain-0224-D0B9`, where the room's set and track are already current, the queue gains
no request. A room with an unnamed set and named track writes its track at cut 344 of
`chain-0014-96BA`, 802 of `chain-0097-ACF0` and 244 of `area-norfair`. The doors
vectors cover both controls. The passage witness interprets a queued track under the
destination version's named set. The current track uses the current set. The two
identities can differ when the room names a track without naming a set.

## Screen history and the camera

The play room's screen kinds are at `$7E:CD20` through `$7E:CD51`. The old
camera treats 0 as Closed, 1 as Short and every other byte as Open. For the
source of the read sites and the index, see [camera decoding](world-camera.decode.md).
The trace below compares semantic observations. Early emulator fill and bytes
past the run have no scope in the first-room rule.

| Boundary | Original source | Observation |
| --- | --- | --- |
| Power-on | The common boot clear `$80:8493..84AD`, store `$80:84A5`. | All 50 become Closed in `any-power-on` cut 255. Neither cached stream shows a subsequent change until the first preset writes its own kinds. An opening with no preceding play room has no use of those positions before the first load. |
| Fight and discovery | `$8B:AEB8` and `$8B:AF6C`, [intro room decoding](world-intro-rooms.decode.md). | The fight and discovery installs at movie 2219 and 3517 open their collision rooms. The continuous movie has zero writes or camera reads of the play room screen run through menus, Intro, and Flight. The composition vectors also exercise both flashback entries with play history held. |
| First play preset | `$82:E88D..E8B7` (preset start), `$82:E878..E889` (table start). | At `any-ceres-arrival:164`, movie 8479, this preset replaces all three in-room entries. The suffix survives. The first camera read is at movie 8508. Its first retained read is at movie 8766 at the bottom of the shaft. |
| Passage | `$82:EB3D..EB67` (preset), `$82:EB28..EB39` (table). | The narrower hall reads a Short
retained after its two in-room entries at movie 8950. Ridley's one-screen room reads the Short
immediately after its own at movie 10162. The initial fourth entry is read 262 times. Initially
held entries 1 to 3 in one-based numbering are overwritten before any camera reads, and entries 5
to 50 have no semantic read on this path. |
| Changed kinds | The block reaction sites `$84:8B71` and `$84:8BAF` write the kinds. [World blocks](world-blocks.decode.md) describes the scroll controls. | The Ceres trace has no scroll-cell writes. At `area-brinstar:92` the scroll cell opens an in-room screen before the camera reads that same Open kind. Cut 391 closes it before the camera reads Closed. At cut 414 the camera reads below the last row. The paired Closed and Open controls give view tops of 507 and 511 px, respectively. Open reproduces the untouched recording. |

The table lists independent lsnes observations from the locked caches and a
continuous validation run, 15,196 matched cuts through movie 15,195. The
initial fourth kind was changed to Open after the boot clear in a separate
original run. Its mode, room sizes and camera positions, including subpixel
parts, matched on all 15,196 cuts while the camera read the changed kind
262 times. The camera distinguishes only Closed from the other kinds at
those read sites. Scoped Short and Open controls agree in the first shaft.
The whole movie therefore tests the handoff and its boundary, but needs the
separate viewport controls to distinguish a missing live screen run. The
first Landing Site cut at movie 15,196 preserves the history. The later
table-form load is beyond this proof.

### Handoff and restore checks

- Observe loaded room kinds only after the original writes them. The geometry
  and gameplay comparisons use the named views when their owners act.
  The observer proof uses the original's values for comparisons. At live
  power-on the ordinary first room has no previous play run to admit.
- A scoped seed that starts with a play run may admit that run at its
  boundary. Each next cut uses the resulting live run. A camera comparison
  must never provide the next expected kinds to the production step.
- Use the [screen history continuations](../../../../scenarios/vectors/world-room-loader.toml)
  for the paired cold preset and table, prior open and closed kinds across
  the same smaller preset, table replacement, both independent flashbacks,
  a live versus held block turn, and restored view and held touch. In
  `RL-scroll-kept-by-smaller-preset`, the block owner changes a screen before
  passage. Carrying the outgoing room's entry snapshot loses the change at
  zero-based cut 2 and leaves the destination view at 248 px at cut 3. Carrying
  the live kinds gives 254 px. The camera positions use [C-below-closed and
  C-below-open](../../../../scenarios/vectors/world-camera.toml).
  The scoped fixture supplies the same camera follow input to each member
  of a pair. Block-level controls use [world-blocks
  vectors](../../../../scenarios/vectors/world-blocks.toml).
- A separately scoped camera given a run already proves camera consumption.
  The continuation proof must get its camera room from the load and live
  block owner. A test of the current duplicate camera run can therefore
  pass its isolated camera vector while failing the cross-domain view.
  A held touch checked after restoring then needs to act on its next
  unpaused turn without a second touch.

## Integration references

[Passage inputs](../../../../crates/game/src/production/played/passage.rs) are checked before
installation.
