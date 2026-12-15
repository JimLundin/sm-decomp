# Doors between rooms, part 1, the passage: decode notes

For the observer, the adversary, the integrator and the domain harness's decoder only.
Implementers never see this file (MODEL §5). It holds every source the spec draws on: the
original's routines, its RAM and its codes. Addresses are the bank logs'
(https://patrickjohnston.org/bank/; local copies $TEMP/collab/banklog/80.txt, `82.txt`).

## How the spec was made

Behaviour first. Every row of CI's lean record cache ($TEMP/collab/ci-cache/rows) was searched
for game states 9, Ah and Bh; 18 rows hold a passage (the recorded cases below). Each was dumped
per frame by two cdylibs over `verify::cache` ($TEMP/collab/r1-spec/dump/dump.rs and
$TEMP/collab/r1-fix/dump/dump2.rs, run through $TEMP/collab/wire-r7/run.py; output
`d-<row>.txt` and `e-<row>.txt`, local only): the cut, the game state, the door transition
function, the room, the door's direction, destination and speed, her position, previous position,
pose, movement type, animation counter, charge and speeds, the pad and the shoot binding, layers 1
and 2, the BG scrolls, the scrolling frame counter and finished flag, the palette numerator, the
256 colours and the 256 target colours, the three sound queues, the music queue (timers, start
index, music timer), sounds disabled `05F5`, the mini-map `05F7`, the NMI request flag `05B4`, the
8-bit frame counter `05B5`, the frame counter `05B6`, the lag counter `05BA`, the timer status,
the CRE bitsets, and each enemy slot's id and frame counter. They were read over time; the bank
logs were then read to pin the fade's arithmetic, the alignment's rounding, the vertical doors,
the nudge, the IRQ's commands and the music queue.

The per-frame model, $TEMP/collab/r1-fix/ref/passage.py (`step`: one frame), is run over the
dumps by ref/model3.py: from the touch's record it steps every frame, with the recorded lag
cut as the work done (below), and compares what the table lists. Its inputs from the records: the
sound queues' emptiness at the last frame of work (`0643`..`0648`), the music's readiness from the
music queue (below), the timer (`0943`), the CRE bitsets (`07B1 | 07B3` bit 0), the doorway's
arrival (`0791`, `0927`, `0929`, `092B`, `092D`), the new room's target colours (`7EC200`) during
`Brightening`, and, at the frame `Arriving` ends, the colours the loading wrote to sprite palettes
6 and 7 (`7EC1C0..7EC1FF`).

Over the 18 passages (2,893 frames, 785 frames of work):

| Compared | Model | Do-nothing |
| --- | --- | --- |
| every frame: her position, where the camera last saw her, the camera | 2,893 | 1,756 |
| every frame: her pose and speeds as the touch left them | 2,893 | 2,893 |
| every frame: a finished frame (`05B6` steps) | 2,893 | 1,815 (finished when the work ends) |
| every frame: the HUD's frame count `05B5` (1 on a restarting frame, else counting finished frames) | 2,893 | 2,750 (counting frames of work) |
| frames of work: the phase and its data | 785 | 44 |
| frames of work: the 256 colours | 756 | 355 |
| frames of work: the silence (sound 71h, library 2) queued exactly on the first | 785 | 767 |
| frames of work: sounds held (`05F5` = FFFFh) exactly while passing | 785 | 751 |
| the first frame of work: the mini-map on (`05F7` = 0) | 18 | 16 |
| the first frame of work: her sound at the door, library 1, as G6's rule picks it | 18 | 0 |
| the last frame of work: her spin's sound, library 1, as G6's rule picks it | 16 | 15 |
| frames of work the enemies don't run: no enemy's frame counter `0FA4` steps | 207 | 207 |
| frames of work the enemies run: some enemy's frame counter steps | 452 of 487 | 452 |

The phase figure no longer reads its own field: the music's readiness comes from the queue. With
the music fixed at ready the phase falls to 761 of 785, so the queue's input is the one that
holds. The 35 enemy frames are two rows whose rooms have no enemy in view (`chain-0097-ACF0`
both sides, `chain-0014-96BA` one side): the enemy framework processes only those in view (C1).
The 29 colour misses are G2's two writers. Over the ten Ceres passages alone: 1,689 of 1,689
frames, 457 of 457 phases, 445 of 457 colour frames (the 12 of row 10). The loading's writes
taken as input: 182 colours over 17 passages.

No figure above compares a field the spec no longer states. The vectors' reference model is
$TEMP/collab/doors-no-cost-lane/ref/passage.py (`step`: one frame), written from the spec's
arms; `ref/run.py VECTORS` runs every vector through it: 70 of 70 agree, every field of every
`after`. The 15 vectors below were worked by hand from the spec's rules and not from `step`.

### Vectors worked by hand

- `leaving` (Quieting, TheFades, WhatRuns): the always-lit `5EF7` and the icon `3DEF` keep their
  colour as goal, the other `7FFF` and the timer's `0210` (timer not running) go to `0000`; the
  enemies run and all is drawn; the silence and the held sounds, `AtTheDoor`; a finished
  frame, no restart.
- `fade-half` (Fading): `1A6B` toward `0000` at `t` 7, `d` 12, divisor 6: red 11:
  `⌊(2816 − ⌊2816 / 6⌋) / 256⌋` = 9; green 19: `⌊(4864 − 810) / 256⌋` = 15; blue 6:
  `⌊(1536 − 256) / 256⌋` = 5, so `15E9`. `0421` toward `7FFF`: each channel 1 to
  `⌊(256 + ⌊30 × 256 / 6⌋) / 256⌋` = 6, so `18C6`.
- `bright-step` (Fading): `2108` toward `7FFF` at `t` 5, divisor 8: each channel 8 to
  `⌊(2048 + 736) / 256⌋` = 10, `294A`; `00A0` toward `03E0`: green 5 to `⌊(1280 + 832) / 256⌋` =
  8, `0100`.
- `square-down` (Squaring): y `0280`, `mod 256` = 128: y + 1, `0281`.
- `set-off-right` (SettingOff, Sliding, Carrying): the arrival's x `0100` less 256 is `0000`, the
  step makes it `0004`; her x `00EC.0000` + `0.C800` = `00EC.C800`; seen `00EC`; slide 1.
- `place-right` (WhereSheLands, Arriving): x `0004` + `EC` = `00F0`, y `0000` + `94` = `0094`,
  subpixels kept; the slide doesn't step on the placing frame; `n` 1.
- `slide-down` (Sliding, Carrying, FinishedFrames): y `0240.8000` + `1.8000` = `0242.0000`, the
  view `0250` + 4 = `0254`; a finished frame and a restart, the work done not read.
- `slide-adjusted-down-end` (Sliding, F5): with 41 frames, frame 41: she `0280.8000` +
  `1.8000` = `0282.0000`; the view `02BC` + 4 = `02C0`, then onto the arrival `0300`; she lands,
  `Landing(0)`.
- `land-left`: `01E6` & ~7 = `01E0`. `clear-left`: `01E3`, `mod 256` = 227: `01E0` − 8 = `01D8`.
- `forced-wait` (FinishedFrames, Landing): music not ready, work not done:
  `Music { started: false }` stays, a finished frame, a restart.
- `slide-adjusted-up-end` (Sliding): step 8, 41 frames, frame 41: she `0072.4000` −
  `1.8000` = `0070.C000`; the view `0040` − 8 = `0038`, 24 short, then onto the arrival `0020`;
  `Landing(0)`.
- `slide-adjusted-left-end` (Sliding, Carrying): 32 frames at `1.0000`, frame 32: she
  `0108.9800` − `1.0000` = `0107.9800`; the view `000C` − 4 = `0008`, 8 short, then onto the
  arrival `0000`; `Landing(0)`.
- `carry-adjusted-up` (Carrying, Sliding): she `0084.4000` − `2.4000` = `0082.0000`; the
  view `0080` − 8 = `0078`; slide 21.
- `bright-steps-adjusted-end` (Fading): `d` 6, `t` 8 = `d` + 2: play goes on, sounds let
  through, `SpinAgain`.

### Mutants

Each a one-line change to the per-frame model's passage.py (`MUTANT`), run over the 70
vectors by `vecrun2.py TOML NAME...`; every one dies, on a field the vectors still hold. The first
six hard-code a Parameter value on one way or one fade only:

| Mutant | Killed by |
| --- | --- |
| the step fixed at 4 on the vertical axis only | `carry-adjusted-up` |
| the length up fixed at 57 | `slide-adjusted-up-end` |
| the length left fixed at 64 | `slide-adjusted-left-end` |
| the speed up fixed at 1.8000 | `carry-adjusted-up` |
| the speed left fixed at 0.C800 | `slide-adjusted-left-end` |
| `d` fixed at 12 in `Brightening` only | `bright-steps-adjusted-end` |
| slide length across fixed at 64 | `slide-adjusted-end`, `slide-adjusted-left-end` |
| slide length up/down fixed at 57 | `slide-adjusted-down-end`, `slide-adjusted-up-end` |
| speed up/down fixed at 1.8000 | `carry-adjusted-down`, `carry-adjusted-up` |
| no snap at the slide's end | `slide-up-end`, `slide-adjusted-end`, `slide-adjusted-down-end`, `slide-adjusted-up-end`, `slide-adjusted-left-end`, `loading-done` |
| no forced finished frames | `work-pending-slide`, `slide-right`, `forced-wait` |
| slide step fixed at 4 | `slide-adjusted`, `carry-adjusted-up` |
| `d` fixed at 12 | `bright-steps-adjusted-end`, `steps-adjusted`, `steps-adjusted-last`, `steps-adjusted-end` |
| speed across fixed at 0.C800 | `slide-adjusted-left-end`, `carry-adjusted` |
| the down slide's frame 0 moves | `set-off-down`, `slide-down-first` |
| placing drops her subpixel | `place-right`, `place-left`, `place-pending` |
| the timer's colours kept whether it runs or not | `leaving` |
| the sounds' wait ignored | `silence-waits` |
| the music's wait ignored | `music-waits` |
| squaring rounds 128 up | `square-down` |
| `Up` sets off 256, not 255 | `set-off-up` |
| `Up` without the 32 px | `set-off-up` |
| seen written at the landing | `land-right`, `land-left` |
| the bottom row stepped up too | `clear-bottom` |

## State (the RAM mapping)

| Spec | RAM | Notes |
| --- | --- | --- |
| the phase | game state `0998` (9, Ah, Bh), then the door transition function `099C` (below) | |
| `t` | palette change numerator `7EC400` | the denominator `7EC402` = Ch is `d` |
| the arrival: way | door direction `0791` & 3: 0 `Right`, 1 `Left`, 2 `Down`, 3 `Up` | bit 2 spawns the closing cap (W2's, `$82:E8EB`); stale until taken |
| the arrival: view | `0927`, `0929` (door destination, `[door + 6]`, `[door + 7]` × 100h, `$82:DE12`) | `0929` += 20h for `Up` at `$80:ADEB` |
| the arrival: speed | `092D`.`092B` (`[door + 8]` / 100h; negative: C8h or 180h by the direction) | the doorway's "distance to spawn" |
| the slide's frames | door transition frame counter `0925` | finished flag `0931` bit 15 |
| the door: its doorway | door pointer `078D` (the door list's entry, a pointer into bank `$83`), with the door BTS `078F`; the importer's `DoorwayId` for that entry | set in the frame of the touch, held to the end of the passage; the room's loading reads it at the passage's `load` |
| the door: items kept dark | `(07B3 \| 07B1) & 1` (the CRE bitsets: the destination's and the room she leaves, `$82:DDF1`) | the spec takes it at the touch; the original combines the two at the passage's start, which no cut between can tell apart |

**Phases from `099C`** (the record at a frame of work holds the function the next frame of work
runs, which is the phase the spec names): `Quieting { asked: false }` game state 9 or Ah (`$E169`,
`$E17D`, `$E1B7`); `Quieting { asked: true }` `$E29E`; `Darkening` `$E2DB`; `Squaring` `$E2F7`
(arrival not taken) and `$E310`; `BeforeTheSlide(n)`, `n` the frames of work since the squaring
ended: `$E353`, `$E36E`, `$E38E`; `Arriving` `$E3C0` (`n` 0) and `$E4A9` with `0931`
bit 15 clear (`n` 1 or 2: a record can't tell the contents fetched from the contents
being fetched, so the harness compares the two as one); `Landing(n)`, `n` the frames of work
since the slide ended: `$E4A9` with `0931` bit 15 set (its NMI wait at `$82:E540` passed: the
snap follows), then `$E659`; `Music { started: false }` `$E664`, `{ started: true }` `$E6A2`;
`Brightening` `$E737`; play is game state 8. `placed` is the model's own: she is placed
at the start of `$E3C0` (`$82:E3C5`..`$82:E3E2`), on the frame after `$E38E`'s. Check `0931` only
with `$E4A9`: at `$E3C0`'s record it still holds the last slide's bit. `$E675` is unused.

**Outputs:** her position `0AF6`.`0AF8`, `0AFA`.`0AFC`; where the camera last saw her `0B10`,
`0B14` (pixel words only); the camera `0911`, `0915` (pixel words; `090F`, `0913` untouched);
layer 2 `0917`, `0919`; the colours `7EC000..7EC1FF`, the target colours `7EC200..7EC3FF`;
the mini-map `05F7` = 0; sounds disabled `05F5` = FFFFh, enabled 0 (`$82:E757`); the silence:
sound 71h, library 2 (`$82:E26F`); her sounds: `$84:8250` (Samus command 1Dh, `$90:F471`) at
`$82:E26B` and `$84:8270` (Samus command 1Ch, `$90:F41E`) in `$E737`'s last step; finished
frames: `05B6` steps, `05B5` the HUD's count; the slide's screen: `$212C` = 11h or 10h
(`$80:9781`/`$80:977D`, `$80:97EA`/`$80:97E6`).

## Inputs

| Spec | RAM | Notes |
| --- | --- | --- |
| the cells she reached | samus-movement's `TouchedCells` (its decode notes): the blocks her moves and looks check, in order | each check of a door block runs `$94:938B` (across) or `$94:93CE` (down and up) |
| the room's door cells | level data `7F:0002` (block type 9, a door) and its BTS `7F:6402`; the door list at `[07B5]` in bank `$8F`, entry `BTS & 7Fh`; an entry whose destination room header is `$8000` or more is a door to that doorway, one below is `Nowhere` (an elevator's) | the importer's `data::assets::world::Door::{To, Nowhere}` by `data::level::DoorBlock::place` |
| the room she is in keeps the items dark | the room's CRE bitset bit 0 (`07B3` before the passage) | the importer's `ItemLighting::Dark` |
| the sounds sent | `0643`..`0648`: each of the three queues' next index − start index, `& Fh`, is 0 | `$82:E2B0` |
| the music's reply: whether a request waits | the music queue at the record before the frame of work, after one step of `$80:8F0C` (run by the HDMA object handler `$88:84B9` at the main loop's start, `$82:894B`): if the music timer `063F` is 1, the entry at the start index `063B` leaves; ready when every timer `0629`..`0637` is then 0 (`$80:8EF4`) | 41 of 41 waiting frames of work |
| the music's reply: the current set and track | `07F3` (the music data index, written when a set's entry leaves the queue, `$80:8F65`) and `07F5` (the track, written when a track's entry leaves, `$80:8F21`, its value `& 7Fh`, 0 silence) | |
| the room's music | the state header's music data index `07CB` (0: none) and track `07C9` (0: none; `80h`: silence), loaded with the room at `$82:DEF2` | world-room-loader's decode note |

**The room's music (`ArrivingMusic`, #1451).** `$82:E4A9`, `Arriving`'s second frame of work, calls
`$82:E071`: in no demo, `07CB` not 0 and not `07F3` → `$80:8FC1` with 0 (silence) and then `07CB |
FF00h` (the set), each queued with timer 8 and dropped when seven wait (`Usual`). `$82:E664`, `Music
{ started: false }`, returns while `$80:8EF4` finds an entry queued; on the frame it finds none it
moves on to `$E6A2` and calls `$82:E0D5`: in no demo, `07C9` not 0, and `(07CB, 07C9)` not `(07F3,
07F5)` → `$80:8FF7` with `07C9` and `Y` = 6, which it raises to 8 and never drops (`After(8)`). The
compare is of the raw bytes: a room's set 0 (none) never equals a loaded set, so a track with no set
is always queued; and `07F5` holds at most `7Fh`, so a room's `80h` (silence, `$80:8F1F` masking it
to 0) is always queued. The 17 cached passages agree: Ridley's room (`chain-any-0005-E06B`, `07CB` =
`24h` against `07F3` = `2Dh`) gains entries 0 and `FF24h`, timers 8, at the record after `$E4A9`
runs (179), then Ridley's own silence (`$A6`'s placing, 184), and the track `80h`, timer 8, at
`$E6A2` (279); `chain-0014-96BA`, `area-norfair` (track 5) and `chain-0097-ACF0` (track 3), each
with set 0, gain their track at `$E6A2`; `chain-0224-D0B9` (`1Bh`/6, playing) and the twelve naming
neither gain nothing. Script: music.py in $TEMP/collab/doors-obs-1451/ (local only). The placement
music witness reads readiness and contents progress independently of the native queue. It
compares the passage's ordered music changes with the queue writes, including after restoring
from the room-set cut. The vectors check request delays. The reply's waiting is read from the
records.
| the doorway's room keeps the items dark | the destination room's CRE bitset bit 0, which `$82:DDF1` loads to `07B3` | read with the room she leaves by `$82:E221`, `$80:9773`, `$80:97DC` (the door's items kept dark, above) |
| the timer | `0943` ≠ 0 | |
| the passage turn ready | the completed darkening turn can precede the requested cut | T1 timing; see Ceres return below |
| frame publication | the record's cut is `Requested` outside the forced slide interval | the borrowed lag cut |

**Borrowed timing (MODEL §1 decision 35).** The older witnesses use `Requested`
for both facts outside `Arriving`'s own wait. The Ceres return evidence below
distinguishes their timing. The slide's wait
(`$82:E526`) is the passage's, so the contents' fetch (`$E4A9` up to `$82:E524`) has no cut of its
own: every NMI through it is a lag NMI, and the records bound it by the slide's end only (the
played run takes it done on its first frame). The forced finished frames (`FinishedFrames`) are
the IRQ's door commands', not the lag cut's. The frames of work a T1 would later time are each
function's call: the fades `$E2DB` and `$E737` (with the enemies' run inside), the room's
building `$E36E` (the room and state headers `$82:DE6F`, `$82:DEF2`, the effects `$88:82C1`, the
level, scrolls and CRE `$82:EA73`), the tiles' fetch `$E3C0` after the placing (the tileset's
decompression and VRAM uploads), and every other function, one frame on record. The spec names
none of these as a report: no reader of the passage reads one before T1.

