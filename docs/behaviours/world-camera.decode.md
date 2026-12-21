# The camera following Samus: decode notes

For the observer, the adversary and the domain harness's decoder only. Implementers never see this
file (MODEL §5). It holds every source the spec draws on: the original's routines, its RAM and its
codes. Addresses are the bank logs' (`$TEMP/banklogs/bank_*.txt`,
https://patrickjohnston.org/bank/).

## How the spec was made

Behaviour first: the 32 rows cached in $TEMP/collab/more-caches/cache were dumped per frame by
$TEMP/collab/camera-spec/dump (a cdylib over `oracle_record`, run by dumprun.py; output in
$TEMP/collab/camera-spec/out) and read over time. The bank logs were then read only to name the
cases and pin the arithmetic. An observer's reference model, model.py in the same directory, runs
each frame from record N to record N+1 by the original's rules. Over the 14,890 frames that ran
one frame of gameplay in one room (game state 8 at both, `05B6` advanced by one, the same room
`079B`, no slow grapple scrolling `0CF8` and no scrolling-finished hook `07E9`), it matches the
camera's position (`0911`.`090F`, `0915`.`0913`) on 14,704. A null model (the camera doesn't move)
matches 6,271 of them. The 186 it misses are frames where another routine moved the point the
camera measures from (`0B10`-`0B16`) after record N and before the scroll: 113 are pose changes
(the transitions of bank `$91` that set `0B14`, the placements samus-movement reports as
`placed`), 69 are the shinespark's clamp (`$90:D1D6`..`$90:D1FE` and `$90:D2A3`..`$90:D2B9`,
previous position within 15 px across and 14 px down), and the rest the grapple (`$9B:BB25`..,
the ±12 px clamp) and the Landing Site's gunship (`$A2:A925`). With the y the camera saw taken as her y at the scroll, the
113 pose changes match too. Over the 44-row cache (the 12 rows added since: the bosses, the
items, the event and four chain rows; `camdump3` on $TEMP/collab/scenes/cache, then
$TEMP/collab/camera-r4/model.py and pfpose.py), it matches 20,289 of 20,558 frames, the null
model 8,361. The 12 new rows add 5,668 frames, 5,585 matched: 81 of the 83 misses are pose changes
that match with the seen y taken as her y at the scroll, and 2 are in boss-kraid-defeated
(records 806 and 850, movement types 0Ah and 3, the camera's x subpixel only, its pixels matching):
Kraid's body collision moved where the camera saw her on both, and the harness masks the 2 frames
it fires on, by the push back's extra displacement it leaves (below); frame 672, where Kraid's arm's
touch calls the same push back, stays compared and matches.

gen.py picks the recorded vectors (at most two per outcome, from different rows, from frames
the model matches, with `0B10`-`0B16` at N+1 equal to her position `0AF6`-`0AFC`, outside movement
types 16h, 1Ah and 1Bh: grapple, grabbed by Draygon, shinespark; the one it picked from
samus-square-slope-reserve was dropped, its row name being a lexicon match), cons.py writes the
constructed ones (the results come from the same model) and vecrun.py runs every vector of
`scenarios/vectors/world-camera.toml` through it: 80 of 80 agree ($TEMP/collab/camera-r4/vecrun.py
reads `placed`, adversary 53's O3; camera round 3, adversary 49's O1:
`below` is one run continuing the room's screens, as the table is, and
$TEMP/collab/camera-r3/vecrun.py appends it to the room's screens unpadded, a screen past its
end read as `Closed`; round 2's version padded each below row to `w`, which let a short row stand
before another, a table the game can't hold; round 3 adds adversary 42's D1, D2, D6 and D7 and
C-push-carries-move, and round 4 adversary 43's D8, C-settle-up-from-below-short, each worked by
hand from the bank log as well: for D8, `$80:A74B` reads `0933` from row 2, below the room, so
Closed and 1F, before `$80:A788` clamps `0915` to 011F; row 1 is Short, not red, so `$80:A81D`
reads row 2, red, and `$80:A839` holds on 011F ≥ 011F; and adversary 51's F1, two vectors that
read the run past its first `w` and past the last row's right edge: C-below-second-row, where
`0915` after the speed's add is 0210, row 2, so the down scroller reads index 2 × 2 + 0 = 4
(Open, 1F rows) and `$80:A8FC` index 4 + `07A9` = 6, the run's third byte, Open, and the camera
stays on its aim 00F8 (red there gives 00F0 − 2 = 00EE); and C-wrap-into-below, where across the
row is (0100 + 80h) >> 8 = 1 and the camera's screen is index 1 × 2 + 1 = 3, red, its ease 0103
and the screen after it index 1 × 2 + 2 = 4, the run's first, Open, so it eases to 0103 (red
there drops it to 0100); down, column 1, index 3 red and index 5, past the run, red, so it holds
on 0100. Each Closed variant was run through the model as well and gives the stated other
result; and adversary 53's O1, C-edge-down-from-below: from 0150, seen 0200 and her 0202, the
speed is 3, `$80:A8DA` keeps 0153 (the aim 0192 is below it), the upper scroll's index 1 is Open,
so `0933` = 1F and `0937` = 011F; 011F < 0153 takes `$80:A8FA`'s branch to `$80:A91E`, which
proposes 0153 − 3 − 2 = 014E, and `$80:A928`'s signed compare keeps it over 011F; folding the
stop into 011F would give 011F). rise0.py writes R35, the one
recorded rise at 0 (`0B36` = 1 with `0B2C`/`0B2E` = 0 at the scroll): all 7 such frames are
shinespark frames (movement type 1Bh), and in samus-shinespark-left 214 the clamp didn't fire
(the model matches with the previous position as record N left it) and the down scroller decides.

**Invented content** (round 5, MODEL §1 decision 13). The 35 recorded vectors carried the
game's rooms: their screens, the run below them, their sizes and heights. They left the vector
file and are harness cases (§The harness cases), each with a constructed twin; the constructed
vectors' heights were the game's too. $TEMP/collab/camera-spec-r5/ holds the conversion:
- rooms.py walks the ROM's rooms by their doors from the Landing Site and Ceres (261 rooms, 322
  states) and gives each state's screens as the camera reads them, the run after them, its size
  and its heights (the up and down scrollers: 70h/A0h, 90h/A0h, A0h/A0h and 0/0 in the game).
- real_rooms.py is the checker. It hits a vector whose screens, under any relabelling of the
  three kinds (a constant offset of the kinds), match a real room state of the same size on 90% of
  cells; whose screens match a real room's at any shift, partly outside it allowed, on every
  overlapping cell (6 or more, of two kinds, and 90% of the smaller grid); whose run below the room
  (3 or more, of two kinds) starts a real room's run under a relabelling; whose heights are a real
  pair or one moved by a constant (the same difference); or whose comment or id names an area, a
  boss's room or a room's header. On the round 4 file it finds 823 hits (80 heights, 712
  placements, 25 rooms, 6 runs below). The room tests catch 18 of the recorded vectors (R1-R3,
  R13-R22, R26-R28, R32, R33, R35) and C-wrap's room (a real 2×2 room under a relabelling); the
  other 17 (R4-R12, R23-R25, R29-R31, R34) only by their heights, as their rooms are 1 to 3
  screens, of one kind, or changed in RAM. Every vector's heights were the game's. Probes catch a
  real room relabelled, shifted with an invented column and row, mirrored, transposed, or with 5
  of 45 cells changed, and heights moved by a constant (adversary 85, F6). Its known limits: a
  real run below the room with its first screen changed, and heights keeping one real value (as
  112/150); the twins use neither. On the new file: 0.
