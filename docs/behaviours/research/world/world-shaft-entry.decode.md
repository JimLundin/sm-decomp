# Entering the Ceres shaft during the escape

This note covers the [shaft entry](../../world/world-shaft-entry.md). The frozen movement
implementation at `c44e3bcef` holds room 2 through cut 221 and the continuous escape
through cut 1,075. It reports `Load(DoorRule(ToCeresElevatorShaft))` on cuts 222
and 1,076, respectively. The room 2 row is `chain-any-0010-DF8D`. The following
shaft row is `chain-any-0011-DF45`. Vectors name the room 2 row `rS2`. The new game's
shaft row `chain-any-0001-DF45` leaves the shaft for the hall through door rule `$8F:E513`.
Vectors name it `rS1`.

## Sources

| Entry | Original source | What it publishes |
| --- | --- | --- |
| ShaftViewStarts | Incoming door from `$8F:DF8D` selects `$8F:E4E0..E512`. The game's start loads the shaft through `$82:E7D3`, whose `$82:E8D5` runs the same door rule and then the room setup; `rS1:0` already shows the setup's view and split. | A room mode request, identity matrix, centre and enabled affine bit. It sets the first rotation-table index to 34 without the reverse bit and sets the hold to 60. |
| ShaftViewStarts | Room FX through `$89:AB82` selects `$88:D928..D94F` | A line program for the HUD and room modes. Its table uses 31 lines of the HUD mode, then 112 of the room mode. The second mode remains set after the program's last line. |
| ShaftDoorSeals | Version `$8F:DF71` selects setup `$8F:C96E`, which places `$84:BA48` at (15, 38). There is no population placement in `$8F:C8BB`. | The placement's setup `$84:B9F1..BA47` preserves the low 12 bits of each of the four cell words and replaces the collision kind. It does not write any mark. Its one script instruction at `$84:AAE3` deletes the placement without a tile redraw. |
| ShaftDoorSeals | The shaft setup falls through to `$8F:C976` and calls `$88:DDC7`. | The room places a haze program. `$88:DDC7` chooses its colour by whether Ceres Ridley is dead (`$88:DEEB`, red, at `rS2:222`). The [room loader](../../world/world-room-loader.md#roomloadsetsup) supplies that colour to the haze, so the shaft entry vectors say only that a haze is placed. The ordinary shaft version uses `C976` without the four-cell placement. |
| ShaftViewEnds | `$82:E2F7` deletes every HDMA object through `$88:82AC` as it loads the door header | The line program `$88:D945` goes with the haze program, so the split ends for any doorway. `rS1` shows both gone at 293. The world-doors spec has the passage end the line effects as it takes the arrival. |
| ShaftViewEnds | `$82:E36E` calls `$88:82C1` after loading the room and state headers | `$88:8344` clears the affine bit `$7E:0783` for every room built. It doesn't touch `$7E:0056`, `$7E:0078..0083` or `$7E:07E1..07E3`. `rS1` shows the bit clear at 296 with the request still `07h`. |
| ShaftViewEnds | Door rule `$8F:E513..E51E`, run at the contents fetch by `$82:EB6C` | Writes `09h` to the mode request `$7E:0056` and clears the affine bit again. `rS1` shows the request `09h` at 325. |

The passage has selected the destination room header before this work. Inside the
contents fetch, `$82:E4A9` clears expiry-bound room objects and invokes
`$82:EB6C`. The room's ordinary placements come first, then the door rule and the
room setup. The room FX and the destination actors follow within the same work.
Once the slide has ended, `$82:E53C` runs block scripts once while the contents
fetch is still in progress. The door placement disappears then. Its collision
changes remain. `$82:E4A9` is one routine: `$82:EB6C` (the setup) always runs before the wait
at `$82:E526` and the block-script call at `E53C`. When the slide has already ended as the
fetch starts, both run in one turn, setup first. The new placement's first instruction
`$84:AAE3` then runs on that call, so it retires on the same turn.

### The shaft's tile sheet (no entry)

The passage's tile fetch `$82:E3C0` decompresses the destination version's tileset tiles to
`$7E:2000` and copies `$7E:2000..6FFF` to VRAM `$0000..27FF` for every room. It has no test of
the door rule or the room setup. The CRE branch at `E464` depends only on the CRE bitset.
The two shaft versions name tilesets 11h (`$8F:DF57`) and 12h (`$8F:DF71`), at `$8F:E73B` and
`$8F:E744`. They share the tile table (`C2A75E`) and the tiles (`C0E22A`) and differ only in
their palettes (`C2C104` and `C2C1E3`). The new game's ordinary version (`rS1:0`) and the
escape version at the end of its tile fetch (`rS2:221`) have the same tiles pointer
`$7E:07C3..07C5` and the same 2800h uploaded words. The exit fetch `rS1:303..324` uploads the
hall's tileset in the same way. So the sheet is a plain tileset upload with no choice of
version in it, and it belongs to room loading's platform side (R2's VRAM uploads, AF2's
tilesets). Game's `room_loading::shaft_sheet` test for `CeresHazeDoorShut` is a stand-in
for "upload the version's tileset". Once the passage uploads tilesets generally, that test
goes. The BG2 staging shadow is the decompressed tileset left in `$7E:2000..`, which later
fetch work overwrites from `rS2:225`.

