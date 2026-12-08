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
(room-loader-r1), runs each play kind's script of family steps, the turn's refusal checks in
the Boundary's order, the named starts and the flashback's own load over the vector file's
content table, and compares every `after` field. On the 52 vectors it agrees with all 226
compared fields; a model that does nothing agrees with 99 of them. Each of these changed rules
fails a vector: clearings sent as totals (RL-actors-clearings); a second `Whole` after
`Graphics` (RL-actors-graphics-then-done); the reply not awaited (RL-reply-waits); the random
number not carried through the reply (RL-actors-order, RL-actors-cut, RL-colours-overlap); a
refusal kept after a later turn succeeds (RL-refused-then-built); named starts ignored
(RL-start-named, RL-refuse-elsewhere); the version's checks before what the turn knows
(RL-refuse-start-other-room); a passage's room unchecked (RL-refuse-passage-room); a passage's
version unchecked (RL-refuse-passage-version); a start's doorway unchecked (the model cannot
run); the first block-script turn always later (RL-setup-same-turn); a start place's doorway
ignored (RL-start-place, RL-start-place-rule). Slots are each entry's index in the population,
as the importer gives them (`crates/import/src/actors.rs`). No recorded scope compares the
loader alone yet: the rows the records witness are the domain specs' (world-doors,
world-shaft-entry, world-landing-load, world-intro-rooms, boss-ceres-ridley), whose own
reference models and harnesses hold them. The shared random values follow shared-random's rule
(19, 368, 2113).

## Script order and the original

The `Passage` script's contents steps follow `$82:E4A9`'s order (music queued, clears,
`$82:EB6C`, colours, enemies, suit). The species rows are `$A0:8A1E`'s, laid as the enemies
load and before any enemy's init AI lays its own colours. The `Start` script takes the
`Passage` script's order, not `$80:A07B`'s (which fetches the tiles and colours, places the
enemies, and only then lays out the level and runs the setup): the start is one turn with NMI
off, so no cut or vector tells the two orders apart. Only the setup before the actors and the
actors' own stages are seen at a cut (gaps). The old slots going is
`boss_ceres_ridley::Clearing` today (`Leave(n)` at an interrupted cut, `Whole` otherwise).

## Round 2 sources

- A start's entrance: `$82:E7D3` runs the door ASM of the load station entry's door pointer
  (`$078D`), and the state header's door condition reads that same pointer, so a start's version
  and its rule follow the start place's doorway. The new game into Ceres runs the preface as
  every start does (this note's StartLoad row); its load station entry is the Ceres start,
  which the importer has not written yet.
- The platform's progress: the harness reads it from where the cut interrupted `$A0:8A1E`'s
  neighbours: inside the slot clear loop (`$A0:8A7F..8A87`, the slot from X, 64 bytes a slot)
  `Gone(n)`, `n` the slots cleared so far, or `Setup` when none; inside the enemy graphics load
  (`$A0:8AA9..8AB0`) `Graphics`; elsewhere `Done`. Game's `passage::ActorFetch` is this reading
  under other names (`Clearing(0)` `Setup`, `Clearing(n)` `Gone(n)`, `Graphics`, `Place`
  `Done`); its `Clearing(n)` is a total, which game turns into increments
  (`station::cleared_before`); the spec's clearing carries the increment itself.
- The first block-script turn: game retires the shaft's door placement when the doors' report
  for the contents frame lists `Blocks` (`passage::finish_passage`); a start's PLM handler first
  runs on the first gameplay frame after `$80:A07B`.
- The population: each enemy population entry's slot is its index in the population
  (`$A0:8A1E` loads them in order; the importer's `ceres_doors` and `ceres_vents` keep that
  index). The overlay is a door entry with its own index. Game's `room_loading::placed` and
  `actors_of` are replaced by boss-ceres-ridley §22.5; game's guard on mounted vents (the
  escape, with the shaft's view turned) becomes that section's `PopulationUnsupported`, which
  reads no view.