- twins.py builds each twin: the record's frame moved by whole screens on both axes, so every
  screen it reads, every edge and every row and column it reads by are where they were relative to
  the camera; its room cut to the screens round the camera, or padded by an invented column or row
  where the cut leaves the record's size; the screens the frame reads keep the kind it read (the
  model's reads, matched one by one); every other screen drawn at random until the checker finds
  nothing. The heights are invented, 104/150 for the rooms of 70h/A0h and 128/150 for those of
  90h/A0h, and her y moves by the change in the height she aims with (the not-rising height's
  change, or the rising one's while she rises), so the aim and the speeds are unchanged. A twin is
  kept only when the reference model's result is the record's, moved, and its branch tags are the
  record's. Three twins were then made to keep a sensitivity their records had (adversary 85, F3):
  the twins of R11 and R25 move by an even number of screens (regen.py, `EVEN`), so a mutant that
  masks a position to a pair of screens (`& 0xFE00` for `& 0xFF00`, in the move down's floor and
  the right push's edge) fails them as it fails R11 and R25; C-at-aim-across's second screen is
  `O`, not a random `C`, so Ahead's right lead of 95 for 96 fails it as it fails R23.
  mutants.py runs the three mutants: each fails a twin as it fails its record.
- build_file.py writes the file: the constructed vectors on the invented heights the same way
  (their camera and results unchanged, her y and the seen y moved; C-wrap gains a third row,
  `SC`, which it doesn't read), then the twins, named and described in names.toml.
- vecrun.py (round 4's) agrees with 80 of 80; the camera model at main agrees with 80 of 80
  (`cargo test -p world_camera`).

**The dump's screen table** (camera round 3). camera-spec/dump wrote each of the table's 50
bytes in decimal with no separator, and model.py read it a digit a screen. Inside the room the
table holds only 0, 1 and 2, so the rooms' screens were right, but a byte past the room of 10 or
more (the bytes the loading copies from after the room's own, `$82:EB28`) became several screens.
$TEMP/collab/camera-r3/sdump writes them in hex, its output is camera-r3/out3, and
camera-r3/model.py reads it: the per-frame counts are unchanged (14,704 of 14,890, null 6,271),
since the screens each frame reads past the room happen to read the same. Two recorded vectors'
`below` were wrong past those screens and are now the true run, cut by camera-r3/belowrun.py to
the shortest that gives the recorded result (now the harness cases): R3 (area-brinstar 414, table
bytes past the room `12 01 80 12 00 80 ..`, the frame reads column 5, `80`, Open) "OSOOCO", was
"SOSSOOSO"; R16 (r01 655, `13 01 80 01 00`, column 3, `01`, Short) "OSOS", was "SOSSOOSC", whose
last three screens lay past the 50-byte table and came from the misread digits.

**Row names.** As in samus-movement's decode notes, the chain rows go by opaque ids, because a chain
row's name carries a room header's address:

| Id | Row |
| --- | --- |
| r01 | chain-0012-91F8 (Landing Site) |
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
| r12 | chain-any-0003-DFD7 (M0) |

## State

| Quantity | RAM | Decode |
| --- | --- | --- |
| camera position | x `0911`.`090F`, y `0915`.`0913` (layer 1's position) | as is |
| retained vertical distance fraction | `0DA8` | fraction in 1/65536 px, preserved until ordinary follow or fresh initialisation writes it |
| where it last saw her | x `0B10`.`0B12`, y `0B14`.`0B16` (Samus's previous position) | as is |
| how it last read her | not a word of its own: `0B36`, `0A52`, `0B4A`, `0A1F` and the pose stand while her motion doesn't run, and the scroll reads them | the model's State stands in for words the original never rewrites on a held frame; decode it at N from those words, as GoingBackwards and AimingHeight read them |
| the lead setting | `0941` (camera distance index) | 0 `Ahead`, 2 `Near`, 4 `KeepLeft`, 6 `KeepRight` (§Inputs' row, now State: the camera holds it from frame to frame) |

**RAM shape** (fields decoded as one word copied as-is): the two positions, four words each.
The retained fraction is one word because all of its fraction is observable in leftward projectile drift. They are
positions, and the spec's quantity is the position itself: its pixel part and its subpixel part
are what the rules read and what the player sees (the view's corner, the point the next speed is
measured from). Nothing narrower would hold them.

Not State: the ideal positions `0B0A` and `0B0E` (the aims, worked out each frame), the camera
horizontal speed `0DA2`.`0DA4` and vertical whole speed `0DA6` (worked out each ordinary
following frame), the scratch `0933`-`0939`. The vertical fraction `0DA8` is State: W1 reads it
before the next ordinary follow can overwrite it.

## Inputs

| Input | RAM (at the scroll, record N+1) | Decode |
| --- | --- | --- |
| her position | `0B10`-`0B16` of record N+1, which the scroll sets to `0AF6`-`0AFC` as it ends | as is; equal to N+1's `0AF6`-`0AFC` unless the room's main code or the next frame's start moved her |
| her facing | `0A1E` low byte | 4 `Left`; 8 `Right`; 0 `Screen` (the scroll tests only 4). In the damage boost's poses (4Fh, 50h; movement type 19h, samus-movement's `Leaping`) the pose table gives the way she travels, 8 for 4Fh and 4 for 50h, against her facing, which samus-movement keeps from the recoil pose (53h faces right, 54h left): the spec's facing there is the opposite of this byte |
| she skids, she moonwalks, a push moves her, she is in her leap | `0B4A` = 1; movement type `0A1F` low byte 10h; `0A52` ≠ 0; poses 4Fh, 50h (movement type 19h) | samus-movement's outputs and State (`GoingBackwards` works out going backwards from the four: Sources per entry) |
| rising | `0B36` | = 1 (up), samus-movement's rise state: from the rise's start until `$90:8FDC`/`$90:9046` end it at the start of a frame, so a rise at 0 and the frame whose pull spends the rise (`0B36` = 1 with `0B2E` negative when `$90:9666` reads it) are rising; 0 (none, the moonfall's) and 2 (down) are not. Records: 3 usable spent frames (samus-bomb-jump-vertical 1035, samus-ceres-push 989, samus-grapple-release 325), none decisive; C-rise-spent is |
| the y a placement put her at, if any | samus-movement's output | its pixel part is what the placements write to `0B14` (the pixel word only; `0B16` is kept); with none, `0B14` is not written. Samus-movement reports it as an option (`placed`), a placement of 0 px included, which the harness's `placement` passes through and the bridge's `settle` writes to `0B14`'s pixel |
| the room's screens | `$7E:CD20`, 32h bytes, row-major, `07A9` across (`w`), `07AB` down (`h`); the shared `types::ScreenKind` | 0 `Closed` (red), 1 `Short` (blue), 2 `Open` (green), any other byte `Open` (below); the bytes from `w × h` on are the `below` run (index row × `w` + column, the room's rows continued), any value but 0 and 1 read as `Open` (only 0 and 1 are ever tested); past the 32h bytes, the RAM after it (docs/behaviours/world-camera.gaps.md) |
| the aim heights | `07AD` (up scroller), `07AF` (down scroller), from the room header (`$82:DEC1`, `$82:DECA`) | `hn` = `07AD`, `hr` = `07AF`; 70h/A0h or 90h/A0h in the records |
| a room built | `$88:82C1` runs (the room's building, and a room loaded from a save) | the doors' `load`, or the load |
| a lead set | `0941` written by Crocomire (`$A4:8ABD` = 2, `$A4:97F6` = 6) and Kraid's room (`$A7:A9E7` = 2), and back to 0 at `$A4:90D8`, `$A4:9B8D`, `$A7:C594`; the tables `$90:963F` (facing right) and `$90:9647` (facing left): 60h/A0h, 40h/50h, 20h/20h, E0h/E0h | 0 in the records but for `boss-kraid-defeated`: 2 (`Near`) at frames 0 to 1036 in `A59F`, then 0 at 1037 with no door; no played run or case reads that row |
| her motion runs | false when the current state handler `0A42` is `$90:E8CD` (an `RTL`: samus-movement's step doesn't run); true for `$90:E695`, and for `$90:E713` with the pose input handler `0A44` = `$90:E8EC`, the elevator's ride, which runs her movement handler (`$90:E94B`, `$90:A337`), samus-movement's `RidingTheElevator` | the only pairs in the records (findings) |
| time stopped | `0A78` | ≠ 0 (time frozen: x-ray, the reserve tanks' refill); set in 704 record frames of six rows; in the 95 that scroll, none where an ease would have moved |

**A scroll byte other than 0, 1 and 2** (spec §1.3, Screen kinds). The camera's 14 reads of the
table, `$80:A575`, `$80:A5BE`, `$80:A5DA`, `$80:A61E`, `$80:A691`, `$80:A703`, `$80:A7B9`,
`$80:A802`, `$80:A823`, `$80:A870`, `$80:A903`, `$80:A97E` (each `AND #$00FF` then `BNE`: not
red) and `$80:A76B`, `$80:A8C8` (`CMP #$0001`, `BEQ`: blue), test only 0 and 1, and no other bank
reads the table for the camera (the Shitroid's `$A9:EFF4`.. and the Dachora room's `$8F:C1E6` are
the room's own code, §5). The Dachora room's main code tests scroll Bh for exactly 2 (`CMP
#$0002`), and `$A9:F159` sets blue with `ORA #$0100`, which on a green byte gives 3; the first byte
is written only as 0, 1 or 2 in that room, and the second follows `$A9:EFF4`'s clear to red, so
neither sees a byte of 3 or more in the game (for the blocks and enemies domains). So every other
byte reads as green at the camera's reads, and the spec states
it as `Open`. The run past a room's screens holds such bytes (`80`, `12` and `13` in the records),
and so does room `$ADAD`'s bottom row: its scroll pointer `$8F:ADDA` names four
bytes for 4×2 screens, so the copy (`$82:EB28`, 32h bytes) takes the next room's header, `1F 02 1D
04`, as the bottom row, all green to the camera. The importer keeps such a byte as a named variant
(`Unknown(u8)` of `data::level::ScrollArea`), so it decodes the room and the byte goes back out
unchanged wherever the table is observed; the bridge hands the camera `ScreenKind::Open` for it
(`game::world_camera_bridge::screen`).

**The shared screen kind.** The blocks domain's `types::ScreenKind` (`Closed`, `Open`,
`Short`) is the camera's: the scroll cells write it and the camera reads it. The camera model
holds no kind of its own: it reads `types::ScreenKind` (clean/camera/src/axis.rs).

**Switches** (spec, each entry's switch). `Parameter` where `Rules` holds the values:
`FollowingHer` (`extra`), `LeadingHer` (the four settings' leads), `ClosedScreens` (`push`),
`ShortScreens` (`margin`). The rest are `none`: `AimingHeight`'s heights
are the room's input and `Settling`'s ease is `ClosedScreens`' push.

**The words** (adversary 59, O3 and O4). The spec's `rows` (31 or 0) is `margin` now, as three
blind reviews read `rows` as screen rows; "the view's middle" is "128 px below its top edge" and
"128 px right of its left edge", since 128 is the middle only across (the view is 224 px tall).
The summaries give 1 px, 2 px, 31 px and 3 px as the reference profile's, and `LeadingHer`'s covers
every lead setting.

The spec's enum orders are alphabetical: `Closed`, `Open`, `Short` against the RAM's 0 red, 2
green, 1 blue; `Ahead`, `KeepLeft`, `KeepRight`, `Near` against 0, 4, 6, 2.

## Sources per entry

Each entry lists the routines or branches that carry its content. `cleanroom mirror` finds 2 of
14 entries (14 %) single-routine, `LeadingHer` and `AimingHeight`; `DownwardLooksAhead` is one
routine's two reads. All three are marked *. The name scan's 5 hits in the camera crate are prose
(axis.rs, follow.rs, room.rs twice, tests/spec.rs), and the enum-order scan's one hit is the
vectors test's TOML `Value`, a false positive; the root accepts both.

| Entry | Source |
| --- | --- |
| FollowingHer | `$90:95A0` and `$90:964F` (moved: `0B10` ≠ `0AF6` by pixel parts, `$90:95A3`, `$90:9652`; at the aim: `$90:9606`, `$90:9687`; the move: `$90:960D`..`$90:9636`, `$90:968E`..`$90:96B7`), `$90:96C0` and `$90:96FF` (the speeds, plus `$90:9EAD` = 1), the aim stops at `$80:A651`, `$80:A6CB`, `$80:A8DA`, `$80:A936`'s start (pixel set, subpixel `STZ`) |
| LeadingHer* | `$90:95B2`..`$90:9600` with the tables `$90:963F` and `$90:9647` |
| AimingHeight* | `$90:9666`..`$90:9681` |
| Remembering | `$90:956E`..`$90:9583` (after both axes); the placements (samus-movement's `placed`): bank `$91`'s writes of `0B14` in pose setting, pose initialisation and the block collision due to a pose change (`$91:E340`, `$91:E44A`, `$91:E50A`, `$91:ED0E`, `$91:F595`, `$91:FF42`, `$91:FF6F`, `$91:FF93`..`$91:FFE9`; `$91:80AB` in the crouching pose input; `$91:F3A1`, super special pose change command 5, y + 5), and `$90:ECB1` (aligning her bottom with the old pose). `$90:92E4` is in an unused routine (`$90:92D6`). Pose change command 4 (`$91:F37C`: `$91:F386` x and `$91:F393` y, her position set to the view's centre) is not samus-movement's: masked |
| CreepReadsRightward | `$90:96C0` and `$90:96FF` (the direction by `CMP`/`BMI` on the pixel parts, the bank log's note at `$96C0`), read by `$80:A58F` and `$80:A7D3` |
| RoomEdges | `$80:A662` (`(07A9 − 1)` swapped, the last screen), `$80:A6D9` (negative to 0), `$80:A8EB`..`$80:A8FA` (the bottom with `0933`), `$80:A936`'s negative test; the back-off at the bottom `$80:A91E` |
| ClosedScreens | `$80:A671`..`$80:A6B5` (right), `$80:A6E3`..`$80:A72B` (left), `$80:A8FC`..`$80:A930` (down), `$80:A936`.. (up); the row and column from `0915 + 80h` and `0911 + 80h` through the multiplier `$4202`/`$4203` with `07A9` |
| ShortScreens | `$80:A746`..`$80:A77A` and `$80:A8A3`..`$80:A8D7` (`0933` = 0 when the upper scroll is blue, else 1Fh) |
| Settling | `$80:A528` (across) and `$80:A731` (down): the clamps `$80:A53D`..`$80:A552` and `$80:A77D`..`$80:A796`, the left/upper red case `$80:A57E`..`$80:A5D7` and `$80:A7C2`..`$80:A81B`, the right/lower red case `$80:A5D9`..`$80:A638` and `$80:A81D`..`$80:A88A` |
| TimeStopped | `$80:A52C` and `$80:A735` (time frozen `0A78`/`0A79`: return) |
| DownwardLooksAhead* | `$80:A89D`..`$80:A8D7` (the upper scroll's index `$14` from `0916` after the speed's add, before `$80:A8DA` caps it at the ideal), read again at `$80:A8FC` |
| ScreensRunOn | `$80:A5D9` (`INX`: the right scroll is index + 1), `$80:A686`..`$80:A68D` (`SEC; ADC`: screen + 1 + row × width), `$80:A5B2`..`$80:A5BA` (`INC`), `$80:A613`..`$80:A61E` (the eased position's column, any value to FFh, plus row × width), all on the row-major table; the bank log's note at `$80:A528` |
| BelowTheRoom | the scroll table `$7E:CD20` (32h bytes), one table for the room and below it: every read indexes it by row × `07A9` + column (`$4202`/`$4203`, then `ADC $4216`), so a row past `07AB` continues the run, read past the room at `$80:A8FC`, `$80:A8C8` and `$80:A823`. `$82:EA73` loads it: a room with a scroll pointer copies all 32h bytes from it whatever the room's size (`$82:EB28`..`$82:EB39`), so past `w × h` the run is the ROM bytes that follow the room's screens; a room with preset scrolls fills `w × h` only (`$82:EB3D`..`$82:EB67`), leaving the rest as the last room left it. Either way it is one run from `w × h` on, so a short row can only be its last |
| GoingBackwards | `$90:95B7`..`$90:95E5`: knockback direction `0A52` ≠ 0, movement type 10h (moonwalking) or X acceleration mode `0B4A` = 1 (turning around) turn the lead against the facing byte `0A1E`; in the damage boost's poses 4Fh and 50h (samus-movement's `Leaping`) `0A1E` is the pose table's travel, against the facing samus-movement keeps, so the leap turns it once more |
| TheLeadSetting | `$88:8347` in `$88:82C1` (the special effects' set-up for a new room, called by the room's building, `$82:E36E`, and the load of a room from a save): `0941` = 0; set by Crocomire (`$A4:8ABD` = 2, `$A4:97F6` = 6) and Kraid's room (`$A7:A9E7` = 2), cleared by them at `$A4:90D8`, `$A4:9B8D`, `$A7:C594` |
| HeldFrames | the current state handler `0A42` = `$90:E8CD` (an `RTL`) runs none of her motion, so `0AF6`..`0AFC` change only by what moves her (the pad) and `0B36`, `0A52`, `0B4A`, `0A1F` and the pose stand; the scroll (`$90:95A0`, `$90:964F`, from `$90:94EC`) still runs and reads them. `$90:E713` with `0A44` = `$90:E8EC` is the elevator's ride, a frame her motion runs (`$90:E94B`), not held |
| PushCarries | the second `ADC #2` after `ADC 0DA2`/`0DA6` and the second `SBC #2` after `SBC 0DA2`/`0DA6` (carry and borrow kept): `$80:A58F`, `$80:A5F0`, `$80:A6A7`, `$80:A71D`, `$80:A7D3`, `$80:A842`, `$80:A922` and the up routine's |

## Findings behind the spec's choices

- **Going backwards, worked out** (`GoingBackwards`, #1000's item 3). The scroll tests the push,
  the moonwalk and the skid together and turns the lead against `0A1E` once for any of them;
  the leap's poses give `0A1E` as the way she travels, which is the facing samus-movement keeps
  turned round. So in spec terms she goes backwards when one of the three holds, turned round
  again in the leap: `(skid ∨ moonwalk ∨ push) ⊕ leap`. The spec before this amendment said
  "she skids or moonwalks, or exactly one of the push and the leap", which differs only when she
  skids or moonwalks in her leap: no record does (C-leap-skid states the original's). Game
  worked the bool out in `crates/game/src/production/camera_semantic.rs` `backwards` until #1022's
  integration.
- **Held frames** (`HeldFrames`). A held frame is one samus-movement's step doesn't run (root,
  2026-11-28): state handler `0A42` = `$90:E8CD`. The elevator's ride (`0A42` = `$90:E713` with
  `0A44` = `$90:E8EC`) runs her movement handler and is samus-movement's `RidingTheElevator`,
  so it is not held. $TEMP/collab/world-camera-1022-notes/tools/held.py and its
  $TEMP/collab/world-camera-1022-notes/tools/heldrows.py count, over every cached row:
  - held: 814 frames over 5 rows (`any-ceres-arrival` 1, `any-zebes-arrival` 1,
    `chain-0012-91F8` 610, `chain-any-0001-DF45` 101, `samus-input-poses` 101); her position
    changes on 462 (the pad lowers her) and the camera on 305;
  - the ride: 906 frames over 2 rows (`area-brinstar` 453, `item-morph-ball` 453); her position
    changes on 904 and the camera on 684.

  On every one of both `0B36` = 0, `0A52` = 0, `0B4A` = 0 and the movement type is 0
  (standing). $TEMP/collab/world-camera-1022-notes/tools/heldstand.py checks the rule on
  the held frames: on 811 with a frame of play before them, the rise, the push, the skid,
  the movement type and the pose stand as that frame left them, 0 changed. The scroll reads
  those words as they stand, so the spec states
  that rule (root, 2026-11-28): the camera reads going backwards and rising as her motion last
  left them, which it remembers. A hold in mid-air would keep the rise; the standing values are
  the evidence, not the rule. C-held-recorded is `chain-0012-91F8`:2, whose camera y follows
  her from A0.8000h to A4h on the 112 px height, its fraction 8000h as `0DA8` reads.
- **A ride frame reads the same either way.** `RidingTheElevator` changes nothing of hers but
  her height, so the skid, the moonwalk, the push, the leap and the rise it reports are the
  ones the camera last read, and it reports no placement: read as a frame her motion runs or as
  a held one, the camera follows the same. C-ride-recorded (`area-brinstar`:100, her motion
  running) and C-held-recorded (held) both stop on the 112 px aim.
- **The old code this round replaces.** Game's working out of going backwards
  (`crates/game/src/production/camera_semantic.rs`, `backwards`), its reads of her while the pad
  or the elevator holds her (`crates/game/src/production/played/camera.rs`, `seen`, which also
  treats the ride as held), and the lead it sets back to `Ahead` as it builds a room
  (`crates/game/src/production/room_loading.rs`, `built`).
- **A boss's lead aims the same frame** (`TheLeadSetting`). The main gameplay loop runs the
  enemies (`$82:8B65`) before the scroll (`$90:94EC` from `$82:8B8A`), so a lead a boss writes
  to `0941` on frame N aims frame N's follow (C-lead-set-aims). A room is built in a door's
  passage (`$82:E36E`), whose frame runs no enemy, so the two never share a frame.
- **Per frame over the records, amended.** `rows/rows.py 1022` (in
  $TEMP/collab/world-camera-1022-notes, the camera-edge runner with `GoingBackwards` and
  `HeldFrames` added, held at `$90:E8CD` only) agrees on the camera at 22,493 of 22,502
  eligible frames, 809 of them held, as the landed rule does (the same 9 frames miss under
  both); the do-nothing model agrees at 8,523.
- **The lead goes back to `Ahead` with each room** (`TheLeadSetting`). `$88:82C1` clears `0941`
  among the new room's effects; game did the same in `room_loading.rs` `built` (`lead:
  Lead::Ahead`). One cached row sets a lead: `boss-kraid-defeated` holds `Near` at frames 0 to
  1036, and a boss sets `Ahead` at 1037 with no door. No played run or case reads that row.
- **Each scroll area's kind** (spec §1.3). Ruled a content decode by the root (2026-11-28): the
  camera spec states each kind's behaviour, and the decode itself belongs to the import. It
  lives in `data::level::ScrollArea::screen` since #1022's integration; game converts the kind to
  its canonical `Screen` and back.

- **Two compares: `before` and `exceeds`** (round 2; adversary 40, S1). Every compare that
  decides a branch is `CMP` then `BMI`/`BPL` (the sign of the difference, the spec's `before`),
  except these, which are `BCS`/`BCC` (unsigned, the spec's `exceeds`):
  - the room's right edge (`$80:A667`) and bottom (`$80:A8F7`) after a move, and the settles'
    clamp to them (`$80:A54D`, `$80:A791`);
  - the left and up pushes' `min` (`$80:A723`, `$80:A99E`);
  - the settles' forward reach (`$80:A595`, `$80:A7D9`);
  - the "within `rows`" tests going down (`$80:A919`) and settling up (`$80:A839`).

  Round 1 stated one compare, reasoning that these see only values inside the room. That is
  wrong for three: a move from a camera left of or above the room reaches the right edge or
  bottom test with `FFF3` (C-edge-right-from-left, C-edge-down-from-above); the settles' reach
  is computed from the camera as the frame found it, before the clamp to 0
  (C-settle-reach-from-left); and the left push sums from where the move took the camera, which
  can be `8000` from the aim it stopped on (C-push-left-far). The spec now states them as the
  original makes them, rather than listing the difference in docs/behaviours/world-camera.gaps.md:
  the camera is
  placed by other domains (doors, the room rules), so a camera outside the room is a State the
  model can be handed, and stating the original costs nothing. search.py and search2.py in
  $TEMP/collab/camera-r2 swap one compare at a time for `before` in model.py; each new
  vector differs under exactly its own swap. The two "within `rows`" tests, both down, and the
  settles' clamp can't differ by their compare: they see only values from 0 to the room's far edge
  (the push's test only after the bottom test, the clamp only after the `max` with 0).
- **No "within `rows`" test across** (round 3; adversary 42, A1). Round 2 stated one across as
  well, with `rows` 0, and said the settles "can't differ" from the original there, as no search
  found a case. That was wrong: the test exists only down (`$80:A919` pushing down, `$80:A839` settling up). Across, the right push
  (`$80:A69A`..`$80:A6B5`) and the ease back (`$80:A5E3`..`$80:A638`) have none: they compare
  `back` with the left scroll position by `BMI` and take the larger. Inside the room the two
  readings agree (a camera on its screen's edge backs off before the edge and is held there),
  which is why it looked unreachable; from a camera right of the room, clamped to the right edge
  at `$80:A54D` while `0939` keeps the unclamped position, they don't: C-settle-back-right-of-room
  (0150 eases to 014D, not 0100). search.py only swaps compares, so it could not find a test
  that shouldn't be there. The spec states the original: the test down only.
- **The row of a position above the room** (round 3; adversary 42, A2). Every screen read takes
  the row as the high byte of the 16-bit pixel position (`0916`, or `$14` from `0915` after the
  speed's add, `XBA` of `0915 + 80h` across) and the column likewise, times `07A9` plus the
  column. So `FFF3` is row FFh: past the room and its below rows, read as `Closed`
  (docs/behaviours/world-camera.gaps.md,
  "Scroll areas past the room's table"), and `0933` is 1Fh. C-edge-down-from-above-short: 011F,
  where reading the top as the first row (`Short`) would give 0100.
- **An aim `8000` away** (adversary 40, S2). The direction is `CMP` ideal, camera, then `BMI`
  (`$90:960B`, `$90:968C`): with the difference `8000` the camera moves left or up. The spec
  states it (C-aim-half-way).
- **The screen right of the last column** (adversary 37, F1). The original reads index + 1, the
  next row's first screen (or the first below row from the last row). An earlier version said
  `Closed`, reasoning that it is read only with the camera on the last screen's edge; that missed
  the ease forward: with the camera's own last-column screen closed (the cells can close it) and
  the next row's first open, the original eases past the room's right edge, 3 px a frame (C-wrap).
  No record reaches it; the spec now states the wrap (`ScreensRunOn`).
- **Below the room.** A move down's reads use `0915` after the speed's add (`DownwardLooksAhead`),
  so a move that crosses into the room's last row reads the row below it, from the leftovers. In 2
  rows (the harness cases R3 and R16) the leftovers decide: read as red, 5 frames would differ from
  the record. The model reading them as the table holds matches all.
- **Past the run** (adversary 51, F2; spec open question 1). $TEMP/collab/adv51/past50.py logs
  every table read at index 32h or more over `out3`: 409, all indices 50 and 51 (`$7E:CD52`,
  `$7E:CD53`), in samus-shinespark-left, -right, -up and -up-left, all in Landing Site (w 9, h 5,
  the run 45..49). They are the down settle's read of the screen under a camera on the room's
  bottom (`0915` = 0400, columns 5 and 6); the dump holds `00 00` there, red, so `Closed` agrees,
  and the settle holds there whatever the byte is. A top above the room (row FFh, index
  255 × `07A9` + column) also reads far past the table (C-edge-down-from-above-short).
- **The settles' third case.** Easing back (`$80:A5FB`..`$80:A631`, `$80:A84D`..`$80:A883`), the
  original reads the screen the eased position is in (column `093A`, the ease's high byte, `AND
  #$00FF`, plus the row times `07A9`) and, if it is red, puts the camera on the next screen's edge.
  Round 2 dropped it as unreachable. Across it is reached from a camera right of the room: from
  0250 in a room two screens across, the ease to 024D lands in column 2, which runs on to the next
  row's first screen; red there, it goes to 0300 (C-settle-back-far-right). Down it is not:
  `$80:A839` returns unless the clamped top is more than `0933` below its screen's edge, and a
  camera below the room is clamped to exactly that (`$80:A791`, with the same `0933`), while
  inside the room the eased top stays in the camera's own screen, which isn't red there. The spec
  states it for both axes, as the original has it.
- **The push's carry and borrow** (round 3; adversary 42, A3). The second `ADC #2` keeps the
  first add's carry, and the second `SBC #2` its borrow. The carry shows whenever the push sums
  from FFxx: a camera placed there (C-push-carries, settling from FFFF: 0003, not 0002), and also
  inside the room, when a move left or up wraps `0939` below 0 before the aim's `max` stops it
  (`$80:A6CB`, `$80:A936`), and the first screen is red (C-push-carries-move: 0006, not 0005).
  Round 2's "only from a camera left of or above the room, which a frame never starts with" missed
  that case. The borrow never shows: it needs `0939` under the speed, and every such push back is
  then before the edge it is compared with, which wins. A fuzz over 300,000 random frames of
  model.py with and without each ($TEMP/collab/camera-r3/fuzz_borrow.py) found the borrow
  change nothing and the carry change 503 frames; the spec states the carry as an arm and the
  borrow as a "So" line.
- **The view's subpixel at a room edge, and her backward leap.** The edges keep the subpixel:
  `$80:A6DE` (left) and `$80:A959` (top) clear `0911`/`0915` only, and `$80:A66C` (right) and
  `$80:A930` (bottom) store the pixel word only; `090F`/`0913` are cleared only by the aim stops
  (`$80:A65F`, `$80:A6D6`, `$80:A8E8`, `$80:A951`), which come first. Over the 13 Ceres rows
  (`any-ceres-arrival`, the 11 `chain-any-*` rows, `samus-ceres-push`), 1,339 compared moves end
  left of or above the room: 1,278 short of the aim, subpixel kept (792 across, 486 down), and 61
  past it, subpixel 0 (36 across, 25 down); every one as the spec says. In the leap the lead is
  what decides: at `chain-any-0006-E0B5` cut 621 (R36) the pose is 50h from cut 611, `0A1E` is 4,
  the way she travels, and the push is over from cut 614 (`0A52` = 0, `18AA` spent). The record
  aims at `A0h − A0h = 0`, the view's own x, and holds 0000.0000. Read as facing right and not going
  backwards, the view aims at 40h, moves right 6.C000, and the right edge (the room is one screen
  wide) stops it on 0 with its subpixel C000 kept. During the push (611..613) the game reads
  `0A52` against the leap's `0A1E` and leads by 60h, the way she faces: the push and the leap
  cancel. §1.3 states it. The reference model ($TEMP/collab/camera-edge/ref.py, rows.py), fed
  the record's facing turned back in the leap poses, matches the camera on all 4,765 compared
  Ceres frames with the leap rule and on 4,719 with going backwards as the push alone (29 misses
  in room 6 from 621, 14 in `chain-any-0010-DF8D`, 3 in `samus-ceres-push`); the null model
  matches 1,817. Over all 63 cached rows: 22,493 of 22,502 with the rule, 22,366 without, null
  8,523. The 9 left are boss-kraid-defeated 806 and 850 (above) and 7 frames where another routine
  moved her or the point it measures from (chain-0012-91F8 273, chain-0232-D5A7 142 and 152,
  item-charge-beam 695, item-morph-ball 1216, item-reserve-tank 511 and 1057), none a leap. Every
  frame the rule adds is a leap: event-zebes-awake (40), samus-screw-attack (40, pose 4Fh, facing
  left), chain-0059-A293 (1) and the Ceres ones.
- **Time frozen.** The scroll right/left/up/down routines don't test it; she doesn't move while
  time is frozen, so only the settles' test is seen.
- **Out of scope here and masked in the harness:** the slow grapple scrolling (`0CF8` ≠ 0,
  `$90:94F7`..`$90:954D`, ±3 px towards a 60h..A0h by 70h..90h window), the scrolling-finished hook
  (`07E9` ≠ 0; Spore Spawn's `$90:9589`, layer 1 Y at least 1D0h), debug scrolling (`$80:8006`).

## The harness (for the integrator)

The camera domain is downstream of her motion: nothing in samus-movement reads the camera, so it can
be verified on its own from the records, with her motion's outputs decoded as inputs.

- **Frames:** every record pair N, N+1 of every row. Skipped, by name and never by outcome: game
  state other than 8 at N or N+1 (no main gameplay, so no scroll), `05B6` not advanced by exactly
  one (lag: no scroll or two), a room change (`079B` differs: the door's domain). Counted as a
  harness defect: a pair that doesn't decode.
- **Decoded from record N:** the State (camera position, where it last saw her).
- **Decoded from record N+1:** the inputs of §Inputs, at the scroll. Her position is N+1's
  `0B10`-`0B16`: the scroll writes it as it ends, so it is exactly what the camera read.
- **The amendment's inputs (#1022):** whether her motion ran, from `0A42` at N+1 (above); the
  skid, the moonwalk, the push and the leap from samus-movement's outputs and State, never a
  ready-made bool; the lead setting is State, decoded from `0941` at N and compared at N+1, and
  a room built is the doors' `load` (the pair across a room change stays skipped, so the
  lead's reset is checked by the lead vectors and at the first pair of the next room, where
  `0941` must read 0).
- **Compared at N+1:** camera x and y, pixel and subpixel parts. Where it last saw her is decoded
  from the same words as her position, so comparing it proves nothing: report it, don't count it.
- **Masks (fields, not frames):** where another domain moved the point the camera measures from
  between N and the scroll, or moved the camera after its turn, the axes it touches are
  unverified, reported apart. Whole states (documented as such, not single writes): movement type
  16h (grapple: `$9B:BB25`.. and `$9B:BE98`.., the ±12 px clamps; `$91:F3AA`, the release's clamp)
  and `0CF8` ≠ 0 (slow grapple scrolling), both axes.
  The shinespark (movement type 1Bh at N or N+1), by axis, only where its clamp acts. Her movement
  runs it before the scroll, and it rewrites where the camera saw her only when it fires: across
  (`$90:D1D6`..`$90:D1FE`), `0B10` becomes her x less Fh when `0AF6 − 0B10` is 10h or more
  (`CMP #$0010 BMI`), or her x plus Fh when it is −10h or less (`CMP #$FFF1 BPL`); down
  (`$90:D2A3`..`$90:D2B9`), `0B14` becomes her y plus Eh when `0AFA − 0B14 − FFF2h` is negative,
  so when she rose by more than 14 px. Her position at the scroll is N+1's `0B10`/`0B14`, and where
  the camera saw her before it N's, so: mask x where N+1's `0B10` less N's is 10h or more either
  way, and y where N+1's `0B14` less N's, less FFF2h, is negative. The other axis, and every other
  shinespark frame, is compared.
  Single writers of where the camera saw her, both axes unless named:
  - `$A0:B7A1`, the cap on scrolling speed (`$A0:B7C4` y, `$A0:B7E8` x), called by Draygon (which
    holds her in movement type 1Ah) and the yapping maw: mask while either holds her;
  - Crocomire's collision (`$A4:8C95`); Kraid's body collision (`$A7:B0F3`), on the frames whose
    end holds the extra displacement its push back sets (`$A7:94A4`: `0B58` = 4, `0B5C` = FFF8h),
    except where the bottom lint's function (`10A8`) turns to B89Bh: Kraid's arm's touch
    (`$A7:9490`, `$A7:9496`; `$A7:9499` writes B89Bh) calls the same push back and moves neither her
    nor where the camera saw her; and its restriction of her x to the first screen (`$A7:C9EE`, x),
    under the six Kraid functions that call it (`$A7:C865`..`$A7:C924`, `0FA8`). The frame runs her
    movement (`$82:8B58`), then the enemies (`$82:8B65`), then her pose change (`$82:8B69`), so the
    restriction reads the x her movement left: mask x where her x at record N or at N+1 is 100h or
    past it (N+1's is 100h wherever it acted, unless a pose change placed her after it, which the
    placement masks cover);
    Ridley (`$A6:E501`); Mother Brain moving her towards the ceiling or floor (`$A9:BBFD`, y) and
    towards the wall (`$A9:BC3F`, x): mask Mother Brain's moves on both axes;
  - the gunship (enemy $D07F), by its function at N. Enemy work at `$82:8B65` precedes
    following at `$82:8B8A`. Its `0B10`/`0B14` writes replace measurement inputs before
    Remembering copies Samus's current centre over them.
    Only three of its functions write them:
    - `$A8D0` (landing, the brakes) sets her x and `0B10` on its last frame (`$A2:A922`,
      `$A2:A925`): mask x where N's function is `$A8D0`;
    - `$A9BD` (idle) on the frame she enters, where N+1's function is no longer `$A9BD`: it sets
      her x and `0B10` (`$A2:AA1A`, `$A2:AA1D`, unless her x is 480h), turns her to face forward
      and starts her entering (`$A2:AA20`, `$A2:AA27`): mask x and y (on the 44-row cache, x alone
      gives the same counts). `$A2:AA20` calls pose initialisation through `$91:E3F6`/`$91:E44A`,
      which also replaces remembered Y; that upstream writer supplies the receipt mask;
    - `$AC1B` (liftoff, firing the engines) moves her y 1 or 2 px each frame and `0B14` with it
      (`$A2:AC2F`..`$A2:AC64`): mask y where N's function is `$AC1B`.
    Its other functions (`$A80C`, `$A8D0`'s `$A2:A8DC`, `$A950` the eject at `$A2:A960`, `$AA5D`,
    `$AB6E`, `$ACD7`, `$AD2D`) write only her y `0AFA`, which the camera doesn't read: her next
    movement starts from it, and the scroll then writes `0B14` from it, so those frames are
    compared, the eject that starts the game among them (R13, R14);
  - the suit pick-ups (`$91:D4E4`, `$91:D5BA`), which centre her on the view across (`$91:D57D`,
    `$91:D580`, `0B10`) and down (`$91:D58A`, `$91:D58D`), and pose change command 4 (`$91:F37C`):
    mask x and y;
  - Samus's appearance (`$90:E86A`, writes `0B14`; her appearance when a game loads, owned by the
    game-state domain): mask y;
  - a hit's knockback starting (special prospective pose change command 1, `$91:ED4E`, which sets
    the knockback's movement handler `$90:DF38` at `$91:EE1F` or `$91:EE40`): her pose changes and
    fits her body, placing her y, which samus-movement's model doesn't give. Mask y where her movement
    handler `0A58` is the knockback's at N+1 and not at N; x stays compared (the lead's turn is
    `LeadingHer`). Masking only the frames samus-movement's model doesn't cover leaves 11 frames
    differing (chain-0057-9FBA 257, 269, 281, 294 and 306 among them), so the mask is needed;
  - the cutscenes of bank `$8B` (`$8B:AEFB`..`$8B:AFC4`) and the door transitions of bank `$80`/`$82`
    (outside game state 8 or at a room change, so already skipped).
  Writers of the camera after its turn: `07E9` ≠ 0 (the scrolling-finished hook, layer 1 Y only:
  mask y, keep x), the room's main code (`$8F:C1E6`, the Dachora room's scroll right, x;
  `$8F:E8CD`, Crocomire's room shaking, x), the Shitroid waiting for the camera (`$A9:EFE6`, x,
  and it closes two screens).
  Frames samus-movement's harness defers (adversary 42, C2 and M4), as one rule: y masked where
  samus-movement defers y (a block-inside push, the quicksand's, C2; the knockback's end, a frame
  starting with the knockback on and its time run out under the normal handler, C3) and either
  her pose changes or samus-movement's step reports a placement. The camera takes her position from
  N+1, and from samus-movement only the placement (its `placed`); on a deferred frame without one,
  nothing the camera reads is unverified, so y stays compared (adversary 49, F1: 98 push and 5
  tail frames masked, 247 more y compared, every one matching). With the tail narrowed to its end
  (adversary 61, F1), the tail's frames before it are samus-movement's and compared: 4 more y
  compared, each matching, and no end frame of the 44-row cache masked.
  x stays compared on both, since the lead's knockback turn is the camera's own `LeadingHer`.
  A pose change between N and N+1 is not masked: the placement for that frame comes from running
  samus-movement's model on it. Taking N+1's `0B14` instead is wrong: it is her y at the scroll by
  construction, which differs from the placement when she moves on after it (samus-movement's PF1,
  the lift after the push).
- **The narrowed gunship and shinespark masks, measured** on the 44-row cache (`cache-v2`), with
  R13, R14 and R35 compared on both axes: 20,513 frames matched (18,903 under the whole-state
  masks), 102 masked whole (1,712), none differing; x masked on 119, y on 406. chain-0012-91F8
  goes from 422 matched to 1,031, and the four shinespark rows match every frame they compare
  (418, 405, 393 and 418). Without the two narrowed masks 70 frames differ: one gunship frame
  (chain-0012-91F8) and the 69 clamps of §How the spec was made (36 in samus-shinespark-up, 33 in
  samus-shinespark-up-left), so they cover what they must.
- **Null model:** the camera doesn't move (6,271 of 14,890 frames).
- **The push's 2 px: vectors only** (adversary 49, O3). No recorded frame backs off short of an
  edge: over the 32 rows, camera-r3/o3model.py (model.py with a tag for the push down that
  wins over the edge) finds no right, left, up or down push and no settle that stops short of its
  edge (the `*-red-back`, `*-red-step` and `*-red-both` tags, 0 each); every push the records
  reach ends on the edge. The push's figure (`ClosedScreens`, `PushCarries`, the settles' ease) is
  checked by the constructed vectors alone (C-push-*, C-ease-*, C-ahead, C-wrap).
- **The reads down from where the move took it: vectors only** (adversary 53, F2). No recorded frame
  decides `DownwardLooksAhead`: reading the screens from where the aim stopped the move leaves every
  row's output the same. In the harness cases R3 and R16 the move crosses into the last row past its
  aim, but the view stops on its aim under either read. It is checked by C-ahead, C-below-closed and
  C-below-short-row, and the bank log (`$80:A8A6`..`$80:A8D4`).
- **Free run:** from a seed frame, carry the camera's own State forward and take only the inputs
  from the records; report the first differing frame per axis. Re-seed at a room change.
- **Per-behaviour attribution:** model.py's tags name the branch each frame takes; the entries
  each tag exercises are in gen.py's `entries_of`.

## The harness cases

The vectors hold RAM observations and invented content only (MODEL §1 decision 13). The 35
recorded vectors carried the game's rooms, so they left the vector file and are **harness cases**:
the harness must compare each named frame and match it, with the room's content loaded through the
importer. Each case keeps its old vector's id, so the history reads; its constructed twin is the
same frame moved into an invented room (§How the spec was made), and carries the rule. R36 to R40 have no old
vector: they are the recorded frames behind the edge and leap twins (§Findings, the view's
subpixel at a room edge), named for the integrator to wire.

- **The frame** is the pair record N, N+1 of the row: N+1 is the record named. Every case is a
  frame the harness compares (one frame of gameplay in one room), on both axes but for R24: its y
  lies under the knockback's start mask (§The harness), which it needs, and its rule
  (C-knockback-left, the knockback turning the lead) is on x, which is compared. A case the harness
  skips, or masks on an axis the table doesn't name, is a harness defect, not a pass.
- **Compared at N+1**, for every case: the camera's x and y, pixel and subpixel parts. Where it
  last saw her is reported, not counted (§The harness).
- **The content the importer loads:** the room (its header in bank `$8F`) at the state the record
  holds; its size `07A9`×`07AB` and its heights from the header; its screens from the state's scroll
  pointer through `data::level::scroll_areas`: a table's 32h bytes (the room's `w × h`, then the run
  after them, which the camera reads below the room), or preset scrolls (every screen green but the
  bottom row, the pointer's low byte plus one). `scroll_areas` returns all 32h bytes, keeping a
  byte no area has as `ScrollArea::Unknown`, since seven table cases read the run after the
  screens (R3, R6, R11, R16, R22, R31, R33) and take it from the importer, not the record. The harness compares the
  importer's screens with the record's table `$7E:CD20` at N+1 and runs the model on the importer's,
  with these taken from the record instead, by name:
  - screens changed before the frame (the scroll cells, the room's own code): the cases list them;
  - for a preset room, the run after its screens, which is the last room's (`$82:EB3D`..`$82:EB67`
    fill `w × h` only; the engine keeps it as `RoomScoped::scrolls_below`).
  Any other difference is a harness defect.

| Case | Row and record N+1 | Room and the content the importer loads | Twin |
| --- | --- | --- | --- |
| R1 | area-brinstar 72 | `$9E9F`: table `$8F:9EED`, 8×3; heights 70h/A0h | C-aim-above-top |
| R2 | area-brinstar 74 | `$9E9F`: table `$8F:9EED`, 8×3; heights 70h/A0h | C-down-within-margin |
| R3 | area-brinstar 414 | `$9E9F`: table `$8F:9EED`, 8×3, and the run after it; heights 70h/A0h | C-down-into-last-row |
| R4 | area-maridia 6 | `$CEFB`: table `$8F:CF49`, 1×3; changed before the frame, from the record: screens 0, 1, 2 red, blue, red; heights 70h/A0h | C-right-onto-edge |
| R5 | area-maridia 7 | `$CEFB`: table `$8F:CF49`, 1×3; changed before the frame, from the record: screens 0, 1, 2 red, blue, red; heights 70h/A0h | C-left-past-edge |
| R6 | area-maridia 208 | `$CF54`: table `$8F:CF7F`, 1×1, and the run after it; heights 70h/A0h | C-hold-creep |
| R7 | area-maridia 419 | `$CF54`: table `$8F:CF7F`, 1×1; heights 70h/A0h | C-stopped-hold |
| R8 | area-norfair 17 | `$A9E5`: preset, 1×1, the bottom row blue; heights 70h/A0h | C-rise-into-corner |
| R9 | area-norfair 18 | `$A9E5`: preset, 1×1, the bottom row blue; heights 70h/A0h | C-at-aim-across-rising |
| R10 | area-norfair 55 | `$A9E5`: preset, 1×1, the bottom row blue; the run after it is the last room's, from the record; heights 70h/A0h | C-aim-above-top-right-edge |
| R11 | area-norfair 286 | `$AA41`: table `$8F:AA6C`, 2×2, and the run after it; changed before the frame, from the record: screens 0, 2 green, green; heights 70h/A0h | C-left-edge-keeps-subpixel |
| R12 | area-norfair 304 | `$AA41`: table `$8F:AA6C`, 2×2; changed before the frame, from the record: screens 0, 2 green, green; heights 70h/A0h | C-down-to-bottom-31 |
| R13 | r01 418 | `$91F8`: table `$8F:9283`, 9×5; heights 70h/A0h | C-at-aim-down |
| R14 | r01 419 | `$91F8`: table `$8F:9283`, 9×5; heights 70h/A0h | C-up-to-aim |
| R15 | r01 620 | `$91F8`: table `$8F:9283`, 9×5; heights 70h/A0h | C-settle-open-creep |
| R16 | r01 655 | `$91F8`: table `$8F:9283`, 9×5, and the run after it; heights 70h/A0h | C-down-into-last-row-moving-left |
| R17 | r01 994 | `$91F8`: table `$8F:9283`, 9×5; heights 70h/A0h | C-skid-rising-down-to-bottom |
| R18 | r01 996 | `$91F8`: table `$8F:9283`, 9×5; heights 70h/A0h | C-rise-up-to-closed-edge |
| R19 | r02 7 | `$92FD`: table `$8F:9370`, 5×5; heights 70h/A0h | C-down-short-closed-below |
| R20 | r03 5 | `$96BA`: table `$8F:9729`, 3×9; heights 70h/A0h | C-skid-left-to-closed-edge |
| R21 | r03 31 | `$96BA`: table `$8F:9729`, 3×9; heights 70h/A0h | C-at-aim-down-held-across |
| R22 | r03 210 | `$96BA`: table `$8F:9729`, 3×9, and the run after it; heights 70h/A0h | C-moonwalk-right-to-closed-edge |
| R23 | r04 19 | `$9FBA`: preset, 6×1, the bottom row blue; the run after it is the last room's, from the record; heights 70h/A0h | C-at-aim-across |
| R24 | r04 297 | `$9FBA`: preset, 6×1, the bottom row blue; the run after it is the last room's, from the record; heights 70h/A0h; y masked (the knockback's start), x compared | C-knockback-left |
| R25 | r04 314 | `$9FBA`: preset, 6×1, the bottom row blue; the run after it is the last room's, from the record; heights 70h/A0h | C-right-to-closed-edge-down-to-bottom |
| R26 | r05 1 | `$A293`: table `$8F:A2BE`, 8×2; heights 90h/A0h | C-corner-other-heights |
| R27 | r05 66 | `$A293`: table `$8F:A2BE`, 8×2; heights 90h/A0h | C-knockback-rising-down-closed |
| R28 | r06 662 | `$ACF0`: preset, 12×2, the bottom row blue; the run after it is the last room's, from the record; heights 70h/A0h | C-rise-up-free |
| R29 | r08 656 | `$ACB3`: table `$8F:ACE8`, 2×4; heights 90h/A0h | C-up-other-heights |
| R30 | r08 714 | `$ACB3`: table `$8F:ACE8`, 2×4; heights 90h/A0h | C-stopped-hold-other-heights |
| R31 | r11 475 | `$D5A7`: table `$8F:D5DA`, 6×3, and the run after it; heights 90h/A0h | C-moonwalk-left-to-aim |
| R32 | item-morph-ball 709 | `$9E9F`: table `$8F:9EED`, 8×3; heights 70h/A0h | C-rise-up-to-closed-edge-moving-left |
| R33 | item-morph-ball 1228 | `$9E9F`: table `$8F:9EED`, 8×3, and the run after it; heights 70h/A0h | C-right-free-creep-up |
| R34 | samus-bomb-jump-vertical 1030 | `$9804`: preset, 1×1, the bottom row blue; the run after it is the last room's, from the record; heights 70h/A0h | C-hold-creep-up |
| R35 | samus-shinespark-left 214 | `$91F8`: table `$8F:9283`, 9×5; heights 70h/A0h | C-rise-at-0-to-aim |
| R36 | chain-any-0006-E0B5 621 | `$E0B5`: preset, 1×1, the bottom row blue; the run after it from the record; heights 70h/A0h | C-leap-on-aim |
| R37 | chain-any-0006-E0B5 623 | `$E0B5`: preset, 1×1, the bottom row blue; the run after it from the record; heights 70h/A0h | C-leap-left-edge-keeps-subpixel |
| R38 | chain-any-0006-E0B5 615 | `$E0B5`: preset, 1×1, the bottom row blue; the run after it from the record; heights 70h/A0h | C-right-edge-keeps-subpixel |
| R39 | chain-any-0006-E0B5 229 | `$E0B5`: preset, 1×1, the bottom row blue; the run after it from the record; heights 70h/A0h | C-top-edge-keeps-subpixel |
| R40 | chain-any-0003-DFD7 136 | `$DFD7`: preset, 1×2, the bottom row blue; the run after it from the record; heights 70h/A0h | C-left-edge-after-aim |

The importer's screens equal the record's on every case but those listed: R4 and R5 (Glass Tunnel
`$CEFB`, its table all green; red, blue and red in RAM) and R11 and R12 (`$AA41`, screens 0 and 2
red in the table, green in RAM). The cases cover every outcome the recorded frames reach, at most
two each from different rows (§How the spec was made, gen.py); the other recorded frames stay
checked by the harness's frame counts and floors as before.

## Retained vertical distance: producer and lifetime

Source: `RememberedHeightFraction`: `$90:94EC..9588`, `$90:96FF..973D`,
`$91:E0F5..E100`, the pose placements described under `Remembering`, and the W1 drift
readers in [weapons-projectiles.decode.md](weapons-projectiles.decode.md). W1 uses its high byte in the leftward x-speed drift, despite the measurement being vertical.
The public quantity is the distance fraction, not camera travel or the vertical speed including its extra pixel.
The ordinary measurement's low-word subtraction precedes its high-word subtraction; its borrow
changes the high word, not the wrapped low word. The direction is the sign of the pixel-word
subtraction at `$90:9705`, including equal pixels and half-range separation. Pose placement
writes `$0B14` only, keeping `$0B16`. `D-placement-turns` changes which difference is used;
`D-placement-keeps-fraction` distinguishes replacing the remembered fraction from keeping it.

`$90:94F2..9555` selects the grapple's alternative scrolling, bypassing `$96FF`, then
`$956E..9583` still remembers Samus. Thus remembered centre or view placement alone cannot
supply a retained receipt. The alternative camera's view movement is outside this receipt specification.
The ordinary measurement precedes the vertical follow's time-stopped settling guard: stopped
time does not suppress measurement. Ordinary following refreshes even zero movement, an aim
already reached, and room clamping. `FollowingHer`'s adjusted extra never contributes to this
distance fraction; `C-adjust-extra` includes a fractional extra to distinguish them.

Fresh Samus initialisation (`$91:E0F5..E100`) writes the initial vertical-speed fraction,
zero in the reference profile. This is a separate reset event; passage, view placement and
stopped time must not be interpreted as fresh initialisation. W1's directional clear
`$90:EB05..EB1A` does not clear `$0DA8`. The runtime must hold the latest camera output until
another measurement or actual initialisation, including save/restore, and give W1 the receipt
at its PRE boundary. The engine holds the output in its pinned Camera and steps that model
directly. View and remembered-centre projection does not derive or reset the receipt.
After `Remembering`, `position()` and `seen()` cannot recover it. The runtime W1 PRE consumer
remains unwired.

**Observed M0 proof.** Private files live in
$TEMP/collab/night-20261114/camera-observer/: camera_probe.rs, `camera-server.lua`,
`camera-boundaries.txt`, proof.py, reference.py, camera_model.py. The private oracle
uses the current pinned native seed/pads in
$TEMP/collab/night-20261113/seed-boundary/recut2/relock-v2-lsnes and the cached row in
$TEMP/collab/night-20261113/recovered-cache-20261114/rows. Read-only callbacks surround
ordinary measurement and remembered-centre replacement and observe W1's input. The replay
matches all 345/345 full WRAM cuts. A callback during shutdown after final cut 344 is excluded.
No output from the expected cut chooses a route or supplies the pre-follow centre.

There are 183 ordinary measurements, two with pose placement, and 162 frames without ordinary
following. The reference receipt matches 344/344 transitions versus a do-nothing step's 257/344,
a gain of 87. Carrying only the receipt over all 345 cuts gives 345/345 against constant-zero
262/345. This is receipt-only accumulation, not a complete camera-domain free-run claim.
All 183 watched W1 reads see the prior receipt, including frames whose later follow replaces it.
A deliberately wrong full-fixed absolute distance fails at frames 54 and 121. A clear-on-skip
fault is rejected by `D-retain-nonzero`; replacing a placement's remembered fraction is rejected
by `D-placement-keeps-fraction`.

| Receipt vector | r12 frame | What the watched inputs prove |
| --- | ---: | --- |
| D-recorded-17 | 17 | upward receipt changes while camera pixel position holds |
| D-recorded-19 | 19 | distance changes within the same pixel while camera holds |
| D-recorded-22 | 22 | downward subtraction borrows from its pixel part |
| D-recorded-54 | 54 | pose placement replaces remembered y pixel; its old fraction survives |
| D-recorded-82 | 82 | upward subtraction borrows from its pixel part |
| D-recorded-121 | 121 | a second placement with a different retained fraction |
| D-recorded-retain | 183 | passage skips measurement and retains the prior zero fraction |

Each recorded vector contains RAM observations only, without room content. At 54 the remembered
pixel changes from 204 to 211 with fraction 2047 kept; at 121 it changes from 330 to 339 with
fraction 16383 kept. The placement vectors retain the preceding centre and supply the watched
replacement pixel explicitly. At 183 through 344 no measurement callback occurs and the
receipt stays zero. These frames do not prove nonzero retention: the constructed witness and
source path do. Other domain-owned camera paths remain outside the full camera harness; none
is admitted by matching an expected receipt. No retained path may be inferred merely from a
camera that did not move.

The reference agrees with all 87 full-camera vectors (including four adjusted witnesses) and
16 receipt cases (nine constructed, seven recorded). The constructed arithmetic uses the
subtraction and direction rules above: upward borrow, downward borrow, equal-pixel upward
creep, half-range direction, placement changing direction, placement retaining fraction,
stationary overwrite, nonzero retention and explicit initialisation. The original 83 vector
camera/seen outputs are unchanged. The four adjusted witnesses exercise extra, ahead lead,
closed-screen push and open-screen margin; each differs from the reference-profile result.
The placement input is now pixel-only; fractions previously present in that input were unused.

**Harness contract.** Compare the receipt as a separate camera-owned field at cuts, without
masking a camera-held or stopped-time frame. Seed it once for a domain free run, carry it on
skipped ordinary follow, and compare the same field with identical masks in null. The full-view
camera harness compares view and remembered centre under its historical projection; the
mandatory receipt-only per-frame and carried-free proof is separate. Broader ordinary-follow inputs keep the
existing placement/other-writer admission boundaries. No new room or grapple mask is justified.

## Receipt cut execution boundary

The engine persists the full clean Camera and restores `vertical_fraction` from `0DA8`.
The full-view record harness uses completed-next remembered centre as upstream position;
it compares view outputs and reports remembered centre without comparison credit.
`RememberedHeightFraction` has no full-view comparison credit. A separate receipt proof
compares only that fraction and must establish measurement timing from source metadata.

A requested main-loop wait is an exact interrupted instruction `80:8343` or `80:8346`,
with the far return at stack pointer plus three resolving to `82:897E`. NMI kind alone is
insufficient. An overrun phase marker is interpreted only after fixed saved-byte layouts and
every expected caller return reach the documented main-loop tail. Instruction operands and
unknown chains are defects. The shared gameplay caller certificate requires preceding state `0998=8`, debug index
`185C` low byte zero, and zero controls 0091/05C5. NMI has already latched those controls;
music, random, OAM, enemy-predebug work and source-certified HDMA content do not replace them.
Imported active HDMA list roots are followed through the finite source VM, including possible
wake branches, checked argument widths, pre-instruction replacements and external-call
footprints. Unknown capabilities or content addresses are defects. These preceding inputs
prove the selected gameplay dispatch and default debug return; following controls are not
borrowed for this proof. Completed-next mainwait, record adjacency and one NMI-counter advance
independently establish completion. Nested and Overrun execution grammars validate their complete already-selected gameplay
return chains, but the supplemental receipt proof rejects them until their remaining
asynchronous memory writers are certified.

After-measurement-before-Remembering retains the fraction; it still completes the centre copy
and may move or clamp view. Receipt retention therefore does not prove full Camera retention.
Remembering at `90:956E..9583` reads physical Samus centre, after hook `07E9`. The certified
room-main and graphics capabilities below do not write physical centre
or the selector after this copy. They make next physical centre its consumed input. The door
endpoint chains below independently prove execution through the acquired passage route.
Partial-view resume and runtime placement wiring remain the explicit
[integration gaps](world-camera.gaps.md#c6-partial-view-resume-and-runtime-camera-placements-open).

The room-main word `07DF` remains unchanged between the endpoints and must name zero,
`C116`, `E51F`, `E524`, `E525` or `E571`. It is written by room loading, which this same-room
route does not perform. Zero and `E524` do nothing; `C116` runs sky VRAM/background work;
`E525` creates debris; `E571` updates Ridley graphics/palette and installs a later movement
handler; `E51F` rotates view and can initialise a standing pose without moving physical centre.
The final graphics far pointer at 178C/178E must name `A0:804C`, `A6:A2F2`, `A8:804C` or
`A8:E86E`: empty hooks, baby/door OAM drawing or palette cycling. Enemy AI selects it before
following; these hooks and the later tail do not replace it. Hook `07E9` must remain zero.
Supported static drawing, HUD, background, health/time, shake and timer tails write neither
physical centre nor follow selector. Known selector writers execute before following, so
completed-next `0CF8` supplies the consumed selector.

A nested message wait requires Requested PC `85:813C` or `85:813F`, X equal to one, and
fixed expected returns at S+2=`85:857B`, S+4=`85:80B7`, S+12=`84:8916` or `84:89CF`,
S+15=`84:85EE`, S+17=`84:85D0`, S+21=`82:8B75`, S+25=`82:896E`. The complete chain
proves the final lag iteration resumes the selected gameplay's PLM tail before following.
Both the ordinary and alternative follow reach Remembering; alternative following retains
the receipt. The partial measured tail updates Remembering without a second measurement.

Door endpoints require exact instruction identities and fixed caller layouts through the
state11 wrapper's synthetic `82:E292` return, then `82:896E`. The nested Requested door wait
has PC `80:8346` and returns S+3=`82:E544`, S+6=`82:E292`, S+10=`82:896E`; its caller has
already pulled PHP. Source-adjusted decompressor and VRAM-helper returns account for their
inline arguments. These grammars establish execution, but do not establish memory-write scope. The supplemental
receipt proof rejects passage intervals: imported initialization callbacks and restored
decompression destinations remain unsupported. `E675` also performs following. The real passage writes remembered X/Y pixels at 82:E3D2/E3E2,
preserving fractions. Runtime passage integration must publish those placements immediately;
receipt retention alone does not retain the full Camera unchanged.
The receipt proof admits ordinary Requested mainwait starts with low byte `0360=0`.
Its reachable HDMA graph excludes reverse-DMA producers `91:CB1C`, `91:CB57`, `91:CB8E`,
`91:D0D3`, and active or installed preinstruction `88:86EF`. Active low channel bytes at
`18C0+slot` must be `00,10,20,30,40,50,60,70`: NMI uses eight-bit Y, and these offsets
preserve the existing DMA control and target graph. Other offsets can alter later DMA
controls, even though the direct hardware write cannot alias the camera receipt.
Unknown interrupted suffixes and door loading are explicit defects, never retention masks.
Model and null share these admissions. The M0 check holds 183 supported cuts against
constant-zero 100, and all 182 supported transitions against null 95. Its first unsupported
interval ends at cut 183, where door loading and actor memory-write capabilities are unproved;
the remaining 162 transitions receive no carried receipt credit. These counts add no full-view
or whole-engine credit.

Source: [bank 82](https://patrickjohnston.org/bank/82),
[bank 90](https://patrickjohnston.org/bank/90) and
[bank B4](https://patrickjohnston.org/bank/B4).

## Room screen history in played scopes

[Room loading's screen history](world-room-loader.decode.md#screen-history-and-the-camera)
identifies the boot clear, Intro and Flight boundaries, the first preset and later
retained reads. Compare the camera's position from the room and block owner that
the production follow actually used. A scoped camera seed may already give the
current run as part of its initial state. In a continued room, a content-only
copy drops a preset's retained kinds and misses the scroll cell's current write.
`area-brinstar:414` is the positive original viewport control and the
[screen history continuations](../../scenarios/vectors/world-room-loader.toml)
cover room, reaction and restoration choices with invented content.
