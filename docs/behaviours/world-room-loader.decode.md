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
(room-loader-r1), runs each kind's script of family steps over the vector file's content table
and compares every `after` field. On the 25 vectors it agrees
with all 114 compared fields; a model that does nothing agrees with 32 of them. Three changed
orders each fail a vector: placements after the setup (RL-setup-order), species rows laid as
each actor is placed (RL-colours-overlap), and the suit's row before the actors
(RL-colours-overlap, RL-actors-cut-early, RL-actors-cut-graphics). No recorded
scope compares the loader alone yet, so there is no per-frame count over the records: the
rows the records witness are the domain specs' (world-doors, world-shaft-entry,
world-landing-load, world-intro-rooms), whose own reference models and harnesses hold them.
The shared random values follow shared-random's rule (19, 368, 2113).

## Script order and the original

The `Passage` script's contents steps follow `$82:E4A9`'s order (music queued, clears,
`$82:EB6C`, colours, enemies, suit). The species rows are `$A0:8A1E`'s, laid as the enemies
load and before any enemy's init AI lays its own colours. The `Start` script takes the
`Passage` script's order, not `$80:A07B`'s (which fetches the tiles and colours, places the
enemies, and only then lays out the level and runs the setup): the start is one turn with NMI
off, so no cut or vector tells the two orders apart. Only the setup before the actors and the
actors' own stages are seen at a cut (gaps). The old slots going is
`boss_ceres_ridley::Clearing` today (`Leave(n)` at an interrupted cut, `Whole` otherwise).