### Ceres return, ready fade work before a finished frame

On `chain-any-0006-E0B5`, cut 1610 (movie 11,772) touches the return door.
Seed the quieting state there and carry the turn inputs through the fade.
The requested cut at 1614 reaches `Darkening(1)` and counts the frame.
Five later darkening turns advance `7EC400` while the NMI is an overrun.

| Fade turn ready (overrun) | Numerator after work | Frame publication (requested) |
| --- | --- | --- |
| 1617 | 2 | 1618 |
| 1621 | 3 | 1622 |
| 1625 | 4 | 1626 |
| 1629 | 5 | 1630 |
| 1633 | 6 | 1634 |

On the five early-ready cuts both the global counter `05B6` and HUD counter
`05B5` hold. The next requested cut counts once and leaves the numerator
unchanged. The outgoing door, room, Samus and countdown fields hold on this
interval. Darkening reads the carried palette and the fixed goal. The complete
fade palette is ready on each early-ready cut. Physical CGRAM retains the last
published palette until the following requested cut.

In bank 82, `$E2DB` calls the palette fade before the actor work starting at
`$E2E0`. The palette interpolation can be interrupted inside bank 82's fade
helper. On the early-ready overruns the interrupted code has left that helper
and entered downstream actor, drawing or audio work. The actor turn counter
`0FA4` has advanced on those cuts and holds at the following request.
The scoped readiness source reads the interrupted program site and carries whether
it has already received readiness for the work awaiting publication. A requested
cut completes the turn only when no earlier cut reached its ready boundary. Keep
the timing classification tied to checked sites in the selected interval. Do not
classify a general overrun by its bank alone. The cut kind supplies publication.
Phase, actor count, palette and both counters stay on the comparison side.

