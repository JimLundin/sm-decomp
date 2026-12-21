# How Samus looks, part 1, her animation's timing: decode notes

For the observer, the adversary, the integrator and the root only: implementers never see this
file. It holds the sources by entry, the RAM mapping, the importer's format and the harness note of
[samus-appearance.md](../../samus/samus-appearance.md). Bank logs:
<https://patrickjohnston.org/bank/> (banks `$90`, `$91`, `$80`).

## How the spec was made

- **Watched first.** A dump of the 44 cached rows ($TEMP/collab/scenes/cache-v2, a cdylib over
  `oracle_record`, scratch $TEMP/collab/looks-spec/dump) printed, per record, `0A94` (the time
  left), `0A96` (the step), `0B3E` (the boost), the pose `0A1C`/`0A1E`, the old pose
  `0A20`/`0A22`, `0A28`/`0A2C`/`0A32`, `0A9C`, `0B3C`, `09A2`, `09C2`, the vertical speed and
  direction, the pad `8B`/`8F`, the new state and movement handlers `0A44`/`0A58`, the pose input
  handler `0A60`, the FX, the frame count `05B6`, the game state `0998`, the sound queue indices
  `0643`..`0648` and `0A68`. Frame by frame the time left counts down, the step moves on when it
  runs out, a pose change resets both, and a run with momentum alternates at another pace; the
  routines settled the exact holds, the order and the edge cases.