[Bank 8F](https://patrickjohnston.org/bank/8F) · [Bank 84](https://patrickjohnston.org/bank/84) · [Bank 82](https://patrickjohnston.org/bank/82) · [Bank 88](https://patrickjohnston.org/bank/88)

## Record comparison

| Quantity | Mapping |
| --- | --- |
| HUD and room mode requests | Low bytes at `$7E:0055` and `$7E:0056`. The room split uses the published mode bytes at `$7E:07EB` and `$7E:07EC`. |
| Affine state | Enabled at `$7E:0783`. The requested matrix (signed 8.8) at `$7E:0078..007F` and pivot at `$7E:0080..0083` are the vectors' `requested_matrix` and `requested_pivot`. The PPU's matrix and centre at `$211B..2120`, from the record's picture block, are `published_matrix` and `published_pivot`. They are separate from `$2105`, the vectors' `ppu_mode`. Observe outside and flip settings through PPU `$211A`. |
| Publication | NMI's `$80:92E3..92FC` uploads the affine registers when either `$7E:0055` or `$7E:0056` selects mode 7, and otherwise leaves them. The display (E4) owns this upload, and the spec states it under Out of scope. The constructed vectors carry no `published_*` field. The recorded observations keep `published_*` and `ppu_mode` as the display's consequence, compared through the display route. The HUD mode is always `09h` here, so on these rows the published transform follows the room mode request. It takes the setup's identity and pivot on the setup's cut, 222. |
| Rotation seed | `$7E:07E1` gives sample and direction, `$7E:07E3` the hold. The incoming hall uses the former word for debris delay. At cut 221 its value is 2. It is replaced at 222. The hold already reads 60 at 221, so a constructed case checks the overwrite from a different hold. |
| Room cells | `$7E:07A5` × `$7E:07A7` gives 16 × 48. Cell words at `$7F:0002` and marks at `$7F:6402`. Compare all 768 words and marks. The vectors' `sealed_cells` lists the four door cells whose kind nibble reads 8 (solid) at the cut. |
| Door placement | `$7E:1C85` holds `BA48` on cuts 222–233 and clears at 234. Its location word at `$7E:1CD5` names the first sealed cell. |
| Haze and mode line program | Active slots at `$7E:18B4` and instruction positions at `$7E:18CC`. The programs are already present on cut 222. `hud_lines` is 31 while the mode line program (`$88:D939` or `D945`) is active and `"None"` otherwise. The 31 comes from the program's table at `$88:D928`. `haze` is `"Placed"` while either haze program is active, at any of its positions: `$88:DED3`, `DEE2` or `DEE6` (Ceres Ridley not dead, as on `rS1` up to 292), or `DEEB`, `DEFA` or `DEFE` (dead, as on `rS2` from 222). |
| Passage steps | The door transition function `$7E:099C`. A step takes effect on the cut after the first cut that shows it pending. `E2F7` (leave) is 293 on `rS1` and 157 on `rS2`. `E36E` (build) is 296 and 160. `E4A9` (fetch) is 325 and 222. |

At cut 221 the destination grid already has the four open door cells. At interrupted
cut 222 they are solid, the placement and both line programs are present, and the
matrix and pivot have reached both their mirrors and the PPU. The PPU mode at that
cut still reads the HUD value `09h`. The room rule writes `07h` to the hardware as
it runs, but NMI's upload `$80:91FD..91FF` writes the HUD mode again. Independently,
`$80:92E3..9336` prepares the room mode value for the line program and uploads the
affine registers. The inactive affine hardware registers at 221 retain an earlier
transform even though the entry's software matrix is zero. Initialize both on 222.

At cut 234 the slide is complete and the placement retires. The fetch phase is
still visible, changing on 235. The PPU mode first reads `07h` on the interrupted
brightening cut 239. On 240 it again reads `09h` after the register upload.
The line program determines the mode during scanout. Its room mode request and
the PPU mode at a cut are distinct comparison fields. The R2 witness compares
the setup's view and affine registers. It observes the PPU mode separately and
does not infer a line schedule from one mode value. The setup leaves the slide's
scroll, the affine repeat and flip controls, and the room's current escape stage
where their owners put them.

[Bank 80](https://patrickjohnston.org/bank/80) · [Bank 89](https://patrickjohnston.org/bank/89)

## Production join

The door rule and room setup already have typed variants `ToCeresElevatorShaft` and
`CeresHazeDoorShut`. The loader can run this static setup from those variants. Its
current `PlmPopulation::placed_blocks` sees only population scroll and extension
entries, so filtering that population cannot find this separate room setup. The
setup variant identifies one fixed closing placement. Attach its anchor in the
typed setup content for the loader. Apply the four-cell write to the built room at the early contents hook. Preserve each
typed `data::level::Block`'s tile and enter its solid kind with the prior mark.
Rebuild movement geometry and omit these four cells from the usable doorways.
Carry the passage's already selected arrival through the slide. A loader that
closes the cells during the passage's `load` changes the pre-setup cut.

Publish a typed affine view and shaft rotation seed to the screen and actor
consumers. Keep the mode request and the renderer's HUD mode separate.
`game::state::video::Mode7` and the runtime's affine renderer can encode the
matrix and pivot. The played loader still needs the handoff to the display
scheduler and record comparison. Placement retirement follows the block-script
turn. E4/T1 owns the scanout and the actual cut of publication. The haze
placement is part of the room setup, and the haze owner runs its subsequent
display decisions. The static setup needs production and typed content wiring.
The static rules fit the existing cell and display types. Separate the early setup
result from the actor result in the contents join. The current loader rejects both
at the same early call, ahead of their independently visible cuts. An R2-only
proof must scope the setup fields. The full passage still needs actor clearance
and placement at their own opportunities.

Game differs from ShaftViewEnds in two places. `passage.rs` `load` copies the previous room's view,
affine bit included, into the room the passage's `load` makes, where the original clears the bit at
the build (`rS1:296`). `shaft_entry.rs` sets the exit's request to the stored HUD mode, where the
original writes the tiled mode `09h`. The two agree while the HUD mode is `09h`. The copy of the
transform into `displayed` is the display's per-cut upload (E4). It stays in platform display code
that reads the model's view, and this domain's model doesn't produce it: the spec's vectors give the
requested transform only.

## Separate actor boundary and elevator handoff

| Cut | Actor-side observation |
| --- | --- |
| Room 2 221–224 | Old hall actors are being removed. At 222 one hall vent and two hall door actors remain. At 223 and 224 their slots are empty. |
| Room 2 225 | The two destination door actors are initialized in slots 0 and 1. The first is the overlay and the second is the invisible wall. Eleven directed shaft vents occupy slots 2–12. The first actor's pre-explosion tile upload reaches VRAM here. |
| Room 2 239 | The overlay enters rumble with 48 turns left and the first platform tile selection. The beacon's palette animation waits for the palette fade. |
| Room 2 241 | The first rumble spawn publishes a particle and requests the explosion sound. The passage disables effects at this cut, so the sound queue stays unchanged. Earlier room 2 falling debris has its own creator and clears in the fetch. |
| Shaft 34 | The overlay hides and enables rotation. The room's first rotation turn counts the 60 hold down to 59. |
| Shaft 94, 96 | The room reads the first rotation-table sample at 94 and advances the sample cursor. The first nonidentity matrix is published at 96. |
| Shaft 164 | The elevator trigger enters the elevator scene and gives it the locked standing pose and its initial hold and fade state. Rotation remains live in that scene. |

The destination actor order is from the room's population. Loading and initialization
run at `$82:E4D4..E4DB`. The two door actors initialize through `$A6:F6C5`, and the
overlay's upload and target palette are actor output. The first run `$A6:F7BD` queues
the platform tile update before switching to rumble. Rumble spawns at `$A6:F7DC`,
then the room's rotation uses `$89:ACC3`. Vents, invisible wall, overlay, platform
tiles, beacon, dust, explosion and falling debris keep their actor or presentation
owners. The current loader's `TurningShaftVent` guard and the shaft lights' escape
guard remain meaningful.

The elevator trigger at `$89:ACC3..AD17` requires the rotating stage and ordinary
play, centre x greater than 112 and at most 144 px, centre y at least 75 and below
128 px, and zero vertical speed. It requests the standing pose in the previous
facing, resets the animation's new step and pending pose changes, locks Samus,
starts a 60-turn elevator hold and clears fade counter and delay. Shaft cut 164
shows (144, 75) px in whole coordinates, standing left, a hold of 60 and both
fade values zero. Pass these intents
to movement, appearance and the elevator scene. The display keeps receiving the
shaft's affine view as the new scene begins.

The first sound request is an actor intent. The source calls the library 2 queue entrance
at `$A6:F83B`. The sender's disable check `$80:90E7` applies while `$7E:05F5` is set.
The lane's head and tail at `$7E:0644` and `$7E:0647` hold at cut 241.

[Bank A6](https://patrickjohnston.org/bank/A6) · [Bank 90](https://patrickjohnston.org/bank/90)

## Evidence

The reference model is `~/scratch/collab/shaft-entry-1004-obs/reference.py`, with its output in
`reference.log`. It takes the passage's leave, build and fetch steps from `$7E:099C` and the
block-script turn as inputs. Per cut, it compares the room mode request, HUD mode, affine bit,
split, requested matrix and pivot, and rotation seed. It applies the display's upload rule
(`display_publish`, E4's) after each cut to compare the published matrix and pivot; the
constructed vectors don't use it:
- `rS1` 251 to 419 (leaving the shaft at the new game): 161/161, against 42/161 for a model that
  does nothing.
- `rS2` 151 to 278 (the passage into the shaft and its fetch): 128/128, against 71/128.

The door cells and the placement hold on `rS2` 222 to 278 and the shaft row 0 to 164 (222/222).
The haze mapping reads `"Placed"` on every `rS1` cut from 0 to 292 (293/293), with the
not-dead program.
The model agrees with all eight constructed vectors and all five recorded vectors. These faults
each fail a vector: a 30-line split, a sealed fifth cell, a reset matrix on the exit, a build
that keeps the affine view, a split that outlives the passage, a placement that survives a
same-turn block-script call, and an ordinary version that seals. A model that keeps the affine
bit through the build fails `rS1` at 296. One that ends the split at the exit setup fails at
293. These are observer checks. Indexed production replay still needs the installer and the
separate actor, haze and display routes for the remaining comparisons.

The escape setup preserves the mark byte independently of the new solid kind. The shared
cell projection carries the complete mark value through that edit. The synthetic seal case
uses two typed marks on the four changed cells and a third on an adjacent unchanged cell.
The level-tile adapter's round-trip witness exercises all 16 kinds, 256 marks and four
orientations. The live room checkpoint witness must check the edited geometry after fresh room
admission, where a cell rebuilt from content alone would lose the edit.
