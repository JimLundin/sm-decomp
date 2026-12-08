# The HUD and the mini-map: decode notes

For the observer, the adversary and the domain harness's decoder only. Implementers never see this
file (MODEL §5). It holds every source the spec draws on: the original's routines, its RAM and its
codes. Addresses are the bank logs' (`$TEMP/banklogs/bank_*.txt`,
https://patrickjohnston.org/bank/).

## How the spec was made

Behaviour first: the 32 rows cached in $TEMP/collab/more-caches/cache were dumped per frame by
$TEMP/collab/hud-spec/dump (a cdylib over `oracle_record`, run by dumprun.py; output in
$TEMP/collab/hud-spec/out): the HUD's WRAM tilemap and the explored bitmap whenever they change,
the HUD's VRAM rows, the words of §State and §Inputs, and the APU port 1 writes. The bank logs were
then read to name the cases and pin the arithmetic. The observer's reference model, model.py in
the same directory, runs a frame in the spec's terms (cells, map cells, items); gen.py turns each
record pair into a vector of the spec's format and runs the model over it.

Over the 14,947 record pairs that ran one frame of gameplay in one room (game state 8 at both,
`05B6` advanced by one, the same room `079B`), with the 20 pairs where a count fell left out (the
first rounds' shot mask; why_shot.py reports them apart, below the table):

| Part | Frames | Model | Null model |
| --- | ---: | ---: | ---: |
| status bar (every cell but the window's, the values last shown) | 14,927 | 14,927 | 14,328 |
| selection (`09D2`, `0A04`) | 14,927 | 14,927 | 14,850 |
| mini-map (the window's 15 cells, the explored bitmap), pose unchanged | 11,900 | 11,900 | 10,516 |
| mini-map, pose changed | 3,027 | 3,019 | 2,673 |
| all of the HUD, pose unchanged | 11,900 | 11,900 | 10,077 |

The 8 pose-change frames it misses are turnarounds and pose transitions (chain-0012 769,
chain-0057 65, chain-0059 263, chain-0097 155, 429, 518, samus-grapple-walljump 53,
samus-screw-attack 524) where bank `$91`'s pose change moved her across a screen boundary after the
mini-map read her (`$90:E734` runs before `$91:EB88`); with record N's position all 8 match. The
other 3,019 pose-change frames are only consistent with the model, not proof of it: the mask covers
them because it is keyed on `0A1C`, not on the writer (§Harness), so report them as masked.

**The 20 count-fell pairs** (why_shot.py): in none of them did the weapons cancel the selection
(chain-0059 431 and chain-0100 7 change it by Select; the other 18 keep it), so the weapons' drop
is none on all 20. Run with it none, the model agrees on all 20: status bar 20, selection 20,
mini-map 20 (11 of them pose-change frames). A count also falls without a shot (a crystal flash),
and a shot that doesn't cancel still fell under the old mask: the count is a proxy, which is why
§Harness keys the cancel on its writers.

mm_bytes.py is the mini-map's update byte for byte (`$90:A91B`, `$90:AA43`, `$90:AB75`). On
4,000 random states at every column the window can start in (xcheck.py) it and the spec's cell
rules (mm_cells.py) agree on every cell and every explored bit, and xcheck_vectors.py runs every
vector with a mini-map (36 of them, the four `BossBlanksTheMap` ones aside) through it: 34 agree.
The two that differ are spec §1.5's choices, C-mm-first-columns-row-1 and C-mm-her-cell-outside
(§Findings, the map's outer edge); C-mm-last-row and C-mm-last-columns-row-30 agree only because
mm_bytes.py pads the bitmap with zeroes. No record reaches the map's first or last two columns,
so `FirstColumnsShift` and `LastColumnsShift` rest on that cross-check.

vectors.py picked the recorded frames (at most two per outcome tag, from different rows, from
frames the model matches, outside the masks), which are now the harness cases (§The harness cases),
and cons.py wrote the constructed vectors. Round 3's files are in $TEMP/collab/hud-spec-r3:
model.py is the reference model over a picture set read from the vector file, convert.py and
build.py wrote the current `scenarios/vectors/interface-hud.toml` (the invented pictures, the twins, the
named bosses), and migrate.py (seed 7) then gave every picture a fresh number and made the
mini-map's off a State (§Adversary 79's fixes), and vecrun.py runs the 72 vectors: 72 of 72 agree.
real_content.py checks the file for the game's content (§The harness cases, §Adversary 79's
fixes). Round 4's are in $TEMP/collab/hud-r4: scripts/edit_vectors.py wrote the file's
column-first keys and its three new vectors (§Adversary 83's observer items), model.py reads the
keys column first and vecrun.py ran the 75 vectors: 75 of 75 agree (82 of 82 after §Adversary 92's
fixes). mutants.py runs eight mutants of model.py, each killed (the three new ones by one new
vector each, and by no vector of round 3's file). xcheck4.py runs the 39 vectors with a mini-map
update through mm_bytes.py, the file's invented map blank and diagonal in place of the vanilla
ones: 37 agree, and the two that differ are spec §1.5's choices, as above. real_content.py there
reads the HUD's keys column first: 0 hits. scripts/ovr.rs and scripts/join.rs (cdylibs over
`verify`, run by scripts/run.py) count the overrun records of cache-v2 (§Harness). Round 5's are
in $TEMP/collab/hud-r5: scripts/edit_vectors.py gave the invented pictures their flips and
wrote two vectors (§Round 5), model.py now draws every picture with its flips, vecrun.py: 84 of
84 agree, mutants.py: 21 mutants, each killed, xcheck5.py (xcheck4.py with the map's blank's
flips kept): 41 of 43, the two §1.5's choices, and real_content.py: 0 hits.

**Row names.** The chain rows go by opaque ids, as in the camera's notes, and so does one row
whose name is a lexicon match:

| Id | Row |
| --- | --- |
| r01 | chain-0012-91F8 |
| r02 | chain-0013-92FD |
| r03 | chain-0014-96BA |
| r04 | chain-0057-9FBA |
| r05 | chain-0059-A293 |
| r06 | chain-0097-ACF0 |
| r07 | chain-0100-B07A |
| r08 | chain-0106-AD5E |
| r09 | chain-0220-D017 |
| r10 | chain-0224-D0B9 |
| r11 | chain-0232-D5A7 |
| r12 | samus-square-slope-reserve |

## State

| Quantity | RAM | Decode |
| --- | --- | --- |
| the HUD's cells | `$7E:C608`..`C6C7`, 3 rows of 32 words (BG3 tilemap rows 1 to 3; the top row, VRAM `$5800`, is uploaded only by the HUD's initialisation `$80:9A79` and is published at new-file setup, §New-file setup) | each word: picture bits 0-9, colour set bits 10-12, h-flip bit 14, v-flip bit 15; bit 13 (priority) is set in every word the HUD writes and in every recorded word: a word without it is a harness defect |
| the values last shown | `0A06` energy, `0A08` missiles, `0A0A` super missiles, `0A0C` power bombs, `0A0E` the item | counts as is; the item as below |
| the selected item | `09D2` (HUD item index) | 0 none, 1 missiles, 2 super missiles, 3 power bombs, 4 grapple, 5 x-ray. Every store to it, with its owner and whether it lands in a compared pair: §The selection's writers |
| the one-shot item | `0A04` (auto-cancel HUD item index) | the selection is the one-shot item when `0A04` = `09D2` ≠ 0; not when `0A04` = 0; any other value is a harness defect. The original keeps `0A04` 0 or equal to `09D2`: Select writes both (`$90:C50A`..`$90:C516`), item cancel and `$90:BF25`/`$90:C091` clear both, `$90:BF41`/`$90:C0A6` clear `09D2` only when `0A04` is 0; the rainbow beam clears `0A04` alone (§The selection's writers) |
| the mini-map is off | `05F7` of record N | ≠ 0. Set only by `$90:A7E2` (the bosses; the cached samus-ceres-push starts with it set), cleared only by the writers of `the mini-map turned on` (§Inputs): this domain's own memory, so State, read by the mini-map on later frames |
| the explored cells | `$7E:07F7`..`08F6` (the current area's map tiles explored) | bit `7 − c mod 8` of byte `page × 80h + y × 4 + (c mod 32) div 8` is cell `(page × 32 + c mod 32, y)`; the map's row 0 is the bitmap's row 0 (rooms start at row 1: `07A3 + 1`) |

**RAM shape** (fields decoded as one word copied as is): the HUD's cells, one word each. A cell is
a picture, its colour set and its flips, which is what the player sees; the word's fields are
those, with the priority bit, which is constant, dropped. The counts last shown are counts.

**The item order.** The spec's item order (none, missiles, super missiles, power bombs, grapple,
x-ray) is `09D2`'s code order. It is kept because it is behaviour the player sees: Select cycles in
it and it is the icons' left-to-right order on the HUD (§1.1). An implementer may declare the items
in any order; the cycling's order is the spec's data.

Not State: `077C` (the palette bits the highlight routine is passed, written and read inside
`$80:9CEA`); `060B` (the bit index of her map cell, written at `$90:AA4F` and read back at
`$90:AA56`..`$90:AA6A` in the same update; `$86:EBDD` and `$A0:9577` use the word for other things);
the scratch `$12`..`$34`.

## Inputs

| Input | RAM | Decode |
| --- | --- | --- |
| frame count | `05B5` low byte of record N (the 8-bit counter the NMI increments when the frame finished, `$80:95ED`; zeroed at a door) | as is; the HUD reads it during frame N+1's main processing, before NMI N+1 increments it |
| energy | `09C2`, `09C4` of N+1 | as is; damage lands before the HUD's turn (`$A0:9785`, `$A0:A306`); the running-out-of-health check (`$82:DB69`) after it |
| reserve | `09D6`; `09C0` (reserve health mode) | `types::supplies::ReserveMode`: `Automatic` when `09C0` = 1, `Manual` at 2, `NoTank` at 0 (not obtained) |
| missiles, supers, power bombs | `09C6`/`09C8`, `09CA`/`09CC`, `09CE`/`09D0` of N+1 | count, capacity, as the status bar `$80:9B44` reads them |
| her stock as the frame begins | `09C6`, `09CA`, `09CE` and `09A2` of record N | the counts and the equipment the switch `$90:C4B5` tests (`$90:C539`'s handlers). It runs in `$90:DCED`, the first call of `$90:DCDD`, from the current state handler `$90:E6C0`, which main gameplay calls at `$82:8B58`; before it only enemy selection, the debug handler, palette effects, the pose input handler and the block-inside handling run, and none writes these. The projectiles (`$90:DD00`, in the same `$90:DCDD`) and the pickups (the PLM handler `$82:8B71`) change them after it, so record N's values are the ones it reads |
| equipment | `09A2` (equipped items), record N (her stock as the frame begins) | bit 4000h grapple, 8000h x-ray |
| item select, item cancel | `8F` (newly pressed) and `8B` (held) of record N, against the bindings `09BA` (item select) and `09B8` (item cancel) | `Pressed` when `8F` has the binding; cancel `Held` when only `8B` has it |
| who moves her, she faces the screen | `0A42` (Samus current state handler) and `0A1C` (pose) at record N, as the frame begins (#1010; this row read N+1 before) | who moves her: `$E695` (normal) the player, `$E6C9` (demo: the title's demos, `$91:8813`) a demo, any other someone else, and the elevator at game states 20h and 21h (§#1010 below). She faces the screen (`types::Facing::Screen`) when `0A1C` ∈ {0, 9Bh} (facing forward, `$90:DCE0`), and otherwise left or right, from `0A1E`'s low byte (4 `Left`, 8 `Right`; in the damage boost's poses 4Fh and 50h that byte is her travel, against her facing, as world-camera's decode notes say). The HUD treats left and right alike; she can switch when the player or a demo moves her and she doesn't. `$90:DCE0` runs in the current state handler, before the pose change `$91:EB88` in the new state handler, so the pose it reads is record N's. Both handlers call `$90:DCDD` (`$90:E6C0`, `$90:E70A`), which switches through `$90:DCED`. The opening's scenes set `$E6C9` too (`$8B:AF4A`, `$8B:AFF7`) and run it in game state 1Eh (`$8B:8E12` calls `$90:E692`): hits at `$90:C4BD` on any-intro-2219 (1,197 pairs) and any-intro-4323 (128). 1Eh is a step outside play (spec §1.3) all the same: the opening drives her with its own input, which never presses item select or item cancel (on both rows `09D2` moves only at `$8B:AF44` and `$8B:AFF1`), so the selection does not switch. The opening's item-controls opportunity is separate from the HUD frame and remains eligible for the opening's demo when she faces away |
| the selection dropped | the stores of §The selection's writers owned by other domains, the weapons' among them | a hit in frame N+1 (an instruction hit, as `collected` is named). In a frame of play, before the status bar: the weapons' drop, `Selection`: their stores `$90:BF25`, `$90:BF41`, `$90:C091`, `$90:C0A6`, the special beam attack's `$90:CCE9`, the one-shot grapple beam put away, `$9B:C8BE`, `$9B:C9B3`, `$9B:CA5E`, `$9B:CBF4` (each reached only when `0A04` ≠ 0), and the one-shot x-ray scope put away, `$88:8A9C` (likewise); cache-v2 watches the first four on every row, not the other six (§The harness, what the integrator needs). Also before it: `$A9:C4E5`, `$A9:C512`, `$A9:C537` (the rainbow beam: `Selection`), `$A9:C4EB`, `$A9:C518`, `$A9:C53D` without one of those (`OneShot`), `$90:AD70` from `$A3:9548` (an elevator starting: `Selection`); a frame with drops of both kinds decodes as `Selection`; after it: `$82:DCCF` (game state 13h, after `$82:DC83`'s main gameplay: `Selection`). On a step outside play: `$90:AD70` from `$82:E4A9` (a door's passage), `$8B:C655` (game state 25h): `Selection`. `$90:AD70` is reached only with `09EA` (the icon cancel option) ≠ 0. None but the weapons' first four is watched: until they are, decode `$82:DCCF` from the pair's game states (N 13h: `09D2` and `0A04` read 0 at N+1 by that store) and treat any other unexplained clear of `09D2` as a harness defect |
| a new area | `$82:DF99` and `$82:DFB6` in the door transition (`$82:E373`, `$82:E37C`, game state Bh) | when the door's properties (`$83:0002 + 078D`) have bit 40h (the area changes): `$80:85C6` saves `07F7`..`08F6` to the old area's `$7E:CD52 + area × 100h`, `$80:858C` loads the new area's (and `0789`). The new area's explored cells are `07F7`..`08F6` at the end of that step; Progress owns the per-area copies |
| why no click | `0A1F` low byte, `0D32`, `0A78` at N+1 | 3 spin jumping, 14h wall jumping; `0D32` ≠ `$C4F0` the grapple beam is out; `0A78` ≠ 0 time stopped |
| collected | the item PLM instructions | a hit at `$80:99CF`, `$80:9A0E`, `$80:9A1E`, `$80:9A2E` or `$80:9A3E` in frame N+1 names it; cache-v2 watches all five on every row |
| the mini-map runs | `0A44` (Samus new state handler) at N+1 | runs for `$E725` (normal), `$E7F5` (title demo, `$90:E801`), `$E86A` (appearance), `$E8DC` (locked), `$E8EC` (elevator), `$E8AA` (Ceres, which calls normal); not for `$E7D2` (debug), `$E833` (intro demo: the spec's "while the game's opening shows her"), `$E8D6` (station), `$E8D9` (drained), `$E902` (gunship), `$E8CD` (an RTL: her death, set by `$90:F305` in Samus command 11h; chain-0059-A293 from pair 584→585, chain-0220-D017 from 144→145, which decoded as an error before this row named it). The title demos themselves are the demos' domain |
| the mini-map turned on | the stores of 0 to `05F7` | in a frame of play or a step outside play alike (spec `OutOfPlay`). Until the stores are watched, decode it from `05F7`: nonzero at N and 0 at N+1 (only these stores write 0 to it, and only `$90:A7E2` writes it nonzero); this misses a turn-on followed by a boss in the same frame, which no vanilla frame holds. Once watched: true when one is hit in frame N+1; the writers: `$80:C4AF` (a load at a station), `$82:8767` (the demos' load), `$82:E1C4` (a door's start, before the new room's enemies load at `$82:E4D4`, so a boss of that room turns it off after), `$88:82F3` (the new room's effects setup), `$90:F233` (Samus command 8, called only in game states 6, 1Fh and 28h, before state 7: part of a new game or a load), `$A4:90C4` (Crocomire's skeleton flowing down the river). Only the last, `$A4:90C4`, can land in a compared pair; the others are a door's, a load's or a new game's, outside gameplay or in skipped pairs |
| a boss encountered | a call of `$90:A7E2` outside game state 8, with the boss `179C` (3 Kraid, 5 Ridley in Norfair, 6 Crocomire, 7 Phantoon, 8 Draygon; 1 Ridley in Ceres) | the calls: Crocomire `$A4:8A7F` (in its initialisation AI `$A4:8A5A`), Draygon `$A5:86F7` (`$A5:8687`), Ridley `$A6:A122` (`$A6:A0F5`, before its Ceres/Norfair branch, so Ceres Ridley too), Kraid `$A7:AA7C` (`$A7:A959`), Phantoon `$A7:CE24` (`$A7:CDF3`); these five run from Load enemies `$A0:8A1E`, called in the door transition (`$82:E4D4`) and at game load (`$80:A0CA`), never on a game-state-8 frame, so no gameplay pair can show them: the door and load domains supply the event, as a step outside a frame. Only while the boss lives: Kraid's initialisation returns at `$A7:A9DB` when he is dead (the test at `$A7:A976`), Crocomire's branches past the call when the area's mini-boss is dead (`$A4:8A7A`), Ridley's returns at `$A6:A10D` when the area's boss is dead (`$A6:A0F5`..`A0FF`); Draygon's and Phantoon's have no test, but their rooms (`$8F:DA60`, `$8F:CD13`) take the state for their boss dead (`$8F:DA8C`, `$8F:CD3F`, condition `$E629`), whose enemy population is empty (roomstates.py reads the ROM's room states), so neither runs. Ceres Ridley (`$A0:E13F`) shares Ridley's initialisation with boss id 1, which the table lacks: the map blanks and nothing is explored; Norfair Ridley (`$A0:E17F`) is id 5. Ceres's room state for Ridley dead (`$8F:E0E1`) has no `$E13F`. The screens from the table at `$90:A83A` (boss ids 3 Kraid, 5 Ridley, 6 Crocomire, 7 Phantoon, 8 Draygon, Ah Mother Brain); boss id 1 isn't in it, so Ceres Ridley's screens are none |
| Mother Brain falls | a call of `$90:A7E2` in frame N+1 with `179C` = Ah | Mother Brain's `$A9:8809` is in her first phase's body function `$A9:87E1`, in gameplay: it runs once her glass is destroyed (`$80:8233` with 2), Samus's x is below ECh (`$A9:87F1`) and her brain's health is 0 (`$A9:87F9`), with the form set to fake death (`$A9:8805`), the music changed and her wall sealed: her first form falls, and the bosses' domain supplies the event |
| the HUD's pictures | the importer (§The HUD's pictures) | by name; the clean model holds none |
| her position | samus-movement's `position_after_moves` (`MovesAsShePosed`), its pixel parts; until the harness takes it from that model, `0AF6`, `0AFA` of N+1 | the value `0AF6`/`0AFA` hold at `$90:E734`'s call of the mini-map, after the movement handler `$90:E731` and before the pose change `$91:EB88`; from the records, masked on pose-change frames (§Harness) |
| her room | `07A1`, `07A3` (room map X, Y); `07A5`, `07A7` (width, height in blocks) | cell `[07A1, 07A3 + 1]` |
| her map | `079F` (area); the tilemap at the long pointer `$82:964A + area × 3` (800h words: the left page's 32 rows of 32 words, then the right page's); the charted bitmap at `$82:9717 + area × 2` (bank `$82`, 100h bytes, laid out as the explored bitmap); `0789` (current area's map collected) | a picture is a word's bits 0-9, 14 and 15 (its colour bits are replaced); a cell `(c, y)` is word `page × 400h + y × 20h + c mod 32` |
| the beyond pictures | the 800h words after the area's tilemap | in ROM the area maps are consecutive 1000h-byte blocks of bank `$B5` (Brinstar `$8000`, Crateria `$9000`, Norfair `$A000`, Wrecked Ship `$B000`, Maridia `$C000`, Tourian `$D000`, Ceres `$E000`), so the beyond pictures are the left page of the block after: Crateria's are Norfair's, Brinstar's Crateria's, Ceres's whatever `$B5:F000` holds. Beyond `(c, y)` is word `800h + y × 20h + c` |

## Opening item controls

The entry mapping above distinguishes a demo turn which runs the controls from a turn which
skips them. In `any-intro-4323`, the existing $90:C4BD watch has 128 pairs, through the
release at cut 128. The demo sample never presses Select or Cancel. Selection is unchanged on
release and the cannon delay reads ready at cuts 127 through 129 ($0AAA = 2). At release the
demo's current update is already running. The later movement and appearance update is skipped.
See [the recorded controls](screens-playback.decode.md#sources-and-observations) and
[the cannon delay mapping](samus-appearance.decode.md#sources-by-entry-and-ram-mapping).

The outcome is a clean answer derived from entry authority, facing and the selection around
the controls. The record does not publish it as a separate value. The constructed vectors
check the isolated answer and its selection writes. A neutral eligible opportunity has
the same recorded selection as a skipped turn, so its appearance consumer needs a nonzero
delay case to distinguish the two.

## Sources per entry

| Entry | Source |
| --- | --- |
| EnergyGauge | `$80:9B8B`..`$80:9BF8`: the compare with `0A06`, the divisions by 100 (`$4204`/`$4206`), the tank loop over `$80:9CCE` (14 offsets) with `$80:9BD3` (empty 3430h) and `$80:9BDC` (full 2831h), the two digits `$80:9D98` from the table `$80:9DBF` |
| AmmoCounts | `$80:9BFB`..`$80:9C52` (capacity tests `09C8`, `09CC`, `09D0`; compares with `0A08`..`0A0C`); `$80:9D78` (three digits), `$80:9D98` (two), the table `$80:9DD3`; the debug three-digit super missiles (`05CF` & 1F40h, `$80:9C2C`) never in vanilla |
| AutoReserveSign | `$80:9B4E`..`$80:9B87` (`09C0` = 1; `$80:998B` lit, `$80:9997` empty) |
| SelectionHighlight | `$80:9C55`..`$80:9C6F` (highlight `09D2` with 1000h, unhighlight `0A0E` with 1400h); `$80:9CEA` (the six cell tests against 2C0Fh, `AND #$E3FF : ORA`, missiles three wide by `$80:9D41`); offsets `$80:9D6E` |
| SwitchClick | `$80:9C72`..`$80:9C92` (sound 39h, library 1, `$80:9049`) |
| OneShotFlash | `$80:9C96`..`$80:9CA7` (`05B5` & 10h) |
| IconsAppear | `$80:99CF` (missiles, tests `C61C` & 3FFh = 0Fh), `$80:9A0E`, `$80:9A1E`, `$80:9A2E`, `$80:9A3E` through `$80:9A4C` (the same test on its first cell); icons `$80:99A3`..`$80:99C7`; callers `$84:89A9`, `$84:89D2`, `$84:89FB`, `$84:891A`, `$84:8941` |
| CyclingItems | `$90:C4B5`..`$90:C519` (`$90:C4D9` select, the loop `$90:C4EF`..`$90:C508` through the handlers `$90:C539`: `$90:C551`, `$90:C564`, `$90:C577` count = 0, `$90:C58A`, `$90:C5AE` not equipped); called from `$90:DCED` when the pose isn't facing forward (`$90:DCE0`), from the normal current state handler `$90:E6C0` |
| CancellingTheItem | `$90:C4BD`..`$90:C4C7` (newly pressed cancel: `0A04` = 0, then `$90:C4E9`); the weapons' cancel `$90:BF25`, `$90:BF41`, `$90:C091`, `$90:C0A6`, `$90:CCE9`, the grapple's and the x-ray's (§Inputs); the drops of §The selection's writers, before the HUD routine `$80:9B44` (from `$82:8BA0`) or, for `$82:DCCF`, after it |
| OneShotItem* | `$90:C4C9`..`$90:C4D7` (`$16` = holding cancel), `$90:C50A`..`$90:C516` |
| Switching | the switched-to handlers `$90:C545`..`$90:C5C3` (clear the charge, reload the suit palette, the grapple's function); the arm cannon flag `0AAA` at `$90:C519`..`$90:C534`. The selection after the controls: `09D2` and `0A04` as `$90:DCED` returns; the projectiles `$90:AECE` (from `$90:DD00`, in the same `$90:DCDD`) read it before any drop of the frame, and their own drop (`$90:BF25`, `$90:BF41`, `$90:C091`, `$90:C0A6`) follows the shot |
| Exploring* | `$90:A943`..`$90:A984` |
| MiniMapWindow | `$90:A98D`..`$90:AA41` (the window's bits), `$90:AA43`..`$90:AB46` (the tiles, the three rows, palette 3 or 2, `0789`) |
| HerBlink* | `$90:AB4A`..`$90:AB59` (`05B5` & 8 = 0: `C680` \|= 1C00h) |
| MiniMapStill* | `$90:A91E`..`$90:A940` (`05F7`, the room's width and height in blocks); the new state handlers that call `$90:A91B` (§Inputs) |
| OutOfPlay | the game states whose routines don't call `$82:8B44` (§The harness): the HUD routine `$80:9B44` runs only from `$82:8BA0` and the pause's `$82:90F6`; the door's turn-on `$82:E1C4` (game state 9's frame in chain-any-0006-E0B5, and boss-kraid-defeated's pair 1090→1091); the new area's explored cells `$82:DF99`/`$82:DFB6`; the drops `$90:AD70` (from `$82:E4A9`) and `$8B:C655`/`$8B:C658` |
| BossBlanksTheMap | `$90:A7E2`..`$90:A839` and `$90:A8A6` |
| DiagonalPicture | `$90:AAF2`..`$90:AB05` (`$12` = 3 is the third column; `C67C + X` & 1FFh = 28h), `$90:AB5F`; the picture 028 is the importer's (§The HUD's pictures) |
| FirstColumnsShift | `$90:A991`..`$90:A99A` (the origin a byte back), `$90:A9F9`..`$90:AA29` with `$90:AB75` (the 8-bit `ADC #$7D`), `$90:AA6A` (no page correction on the left page) |
| LastColumnsShift | `$90:AA0A`..`$90:AA25` (the 8-bit `SBC #$7C` lands on the left page's next row), `$90:AB3C` (the tile index's step past the right page: +7C0h bytes from a right-page row end leaves the map) |

`cleanroom mirror docs/behaviours/interface-hud.md docs/behaviours/interface-hud.decode.md` finds 4
of 19 entries (21 %, limit 30 %) single-routine, marked *: each is a branch or a stretch of one of
the two big routines (`$80:9B44`, `$90:A91B`) or of the switch (`$90:C4B5`), not a routine of its
own.

## Findings behind the spec's choices

- **The map's columns run on.** Across the halves (her cell in columns 30 to 33) the original's
  page correction gives the true neighbours: the spec states one 64-wide map. 1,529 recorded
  frames read across (chain-0057, chain-0059, samus-screw-attack).
- **The first two columns.** Her cell in column 0 or 1 puts the window's origin a byte back, at
  the end of the row above (`$90:A999`); the page correction then replaces the in-page byte with
  the right page's byte of that row above (`$90:AA19`). The tiles start at the row above's end
  (`$90:AA6D`, no correction on the left page) and step onto the right page at the row's end
  (`$90:AB3C`). Both land on the cell 32 columns along and a row higher, for every window cell.
- **The last two columns.** The page correction on the right page (`$90:AA23`, `X − 7Ch` in 8
  bits) lands on the left page's row below, replacing the in-page byte; the byte past it is the
  right page's next row's first. The tiles are the right cells (`$90:AA6D`) until the row's end,
  where the step `+7C0h` (`$90:AB3E`) leaves the area's 1000h bytes.
- **The blink** is an `ORA #$1C00` on whatever the window drew, so colour sets 2 and 3 both become
  7: the spec says it takes the blink colours.
- **The diagonal test** reads the HUD word the window just drew, `AND #$01FF`, so the picture's
  bit 9 is ignored and the flips don't matter; and only when the explored branch drew it.
- **The click and the records.** Of the 58 recorded highlight moves with no mute, 36 show sound
  39h on APU port 1 within three records, 22 don't; one muted move shows one (another source).
  why_click.py reads the sound queue (`0643` start, `0646` next, `0656`..`0665`, dumped per
  record by `snd_dump` in $TEMP/collab/hud-spec/dump, output `snd/`) for each of the 22:
  - 19 were queued (39h in the queue at N+1) and reach port 1 later, 3 to 10 records after the
    move (6 at +3, 5 at +4, 4 at +5, 2 at +6, 1 at +7, 1 at +10): the queue sends one sound at a
    time, each after a 0 written for two records, and the sounds ahead of it go first. The
    three-record window was too short.
  - 2 were dropped at the queue (chain-0106-AD5E 394 and 415): it already held 6 waiting sounds,
    the most `$80:9049` allows for this sound (`$80:9051`..`$80:9060`).
  - 1 is the last record of its row (terrain-quicksand 456): 39h is in the queue, the row ends.

  None is unexplained: every request was made, as `SwitchClick` says, and the queue's capacity and
  pacing decide when it is heard. The queue's other refusals (`05F5` sounds disabled, game state
  28h and up for demos, `0592` a power bomb exploding) reach none of the 22. The sound domain owns
  the queue.
- **The pickup's blank test** is `AND #$03FF` = 0Fh (picture only), the highlight's is the whole
  word = 2C0Fh: the spec keeps both. The highlight's word is a constant (`$80:9CF9` and its five
  twins in `$80:9CEA`), with bits 14 and 15 clear: a cell holding picture 00F in palette 3 with
  either flip fails the compare and takes the new palette (`AND #$E3FF : ORA`, which keeps the
  flips). So the blank cell is the blank's picture unflipped in the blank's colours, whatever
  flips the importer gives the blank (spec `SelectionHighlight`, C-highlight-blank-flipped).
- **Counts past their cells.** Three digits of a count over 999 read the division's quotient past
  the digit table (`$80:9D8D`): at 10 the next table's first word, past it the timer's code
  (`$80:9DE7`). Two digits past 99 the same. No vanilla capacity reaches it (missiles 230, super
  missiles and power bombs 50): spec §1.5 shows their last digits instead (docs/LEGACY.md).
- **The map's outer edge.** The window reads past the 64 by 32 map in three places: her cell in row
  31 (or below), the plain window's bottom row; `FirstColumnsShift` with her cell in row 1, the top
  row reads row -1; `LastColumnsShift` with her cell in row 30 or 31, the state comes from row 32 or
  33. On the left page row 32 is the right page's row 0 (bitmap byte `80h + c div 8`, tile word
  `400h + c`), and on the right page row -1 is the left page's row 31 (bitmap byte `7Ch + c div 8`,
  tile word `3E0h + c`, the index `(row + page) × 4 + col div 8`); on the right page row 32, and on
  the left page row -1, lie outside the explored and charted bitmaps (the RAM after `$7E:08F6` or
  before `$07F7`; bank `$82` past the charted table) and the area's tilemap. Her cell in row 32 on
  the left page marks the right page's row 0. The seven area maps draw and chart cells only in
  columns 2 to 57 and rows 1 to 22 (edges.py), so no vanilla room reaches any of these, nor either
  column rule. Spec §1.5 defines every such cell as unexplored, uncharted and blank, and exploring
  it as doing nothing (docs/LEGACY.md); the column rules themselves are kept, for randomised maps.
- **Initialising the HUD** (`$80:9A79`, at `$82:8063`) draws the frame (`$80:988B`, `$80:98CB`),
  the icons of what she has, the counts, zeroes `0A06`..`0A0E` and calls `$90:A8EF`, which jumps
  into the window's drawing with stale `$12`/`$16`/`$22` ("broken" in the bank log). It is the load
  flow's, out of scope; the old engine starts from a checkpoint's HUD.

## The HUD's pictures (the importer's)

Spec §1.4 names the pictures and the vectors invent them (MODEL §1 decision 13): the importer
reads the vanilla set from the ROM, and the harness hands it to the model. The vanilla set, with
the colour sets the rules give each role:

| Name | Vanilla pictures | Colours | Source |
| --- | --- | --- | --- |
| blank | `00F` | 3 | the whole word 2C0Fh the highlight tests (`$80:9CEA`) |
| digit 0 to 9 | `009`, `000`, `001`, `002`, `003`, `004`, `005`, `006`, `007`, `008` | 3 | the digit tables `$80:9DBF`, `$80:9DD3` |
| full tank, empty tank | `031`, `030` | 2, 5 | `$80:9BDC` (2831h), `$80:9BD3` (3430h) |
| reserve sign, by rows | `033`, `046`; `047`, `048`; `033`, `046`, the bottom row flipped top to bottom | lit 7, dim 3 | `$80:998B` (lit), `$80:9997` (dim) |
| missiles' icon, by rows | `04B`, `049`, `04B`; `04C`, `04A`, `04C`, the third column flipped left to right | plain or highlighted | `$80:99A3`..`$80:99C7` |
| super missiles', power bombs', grapple beam's, x-ray scope's icons | `034`/`035`, `036`/`037`, `038`/`039`, `03A`/`03B` (top row, bottom row), the second column flipped left to right | plain or highlighted | `$80:99A3`..`$80:99C7` |
| the map's blank | `01F` | charted (3) | the window's blank word 2C1Fh (`$90:AA43`..`$90:AB46`) |
| the diagonal | `028` | | `$90:AAF2`..`$90:AB05` |

Her map's pictures are the area tilemap's words (§Inputs, her map), bits 0-9 with the flips; the
importer keeps their numbers, so the diagonal's test reads the same bits as the original's. The
colour sets stay in the spec: they are the rules' roles (a highlight, a blink), not content; the
palettes' colours are the palette importer's.

## The harness cases

The vectors hold RAM values and invented content only (MODEL §1 decision 13). Round 2's file carried
the game's content in all 62 vectors: the HUD's vanilla pictures in every one, the pictures of a
real area map around her in the 18 recorded ones, map picture numbers an area map uses in 38, and a
vanilla room's place and size in 27 (the 18 recorded, and 9 constructed one-screen rooms at (20,
10), which is a Norfair room's). $TEMP/collab/hud-spec-r3/real_content.py checks a vector file for
each kind (the HUD's vanilla picture numbers; a map picture number any area map uses; three or more
of a vector's map cells agreeing with an area map in place; a room cell and size equal to one of the
261 rooms the doors reach from the landing site and from Ceres's start): round 2's file has 6,425
hits, round 3's 0. The constructed vectors' rooms at (20, 10) are now a screen taller.

So the 18 recorded vectors left the file. Each is a **harness case**: the integrator's harness runs
the record pair with the importer's pictures and the area's map, and must match the record at N+1 in
every compared part (§The harness). Each has a constructed twin, named C-R and the case's number:
its frame's RAM values (the counts, capacities, reserve, equipment, buttons and mutes, the
selection, the frame count, her position, her room's size, the explored cells), with the scene moved
four map rows down, the map's pictures invented (`twin_pic` in convert.py, then renumbered), the
charted cells two in three of the pictured ones, the frame's cells (its label and border, which no
rule draws) the blank, the HUD's pictures the invented set and the before's window cells the
invented pictures under them, colours kept. Their after is the reference model's, and each twin
takes the same outcome tags as its record (checktw.py).

| Case | Row and record (N+1) | Entries | Twin |
| --- | --- | --- | --- |
| R1 | r05 228 | AutoReserveSign (dim), EnergyGauge, HerBlink (lit), MiniMapWindow (across the halves) | C-R1 |
| R2 | r07 134 | AmmoCounts, AutoReserveSign (lit), EnergyGauge, HerBlink, MiniMapWindow | C-R2 |
| R3 | r10 13 | AutoReserveSign, EnergyGauge (two rows of tanks, mixed), HerBlink (unlit), MiniMapWindow | C-R3 |
| R4 | samus-grapple-release 11 | as R3 | C-R4 |
| R5 | area-brinstar 1 | EnergyGauge (unchanged), HerBlink, MiniMapWindow | C-R5 |
| R6 | area-maridia 2 | AutoReserveSign (lit), EnergyGauge, HerBlink, MiniMapWindow | C-R6 |
| R7 | samus-grapple-release 231 | AmmoCounts (missiles), AutoReserveSign, EnergyGauge, HerBlink, MiniMapWindow | C-R7 |
| R8 | r05 185 | AmmoCounts (power bombs), AutoReserveSign, EnergyGauge, HerBlink, MiniMapWindow (halves) | C-R8 |
| R9 | area-maridia 393 | CyclingItems, SelectionHighlight (from none), SwitchClick, and the status bar | C-R9 |
| R10 | r06 662 | the same, the click muted (spin jump) | C-R10 |
| R11 | area-maridia 396 | CyclingItems, SelectionHighlight (moves), SwitchClick | C-R11 |
| R12 | r09 92 | as R11 | C-R12 |
| R13 | r04 265 | CancellingTheItem, SelectionHighlight (to none), SwitchClick, MiniMapWindow (halves) | C-R13 |
| R14 | r05 6 | as R13 | C-R14 |
| R15 | r11 269 | CyclingItems (wraps to none), SelectionHighlight, the click muted (time stopped) | C-R15 |
| R16 | area-brinstar 170 | Exploring, MiniMapWindow, HerBlink | C-R16 |
| R17 | r01 55 | as R16 | C-R17 |
| R18 | samus-ceres-push 2 | MiniMapStill (off), EnergyGauge | C-R18 |

Each case starts from record N's State (§State) and takes record N+1's inputs (§Inputs), but her
stock as the frame begins from record N; none is in a mask. In R9 to R12 and R15 her stock is
the same at N and N+1 (§The whole frame, Reference). The harness already runs every record
pair, so these are frames it must match by name: a named case that is skipped or masked is a harness defect.

## Round 2's gate, the spec's side (adversary 57, S1-S4)

What the spec and vectors now state, for the next implementer's shapes:

- **S1, each boss's screens named by the boss.** `BossBlanksTheMap`'s table has a row per boss,
  "any other" gone: the inputs name only these seven. Every boss has its own vector, by name:
  Kraid (C-mm-boss-alone), Draygon (C-mm-boss-draygon), Crocomire (C-mm-boss-across), Phantoon
  (C-mm-boss-phantoon), Mother Brain (C-mm-boss), Ridley in Norfair (C-mm-boss-ridley) and in
  Ceres (C-mm-boss-alone-none). A swap of two bosses' screens now fails, except Kraid's with
  Draygon's, which are equal. The vector test reads the name; its search by screens goes.
- **S2, the frame's boss is Mother Brain's fall.** Two inputs: `a boss encountered`, a step of
  its own (the other six bosses), and `Mother Brain falls`, a frame's `bool`, which also turns the
  mini-map off before its turn (`MiniMapStill`). C-mm-boss is re-keyed as her fall with the
  mini-map on before (and her energy changed, so the status bar is seen drawn), C-mm-boss-across as
  Crocomire's room entered.
- **S3, the one-shot item is the selected item or none.** §1 and the vectors' `one_shot` say so:
  a `bool` on the selection, never true with none selected. A record whose `0A04` is neither 0
  nor `09D2` decodes as a defect (§State).
- **S4, the points the spec backs.** The two blank tests are said once, as differing on purpose,
  with a vector each way (C-highlight-tinted, C-icon-drawn-tinted); digit d's picture is the d-th
  of §1.4's digits; the diagonal's test is stated as a modulus, `p mod 512 = d mod 512`; §1.4
  names colour set 3's roles (the blank's, the digits', the dim sign's, the charted cells'); and
  `OneShotFlash`'s summary gives the flash's order as its rules do (16 plain, then 16
  highlighted: adversary 52's N3).

What stays the implementer's: the keying of the bosses' screens (named fields, a total match),
the form of the two boss inputs, the encoding of the one-shot mark, the picture set's type and
how the model takes it, the step's name in place of `update_mini_map`, and the wording of the
docs adversary 57 lists (`DIGITS`, the modulus, `Reading::read_from`'s row, `first_half` per
user, the colour set's role).

**The switches.** `OneShotFlash`, `HerBlink` and `BossBlanksTheMap` are `switch: **Parameter**`:
`Rules` holds their values (the flash's and the blink's frames each way, each boss's screens),
and the reference rules the spec's. `DiagonalPicture` is no longer one: its value is a picture,
and pictures are content (§1.4), so the importer names it with the others and `Rules` drops it.
Every other entry is a fixed rule.

## Adversary 79's fixes

- **F2, fresh numbers.** Round 3's first invention kept vanilla patterns: the twins' frame cells
  were the vanilla label and border plus 300h, the constructed vectors' map pictures their
  invented numbers plus 100h, the digits and icons vanilla plus one constant (digit d at 1B0h + d
  against vanilla d − 1), and a vector's id named 228h. migrate.py now draws every picture
  number afresh: one random bijection on the low nine bits (seed 7, bit 9 kept, so a picture 512
  from the diagonal stays 512 from it), onto numbers that are neither a vanilla HUD picture, nor
  one the area maps use, nor one the file used before. The twins' frame cells are the blank. The
  vector is C-mm-diagonal-512-apart (round 4's name: the diagonal is now the larger number).
  real_content.py (over real_content_lib.py) now also
  checks:
  - the named set for one constant offset shared by three or more pictures;
  - every HUD cell outside the window for a named picture (so no frame picture survives in any
    numbering);
  - the map and HUD numbers for a constant offset that carries nine in ten of them onto vanilla
    ones;
  - a vector's map cells against the area maps in place or moved by up to 4 cells either way,
    under any offset;
  - ids and comments for a vanilla number.

  The vanilla HUD set is the named pictures and every picture the recorded HUD rows show (47).
  Round 2's file: 12,137 hits; the gated round-3 file: 131 (4 named offsets, 126 frame cells, the
  id); the current file: 0.
- **F3, rules a vector now tells from their absence.** C-sign-lights and C-sign-dims start from
  the other state of the sign; C-energy-unchanged-stale and C-ammo-unchanged-stale from digits and
  a tank that the rule would redraw if it ignored the value last shown. mutants.py runs the
  gate's mutants of model.py: `sign_never` is killed by C-sign-lights and C-sign-dims,
  `energy_always` by C-energy-unchanged-stale, `ammo_always` by C-ammo-unchanged-stale; without
  these four vectors none of the three is killed.
- **F4.** BossBlanksTheMap's arm for Mother Brain's fall is a "So": her fall sets the mini-map's
  off in the entry's first arm, and MiniMapStill does the rest.
- **F5, the mini-map's off is State** (the root's ruling): BossBlanksTheMap sets it, MiniMapStill
  reads it, and the input `the mini-map turned on` clears it before the frame's update (a new arm
  of MiniMapStill, checked by C-mm-turned-on; `turned_on_ignored` is killed by it alone). The
  vectors carry it as `mini_map_off` in before and after. §6 names the suppliers of `the mini-map
  turned on` (doors and the load flow, Crocomire's fight) and of `the mini-map runs` (her
  control).
- **F9.** The header points at §6.

## Adversary 83's observer items

- **F4, the diagonal on a cell shown charted.** The test runs only when the explored branch drew
  her window cell (`$90:AAF2`..`$90:AB05`, inside the explored branch of `$90:AA43`..`$90:AB46`;
  mm_bytes.py line `if e[k] & 0x8000`). Her window cell shows another cell's state only under
  the two column rules, so the plain window never tells the two apart. Two new vectors on
  `LastColumnsShift` at column 62, each with the diagonal as her cell's picture and the map
  collected: C-mm-diagonal-charted (the cell 32 columns back and a row lower charted, not
  explored: her window cell shown charted, the cell over hers stays unexplored) and
  C-mm-diagonal-shifted (that cell explored: the cell over hers joins). `diagonal_on_charted`
  (adversary 83's mutant) is killed by the first alone, `diagonal_never_shifted` by the second
  alone; xcheck4.py agrees with both. The spec states it as a "So" of `DiagonalPicture`.
- **F5, a turn-on and Mother Brain's fall in one frame.** Both are enemy AI, run by the main enemy
  routine (`$A0:8FD4`, from `$82:8B65`) before the Samus new state handler that runs the mini-map
  (`$90:E722`, `$82:8B69`): Crocomire's `$A4:90C4` stores 0 to `05F7`, and Mother Brain's
  `$A9:8809` calls `$90:A7E2`. So the enemy processed later has the last word. No room holds both
  (Crocomire in Norfair, Mother Brain in Tourian), so §5 chooses the turn-on first, which is the
  landed model's order, and docs/LEGACY.md lists it. C-mm-turned-on-and-fall (C-mm-turned-on with
  her fall added: off before, off after, the window blank and her four screens explored, no
  update) kills `turn_on_after_fall` alone.
- **F10, boss-kraid-defeated 801: the harness's frames, not the spec.** Record 800 is an overrun
  (cut `O`: the NMI interrupted the main processing, `wait_entry` none). The frame begun after
  record 799 ran Select (`8F` holds item select at 799 and still at 800: the overrun's NMI doesn't
  read the pad) and moved `09D2` from none to missiles before the NMI, and drew the HUD after
  it: at 800 `09D2` is missiles and `0A0E` none; at 801 both are missiles. Every watched hit of
  that frame lies in interval 800, none in 801. The harness's pair (799, 800) is skipped (`05B6`
  equal), and its pair (800, 801) passes the `05B6` test, so it starts from a half-run frame:
  missiles selected, Select still pressed, and the model moves on to the super missiles. Taken from
  cut to cut, the frame is (799, 801): from none, Select gives missiles, as recorded. The spec
  needs nothing, and no LEGACY entry: §Harness now keys the pairs on the cut.
  - In cache-v2, 177 pairs pass today's tests with an overrun at N (10 rows; boss-phantoon 43,
    chain-0232-D5A7 72, item-charge-beam 23, boss-kraid-defeated 15, chain-0314-DAE1 15), and
    only Kraid's 801 mismatches. Joined from cut to cut, each of the 177 frames is a gameplay pair
    with `05B6` advanced by exactly one (168 over one mid-frame record, 8 over three, 1 over
    five), so the compared count holds.
  - The shot's-cancel hit at chain-0314-DAE1 240 is such a frame: record 240 is an overrun, so
    today the hit falls in the skipped pair (239, 240) and the compared pair (240, 241) doesn't
    see it. Joined, the frame (239, 241) holds it.
  - The camera's harness has the same frame rule (`05B6` alone); it is the camera's to check.
- **One coordinate order.** Every place in the vector file is column first: the HUD's `changed`
  keys were "row,column" and are now "column,row", as her map's keys and every `[column, row]`
  value already were (the blind review's item 10). The spec's notation says so. The vector
  test's reading of `changed` changes with it, the next implementer's.
- **The blind review's other points** are the implementer's (names, shapes) or the root's,
  except item 14: §1.3's frame count now says what a lag frame is.

## Adversary 92's fixes

- **A, only her own window cell.** The diagonal test is in row 1's explored branch, at the
  window's middle column (`$90:AAF2`, `$12` = 3). C-mm-diagonal-beside puts the diagonal on
  explored cells beside hers and below it, with her own cell another picture and the cell over
  hers unexplored before and after. It kills `diag_any_column` and `diag_any_row` alone. The
  "So" now says only her own window cell counts.
- **B, her column mod 64.** `$90:A94B`..`$90:A955` keep the page bit and the low five bits.
  C-mm-column-wraps is C-mm-first-columns-0 with her room's cell in column 63 and her in its
  second screen across: the same cells, her cell column 0. It kills `her_cell_no_wrap`.
- **C, the room's blocks down.** `$90:A933`..`$90:A93F` return when `0AFA` div 16 ≥ `07A7`.
  C-mm-outside-below has her y past the blocks and her x inside. It kills `outside_x_only`.
- **D, the diagonal's own mod 512.** `[pictures].diagonal` is now 2E4 (bit 9 set), and the five
  diagonal vectors trade 0E4 and 2E4: C-mm-diagonal shows the diagonal's own number, and
  C-mm-diagonal-512-apart (C-mm-diagonal-512-past before) the number 512 below it. They kill
  `diag_d_unreduced`. No other vector's explored window cell has the low nine bits E4h.
- **E, off their usual conditions.** None of these is gated in the original: `$A4:90C4` and
  `$A9:8809` are enemy AI, whatever her handler; `$90:A7E2` blanks unconditionally; the weapons'
  stores don't read the switch's gate. C-mm-turned-on-not-running, C-mm-boss-not-running,
  C-mm-boss-while-off and C-shot-cancels-cannot-switch kill `turn_on_needs_runs`,
  `fall_needs_runs`, `fall_needs_on` and `shot_cancel_only_switching`, one each alone. The spec
  says each as a "So".
- **F,** §Harness: cache-v2's figures, and every cut but `R` folds into its frame.
- scripts/edit_vectors2.py and scripts/edit_spec2.py in $TEMP/collab/hud-r4 wrote these.
  vecrun.py: 82 of 82. mutants.py: 17 mutants, each killed; the nine new ones by no vector of
  the 75-vector file. xcheck4.py: 41 of 43, the two §1.5's choices. real_content.py: 0 hits.

## Round 5 (adversary 95's F1, blind review 4)

- **F1, the blank cell unflipped.** Checked against the bank log (§Findings, the pickup's blank
  test): the highlight compares each icon cell with the constant word 2C0Fh, flips clear, and
  recolours with the flips kept. Round 4's model is right and round 3's was wrong; round 4's file
  couldn't tell them apart, because its blank was unflipped. `[pictures].blank` is now 0B4v
  (flipped top to bottom), and C-highlight-blank-flipped shows the grapple beam's bottom row over
  it: the top-left cell shows the blank's picture in the blank's colours with the blank's flip,
  and takes the highlight, flip kept; the cell beside it is the blank cell and keeps it. The
  model's mutant `blank_keeps_flips` is killed by it and by C-highlight-blank, and so is the Rust
  one (`blank_cell` as `Tile::new(self.blank, BLANK_COLOURS)`, applied alone, then reverted).
  Every cell of the file that showed the blank cell still does (it is unflipped whatever the
  blank's flips), so no other vector changed.
- **The other pictures' flips.** The same gap held for the digits, the tanks and the map's blank:
  every one was unflipped, so a model drawing them without their flips passed (the reference
  model did). Digit 6 is now 070h, the empty tank 0A2h and the map's blank 088h, and every cell of
  the file showing one of them drawn gained the same flip (3, 33 and 545 cells), so each vector's
  outcome is unchanged. C-flips-drawn (C-tanks-empty-row's scene, energy 196 of 299) draws the
  empty tank and the 6. The mutants `digits_drop_flips`, `tanks_drop_flips` and
  `map_blank_drops_flips` are killed. The full tank stays unflipped: the landed vector test quotes
  `full_tank = "0A1"` in its refusals. The original draws its tanks and the window's blank from
  constant words (3430h, 2831h, 2C1Fh) and its digits from tables; the importer gives each as a
  picture with its flips, all unflipped in vanilla, and the spec draws each with its flips.
- **Content with nothing imported** is outside the spec: every rule draws pictures the importer
  supplies, and the original always has its own. Spec §1.4 says so. A default picture set (every
  picture 000, unflipped) that lets the engine's tests tick without imported content is a
  convenience of the engine, not a behaviour: no vector, harness case or gate compares it, and the
  harness and every compared path import the content (adversary 95, §1).
- **`turned_on` is a latched event,** not a state (blind review 4, item 8): spec §1.3's row now
  says it is true on the one frame of play after its cause (or the frame its cause lands in,
  before the mini-map's turn), false otherwise, and that whether the mini-map is on is the State.
  The original has no such word: each writer stores 0 to `05F7` at once (§Inputs); the event is
  the spec's, so that a turn-on outside play, which the State would see only on the next frame, has
  a frame to land in.

## The selection's writers

Every store to `09D2` (the selection) in the banks, and to `0A04` (the one-shot item) beside it,
by owner (bank logs, every bank searched; adversary 110's finding 7). "Compared" says whether the
store can land in a compared pair (a frame of play, or a step outside play).

| Store | What | Owner (spec) | Compared |
| --- | --- | --- | --- |
| `$90:C4C4`, `$90:C4EC`, `$90:C4FA`, `$90:C505`, `$90:C511`, `$90:C516` | Select and item cancel | this domain (`CyclingItems`, `CancellingTheItem`, `OneShotItem`) | yes |
| `$90:BF25`/`BF28`, `$90:BF41`, `$90:C091`/`C094`, `$90:C0A6` | a shot of the one-shot item or the last of the selected ammunition | the weapons (`the selection dropped`, before the bar) | yes |
| `$90:CCE9`/`CCEC` | firing a special beam attack | the weapons (`the selection dropped`, before the bar) | yes |
| `$9B:C8BE`/`C8C1`, `$9B:C9B3`/`C9B6`, `$9B:CA5E`/`CA61`, `$9B:CBF4`/`CBF7` | the grapple beam let go (hit nothing or cancelled, dropped, wall jumping, released from a swing), only when `0A04` ≠ 0 | the weapons (`the selection dropped`, before the bar) | yes |
| `$88:8A9C`/`8A9F` | the x-ray scope put away, only when `0A04` ≠ 0 | the weapons (`the selection dropped`, before the bar) | yes |
| `$A9:C4E5`, `$A9:C512`, `$A9:C537`; `$A9:C4EB`, `$A9:C518`, `$A9:C53D` | Mother Brain's rainbow beam draining her ammunition every 4th enemy frame: emptying a kind clears `0A04`, and `09D2` too when that kind is selected | the bosses (`the selection dropped`, before the bar) | yes |
| `$90:AD70`/`AD73` | reset projectile data with the icon cancel option (`09EA`) on: from `$A3:9548` (an elevator starting, a frame of play) and `$82:E4A9` (a door's passage) | the elevator, the doors (`the selection dropped`) | yes |
| `$82:DCCF`/`DCD2` | game state 13h, after main gameplay: her death's first frame | the death sequence (`the selection dropped`, after the bar) | yes: chain-0059-A293 585→586, chain-0220-D017 145→146 |
| `$8B:C655`/`C658` | game state 25h: the station explodes with her aboard (then `$8B:C695` sets 19h) | the cinematics (`the selection dropped`, outside play) | yes, as a step outside play; no cached row |
| `$8B:AF44`, `$8B:AFF1` | the opening's Mother Brain scene (missiles), its hatching scene (none) | the cinematics (spec §6, §7 question 2) | no: the opening shows no HUD |
| `$81:B2F1` | a new save file | the file select | no: before any HUD |
| `$91:E147`/`E14A` | initialise Samus: from game states 6, 1Fh and 28h (`$82:8014`, `$82:8057`) and from the opening's scenes | the load flow, the cinematics | no: in the load flow's replacement or before any HUD. Fresh Ceres setup compares the resulting cleared selection |

## The harness (for the integrator)

The HUD is downstream of everything it shows: nothing in another domain reads its cells, and only
the weapons and her look read its selection: the selection after the controls in the same frame
(spec `Switching`), and the selection the frame ends with on later frames. It can be verified on its own from
the records, with the other domains' values decoded as inputs.

- **Frames:** every pair N, N+1 of consecutive records at a frame's end of every row: records
  whose NMI returned to the main loop's wait (cut `R`, `NmiKind::Requested`). Every record whose
  cut isn't `R` folds into its frame: `O` (the NMI interrupted the main processing, an overrun),
  `V` (vblank with the NMI disabled) and `S` (vblank ended with the NMI still running) are
  mid-frame. Such a record is never a pair's end, and a pair spans it, with the hits of every
  interval between (frame N+1 is all of them). This is samus-appearance's rule (its `folds`).
  Each pair is one of, by record N's game state (`0998`), which picks the routine frame N+1 runs:
  - **A frame of play** (spec §1.3): N's game state runs main gameplay `$82:8B44`, whose
    `$82:8BA0` runs the HUD and whose Samus handlers run the switch and the mini-map: 7 (`$82:8B23`),
    8, Ch (`$82:8CD2`), 12h (`$82:93A4`), 13h (`$82:DC83`), 14h (`$82:DCE3`), 1Bh (`$82:DC28`),
    20h (`$82:8373`), 21h (`$82:8394`), 23h (`$82:8414`), 26h (`$82:84C0`), 29h (`$82:8530`)
    and 2Ah (`$82:854B`). N+1's game state doesn't matter: the frame whose door collision sets
    game state 9 ran in full (chain-any rows, every door). Skipped by name: `05B6` not advanced
    by exactly one. A boss met in such a frame (`$90:A7E2` with a room boss's id) is a defect.
  - **Fresh Ceres HUD setup.** In `any-ceres-arrival`, 183 → 184 uses the room setup's
    publish event (§New-file setup). Compare the initialized HUD State and overlay at
    184 and keep the State through 192. At 192 the arrival sends the mini-map turn-on,
    leaving the HUD as it was. The 192 → 193 pair runs the ordinary play rules. Keep this
    State for the rest of the fade. Cuts before 184 have no initialized HUD to compare.
  - **The load flow's other HUD replacements.** Saved loads, the Zebes landing and
    demo startup run the initializer `$80:9A79` by way of `$82:8000` (game states 6,
    1Fh and 28h, except the admitted Ceres setup above). For example,
    `any-zebes-arrival` 183 → 184 changes the status bar and the energy last shown.
    The scoped HUD harness skips these replacements and starts its next pair from the
    replacement writer's result. In joined replay their producers are separate dependencies.
  - **A step outside play** (spec `OutOfPlay`): every other pair whose records both decode, after the exceptions above: the
    door's game states 9, Ah and Bh, the cinematics (1Eh, 22h, 25h), the load's other states.
    Its only inputs are the turn-on (§Inputs), a new area (§Inputs), the selection dropped
    (§Inputs) and a boss met (`$90:A7E2` with a room boss's id, the `BossEvent` step). A room
    change (`079B` differs) is no longer a skip: the HUD carries across a door, and so does the
    free run.
  - **No HUD yet:** a record whose HUD words lack the priority bit before the HUD's first
    initialisation (power-on, the title, the opening, the flight to Ceres: the words are 0, or
    5555h at power-on): skipped by name, not a defect. A word without its priority bit after
    the HUD was initialised stays a harness defect.
  - **The pause screen's frames:** N's game state Dh to 11h. Fh (`$82:90F6`) runs the HUD
    routine `$80:9B44` without the switch or the mini-map: the pause screen's writer (spec §1.3,
    §6), skipped, and the next pair seeds afresh. No cached row pauses (no Ch to 12h in the 63
    rows): **the root's,** a pause row (pause, toggle the reserve tanks' mode on the equipment
    screen, unpause) would check Ch, 12h and these skips.
  Game states 13h and 14h (her death's first frames) decode once `the mini-map runs` names
  `$E8CD`; before that every such pair was `Unrepresentable { FRAME_HANDLER_BETA, 59597 }`.
- **Decoded from record N:** the State: the HUD's cells, the values last shown, `09D2`, `0A04`,
  the explored cells; the frame count and the pad (§Inputs).
- **Decoded from record N+1:** every other input, at the HUD's turn, but her stock as the frame
  begins (record N, §Inputs); the HUD's pictures and her map's from the importer (§The HUD's
  pictures). The selection after the controls has no record: no cut falls between the switch and
  the shot, so it is compared through the weapons' and her look's own harnesses, not here.
- **Named cases:** R1 to R18 (§The harness cases) are compared by name, so their skip or mask
  fails the harness; so are the Ceres gate's three: chain-0059-A293 pair 585→586 and
  chain-0220-D017 pair 145→146 (her death's first frame, game state 13h: the selection, 2 and 3,
  dropped to none after the status bar; spec `CancellingTheItem`, twin C-death-drops), and
  boss-kraid-defeated pair 1090→1091 (game state 9: the door's turn-on clears the mini-map's
  off; spec `OutOfPlay`, twin C-out-of-play-kraid).
- **Compared at N+1:** the HUD's 96 cells (picture, colour set, flips) and the values last shown;
  the selection and the one-shot item; the explored cells. The whole HUD tilemap is compared, not
  values: it is the output, and a stale cell is behaviour.
- **Masks.** Each is keyed on its writer, and covers only the frames that writer makes. The one
  below is interim: it goes once its writer is decoded, and until then its frames are reported as
  masked, never as passed.
  - **Her position at the mini-map's turn.** Writer: the pose change's placement, `$91:EB88`,
    which runs after the mini-map (`$90:E734` calls `$90:A91B` first) and can move her across a
    screen boundary. The decode that removes the mask is either of:
    - samus-movement's model run on the frame, taking its `position_after_moves`
      (`MovesAsShePosed`, the spec's `her position`); or
    - the records: `0AF6` and `0AFA` captured at an instruction hit on `$90:A91B` (the mini-map's
      entry, or `$90:E734`'s call of it) in frame N+1.

    Until then mask the mini-map's 15 cells and the explored cells only on frames with a hit on
    `$91:EB88`'s writes to `0AF6`/`0AFA` that moved her `x div 256` or `y div 256`. cache-v2
    records the hit on `$91:EB88` but not what it wrote, and no harness reads samus-movement's
    `position_after_moves` yet, so neither decode is wired. Today the mask falls back to the frames the writer
    can reach: `0A1C` differs,
    the mini-map runs and isn't off (on any other frame it never reads her), and her position at
    N+1 lies within 32 px of a screen's edge on either axis (the pose change's placements, pose
    fit's push, the shrink, the take-off's lift and the aim step, move her by less). On cache-v2
    that is 882 frames, and 886 with the frames taken from cut to cut (4 joined frames see a pose
    change across a mid-frame record; unmasked, those 4 match). With the mask off, the same 10
    mini-map frames mismatch under both rules, every one inside the mask, as the first cache's 8
    were (§How the spec was made, where the mask was 669 frames on that cache; keyed on `0A1C` alone
    it was 3,039, and on `0A1C` with the mini-map reading her 2,705).
    On the Ceres rows it ends 147 segments for one real frame (§Ceres's free run). Off the
    Ceres rows it hides more: retiring it must check every row below, not record 37 alone
    (adversary 110's finding 9, $TEMP/collab/adv110/proto_free_nomask.log). With the mask off
    and the prototype's frame rule, the window or the explored cells diverge on chain-any-0005-E06B
    (37), chain-0012-91F8 (769), chain-0057-9FBA (65), chain-0059-A293 (263), chain-0097-ACF0
    (155, 429, 518), event-zebes-awake (68), item-charge-beam (202), samus-grapple-walljump (53)
    and samus-screw-attack (524); and chain-0043-9AD9 (417), chain-0234-D51E (153),
    item-energy-tank and item-reserve-tank diverge at a message box under either rule (below,
    the `05B6` skip). Those 13 rows are the retirement's check: each must hold, or its frame be
    named.
  - **The weapons' drop** needs no mask: its writers, the weapons' four stores, `$90:BF25` and
    `$90:C091` (clear `09D2` and `0A04`) and `$90:BF41` and `$90:C0A6` (clear `09D2`, reached
    only when `0A04` is 0), are decoded from their hits (§Inputs), and the selection is compared
    on those frames like any other.
  - **The click** (`Click`) isn't compared until the sound domain's request stream exists (U1);
    report the model's requests beside the APU port writes. Of the 22 recorded moves with no 39h
    in three records, each has a cause in the queue (§Findings, the click).
- **Keep the `05B6` skip and the spec's 13 states** (adversary 110's finding 8). The scratch
  prototype (`hud_scratch.patch`) had 24h among its frames of play, against the spec and the
  bank (`$82:8431` calls only the fade), and dropped the "`05B6` not advanced by exactly one"
  skip. Without the skip, item-charge-beam diverges on 399 frames, item-energy-tank 20,
  item-reserve-tank 816, samus-square-slope-reserve 362, chain-0043-9AD9 (frame 417) and
  chain-0234-D51E (153) 1 each, from 0 on main: every one a message box (`05B6` held, game
  state 8, nothing runs). The integration keeps the skip and leaves 24h out. Later, a message
  box could fold into one frame of play rather than re-seed at every pickup.
- **The vector test reads `rules`.** `crates/clean/hud/tests/interface_hud_vectors.rs` runs every
  vector under `Rules::reference()`. The three adjusted vectors (C-flash-adjusted,
  C-blink-adjusted, C-mm-boss-adjusted) carry a `rules` table (the vector file's header gives
  its form): **the implementer's** to read, as run_progress, samus_appearance and
  samus_movement do, and to apply over the reference. Until then those three fail the test.
  The test also learns the inputs `dropped` and `new_area`.
- **What the integrator needs from the records.** cache-v2 watches the weapons' drop's first
  four stores, the pickups, `$90:A7E2`, `$90:A91B`, `$90:E734` and `$91:EB88` on every row. Still
  needed, at the next re-record (then a ci-data bundle the root uploads):
  - the weapons' drop's other six stores and the other drops' (§Inputs, `the selection dropped`), so a
    clear of the selection is decoded by its writer and not by the game state;
  - `0AF6`, `0AFA` peeked at the hit on `$90:A91B` (her position at the mini-map's turn; the
    hit's peek is empty today), or none if samus-movement's model supplies it;
  - the six stores of 0 to `05F7` (§Inputs, `the mini-map turned on`): none is watched, so
    `turned_on` is false because no one watched it;
  - for the click's check later: `0643`, `0646` and `0656`..`0665` per record.
- **Null model:** nothing changes (the cells, the values last shown, the selection, the explored
  cells as at N): on cache-v2, 17,975 of the 20,615 compared frames, and 17,954 from cut to cut
  (the first cache: 10,077 of the 11,900 frames with neither of its masks).
- **Per-behaviour attribution:** model.py's tags name the rule each frame takes; vectors.py's
  `entries_of` maps tags to entries.
- **Free run:** from a seed frame, carry the HUD's own State forward and take only the inputs from
  the records; report the first differing frame per part (status bar, selection, mini-map).
  Carry it across doors: a door's passage is steps outside play (the door's domain resets the
  frame count, an input, and redraws nothing of the HUD). §Ceres's free run gives the figures.

## Ceres's free run (2026-11-12)

The free run (`verify::harness::free`, `every_domain_runs_free_against_the_cache`) over the
cached Ceres rows and the opening's (main `4c20c8865`, the CI cache's rows; $TEMP/collab/hud-ceres:
`free.log`, and `dump/` from a scratch test printing, per pair, the game states, the frame
counter, `05F7`, the pose, the handlers, the selection, the hits and which declared fields moved).
Frames are pairs after folding; no row diverged on any field:

| Row | Frames | Held | Segments: masked, skipped |
| --- | ---: | ---: | --- |
| chain-any-0001-DF45 | 293 | 249 | 3: 3, 0 |
| chain-any-0002-DF8D | 163 | 119 | 15: 15, 0 |
| chain-any-0003-DFD7 (rung M0) | 225 | 181 | 18: 18, 0 |
| chain-any-0004-E021 | 145 | 101 | 14: 14, 0 |
| chain-any-0005-E06B | 161 | 94 | 14: 13, 1 |
| chain-any-0006-E0B5 | 1,653 | 1,609 | 1: 0, 1 |
| chain-any-0007-E06B | 139 | 95 | 13: 13, 0 |
| chain-any-0008-E021 | 144 | 99 | 13: 13, 0 |
| chain-any-0009-DFD7 | 212 | 168 | 36: 35, 1 |
| chain-any-0010-DF8D | 157 | 111 | 14: 13, 1 |
| chain-any-0011-DF45 | 2,053 | 163 | 11: 10, 1 |
| any-power-on, any-intro-*, any-fly-to-ceres | | 0 | no HUD yet (words 0, or 5555h at power-on) |
| any-ceres-arrival, any-zebes-arrival | | 0 | game states 1Fh, 6 and 7 only |

**What the unheld frames are.** None is a rule's fault; each is the harness's frame rule:

- **The door's passage** (game states 9, Ah, Bh): 44 frames of 0003 (records 181 to 344, 163
  records), and the like in every chain-any row. The declared fields don't move in any of them,
  but `05F7` cleared in the passage out of Ridley's room (0006, the door's start `$82:E1C4`).
  Spec `OutOfPlay` states them; §The harness makes them steps outside play.
- **The frame that ends with the door's start** (8 at N, 9 at N+1): a full frame of play the
  harness skipped for N+1's game state; its blink moved the window in 0002, 0007 and 0010.
- **Ceres's end** (0011): game states 20h and 21h run main gameplay (9 window changes, the
  blink); 22h, Ceres going up, is a cinematic (1,814 frames, nothing moves).
- **The game's start** (any-ceres-arrival, any-zebes-arrival): 7, the fade in, runs main gameplay
  (the window and the explored cells move). The survey omitted the load flow's initializer
  `$80:9A79` in 1Fh and 6. The fresh Ceres witness covers its own setup (§New-file setup).

**The interim mask** (her position at the mini-map's turn) ended 147 of the 152 segments. With
it off every row holds in one segment up to its door, but for one frame: chain-any-0005-E06B
record 37, running right with her pose changing every frame, x 250 at N and 256 at N+1, where
the window and the explored cells show the cell of her room's first screen: the mini-map read
her before she crossed. So on these rows the mask hides one real frame and costs 146 re-seeds.
samus-movement's free run now carries her pose through the engine's pose change; the decode that
retires the mask (§The harness) takes her position from that model's step, where her moves left
her before `$90:E738`..`$90:E745` run (the timer handler, her animation, the pose change), and
record 37 is its check: there she must be in the first screen.

**The fixes, measured.** A scratch prototype of §The harness's frame rule (by N's game state;
steps outside play carrying the State, the turn-on from `05F7`'s edge; the demo handler
switching) with the mask off, run over the same rows: every Ceres row held in one segment over
all its frames (0001 293 of 293, 0003 225 of 225, 0006 1,653 of 1,653 with the passage out of
Ridley's room, 0011 2,053 of 2,053), but 0005 160 of 161 (record 37); any-ceres-arrival 37 (the
fade in after the new game's initialisation), any-zebes-arrival 105 of 107 (the load flow's two
initialisation frames, 40 and 184, diverge, as they must until they are skipped).

**The ladder's measure.** A rung's held share is held frames over the rung's records, and the
HUD's frames are pairs after folding: on M0 its 225 frames span 344 of the 345 records, so a
free run that holds every frame shows 65.2 %, as any domain that folds would. Counting the records
a held frame spans would show it as held (the report's to change).

**The opening.** No HUD is drawn (its words are 0), so no frame is compared. Its scenes write the
selection (§State; any-intro-2219: missiles from the row's start, none at record 1297), and Samus
switches under the demo handler there (§Inputs, can switch): spec §6, §7 question 2.

**The escape's timer** is sprites (`$80:9F6C`, `$80:9FB3`, drawn from game states 8, 20h and 21h
while the timer runs), not the HUD's cells; spec §7 question 3.

## Adversary 110's fixes

The spec gate of the Ceres delta ($TEMP/collab/reviews/adversary-110.md, its scratch evidence in
$TEMP/collab/adv110/), by finding:

1. **The load flow's and the pause screen's frames.** Spec §1.3 names them as other domains'
   frames that replace the HUD's State, neither frames of play nor steps outside play; §6 says
   the same. That gate's harness skipped 6, 1Fh, 28h and Dh to 11h by name. The root's: a pause row.
2. **An area change in a door's passage** (`$82:DF99`/`$82:DFB6`, door property bit 40h, game
   state Bh) swaps the explored cells: input `a new area`, an `OutOfPlay` arm, the vector
   C-out-of-play-new-area. No cached row crosses areas.
3. **Game state 25h clears the selection:** input `the selection dropped`, outside play (spec §6,
   who drops it), an `OutOfPlay` arm and C-out-of-play-dropped.
4. **13h and 14h decode:** `the mini-map runs` names `$E8CD` (her death: doesn't run). 13h's
   `$82:DCCF` is the selection dropped after the status bar: a `CancellingTheItem` arm, the
   harness cases chain-0059-A293 585→586 and chain-0220-D017 145→146, the twin C-death-drops.
5. **The opening's switch.** The switch runs in 1Eh, but the opening's own input never presses
   item select or item cancel, so the opening stays outside play and can switch drops it (§Inputs,
   can switch). The opening's selection stays §7 question 2.
6. **Adjusted vectors:** C-flash-adjusted (`n` = 4), C-blink-adjusted (`n` = 4) and
   C-mm-boss-adjusted (Kraid's screens (2, 0) and (0, 2)); `adjusted-vectors-run --missing
   interface-hud` passes 3 of 3. The vector test's `rules` is the implementer's (§The harness).
7. **The selection's writers:** §The selection's writers lists every store with its owner and
   whether it is compared. Its gameplay writers the spec lacked join `the selection dropped`: the
   weapons' (the special beam attack, the one-shot grapple beam and x-ray scope put away), the
   rainbow beam, an elevator or a door with the icon cancel option on, her death.
8. **The `05B6` skip and 24h:** for the integrator, §The harness.
9. **The interim mask's rows:** for the integrator, §The harness (13 rows).
10. **No frame of play fades in after a door:** "or a door" is gone from §1.3.
11. **A non-Ceres turn-on:** boss-kraid-defeated 1090→1091 is an `OutOfPlay` harness case, twin
    C-out-of-play-kraid.

The reference model ($TEMP/collab/hud-fix/ref: model.py with the vectors' `rules`,
`dropped` and `new_area`) agrees on 95 of 95 vectors. Each new rule's mutant dies: the rules
ignored (killed by the three adjusted vectors), each rule fixed at the reference (one each), the
new area ignored or merged (C-out-of-play-new-area), the drop outside play ignored
(C-out-of-play-dropped), the drop after the bar ignored or applied before it (C-death-drops), the
drop before it ignored (C-dropped-before, C-one-shot-dropped), and the drop of the one-shot item
taking the selection or leaving the one-shot item (C-one-shot-dropped).

## Adversary 112's C3: the weapons' drop

The weapons' clear of the selection after a shot had its own input beside `the selection
dropped`, with the same timing (after the cycling, before the status bar) and the same effect
(the selection and the one-shot item to none, whether or not she can switch). It is now one of
that input's suppliers (spec §6, who drops the selection; §Inputs). The vectors C-shot-cancels
and C-shot-cancels-cannot-switch carry `dropped = { what = "Selection" }`, their outcomes
unchanged; the vector file has no other key for it. Two drops before the status bar in one frame
give `Selection` when either is the selection's; under either input form the result is the
same. The reference model ($TEMP/collab/hud-fix/ref) drops its separate branch and agrees on
95 of 95 vectors; the mutant `shot_cancel_only_switching` now gates the drop before the status
bar on can switch, and C-shot-cancels-cannot-switch still kills it alone (33 mutants, all
killed).

## Scan

`cargo cleanroom scan docs/behaviours/interface-hud.md scenarios/vectors/interface-hud.toml`: 0 in
every check (SM_SCAN_DLL_DIR=$TEMP/sm-cleanroom-hud3o). The HUD added only multi-word player
phrases to tools/cleanroom/scan_allow.txt: `x ray scope`, `ray scope`, `item select`, `item
cancel`, `missile tank`, `pick up` and `mother brain` (the progress spec, landed first, holds `x ray
scope`, `ray scope`, `missile tank` and `mother brain` too, so the HUD's own section keeps the other
three). No single word: the spec is worded so that `hud`, `map`, `area`, `row`, `column` and the
rest never join a lexicon phrase (the title's comma, the area named `minimap`, "second column, left
to right", "cells drawn as a diagonal", "the game's opening" for the intro demo).

**The model's scans, ruled at round 1's gate (adversary 52).** The root accepted each hit below for
this round; none is a leak.

- **The mirror scan's one hit.** `cleanroom mirror` on the model finds 1 of 3 tagged public
  functions mapping onto one routine: `mini_map::update`, whose first named entry, `Exploring`,
  resolves to `$90:A91B`. Accepted, because its boundary and order are the spec's own: "the
  mini-map updates" is `MiniMapStill`'s condition, and §5 gives the order (her cell explored, the
  window, the diagonal cell after, the blink last). It isn't to be hidden by making it
  `pub(crate)`: the check is textual, so that would change how the shape looks, not the shape.
- **The name scan's prose phrases.** "two column", "top left", "column right", "column left", "up
  one", "down one", "abov below", "draw til", "til blank", "draw item", "room map", "bos room" and
  "word per" are the spec's own wording in doc comments. Accepted.
- **The enum-order hit.** tests/support/toml.rs's `Value` (Str, Int, Bool, Array, Table) is a
  TOML value's kinds; its match with a RAM code table is a coincidence. Accepted.
- **`AreaMap`**, the one name hit on a type ("area map", 18 uses), is renamed: round 2 calls it
  `HerMap`.
- **A count past what its cells hold** stops the session (`HudFault::CountPastCells`), where the
  old engine left the cell unchanged. Accepted: unreachable in vanilla, whose capacities stop below
  the cells' reach, and listed in docs/LEGACY.md.

**The model's scans, ruled at round 2's gate (adversary 57).** The root accepted each hit below for
this round; none is a leak.

- **The name scan's new hit,** "updat mini map", is the step `HudState::update_mini_map`, which
  replaced round 1's `mini_map::update`. Accepted for round 1's reason: its boundary is
  `MiniMapStill`'s "the mini-map updates" and its order is §5's. The other hits are round 1's
  accepted prose phrases and the `Value` enum order. The next round names the step for its entries.
- **The mirror scan can't see the round's steps.** It finds public functions by the text `pub fn`
  and `pub const fn`, and round 2 made every rule a `pub(crate)` step on the state, so it reports 0
  of 0 tagged functions. This is the scan's blind spot, not a hidden shape: an engineer widens it to
  `pub(crate) fn`, or to every function whose doc names a `Spec:` entry.

**BossBlanksTheMap's per-boss table** was unchecked at round 2: the vector test picked each
vector's boss by the screens it blanked, so a swap of two bosses' screens passed. Round 3's
vectors name the boss (`boss` in a "BossEvent" step, `mother_brain_falls` in a frame), one vector
per boss (§Round 2's gate), so the test reads the name.

## The escape countdown

`EscapeCountdown` is the countdown's ownership boundary: the current countdown, its expiry
answer and its picture belong together, independently of energy, her protection from hits,
animation and the HUD's display values. The amendment for the countdown running (spec §5.1:
`CountdownBegins`, `CountdownWaits`, `CountdownTicks`, `CountdownRunsOut`, `CountdownSlides`,
`CountdownShown`) defines every countdown the station's escape shows, from Ridley's start to the
elevator, and its running out, which no record reaches.

### How it was made

Behaviour first, from CI's lean record cache (`$SM_CACHE`, rows `chain-any-0006-E0B5` from cut
1,000 to `chain-any-0011-DF45` cut 240), read per frame by
$TEMP/collab/hud-countdown/tl.py (game state, the countdown's words below, the hack handler
`0A5A`, both frame counters) and oam.py (the countdown's sprites in the OAM buffer). The bank
logs (80, 82, 90, A6; local copies in $TEMP/collab/escape-survey/ref/) then pinned the
arithmetic: the rhythm's table, the wait and hold counts, the slide's steps and clamps, the BCD
borrow and the expiry's carry. Seen in the records: Ridley starts it at cut 1,586 (movie 11,749),
it shows 1'00"00 in the screen's middle, holds 16 frames, runs from cut 1,603, slides from
`chain-any-0007-E06B` cut 72 and reaches the corner at `chain-any-0008-E021` cut 81 (the right at
80); it stands still through every passage and from the elevator (`chain-any-0011-DF45` cut 164,
49"14) to the explosion's start (cut 241), where the game clears it.

### Sources per entry

| Entry | Source |
| --- | --- |
| EscapeCountdown | process timer `$80:9DE7` with status 0 (`$80:9E1A`: carry clear); `$90:E10A` (no draw at status 0) |
| CountdownBegins | `$A6:C126`..`$A6:C129` (Ridley's self-destruct function Ch sets status 1); `$80:9E09` (`$80:9E93` clears the place to 8000h, 8000h and the time, `$80:9E8C` sets 1'00"00, status 8003h); Mother Brain's start `$80:9E1C` (status 2: 3'00"00) |
| CountdownWaits* | `$80:9E2F` (status 3: the place's low byte counts 1 to 10h, then status 4; carry clear, no decrement) |
| CountdownTicks | `$80:9E41` (status 4: the count 10h to 60h, then the low byte cleared and status 5, then the decrement), `$80:9E89` (status 6), `$80:9EA9` (decimal SBC of `$80:9EEC + (05B6 & 7Fh)` from `0945`, borrow into `0946`, then `0947` with seconds set to 59h) |
| CountdownRunsOut | `$80:9EA9`: minutes borrowing past 0 zero all three bytes (`$80:9ED7`); carry set when `0945`/`0946`/`0947` are all 0 (`$80:9EE2`); `$90:E0EA`..`$90:E106` (game state 23h, white target palettes, handler `$E114`, palette effects off: the scene's) |
| CountdownSlides | `$80:9E58` (x + E0h to DC00h, y − C1h (`ADC #$FF3F`) to 3000h, status 6 when both clamp) |
| CountdownShown | `$90:E10A`..`$90:E10F` and `$90:E114` (draw when status ≠ 0); `$82:836A`, `$82:838B` (game states 20h, 21h draw before main gameplay, whose locked handler doesn't call `$90:E097`); `$80:9F6C`, `$80:9F95`, `$80:9FB3` (the place's high bytes, the TIME spritemap `$80:A060`, the digits `$80:9FD4` at −28, −4 and +20 from x, palette 5); the doors' `$82:E24A`, `$82:E292` |

`cleanroom mirror` finds 5 of the spec's 27 entries single-routine (18 %, limit 30 %): of these
seven, `CountdownWaits` (marked *), a branch of the countdown's step.

### State and inputs

| Quantity | RAM | Decode |
| --- | --- | --- |
| current countdown | `0943` low byte (timer status) | 0 `Dormant`; 3, 4, 5, 6 `Begun`; 1 and 2 (a start not yet taken: set by Ridley or Mother Brain and taken by the same frame's countdown, never at a cut in the records) refuse admission. `0944` (80h from the start's 8003h) is read by nothing in our scope: not State |
| time left | `0947` minutes, `0946` seconds, `0945` hundredths, each a BCD byte | as is; a byte whose nibbles aren't decimal or seconds over 59 refuse admission |
| age | `0948` low byte at status 3 and 4 (counts 0 to 10h, then to 60h); 96 at status 5 and 6 | as is |
| place | `0948` (x) and `094A` (y), 8.8 fixed, whole pixels in the high byte | at status 3 and 4, x is `0948`'s high byte with the fraction 0 (its low byte is the age) and y is `094A` (8000h); at 5 and 6 both as they are |
| the countdown runs | `0A5A` = `$E0E6` (also `$E12E`, `$E1C8`, the push, which process it too) and her new state handler calling `$90:E097` (`$E725` normal, `$E8AA` Ceres) | `MaintainCountdown` on a frame of play whose record N has game state 8 in the station; `PresentationOnly` at game states 20h and 21h (the locked handler `$E8DC` doesn't call it; the game state draws it) and once `0A5A` = `$E114` after expiry |
| the countdown starts | `0943` 0 at record N and nonzero at N+1, in a frame of play | the start, at the time record N+1 holds (`1'00"00`); borrowed until B8's self-destruct sequence raises it |
| the count of finished frames | `05B6` at record N | as is; the frame's index is its low 7 bits (`AND #$7F`) |
| expiry answer | game state `0998` at N+1 | Expired when it is 23h (set by `$90:E0EC` that frame); else NoExpiry |
| countdown picture | the OAM buffer `$7E:0370` (with the high table `$7E:0570`) | the TIME label's tile 1F8h sits at (x − 16, y − 16); each digit's lower tile 1EAh + d at x − 32, x − 24 (minutes), x − 8, x (seconds), x + 16, x + 24 (hundredths), row y. The sprite encoder's (E1) to compare; the reference reads it as a cross-check |

### Recorded cases

| Case | Row, cuts (records N to the last) |
| --- | --- |
| R-countdown-start | `chain-any-0006-E0B5` 1,585 → 1,586 |
| R-countdown-wait | `chain-any-0006-E0B5` 1,586 → 1,590 |
| R-countdown-wait-ends | `chain-any-0006-E0B5` 1,600 → 1,603 |
| R-countdown-first-ticks | `chain-any-0006-E0B5` 1,603 → 1,606 |
| R-countdown-second-turns | `chain-any-0007-E06B` 51 → 53 |
| R-countdown-hold-ends | `chain-any-0007-E06B` 69 → 72 |
| R-countdown-x-corner | `chain-any-0008-E021` 78 → 81 |
| R-countdown-in-place | `chain-any-0008-E021` 81 → 83 |
| R-countdown-elevator | `chain-any-0011-DF45` 164 → 166 (game state 20h) |

gen.py wrote them from the records and checked each frame's after against the next record's
decoded countdown and its picture against the OAM buffer. Each holds RAM values only: the time,
age, place, the count of finished frames, the answer and the picture's place and digits. The
constructed cases are worked by hand from the bank logs as cited above (`$80:9EEC`'s cells for
each count used, the clamps of `$80:9E58`, `$80:9ED7`'s zeroing).

### Reference model

$TEMP/collab/hud-countdown/model.py runs a frame in the spec's terms (time left as
hundredths, age, place in 1/256ths, the rhythm); vecrun.py runs every `[[countdown]]` vector:
29 of 29 agree (10 recorded, 19 constructed; the admission case refused). records_run.py runs
it per pair over the rows above, game state 22h (the explosion) left out, with lag pairs (`05B6`
unchanged, or a cut other than `R`) as no frame:

| Part | Pairs | Model | Null (unchanged) |
| --- | ---: | ---: | ---: |
| the countdown's State, every pair (frames of play and passages) | 2,144 | 2,144 | 1,478 |
| frames of play: State, answer and the picture against OAM | 1,325 | 1,325 | 675 |
| frames of play with the countdown begun (cut 1,586 to the elevator's last) | 740 | 740 | 74 |

Planted faults (model.py's `faults`), each failing: the rhythm a count late (10 vectors;
records 1,704 of 2,144, first at `chain-any-0006-E0B5` 1,603); the slide a frame early
(R-countdown-hold-ends; records first at `chain-any-0007-E06B` 71); y not stopped at 48
(8 vectors; records first at `chain-any-0008-E021` 81); no run on the frame the wait ends
(R-countdown-wait-ends; records at 1,603); running out only below zero
(C-countdown-expire-exact; no record runs out, so the records can't catch it); the age rising
on a frame that only shows the countdown (C-countdown-shown-in-wait, C-countdown-shown-in-hold;
the records' show-only frames are all at age 96, so they can't catch it). C-countdown-rhythm-all
pins every cell of the rhythm: a change to any one cell fails it.

### Harness note

Compared, at each cut of a frame of play: the current countdown (Dormant, or the time's three
bytes, the age and the place's two words as decoded above) and the expiry answer. The picture is
the sprite encoder's to compare (OAM is E1's; the played runs don't compare it yet); its place
and digits follow from the State as the spec states, and the reference matched them on all
1,325 frames. Through a passage (game states 9, Ah, Bh) the countdown is compared unchanged; the
doors decide on which frames of work it is drawn (world-doors `WhatRuns`: every frame of work
but the contents' draws it while it runs, the first frame of work among them, as the door
setup's own draw does). No mask: in these rows every field is written only by the
countdown's own rules (of the writers of `0943` in the bank logs read, the others are the clears
`$82:83F0`, `$82:8476` and `$82:850C`, in game states outside play, and the new game's
`$80:A08E`).

### Harness contract

For the integrator, for the played rows of the survey's round 2:

- **Rows.** `chain-any-0007-E06B` 0–95 and `chain-any-0008-E021` 0–99 (room 5 and room 4, the
  slide begins at 0007's cut 72 and ends at 0008's 81), with world-quake's active quakes; then
  their passages (0007 96–258, 0008 100–263), where the countdown stands still. The same holds in
  `chain-any-0009-DFD7`, `chain-any-0010-DF8D` and `chain-any-0011-DF45` 0–163 (in place, running)
  once their rooms play, and 164–240 (only shown) with the station's end.
- **Admission.** Decode the countdown from the seed's record (§State and inputs) once, into the
  HUD's State; carry it without oracle feedback. Status 1 or 2, or a time whose bytes aren't
  decimal or whose seconds pass 59, is Unsupported before any effect. A seed whose countdown is
  Dormant stays as today.
- **Each frame of play.** `the countdown runs` is `MaintainCountdown` on main gameplay in the
  station (`0A5A` = `$E0E6`, through her normal or Ceres new state handler, and the push
  handlers `$E12E` and `$E1C8` as Ridley pushes her aside, which process the timer too and
  ignore its carry; row 0006 has two such frames, Dormant, before the start),
  `PresentationOnly` at game states 20h and 21h; any other countdown choice stays Unsupported. `the count of
  finished frames` is the played state's carried count (`finished-frames`, `05B6` as the last
  frame left it). `the countdown starts` is none in these rows; in room 6 (0006 cut 1,586) it is
  borrowed from the records (the time at N+1, status 0 at N and nonzero at N+1) until B8's
  self-destruct sequence raises it.
- **Expiry.** Compare the answer against the game state at N+1 (23h is Expired). No row
  expires; an Expired answer in these rows is a failure, and the time-up path is the scene's.
- **Steps outside play** leave the countdown as it stands; compare it unchanged at each passage
  cut. The doors' `the escape's timer running` input is this State's `Begun` (`0943` ≠ 0).
- **Faults.** `Fault::Hud` today refuses any countdown not Dormant; it narrows to the refusals
  above.

### The dormant witness

Recorded witness R-countdown-dormant is the independent ordinary gameplay source packet audited
in $TEMP/collab/retained-time-479/timer-source-563/check.py. It reconstructs the physical
observations from pinned first-record input, not engine predictions. Source groups 3568 and 3580
read the same live zero countdown status; 3573 supplies the explicit no-expiry answer; 3579 and
3581 prove the actual return and presentation branches. The scene's call at 3561 is joined to the
later scene-controller read at 4277. The private manifest SHA256 is
8af8a5601abeefb1a17ccfd029014a3a8e27db3a557d83f01ec1b4030380bf9e; checker SHA256 is
36021f3737ce4f8e2cf90f844e8de17c9f484f5b013df079df5ac0f6aba04b4a. The independent re-gate is
$TEMP/collab/retained-time-479/timer-source-review/REGATE.md, SHA256
2f1a51e3bb9a89efde92f70e492ec4b05562bc8c0c45b074ac70586f79859986. The recorded case carries the
semantic observed current status and result only; its source coordinates and receipts are
private harness evidence, not clean inputs.

### Vectors removed

The admission cases C-countdown-active and C-countdown-expired went: a begun countdown and one
run out are now the model's (C-countdown-restart, C-countdown-expired-again and the rest).
C-countdown-presentation-only became C-countdown-shown-dormant (now defined: Pass).
C-countdown-unknown-scene stays as the one admission case. The format moved from one scene for
`frames` frames to a list of frames, each with its scene, its count of finished frames, its
start and its outputs.

## The whole frame

The HUD's frame of play is one step: its inputs are the frame's values (§Inputs), its after is
State and outputs as the frame ends, its events in order (MODEL §1 decision 35: bus-cycle timing
within the frame is T1's). The spec names no query point, no work list and no saved partial
frame. Within the frame the original's order is (main gameplay `$82:8B44`):

1. the current state handler (`$82:8B58` → `$90:E6C0` → `$90:DCDD`): the switch `$90:C4B5`
   from `$90:DCED`, reading her stock as the frame begins, then the projectiles `$90:DD00`, which
   read the selection after the controls and drop it after a shot;
2. the new state handler (`$82:8B69` → `$90:E725`): the movement handler `$90:E731`, the
   mini-map `$90:E734` → `$90:A91B` (her position after her moves, samus-movement's
   `position_after_moves`), then the pose change `$91:EB88` and the periodic damage `$90:E9CE`;
3. the PLMs `$82:8B71` (the pickups' icons, `IconsAppear`), the drawing `$82:8B98`, then the HUD
   routine `$82:8BA0` → `$80:9B44` (the drops before the status bar come before it);
4. after it, `$82:DCCF`'s drop (game state 13h) and the running-out-of-health check `$82:DB69`.

So the two values another domain reads within the frame are a named output and a named input,
not query points: `the selection after the controls` (spec §1, `Switching`), which the weapons
and her look read, and `her position` (spec §1.3), samus-movement's `position_after_moves`.
Mother Brain's fall and the mini-map's turn-on during play are the frame's events, in §5's order.

**Removed entries.** Each was `kind: timing` and existed to expose the frame's stages or a saved
partial frame. Each arm's behaviour, where it had one, is stated at its owner:

| Removed arm | Disposition |
| --- | --- |
| `ItemControls` 1 (controls read with the current availability, applied once; the selection and `Switched` exposed before movement) | moved: the availability is her stock as the frame begins (§1.3, `CyclingItems`' second arm); the selection the weapons and her look read is `Switching`'s new arm; applying the rules once is the step itself |
| `ItemControls` 2 (the control choice kept through later stock changes) | moved to `CyclingItems` (its "So" on a shot or a pickup in the frame, C-select-stock-at-start) |
| `MiniMapUpdate` 1 (the map reads her position after her moves; turn-on, then the fall, then §4) | already stated at §1.3 `her position` (now samus-movement's output) and §5's mini-map order |
| `MiniMapUpdate` 2 (the map's effects held, the status cells left for later) | already stated at §5: the status bar draws after the mini-map, with the values as the frame ends |
| `StatusRefresh` 1 (late values; the drop before, the counts, sign, pickup, highlight, flash, the drop after; the click against the frame-start highlight) | already stated at §1.3 (energy and counts as the frame ends), §5's status order, `CancellingTheItem` and `SwitchClick` (the highlight moving is `SelectionHighlight`'s first rule, against the item last shown) |
| `StatusRefresh` 2 (`Switched` then `Click`; one publication) | already stated at §5 (the events' order); the publication is the step's after |
| `RetainedHudWork` 1 to 3 (fresh inputs while unread, chosen answers kept, save and restore at any stage) | timing only: no behaviour |
| `CountdownContinuation` 1 (a chosen or completed countdown answer kept across a restore) | timing only; one answer and one picture per frame is `EscapeCountdown`'s "So" (C-countdown-repeat) |

The spec's table of the frame's stages goes with them. The catalogue's `RetainedHudWork` and
`CountdownContinuation` entries go, and so do `ItemControls`, `MiniMapUpdate` and `StatusRefresh`:
21 entries remain.

**Vectors.** The 8 `[[hud_work]]` cases:

| Was | Now |
| --- | --- |
| H-fresh-status | converted: C-select-stock-at-start (the stock as the frame begins against the counts as it ends; her position after her moves) |
| H-controls-drop | converted: C-select-last-missile (Select onto her last missile, fired and dropped before the status bar; the selection after the controls) |
| H-drop-after | converted: C-select-dropped-after (with the pickup's icon, dropped after the status bar) |
| H-turn-fall | converted: C-mm-turned-on-and-fall-origin |
| H-map-off | converted: C-mm-off-gauge |
| H-map-once | converted: C-mm-diagonal-after-window |
| H-one-shot | dropped: the same before, inputs and after as C-one-shot-set |
| H-stale-cache | dropped: the same before, inputs and after as C-energy-unchanged-stale |

The 11 `[[hud_resume]]` cases (an input patched before or after a stage's choice, or after its
effect) and the two `[[hud_observed]]` witnesses (R-map-status-127 and 128: the map and the gauge
held from the mini-map's read to the status bar's, on chain-any-0003-DFD7 cuts 127 and 128) test
only the removed stages: dropped. Their frames' whole-frame effect is an ordinary frame of play
of the harness (§The harness). Of the 10 `[[countdown]]` cases, C-countdown-fresh-scene,
C-countdown-restore-chosen and C-countdown-restore-complete test only the continuation: dropped.
The other seven keep their outcome, without the `boundary`, `restore` and `later_scene` fields;
`opportunities` is now `frames`. Every frame vector with a drop (C-shot-cancels,
C-shot-cancels-cannot-switch, C-death-drops, C-dropped-before, C-one-shot-dropped and the two new
ones) names its `controls`.

**Reference.** `$TEMP/collab/hud-whole-frame-710/reference.py scenarios/vectors/interface-hud.toml`
(the previous whole-frame reference, with the stock as the frame begins and the selection after
the controls added, and the countdown): 101 of 101 frame and step vectors agree (null 15), the 3
countdown model cases agree (null 0) and the 4 admission cases are refused. Three planted faults
fail: Select reading the counts as the frame ends (C-select-stock-at-start), the selection after
the controls read after the drop (C-shot-cancels) and one answer for several countdown frames
(C-countdown-repeat). Every rule but `CyclingItems`' stock is unchanged, so the per-frame
agreement over the records (§How the spec was made, §The harness) stands; it was not re-run.
`CyclingItems`' stock is the one input that moved from record N+1 to record N, so its oracle
cases were checked on the words it reads: in CI's lean record cache (the `CACHE_ASSET` pinned in
verify.yml), the chain of each case's row was decoded to its WRAM at records N and N+1, and
`09C6`, `09CA`, `09CE` and `09A2` compared. They are equal at N and N+1 in all five, so her stock
as the frame begins is the stock the cases were matched on, and each keeps its recorded result:

| Case | Row, records N and N+1 | `09C6`, `09CA`, `09CE`, `09A2` | Oracle case |
| --- | --- | --- | --- |
| R9 | area-maridia 392, 393 | equal | kept |
| R10 | chain-0097-ACF0 661, 662 | equal | kept |
| R11 | area-maridia 395, 396 | equal | kept |
| R12 | chain-0220-D017 91, 92 | equal | kept |
| R15 | chain-0232-D5A7 268, 269 | equal | kept |

The record index was confirmed on the same pairs: `09D2` differs at N and N+1 in all five (each
is a Select press) and is equal at area-maridia 391 and 392.


## New-file setup

### Ownership and sources

| Entry or input | Source |
| --- | --- |
| Setup event | `$82:8041` selects the Ceres load station for the new file. `$82:805B` loads the station, `$82:805F` prepares its room and `$82:8063` puts up the HUD. This is before the seven passes at `$82:80F9` and before `$82:8109` starts the fade. The last music wait at `$80:A117` ends after 20 NMIs (cuts 164–183, `$80:A132`–`$A141`). Room setup owns the prepared-room publish event after that wait. The earlier enemy graphics collection at `$80:A0CA` supplies preview content. The tile transfers and enemy initialization at `$82:80F9` follow HUD publication. |
| Opening frame and output | `$80:9A7F`–`$9AAF`. The fixed top row is the 32 tilemap words at `$80:988B`, uploaded to VRAM word `$5800`. The following 96 words at `$80:98CB` are the initial grid at `$7E:C608`. The ordinary HUD publication at `$80:9CAD` sends that grid to VRAM words `$5820`–`$587F`. Decode the opening rows with their colours and flips. |
| NewFileStatusBar | `$80:9AE4`–`$9AF2` clears the five last-shown words. `$80:9B3D` calls the usual gauge and status refresh. The new file has zero reserve mode and no ammo capacity or equipped grapple or x-ray, so the reserve and ammo cells keep the opening art. See [new-file progress](run-progress.decode.md). `$91:E147` and `$E14A` clear the selections before setup. `$80:A08E` clears the countdown. |
| NewFileMiniMap | `$90:A8EF`–`$A918` computes the center from the load-station position and room map header. `$90:AA43`–`$AB46` paints that window. This call bypasses the ordinary map update that supplies visibility masks and explores the player's cell. `$90:AB49`–`$AB59` applies the shared blink to the center. `$80:C4AF` turns on the mini-map as the room is loaded, and `$82:8137` calls the arrival command, which turns it on again at `$90:F233`. Neither turn-on paints the map. |
| Clock | `05B5` just before setup publishes the grid. In the Ceres row this is the value at cut 183. Setup's NMI advances it at cut 184. The arrival event at 192 turns on the mini-map as specified by screens-arrival. The count at cut 192 belongs to the first gameplay update. The gameplay update reads the previous cut's count as usual. |

The preview shows several pictures in explored colours because the first draw uses values
left by room setup. The explored set is empty. Import the preview as a checked
3 × 5 array of optional map looks, with the following sources for the supported fresh Ceres
start. The runtime needs only this array. The import edge uses the game's original content
and the room's selected load recipe.

1. Read the Ceres load station selected at `$82:8041` using `$80:C4B5` and the station layout
   at `$80:C437`. Its room is `$8F:DF45` with initial room state `$8F:DF57`. The preview is
   centered on the room's map column and row plus the station's x and y in 256-pixel screens,
   with the map's padding row included (center column 12, row 14). The station position
   before the arrival's pose change is the source.
2. The fresh file has neither an acquired map nor any explored cells (§State and [progress
   decode](run-progress.decode.md)). In the original, `$22` and the charted row masks
   $26/$28/$2A are also zero at Ceres setup. The opening map draw uses the left page and no
   charted pictures. The first five high bits of $18/$1A/$1C select pictures in the upper,
   middle and lower row respectively, most significant bit at the left. With bit clear,
   the HUD draws its map blank. The selected pictures come from the existing area map
   art at the corresponding coordinates around the center.
3. **Upper row.** The initial room state's FX definition selects the elevator FX at
   `$89:AC48`. `$88:D928` registers its effect with `$88:8435`. The store at `$88:8442`
   writes the effect's calling bank as the high byte of `$18`, with a zero low byte.
   Project that bank's five high bits into the upper row.
4. **Middle and lower rows.** During `$80:A0CA`, enemy loader `$A0:8A1E` calls the
   enemy graphics set loader `$A0:8D64`. `$A0:8DAC` starts `$1C` at the graphics set
   location from the room state (`$B4:9218` for this room). `$A0:8EAE` advances it by four
   per entry until the terminator check at `$A0:8DB3`. Project the five high bits of the
   terminator location into the lower row. `$A0:8E18` leaves the last enemy graphics bank
   in `$1A` with a zero high byte, so the middle row has no pictures.
5. The resulting Ceres preview has pictures at window cells (0,0), (4,0), (0,2) and
   (3,2). The normal map update supplies different masks once the fade plays her first
   frame. Carry the HUD State into that frame. Use the ordinary map and position inputs
   from the running room and Samus.

The same routine runs on the landing at Zebes, outside this new-file rule. It has a different
enemy graphics set terminator, and its setup clock lights the center. General saved-file,
demo and Zebes landing startup need their own admission and do not use Ceres's preview
as a default.

### Harness

For the joined movie, `any-ceres-arrival` cut 184 is movie frame 8499. It is the first cut
with all 96 cells and their history ready. Cuts 184–192 keep that grid and history. The fade
begins at 192 (movie 8507), and the first play frame ends at 193. Compare the grid and all HUD
State starting at 184, with the 32 fixed top cells and 96 lower cells also visible in VRAM
at those cuts. The top row is a setup output common to the following frames, not part of
carried HUD State. Before 184, omit the HUD comparison until setup has issued it. There is
no mask on the initialized fields. The joined production path consumes the room setup event,
imported frame and preview, fresh progress energy and setup clock. It does not call the
replay decoder to construct the HUD from cut 184 or 192. If the room setup scheduler has yet
to supply the event or its clock, that dependency belongs to arrival setup and time, not to
the HUD.

- **R-new-file-hud.** Cut 183 → 184, held through 192. The recorded fixture keeps the HUD's
  semantic observations, including the preview colours. Compare the actual 128 words with
  imported content and production drawing.
- **R-new-file-first-play.** Cut 192 → 193. The first explored cell is (12,14). The temporary
  preview is replaced. Five grid cells differ and the energy last shown stays 99.
- **C-new-file-energy.** Invented opening art and preview. Energy 237 of 399 gives two full
  tanks, an empty tank and digits 37. The center is lit and preserves its vertical flip.
- **C-new-file-zero.** With a zero value last shown and zero fresh energy, the opening gauge
  stays as supplied even when capacity allows tanks. At frame 4 with a four-frame blink, the
  empty center stays in the charted colours.

### Independent reference

$TEMP/collab/hud-startup-evidence/reference.py uses the game image to derive the preview
and base art. It checks the two recorded witnesses, runs both constructed cases and carries
its predicted HUD through the fade. It uses the preceding cut's clock as its time input.
Every modeled cut compares the 32 fixed cells, 96 grid cells, last-shown values, selections,
map power, the bitmap and countdown status. The recorded 96 VRAM cells equal the WRAM grid
throughout the compared interval.

| Cuts | Reference | Unchanged since the previous cut |
| --- | ---: | ---: |
| 184–192, setup and hold | 9/9 | 8/9 |
| 193–222, fade | 30/30 | 26/30 |

A blank preview, stale energy history and using the later arrival clock each fail at cut 184. Forcing a gauge redraw at
zero or ignoring the changed blink rule fails C-new-file-zero. C-new-file-energy also fails
with a blank preview or stale energy history.

## #1010: the HUD's inputs and the countdown's layout

Part of #995: the countdown picture's layout, the controls' inputs, the passage clock and the
locked HUD's inputs leave `crates/game` for this domain. The spec's amendment adds
`CountdownLayout`, the inputs `who moves her` and `she faces the screen` in place of `can switch`,
and `CountdownShown`'s arms for the elevator and for a door's passage. No entry gains a
Parameter; the three Parameter entries (`OneShotFlash`, `HerBlink`, `BossBlanksTheMap`) keep
their adjusted vectors.

### The old code it replaces

| Game code (main `d54f5895f`) | Spec | Kind |
| --- | --- | --- |
| exact/countdown.rs `sprites`: TIME at the place, digit pairs at −28, −4, +20 and +8 within a pair, palette 5 | `CountdownLayout` | behaviour |
| exact/countdown.rs: `None` past `OAM_SPRITES` | the sprite budget's (#1012) | behaviour, not this domain's |
| played/hud.rs `hud_inputs`: `can_switch: pose.facing != Facing::Screen`, "the player controls her in this loop" | `who moves her`, `she faces the screen` | behaviour |
| played/hud.rs `during_elevator`: `PresentationOnly` and the item buttons released while `elevator_locked` | `who moves her` = the elevator; `CountdownShown` | behaviour |
| played/clock_picture.rs `held_picture`: Begun and the doors' `Activity::Timer` → shown | `CountdownShown`, a step outside play | behaviour |
| blackout/hud.rs `LockedHud::prepare`: `can_switch: false`, buttons released | `who moves her` = the elevator | behaviour |
| `health_tail.rs` `Rules::default()`, blackout/hud.rs `Rules::reference()` | no spec change: one admitted `Rules`, held by game and passed to each call | wiring |

The two rule sets are the same value today (`Rules::default()` returns `reference()`). The change
is that game passes its one admitted profile's HUD rules to every HUD call, as played/hud.rs
already does. The model has no `impl Default for Rules`: a caller names `Rules::reference()` or
a profile.

### Sources per entry

| Entry or input | Source |
| --- | --- |
| CountdownLayout | `$80:9F6C`: TIME (`$80:A060`) at offset 0, then the minutes, seconds and hundredths through `$80:9F95` at X = −28 (`#$FFE4`), −4 (`#$FFFC`), +20 (`#$0014`); `$80:9F95` draws the tens digit at X and the units at X + 8 (`$80:9FB0`); `$80:9FB3` adds the place's whole pixels (`0948`, `094A` high bytes) and sets `$16` = A00h (palette 5) for `$81:879F`, which replaces each piece's palette with it (`AND #$F1FF`, `ORA $16`, `$81:8828`..`$81:882E`). The digits' spritemaps (`$80:9FD4`) and TIME's are content; their pieces carry palette 5 already. `$81:879F` also parks a piece whose Y falls off screen (`$81:8800`..`$81:881E`); at every place the countdown takes (x 128 to 220, y 48 to 128) the vanilla figures' pieces lie on screen, so no countdown piece is parked. The spec refuses a picture whose place lies outside that range (C-layout-outside, the root's ruling, as #1015 refuses an origin row), so the parking never runs. The order: TIME's pieces, then each digit's, left to right, each spritemap's entries in their order. Each of the seven spritemaps is its own `$81:879F` call, which stops when the OAM index is full. By sprite-budget's `CappedDrawStopsWhenFull` (round/sprite-budget-1012), `Capped` draws in a row place exactly the pieces one `Capped` draw of their pieces places, so the split is a routine boundary and the spec states one draw (the gate's finding 2). The vanilla piece counts are content: TIME 5, each digit 2, 17 in all; the vectors use invented counts |
| who moves her (the elevator) | game states 20h and 21h: `$82:836A`, `$82:838B` draw the countdown and don't run main gameplay's timer step; her handler is `$E713` from the frame after she reaches the elevator. On `chain-any-0011-DF45` from cut 163, 75 R pairs at 20h/21h with the countdown begun: 74 begin under `$E713` and leave the countdown unchanged; the one under `$E695` (163 → 164, the frame she reaches it) runs it (elevator.py) |
| CountdownShown, a step outside play | the doors' timer draw `$82:E24A`, `$82:E292`, on the frames world-doors' `WhatRuns` names; the passage never runs the countdown's step. Both inputs are world-doors' `WhatRuns` outputs per step of the passage (`drawn` and `timer`); its frames of work follow the platform's readiness that world-doors reads (`the passage turn ready`, borrowed timing until T1, #1049), and in the records they are the requested cuts (R), as world-doors' `PassageTime` takes them. On a step whose `WhatRuns` runs nothing (the contents' first frame of work, `$E4A9`, which its second ends; a frame whose turn isn't ready) the game writes no sprite and the buffer keeps the last countdown (`Kept`); on the first frame of work the doors draw her and the enemies, so a countdown not drawn there is absent. The undrawn first frames: world-doors' `WhatRuns` arm "the first frame of work → the timer is drawn while it runs and the door doesn't keep the items dark" (vector `dark-timer-dark`, round/world-doors-1022 at `c1afdfd07`; its decode: `$82:E267` at game state Ah, skipped with the CRE bit). At `chain-any-0010-DF8D` 113 and `chain-any-0006-E0B5` 1,611 the CRE bit (`07B1 \| 07B3` bit 0) is set and no countdown piece is in the buffer; at the first frames of work of `chain-any-0008-E021` (101) and `chain-any-0007-E06B` (97) it is clear and all 17 are |
| she faces the screen | `$90:DCE0` (above, §Inputs) |

### Recorded cases

| Case | Row, cuts |
| --- | --- |
| R-layout-start | `chain-any-0006-E0B5` 1,586 (1'00"00 at (128, 128), game state 8) |
| R-layout-corner | `chain-any-0008-E021` 82 (0'56"89 at (220, 48)) |
| R-layout-elevator | `chain-any-0011-DF45` 165 (0'49"14 at (220, 48), game state 20h) |
| R-countdown-passage-drawn | `chain-any-0008-E021` 101 → 103 (game state Bh, R cuts 101, 102, 103) |
| R-countdown-elevator | as before (164 → 166); `moved_by = "Elevator"` added: `0A42` = `$E713` at 164 and 165 |
| R-countdown-passage-hidden | `chain-any-0010-DF8D` 112 → 113 (the passage's first frame of work, the items kept dark: no countdown piece) |
| R-countdown-passage-contents | `chain-any-0008-E021` R cuts 176 → 219 → 220: the contents' fetch (`$E4A9`), its first frame of work runs nothing (`Kept`: the buffer at 219 is byte for byte the one at 176, through 42 O records), its second ends it and draws the countdown |

A layout case's figures are the OAM buffer's pieces less the vanilla figures' own offsets: TIME's
first piece (tile 1F8h) sits at (x − 16, y − 16) of TIME's place, a digit's lower piece (1EAh + d)
at (x − 4, y) of the digit's. The twins C-R5 and C-R16 (`area-brinstar` 1, 170) begin under
`$E713` with pose 0, so they take `moved_by = "Held"` and `faces_screen = true`; C-R17 (r01 55, not
in the local cache) and C-blink-adjusted (C-R16's frame) take the same. C-death-drops'
frame begins under `$E695` (`chain-0059-A293` 584), so it takes the default, the player; it
presses no button, so its after is unchanged.

### Reference model

$TEMP/collab/interface-hud-1010-ref/: model.py holds the layout, the countdown's frame with
the elevator and the step outside play, and the switch rule; vecrun.py runs it on the vector
file against main's (vectors-main.toml).

- Vectors: 159 of 159 agree. 40 `[[countdown]]` cases (13 recorded, 27 constructed; the admission
  case refused), 14 `[[countdown_layout]]` (3 recorded, 11 constructed, five refused), and the 105
  `[[vector]]`s' controls: each vector main holds gives the same `can switch` from its new keys, or
  presses no button, with the rest unchanged; the four new ones (C-select-held, C-select-elevator,
  C-cancel-held, C-select-demo) keep their source vector's before and after. The rest of a
  `[[vector]]` step is unchanged by the amendment and not rerun here.
- Per record (oamcheck.py): on the R cuts of `chain-any-0006-E0B5` to `chain-any-0011-DF45` where
  the countdown is begun and its pieces are in the OAM buffer, the layout from the State, expanded
  with the vanilla figures, matches the buffer's 17 pieces on 961 of 961 (game states 8: 670, 9: 5,
  Bh: 211, 20h: 60, 21h: 15). The do-nothing model (the buffer as the R cut before left it) matches
  227.
- Passages (passcheck.py, the same rows, each frame of work of a passage as world-doors steps it,
  R cut to R cut, with the countdown begun, and world-doors' `WhatRuns` for the sprites and the
  countdown): Shown 211 of 211 (the first frame of work with the items lit 3, the others 208), 17
  pieces each; the first frame with the items kept dark, Absent, 2 of 2; the contents' first frame
  of work, Kept, 5 of 5 (the buffer as the frame of work before left it). A model giving `Absent`
  there fails all 5. The earlier check of this note took a frame of work as a `05B6` advance; that
  isn't world-doors' frame of work, and it never read whether the doors draw.
- Planted faults (faults.py), each caught: no refusal off the places (5 vectors), refusal only
  past the right (3), refusal on x only (2), the draw leaving out TIME (7), seven pieces a figure
  (7), nothing drawn clearing the picture (2), the sprites alone keeping the picture (3), the
  seconds' units at x + 12 (7), colour set 4 (7), the elevator not overriding the scene (2), a
  passage step running the countdown (5), a passage ignoring `drawn` (3), a demo unable to switch
  (1), the elevator letting her switch (1), the facing ignored (1).

### Harness note

- **Who moves her.** Decode from `0A42` at record N (above). The played loop's frames before the
  elevator are the player's; from the frame after she reaches the elevator the blackout's locked
  HUD passes the elevator. Game has no producer for any other handler: the
  [gaps](interface-hud.gaps.md)' "who moves her" row names that stand-in.
- **She faces the screen.** From her pose as the frame begins: samus-movement's pose as the last
  frame left it, not the pose the frame's moves leave.
- **The countdown drawn.** World-doors' `Activity::Timer` for each step of a passage. The HUD's
  picture is compared against the OAM pieces the sprite encoder draws, once E1 compares OAM.
- **Masks.** None added.

### Findings for the integrator

1. **Facing read too late.** played/hud.rs passes `pose.facing` of the pose the frame leaves
   her in; the original tests the pose as the frame begins. On a frame she turns to face the
   screen, or away from it, with item select or item cancel pressed, game decides the switch
   the other way. No recorded case is known to hit it.
2. **Passage picture kept** (withdrawn after the spec gate). `ClockPicture::passage` keeps the
   prepared picture on a step on which the doors draw nothing, as the original's buffer does
   (`Kept`). Wire both of world-doors' `WhatRuns` outputs, `drawn` and `timer`, into the step.
3. **Stand-ins with no producer** (decision 4): in the played loop `runs: true`, `turned_on:
   false`, `mother_brain_falls: false`, `collected: None`, both drops `Nothing`, and no grapple
   beam or stopped time in `muted_by`; in the locked HUD her position, stock, ammunition and map
   as the lock found them. Each stands for a scope with no producer. They are not HUD rules:
   each becomes typed `Unsupported` where the scope can reach it, or comes from its owner's State.
4. **The boss's room.** `meet_the_boss` falls back to the current room's cell when the doorway has
   no map room. The spec's boss blanks from the room she enters; the fallback is a stand-in.
5. **Colour set by OR.** exact/countdown.rs sets `piece.look.palette |= 5`; the original
   replaces each piece's palette with 5. Vanilla pieces carry 5 already, so the output matches;
   an imported figure with another palette would differ. The model's layout gives colour set 5,
   and the integrator draws the pieces in it.
6. **The mute's mapping** (`Action::Spinning` to `SpinJump`, `Action::WallJumping` to
   `WallJump`) is a one-to-one type conversion: wiring, and stays.