- **A faithful model of the routines** (orig.py, over the original's frame numbers) matched
  17,638 of 17,826 frames before the out-of-scope writers were skipped; every remaining frame was
  the x-ray scope (poses D5h, D6h, D9h, DAh), the grapple (B2h, B3h), the shinespark (C7h-CEh and
  its counter writes) or the crouch's shine.
- **The reference model** (model.py, over the spec's format only) is run through an importer of
  the delay lists parsed from the bank log text (importer.py, clips.py) and the pose map
  (poses.py, from `data::assets::samus::map`). Per frame over the cache
  (cachecheck.py): **18,233 of 18,233** frames of play in the domain match on all three words
  (`0A94`, `0A96` through the step map, `0B3E`); the null model (nothing changes) matches 506.
  On the vectors (vec.py): 98 of 98, the seven with adjusted rules included.
- The scripts are in $TEMP/collab/looks-spec/; cases.py lists the recorded frames per rule.

## State

| Spec quantity | RAM | Decode |
| --- | --- | --- |
| her step | `0A96` | the importer's step map of her pose's clip (§The importer): our step of the original's frame number. A frame number on an operand byte has no step: a harness defect (none on record) |
| the time left | `0A94` | as is: the frames left on the step is the quantity itself (RAM-shape: one word copied as is, because the count the player sees is that word) |
| the boost stage | `0B3F` (the high byte of `0B3E`) | as is, 0 to 4 |
| the laps left | `0B3E` low byte | as is (the speed boost timer: the laps the stage still lasts) |
| her kept action | `0A11` (the movement byte of `0A10`) | through the movement-type map to her action; written only by the preparation, `$90:EB2D`/`$90:EB30` (§The prepared movement snapshot) |

The rest of her appearance State is the cannon delay (`0AAA`, §Cannon selection readiness) and
the three colour-sequence quantities (`0A72`, `0B62`, §Ordinary dry palette preparation).

**At initialization** (spec §1.6): `$91:E00D` (Initialise Samus, for a demo's loading and the
Ceres and Zebes starts) clears `$0A02..0E0B` at `$91:E01F..E026`, which holds `0A94`, `0A96`,
`0B3E`, `0B62`, `0A10` and `0AAA`, then stores `0601h` in `0A72` at `$91:E0BF..E0C2` (delay 1,
entry 3) on every path, and zeroes the pose `0A1C` and movement word `0A1E` at
`$91:E12F..E132`. So step 0, time left 0, stage 0, laps 0, kept action movement type 0
(standing: `Still`), cannon delay `2 - 0` = 2, visor delay 1 at entry 3, charge glow reset.
The clear also holds the hurt count `0A48` (0: no pulse) and the wall-jump dust's slot-3
atmospheric type `0AF2` (0: no puff), and `0A12`, which the routine's end sets to `09C2`
(§The energy her drawing keeps). The records hold all three: `0A48` and `0AF2` read 0 on both
sides of the intro's creation, the Ceres start and the Landing Site start, so they confirm the
values and not the clearing.
The clear covers every quantity of her appearance State, and the routine is one call from the
loading of a game or a demo, ahead of any of her work that frame, so the spec makes her
initialization a part of the frame that sets the whole State, first in its frame (spec §1.3,
§1.6; `C-initialize`), not only the cannon delay that `CannonReadinessReset` names.
Demo data loading (`$91:8790`, after the clear) sets items, energy and the demo input, and its
demo setup the pose: other domains' (spec §7).

`0A9A` (the new pose's frame) and `0A9C` (the frame buffer, rewritten by the FX routine at the
start of every animation step, `$90:8078`) are not State: they never carry from one frame to the
next. `0A9A` is cleared at every frame's start (`$90:E6C3` → `$90:EB02`, `$90:EB1D`) and after a
pose change's start (`$91:F422`), which the super special path (`$91:EBAF`) skips, so at a frame's
end it holds what the pose's initialisation wrote on a hand-over. No rule reads the value a
frame leaves (every reader runs in the pose change, after the same frame's write), so it is not
compared (ARCHITECTURE §11.6). For the record, it is 1 when the frame handed over (`handed
over`), her pose changed and her step after is 1 (a `StartingClip` row from step 1), else 0: over
the cache's 23,432 `R` cuts in game state 8 that is right on every one, 346 hand-overs, one of
them from step 1 (chain-0314-DAE1 139 → 140, 56h → 16h).
The super special request, `0A2C` (its pose) and `0A32` (its command), is not State either: no
rule reads the value a frame leaves, so, as with `0A9A`, both words are out
of State, the RAM translation and the lockstep comparator (ARCHITECTURE §11.6). A clip's end
writes it (`$90:84B6`, command 3, "transition animation finished"). Its only readers are the
pose change (`$91:EB8E`, `$91:EB94`, `$91:EBBB`) and the hit interruption's test of command 3
(`$90:DE30`), both in the new state handler after the animation (`$90:E725`: `$90:E73B`
animate, `$90:E73E`, `$90:E745`; the demos' `$90:E7F5` and `$90:E833` alike). The main loop runs
the current state handler before it (`$82:8B58`, then `$82:8B69`), and that handler resets the
request to none and 0 before anything reads it (`$90:E6A4`, `$90:E6AD` normal; `$90:E6D8`,
`$90:E6E1` the demos'). The Samus command dispatcher (`$90:F084`) clears both too (`$90:F09E`,
`$90:F0A7`) whenever a command returns carry set, as every unlock does, so a lock lifted within
a frame hands on no request either. No other bank reads either word (every bank log searched for `$0A2C`,
`$0A32` and their long forms: bank `$9B`'s grapple writes them, and a reader is in `$90` and
`$91` only). The locked handler (`$90:E713`) doesn't reset it, but every new state handler set
with it runs no reader (`$90:E8DC`, `$90:E8D6`, `$90:E8D9`, RTL), save the demo's end
(`$91:8739`), which keeps the title demo's handler with her standing, a clip with no end, outside
game state 8. Until the integrator takes them out, lockstep compares both words, so the RAM
translation writes them from the frame's outputs: on a frame that
handed over (`handed over`), `0A2C` the engine's pose id of the pose she took in the plain sprite
(the end's own pose, before `HowSheIsDrawn` selects the sprite:
chain-0232-D5A7 23 → 24 hands over 1Ah
and she shows 82h, the screw attack's) and `0A32` 3; on any other frame of hers FFFFh and 0; and
on a frame hers doesn't run (a message box's, the frame it closes) as the last frame left them.
Over the cache's cuts in the domain's poses: 341 hand-overs, 17,881 other frames and 3,512 carried
are right; 3 others hold command 1 with her pose, the knockback's end (`$91:F31D`'s writer, out of
the domain: boss-kraid-defeated 570, chain-0059-A293 399, chain-0106-AD5E 111). item-morph-ball's
4 hand-overs are at 687, 1265, 1310 and 1312.

`0A9C` is the liquids' (0 out of them). `0B40` (the echo sound flag, set with the
boosting sound at `$90:85A0`) is the echoes' (part 2).

## Inputs

All decoded at the animation's turn in frame N → N+1 (the records are quiescent cuts; a frame is
record N to the next `R` record):

| Input | Decode |
| --- | --- |
| her pose, her pose after | `0A1C` at N and N+1, through the pose map (pose and sprite) |
| her clips, the paces | the importer (§The importer) |
| energy | `09C2` at animation, after the main enemy routine's contact damage and before periodic damage. The cached comparison uses `09C2` at N when the cuts hold energy steady. See [Health's frame order](samus-health.decode.md#the-frames-order). |
| items switched on | `09A2` at N+1: bits 2000h, 0200h, 0008h |
| submerged | `$90:841D`'s test: gravity suit `09A2` & 20h clear, and the FX surface `195E` (non-negative, below the top boundary from `$90:EC58`, liquid physics on: `197E` & 4 clear) or the lava/acid surface `1962`. Never true in the cache |
| the step slowdown | `0A9C` at N+1, the animation's own buffer: `$90:8078` the X speed divisor `0A66` (0 out of liquids); `$90:80B8` water: 3 (`$90:80CB`) with no gravity suit test; acid 2 (`$90:8219` → `$90:824C`, `$90:9E95`) with no gravity suit test either; lava (`$90:81C0`) 2, and 0 with the gravity suit (`$90:81DB` → `$90:820F`). FX types 8, Ah and Ch run `$90:8077` (RTS) and leave it as it was: the liquids' domain must carry it |
| the start slowdown | `$91:FB08`'s `$12`, worked out again for the pose she takes: the gravity suit gives `0A66` (`$91:FB0E` → `$91:FB3F`); otherwise the FX surface `195E` (liquid physics on) or the lava/acid surface `1962` against the **new pose's** bottom boundary (`$91:FB1D`..`$91:FB3D`): 3 in water (`$90:9E93`), 2 in lava or acid (`$90:9E95`). In the cache both are 0 on every frame of play, so cachecheck.py takes `0A9C` for it |
| run held | pad `8B` at N & the run binding `09B6` |
| handed over | `0A32` = 3 at N+1 with `0A2C` a pose (bit 15 clear): the super special "transition animation finished" took the frame's pose. On the 311 end frames on record it agrees with "an end, or an end unless a jump with `0A28` at N+1 not 4Bh, 4Ch, 19h or 1Ah outside the demo's `0A60` = E91Dh" (the 8 that gave way), and it is false on every other frame |
| the dash | from samus-movement's `dashing after her moves`, `dash began` and `dash lost` (its model: `dash_began` when the dash was off at the frame's start and her moves ran one, `dash_lost` when it was on or ran and is off at the end): off, on, began (began, dashing), lost (not began, dashing, lost), began and lost (began, lost), stopped (not dashing after her moves, lost). From the records alone: on when `0B3C` ≠ 0 at N and N+1; began when 0 at N and non-zero at N+1 (`$90:9796`, `$90:97CC`, in the movement handler, before the animation); lost when non-zero at N and 0 at N+1 (`$91:DE53`; also `$91:E655`, the pause screen's equipment change). Began and lost, and stopped, leave no trace in `0B3C` at the cuts (§Findings, "The dash's six values") |
| standing restarts | movement type 0 at N, pose 1 or 2, pad `8B` at N & the shoot binding `09B2` (`$90:A3AD`); samus-movement's `StandingAnimation::Restarts` |
| wall jump readied | samus-movement's `WallTest::Readied`. In cachecheck.py, from the records: the pose unchanged, a kick step, `0A96` at N+1 on it and at N neither on it nor one before (the kick step is reached no other way) |
| vertical speed | samus-movement's `vertical speed after her moves` where its model runs the frame; elsewhere `0B2E`.`0B2C` at N+1 read as signed, then negated when `0B36` = 1 (up), so a rise the pull took past zero (`FFFF.F400` rising, samus-ceres-push 989) is the small `+0000.0C00`, as samus-movement gives it and as `BMI` reads it. The original reads `0B2E` alone at `$90:A5AC` (`CMP #5`, `BMI`), right after the falling movement (`$90:A590` → `$90:9168`) and before the pose change: `0B2E`.`0B2C` holds the size and `0B36` the direction, so the test is the size's, whichever way she moves (root decision a) |
| heading down | samus-movement's `heading down` where its model runs the frame; elsewhere `0B36` = 2 at N+1. The two differ on a landing (as her moves leave her she heads down; N+1 shows none), where the landing's clip starts either way |
| sounds waiting | `(0648 low − 0645) & 0Fh` at N: library 3's queue, `$80:9158`. Read every frame from the sound domain's queue; not appearance State, no starting value (the engine's bridge gives 0 until the sound domain supplies it, gaps file) |
| cinematic, boss, special colours active | `1F51`, `179C`, `0A68` non-zero, as `FootContact` reads them (`$90:A404..A419`); `1F51` also for `SpinStarts` |
| shoot held, charge | `008B & 09B2`, `0CD0` (`AtTheDoor`, `$90:F471..F4A1`) |
| the frame's parts | her movement: the new state handler's normal, demo or elevator handler runs (§The harness). Preparation: the current state handler reaches `$90:EB02` (`$90:E6C3`, `$90:E70D`, `$90:E71C`). Palette opportunity: the pose-update PC `91eb88` hits (§Actions the opening reaches). First passage entry: `$84:8250`. Normal drawing: `$90:EB35` |

Which inputs samus-movement's model doesn't yet report is §Requests to samus-movement.

## Sources per entry

| Entry | Source |
| --- | --- |
| ClipPlays | `$90:801E`..`$90:802D` (the countdown: `DEC`, then `BEQ`/`BPL`, so 0 or below moves on), `$90:82DC` (the list `$91:B010` by pose, the byte at the frame), `$90:84E3`..`$90:8526` (a delay byte plus the buffer `0A9C`) |
| ClipControls | `$90:8324`'s table; `$90:84C7` (FEh nn: back nn bytes), `$90:84DB` (FFh), `$90:8344` (F0h-F5h: carry clear, the timer left at the countdown's 0); `$90:8315` (carry set: the timer from the byte at the new frame plus the buffer) |
| Breathing | `$90:8346` (F6h: `09C2` ≥ 1Eh, signed `BMI`); `$90:8315`; lists `$91:B298` (poses 1, 2) and `$91:B2A3` (27h, 28h) |
| ClipEnds | `$90:84B6` (FDh), `$90:839A` (F9h), `$90:83F6` (FAh, unused), `$90:848B` (FCh, unused): each sets `0A2C` and command 3, carry clear; `$90:8370` (F8h: not in the demo `E91D`, and `0A28` a ground jump, returns carry clear with no request; else installs the auto-jump handler `$90:E926`, samus-movement's, and jumps to `$90:84B6`); `$91:EB88`/`$91:EBAF` (the super special pose wins the frame) |
| WallJumpBranch | `$90:841D`..`$90:8489` (+1, +0Bh, +15h from the FBh byte; sounds 31h, 3Eh, 33h on library 1, `$80:9049`); `$90:8315` |
| HandOverSlowdown | `$91:EBA4`..`$91:EBC0` then `$91:F36E` (command 3: `0A94` += `0A9C`), after `$91:FB08` set the first hold with its own `$12` (the start's slowdown) |
| StartingClip | `$91:FB08`..`$91:FB8C` (pose = old pose: nothing; `0A9A` bit 15: kept; else frame and its byte plus the start's slowdown `$12`, `$91:FB0E`..`$91:FB56`), with `0A9A` from the pose's initialisation `$91:F468`'s table `$91:F4A2`: `$91:F4DC` (standing, shot direction up 0 or 9 from a previous pose's up: 1), `$91:F50C` (running from running: 8000h), `$91:F5AF` (15h/16h from 55h/56h: 1), `$91:F5EB` (85h/86h from F1h/F2h: 1), `$91:F624` (spin from spin or wall jump: 1), `$91:F9F4` (ball from types 4, 8: 8000h), `$91:FA56` (spring ball from 11h-13h: 8000h); the shot directions `$91:B629` byte 3 |
| StandingRestart | `$90:A3AD`..`$90:A3C7` (in `$90:A383`: poses 1, 2 with shoot held, `0A94` = 10h, `0A96` = 0), then the countdown `$90:801E` the same frame: the spec's restart's frames are 10h − 1 = 15 |
| WallJumpReady | `$90:9DB2`..`$90:9DD7` (in the wall jump check `$90:9D35`: `0A94` = 1, `0A96` = 0Ah, or 1Ah in 81h/82h), then the countdown `$90:8021` |
| SpinTurnedFar | `$90:9D55`..`$90:9D68` (`0A96` − 0Bh, or − 1Bh in 81h/82h, `BMI`), inside the wall jump check `$90:9D35`, in the movement of the frame that reads it, from `0A96` and the pose `0A1C` as that frame starts (§Findings, "Turned far from the frame's start"); the lists `$91:B384`, `$91:B391`, `$91:B39E`, `$91:B491` |
| FastFall | `$90:A5AC`..`$90:A5C5` (in `$90:A58D`, poses 29h, 2Ah, 67h, 68h: `0B2E` ≥ 5 signed, `0A96` < 5 signed: `0A94` = 8, `0A96` = 5), then the countdown the same frame: the fast fall's frames are 8 − 1 = 7; lists `$91:B34A`, `$91:B353` |
| RisingHold | `$90:8011`..`$90:8050` (poses 4Dh, 4Eh: `0B36` ≠ 2, `0A96` = 1 and `0A94` = 1 → `0A94` = 4, then the countdown): the rising frames are 4 − 1 = 3; list `$91:B326` |
| RunPace | `$90:84EF`..`$90:851D` (`0B3C` ≠ 0, movement type 1: the delay from `$91:B5D3`, or `$91:B5DE`'s list for `0B3F` with the booster); `$90:82FB` (every byte with bit 80h, so every control, goes to `$90:852C`: any control ends a lap); `$90:8538`..`$90:857B` (an instruction byte with run held, no booster: frame 0, `$91:B5D3`'s first byte) |
| BoostStages | `$90:857D`..`$90:85D8` (the word `DEC` of `0B3E`, `BIT #$00FF`; counter + 100h unless bit 0400h; `$91:B61F` the timers 1, 1, 1, 1, 2; frame 0 and the stage's first byte); `$90:9796`..`$90:97A6` (begun with the booster: `0B3E` = 0001h) and `$90:97CC`..`$90:97D2` (without: 0); `$91:DE53` (cancel: `0B3E` = 0 when `0B3C` ≠ 0); the boosting sound 3, library 3, `$80:914D` |
| CountedLapHold | `$90:8587` (the boost timer still non-zero after its `DEC`: `BNE` to `$90:85DA`, which returns the control byte), then `$90:830B`..`$90:8315`: the control runs from the dispatch table, and a control that returns carry set takes its hold from the delay list `[$00],y` plus `0A9C`, not from `$90:84E3`'s pace; `$90:8344` (F0h-F5h) leaves the timer at 0 |
| BoostingLap | `$90:85A6`..`$90:85B6`: the `JSL $80:914D` returns A from `$80:9155`, whose high byte (after `XBA` at `$90:85AA`) is library 3's queue count before the sound (`$80:9158`..`$80:9161`), or 3 when 6 or more wait (the early return keeps the sound in the high byte); that index picks both `$91:B61F` and `$91:B5DE` |

`cleanroom mirror` on the spec and these notes: 0 of 15 entries single-routine (§Scan).

### Breathing at 29, 30 and 31

The signed comparison at `$90:8349..834C` goes to the next shown step at 29 and
loops at 30 and 31. Both branches take the chosen step's hold plus slowdown at
`$90:8315..831E`. A bounded run of that source with invented holds 7 and 9 and
slowdown 2 gave 11 frames on the following step at 29, and 9 on step 0 at 30 and 31.
Fractions 0 and 65535 gave the same result. The warning's separate comparison reads
energy later in the frame. [Bank 90](https://patrickjohnston.org/bank/90/)

The installed `area-maridia` intervals ending at cuts 248 and 338 loop at 804
whole, and `samus-ceres-push` intervals ending at cuts 1086 and 1317 go on at 24.
None of the installed breathing steps reaches 29, 30 or 31 at both cuts. The
three boundary cases are from source execution.

## The importer: clips from the delay lists

The importer (outside the clean room) turns the animation delay table `$91:B010` (one pointer per
pose) into the spec's clips, keyed by pose and sprite.

| Original byte | Step | Size |
| --- | --- | --- |
| 00h-7Fh | a shown step, hold = the byte | 1 |
| F0h-F5h | `rest` | 1 |
| F6h | `breathe` | 1 |
| F7h | (drained: out of scope, the importer refuses it in the domain's poses) | 1 |
| F8h pp | `end-unless-jump` | 2 |
| F9h eeee gg aa GG AA, FAh gg aa, FCh eeee pp PP, FDh pp | `end` (the pose is samus-movement's `AnimationEnds`) | 7, 3, 5, 2 |
| FBh | `branch x y z`: the steps of the bytes 1, 0Bh and 15h after it | 1 |
| FEh nn | `again s`: the step of the byte nn before it | 2 |
| FFh | `again 0` | 1 |

Steps are numbered without the operand bytes, so the step map (step ↔ the original's frame
number) is the importer's: in the spin `$91:B384` the original's frames 0-12 are steps 0-9, then
10 (the kick, frame 0Bh) and 11. Marks: `kick` = the step of frame 0Bh in poses 19h, 1Ah, 1Bh,
1Ch, 83h, 84h and of 1Bh in 81h, 82h (in the wall jump `$91:B491` frame 0Bh is the spin
sequence's FEh, so its kick step is an `again`: readying there sets frame 0Ah and loops back to
frame 3, which is C-ready-walljump's case); `fast_fall` = the step of frame 5 in 29h, 2Ah, 67h,
68h; `rising` = step 1 in 4Dh, 4Eh. The paces: `$91:B5D3` (plain) and `$91:B5E8`, `$91:B5F3`,
`$91:B5FE`, `$91:B609`, `$91:B614` (stages 0 to 4), 10 holds each, the running clips' 10 shown
steps. Of the domain's 164 poses, the 78 whose clips end (an `end` or `end-unless-jump`) have no
kick, fast fall or rising mark and none runs, stands unaimed or is in a kept row (spec §1.5:
the end follows from the frame's start; checked in the scratch, 0 of 78 break it). Every `again`
and `branch` in the 253 lists lands on a delay byte (checked in
importer.py). The laps per stage, `$91:B61F`, are the spec's parameter, not content.

The picture importer uses that same map for sprite and strip rows. In the plain spin pose
19h, shown step 10 follows an operand byte, so indexing the picture rows by step number
would select the operand's row.

## Findings behind the spec's choices

- **Two slowdowns** (adversary 89, finding 1). The clip moving on adds `0A9C`, which water sets to
  3 whatever her suit; the pose's start adds `$91:FB08`'s `$12`, which is 0 with the gravity suit
  and otherwise tests the surface against the feet of the pose she takes. So in water with the
  gravity suit a started clip is `hold + 0` and a handed-over one `hold + 0 + 3`, and at a surface
  the two differ by whose feet are under it. The cache can't show it (`0A9C` is 0 on every
  frame): C-slow-*.
- **The fast fall reads the size** (root decision a). `0B2E` holds the vertical speed's size and
  `0B36` its direction, and `$90:A5AC` tests `0B2E` alone, so a fall's pose rising at 5 px a frame
  or more shows the fast fall picture: an unmorph's end that hands over the crouch in a rise, then
  a walk off a ledge into a fall's pose, carries the rise (samus-movement's `FollowingTheGround`).
  No record rises so fast in a fall's pose (the fastest 2.4000): C-fast-fall-rising.
- **The end before the pose** (adversary 89, finding 2; adversary 90, finding 1; the root's
  decisions). samus-movement's step reads `animation_ends` before it chooses her pose, and this
  domain reads the pose chosen. The spec restricts its inputs (§1.5) so that the end is a function
  of the frame's start (step, time left, clip); all 78 ending clips of the game allow it. The
  output is the end's kind (none, an end, an end unless a jump), not a `bool`: whether an end
  unless a jump hands over is samus-movement's, by its own pad chart (`$90:8370`'s test of `0A28`,
  which `$91:81EC` writes from the transition table before the movement; the collision writers
  `$91:E8B6`..`$91:EADD` never write 4Bh, 4Ch, 19h or 1Ah). The second half reads back whether
  it did (`handed over`), for `HandOverSlowdown`. The frame is then two calls: the end first, the
  rest with samus-movement's results (spec §6). Over the cache the end's kind from the frame's start
  is the original's on all 350 end frames (151 `end`, 199 `end-unless-jump`, 9 of them given way),
  each with a pose change, and none elsewhere.

- **Turned far from the frame's start** (adversary 101, F3). The original works it out in the
  wall jump check (`$90:9D55`), inside the movement handler, before the frame's animation: from
  `0A96` and the pose `0A1C` as they stand then. None of the domain's rules moves either before
  the movement (the animation and the pose change follow it), so they are the State and her
  pose at the frame's start, and the spec gives it ahead, as it gives the end. The step and clip
  a frame ends on, read the next frame, are the same values; adversary 101's prototype of the
  ahead read held the ratchet, the gate and every harness row. The compare is by step number
  (`BMI` on `0A96` − kick), so a later branch's steps count as past the kick
  (C-far-later-branch): in the wall jump `$91:B491` the space jump's and the screw attack's
  frames follow the spin's FEh at 0Bh.
- **The report's end** (adversary 101, F4). With the end and turned far both given ahead from
  the State and her pose's clip, the frame's own report needs neither: the spec's outputs are
  the State, the sound it asks for and the two values read ahead (spec §1.1), and the vectors
  hold the two apart (`ahead`).
- **One adjusted vector per parameter** (Jim, 2026-11-11). The domain's `Parameter` entries
  are five, each with a vector of its own values in the vector file's `rules` (a vector's own
  parameter values; the header gains it), worked by hand on invented clips:
  - `Breathing`, the threshold (1Eh, `$90:8346`): C-breathe-adjusted at 50, energy 40 goes on
    to step 3, held 9, where the game's 30 would loop;
  - `StandingRestart`, the restart's frames (15: the stored 10h, `$90:A3AD`..`$90:A3C7`, less the
    same frame's countdown): C-restart-adjusted at 24, the frame ends on step 0 with 24 left;
  - `FastFall`, the speed and the fast fall's frames (5 and 7: the stored 8 less the countdown,
    `$90:A5AC`..`$90:A5C5`): C-fast-fall-adjusted at 3.0000 and 11, a fall at 3.8000 jumps to
    the fast fall step with 11 left, where the game's 5 would let the clip play on;
  - `RisingHold`, the rising frames (3: the stored 4 less the countdown, `$90:8011`..`$90:8050`):
    C-rising-adjusted at 6, the frame ends with 6 left;
  - `BoostStages`, the laps each stage lasts (`$91:B61F`): C-laps-adjusted-began and
    C-laps-adjusted-up and C-laps-adjusted-boosting at 3, 2, 4, 1 and 3 laps (a dash begun:
    stage 0's 3 laps; stage 1's last lap ends: stage 2 with its 4; boosting, its last lap ends:
    stage 4 with its 3).
  The root made the first four parameters (2026-11-11): their numbers already sit in the model's
  tuning, and the goal is that each behaviour can be adjusted. The cold-read round (#735) states
  the three holds as the frames the step shows, the setting frame included, so a tuner's number
  is what the player sees: the original stores one more and counts it down the same frame
  (`$90:801E` runs after each writer). The reference values are unchanged in effect (16, 8, 4
  stored; 15, 7, 3 shown), and so are the three adjusted vectors' expected States; their rules
  are now 24, 11 and 6 frames.
- **A dash lost after the animation.** `$91:DE53` is called from the movement handlers (before the
  animation: `$90:A3D0` standing, `$90:A551`.. the other halts, `$90:E5E9` the wall stop) and from
  the pose change's speed effects (`$91:EC76`, `$91:EC8E`, `$91:ECD3`, after it). On record every
  loss read as "after" (`dashing` from `0B3C` at N): item-charge-beam 52 and chain-0013-92FD 210
  run the plain pace on the frame the dash goes, with the pose unchanged. A loss in a running
  movement handler before the animation (the wall stop) would make `dashing` false that frame (the spec's stopped);
  samus-movement's model must report `dashing` as of the animation's turn (§Requests).
- **The dash's six values** (cold-read round, #735). Beginning and losing are one lifecycle
  (spec §1.3's table). Every reachable combination of "dashing as the clip moves on" and "lost by
  the frame's end":
  - **began and lost** in one frame: on a running frame (`0A1F` = 1) with no dash, run held and
    no transition for the pad (the direction let go), the lookup failure `$91:82D9` →
    `$91:8304` gives running the command decelerate, keeping her pose (carry set, `$91:82E4`),
    or stop when her base speed is 0 (`$91:8332`, `$91:831B`..`$91:832D`); the running
    movement's `$90:9771`..`$90:97D2` begins the dash (`0B3C` = 1, `0B3E` = 0001h with the
    booster), the animation runs with it, and the pose change's command (`$91:EC16`: `$91:EC50`
    → `$91:EC76`, or `$91:ECD0` → `$91:ECD3`) cancels it at `$91:DE53`. The spin's
    initialisation turning round (`$91:F66F`) cancels in the pose change too. At the cuts
    `0B3C` is 0 at N and N+1, so the cached records can't tell it from off; samus-movement's
    model reports both flags (`dash_began` and `dash_lost` from its run state), and
    C-dash-began-and-lost works it on invented clips. Its trace on her State is the pace's hold
    as her clip moves on in the kept running pose, and every frame of such a deceleration with
    run held repeats it. Not reconciled with the records: the cache's decode reads these frames
    as off (`0B3C` 0 at both cuts), and the 18,233-frame match shows no difference, so on record
    none moved on to a shown step whose pace differs from the clip's hold, or none occurred.
  - **stopped**: a wall met in the running movement's X movement (`$90:E5CE` → `$90:E5E9`)
    cancels before the animation, so the clip moves on without the pace and the stage and laps
    are 0 by the frame's end (C-dash-stopped). The turn-around movements (`$90:A79E`,
    `$90:A7BB`) cancel before the animation as well, in poses that don't run.
- **The counted lap's hold is the clip's** (the cold-read round's question; `CountedLapHold`,
  a quirk). With the booster and laps left, `$90:8587` branches to `$90:85DA`, which returns the
  control byte to the dispatcher: an `again` takes its target's hold from the delay list
  (`$90:8315`), not the boosted pace that `$90:84E3` gives shown steps. The 16 counted laps on
  record (cachecheck.py) match it. Any control ends a lap: `$90:82FB` sends every byte with
  bit 80h through `$90:852C` (C-lap-at-rest, C-lap-count-rest).
- **The spin start's order.** `$91:F6B2`..`$91:F6C2` (right; `$91:F713`..`$91:F723` left) test
  the screw attack, then the space jump, then `0A9A` (already spinning, set at `$91:F634` from
  the old movement type 3 or 14h), then the cinematic: the space jump sounds before the
  "already spinning" test, the screw attack after it (`$91:F74A`), and only the plain spin
  checks the cinematic. Spec `SpinStarts` states the order once.
- **Sounds waiting and the queue's allowance.** The count is the sound domain's, read each frame;
  nothing in appearance starts it. The allowance each request carries (6 or 15, the `$80:9049` /
  `$80:914D` caps) is part of the request; whether the queue admits it is audio-transport's
  `OfferAcceptance`. No appearance rule reads the answer: the boosting lap reads the count before
  its sound, whatever the queue does with it.
- **Initialization is a part of its own.** Initialise Samus (`$91:E00D`) is called from
  `$82:8014` and `$82:8057`, game states 6, 1Fh and 28h (loading), where none of her work, item
  controls, palette opportunity or drawing runs; the spec's part sets the whole State and the
  cannon's reset is one consequence of it.
- **The boosting lap reads the sound queue.** At counter 4, `$90:859D`..`$90:85A6` queue the
  booster's sound through `$80:914D`, which returns with A's high byte the library-3 queue count
  (`(0648 − 0645) & 0Fh`), so `$90:85AA`'s `XBA : AND #$00FF : ASL` indexes `$91:B61F` and
  `$91:B5DE` by it: 0 on all 5 records (boss-phantoon 187, samus-shinespark-* 50), giving
  `0B3E` = 0401h and the first lap's frame 0 held stage 0's first byte (3). X picks only that
  hold and the timer (`$90:85C3`..`$90:85D2`); the lap's later delays come from `$90:84E3`, which
  reads the stored counter `0B3F` = 4 (`$90:8507`..`$90:850F`): the boosting pace (boss-phantoon
  187 → 188, 0301h → 0401h; mutant A of adversary 91 fails 180 harness frames). With 6 or more
  waiting (the early return at `$80:9164`) the high byte is the sound, 3. With 5, X = 0Ah reads `$91:B629` (the pose
  definitions) as the timer and `$91:B5E8`'s bytes as a pointer: the domain gap notes.
- **The turn's end gives way.** `$90:8370` returns carry clear with no super special request when
  the pad's pose `0A28` is a ground jump, so the frame rests on the F8h byte with the timer at 0,
  and the pad's jump is the pose change (samus-screw-attack 243, 315, 387, 495, 531, 675 and two
  more). Outside a demo it also installs `$90:E926` (jump counted pressed next frame), which is
  samus-movement's "landed or ended the frame before". In the demos (`0A60` = E91Dh) it always
  hands over.
- **No-op steps rest with the timer at 0.** F0h-F5h return carry clear, so the countdown's 0
  stays and the next frame's `DEC` gives FFFFh, `BPL` fails and the frame moves on: one frame,
  whatever the buffer (6 on record: chain-0012-91F8 982, chain-0057-9FBA 232, 241, 251,
  chain-0059-A293 147, terrain-quicksand 1). An end step likewise leaves 0.
- **The super special path skips `$91:F404`'s same-pose test** but `$91:FB08` makes its own, and
  `$91:F36E` adds the buffer whatever `$91:FB08` did; the inputs' domain never ends a clip without
  a pose change.
- **Riding the elevator** (`$90:E8EC`) runs the animation but no pose update; the pose doesn't
  change on it, so no rule differs.
- **The arm cannon skip.** `$91:F4DC` tests the shot direction byte (`$91:B629` + 3) for 0 or 9,
  which the turns' FAh fails: so a turn aimed up isn't "aimed up" (spec `StartingClip`).
- **Time stopped, message boxes and the pause** stop the main loop, not the animation's rules:
  the frame count `05B6` doesn't advance, and the frame a message box closes runs only the PLM
  phase's tail (item-charge-beam 694: the counter advances, Samus doesn't run).

## The harness (for the integrator)

- **Frames:** each pair of consecutive `R` (quiescent) records of every row: an `O` record is
  mid-frame. Skipped, by name and never by outcome:
  - not a frame of play: game state `0998` ≠ 8 at N, or at N+1 neither 8 nor 9 (9 is a door's
    start: her frame runs first, then the door, so it is compared: 8 on record), or the new state
    handler `0A44` at N not one that runs the animation (`$90:E725` normal, `$90:E7F5` and
    `$90:E833` the demos,
    `$90:E8EC` the elevator, and `$90:E8AA` the Ceres escape's, which calls the normal handler
    (`JSL $90:E725` at `$90:E8B0`) and then runs the escape's timer) — 1,506;
  - the frame count stalled: `05B6` equal at N and N+1, unless it moved from N−1 to N (message
    boxes, the item fanfare) — 2,796. The pair where it first stalls is the frame a message box
    opens: her frame runs, then the box (the PLM's message box waits inside the frame), so it is
    compared — 14 on record, each moving her animation on (item-morph-ball 816, item-charge-beam
    295, 901, item-energy-tank 239, item-reserve-tank 111, 657, 1211, item-plasma-beam 145,
    item-wave-beam 36, chain-0043-9AD9 416, chain-0163-A890 27, chain-0234-D51E 152,
    samus-bomb-jump-vertical 54, samus-square-slope-reserve 36);
  - a message box ended the frame: `05B6` equal at N−1 and N (the pair after a stall) — 5;
  - a pose outside the domain at N or N+1 (not in the pose map: x-ray, grapple, shinespark,
    knockback, drained, crystal flash, the Draygon grab, the appearance) — 1,688.

  A step that doesn't decode (a frame number on an operand byte) is a harness defect: none.
- **Decoded:** the State from record N, the inputs as §Inputs.
- **Compared at N+1:** `0A96` (through the step map of the clip of the pose at N+1), `0A94`,
  `0B3E`. Per frame over the cache: 18,233 of 18,233; null 506. Of them, 2,001 are the Ceres
  escape's (samus-ceres-push, samus-input-poses: `$90:E8AA`), 14 the frames a message box opens
  and 8 the frames a door starts (area-maridia 22, area-norfair 119, boss-kraid-defeated 1089,
  chain-0014-96BA 221, chain-0097-ACF0 662, chain-0106-AD5E 481, chain-0224-D0B9 200,
  samus-input-poses 250).
- **Mask:** the boost (`0B3E`) on frames where it changes with no dash: `0B3C` 0 at N and at
  N+1, so no dash at N, none beginning and none lost, and `0B3E` differing from N to N+1. No rule
  of the animation changes it then. Writer: the shinespark's (S3) end of the shine, which clears
  counter 4 with no dash (terrain-quicksand 156 → 157, at the morph). 1 frame. The shine charge's
  timer `0A68` is the glow's and writes no boost: the 517 frames it is non-zero on match unmasked
  but that one.
- **Outputs not compared yet:** the end's kind (samus-movement's harness reads it as
  `AnimationEnds`; on record it is checked against the hand-over above),
  `turned far` (read ahead from the State and her pose's clip; samus-movement reads it), the sounds (until the sound
  domain's request stream exists: spin 31h, space jump 3Eh, screw attack 33h on library 1;
  speed booster 3 on library 3).
- **Per-behaviour attribution** (frames on record that take each rule, cases.py): the time runs
  down 18,233, a shown step reached 4,581, again 500, rest 6, breathing loops 31 and on 2
  (samus-ceres-push 1085, 1316), ends 341 (151 `end`, 190 `end-unless-jump`) and 9 that gave way,
  branches 13 (9 plain, 4 screw attack; space jump: 0), a pose taken 4,205 (1,964 kept, 102 from
  step 1, 2,139 from step 0), restarts 29, readied 39, fast falls 4, rising holds 20 (boss-phantoon
  11, chain-0059-A293 1, samus-ceres-push 8: her pose the same and rising at N+1; the 12 outside
  the Ceres escape are the ones samus-movement's heading down brings into play in the harness, and
  record N+1's direction gives 19 more, all landings), plain pace 760 and 58 laps, boosted pace
  715, dashes began 96 and lost 109, stages up 50, laps counted 16, boosting laps 5 (all 0
  waiting). Vectors only: the slowdown (`0A9C` is 0 on every frame of play in the cache),
  submerged, the space jump's branch, sounds waiting other than 0, a fall's pose rising at 5 px or
  more.
- **The harness cases** (recorded frames that read a game clip, compared through the importer's
  clips; each rule's constructed vector carries it): FastFall chain-0232-D5A7 224, 230,
  samus-grapple-release 254, samus-shinespark-up-left 394 (C-fast-fall); BoostingLap boss-phantoon
  187, samus-shinespark-left 50, -right 50, -up 50, -up-left 50 (C-boost-quirk-0); WallJumpBranch
  samus-screw-attack 73, samus-walljump-16 57, -22 63, -28 69 (C-branch-screw), chain-0043-9AD9
  61, 192, 205 (C-branch-spin); WallJumpReady boss-phantoon 3, chain-0014-96BA 50,
  chain-0043-9AD9 22, 36 (C-ready); ClipEnds gave way samus-screw-attack 243, 315
  (C-end-gives-way); rests chain-0057-9FBA 232, 241 (C-rest); breathing area-maridia 247, 337
  (C-breathe-loop); breathing on samus-ceres-push 1085, 1316 (C-breathe-on; the Ceres escape's
  handler); StartingClip from step 1 boss-phantoon 2, 61, chain-0014-96BA 20
  (C-spin-from-spin and the aimed-up rows); BoostStages up area-maridia 13, boss-phantoon 127, 152,
  172; laps counted samus-shinespark-left 72, 93 (C-lap-count); RisingHold boss-phantoon 570
  (4Eh, the first hold of its rise) and chain-0059-A293 298 (4Eh) (C-rising): each holds, her pose
  the same and rising at N+1 and step 1 kept with 3 left, so samus-movement's heading down and
  record N+1's agree (not down). A landing from a straight jump (boss-kraid-defeated 297, 315)
  passes the hold's test by record N+1's direction but not by samus-movement's heading down, so it
  is no case. Checked in a scratch run of the harness with heading down from samus-movement's
  model and this note's frames (the Ceres escape's handler, the frame a message box opens, the
  frame a door starts): both hold, all 18,233 frames match (stage and laps 18,232, 1 masked), and
  the hold's exercised frames are 20. RunPace laps boss-kraid-defeated 988, chain-0012-91F8 638
  (C-lap-plain).
- **Null model:** nothing changes: 506 of 18,233.
- **Free run:** from a seed frame carry the four State words and take only the inputs; re-seed at
  each skipped stretch. A free run through samus-movement's model needs its outputs (§Requests).

## Requests to samus-movement

Answered in samus-movement's spec (§1.4 there, its round 18; its decode notes, "Round 18's
amendments", give the sources). Its step reports `dashing after her moves`, `dash began`, `dash
lost`, `handed over` and `heading down`, and from its round 19 `vertical speed after her moves`
(signed, as her moves leave her, beside `heading down`), besides `StandingAnimation::Restarts`,
`WallTest::Readied` and its pose, and its `AnimationEnds` takes the end's kind as its input and
gives way on an end unless a jump when its pad chart's pose is a take-off aimed forward (4Bh,
4Ch) or a spin (19h, 1Ah). The harness's decodes above agree with those outputs on every frame
these rules read: samus-movement's `dashing after her moves` differs from "`0B3C` at N, or a dash
began" only where her moves end the dash, and while running at the frame's start that is a wall
stop alone, whose frame hands her `AgainstWall`, so the clip the frame ends on starts anew
(`StartingClip`) and the stage goes to 0 as the dash is lost either way. `heading down` is `0B36`
= 2 at N+1, and `handed over` the decode above.

## Sources for appearance beyond clip timing

The body and chest draw at `$90:85E2` through `$90:8A4B`, with tile uploads at `$92:8000`.
The palette writers include the suit at `$91:D6F7`, visor at `$91:D83F`, screw attack and
booster at `$91:D9B2` and `$91:DA5C`, and hurt flash at `$91:D8A5`.

## Stride, spin and passage sound opportunities

### Sources and existing interface

`FootContact`: `$90:A3E5` running dispatch moves X/Y first, then `$A3EE..A3FF` reads
`0A96` and exactly `0A94 == 1`; contact content is the nonzero low byte at `$90:A424`
indexed by that animation frame. Import this as a contact-step set through `Imported::frames`,
not a new execution table or numeric movement code. `$A401` requests graphics before sound
suppression; `$A404..A419` checks `1F51`, `179C`, `0A68`, then `0B3E & 0400`.
$A41B/A41E asks for sound 6 in library3, cap 6 (`$80:914D`). The sound suppressors have
no effect on the already-run graphic request. The step, the time left and the stage it
reads are the State as the frame starts, and Running is her pose as the frame starts (spec
§1.3): the stride runs before the frame's pose selection, so her pose after is not the
contact-phase pose. The contact opportunity must be captured where running movement has
executed, before the appearance update. A resulting sender write comes too late.

`SpinStarts`: `$91:F624..F757`, the spinning pose initialisation. Old movement `0A23`
spin or wall jump sets a first-step skip, which suppresses plain/screw spin-start but not
SpaceJump. Surface/gravity checks precede item selection. Plain right $F6C6/F6CE and
left $F727/F72F reject cinematic `1F51`; SpaceJump $F6D4/F6D7, $F735/F738
does not reject cinematic or a continuing spin. ScrewAttack $F74A/F752 rejects the
step skip, not cinematic. Sounds 31/3E/33 in library1, cap 6. These are not `$90:8455`,
which is the already-modelled WallJumpBranch control. `$90:F376` belongs to command14,
whose `$F34F` facing test makes it unreachable for ordinary valid pose facing; it is not
a generic native spin-start producer. The new selection opportunity uses typed Figure,
items and Liquid inputs; no new animation progression or motion. `StartingClip` remains
sole owner of the animation start. A continuing spin's sprite-only selection is a useful
non-M0 test: SpaceJump may sound while plain and ScrewAttack do not.

`SpinEnds`: normal draw `$90:EB35`, after body/projectiles and `$EAB3`, calls `$F576`.
`$F5A8..F5CB` reads previous movement `0A11` and current `0A1F`; prior spin/wall and
current neither asks sound 32, library1, cap 15. `0A11` is a separate retained preparation
snapshot, NOT `Samus.previous: PoseRecord`, which the decoder maps from 0A20/0A22/0A23.
It is her appearance State's kept action (spec §9.1); current movement is her pose after.
Her pose as the frame starts cannot substitute for it on a frame without preparation. Model output
is a pure semantic decision, with no acknowledgement, animation update or motion step.
Drawing can repeat this decision if remembered movement remains unspun; the sender retry
itself never invokes it. The engine must call it on each real normal drawing opportunity.

The draw call is at `$90:EB45`. The offer at `$90:F5CB` reaches the library-1
entry `$80:9021` with allowance 15. The queue computes its length from the wrapped write
and read indices, then rejects length at least the allowance at `$80:905D..9060`.
Independent source execution with the same invented queue for both end occasions
appended the drawing request at lengths 6 through 14 and left length 15 unchanged.
[Bank 90](https://patrickjohnston.org/bank/90/) · [Bank 80](https://patrickjohnston.org/bank/80/)

In `chain-0106-AD5E` at cuts 278 → 279, Samus changes from spinning to aiming in
the air and keeps falling. The Samus queue grows from six to seven, with its read
index unchanged and one `SpinEnded` appended. Cuts 291, 332 and 385 end the same
kind of interval with the same queue change.

`AtTheDoor`: `$90:F471..F4A1`, invoked by `$84:8250` on first Quieting entry.
Current movement `0A1F` spin/wall asks 32 regardless of pad/charge. Otherwise shoot
released (`008B & 09B2 == 0`) and `0CD0 < 0010` asks 2. Both library1, cap 15.
The comparison is signed; the supplied clean charge domain0..32767 excludes negative words.
This first-entry request precedes the sound hold and is distinct from the same work's draw.
R1 owns the first-entry opportunity; S5 owns selection of the Samus sound.

### Native prefix evidence and admission

Row `chain-any-0003-DFD7`, pinned lsnes recovered cache, native Requested cuts0..183:
contact producer queue changes at10,64,74,131,141,151,164,174 in cut0->183.
The actual preceding native seed has no library3 pending queue or outstanding ACK; it is
Running on a contact with1 frame left. Seed->cut0 admits a NEW Footstep, and cut0 then
holds its outstanding ACK. Cut0 is not the seed; these two windows must not be conflated. SpinStarts changes library1 queue at16
and80, both plain spin poses from Running, no items/gravity/submersion/cinematic.
SpinEnds queue changes29 and81. The second sound is sent at86/87; those sender writes do
not define its appearance trigger. AtTheDoor asks SamusSilence183. All 13 new requests are
supported by independent semantic queue comparison over 183 cut transitions: reference
183/183, no-request model170/183. This is a per-frame localiser, not an engine free run:
movement/pose inputs are observed at their real cuts. Sender state/replies are not predicted.

evidence.py independently checks every cut0..183: `1F51`, `179C`, `0A68`, `0CD0`,
`0DC0`, `0B40`, `05D1`, `0943` all zero; area `079F` is Ceres exclusively and
`0B3E & 0400` never set. dry.py checks both liquid surface branches against Samus's
top, gravity and liquid-disable input: dry 184/184; SpaceJump/ScrewAttack/gravity absent 184/184.
These predicates validate the observed admission; production must validate the native
seed/restoration and preserve the owner restrictions, not inject false values at each cut.
Engine State currently lacks cinematic/boss/special-colour and retained charge/echo controls.
They require typed owner inputs or a validated bounded inactive capability; broad support
cannot come from constants in the bridge. The clean SpinEnds decision itself accepts all
supplied movement pairs; its output must not be disabled by engine capability admission.

Neighbouring `$F579..F58E` consumes retained charge-resume `0DC0` and may request 41;
`$F591..F5A4` cancels an echo in `0B40` with sound 25 when boosting stops;
`$F5CF..F5E1` may retain charge resumption for an unspin at charge>=16 with shoot held.
`$F5E4..F638` contains debug and Zebes time-up. They are not implemented by this amendment.
Admission must establish their inactive owners, including no time-up event (event0E) and
no debug state; `0943 == 0` alone is Ceres escape admission, not proof of Zebes event0E.
family157.py separately verifies `D821 & 40 == 0` on all 184 cuts0..183 (event0E
through `$80:8233`, events at `D820`). Native admission for this neighbour is proven.
The decode must check the event bit at seed/restoration as well as retained charge/echo;
a future owner supplies their outputs/state changes before admitting an active restore.

### Graphics and comparison

Ceres `$90:ED91` dispatches contacts to `$EE64`; common graphics return unless boost
stage byte equals04. With admitted unboosted dry Ceres the graphic request changes no
atmospheric memory or OAM. This proves a real zero-effect graphical opportunity, not a reason
to suppress graphics with a sound flag. Active boosting dust and non-Ceres liquid contacts
stay part2; the contact output remains separate so its owner can run them. Compare whole
`samus.animation`, atmospherics and OAM on admitted M0, and semantic request families at
producer opportunities. Do not mask a graphical slot merely because sound was suppressed.

The other M0 library3 requests at 57/124 are SamusLanded, not CeresDoorOpening:
door_inventory.py reads each newly admitted queue slot at the prior next-index and
identifies the shared landing/wall-jump cue; landing_inventory.py proves both are ordinary
landings from NormalJumping to Landing(Jump), not wall jumps. Source `$91:F010` calls
`$F046`, and `$F08F` asks for the landing cue, library3, cap 6. `$F078..F09D` selects hard
landing when the signed whole speed is at least 5; otherwise the subpixel speed must be
nonzero ($F082/F085) for the shared soft cue, even when whole speed is nonzero.
Without that fractional word, the soft branch also skips graphics. Cinematic
suppresses sound; graphical landing still runs at `$F0A1`. M0 admits the soft cue at 57/124.
The actual pre-stop speed is movement-owned; current M1 Outcome publishes that speed but
no landing/Met event or semantic sound, so these requests require an owner extension.
`Met::Floor` is currently private to movement resolution; remembered landed-or-ended jump
history conflates distinct causes and cannot be used as an admission event.

At 157, family157.py and door_inventory.py identify CeresDoorOpening against the
newly admitted queue slot and source `$A6:F6C0`, the single B8 cue. It is neither footstep
nor impact, and has no B8 variant at 57/124. Firing at 157 belongs to weapons.
The audio driver's replies remain U1: these opportunities cannot produce them, and exact
native sound-State equivalence is not claimed here.

### Vectors and checks

Vector source alias `M0` names row `chain-any-0003-DFD7`. The 47 `[[opportunity]]` cases (§The whole-frame
update) supplement the animation vectors. Each compares
semantic sounds, independent graphical contact and the whole State the frame leaves: a contact
or selection case is a frame with her movement, so its clip plays (on invented clips); a drawing
or passage case leaves the four animation quantities unchanged. Recorded guard cases use
invented content, never copied contact tables or clip holds, so their `after` animation is the
invented clip's, not the record's.
reference.py: existing98/98, opportunities45/45, native183/183 versus null170/183.
Contact vectors supply the actual retained stride stage, with matching before/after State:
stage 3 requests Footstep, stage 4 suppresses its sound while preserving graphical contact.
Two composition checks retain contact plus spin-start and WallJumpBranch plus SpinEnded
requests, graphical contact and all four final animation quantities, with at most one update.
Eight planted faults are caught: drawing advancement fails C-end-frozen on time left;
aggregated contact loss fails C-contact-and-start on contact; treating stage 3 as boosting
fails C-contact-stage3 on its sound. Five further decision faults are caught: wrong contact frame, graphics suppressed with sound,
plain continuation sounds, spin-to-wall wrongly ending, and charge threshold 15 instead of 16.
Observer artifacts live in $TEMP/collab/night-20261115/appearance-spec/.

The old animation code has no generic producer counterpart; this amendment does
not rebuild part2 rendering.


### The prepared movement snapshot and boundary accounting

The kept action is appearance State (spec §1, §9.1): it carries over every frame that skips
preparation, so it is memory, and the State holds all she remembers.
The sole explicit writer in inspected banks is $90:EB2D/EB30: copy the current word
`0A1E` (facing/movement) into `0A10`; `0A11` is its movement byte. Current-state preparation
calls this from normal `$E695` at `$E6C3`, demo `$E6C9` at `$E70D`, and locked `$E713`
at `$E71C`. It follows input/projectile effects and precedes ordinary motion/new-state pose
selection. Pose-change history `0A23` is a different writer/lifetime, often refreshed to the
current action before drawing. Normal `$F576` reads the prepared snapshot; neither it nor
the extra body-only inanimate draw updates it. A locked current-state preparation still
refreshes it even when animation/motion do not run. Current-handler RTL and Quieting work
that bypass preparation retain it; do not key the refresh to a general frozen-animation flag.

drawing_snapshot.py reads the actual preceding any-boundary/0003.record and all native
cuts0..183. The snapshot recurrence is184/184: refresh at actual ordinary preparation through
182 and hold at183. At29 and81 prepared movement is SpinJumping, while current and pose-change
history are NormalJumping; using0A23 instead gives exactly2 missed unspin opportunities.
The next preparation at30/82 captures NormalJumping. Seed/0/182/183 all retain Running; the
first passage's normal drawing is frozen and does not fabricate another preparation.

The selected S5 producer windows are: cut0->183 has13requests (8Footstep,2PlainSpin,2SpinEnded,
SamusSilence183); seed->182 has13 (9Footstep includingcut0,2PlainSpin,2SpinEnded);
seed->183 has14 including first-entry silence. Seed library3 queue and ACK are empty before
its genuine cut0 Footstep admission. These counts exclude the separately owned landing57/124,
Ceres opening157 and firing157 families. snapshot_reference.py exercises capture-after-earlier
effects, hold, locked preparation, repeated normal drawing and body-only inanimate drawing;
pose-history substitution and frame-start substitution faults fail their named cases.

**Her action at the preparation is her pose's as the frame starts** (spec §1.5). The movement
word `0A1E` is written only by Initialise Samus (`$91:E132`) and pose initialisation
(`$91:F433`, `$91:F468`). Its callers, from banks `$82`, `$90` and `$91`: her pose update
(`$91:EB88`, `$91:F404`) and the hack handler (`$90:E12E`, from `$90:E738`) in her new state
handler; Samus commands, item pickups, making her face forward, the crystal flash, Draygon's
grab and release and the drained controller, run by enemies, PLMs or her new state handler;
equipment changes on the pause screen; demo setup; and the x-ray scope's pose input handler
(`$91:FCAF`). Game state 8 (`$82:8B44`) runs only the debug and palette-object handlers before
her current state handler (`$82:8B58`), and that handler reaches the preparation after her
pose input handler, suit palette index, acceleration, block-inside handling and HUD/projectile
handling (`$90:E6B0..E6C0`). So within a frame only the x-ray scope, outside the domain's
poses, changes her action before the preparation, and every other writer's change shows in
the record the frame starts from. Bank `$94`, run from the same handler, only reads her pose
(`0A1C`, `0A1E`); bank `$9B`'s one writer, `$9B:B3A7`, sets the death pose, outside the
domain's poses. This is a reading of the bank logs' callers, not checked
callee by callee for an indirect pose write.

## The whole-frame update

MODEL §1 decision 35 compares owners' State and output bytes at each NMI cut and leaves
intra-frame bus timing to T1. The spec therefore states the domain as a direct update of one
frame: the four animation quantities, cannon readiness and the three colour-sequence quantities
the frame leaves, with the frame's outputs. It exposes none of the original's query points and no
resumable part-frame update. The catalogue holds 22 entries.

**Values read part-way through the frame, as whole-frame outputs** (spec §1.1):

- *The end and turned far*, read by samus-movement before its step: the read-ahead (spec
  §1.1), one query of the State and her pose's clip as the frame starts, not a partial frame:
  it changes nothing, and the frame that follows gives the same values. A query, because the
  frame needs her pose at its end, which samus-movement's step picks after reading them.
  Evidence: §Requests to samus-movement; the harness reads both from record N.
- *Graphical contact*, read by part 2 for the stride's splash or dust in the same frame: the
  stride's contact opportunity. Evidence: §Stride sources, the contact read sits after her
  running movement and before the animation update, and reads the frame-start step and time
  left (the update has not yet run).
- *Cannon may follow*, read by the picture of her gun later in the frame: the delay as the
  frame's item controls leave it. Evidence: §Cannon sources, controls at `$90:DCDD` in the
  normal and demo handlers, the drawing read at `$90:C5C4..C5F7` after them in the same frame;
  chain-0059-A293 428 to 430.
- *Colour sequences*, read by drawing and palette upload later in the frame: the three
  quantities as the frame's palette opportunity leaves them. Evidence: §Ordinary dry palette
  preparation, the opportunity sits between the selected-pose work and Health Maintenance, and
  video and colour transitions read later.
- *The frame's sounds*, read by the sound domain: one ordered list (§9.2), the stride's, the
  animation update's, the spin start's, drawing's; a passage's first entry adds `AtTheDoor`'s
  before drawing's. The order is the frame's own: the stride's contact in running movement
  (`$90:A3E5`), then the current clip's play, where `WallJumpBranch` and `BoostStages` ask, then
  the selected pose's initialisation (`$91:F624..F757`), then normal drawing (`$90:EB35`), as
  §Stride sources gives them; `AtTheDoor`'s request precedes the sound hold and that frame's
  drawing.

No other domain reads a value of this domain between those points: the HUD's early mini-map
reads samus-movement's position, not appearance.

**One set of inputs.** Each fact of the frame is one input (spec §1.3), read by every rule that
needs it: the figure, the items, submerged and cinematic among them. Her pose is two inputs
only because the pose as the frame starts and the pose she ends it in are different values (the stride and the preparation come before
samus-movement's pick, drawing and the palette opportunity after it). The stride's step, time
left and boost stage are the State's, not inputs. The palette opportunity reads no position: the original's bottom calculation enters only the surface comparisons, which the
water and lava levels already stand for (§Sources and exact mapping), and the arm holds the
same outcome whatever the position. The spin sounds are one set of requests that
`WallJumpBranch` and `SpinStarts` both ask for (spec §9.1). The appearance State holds the kept
action (§The prepared movement snapshot), and has a starting value (spec §1.6, §State).

**Harness note.** The comparison is per frame, from record N to record N+1 (§The harness),
with the masks named there. No vector compares part-frame work. Indexed replay cites
`ClipPlays` and `AtTheDoor` from this domain. The kept action is `0A11` at N+1 through the
movement-type map; the harness doesn't compare it yet, and a case that draws reads it from the
carried State, never from record N+1.

The [vectors](../../../../scenarios/vectors/samus-appearance.toml) cover clip changes, combined
movement and drawing, sound opportunities, cannon selection and palette histories. Use
C-branch-and-end and C-contact-and-start for the order within a turn. C-initialize starts
with every retained quantity changed. C-cannon-drop-after-change distinguishes the item at
the controls from the frame-end selection.

## Cannon selection readiness

### Responsibility and the observed seam

Appearance owns readiness because the visible effect is the cannon retaining its former
open/closed disposition while a new HUD item is already selected. HUD owns selection and
one-shot mode; its `Switching` entry explicitly leaves effects to weapons and her look.
The uncharged power-beam contract owns firing eligibility, not this visual delay. Neither
ordinary animation playhead changes nor a switch event determines readiness.

The canonical retained lean cache was recovered from
`lockstep-cache-5663de2c4b548c68.tar.xz.enc`, SHA-256
`4101a60be21f26718004c607e7b031a3ac3ac934864c1f22235465e377c41b7f`.
Watching 63 rows / 40,898 records found 129 selected-item changes, 239 ready/not-ready
transitions and 171 changes of cannon open state, but no one-shot-mode-only record transition.
This watch precedes the source derivation. On `chain-0059-A293`, the HUD selects missiles at
429 while the cannon is still closed; at 430 readiness returns and its open disposition changes.
Changing to super missiles at 431 waits again, though both items need the cannon open.
`boss-kraid-defeated` 800..802 demonstrates that an intervening NMI can leave readiness alone.
The opportunity count comes from independent watched control execution, not a final pose or
a frame counter that may cross a lag cut at another point.

### Sources by entry and RAM mapping

- `CannonItemDelay`: `$90:C4B5..C534` observes the starting item in `$12`, then compares the
  final HUD item at `$C519..C51E`. Changed identity stores 1 at `$C531..C534`; unchanged
  identity advances the retained quantity, stopping at 2, at `$C520..C52C`.
  `$90:DCDD..DCED` performs this observation only when her HUD controls run and she does
  not face forward. The normal/demo callers are `$90:E695` and `$90:E6C9`; frozen time is
  checked after the observation, so it is not itself a readiness suppressor.
  Discovery release at `any-intro-4323:128` runs this opportunity under recorded control.
  Readiness is already zero delay on both sides of that cut.
  `C-cannon-item-controls-without-animation` starts with an invented nonzero delay to
  distinguish advancing it once from skipping it or advancing it twice.
- `CannonReadinessReset`: `$91:E00D..E027` initializes Samus for starting at Ceres/Zebes or
  loading a demo, clearing `$0A02..0E0B`, including the readiness word. Pose initialization
  at `$91:F433..FB07` is a different operation and supplies no reset of this quantity.
- *Cannon may follow* (the frame's output, spec §1.1 and §10): `$90:C5C4..C5F7` reads
  readiness before the selected HUD item, while the cannon is not already opening/closing,
  later in the frame than the controls. `$90:C5EE` compares against ready; when readiness is
  absent it does not change the open disposition.

| Semantic quantity | Source | Validation-only encoding |
| --- | --- | --- |
| selected item identity | `$09D2` | none 0, missiles 1, super missiles 2, power bombs 3, grapple 4, x-ray 5 |
| one-shot selection mode | `$0A04` | independent of identity; zero or the selected item's encoding |
| eligible opportunities remaining | `$0AAA`, word | `2 - source_word`, for source states 0..2 |
| cannon may follow selection | `$0AAA` read at `$90:C5EB` | ready exactly when source word is 2 |
| source open disposition, observed only | `$0AA6`, low byte | separate from readiness; cannon animation/draw remains downstream |
| physical select/cancel evidence | `$008F` against `$09BA` / `$09B8` | newly pressed physical masks; decoded independently of readiness |

No native gate or later expected readiness is a production initializer. An initial current
readiness owner must be admitted from an independent initial observation or the actual clean
initialization output, and then carried. The accepted bounded Drawing source projection's
reached ready branch is insufficient to initialize the delay histories. The source word is
incidental storage; the clean quantity is the remaining number of eligible control observations.
The model decides its representation and updates. Source branches belong here, never in an adapter.

### Vectors, reference proof and limits

The `cannon_readiness` table supplies 14 constructed and five recorded histories, each a
sequence of frames (§The whole-frame update).

| Recorded vector | Preceding record | Compared record | Witness |
| --- | --- | --- | --- |
| `R-cannon-select` | chain-0059-A293 428 | 429 | changed item waits |
| `R-cannon-follow` | chain-0059-A293 429 | 430 | unchanged next controls become ready |
| `R-cannon-same-item` | chain-0059-A293 20 | 21 | actual same-item control event does not restart delay |
| `R-cannon-lag` | boss-kraid-defeated 800 | 801 | no performed control observation; delay remains |
| `R-cannon-deselect` | area-maridia 255 | 256 | changed identity to none waits |

Private observer evidence lives at retained-time-479/cannon-readiness-observer/:
OBSERVATIONS.private.toml, RECORD-PROOF.private.toml, watch.py, reference.py and
prove_records.py, the record proof. The whole-frame reference (§The whole-frame update)
agrees with all 19 histories, and its cannon faults (a switch event restarting the delay, a
drop restarting it, the frame-end selection in place of the controls') each fail.

The carried scoped reference agrees on 26,608 observations over 63 contiguous segments;
the same segments' do-nothing owner agrees on 24,526. It includes 123 changed-control
selections and 16 performed same-item control events. Start readiness is independently
observed once per segment and carried, never replaced from the next expected readiness.
Independent watched `$90:C4BD` hits supply the performed control opportunities. The
selected-item neighbour is observed, not modeled by this reference; this is not runtime,
full-frame or indexed acceptance. Two external-selection-change pairs are explicitly excluded
from inferring the control answer from end-of-frame selection; constructed external-drop
histories cover the unchanged clock. Out-of-play boundaries and uninitialized source words
are outside this scoped record comparison, not silently passing cases.

Initialization's full two-observation history, mode-only changes and a drop after changed
controls are constructed from source-qualified rules, not claimed as recorded histories.
Cannon opening/closing animation, pictures, the open-target table, charge/palette switch effects
and arbitrary corrupted source words are outside this amendment. Source initialization resets
readiness, but an ordinary pose/clip change or room passage without reinitializing Samus does not.
No animation contract changes, and no timing-profile admission is claimed.

## Ordinary dry palette preparation

### Responsibility and recorded opportunity

Appearance owns the reached Samus palette reset alongside the animation and cannon parts of
the look. The historical `samus_palette` module only partially implemented this responsibility.
The separately qualified room palette-object opportunity supplies room effects. Its empty-slot
result has no bearing on whether the Samus reset applies. The preserved current palette remains
available for video upload. The target palette and the reset metadata remain available for
their later readers. Keep one authority for the current and target palettes across both
producers. Only the sequence metadata is owned and changed by the ordinary Samus reset.

`R-ordinary-run-colours` is the first retained source frame of `chain-any-0003-DFD7`, between
the selected-pose work and Health Maintenance, source records 4142–4228 inclusive. The retained
source packet frame-work-contract-549/selector-s5-display/palette-source-v2/manifest.toml pins
the source with SHA-256 `310e39057995f2589b3c8dc6f89729a791536443ebc1464fa651364194318b83`.
The independent review review-selector-s5-palette-v2/adversary-palette-v2.md is pinned at
`ce7ae70be0c44dafbba3e77b84b192fc371e7d9fff33cafae96ae555ccb9854f`.
Those private packets supply one bounded source proof and 36 controls. Exported RGB patterns
and detailed example geometry are invented. The recorded action, admitted neighbour classes,
metadata and application count are checked against the retained source. No ROM colours
are serialized in the vectors.

### Sources and exact mapping

- `OrdinaryDryColours`: bank 90's ordinary pose work and palette opportunity, followed by
  Health Maintenance. Bank 91's palette path `$91:D6F7..D705` reaches the inactive charge
  reset at `$91:D7B0`, the visor decision `$91:D83F..D8A4` and the ordinary unchanged-colour
  path in `$91:D9B2` onward. The standard-room visor reset is the store at `$91:D8A0`.
  The red and orange alternatives admit separate source branches through `$91:D856..D867`,
  which decrement the sequence delay and may advance the sequence. Their future colour output
  belongs to the corresponding unqualified effects.
  The action enters only after that reset: special type zero dispatches to `$91:D9B2`, whose
  dry path reaches the movement-type test at `$91:D9DA..D9E8`. Spin jumping (`$91:D9F7`)
  tests screw attack in the equipped items (`$09A2` bit `0008h`); without it, and for every
  other movement type except wall jumping (`$91:DA0B`), control reaches the speed-boost test at
  `$91:D9EA` and returns carry set at `$91:D9F5`, so the suit palette load at `$91:D717` is
  skipped and neither bank is written. With screw attack, the spin either loads a screw-attack
  palette and advances its own frame (`$91:DA1B..DA41`), clears that frame at animation step
  zero (`$91:DA43`), or returns carry clear from step `1Bh` on and loads the suit palette, so
  that spin stays unsupported. Wall jumping is not reached by the opening.
- Suit selection: bank 90 tests the currently enabled Gravity and Varia items in that order and
  produces the neutral Power or the Varia/Gravity selection. The packet checks those item tests,
  branch destinations and latch stores independently of the palette snapshot. The output of
  the completed SuitPalette opportunity is distinct from a numerically equal initial latch.
- Grapple: bank 9B's dormant callee `$9B:C4F0` tests a newly pressed bound-fire input and can
  reach FireOrCancel, `$9B:C51E`. The packet binds the four dormant publishers, both current
  classes and the palette comparison. Other grapple representations remain unsupported.
- Room treatment: bank 88's actual blending dispatcher and standard screen setup at
  $88:807D/$88:8081 place BG1/BG2 and sprites on the main screen and BG3 on the subscreen.
  Its red and orange setups supply the alternative classes. The source check binds these
  to the visor decision and validates the backdrop literal stores independently.
- *Colour sequences* (the frame's output, spec §1.1 and §11): the three quantities as the
  opportunity leaves them, which the frame's later drawing and palette upload read. The
  whole-frame reference checks that a frame applies the reset at most once.

| Semantic quantity | Source mapping |
| --- | --- |
| appearance override | `$0A4A`, inactive at zero in the bounded proof |
| stored glow from a charged shot; beam charging | `$0B18`, `$0CD0`, each inactive at zero |
| special colouring | `$0ACC`, inactive at zero |
| charge-glow position | `$0B62`, reset at zero. Ordinary charge sequence advances by two source units per picture at `$91:D782..D78F`. Other effects reuse this storage; their representations require separate qualification |
| visor delay and sequence position | `$0A72`, low byte is eligible ticks left, high byte divided by two is the zero-based sequence entry. The ordinary store sets one and entry three |
| suit selection | `$0A74`, independently produced by bank 90. Decoder admits Power, Varia and Gravity. Only Power selects this arm |
| dormant or busy grapple | `$0D32`, bounded semantic decoder as above |
| room colour treatment | `$1982`, standard/red/orange only, as above |
| water and lava levels | `$195E`, `$1962`, absent when the corresponding signed surface is negative |
| her pose after | `$0A1C`, `$0A1F`; the original also reads `$0AFA` and one immutable pose geometry read for her bottom, which enters only the liquid surface comparisons, so the spec's water and magma levels stand for it and no rule reads her position. Dry admitted poses and positions give the same palette outcome. The admitted upright actions are movement types 0 (Still and Landing(Jump) poses), 1 (Running), 2 (Jumping), 3 (Spinning), `10h` (Moonwalking) and `17h` (Turning(Jump)) |
| screw attack | `$09A2` bit `0008h`, read only for movement types 3 and `14h` |
| speed glow and hit colour pulse | `$0B3E`, `$0A48`, each inactive at zero in the bounded proof |
| current and target palettes | `$C000..C1FF`, `$C200..C3FF`, both complete ordered RGB555 palettes. Source checks preserve every byte. Admit this RGB555 representation only if all 512 high bits are clear at the edge; otherwise report unsupported. The recorded state meets that condition |

### Harness, causality and limits

Compare the three metadata quantities before and after the frame's opportunity. Compare all
256 entries of each palette, the absence of recolouring requests, and whether the frame
applied the reset. Neither colour bank is read or written by the source interval.
The observed reset performs both stores once and leaves three already-ready metadata
quantities equal. Do-nothing matches all three recorded metadata values, but misses the
observed application. The stale reset vectors are constructed contrasts, independently of
this same-value recorded write. Temporary pose geometry scratch and stack activity have no
persistent palette owner and are excluded from this comparison. The packet verifies all
18 RAM uses / 36 bytes, one geometry content use / two bytes and four persistent bytes of
writes. The retained frame's hardware replay still owns the actual timed physical work.

For the captured frame only, one-frame-479/palette-evidence/watch.py cross-checks the
origin in retained-time-479/receipt-profile-bridge/origin-wram-v1/ (corrected-origin WRAM
SHA-256 `bfee6ac13da413a36ad42194a36aa3224af6a84e818092b1e7040ed4782f03db`) against the
source's completed-return origin and the pre-use snapshot. It checks intervening writes
using WRAM address normalization, including CPU mirrors. The ten independent guard
observations besides suit and her pose after must be current from their owners;
an origin carry for a borrowed fact requires the actual bounded writer-free history,
including interruption preservation. The first-frame diagnosis does not itself supply a runtime receipt. The checked origin ranges cover ten non-suit guard
fields, both metadata words and both banks. Every such range was equal and had zero
intervening writer sites in the captured interval. The suit latch was equal but had one
intervening writer, verified against the actual Power producer site. An origin-only
value therefore cannot establish that suit. Revalidate the actual selected Movement and
Appearance publications, completed equipment-dependent suit selection, actual Environment
and qualified room and grapple owners before the opportunity. Missing provenance, a later
writer (including a same-value write), an unqualified interrupt or an unsupported
neighbour stops admission. A source snapshot, a display layer blend for haze, a camera
scroll predicate and the room's empty palette-object return each have different contracts
from the required current observations.

`one-frame-479/palette-evidence/ref-v2.py --record` runs the observer reference and
source record check. Five histories and 16 unsupported alternatives pass, with 17 caught
faults. Across constructed and recorded histories the metadata
comparison is 15/15 versus 6/15 for do-nothing. The strictly recorded comparison remains
3/3 for both, and one application versus zero for do-nothing. The constructed shared
palette history changes current and target colours independently in the reset's frame and
compares both updated banks after it. Each of the 1,024 invented colours identifies its
fixture and slot. Restoring retired colours, rotating four slots, swapping positions and
swapping banks each fail. Only the source witness checks actual physical sites and
complete preserved source banks. Runtime integration must still prove the required indexed
replay and the current unsupported frame boundary. The wider colour effects remain outside
this amendment.

### Actions the opening reaches

`opening:N` in the vectors names cut N of row `chain-any-0003-DFD7` (native return N + 1).
The census reads the local lean row (`lean.bin` SHA-256
`4ec15ff682cca809452753bf1b4019afaffffd6072f1c18b16390d169595ce4a`, `hits.txt`
`e3155233c94009c8a636f384d294bd3c7d37bbf119fa1a645afdec3eeae2ad0f`). A cut has a palette
opportunity when the watched pose-update PC `91eb88` hits in it. Through the 184-return
opening, cuts 0 to 182 have one opportunity each (183). Cut 183 is in door transition, game
state `0Bh`, and has none; its target bank changes outside the opportunity.

| Action (pose codes) | First cut | Opportunities |
| --- | --- | --- |
| Running (`09`, `0A`, `0F`, `11`, `12`) | 0 | 94 |
| Spinning (`19`, `1A`) | 16 (request 17) | 14 |
| Jumping (`14`, `17`, `18`, `4E`, `51`, `52`) | 29 | 59 |
| Turning(Jump) (`2F`, `30`) | 36 | 12 |
| Landing(Jump) (`A4`, `A5`) | 57 | 2 |
| Still (`07`) | 156 | 1 |
| Moonwalking (`4A`) | 157 | 1 |

Every opportunity has the same neighbours: Power suit (`$0A74` zero), standard room
treatment (`$1982` = 2), both surfaces negative, grapple at `$C4F0`, `$0B18`, `$0CD0`,
`$0ACC`, `$0A4A`, `$0B3E` and `$0A48` zero, and screw attack absent. Visor and charge words
are `0601h` and zero at every cut, and neither bank changes between consecutive cuts 0 to 183.
The records therefore show same-value stores only. The passive instruction capture
opening-clock-source-480/airborne-source/instructions.bin (SHA-256
`8834307cf304fa80a354cd77368ba6da3e6c13ae01697aa6ce8990ba00fc89d6`) shows the executed path
for cuts 0 to 57: every opportunity runs the charge reset (`$91:D7B0`), the visor store
(`$91:D8A0`), the not-boosting test and carry-set return, never `$91:D717`. The 13 spin
opportunities in cuts 16 to 28 also run the spin branch and fall to the not-screw path. Cuts 58
to 182 rest on the lean records and the code path above. The stale-reset vectors for the new
actions are therefore original and constructed, as for Running.

The reference (`$TEMP/collab/night-20261122/observer-colours-scratch/ref-v3.py --record ROW`)
passes 18 histories and 31 unsupported alternatives, with 20 caught faults; the whole-frame
reference (§The whole-frame update) passes all 19 histories.
They include admitting a screw-attack spin, refusing every spin and the previous Running-only
admission. Across histories the metadata comparison is 54/54 fields against 24/54 for
do-nothing and 18/18 histories against 8/18. Over the record it admits 182/182 compared
opportunities (cuts 1 to 182), against 93/182 for the Running-only rule and 0 applications for
do-nothing. Metadata agrees 546/546 fields for both the model and do-nothing, since every store
is same-value. Both banks are unchanged at 182/182, and each recorded history matches its cut's
action. For indexed replay, the integrator compares the opening's palette opportunities at the
cuts above with the same declared fields as `R-ordinary-run-colours`.

## Her hurt colours and the push's poses (#753, spec §12)

Records: lean cache SM_CACHE=$TEMP/collab/ci-cache/rows, `chain-any-0006-E0B5` (0006), the
five tail hits at 609, 705, 801, 897 and 993. Scratch: $TEMP/collab/knock-753/scratch/hurt.py
(per record: her colour row in the current, target and shown colours, `18A8`, `0A48`, `0A4A`,
`0ACC`) and hurt2.py (the five hits side by side). All five are alike: the row holds the hurt
colours on the hit's record and two and four records later, the suit's otherwise; the target
colours never change; the shown colours equal the current ones every record; `0A48` reads 2 on
the hit's record, 3 the next, 40 at 38 records on, and 0 from 58 on.

### Sources

- **The count.** `$91:ED66` (the push's start) sets `0A48` = 1; `$90:EADF` sets it to 1 when
  `09C2` < `0A12` (the energy her drawing keeps) with `0A48` = 0. The push's comes before the
  palette handler in the frame, the fall's after it, in her drawing (below, by part).
- **HurtColours.** `$91:D6F7` (Samus palette handling, every frame) ends in `$91:D8A5`: with
  `0A4A` (super special palette flags: shinespark, crystal flash, hyper beam) non-zero it goes to
  `$91:D954` instead; with `0A48` = 0 it returns. Count 2: sound 35h, library 1, allowance 6
  (`Hurt`), unless `1F51` (cinematic) ≠ 0, or the new state handler is `$E8D9` with pose 54h;
  then the suit's colours. Count < 7: odd → `$91:A380` (the hurt colours, 20h bytes) by
  `$91:DD5B` into the current colours' row 4 (`7E:C180`..`C19F`); even → `$91:A3A0` (the
  intro's grey) in a cinematic, else `$91:DEBA` (the suit's colours). Then `INC`; at 28h
  (`$91:D911`) with the grapple inactive: movement type 3 or 14h → `$90:F084` command 1Ch (the
  spin's sound again); else `0CD0` ≥ 10h with shoot held → `0DC0` = 1 (the charge's sound
  resumes); with the grapple busy and below its cancel → sound 6, library 1, allowance 9. At
  ≥ 3Ch → 0.
- **The energy her drawing keeps** (#1064). `0A12` has two writers. Normal drawing, `$90:EB35`
  ([bank 90](https://patrickjohnston.org/bank/90/)), calls `$90:EAB3` at `$90:EB42`: it compares
  `09C2` with `0A12` (`$90:EAD7..EADD`, `BPL`, exact for counts 0 to 32767), sets the count as
  above on a fall, and stores `09C2` in `0A12` at `$90:EAFA..EAFD`, fall or not. Its debug
  invincibility branch (`0DE0` ≥ 7, `$90:EAEA..EAF8`) writes `0A12` back into `09C2` instead; that
  is debug only, out of scope. Initialise Samus, `$91:E00D`
  ([bank 91](https://patrickjohnston.org/bank/91/)), clears `$0A02..0E0B` (which holds `0A12`)
  and ends by storing `09C2` in `0A12` at `$91:E164..E167`. No other routine in banks 90 and 91
  writes it, and samus-health's decode (§PlayStarts) finds none in Health. So it is appearance
  State: the energy as her last normal drawing or initialization left it. A frame without normal
  drawing keeps it.
- **The pulse's own facts** (#1064, the integration's gap 1). With `0A48` above 0, `$91:D8A5`
  reads the cinematic flag `1F51` (count 2 at `$91:D8B8`, the even counts at `$91:D8EB`), the
  suit from `09A2` through Load Samus suit palette (`$91:D8F8` → `$91:DEBA`, bit 20h gravity,
  bit 1 varia, `$91:DEC0..DECB`, even counts below 7 outside a cinematic),
  and at 28h (`$91:D911`) the grapple function `0D32`, then the movement type `0A1F` with it
  inactive. With the grapple inactive and no spin or wall jump at 28h it also reads the charge
  `0CD0` and shoot held (`$91:D929..D936`): the powered shot's hum coming back, out of scope
  (§12). In the intro the charge is 0 on every cut of the four intro rows, and
  `any-intro-2219`'s one pulse reaches 40 at cut 207 with it 0, so that read changes nothing
  there. The pulse reads none of the room's blend configuration `1982`, the FX and lava levels
  `195E`/`1962` or the special palette type `0ACC`. Those belong to the reset ahead of it
  (`$91:D708..D71E`), which reads the completed selection `$0A74` (§11.2). The two rules
  read the same grapple activity.
  The [controlled pulse](samus-equipment.decode.md#hurt-palette-source)
  at cut 610 distinguishes the two suit sources. The super special flags `0A4A` send the pulse to
  `$91:D954` instead, outside scope (§7). An unreadable fact in the model means the owner or
  harness could not supply it. It affects the pulse only on a count that reads it.
- **Her hurt colours by part** (spec gate on #1064, re-gate R1). The original splits them over
  three parts. Her movement: a push sets `0A48` = 1 (`$91:ED63..ED66`, in Update Samus pose
  `$91:EB88`, from `$90:E745`). The palette opportunity: Handle Samus palette `$91:D6F7` →
  `$91:D8A5`, right after the pose update, called only from the normal, title-demo and intro-demo
  new-state handlers (`$90:E749`, `E813`, `E84D`; Ceres `$90:E8AA` calls normal), picks the
  colours by the count, asks for `Hurt` at 2, advances it, handles 40 and resets at 60. Normal
  drawing: `$90:EAB3` judges the fall and, with the count 0, sets 1 (`$90:EADF..EAE7`), then
  stores `0A12`. So a fall with no push starts the colours one frame after the drawing that
  judged it; every record's hit has a push with it (RH1, 608 → 609: 0 → 2), which comes out the
  same either way. Frames with drawing and no palette opportunity: the door transition calls
  Draw Samus (`$A0:884D`) without her turn (`$82:E1AC`, `E1D2`, `E2A7`, `E2E8`, `E687`, `E747`;
  §PassageBody), and the locked, elevator, drained, station and appearance new-state handlers
  (`$90:E8DC`, `E8EC`, `E8D9`, `E8D6`, `E86A`) run no palette handling while Draw Samus still
  runs. No record has a pulse across such a frame (0006's pulses end by cut 1054, its passage is
  1610-1770), so C-drawn-passage-mid-pulse is constructed. Frames with neither: the gameplay
  loop's debug skip and the cinematic states with the intro display flag `1A57` 0; the flight's
  refill (`chain-any-0011-DF45` 2118-2123, game state 22h, `1A57` 0, handler E8DCh) is one. No
  frame has the palette opportunity without drawing.
- **Her creation in the intro.** The intro's first cinematic function `$8B:A395`
  ([bank 8B](https://patrickjohnston.org/bank/8B/)) calls Initialise Samus (samus-intro-entry's
  decode, setup), the routine of the Ceres and Zebes starts: for appearance it is a §1.6
  initialization. `any-intro-0568` cut 0 → 1 shows the table's State: `0A94`, `0A96`, `0B3E`,
  `0B62`, `0A10`, `0AAA` and `0A48` all 0 on both sides, `0A72` 0 → 0601h (delay 1, entry 3), and
  `0A12` 0 → 99 with `09C2` 99.
- **The push's poses** (no entry; harness cases). 53h/54h and 4Fh/50h take the ordinary pose change (`$91:EB88`) and their clips
  play as any other: 0006 609 step 0 hold 2, 610 step 0 hold 1; 611 (50h) step 0 hold 8 counting
  down; 897 step 0 hold 2, 899 step 1 hold 10h, 902 step 1 hold Dh (`0A96`, `0A94`).

### RAM mapping

| Quantity | RAM | Decode |
| --- | --- | --- |
| hurt count | `0A48` | as is, 0 to 3Bh |
| her row of the current colours | `7E:C180`..`C19F` | 16 colours, BGR555 |
| `Hurt` | sound 35h, library 1, allowance 6 | |
| the energy her drawing keeps | `0A12` (Samus previous health) | as is, a whole energy count |

Out of scope, original only: the drain's skip of `Hurt` (`$91:D8BD`..`D8CB`, handler `$E8D9` and
pose 54h), the grapple's sound 6 at 40 (`$91:D93F`) and the charge flag `0DC0` at 40 (weapons').
The push's start, read here, is samus-movement §12's "push started" output (`$91:ED66`).

### Harness note

Compared each frame: the hurt count and the 16 colours of her row of the current colours (and the
shown colours, which equal them). The colours are content: the recorded vectors use invented
fixtures, and 0006's hit windows are harness cases with the imported hurt and suit colours. The
`Hurt` request is compared at the audio boundary (MODEL decision 37). The split-suit vectors
give independent completed and pulse observations. They compare the pulse's Varia and Gravity
rows with the completed choice held at Power, and a successful dry reset with an unreadable
pulse suit. A constructed restart compares the offered cue and its numeric allowance at the
palette opportunity. The flicker while she is protected is drawing, not compared by the played
run, and stays part 2's.

### The reference model

$TEMP/collab/knock-753/scratch/hurtmodel.py: HurtColours per frame over 0006 609-1057 (the five
hits and their counts to 0), seeded from each frame's starting record, the fall read from `09C2`
and the push's start from `0A52`. 449 frames: model 449, do-nothing 154 (the count moves on most
frames). `Hurt` is asked at 610, 706, 802, 898 and 994, the frame after each hit. No count reaches
40 while she spins or charges in 0006. The six
[native Screw Attack restarts](samus-equipment.decode.md#hurt-palette-source) agree on the cue
because active spin and equipment agree. The constructed
C-hurt-restart-equipped distinguishes the retained cue source and allowance. The original
follows `$91:D94C` to `$90:F41E` and offers at `$90:F459`, `$90:F462` or `$90:F46B`
with allowance 9. [Bank 90](https://patrickjohnston.org/bank/90/#F41E)

### The energy her drawing keeps: records and reference model

Records (lean cache): R-drawn-intro `any-intro-0568` cuts 0-1; R-drawn-ceres `any-ceres-arrival`
cuts 2-3 (cinematic function `$C100` cleared, `0A10` 104h → 0, `0AAA` 2 → 0, `0A12` 99 both);
R-drawn-landing `any-zebes-arrival` cuts 0-1 (game state 6, `0A12` 24 → 99, `09C2` 99 both);
R-drawn-undrawn `chain-any-0011-DF45` cuts 2122-2123 (game state 22h → 6, `09C2` 24 → 99, `0A12` 24
both, the refill's frame, samus-health's R-flight-refills); R-drawn-hit `chain-any-0006-E0B5` cuts
608-609 (`09C2` 99 → 84, `0A12` 99 → 84, `0A48` 0 → 2).

Harness note: compare `0A12` after each cut as the energy her drawing keeps, with the hurt count.
The frame's parts come from the frame, not from `0A12`: an initialization at the three starts
above, normal drawing on a frame whose game state is not 6 (loading). Today's replay adapter
(`crates/verify/src/replay/appearance.rs`) and game (played/samus.rs) supply the frame's own
energy as the energy before, which sees no fall; with the State the adapter reads `0A12` as the
cut starts and compares it at the cut's end. samus-health's tail harness already observes it after
drawing (`previous_energy_after`).

Reference model: $TEMP/collab/samus-appearance-1064/reference.py, by part (movement, palette,
drawing). It agrees with the 11 `[[drawn_energy]]` vectors (do-nothing 4/11) and, reading
`energy_fell` as a fall from the kept energy, with the 14 `[[hurt_colours]]` frames' counts, rows
and sounds (do-nothing 1/14), and with the 4 pulse-facts vectors (18/18, do-nothing 3/18, the two
unrecognized frames counted as the State as it was); its initialization leaves the hurt count 0 and
no puff, as the `[initialization]` table gives them. Per frame over `0A12`, the parts as the harness
note gives them: 6,804 of 6,804 cuts over `any-intro-0568` (1,650), `any-ceres-arrival` (222),
`any-zebes-arrival` (231), `chain-any-0011-DF45` (2,123), `chain-any-0006-E0B5` (1,776) and
`any-fly-to-ceres` (802); a do-nothing model agrees on 6,797, all but the intro's creation, the
Landing Site's start and 0006's five hits. The records tell the kept energy from the frame before's
only across an undrawn frame that changes her energy: R-drawn-landing's before side holds 24 where
the frame before (R-drawn-undrawn) left 99. C-drawn-rise constructs the frame that would read it.

## The standing picture at the elevator

### Sources and inputs

| Entry | Source and mapping |
| --- | --- |
| ElevatorStandingPicture | [Bank 90](https://patrickjohnston.org/bank/90/) `$90:85E2..864D` selects the pose and step's maps. For side-facing standing `$90:868D..8696` includes the lower map. During rotation `$90:8C1F..8C4E` uses the projection at [bank 8B](https://patrickjohnston.org/bank/8B/) `$8B:8A52..8AD8`. Then `$90:8C94..8CC2` subtracts the signed pose Y offset and layer origin. `$92:8000..808C` selects art transfers separately from the room's regular queue. [Bank 80](https://patrickjohnston.org/bank/80/) `$80:9376..9415` transfers their strips during requested publication. |
| Position and scope | Room centre $0AF6/$0AFA, camera $0911/$0915, pivot $0080/$0082, earlier room matrix `$0078..007F`. The signed byte at `$91:B62D + 8 × pose` is the upward art offset. The existing importer negates it for the downward displacement `Frame::origin_y`. Compare calculated sprite origin with $0B04/$0B06. $0A1C/$0A96 select the pose and step. The lock leaves the animation count at 10 in `$0A94` for this witness. No invincibility, knockback or special palette timer is active at $18A8/$18AA/$0A68. The gun remains closed. |
| Picture content | [Bank 92](https://patrickjohnston.org/bank/92/) `$92:9263` and `$92:945D` locate the upper and lower starting map indices for each pose. Add the displayed animation frame to each index. `$92:808D` maps these indices to ordinary spritemaps. The existing `import::samus` already imports both halves and frame tiles with the pose and displayed step as the key. |
| Tile content | `$92:D94E` points to each pose's four-byte frame descriptors. Each half selects a group and entry. The group pointers are at `$92:D91E` and `$92:D938` for upper and lower respectively. A seven-byte entry gives the 24-bit source and two 16-bit strip sizes. Split the contiguous source at the first size. A zero second size leaves its reserved region unchanged. The upper destinations are VRAM words $6000/$6100 and the lower destinations are $6080/$6180. `Video::transfer_samus_tiles` resolves queued definition IDs against the imported tile uploads. |
| Prepared and published drawings | `$7E:0370..058F` holds the pending OAM and its high table. The recorded timer occupies slots 0–16 and the body occupies 17–23 on cuts 165–241. These are witnessed positions in the shared draw order. The picture producer supplies pieces to the existing object writer. Compare the physical OAM lanes only once publication completes, retaining both lanes as expected when interrupted. $071D/$071E mark pending tile transfers and $071F/$0721 hold the corresponding definitions. |

### Standing look admission

The pose definitions at [bank 91](https://patrickjohnston.org/bank/91/) `$91:B629`
and the [Movement pose mapping](samus-movement.decode.md) identify the standing poses.
For `Forward`, `Up`, `UpForward` and `DownForward` the right-facing poses are
01h/03h/05h/07h and the left-facing poses are 02h/04h/06h/08h, respectively.
The Movement PadChart can supply all four aims with the gun stowed and the legs
together. Its striding variants 51h/52h are straight jumps. There is no striding
standing pose and no standing `Down` pose. The screen-facing Power-suit pose has
a separate chest draw at `$90:8697`. All eight side-facing standing poses use
both halves through the carry-set return at `$90:8695`.

For both sides the delay pointers at `$91:B010` lead to four displayed steps for
`Forward`, two for `Up` and one each for `UpForward` and `DownForward`.
The art probe reads the pose's displacement, both ordered maps and tile strips.
At step zero the three aimed poses each differ from `Forward` in both maps and
in the tile strips. `Up` and `UpForward` share their step-zero art on each side.
The next `Up` step changes the upper map and tile strips. The corresponding `UpForward` step is absent. These aimed
clips fall outside the elevator reach's standing picture.

The reach at `$89:ACCD..AD17` calls `$90:F125..F14F`, which selects the
unaimed standing pose by facing. `$91:FB08` preserves the clip when that pose
matches the previous pose and initializes it when they differ. The movie takes
the left-facing `Forward` pose on cut 164 and holds step zero. At cut 165, with
the recorded centre, camera, view and step fixed, substituting left-facing
`Up` changes both maps and the tile strips. This is a comparison with original
art for another pose, outside the locked-reach witness. The constructed pose
cases check that the standing boundary refuses each aimed pose and striding
legs on both sides. The missing-step case requests a step present on the other
side and absent at the requested facing in the invented art.

### Witness and limitations

Use the `chain-any-0011-DF45` records from the elevator reach at 164 through
publication at 241. Samus reaches as the final ordinary room work runs. The standing
picture and tile regions first appear at 165. The final locked drawing is already
prepared at 239 and is retained through 240, while the prior body remains in live
OAM. Cut 241 publishes the final room picture. Compare the whole object pieces,
including the high bits, and all four imported tile strips. Other OAM contributions
belong to the room and timer owners.

The reference uses imported sprite content and the recorded locked pose and centre.
It matches 75 prepared drawings, 75 requested publications and 77 tile-window cuts.
A held body drawing first differs at 165. Keeping the reach cut's art changes 286
sprite VRAM words at 165. Reversing the sprite halves or rounding affine products
toward zero also fails at 165. Using the late shaft matrix fails at 166. The forward
constructed drawings check both facings, a nonzero step and sprite attributes.
The three-cut constructed video case starts with different live
and prepared pictures and strip identities. It catches early publication at
prepare, dropped publication at publish and packing the lower strips into an
absent second upper strip. The reference run leaves room and video scope distinct.

The station's setup replaces the entire sprite graphics window
(`$8B:C1ED` writes VRAM `$6000..7FFF`) before cinematic cut 283 begins the
settled-picture comparison. The scoped witness above supplies the claim for the
earlier room picture. The HUD grid at `$5820..587F` has its own producer and
survives this cinematic setup.

The previous scope has no production body picture or reserved body tile producer.
The separate object and video encoders remain available to consume those outputs.

## Ordinary protection flicker

### Sources and inputs

| Entry | Source and mapping |
| --- | --- |
| ProtectionFlicker | [Bank 90](https://patrickjohnston.org/bank/90/) `$90:EB52..EB85` supplies the ordinary room draw. `$90:85EC..8606` tests then-current WRAM `$18AA` (push time), `$18A8` (protection while drawn), `$0A68` (special palette time) and bit 0 of `$05B6` (finished gameplay turns). $90:861C/$8643 submit the body's maps. Both outcomes reach `$90:8647` for tile definitions in [bank 92](https://patrickjohnston.org/bank/92/). |
| Timing | [Bank A6](https://patrickjohnston.org/bank/A6/) $A6:E000/$E006 grant protection and push on tail contact. [Bank 82](https://patrickjohnston.org/bank/82/) `$82:8B98` initiates the room draw before `$82:8BB3` spends the timers via [bank A0](https://patrickjohnston.org/bank/A0/) `$A0:9169`. [Bank 80](https://patrickjohnston.org/bank/80/) `$80:95F4` increases the finished-turn count on requested publication. A held NMI alone cannot supply a new drawing parity. |
| Scope | `$90:C663..C67A` gives the separate cannon draw its own test. The body's timed-colour bypass reads `$0A68`; the hurt colour pulse reads `$0A48` and does not suppress body flicker. Separate cannon placement, special effects and drawing handlers outside the ordinary room body are outside this entry. |

Health already publishes its post-hit, pre-spend protection count. Movement owns push time.
Read its value after any current hit and before its late spend. Its start and settled states
can each give the wrong answer. Keep the scheduler's existing start parity for the draw.
The live Ceres row has zero special palette time on every qualified cut. Supply that zero
from the validated inactive scene capability. The constructed positive case checks the
bypass without adding a special effect producer.

### Witness

Row `chain-any-0006-E0B5`. The independent LakeSnes power-on run uses the continuous movie
through the fight. It samples the four draw operands at `$90:85EC` and records admission
at `$90:8606`. The pinned lsnes cache qualifies a single-draw cut when all 544 prepared
bytes and all 544 physical OAM bytes agree between oracles. On the qualified cuts the
reference matches 1,641 of 1,641 at admission. Always submitting the body matches 1,416,
never submitting it matches 225, and inverted parity or outgoing parity matches 1,186.
Using start-of-frame push time first fails at 609 and matches 1,636. Using cut-end push
time first fails at 613 and also matches 1,636. Protection alone has no independent
visibility difference between start and draw or draw and cut end on this row. The hit
starts a push, and the last protected draw has even parity. The one-frame protection
case in the constructed vectors distinguishes a premature spend on odd parity.

The writer trace attributes each new body piece through the body map writer
(`$81:8A20` is the continuation after the attribute store). Piece presence agrees with
admission on 1,640 qualified cuts. Cut 1621 enters the body draw and emits no such piece,
so do not use zero pieces alone to classify admission there. The 135 cuts with no body
draw and one single-draw cut whose two images do not both qualify are outside these
counts. The scoped rule compares the current drawing's submission, not retained physical
pieces. Delivery checks compare both complete images at the room renderer boundary.

| Cut | Push at draw | Protection at draw | Parity at draw | Body pieces | Why it matters |
| --- | ---: | ---: | --- | ---: | --- |
| 609 | 5 | 96 | odd | 7 | First hit grants the push during the frame |
| 613 | 1 | 92 | odd | 7 | Last push frame ends at zero |
| 614 | 0 | 91 | even | 7 | First failure with the shifted phase |
| 615 | 0 | 90 | odd | 0 | First failure with the always-visible control |
| 681 | 0 | 24 | odd | 0 | Hidden control before the first retained writer |
| 682 | 0 | 23 | even | 12 | Attached door starts at slot 59 |
| 701 | 0 | 4 | odd | 0 | Hidden control before the second retained writer |
| 702 | 0 | 3 | even | 11 | Attached door starts at slot 58 |
| 703 | 0 | 2 | odd | 0 | Hidden control after the second retained writer |
| 704 | 0 | 1 | even | 6 | Last protection frame ends at zero |

At `chain-any-0011-DF45` cut 240, fight cut 682 is the last writer of the retained
door lanes in slot 66, and fight cut 702 is the last writer of those in slots 64 and 65.
These are writer-trace results. The room pipeline derives the prefix by drawing its
earlier objects in order, including the admitted body. The body rule supplies no cursor.

## Wall-jump dust in the return shaft

### Sources and inputs

| Entry | Source and seam |
| --- | --- |
| WallJumpDust | [Bank 91](https://patrickjohnston.org/bank/91/), `$91:FA76..FAC9` initializes dry wall-jump dust when the pose is taken. The source uses the centre at initialization, facing and the newly taken pose's catalogue radius from `$90:EC3E..EC57`. The semantic pose map names pose 0x83 Right and pose 0x84 Left. The corresponding native facing samples are 8 and 4. Both wall-jumping figures in the return shaft have a catalogue half-height of 19 pixels. The collision value at their outgoing cut is 12 pixels and gives the wrong dust origin. |
| WallJumpDust | `$91:F0BE..F0C4` clears the landing graphics in the dry touchdown opportunity. `$90:8A4C..8AB4` advances the active dust. `$90:8B57..8B63` raises its centre on each appearance. [Bank 90](https://patrickjohnston.org/bank/90/) |
| WallJumpDustPicture | `$90:EB52..EB85` orders the ordinary room picture and calls the dust before the protected body. `$90:8AC5..8B12` projects the dust with the scrolled layer-one origin. The X store precedes the Y range check. Join the single sprite through the exact OAM writer. Import the four attribute words starting at `$90:8C17` as four checked looks. Read the look lengths through the tables at `$90:8B93` and `$90:8BEF` and the initial timer in bank 91. The initial visit spends one tick, and the terminal timer reload leaves no active dust. [Bank 90](https://patrickjohnston.org/bank/90/) |

### RAM mapping

| Quantity | Observation |
| --- | --- |
| Active dust | Slot 3 of the room appearance arrays. The packed kind and look are at `$0AF2`. Kind 6 is wall-jump dust on this witness. The other slots stay empty. |
| Centre and visits left | X at `$0AE2`, Y at `$0AEA`, clock at `$0ADA`. Read the latter three for an active slot. When the type clears, the other words can retain old values. |
| Accepted pose and its start | `$0A1C` and facing in `$0A1E`; centre at $0AF6/$0AFA; vertical half-size in the pose catalogue at `$91:B62F + 8 * pose`. |
| Dust picture | Prepared low OAM starts at `$0370`. Continuation `$90:8B09` follows the complete sprite's attribute store. `$0590` is the OAM byte cursor at submission. The draw view is $0911/$0915. |

### Native witness

Use `chain-any-0011-DF45`, cuts 0 through 241. The power-on instrumented native run
uses unmodified LakeSnes and the controller sequence across 18 indexed rows. The
observer hook records CPU stores, equality to the incoming byte and the OAM DMA
submission. Prepared and published OAM match the locked row on all 242 cuts.
The reference compares the active state and projected sprite on each cut. The
empty baseline matches 180 states and no dust contributions. The rule matches
242 states and 62 prepared and published dust contributions. The look counts
are 12, 18, 24 and 8. Every active draw lies within both clipping bounds here.
The left-only output is checked by the source's two range branches and constructed
edge cases.

| Cuts | Check |
| --- | --- |
| 10, 35, 67, 92, 120, 145 | New wall-jump pose creates dust. Left-facing is witnessed at 10, right-facing at the remaining starts. |
| 12, 15, 19, 24 | The first puff advances through the other three looks and expires by age. |
| 45, 76, 102, 129, 155 | Dry touchdown clears dust while it still has time left. |
| 16, 18, 20, 22 | Dust spends one slot while protection omits Samus's body. |
| 17, 19, 21, 23 | Dust starts at slots 48, 47, 51 and 50. It moves both the body and any mounted vents one slot later. |
| 67–71, 127–128 | Countdown occupies the first 17 slots. Dust uses slot 17 before the body. |
| 239–241 | The last ordinary work prepares a picture at 239, 240 keeps it, and 241 publishes it. Dust is absent throughout. |

The original-side controls first differ at cut 10 when they omit the dust
placement, invert the facing offset, use the settled collision radius, or omit the
rise. Ignoring dry clear first differs at cut 45. The constructed held and
left-only cases discriminate acting during publication and dropping the partial
placement. The adjusted clip tests a sequence supplied by something other than
the cartridge. The restored puff continues at the saved centre and look.

### Retained object attribution

At the late endpoint in the strict donor `3de4a9750`, 26 of the 40 mismatching OAM
bytes trace to two earlier shaft groups. Comparing physical last value change with
the native write hook distinguishes same-value overwrites. Of the early group at
slots 53–63, the last writer of the residual fields in slots 53 and 54 is the
Samus map at c23. Mounted actor 12 writes the retained fields at c17 and c19.
At c23, actor 11 writes slots 55–56 and actor 12 writes slots 57–58. Actor 12
writes two tile fields again at c23 with the same values it wrote at c21.
Mounted actor 9 writes the slot-34 residual at c70. It writes the three affected
slot-35 fields at c68 and writes identical values at c69. The dust's one occupied slot precedes those actor draws. The
same missing slot precedes the shorter body and vents around c128.

## Her ordinary body, the drawing's push, recoil, reach, dash and dust arrival (#1009, spec §16-§20)

This amendment moves into the spec what `crates/game` decided for her drawing and her clip:
exact/samus.rs (`project`, `draw`), production/played/samus_picture.rs (when her body is
drawn, the passage's two bodies), production/played/samus.rs (`push_at_draw`, the forced
recoil's playhead, `dash`, `stand_at_elevator`), production/appearance.rs
(`touchdown_graphics`) and production/played/shaft/dust.rs (`advance`'s arrival).

### Sources per entry

| Entry | Source |
| --- | --- |
| OrdinaryBodyPicture | [Bank 90](https://patrickjohnston.org/bank/90/) `$90:85E2..864D`: the top map at `$92:9263 + 2 × pose`, plus the displayed frame `$0A96`, drawn at $0B04/$0B06 (`$90:861C`); the bottom-half test by movement type at `$90:864E` (`$90:862B`); the bottom map at `$92:945D + 2 × pose` (`$90:8643`). The position is `$90:8C1F`: rotating (`$093F` negative) through [bank 8B](https://patrickjohnston.org/bank/8B/) `$8B:8A52`, which writes the projected point into $0AF6/$0AFA for `$90:8C94` and restores them at `$90:8C42..8C4B`; flat `$90:8C94`: `X = $0AF6 − $0911`, `Y = $0AFA − ±[$91:B62D + 8 × pose] − $0915`; standing and landing poses use `$90:8CC3`'s own per-frame offsets (`$90:8D28`), and `$90:8D3C`/`$90:8D98` for the transitions and the special handlers. The importer's `Frame::origin_y` holds the result per pose and step. |
| OrdinaryBodyPicture, the chest | `$90:868D` (standing): pose 0, facing forward in the Power suit, branches to `$90:8697..86C4`, which writes one OAM low entry at the OAM stack pointer `$0590`: `X = $0AF6 − 7 − $0911`, `Y = $0AFA − 11h − $0915`, word `3821h` (tile 21h, palette 4, priority 3), and steps the pointer by 4 without touching the high table. It reads $0AF6/$0AFA after `$90:8C1F` has restored them, so the chest is never projected. Game's `exact::samus::draw` places it from the projected centre: a game bug, latent because no record has pose 0 while the floor rotates. |
| PushAtTheDraw | `$90:85EC` reads `$18AA` at drawing. [Bank A6](https://patrickjohnston.org/bank/A6/) `$A6:E006` grants the push on contact before the draw; `$A0:9169` spends it after (decode §ProtectionFlicker). Game's `push_at_draw` is the hit's `push().push`, else `knockback.time_left` from the frame's start, and `None` while her flyby motion isn't idle. |
| PassageBody | The door transition draws her twice a frame: `$A0:884D` calls `$90:85E2`, the ordinary body with its flicker test (`$90:85EC`), and then `$82:DFC7` calls `$90:8A00`, the inanimate body, which has no invisibility test and so draws her every frame (`$82:DFC7` skips it for elevator doors). Game's `passage_shaft_body`: the ordinary body through `OrdinaryBodyDraw` with Health's protection and movement's `knockback.time_left`, plus the held body always. Recorded in `chain-any-0006-E0B5`'s passage (game state Bh, cuts 1610-1770): from cut 1738 prepared OAM entries 0-9 and 10-19 are the same ten pieces, with `$0B04` 216 = 472 − 256. None of the row's 165 passage records has protection left, so the hidden arm stays constructed. |
| RecoilRestart | Movement's `DeferredMotion::Clear` is samus-movement's `GetawayStarts`. [Bank 91](https://patrickjohnston.org/bank/91/) `$91:FB08` starts the new pose's animation (frame 0, the delay of the new pose's first entry plus the start slowdown `$12`, `$91:FB86`), as the forced pose change goes through the pose transition. The frame's preparation (decode §SpinEnds, the previous movement type kept at the frame's start) runs before the flyby's push, on the pose she started in; normal drawing's spin end (`$90:EB35` → `$F576`) compares it with the recoil pose. Game skips the preparation and writes `kept_action = start.pose.action` itself, which leaves the same kept action. No record has a forced recoil from a spinning pose; C-recoil-kept's spin end rests on SpinEnds' sources. |
| ElevatorReachStance | `$89:ACCD..AD17` calls `$90:F125..F14F` (decode §ElevatorStandingPicture); `$90:F145` reaches `$91:FB08`, which keeps the clip when the pose is the previous one and starts it when they differ, adding the start slowdown `$12` to the step-0 hold at `$91:FB86`. It is 0 in the dry elevator room, so no record differs; game's `stand_at_elevator` leaves it out, which C-reach-slowed shows. |
| DashFromMoves | Movement's `dashing_after_moves`, `dash_began`, `dash_lost` (samus-movement §1.4). The animation reads the dash from `0B3C` at `$90:84EF..851D`. The original cancels a dash begun into a wall before that read: the running movement's X movement meets the wall (`$90:E5CE` → `$90:E5E9`) and calls `$91:DE53` (§1.3's stopped). |
| DustArrives | `$91:FA76..FAC9` (decode §WallJumpDust) at the pose change; `$91:F0BE..F0C4` at the dry touchdown. |
| TouchdownAtmosphere | `$91:F0BE..F0C4`: the dry touchdown clears atmospheric graphics types in slots 2 and 3 ($0AF0/$0AF2). The wall-jump dust is slot 3. Other airs' splashes are outside Ceres. |

### RAM mapping

| Quantity | RAM |
| --- | --- |
| Her look | pose `$0A1C` (semantic pose by `data::assets::samus::map`), displayed frame `$0A96` |
| Room centre, layer origin | $0AF6/$0AFA, $0911/$0915 |
| Rotating view | `$093F` negative; pivot $0080/$0082; the view carried into the turn is the previous record's `$0078` (diagonal) and `$007A` (cross) |
| Her art origin | $0B04/$0B06, written only when her body is drawn: a hidden frame keeps the last drawn origin |
| The chest piece | prepared OAM low entry with tile 21h and attribute byte 38h |
| Push time, protection | `$18AA`, `$18A8` |
| Time left | `$0A94` |

### Witness

Rows `chain-any-0001-DF45` (the Ceres arrival, 102 gameplay frames facing the screen),
`chain-any-0006-E0B5` (the fight) and `chain-any-0011-DF45` (the return shaft and the elevator).
Reference model and scripts: $TEMP/collab/samus-appearance-1009/ref (reference.py,
perframe.py, misses.py, lean.py).

- Vectors: the reference agrees with 43 of 43 (12 recorded, 31 constructed). Six one-line
  mutants of the reference (chest projected, no displacement, push from the start only, recoil
  not run down, no stopped dash, touchdown ignored) each fail one or more vectors.
- Per frame, the horizontal art origin: 0001 250 of 250 (do-nothing, the last origin, 144);
  0006 1,475 of 1,610 (do-nothing 840); 0011 142 of 163 (do-nothing 78). Every miss, 135 in 0006
  and 21 in 0011, is a frame the flicker hid, so the origin is the last drawn one. Class them by
  protection at the drawing, the previous record's value, since the frame spends one only after
  the drawing: all 156 have protection left there. 0011 cut 48 has protection 1 at the drawing
  (cut 47's), and both origin words keep cut 47's values.
- The rotating view: 124 of 130 rotating gameplay frames in 0011 match with the previous
  record's view and the §13 projection. The others are among the stale frames above.
- Chest: 101 of 101 facing-screen frames in 0001 have the lone piece at `centre − (7, 17) −
  layer origin` (do-nothing 28).
- PushAtTheDraw: 0006 cuts 609 (start 0, hit 5, drawn 5), 613 (start 1, drawn 1), 614 (0),
  from decode §ProtectionFlicker's table and `$18AA` at the record before.
- RecoilRestart: 0006 cut 1263. Pose 51h, frame 1 with 1 left, becomes 53h (`Recoiling` right)
  at frame 0 with 1 left; at 1264 frame 1 shows with 16, so frame 0's hold is 2 and the start
  cut ran it down once.
- ElevatorReachStance: 0011 cut 164. Pose 0Ah frame 3 becomes 02h frame 0 with 10 left, the
  same through 167 while the lock holds.
- DustArrives and TouchdownAtmosphere: 0011 cuts 10 (pose 84h, centre (204, 598), half-size 19)
  and 45 (pose A5h, dry touchdown).

### Harness note (for the integrator)

- Compare `OrdinaryBodyPicture`'s draws against the prepared OAM through the sprite budget
  (#1012): placing, piece count and order per draw, positions and styles. The body's slots and
  everything else in the table belong to the budget and the scene's picture order.
- Skip frames whose drawing the flicker hides: the art origin RAM is then stale.
- `PassageBody`: compare both sets on 0006's passage cuts (1738 on) and the indexed shaft
  passage cases that exercise `prepare_passage_shaft_picture`; their position among the shaft's
  sprites is #1013's.
- The getaway: game's `push_at_draw` is `None` while her flyby motion isn't idle, so
  `ordinary_fight_body` draws no body. The original draws her: in 0006 at cuts 1263-1264 the
  origin follows her (`$0B04` 30, then 29 as X goes 30 to 29). This is a game difference, not a
  rule; the spec has no getaway exception. The integrator removes it, or lists it in the integration
  register if a
  case depends on it, and the body-opportunity owners (#1008, #1013) give her a body on those
  cuts.
- `TouchdownAtmosphere`'s report replaces `TouchdownGraphics::ClearLandingSlots` in
  `verify::replay::movement_touchdown`'s observations.
- No masks are added.

### What game supplies that is no producer's (root's ruling, step 9)

- `ItemControls::Skipped` in `TurnInputs` and `animation::frame_of_play`: the original runs her
  item controls on every gameplay frame, and the records show their effect (the cannon delay).
  It needs an independently observed input of the scoped case, read from the records with its
  timing marked unproved. A typed Unsupported would retire every played Ceres frame.
- `PaletteOpportunity::Absent` in `frame_of_play`: the original runs her palette every gameplay
  frame (§11). Its observations (§11.2) are RAM facts of the records, so it needs the same: an
  observed input of the scoped case, timing unproved, until the owners of §11.2's observations
  exist.
- The timed special suit colour effect: `ordinary_fight_body` and `passage_shaft_body` fix §14's
  input to `false`. The original reads `$0A68` at `$90:85F6`. It needs an observed input of the
  scoped case, `$0A68` from the records, timing unproved. Its producer is this domain's part 2
  colour effects (§7), which has no issue yet; #1000's fixed-input item carries it until then.
- The played `room_inputs` supplies the preceding cut's suit selection `$0A74` and grapple
  activity `$0D32` via `suit_and_grapple`. `frame_inputs` feeds them to `PulseObservations`.
  The decoder admits Power and dormant grapple. `ordinary_room` also refuses upgraded
  suit items. The pulse's original live suit read and the dry rule's completed selection need
  their own evidence at their opportunities.
  [Appearance gaps](samus-appearance.gaps.md#the-engine-wiring) and
  [controlled pulse](samus-equipment.decode.md#hurt-palette-source).
- The `PLAYED` parts go to play_frame (#1025). The fight and shaft condition for a body drawing
  (`ordinary_fight_body`'s `Calm` with Ridley present, or the unlocked escape shaft) is scene
  composition, for #1008 and #1013.

## Her clip when the intro stands her facing left (#1064, spec §21)

### Sources

- **The placements.** Three places stand her facing left the same way: the fight's room start
  `$8B:AECF..AEF2` and the next intro room's `$8B:AF8F..AFB2`
  ([bank 8B](https://patrickjohnston.org/bank/8B/)), and the handoff, the demo input instruction
  `$91:8739..8773` ([bank 91](https://patrickjohnston.org/bank/91/); `$91:86FE` is an unused
  clone). Each stores pose 2 (facing left, normal) in `0A1C`, calls Initialise Samus pose
  `$91:F433` and Set Samus animation frame if pose changed `$91:FB08`, and only then shifts the
  pose history: `0A24`/`0A26` ← `0A20`/`0A22`, `0A20`/`0A22` ← `0A1C`/`0A1E`.
- **The comparison.** `$91:FB5C..FB67`: with the new pose's frame `0A9A` bit 15 set it returns
  (kept); with `0A1C` = `0A20` (the old pose) it returns; else `0A96` ← `0A9A` and `0A94` ←
  the step's hold plus `$12`, the start slowdown worked out at `$91:FB0E..FB5A` (the X speed
  divisor `0A66` out of a liquid). The operand is `0A20`, the pose history's newer pose before
  the shift, not the figure: `0A1C` already holds the placed pose. That is samus-intro-turns'
  "Pose history" output (its decode, RememberIntroPose). `0A9A` is 0 at each placement, so the
  step is 0 and the kept bit is clear. `$91:F433`'s standing handler `$91:F4DC` doesn't write 0:
  it sets 1 only when the new and old poses' byte at `$91:B62C` is 0 or 9 (aimed up), and
  otherwise leaves `0A9A` as it is. It is 0 for other reasons: `$90:EB02` clears it at
  `$90:EB1D` at the end of every turn (`$90:E6C3`, `E70D`, `E71C`); Initialise Samus's clear
  covers the fight's room start; the handoff runs from the pose input handler (`$90:E700`)
  before any pose change that turn; and pose 2 aims forward, so `$91:F4DC` sets nothing.
- **The colour reload, out of scope.** `$91:F449..F461`, in `$91:F433`: when the old movement
  type `0A23` is spin jumping (3) or wall jumping (14h) and the screw attack is equipped
  (`09A2` bit 8), it loads her suit's colours (`$91:DEBA`). `09A2` is 0 on every cut of
  `any-intro-0568`, `any-intro-2219`, `any-intro-4323` and `any-intro-6012`, so no intro
  placement reaches it (gaps list).
- **The placed pose is the placer's.** The room starts and the handoff choose pose 2; the spec
  gives the placement its pose as an input (samus-intro-turns and world-intro-rooms state it)
  and §21 decides only the clip.
- The same `$91:FB08` serves the ordinary pose change (decode §StartingClip) and the elevator's
  reach (§ElevatorReachStance); §21 states the placement's own case.

### RAM mapping

| Quantity | RAM | Decode |
| --- | --- | --- |
| her last remembered pose | `0A20` (with `0A22`) | samus-intro-turns' pose history, read as the cut starts |
| her step and the time left | `0A96`, `0A94` | as the animation mapping above |
| the start slowdown | `$12` at `$91:FB5C` | `0A66` dry, 3 under water, 2 under lava or acid |

### Records

| Vector | Cuts | Observation |
| --- | --- | --- |
| R-place-room-start | any-intro-0568:1650 → any-intro-2219:0 | `0A1C` 0 → 2, `0A20` 0 → 2, `0A24` 0 both; `0A96` 0, `0A94` 0 → 10 (the standing-left clip's step-0 hold, `0A66` 0) |
| R-place-handoff | any-intro-2219:395 → 396 | handler `0A42` E6C9h → E713h; `0A1C`, `0A20`, `0A24` 2 throughout; `0A96` 0, `0A94` 15 → 14, the turn's animation after a kept clip |
| R-place-discovery-start | any-intro-2219:1297 → 1298 | the next intro room's start (`$8B:AF8F`, `1A57` 0 → 1, handler E713h → E6C9h); `0A1C`, `0A20`, `0A24` 2 throughout; `0A96` 0, `0A94` 3 → 3, kept, on a cut with no turn of hers |

No record has her figure and her last remembered pose differ at a placement, so the records
can't tell the two operands apart; the source settles it, and C-place-remembered-only states the
case.

### Harness note

Compare `0A96` and `0A94` at the placement's cut. The room start's cut has no turn of hers, so
the cut's after is the placement's. The handoff's cut runs her turn after it, so the comparison
is the frame's (placement, then §2's clip moving on). The hold is content: the recorded vectors
give the game's 10, the constructed ones an invented hold; the integrator reads the imported
standing-left clip. Game's `Actor::stand_left` compares with the carry's `prior_pose`, the same
history word, and leaves out the start slowdown, which is 0 in the intro's rooms.

### Reference model

$TEMP/collab/samus-appearance-1064/placement.py. It agrees with the 7 `[[intro_placement]]`
vectors (do-nothing 4/7) and, read from RAM, with the three recorded placements: the fight's
room start's step 0 with 10 left (do-nothing: 0, wrong), the handoff's 14 after the turn's tick
and the discovery start's kept 3 (do-nothing agrees with both, as the clip is kept).

## Appearance program and mounted frames (#1178, spec §22)

### Sources and comparison

| Entry | Source |
| --- | --- |
| AppearanceProgram | [Bank 90](https://patrickjohnston.org/bank/90/) `$90:8011..8065` gives the exact rising check and countdown. `$90:82DC..8323` selects the step reached. `$90:8344..8345` leaves a rest's timer alone. `$90:84B6..84E2` preserves the reached end until the later pose change, or changes to the redirect's destination before its hold is read. The running controls and sound calls are listed in Sources per entry. |
| AppearanceClipLook | The original selects the drawing and tile material from the displayed figure and frame. See OrdinaryBodyPicture above and [Bank 92](https://patrickjohnston.org/bank/92/), `$92:8000..808C`. The [body importer](../../../../crates/import/src/samus/body.rs) projects the pieces. The [clip importer](../../../../crates/import/src/samus/clips.rs) mounts each picture and its tile selection together at the compact position. The alternate look itself is a #1178 content rule and uses invented frames. |

Compare `0A96` as her compact position, `0A94` as time left, and `0B3E` as boost stage and
laps, using the existing mapping in State, The importer and The harness above. The program row
position uses the same mapping already used in `crates/verify/src/replay/appearance.rs` and the
imported body frame. The original's stored frame numbers can skip an operand after a loop or
end. Compact positions keep every control that is itself a step. Preserve the existing step
mapping for art, paces, marks and control destinations. No field masks are added.

### Carried progress

The shared cursor has positive holds. The borrowed facts remain distinguishable without
extending the shared interpreter. A positive time is saved on its selected step
with that hold. Time zero uses `Before` at the selected step with a hold of one.
For playback the owner submits that step as `On` with one left, so its successor is due.
That also preserves a final terminator even if its successor is just beyond the last row.
Neither representation borrows the program's repeat counter. Movement, drawing and stride
contact read the selected step and exact time through the Appearance projection.

A newly reached rest leaves zero in the appearance observation. A shared ordinary
hold of one can stop its walk at that row, with the resulting saved progress representing
the selected row with zero. Distinguish arriving at a rest from counting down a carried
position. A held pose change can select a rest in the new figure with a positive
time left from the old clip. At the last carried terminator with no successor, the observed
position and time remain available even when there is no row to play. The ordinary played
handoff starts the pose Movement chose and writes its start's time that frame.

The native 16-bit countdown can go below zero before the selected step is read. With 0 on
a rising show, the exact test for 1 fails and the next ordinary show's hold replaces that
temporary value. A rest reached from 1 leaves zero, as in the records. A forced zero on a
show immediately before a rest exposes a pre-existing constructed-case difference. The
original's rest would preserve the temporary value of 65,535 there, while the existing
`C-contact-zero` vector preserves the model's admitted zero result. No such transition was
found on the installed ordinary records. This round carries the existing vector and does
not broaden the timer past §1.5. See the
[retained boundary](samus-appearance.gaps.md#saved-progress-and-the-zero-time-rest).

At restore, read the saved figure and progress against their mounted content. For the
ordinary body and tiles, query both consumers with the position the turn leaves, even when
that turn advanced the previous figure's clip or held a rest. The locked elevator's standing
picture keeps its own §13 route. Existing pending video work and its source identity continue
through publication. Compare ordinary sprite maps at their existing draw boundary, and
the transfer selection and published strips where the current cases already observe them.
The invented vectors compare the selected body and tile material on every cut and each
restored suffix within that run's mounted look. They also query both mounted art choices
from the same carried model State without an update between lookups.
Full checkpoints still check content and rules by their existing identities.

### What the mounted content supplies

`crates/import/src/samus/rom_tables/animation.rs` bounds the search for delay lists to 256
starting positions. The compact map in `crates/import/src/samus/clips.rs` numbers only
steps, and the existing Appearance state represents positions 0 through 255. The 168
figures admitted by `data::assets::samus::map::MAP` have 2 to 46 compact steps. Every
first position has a hold. All 14 figures that can use the step-one rows of §3 supply a
shown step with a hold there. The starts use those holds at `$91:FB08..FB8C`. The current
clean `starting.rs` asks for the selected hold. The supplied cartridge content never
uses the old missing-hold fallback. The constructed `C-program-long-start` adds both
three-frame slowdowns to a 127-frame hold and saves 133 as the exact time.

The existing mark census found six shown kicks and two kicks on `again`. The latter
are the wall-jump figure's loop positions already covered by `C-ready-walljump`. All
four fast fall and both rising marks are shown steps. Every kick position has a
predecessor, as required for the readying rule. Stride contact reads a marked shown
step as described above.

The 142 distinct kept figure pairs in the current catalogue share their compact
positions within each of Running, Ball and Spring Ball. That covers 56, 30 and 56 pairs
respectively. A shorter figure's missing row is an invented-content case. The
[clip player](../../../../crates/clean/player/src/appearance/play.rs) uses the shared program
runner to decrease time above one. When the next row is absent and the time is at most
one, it preserves the exact [progress](../../../../crates/clean/player/src/appearance/progress.rs).
A kept pose retains that result. The existing clean
body query gives `MissingLook` and the ordinary upload bridge gives `SamusTiles` at the
position with no row. The record reader's native seed still requires a mapped compact
step. Its refusal for an unmapped frame stays distinct from restoring an already
admitted Appearance state.

The clip importer mounts art at each compact position. All 78 native
terminator rows have an upper tile definition in the source. This establishes a
possible mounted tile choice at the saved terminal position. The declared ordinary
handoff still normally displays the next figure in the frame that reached the end.
Drawing and tile selection from a saved terminator use an invented mounted frame in
`C-program-terminator`. The constructed alternate-look wall-jump case keeps the order
of the animation's offer and the later spin-end offer at the drawing opportunity.

### Witnesses and falsifications

| Row and cuts | What the current locked records show |
| --- | --- |
| `samus-input-poses` 434 to 450 | appearance/standing-clip seeds once and witnesses 16 dry standing updates. The next show begins on cut 443. A one-frame longer hold first changes `appearance.time-left` at that cut. |
| `chain-0057-9FBA` 232 to 239, 241 to 249, 251 to 255 | Each interval enters a rest with zero left on its first update and takes the next shown step on its second. The rest remains the selected position at the cut. Restoring at the wrong position first changes `appearance.step` at cut 233. |
| `boss-phantoon` 570 to 586 | Six rises renew on the last frame of their hold, from one. Zero on that rising step is constructed. |
| `area-maridia` 195 to 200, 297 to 298 and 391 to 392 | A backward redirect takes its destination on cut 198. Each kind of end gives the next figure on the same cut, at 298 and 392. A constructed jump gives way under the existing Movement rule. |
| `samus-screw-attack` 73 to 76 | The Screw Attack branch changes its shown position on cut 74. Its cue follows the separate bank and vector proof. This comparison checks the carried animation quantities. |

The independent reference carries the four animation observations for 59 consecutive
transitions across the seven intervals above, with 66 saved states and 308 suffix transitions
checked after restoring. Holding the preceding appearance state matches none of the 59.
The two ending observations separately confirm the immediate following row's kind and the
new figure's same-cut display. The comparison admits unchanged figures and producer inputs
where they can be read independently. It does not use the record's next animation state
as input. The bounded countdown probe distinguishes 0 from 1 with invented inputs and
confirms the rest and end windows. The 0/1 rising boundary and the final restored terminator
have constructed cases.

The queued upper and lower tile definitions match the source selection on all 59 carried
cuts, including all three rest cuts. Twelve cuts change at least one queued definition.
Using the compact ordinal as an original frame number first changes the queued tile
identity on `samus-screw-attack` cut 74 and differs again on the next two cuts. Compare
tile identities only where the selected half has a definition. A missing lower half has
no new lower transfer, so its prior identity is not a current output.

The standing clip reads the installed holds. Adding one frame to the imported
standing delays first changed `appearance.time-left` on cut 443. Restoring the
importer recovered all 16 updates, restorations and the original observation
digest. The [paired look test](../../../../crates/verify/src/replay/appearance/tests.rs)
also replays those turns with the picture and tiles changed at the starting
position. The two runs keep the same state, events and read-ahead. Restoring a
checkpoint from the other content selection fails at admission.

The companion cases are ridley/ordinary-picture, both getaway cases comparing
step and time, appearance/elevator-standing-picture and
appearance/elevator-standing-suspended. The constructed faults separately detect
time spent while held, missing branch sound, early read-ahead, retiming a kept
clip, old-figure art, independent picture and tile replacement, and lost rest and
terminator progress.

## Uploaded strip sources

The importer decodes each ordinary and elevator strip into pixels. The verifier reads
the ordinary definitions at the locations in `Places::samus_tile_pointers` and checks
both lengths, the source and the encoded pixels against the cartridge.

- **LEGACY** `SamusUploads::observed_source` holds the first source per upload.
  Channel 1 advances through the first strip before the second starts. Its terminal
  offset wraps within the source bank. Keep this association while the exact
  publication tests compare the channel after a transfer.
- **LEGACY** `StandingArt::observed_source` connects each standing strip to its
  source span. The suspended standing replay compares the strips serviced on
  publication. The whole batch must resolve before a single row can be written.
  Retire the mapping once the receipts and checkpoint no longer need those spans.

Both associations come from the [import locations](../../../../crates/import/src/content.rs).
The [uploader](../../../../crates/game/src/commit.rs) checks the selected records at publication.