The 24-cut witness from 1610 to 1634 compares the phase and counters with one
origin. Delaying phase to publication first differs at 1617 on `doors.phase`.
Counting when the phase advances first differs at 1617 on `finished-frames`.
The three constructed cases use invented colours for pending, ready-only and
publish-only cuts. Run them in sequence too. The publish-only cut must read the
phase and prepared colours carried from the ready-only cut. Intermediate writes to the palette buffer while the
interpolation runs belong to T1. Compare the complete prepared buffer on ready
cuts and physical CGRAM on every cut. B8 owns the return-side glow actor
independently of D1.

**The HUD's colour groups** (`TheFades`; the importer's, by palette index; `7EC000 + 2 ×
index`): always lit 9, 10 (BG3 palette 2 colours 1, 2), 13, 14 (palette 3 colours 1, 2), 17 to 19
(palette 4 colours 1 to 3), 29 (palette 7 colour 1); icons 20 to 23 (palette 5), 28 (palette 7
colour 0); timer 209, 210, 212, 221 (sprite palette 5 colours 1, 2, 4, 13); visor 196 (sprite
palette 4 colour 4).

## Sources per entry

| Entry | Sources |
| --- | --- |
| TheTouch | `$94:938B`, `$94:93CE` (a door block's reactions, across and down or up: the door list's entry by `BTS & 7Fh`; a destination of `$8000` or more sets `078D` and game state 9 and answers no collision; one below answers the solid block's `$94:8F49`/`$94:8F82`, the elevator's `$94:9400` when she stands still); the same reactions run for the near-wall test (`$94:967F`) and the pose change's looks (`$94:96AB`, `$94:96E3`), whose collision direction Fh disables only the special blocks' starts; `$82:E169` (game state 9), `$82:E17D` (returns carry set for a door, so `$82:E1B7`, game state Ah, runs the same frame); `$82:DDF1` (the CRE bitsets); the records |
| LastDoorWins | `$94:938B`, `$94:93CE`: each door reached writes `078D` again, and nothing reads it before the frame ends; the checks' order is `$94:9543` (top row first), `$94:959E` and `$94:95F5` (left to right or right to left by the frame counter's parity), which samus-movement's `TouchedCells` reports |
| PassageTime | `$82:E169`, `$82:E1B7`, `$82:E288` and each function's `STA $099C`; `$82:E526` (the busy-wait), `$82:E540` (its NMI wait); the records' cuts |
| FinishedFrames | the IRQ's door commands: horizontal 16h/18h/1Ah (`$80:97C1`, `$80:97DA`, `$80:980A`, which sets `05B4` = 1 and `05B5` = 0 at `$80:9823`), vertical 10h/12h/14h (`$80:9758`, `$80:9771`, `$80:97A9`, `$80:97BA`); set at `$82:E3EB`..`$82:E400` (placing, after `$82:DF69` waits for vblank's end, so the first is the frame after the placing's) and `$82:E492`, restored to gameplay at `$82:E706` (`$E6A2`); the NMI's finished branch `$80:95E5`..`$80:95F4` |
| Quieting | `$82:E1B7` (`05F7`, `$84:8250`, sound 71h, `05F5`), `$82:E29E` |
| TheFades | `$82:E1E1`..`$82:E267` (the target colours; the HUD's groups `$82:E1F1`..`$82:E264`), `$82:E2DB`, `$82:E737`, `$84:8270` (her spin's sound), `$82:E757` (sounds enabled) |
| Fading | `$82:D961`, `$82:DA02`, `$82:DA4A`, `$82:DAA6` (the quotient through `$4204`/`$4206`/`$4214`) |
| Squaring | `$82:E2F7` (the arrival, `$82:DE12`; the line effects end, `$88:82AC`), `$82:E310`, `$80:A3AB` (layer 2 and the BG scrolls each frame of it) |
| Building | `$82:E353` (the top row drawn for `Up`, `$80:AD1D` → `$80:AF89`, the encoder's), `$82:E36E` (the call, the passage's `load`; the original builds the rest of the room at `$E3C0` and `$E4A9`, LEGACY's "a passage's room whole on one frame") |
| SettingOff | `$82:E38E`, `$80:AD30`..`$80:AE07` |
| Sliding | `$80:AE4E`..`$80:B031`, run from the IRQ's begin-HUD commands (`$80:979B`, `$80:97FC`) |
| Carrying | `$82:DE12` (the speed), `$80:AE82`, `$80:AEC6`, `$80:AF49`, `$80:AFCB` |
| Arriving | `$82:E3C0` (placing, `n` 0), `$82:E4A9`..`$82:E524` (`n` 1, the track queued; the original's contents: `$82:E4AA`..`$82:E4E0` and the library background), `$82:E526` (the wait), `$82:E52B` (the visor), `$82:E53C` (the PLM handler) |
| WhereSheLands | `$82:E3C5`..`$82:E3E2` (placing), `$82:E547`..`$82:E55F` (the snap), `$82:E6A2`..`$82:E6E8` (stepping clear; the bottom row's branch is unfinished: `CMP #$00E0` falls through) |
| Landing | `$82:E540`..`$82:E564`, `$82:E659` (`$87:8064`), `$82:E664` (`$80:8EF4`, `$82:E0D5`), `$82:E6A2` (`$90:F084`, the liquid) |
| SheKeepsHerMotion | the records (nothing in the passage writes her pose or speeds) |
| WhatRuns | `$A0:8EB6`/`$A0:8FD4`/`$A0:884D` in `$82:E1CA`, `$82:E29E`, `$82:E2E0` (not on the finishing call), `$82:E737` (with `$86:8104`, `$87:8064`); `$87:8064` in `$82:E659`; `$84:85B4` at `$82:E53C`; the timer drawn `$82:E292` after every function while `0943` ≠ 0 (so not after `$E4A9`'s first frame of work, which the routine's second ends) and `$82:E267` at game state Ah, skipped with the CRE bit |

## Findings behind the spec's choices

- **The phases are the player's**: the 15 functions are regrouped into eight phases, each
  delay counted from something a player sees (the view squared, the slide's end, the track's
  start), whose counts hold every function's frame of work, so every record and vector holds;
  the function that reads the doorway is `Squaring`'s first frame of work.
- **The fade's first step changes nothing**: `$82:DAA6` returns the current colour for a
  numerator of 0. So both fades spend a frame of work before anything moves; the records show it.
- **The slide runs in the IRQ**, not in the frames of work: the records step layer 1 by 4 every
  frame, overrun frames included. Its first step is in `SettingOff`'s frame of work; the IRQ
  command is set in the placing routine after `$82:DF69` waits for vblank's end, so the next
  step is two frames after `SettingOff`'s (rows 1 to 10: `0925` = 2 at `SettingOff` + 2). For a
  door up, the horizontal chain (16h) runs until the end of the placing (`$82:E49D`): still one
  step a frame.
- **The same IRQ commands finish every frame** from that step to `$E6A2`: they set the NMI
  request flag and zero the 8-bit counter, so the NMI uploads, reads the pad and counts every
  frame (2,893 of 2,893 frames; `05B5` is 1 after each).
- **Placing shows on an overrun frame**: the routine writes her position at its start, before
  the decompressions, so the record one frame after `SettingOff` holds her placed even when its
  cut is `Overrun`.
- **Where the camera last saw her** is `0B10`/`0B14`, which the placing and every slide step write;
  the snap and the nudge write only `0AF6`/`0AFA`.
- **The camera's subpixels** `090F`, `0913` are never written by the passage.
- **Kept colours**: the CRE test guards both the icon colours and the timer's (`BNE $E26B` skips
  both, and the timer's drawing); `chain-any-0006-E0B5` has the timer running and the bit set,
  and its timer colours fade.
- **Leaving also clears the save station's used flag** `1E75` (`$82:E1C7`): P2's.
- **`PassageTime` and `FinishedFrames` are behaviour, not cost bookkeeping.** Each decides
  State or output bytes at an NMI cut. `PassageTime`'s course is the phase at every cut, and with
  it the colours, the camera and her position: the model holds it on 785 of 785 frames of work
  against the do-nothing model's 44, with the work done read only as the borrowed lag cut (the
  played run reads it per cut, `finished(current)`). `FinishedFrames` is the frame counter
  `05B6` stepping and the HUD's count `05B5` at each cut: 2,893 of 2,893 frames each, against
  1,815 and 2,750; its forced frames come from the IRQ's door commands, so they differ from the
  lag cut on every overrun frame of the slide, the landing and the music's wait. A cost event
  naming which function's work a frame of work is would serve only a T1 that times it; no reader
  of the passage reads one, so the spec states none.

- **The door she reaches last wins** (`LastDoorWins`). A door block's reaction writes the door
  pointer `078D` on every door to a doorway it meets and answers no collision, so the frame's
  checks go on, and a later door overwrites an earlier one. Game today takes the first door in
  the room's list, by cell, whose cell she reached (`passage.rs`, `touched`); the two agree on
  every recorded touch, since each reaches one door's column, and differ when one frame reaches
  doors to two doorways.
- **Items dark, taken at the touch** (root, 2026-11-28). The original combines the two rooms'
  CRE bits (`$82:DDF1`, `07B3 | 07B1`) on the passage's first frame of work, the frame after the
  touch; the spec takes the door's items kept dark at the touch. No cut between the two can tell
  them apart: the room she is in and the doorway's room are the same on both frames, nothing
  reads the flag before the first frame of work (its first reader, `TheFades`' dark colours, is
  that frame's), and the touch's own frame is play, whose outputs don't read it.
- **Looks reach doors.** The near-wall test and pose fit's looks run the same door reactions; the
  collision direction Fh they set reaches only the special blocks' starts. So a look into a door
  to a doorway starts a passage, as a move's touch does.
- **The 18 recorded touches.** The observer's notes script touches.py (in
  $TEMP/collab/world-doors-1022-notes) finds every frame where game state goes from 8 to 9 over
  the cached rows and lists the door blocks her box touches or borders: 18 touches, each beside
  one door's column of four cells, all with one BTS, the BTS `078F` took. The model's door is the
  record's on 18 of 18; a do-nothing model, which starts no passage, on 0.

## The harness (for the integrator)

- **Rows:** every cached row with game state 9: the eleven Ceres chain rows but the last, and
  `area-maridia`, `area-norfair`, `boss-kraid-defeated` (ends in `BeforeTheSlide(1)`),
  `samus-input-poses`, `chain-0014-96BA`, `chain-0097-ACF0` (ends in `Brightening`),
  `chain-0106-AD5E`, `chain-0224-D0B9`.
- **The old code this round replaces.** Game's list of the room's doors to rooms, built with the
  room (`crates/game/src/production/room_loading.rs`, `doorways`); its choice of the touched door
  (`crates/game/src/production/played/passage.rs`, `touched`), which takes the first door in the
  room's order of cells (the game bug of the findings above); the door it holds from the touch
  until play goes on (`passage.rs`, `State::doorway`); and its OR of the two rooms' dark flags
  (`Doorway::items_dark`).
- **The door cells as the room's cells stand.** Pass the model the door cells of the room's
  level as it stands on the frame, not as its content first gave them: the original reads the
  level data `7F:0002` at each check, so a cell a room's setup has sealed (world-shaft-entry's
  `ShaftDoorSeals`, the Ceres haze room's door) or a cap has replaced (W2) is no door. Game does
  this today by dropping the sealed cells from its list when the contents are fetched
  (`passage.rs` `load`, `room.doorways.retain(|door| door.cell != at)` over `shaft_entry::fetch`'s
  closed cells); with `doorways` gone, derive the door cells from the current cells instead.
- **Stand-ins.** A stand-in reached (block types 5 and Dh) is followed to the cell it stands for
  (`$94:9411`, `$94:9447` move `0DC4`), and a door there runs its reaction with that door's BTS.
  samus-movement reports such a reach as the cell stood for, so the model's lookup takes it. No
  stand-in in the 41 rooms the cached rows enter names a door (the spec gate's count).
- **The door into another area** stays refused: until its piece exists, the integrator keeps
  game's typed refusal (`Fault::NewArea`, made a typed Unsupported) for a held door whose
  doorway's room is in another area. Game reads the held door's map room (the HUD's) when play
  goes on, before the model lets the door go; that read stays wiring.
- **Decoded at the touch:** her position, the camera, `0B10`/`0B14`, the colours and targets.
  The door she goes through is compared from the frame after the touch to the passage's end: its
  doorway against `078D` (the importer's doorway for that door entry), its items kept dark
  against `(07B3 | 07B1) & 1` once `$82:DDF1` has run. The touch's frame itself takes, as inputs,
  the cells samus-movement's model reports she reached, the importer's door cells for the room
  and the room's own item lighting.
  The phase is decoded from `0998`/`099C` (State).
- **Inputs per frame:** as ref/model3.py reads them (above): the music's readiness from the
  queue, never from the phase compared; the doorway's arrival from the importer's `Doorway`
  record for the touched door (the World records), which must equal `0791`/`0927`/`0929`/`092B`
  once taken.
- **Compared against the records** (each checked by model3.py): every frame, her position,
  `0B10`/`0B14`, the camera, a finished frame (`05B6` steps) and the frame count (`05B5`); every
  frame of work, the phase and its data, `t`, `7EC000..7EC1FF`, the silence (library 2's queue),
  sounds held (`05F5`), the mini-map (`05F7`), the enemies' runs (each slot's `0FA4`: none steps
  when they don't run), and the library-1 sound at the first and last frames of work as G6's rule
  picks it (samus-appearance's, until its spec owns it).
- **Not comparable on records, vectors only:** the room's calls (R2's effects are compared in
  R2), the animated tiles' and the projectiles' runs, what is drawn and the timer's drawing (OAM is not in the lean records), and the slide's screen
  (`$212C` is not recorded).
- **Masked, with their writer:** colours 113 to 115 in `boss-kraid-defeated` (Kraid's corpse, at
  each enemy run); colours 41 to 46 in `chain-any-0010-DF8D` from its first `Brightening` frame of
  work (the Ceres door's elevator beacon, `$A6:F850` → `$A6:F86B`, written while the numerator
  `7EC400` is 0); colours the loading writes (sprite palettes 6 and 7, `$A0:8A1E`) are inputs on
  every `Arriving` frame, taken from the next record; the frame they change counts as unverified. Layer 2 and the BG scrolls are the backgrounds' and E2's.
- **Inject only the named writer's colours** on the `Arriving` frames: sprite palettes 6 and
  7, colours 224 to 255, not every colour that differs, so a fade error on that frame still shows
  (the model does so: 756 of 785 either way).

## The harness cases

Real content no vector may carry, loaded by the importer in the integrator's harness:

| Case | Row:frame | What | Checks |
| --- | --- | --- | --- |
| H1 | every passage, its first `Squaring` frame of work | the doorway's arrival from the World records | Squaring, SettingOff |
| H2 | every passage, its `Brightening` frames | the new room's colours as the room's loading set them | Brightening |
| H3 | every passage, its first frame of work | the HUD's colour groups and the rooms' CRE flags | TheFades |
| H4 | every frame of every passage | her pose, speeds and momentum | SheKeepsHerMotion |

**Recorded cases** behind the vectors (positions and colours moved to invented ones):

| Case | Row: touch frame | Way | Vectors |
| --- | --- | --- | --- |
| R1 | `chain-any-0001-DF45`: 250 | Right | touch, leaving, dark-items |
| R2 | `chain-any-0002-DF8D`: 120 | Right | dark-step, dark-last, dark-end, work-pending |
| R3 | `chain-any-0003-DFD7`: 182 | Right | set-off-right, place-right, place-pending, slide-right, slide-end, loading-done, land-right, clear-none, work-pending-slide |
| R4 | `chain-any-0004-E021`: 102 | Right | silence-sent, reading |
| R5 | `chain-any-0005-E06B`: 94 | Right | music-waits, music-ready, forced-wait |
| R6 | `chain-any-0006-E0B5`: 1610 | Left | dark-timer-dark |
| R7 | `chain-any-0007-E06B`: 96 | Left | bright-step, bright-end, bright-pending |
| R8 | `chain-any-0008-E021`: 100 | Left | silence-waits |
| R9 | `chain-any-0009-DFD7`: 169 | Left | settle |
| R10 | `chain-any-0010-DF8D`: 112 | Left | set-off-left, place-left, slide-left, land-left, clear-left |
| R11 | `area-maridia`: 23 | Left | loading-waits |
| R12 | `area-norfair`: 120 | Right | square-done |
| R13 | `boss-kraid-defeated`: 1090 | Right | building |
| R14 | `samus-input-poses`: 251 | Left | dark-first, bright-first |
| R15 | `chain-0014-96BA`: 222 | Right | prepare |
| R16 | `chain-0097-ACF0`: 663 | Right | square-up (14 frames of squaring) |
| R17 | `chain-0106-AD5E`: 482 | Left | square-down |
| R18 | `chain-0224-D0B9`: 201 | Right | touch-passing |
| R19 | `chain-any-0006-E0B5`: 1610 | Left | touch-recorded-left (her body over rows 7 to 9 of the door's 6 to 9) |
| R20 | `chain-any-0002-DF8D`: 120 | Right | touch-recorded-right (rows 7 to 9 of 6 to 9) |
| R21 | `area-maridia`: 23 | Left | touch-recorded-left-low (rows 23 to 25 of 22 to 25) |
| R22 | `chain-0097-ACF0`: 663 | Right | touch-recorded-morphed (her body 12 px half-high, rows 23 and 24 of 22 to 25) |

### Authored door contact

The [world-blocks authored cases](world-blocks.decode.md#authored-placement-and-original-room-marks)
supply active cells and their doorway. The three `touch-authored-active` cases reach the cells
one at a time. Each holds the same destination for the next frame. `touch-authored-sealed`
starts with the other two cells still active. Reaching only the middle cell leaves play active.
These are constructed passage inputs. The production check starts with the authored footprint,
reaches the door through movement, and follows the redirected doorway through arrival. It
compares the arrival direction independently of the direction of contact in the source room.

## Authored doorway position

The constructed position is observed on the first cut beginning in `Arriving` with
`placed` false, immediately after the cut entering that phase. Read Samus's world
position and previous seen pixel parts independently of the camera. A ready turn fetches
tiles on this cut. A pending turn still places her. The next cut resumes ordinary carry.

`C-door-wide` observes door 41 place Samus at (48, 128) px and door 73 place her at
(112, 208) px, after taking their leftward and upward exits respectively. Read through
the ordinary passage and movement owners. The camera follows its separate arrival.
After restoring the sealed source room, reach a remaining live cell and compare the cut.
A checkpoint taken immediately before placement resumes with the same selected
arrival and places her once. A checkpoint after placement resumes the ordinary carry.
The scoped upward case uses (112, 209) px. The production `C-door-wide` case uses (112, 208) px.

Vanilla has no authored position. In the cached `chain-any-0003-DFD7` run placement
appears at cut 237, the overrun after set-off cut 236. In `chain-any-0010-DF8D` it
appears at cut 171, the overrun after set-off cut 170. Compare both axes and both
fractions against camera pixel plus old local pixel, and the separate seen pixel parts.
