# Samus moving through the world: decode notes

For the observer, the adversary and the domain harness's decoder only. Implementers never see this
file (MODEL §5). It holds every source the spec draws on: the original's routines, its RAM and its
codes. Addresses are the bank logs' (`$TEMP/c4a/logs*`, https://patrickjohnston.org/bank/).

## How the spec was made

Behaviour first: the 32 rows in `tools/oracle/movement_rows.txt`, cached in
$TEMP/collab/more-caches/cache, were dumped per frame ($TEMP/obs-ground/dump, output in
$TEMP/respec-motion/out) and read over time. The
previous spec's arithmetic, which was pinned from the bank logs, was reused only for exact values
and edge cases. Vectors come from $TEMP/respec-motion/scripts/vec.pl (frame selection), `tag.pl`
(entries) and `lead.pl` (perceivable quantities and lead-ins); the constructed ones were worked by
hand from the rules, and `cons.pl` rewrote them to perceivable quantities.

**Row names.** The vectors and the spec name the chain rows by opaque ids, because a chain row's
name carries a room header's address:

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
| r09 | chain-0314-DAE1 |
| r10 | chain-any-0003-DFD7 |

**Frame selection for recorded vectors.** Record N is the State before, record N+1 after; the pad
is record N's. Taken when: the frame counter `05B6` advances by one (no lag); `0A66` is 0; the
movement type `0A1F` is one of the domain's; the pose `0A1C` and the radii `0AFE`/`0B00` are the
same at N and N+1 (or, for a landing, `0B36` goes from non-zero to 0 with y's subpixel FFFF); the
slope flag `0DBA` is 0 at both; extra run `0B42` is below 2.0 (no speed booster); the x move equals
± the frame's total speed `0DBC`.`0DBE`; in the air, `0DC6` is 0 at N+1 and the y move equals the
frame-start vertical velocity, or 0 at the apex; on the ground, y unchanged with y.sub FFFF and the
floor (y + y radius) on a 16 px line. Excluded rows: chain-0220-D017, chain-0224-D0B9,
chain-0232-D5A7, area-maridia (water), terrain-quicksand, samus-ceres-push (pushes). area-brinstar
and samus-square-slope-reserve give few or none (elevator, slopes). At most one vector per kind
(activity, vertical, drive, pad direction, run) per row, nine per row. The pad's bindings are taken
as the defaults (jump A `0080`, run B `8000`, shoot X `0040`); a row with other bindings would be
misread (not checked: `09B2`-`09B6` are not in the dump).

**Lead-ins (`lead.pl`).** A vector's start must be *plain* (spec §1.2's last paragraph): `0B3C` ≠ 0
or `0B42` = 0; `0B4A` = 0, or 1 with `0B46` > 0; `0B36` = 1 only with a non-zero magnitude;
`0B36` = 2 with magnitude 0 only in an airborne movement type (2 outside the take-off poses, 3, 6,
8, 12h, 13h, 14h); `0B36` = 0 only with magnitude 0 outside those types. On the ground `0B36` = 2
with a non-zero magnitude is plain: it is the speed she keeps on the ground (`FollowingTheGround`), which the
vertical speed shows (the ground handlers' vertical move `$90:923F` reads no speed, and a ground
movement type landing is "no change" in `$90:E676`). `0B36` = 2 with magnitude 0 on the ground is
not plain: a change of shape or the ball on the ground then moves her under the pull (`$90:92C7` and
`$90:92B8` test the direction alone),
where with `0B36` = 0 it doesn't; no record has one outside a bomb jump
(samus-bomb-jump-vertical 1036), and a start gives it as `falling` (spec §1.2, BG2; gap 29). From
the checked frame
`lead.pl` walks back while each frame passes the selection test above, with radii free to change
(a pose may change only from movement type 0, 1 or 10h on the ground into a jump, spin, fall or
turn, from a take-off pose into a jump, or by aim alone, which the x-move test keeps clear of the
arm-pump step), to the nearest plain start, at most 120 frames. A world of open air takes the floor
of a ground frame met on the way if every later airborne frame stays above it. A start with a bounce
in play drops the vector. Of 149 recorded frames, 118 were kept (gaps-v3 dropped six, below), 23 of them with a lead-in of 1 to
12 frames; 31 are dropped (no plain start reachable). The two constructed moonfall vectors were
dropped: they set the moonfall as a start value, and no lead-in through a turn's end is worked yet.

## State

| Quantity | RAM | Decode |
| --- | --- | --- |
| position | x `0AF6`.`0AF8`, y `0AFA`.`0AFC` | as is |
| horizontal speed | `0B46`.`0B48`, facing `0A1E`, `0B4A` | magnitude `0B46`.`0B48`; leftward when facing left (`0A1E` low byte 4) with `0B4A` ≠ 1, or facing right or the screen with `0B4A` = 1 |
| dash | `0B42`.`0B44` | as is |
| vertical speed | `0B2E`.`0B2C` (a magnitude), `0B36` | `0B36` = 2: + magnitude; else − magnitude (two's complement over 32 bits) |
| bounces | `0B20` low byte | 0, 1, 2 |
| dashing | `0B3C` | ≠ 0 (the running momentum flag: written 1 by `$90:9796`/`$90:97CC`, cleared by `$91:DE53`); written back as 1 or 0 |
| pose | `0A1C`, `0A1E` | body and action from the movement type `0A1F` (below); facing `0A1E` low byte 4 Left, 8 Right, 0 Screen |

What she remembers (spec §1.2), for the decoder and the adversary only: carrying on and skidding
are `0B4A` (0 follows the pad, 2 carries on, 1 skids; a skid of zero is `0B4A` = 1 with `0B46` =
0); a dash to lose is `0B3C` = 0 with `0B42` ≠ 0; the moonfall is `0B36` = 0 in the air; a spin
carried on is `0A27` ∈ {3, 14h}. None is in the spec's State but dashing (`0B3C`, the table above)
and jump held through. The horizontal speed's sign is exact
except for the skid of zero, which the spec states as a behaviour.

Pose decode by movement type: 0 Upright Still (poses 00, 9B face the screen); 1 Running; 2
Jumping (TakingOff for 4B, 4C, 55-5A); 3 Spinning; 4 Ball, Still for 1D, 41, else Rolling; 5
Crouched Still; 6 Falling; 8 Ball Falling; E, 17, 18 Turning; F by pose: 35, 36, F3 Crouching, 37,
38 Morphing, 3B, 3C StandingUp, 3D, 3E Unmorphing; 10 Moonwalking; 11 SpringBall (Still for 79,
7A, else Rolling); 12 SpringBall Jumping; 13 SpringBall Falling; 14 WallJumping; 15 AgainstWall.
Other types are outside the domain (0A knockback, 16 grapple, 19 damage boost, 1B shinespark).

**RAM shape** (fields decoded as one word copied as-is): none. Positions, speeds and the dash join
two words; the two speeds are signed from a magnitude and a direction; bounces are mapped.

**Inputs.** pad held `8B`, newly pressed `8F`; the items switched on are `09A2`, the equipped
items (0001 varia, 0002 spring ball, 0004 morph ball, 0008 screw attack, 0020 gravity, 0100
hi-jump, 0200 space jump, 1000 bombs, 2000 speed booster, 4000 grapple, 8000 x-ray), which is
progress's items switched on; the bridge hands that set over as it is;
spin turned far: animation frame `0A96` ≥ 0B (≥ 1B in poses 81, 82); elevator moving: `0E18` ≠ 0.

## Sources per entry

Each entry lists only the routines or branches that carry its content, not the helpers it shares
with others (adversary-2 §1's count): 2 of 18 entries (11 %) are single-routine, marked *,
and `cleanroom mirror` agrees.

| Entry | Source |
| --- | --- |
| SpeedBuildsAndBrakes | `$90:9BD1` and its table (the speeds by situation), `$90:9A7E` (speed-up), `$90:9B1F` (braking), the standing, crouching, transition, ran-into-wall and facing-forward handlers' tail stops in `$90:A337`'s table, `$90:A521` (the ball) |
| Dash | `$90:973E`, `$90:97D5` (the cap), `$90:9789` (the booster's cap, `$90:9F0D`), `$91:DE53` (losing it), `$90:E5CE` (the wall stop's share) |
| Dashing | `0B3C`: set in the running handler's speed `$90:9789`..`$90:97D2` (movement type 1, run held, not submerged: `$90:976E`); cleared by `$91:DE53` from the movement handlers, before the animation (`$90:A3D0` standing, not 00h or 9Bh; `$90:A551` the ball 1Dh/41h following the pad with `0B36` = 0; `$90:A5D9` the falling ball; `$90:A685` the ground turn; `$90:A6CF`, `$90:A712` the spring ball's; `$90:A768` against the wall; `$90:A79E`, `$90:A7BB` the turns in a jump and a fall; `$90:E5E9` the wall stop), and from the pose change, after it (`$91:EC76` command 1, `$91:ECD3` command 2, `$91:EC8E` command 8 and 6 falling into it, set by `$91:8304` from `$91:8332` on a failed lookup; `$91:F66F` the spin reversed; `$91:FA45` the ball turning); `$90:A57C` (crouched: the dash 0, the flag kept); `$91:F8D3`, `$91:F952`, `$91:F98A` (a turn's start joins the dash, the flag kept); `$91:EB88` (`$91:EBC3`: a super special or special pose skips the command), `$91:E8B6` (a landing writes its own pose and command 5 over the pad's) |
| TurningRound | `$91:F543` (turn start and spin reverse), `$90:A68F` (turning handler, its sink and its end), `$90:A67C` (the creep), `$91:81A9` with `$91:82D9`, `$91:8304` and `$91:ECD0` (letting go: the failed transition lookup's stop command clears `0B4A` after the move) |
| AimingAndShooting | `$91:EADE` (the step: any prospective pose `0A28` of the running movement type, her own included), `$91:82E4` (the failed lookup's decelerate command keeps her pose as the prospective pose, so a running pose braking steps every frame), `$91:81E4` (a found row naming her own pose sets no prospective pose: no step), `$94:971E` (its block stop), `$90:A3AD` (the shot) |
| RidingTheElevator* | `$90:A392`, `$90:A397` (two branches of the facing-forward handler); the body: `$90:EC22` (the radius from the frame's pose) runs under the normal state handler, not the ride's `$90:E713` that `$91:E3F6` installs |
| Jumping | `$90:98BC` (the speed table; `$90:9919` and `$90:99A6`, the booster's share of the dash), `$91:FBBB` (take-off), `$91:F624` and `$91:F8D3` (jump starts), `$90:A488` (space jump); jump held through: the count `0AF4` (`$90:EAB3`, from `$90:EB35`'s draw once a gameplay frame: `INC` with jump held now and in `0DFE`, else `STZ`), the one-frame pose input handler `$90:E926` (count 1 to 8: jump ORed into `8F` for `$91:8000` alone, `STZ 0AF4` at `$90:E93A`), installed by `$91:F1EC` (landed, downward result grounded: `$90:E676` gives it for movement types 2, 3, 6 and 14h, and Ah and 19h out of scope) and by animation delay instruction 8 `$90:8370` (the turns, A4h-A7h and E0h-E7h, BFh-C4h; not when `0A28` is 4Bh, 4Ch, 19h or 1Ah) |
| FollowingTheGround | `$90:923F` (the pull), `$90:E61B` (walking off); the kept speed: `$90:923F` again (the ground handlers' only vertical move reads and writes no speed), `$90:E676` (landed in a ground movement type: no change, so `$91:F010` doesn't run), `$90:A61C` with `$90:92C7` (the change of shape moves by it when `0B36` ≠ 0; `$90:A640` clears it on landing); the ball on the ground: `$90:A521` (morph ball) and `$90:A69F` (spring ball) call `$90:92B8`, the clone of `$92C7`, on both branches (`A549`/`A569`, `A6C7`/`A6E7`): with `0B36` ≠ 0 it runs `$90:90C4` and `$90:90E2` (moves by the speed, then the pull grows it) and returns carry set, which skips `$90:923F` (no ground pull) and, at rest, the halt at `A551`-`A561`; `$90:E676` gives 04 for movement types 4 and 11h, so `$91:E931` returns and the floor doesn't land it (BG1), `$91:EFEF` (walking off: speed 0, unless `0B36` = 1: `$91:EFEF` then keeps the speed and the direction, item-charge-beam 7 → 8 keeps 2.4000 up), `$90:98BC` (a jump sets it) |
| MovesAsShePosed | `$90:A337` (the handler of the frame-start pose), `$91:EB88` (the pose taken after) |
| RisingAndFalling | `heading down` is `0B36` = 2 as the animation reads it (`$90:8032`, the rising hold), after the movement handler and before the pose change: a ceiling's down (`$91:E8E5` → `$91:EFC4` → `$91:EFDF`), a landing's none, a walk off's down and a bounce's up come at the pose change (0 in the moonfall, `$90:913A`; a speed kept on the ground keeps its direction, `$90:923F`); `$90:90E2` and `$90:913A` (gravity), `$90:910C` (the limit), `$90:8FDC`, `$90:9046` and `$90:90C4` (the rise's end: `0B2E` read as signed, ends when negative), `$91:F22B` (bounce 2 at 0.0); `rising` is `0B36` = 1 at the frame's end, which the ground handlers keep as they keep the speed (`$90:923F` writes neither), so a crouch the unmorph's end hands over in a rise holds it (item-charge-beam 7) |
| DriftInTheAir | `$90:900D`, `$90:9174`, `$90:91A8` (normal jump and fall), `$90:906C` and `$90:9093` (spin; its stop still calls `$90:8EA9`, which adds the extra run speed) |
| Moonfall | `$91:EBAF`, `$91:F36E` (the hand-over), `$90:913A` (no limit with direction 0), `$90:9D35` (the wall-jump test reads no direction), `$90:99CD` (the kick sets direction up); the turn in it: `$90:A790` and `$90:A7AD` (turning in a jump, in a fall) call `$90:92B8`, which with `0B36` = 0 returns carry clear, so `$90:923F` (the ground pull) runs and `0B2C`/`0B2E` are not touched; `$90:E65A`/`$90:E676` give 04 (no change) for movement types 17h and 18h |
| WallJump | `$90:9D35` (arming and kick test), `$90:90B3` (one distance, `$90:9E9F` = 8, for both), `$91:FA0F` (kick), `$94:967F` (the probe) |
| Landing | `$91:F010`, `$90:A640` (upright and changing), `$91:F1FC`, `$91:F25E` (the ball): by `0B20`, `$91:F20A` (not bouncing: `0B2E` `CMP #3`, read after `$90:90E2` grew it, since `$90:90E2` copies the speed to `$12.$14`, grows `0B2C`/`0B2E`, then moves by the copy), `$91:F22B` (first bounce: any speed, rises at `$90:9EB5` − 1 = 0.0), `$91:F245` (second bounce: rests); spring ball `$91:F27F`, `$91:F2A3`, `$91:F2C0` alike |
| TravelledDistances | `$90:9373`..`$90:946D` (ordinary move results), `$90:9826`..`$90:98BB` (enemy-shortened moves), `$94:971E`..`$94:97BE` (signed block-adjusted travel), `$90:EB02`..`$90:EB1A` (interval clear); `$90:B218`..`$90:B2F5` (W1 inheritance) |
| BlocksStopFlush | `$94:9722`, `$94:976B` (a 0.0 move skips block collision), `$94:8F49`, `$94:8F82` (horizontal and vertical block collision), `$94:8D2B`, `$94:8DBD` (stepped), `$94:9543`, `$94:959E`, `$94:95F5` (the order), `$90:E4AD` (the limit) |
| WallsAndCeilings | `$90:E5CE` (wall), `$90:E606` and `$91:EFDF` (ceiling) |
| SolidEnemies | `$A0:AAC8`, `$A0:AA53`, `$A0:AABC` (overlapped: next enemy, then 0 so blocks run), `$90:9D80`, `$90:9DF8`, `$90:93B1`, `$90:93EC` and `$90:9440` (enemy test first; on a hit the move skips block collision, as the bank log's zebetite-skip note says) |
| SlopesCarry | `$90:9376`, `$94:87F4` (seat after every horizontal move, sets `0DBA`), `$90:924C` (the pull reads `0DBA`), `$94:976B` (a 0.0 vertical move skips block collision), `$94:976F` (cleared by a non-zero vertical move), `$94:8E38` (square slope stop sets it), `$94:86FE` (rising into a non-square ceiling slope: `$12 = max(0, ...)` and `$14 = 0`, so no move), `$94:87E4` (the floor slope stop is `max(0, ...)` too: never upward); the carry: `$94:95A1` (`$18` = y + `$12.$14` with the subpixel carry, so the target row includes it) and `$94:879E`..`$94:87EE` (`$12 = max(0, $12 + top − 1 − ($18 + 0B00 − 1) % 16)`, `$14 = 0`: the move is the uncarried pixel part corrected by the carried row); `$94:8790`/`$94:8717` (only the block at her centre column), `$94:87B9`/`$94:8742` (a ceiling never stops a downward move, a floor never a rise) |
| WordwiseTopSpeed* | `$90:9A99` |
| PoseFollows | `$91:EB88` (one change a frame: super special `0A2C`, then special `0A2A`, then `0A28`), `$91:E8B6` (the vertical collision result `0DC6` overwrites the pad's `0A28` and sets command 5), `$91:EADE` (the wall stop overrides both); the spec's three items fold the wall stop into `WhatSamusMovesMet` and the lookup failure into the chart's last rows, `$91:EC85` falling into `$91:EC8E` (the dash goes with the speed); the morph ball: `$91:F404` runs `$91:FDAE` then the pose's initialisation, and for the morphing transition 37h/38h `$91:F7CE` tests `09A2` bit 0004: without it `$91:F7EC` puts the old pose back, so `$91:F404` returns carry set (the pose changed under it) and `$91:EBEE` skips the lowering and `$91:ED0E`'s write: no lowering, no placement, no fall-back row (r02:489, pose 28h with 0600h pressed and `09A2` = 0, stays 28h at y 00B0) |
| PadChart, discovery release | At `any-intro-4323:127`, the prospective-pose words $0A28/$0A2A/$0A2C are absent and the ordinary command $0A2E is clear. At 128, only the ordinary pose and its command are present. The proposal is the current running-left pose. The base speed in $0B46/$0B48 is 2.75 px/frame on both cuts and at 129, when the proposal carries. $91:8304 chooses to keep running and decelerate when this speed is positive. The cache has no watch for that branch. $91:8682..8693 restores the ordinary selector while the current update is in flight. The neutral current sample reaches ordinary pose input, and the later resolver at $91:EB88 is skipped. The current pose and both remembered poses carry. See [screens-playback](../screens/screens-playback.decode.md#sources-and-observations). |
| PadChart | `$91:81A9` (a row fits when its newly-pressed and held masks are all set; first fit wins; same pose: no change), `$91:81F4` (bindings to default bits), the transition table `$91:9EE2`..`$91:B00F`, `$91:F404` (crouched into standing: the bottom edge kept, y − 5; `$91:8087`'s own y − 5 is dead); the last rows: `$91:81DB` (pad 0 or no fit, unless the pose's table is empty), `$91:82D9`, `$91:8304` and `$91:8332` (the effect per movement type), the pose definitions `$91:B629` byte 2 (the pose with no buttons), `$91:EC50` (decelerate), `$91:ECD0` (stop), `$91:EC85`, `$91:EC8E`; `$91:8146` (movement type Fh: no lookup at all, the changing-body row) |
| Aiming | the table's aim rows per pose, `$91:E9F3` (landing keeps the aim, down becomes forward), `$91:EB74` (the wall stop keeps the aim) |
| WhatSamusMovesMet | `$91:E8F2` (falling poses, `$91:E921`), `$91:E95D`..`$91:EA47` (landing poses, ball bounces), `$91:EABE` (wall-jump pose), `$91:EADE` (ran-into-wall poses, the aim step's block); walking off from the crouch: `$90:E65A` gives 00 (airborne) for movement type 5 as for 0, 1, 10h and 15h, so `$91:E921` hands over 29h/2Ah, upright falling (item-charge-beam 7 → 8: 28h → 2Ah) |
| AnimationEnds | the end unless a jump: instruction 8 `$90:8370` (`$90:8378`..`$90:838D`: `0A28` ∈ {4Bh, 4Ch, 19h, 1Ah} returns with no request; in the demos, `0A60` = E91Dh, it never does); `handed over` is `0A32` = 3 with `0A2C` bit 15 clear; the animation delay table `$91:B010` (its go-to-pose instructions), `$91:EB88` (the super special pose wins); the unmorph's end: 3Dh/3Eh's sequences `$91:B4E6`/`$91:B4EA` end in instruction Dh (`$90:84B6`) to 27h/28h, the crouch, with no test of the air (records: boss-kraid-defeated 779-782, item-charge-beam 5-7, item-reserve-tank 1115-1116); the morph's end: instruction 9 (`$90:839A`) chooses the ground ball when the speed magnitude `0B2E`.`0B2C` is 0 and the air ball otherwise (spec question 20) |

**The pose chart (spec §7).** The pad chart is the transition table regrouped by situation, with
facing made relative (forward, back) and aim moved into one rule, so neither the table's layout,
its pose numbers nor its row order appear. Situations map to movement types `0A1F`: standing 0
(and the landing poses A4h-A7h, E0h-E7h), running 1, taking off 2 (4Bh, 4Ch, 55h-5Ah), straight jump 2,
spinning 3, ball 4 and 8, crouched 5, falling 6, turning Eh, 17h, 18h (crouched: 43h, 44h, 97h-9Ah,
A2h, A3h), moonwalking 10h, wall jumping 14h, against the wall 15h. A moonwalk pose's `0A1E` is
the way she walks (4Ah: 04), so its spec facing is that way. The effects are the commands `0A2E` 1
(decelerate), 2 (stop), 6 (kill x speed, falls through into 8) and 8 (kill run speed); command 5
(vertical collision) is the `Landing`, `FollowingTheGround`, `WallsAndCeilings` and `WallJump`
entries. Command 6 has no RTS and falls through into command 8, so a change that kills the run
speed also zeroes and cancels the dash: `PoseFollows`'s last fact.

**Pose-chart vectors.** $TEMP/pose-chart/tr.pl lists every recorded pose change in the
$TEMP/gaps-v3/out dumps (2,651 changes, 343 kinds: most are aim changes while running);
$TEMP/pose-chart/tt.pl prints the transition table and pose definitions from the ROM by pose;
$TEMP/pose-chart/gen.pl turns the list in $TEMP/pose-chart/list.txt into the `[[pose_step]]`
entries, with the pose decode above and aim from the pose's name. The record is N, the pad N's,
just pressed N's pad less N−1's, the after pose N+1's. `met` was set by hand from the movement
types (airborne to ground: floor; ground to falling: no_floor; to 15h: wall; to 14h: wall_kick;
from 0Fh, Eh, 17h, 18h or a take-off pose: animation_end).

**The chart's ranks.** The spec's rows are ranked (pressed first, more buttons
first, "beats" for the rest) rather than listed in the table's order. $TEMP/pose-chart/chk.pl
with the rows in $TEMP/pose-chart/spec.pl compares the ranked chart with `$91:81A9`'s first fit
over every pad (each of 8 buttons not held, held or newly pressed; left with right and up with
down skipped) for the right-facing poses 01h, 03h, 05h, 07h, A4h, A6h, E0h-E6h, 09h, 0Bh, 0Fh, 11h,
4Bh, 55h-59h, 4Dh, 51h, 15h, 17h, 69h, 6Bh, 19h, 1Bh, 81h, 29h, 2Bh, 2Dh, 6Dh, 6Fh, 27h, 71h, 73h,
85h, 1Dh, 1Eh, 31h, 79h, 7Bh, 7Dh, 7Fh, 25h, BFh, 8Bh, 8Dh, 9Ch, 2Fh, 87h, 8Fh-A0h, 43h, 97h, 99h,
A2h, 35h-3Dh, F1h-FBh, 4Ah, 76h, 78h, 83h, 89h: 0 mismatches. C1h and C3h (aimed moonwalk
turns) are never a moonwalk row's next pose (4Ah's jump row names the unaimed BFh), but they are
reached: the turn is re-picked from the moonwalk's shot direction (`$91:F9EA`, the turn re-pick
row below), so the spec's cell says "aim kept" (adversary-14 F2). The ground
turns aimed up or down-right (8Bh, 8Dh) have only press-jump rows, and 9Ch's table is empty, so
it turns as in the air.

**Both facings and the drawn gun (chart-left, 2026-11-07).** `chk.pl` now also runs every pose's
mirror (`mirror.pl` pairs each pose with the one whose name swaps right and left: 02h, 04h, ...,
0Ah, 0Ch, ..., 49h, 75h, 77h, ..., 84h, 8Ah; `FACE=R`, `L` or both), sets the facing per pose for
facing-dependent rows, and tells the gun-extended poses (0Bh/0Ch, 13h/14h, 67h/68h, by name) apart
as their own pose, with 13h/14h and 67h/68h added as situations. Every pad, both facings:
**0 mismatches** (`FACE=R` and `FACE=L` each print `mismatches 0`). Before the fixes the left
facing gave 1,464 (the moonwalk's both-aims row as `spec.pl` still had it, already right in the
spec, and the take-off below), and the gun 7,438. What the run found:
- The take-off facing left (4Ch, 56h, 58h, 5Ah) has a row hold right → 30h (turn) that its
  right-facing mirror (4Bh, 55h, 57h, 59h) lacks, placed before hold shoot: spec row "facing left:
  back held; beats shoot held". No record reaches it (every recorded take-off ends by its
  animation the next frame). A take-off lasts one frame and its animation's end always decides
  the next pose, so the pad never decides during it in play: the row is unreachable, left out of
  the spec, and the checker reports it as known.
- The straight jump aiming down facing right (17h) has hold right + jump + shoot → 13h after the
  diagonal rows; 18h has a second left + jump + aim-down row in its place. Spec row "aiming `Down`,
  facing right: forward, jump and shoot held"; C-chart-i, C-chart-j.
- The gun: every row naming shoot whose pose is `Forward` running, jumping or falling goes to
  0Bh, 13h or 67h. 0Bh's and 67h's hold-forward rows go to themselves, 09h's and 29h's to
  themselves (spec "gun as it was"); 13h's hold right goes to 51h (stowed). 13h lacks 4Dh's and
  51h's hold jump → 4Dh, so jump alone is the lookup failure; 67h lacks 29h's up + back and
  down + back → 87h, so up or down wins. Landing (`$91:E95D`: E6h/E7h with shoot held, else
  A4h/A5h or the aimed landing poses), walking off a ledge (`$90:E3E0` 29h/2Ah) and the take-off's
  animation end (4Bh → 4Dh) all give stowed poses.
- Records: G1 r08:394 (09h → 0Bh), G2 samus-ceres-push:858 (0Bh kept, pad 8100), G3 r04:262
  (29h → 67h), G4 r04:263 (67h kept, pad 8100), G5 samus-ceres-push:828 (4Dh → 13h), G6
  samus-ceres-push:829 (13h kept, pad 0080, handler `$90:A337`), G7 r08:243 (13h → 51h), G8
  samus-grapple-release:231 (68h → 2Eh, pad 0500, handler `$90:A337`), G9 r04:498 (19h → 13h).
  samus-ceres-push:524-529 hold 0Ch with pad 0 (the pose input isn't run there; not used).

**Forward and jump held in a straight jump (jump-tie, 2026-11-07).** The implementer's tie check
found the spec's "forward held" (striding) and "gun stowed: jump held" (together) rows both fitting
with forward and jump held, and nothing deciding between them. The table decides: in 4Dh/4Eh,
51h/52h, 13h/14h, 15h-18h and 69h/6Ah the hold forward + jump row (right + jump or left + jump →
51h/52h, moving forward) comes before hold jump (→ 4Dh/4Eh) and hold jump + shoot, in both
facings (`$TEMP/pose-chart/tt.pl 4D 4E 51 52 13 14 15 16 17 18 69 6A`). So forward wins: spec row
"forward held; beats shoot held and jump held". `chk.pl` reported 0 mismatches because its
`desc` names 51h and 4Dh alike (Jumping/F/F, no legs), so it never saw the legs. Reading every
situation's same-rank row pairs, this is the chart's only undecided one (the rest are exclusive,
ranked apart or have a "beats"). Records: L1 r07:224 (4Eh → 52h, pad 0280, nothing new; r05:176
the same), L2 samus-ceres-push:772 (4Dh → 51h, pad 0180, nothing new). C-chart-j (18h, left +
jump + shoot) takes 18h's left + jump → 52h, the first fit, so its after has the legs striding;
the vector had them together.

**Adversary-16's spec items (adv16, 2026-11-07).**
- The aimed-down straight jump facing left (§5b). 18h's table has no left + jump + shoot row: in
  17h's right + jump + shoot → 13h slot it repeats left + jump + aim-down → 6Ch, so left + jump +
  shoot falls to left + jump → 52h (`tt.pl 17 18`). The spec's general rows give the same (forward
  held beats shoot and jump held), so no facing-left row is missing; the spec now says so beside the
  table. C-chart-i (17h → 13h) and C-chart-j (18h → 52h, striding) agree with the table.
- The strict checker. $TEMP/adv16/chk.pl (every pad, both facings) and $TEMP/adv16/pstep.pl
  (every `pose_step`) decide by rank and "beats" alone and fail when more than one row survives,
  whatever the rows' results; `desc` now carries the legs (51h/52h "moving forward" → `/S`).
  Every pad: 0 ties; the only mismatches (1,080) are the take-off's facing-left hold right → 30h
  row above, left out as unreachable. Pose steps: 36 decided by the chart, 0 ties, 0 mismatches
  against the vectors or the table; 12 are decided by `AnimationEnds` or `WhatSamusMovesMet`.
- A spin reversed early. `$91:F624` skids (base += extra, extra 0, `0B4A` = 1) when the old
  movement type `0A23` is 3 or 14h. `$91:EB88` writes the old pose after every pose it sets
  (`$91:EBF8`), so `0A20` is the spin itself from the spin's first frame: every reversal skids. Only
  the wall-jump check reads the old-old type `0A27` (`$90:9D38`). Record: r05:537 (19h from 26h at
  536; left + jump → 1Ah, `0B4A` 0 → 1, x +1.6000 the old way): SR1. Others: r07:92, r08:231,
  samus-ceres-push:868 (the spin's third or fourth frame).
- Landing while the body changes shape. `$90:E61B` takes the landed result from `$90:E676` by
  movement type: Fh (and Eh, 17h, 18h) give 4, no change, so `$91:E931` sets no pose, and
  `$91:8146` runs no lookup for Fh. The pose runs on to its animation's end. Records:
  samus-mockball:70 (37h lands, kept to 74, 79h at 75): LB1; r04:331 (3Dh lands, kept to 336, 27h
  at 337): LB2; item-morph-ball:1264 and r06:16 land on the animation's last frame (1Dh, 27h).
- Wall jump readied. `$90:9DB2` sets the animation frame to Ah (1Ah screw attack) with timer 1 and
  leaves `0A1C` alone: it is animation progress, not a pose. The next frame the spin counts as
  turned far (`$90:9D55`, frame ≥ Bh). Record: samus-walljump-16:46 (81h readied, `an` 1Bh at 47),
  47 (jump pressed, 83h at 48).
- Landing while turning (adversary-17 fix 1). `$90:E676` gives 4 (no change) for Eh, 17h and 18h
  too, so no landing pose is set. Unlike Fh's handler (`$90:A61C`, which on landed + no change
  zeroes `0B2C`/`0B2E`, `0B36` and `0B20`), the turn handlers `$90:A67C`, `$90:A790` and `$90:A7AD`
  zero only `0DC6`: `0B2E`.`0B2C` keeps growing by the pull while y stays at the floor (FFFF), and
  the pad lookup still runs (only Fh skips it, `$91:8146`). Records ($TEMP/adv17s/turnfloor.pl
  over $TEMP/respec-motion/out): r02:33-36 (88h), r05:104-105 (87h), r07:258-262 (2Fh),
  area-norfair:64-67 (92h), terrain-quicksand:253-257 (2Fh), samus-ceres-push:322 (30h), the
  ground turn item-morph-ball:685 (25h; r01:615 is on a slope). Ends: r02:37 (29h) lands at 38
  (A4h, `0B2E` 0), r07:263 (52h) at 264 (A5h). Vectors TL1 (r02:33), TL2 (r02:34, lead-in 33),
  TL3 (r07:258), TL4 (item-morph-ball:685); pose steps TP1 (r02:32), TP2 (item-morph-ball:684),
  TP3 (r07:257).
- The near-wall test's gate (adversary-17 fix 2). `$90:9D35` returns before anything unless
  `0A27` is 3 or 14h; both the readying branch (`$90:9D6B`) and the eligible branch (`$90:9DDD`)
  return with neither left nor right held; with a side held both run `$A0:A8F0` and `$94:967F`,
  whose writes happen whether or not jump is newly pressed (`$90:9E05`). RW1
  (samus-walljump-16:47, lead-in 44, 45): at 45→46 (82h → 81h, right held) the test writes `0AF8`
  0 (003C.5FFF → 003C.0000) and the reversal restarts the animation; at 46→47 it readies (`an`
  1Bh) and writes 0 again (003B.2000 → 003B.0000). The wall's face is x 30h (samus-walljump-28's
  flush x 0035.0000 less radius 5); the stand-in is one block at (20h, 440h).
- Pose fit (integrator gap 9). `$91:F404` runs `$91:FDAE` before `$91:F433` (pose init) and
  `$91:FBBB` (jump transitions; the crouch lift `$91:FC8A` is there, only from 27h/28h), so the
  push precedes the speeds and the lift. `$91:FDAE`: nothing for poses 0 and 9Bh or when the new
  y radius (`$91:B62F` + pose × 8) isn't larger; `0B00` = the old radius; g = new − old. Enemy
  looks `$A0:A8F0` up then down by g (`0A3E`, `0A40`), the one-side handlers `$91:FE9E`/`$91:FEDF`
  re-test the far side at the new radius (enemy hit: revert); block looks `$94:96AB` (8 first when
  g ≥ 8, `$94:96E3` with direction Fh, frame-parity order `$94:959E`/`$94:95F5`; `$12` returned as
  |distance|) up then down (`0A38`, `0A3C`); `$91:FF20` (above: y += g − room, after a down
  re-test), `$91:FF49` (below: y −= g − room, after an up re-test), `$91:FF89`/`$91:FF98` (enemy
  only), `$91:FFA7` (both: radius < 8 refuses; else pose 27h/28h by `0A1E`, y raised when the old
  radius is under 10h). A refusal writes `0A20` back to `0A1C` (`$91:FE82`). `0AFA` only, so the
  subpixel is kept. Records ($TEMP/adv17s/fit2.pl over $TEMP/respec-motion/out, ROM radii):
  every flat landing rises by g after the floor stop (r02:38, 179, 549; r04:10, 63, 500; ...),
  crouch to stand 5 px (r02:392), PF1; open-air growth has none (area-norfair:38, 49, 62). No clean
  record meets a ceiling or a solid enemy in pose fit. Vectors PF2 (r02:179), PF3 (r02:549), U1
  gains the entry; C-fit-ceiling, C-fit-tunnel, C-fit-ball-tunnel constructed. The chart's "5 px
  up" on crouch to stand is this push, not an effect of the row.
- Pose fit, adversary 18. The push writes `0AFA` only, but the looks write `0AFC` first: a look
  stopped by a solid block ends in `$94:8F82` (`0AFC` = FFFFh down, 0 up), by a stepped block in
  `$94:8DBD` (the same writes, and a downward stop sets `0DBA`, the seat), by a touching enemy in
  `$A0:A8F0` (0); a non-square slope (`$94:86FE`) writes nothing. The old engine's
  `a_ceiling_pushes_her_down_flush_with_it` (4000h → 0) agrees, so C-fit-ceiling from FA.8000
  ends at 0100.0000, not 0100.8000. Direction Fh (`$94:96E3`) sends every non-square slope to
  `$94:86FE`'s down branch, which returns clear for a ceiling (BTS bit 7): a look up passes sloped
  ceilings; for a sloped floor in an up look's row it compares her target bottom boundary mod 10h
  (question 18). Fh only silences the PLM setups that test the direction (stations' access, save
  station, chozo hand, crumble; quicksand partly): `$94:93CE` (door) sets game state 9 for a door
  to a room and `$94:905D` (spike block) runs the damage table whatever the direction (question
  17). Mixed sides (`$91:FDBD`): the enemy table `$91:FE8A` runs its one-side re-look (`$91:FE9E`,
  `$91:FEDF`) before the block looks; the block table's one-side handlers `$91:FF20`/`$91:FF49`
  re-look first and refuse on a hit, and only then test the enemy flags for `$91:FFA7`; same side,
  `$91:FF20`/`$91:FF49` shift by the block's room. 8 first: `$94:96AB` returns carry set on the
  8 px look's hit with that look's `$12`. Skipped effects: `$91:F404` returns carry set when the
  pose is not the one asked for, and `$91:EBEE` then skips `$91:EC16`'s command, the landing's
  `$91:EFC4` (`$91:F010`: `0B4A`, `0B46`/`0B48` = 0; `$91:F1EC`: the vertical stop) included.
  C-fit-tunnel can't show it with a speed: the crouched handler halts her in the move
  (`$90:A337`), so C-fit-land-tunnel (a spin landing crouched instead) carries it.
- The shrink (`ShrinkingLowersSamus`): `$91:F433`'s init sets command 7 for the transition poses
  (`$91:F758`), and `$91:ECDA` runs `$94:96AB` at the new radius for `$91:ED36`'s distance (35h/36h
  5, 37h/38h 9; F1h-F6h 5) and adds the `$12` it returns to `0AFA` (adversary 19: the room on a
  stop, the distance otherwise); it clears the bounce state
  and Y speed only if bouncing (unreachable from the poses that start a morph). Runs only when
  the pose stands (`$91:EBEE`). Records ($TEMP/adv18s/shrink.pl over $TEMP/respec-motion/out):
  every start of 35h-38h moves y by the table's distance on top of the frame's move: r02:95, 105,
  115, 388, 405, 425; r07:28, 38, 59; samus-bomb-jump-vertical:843, 849; r04:312 and
  item-morph-ball:1259, samus-mockball:69 (17h → 37h in the air, radius 10 → 7, still 9 px).
  Vectors SH1 (r02:95), SH2 (samus-bomb-jump-vertical:849), SH3 (r04:312).
- Adversary 19. Order (`$91:FDAE`): `$A0:A8F0` up (`$91:FDFD`), down (`$91:FE1F`), the enemy table
  `$91:FE8A` (`$91:FE3C`; carry set goes straight to the revert at `$91:FE82`, so no block look
  runs), then `$94:96AB` up (`$91:FE4C`), down (`$91:FE64`), then the block table `$91:FE92`, whose
  `$91:FF20`/`$91:FF49` call `$94:96AB` again. The 8 px rule is `$94:96AB`'s own test on each
  call's `$12` (`|$12| & FFF8h` non-zero), so it covers the far-side look and `$91:ECDA`'s look;
  the 8 px look's `$12` is `($12 & FFF8h) | 8`, ±8 for every |distance| under 10h. Within pose fit
  the g-keyed reading gives the same position (every look shares her position, and a far-side
  look's 8 px look repeats the first look's on that side), so only the cells tell it apart:
  C-fit-ceiling (a 6 px far-side look, one look) and C-fit-step-ceiling (a 9 px one, after its
  8 px look). Cells: `$94:96E3` runs `$94:959E`/`$94:95F5` with `0B02` |= Fh, the same per-block
  reactions (`$94:952C`) as a move, so every look's blocks are touched in look order; the old
  engine passes `checks.touches` to `scan_y` in `block()` and `start_transition`. The shrink:
  `$91:ED05` adds `$12` as `$94:96AB` returns it, which on a stop is the room (`$94:8F82`:
  max(0, (target bottom & FFF0h) − radius − y)), so she is lowered by the room, not the table's
  distance; the old engine's `start_transition` shifts by the distance (a divergence of the old
  engine, unrecorded: no record meets a floor within reach). C-shrink-floor: SH3's frame with a
  floor at 160, room 5, `0AFC` FFFFh. The ball's x radius is 5 like every pose's (`$90:EC39`
  is the only write of `0AFE`), so the five constructed `[7, 7]` balls became `[5, 7]`.
- RW1 (adversary 18, G): the second lead-in frame's write (003C.5FFF → 003C.0000) is not
  observable at the checked frame (003C.5FFF − 0.E000 = 003B.7FFF → 003B.0000 either way), and a
  vector starting at record 44 has no spin carried on at frame 45, so the claim was dropped rather
  than adding RW0 (a start at record 43 meets a sloped ceiling: `0DBA` 1 at 44).

**The crouch-to-stand 5 px (chart-left).** The bank log calls `$91:8087`'s y − 5 dead, and it is:
it reads the movement type `0A1F` after `$91:81A9`, which only writes the prospective pose, so it
still reads crouching. But the 5 px happens: r02:391 → 392 (27h → 01h, pad 0100, y 00B0 → 00AB),
r06:17 → 18, r07:31 → 32 and r07:41 → 42 (28h → 02h, y 0090 → 008B) all lift her 5 px in the
frame of the change, with the radius 16 → 21: the pose change itself keeps her bottom edge
where it was (`$91:F404` and the collision on a pose change, `$91:FDAE`; not traced to the
instruction). The chart keeps the effect, worded as her feet staying put; U1 is r07:31.

**A finding for `TurningRound`.** The ground turning poses (25h, 26h) have table rows, so with only
run, shoot or jump held none fits and `$91:81DB` runs the lookup failure: command 2 ends the skid.
The air turning poses (2Fh, 30h, 87h, 88h) have empty tables, which return before the failure (R141).
So "she keeps skidding with a button held" holds in the air; on the ground it needs a record.

The release's pending ordinary pose and command hold from `any-intro-4323:128` to the end
of that row, across `any-intro-6012` and `any-fly-to-ceres`, and through
`any-ceres-arrival:2`. Both actor update handlers stay inactive throughout. At
`any-ceres-arrival:3` the pending pose and command clear. The next actor's initialization
comes through $82:8057 calling $91:E00D. These rows show a held proposal on the outgoing
actor and a fresh actor afterwards. They provide no intervening resolution.
`R-discovery-ordinary-pose` supplies the unchanged release input for the held and
restored movement-State checks.

## Gaps v3 (the first implementation's nine)

| Vectors | Answer | Cause |
| --- | --- | --- |
| R29, R37 | dropped | she rises into a non-square ceiling slope (block type 1, BTS 93h above her at samus-walljump-28:61); `0DBA` stays 0 there, so the selection missed it |
| R30, R38 | restarted after the hit | the same frames, now from a plain falling start |
| R50, R51 | dropped | `0A58` = `$90:E025`/`$90:E032`: bomb jump |
| R67, R68 | dropped | `0A58` = `$90:946E`: released from grapple swing |
| R125 | spec | `DriftInTheAir`: the spin's stop moves by the dash |
| R133 | spec | `TurningRound`: lookup failure (pad 0000), command 2 |

Frame selection now also needs `0A58` = `$90:A337` at record N. New: J1 r03:470, J2 r04:474, J3
r04:475, A1 area-norfair:3 (poses 0Ah to 12h, +1 px), E1 samus-ceres-push:989 (`0A58` normal; the
row's push is elsewhere); constructed E2 (y from samus-ceres-push:990), E3, C-ceiling. The dumper
used is $TEMP/gaps-v3/dump (the ground dumper without its under-block probe, which overflows on
rows whose position wraps, plus the blocks above, below and beside her).

## Harness notes kept from the previous spec

The domain harness (`verify::harness::movement`) decodes the previous spec's types; its frame
skips (game state `0998`, lag, the elevator `0E18`, pose fit, handlers `0A44` and `0A58`, the
deferred behaviours) and the bridge's answers are in git history at `1dc3a12`
(`docs/behaviours/research/samus/samus-movement.decode.md`). They carry over once the implementer's
new types exist.

## Gaps v4 (the second implementation's one, and its four readings)

| Question | Answer | Cause |
| --- | --- | --- |
| R141 (r08:116, run held, turning in the air) | spec | `$91:81A9` calls the lookup failure (`$91:82D9`, command 2, which ends the skid) only when `8B` = 0; with any button held and no transition found it returns without a command, so `0B4A` stays 1 (r08:117 shows 1, r08:118 0 once braking passes zero). Movement types Eh and 17h both map to 2 in `$91:8332`: air and ground agree |
| A downward stop on a sloped floor | spec, C-slope-land | `$94:86FE` down branch sets `$14` = 0 and clamps `$12`; `$94:9763` adds it, so `0AFC` is kept (r01:677 `57FF`, samus-walljump-22:93 `FBFF`, samus-input-poses:426 `93FF`); only the block whose column holds `0AF6` counts; no `0DBA`. The square kinds (`$94:8DBD`) write `FFFF` and set `0DBA` |
| The seat after a horizontal move | spec | `$94:87F4`: floor sets `0DBA` only when A < 0 (lifted ≥ 1 px); ceiling when A ≤ 0 (a 0 px push seats). Both skip square kinds (BTS & 1Fh < 5) and the other orientation (BTS bit 7) |
| Slopes and horizontal moves | spec | `$94:84D6` (non-square) always returns carry clear; `$94:8D2B` (square) stops flush at the 8 px quarter with `0AF8` FFFF/0 |
| The wall-jump test on an enemy | spec | `$90:9D80`/`$90:9D92` call `$A0:A8F0`, whose touching branch `$A0:AAC8` clears `0AFC`; the block probe `$94:967F` is skipped on a hit |

## Coverage (vectors for every entry and rule)

| Question | Answer | Source |
| --- | --- | --- |
| Moonfall's vector | M1 r03:13 (records 12 → 13), lead-in records 10 → 11 → 12 (turn pose C0, mt Eh, turn `MoonwalkJump`, into pose 19 with `0B36` = 0); C-moonfall-jump and C-moonfall-nolimit start from r03:10 and match r03's `0AFA`.`0AFC` and `0B2E`.`0B2C` frame by frame to 58 (checked by script); their x is the rule's, r03's own x meets the room at 50-51 | `$91:F36E`, `$90:913A` |
| The elevator | `0E18` ≠ 0 facing forward: move down 1.0 through block collision (`0B02` = 2, so a non-square slope takes the up branch), then return without the pull | `$90:A392`..`$90:A3AB` |
| Solid enemies | target = position ± `$12`.`$14`, then one more pixel unless (right, down) start and move subpixels are both 0, or (left, up) the target subpixel is 0 (the zebetite-skip increment); hit when \|enemy − target\| − enemy radius < Samus radius on both axes (`0F7A`/`0F7E` centre, `0F82`/`0F84` radius); gap from the current position: 0 touching (`0AFC` = 0, distance 0), > 0 distance with `$14` = 0, < 0 skipped; on a hit the callers kill x speed (`$90:E5CE`) or set the vertical result (`$90:E606`, `$90:E61B`) | `$A0:A8F0`..`$A0:AB7A`, `$90:93B1`, `$90:93EC`, `$90:9440` |
| Stepped blocks | the square slope kinds (BTS & 1Fh < 5, table `$94:8E54`, flips from BTS bits 6-7): horizontal picks the column half from the target edge (`$20` & 8) and the row halves from the top and bottom blocks of her span; vertical the reverse; distance `max(0, ($20` & FFF8h) − edge)` with FFFF, or the `+8` form with 0; the vertical down stop sets `0DBA` | `$94:8D2B`, `$94:8DBD` |
| Several blocks | horizontal rows from her top boundary's row down, first carry set wins; vertical columns left to right when `05B6` is even, right to left when odd | `$94:9543`, `$94:959E`, `$94:95F5`, `$94:9763` |
| Sloped edge rows | down: A = top offset − (target bottom % 16) − 1, stop when A ≤ 0 with `$12` = max(0, `$12` + A), `$14` = 0; up: the same on the flipped row, so the first air row stops and `$12` clamps to 0 | `$94:86FE` |
| Aim-change step | enemy test with 1.0 (a hit: ran into wall, no move); else `$94:971E` (block collision, moves by the clamped distance with `0AF8` written), no `$94:87F4` after it and no x speed kill | `$91:EADE`..`$91:EB4C` |
| Seat by the floor check | `0DBA` set only when lifted ≥ 1 px (gaps v4); C-seat-none shows the unseated pull crossing into the next block row | `$94:87F4` |

World keys for the harness: `stepped` is a square slope block (its quarters from `$94:8E54` after
the flips); `enemy` an interactive enemy solid to Samus (`0F86` bit 15, or frozen); `solid_block`
a type 8 block; `slope_ceiling` a non-square slope with BTS bit 7; `frame` the parity of `05B6`;
`elevator_moving` is `0E18` ≠ 0.

## Wiring gaps 2-5 (the integrator's, 2026-11-07)

| Entry | Source | Notes |
| --- | --- | --- |
| SlopesSlowTheWalk | `$94:84D6` and its table `$94:8586` (second word: the factor × 100h; the first word's speed modifier is computed and discarded), `$94:8FBB` (non-square kinds, BTS & 1Fh ≥ 5), `$94:9543` (the column scan, `$20` from the unscaled distance), `$80:82D6` (the 16 × 16 multiply) | only when BTS bit 7 is clear and `0B2C`/`0B2E` = 0; `$12`.`$14` is cut to `$12` low byte : `$15`, negated for leftward, multiplied, negated back over 32 bits. Measured by the dumper's `R`/`L` field (`0DAA`..`0DB0`): r01:625-630 BTS 55h/12h at C0, r06:123-126 BTS 56h/57h at D8, samus-input-poses:418 1.7000 → 1.1400, aim steps 1.0 → 0.C000 (r01) and 0.D800 (r06) |
| TouchedCells | `$94:9543`, `$94:959E`, `$94:95F5` (the scans, stop at the first carry set), `$94:9515`/`$94:952C` and the reaction tables `$94:94D5`/`$94:94F5`; `$94:9B60` (inside points bottom, centre, top at `0AF6`; the chained XOR at `$94:9BEB`), called from `$90:E6BC` in the current state handler, which game state 8 runs (`$82:8B58`) before the new state handler's movement (`$82:8B69`) | the collision direction `0B02` is what the reactions read |
| OtherBlockKinds | `$94:938B`/`$94:93CE` (door: destination ≥ 8000h starts game state 9 and returns carry clear, else solid), `$94:904B`/`$94:905D` (spike: its BTS table, then solid), `$94:9018`/`$94:901A` (spike air), `$94:906F`/`$94:909D` (special air: PLM, carry clear), `$94:90CB`/`$94:9102` (special block: the PLM's carry decides), `$94:92F9`/`$94:9313` (bombable air), `$94:932D`/`$94:934C` (bomb block: the PLM's carry, area-dependent BTS solid), `$94:9411`/`$94:9447` (extensions: block index ± BTS, re-dispatch; BTS 0 air) | the item's block is BTS 45h (`$84:EE64`, `$84:EE8E`, setup `$84:EEAB` returns carry clear); scroll cells BTS 46h (`$84:B393`) |
| PoseFitAfterMoves | `$90:E725` (movement `$90:E94B`, then `$91:E8B6`, then `$91:EB88`), `$91:F404` (`$91:FDAE` pose fit, then `$91:F433` initialise, then `$91:FBBB` the jump transition with `$91:FC8A` the 10 px lift); the push itself `$91:FDAE`..`$91:FFED` with `$94:96AB` and `$A0:A8F0`; the camera: `$91:FF42`, `$91:FF6F`, `$91:FF89`, `$91:FF98` and `$91:FFE9` write `0B14` = `0AFA` after the push (not `0B16`); `$91:FF87` (nothing found) and a refusal write nothing; `$90:96FF` makes the camera's speed from `0B14`.`0B16`, and `$90:957A` sets them to her y at the frame's end | `$91:EADE` (the aim step) runs before `$91:F404` |
| ShrinkingLowersSamus | `$91:F758` (transition poses set command 7), `$91:ECDA` with its table `$91:ED36` and `$94:96AB` (the look, result ignored); the placement: `$91:ED0E` writes `0B14` after the lowering for the poses below DBh (35h-38h lowered, 3Bh-3Eh by 0) and F1h-F6h (5 px, `$91:ED2D`); F7h-FCh (standing up aimed) and the rest from DBh return at `$91:ED26`/`$91:ED2B` with no write | runs after `$91:F404` only when the pose stands (`$91:EBEE`) |

**The inside point (gap 36).** Read the point write before each inside dispatch:
`$94:9B72` sets bottom, whose y is Samus y + radius − 1, `$94:9BA4` sets centre,
and `$94:9BD9` sets top, whose y is Samus y − radius. The branches at
`$94:9BB0`, `$94:9BE9` and `$94:9BF1` omit points as `TouchedCells` specifies.
The inside dispatch follows extensions (`$94:9B40`); the point survives that lookup.
The scroll dispatch accepts only centre (`$94:9956..9965`). In the locked
`item-charge-beam` cache, cuts 141 and 816 each visit the centre dispatch and
the scroll touch once, with no additional reached scroll touch on those cuts.
The kinds on those two cuts were already set. The existing `C-touch-inside-twice`
now checks the labels of two reports of one cell. The added constructed rows
check centre and bottom sharing a row, suppression of top when `1 xor 2 xor 3`
is zero, and a centre sampled through a stand-in. Indexed `movement.inside`
receipts currently compare the ordered cells. Preserve that projection and its
digests when the production receipt gains the point.

Recorded vectors: S1 is samus-input-poses record 511 → 512 (block at column 6, row 12, BTS 54h:
14h x-flipped); S2 is r01 record 716 → 717 (BTS 12h, first frame of a fall, `0B2E`.`0B2C` = 0).
The surfaces are `$94:8B2B` rows 14h (flipped) and 12h; 10h in that table is a column with no solid
pixel, written 16 in the vectors. 14h in that table is also a column with no solid pixel, four
rows past the edge, and it never meets her (adversary-14 F1): down (`$94:8780`) A = 14h -
(bottom % 16) - 1 >= 4, so no stop; up (`$94:8707`) A = (top % 16) + 4 > 0, so no stop; after a
horizontal move (`$94:87F4`) no lift, no push, not seated. Shape 1Bh (the upper half-width
triangle, used) has it in columns 0-7; 11h, 1Dh and 1Eh have it too but are unused. The vectors
write it as 17 (any value past 16 acts alike in both directions): the spec's "column far past",
C-slope-floor-far and C-slope-ceiling-far.

**Turning with only run, shoot or jump held (root's question, 2026-11-07).** `$91:81A9` runs the
lookup failure `$91:82D9` (command 2, which ends the skid) when `8B` = 0, or when the pose's
transition table is non-empty and nothing in it matches. The ground turns' tables are non-empty
(25h at `$91:ACF4`, C0h at `$91:AFAC`); the air turns' (2Fh, 30h, 87h, 88h, 8Fh, 93h, ...) are
empty, so there a held button returns without a command. Gaps v4's reading of R141 holds for the
air only. On record: samus-input-poses 119 → 120 (pose C0h, `8B` = 8000, `0B4A` 1 → 0 at base
speed 0), then 120 → 121 moves 0.C000 (R11, R12).

## The vector-format round (2026-11-07)

**The turn a `Turning` pose is in** (spec §2 `turn`), from the pose's name: 25h/26h, 43h/44h,
8Bh-8Eh, 97h-9Ah, 9Ch/9Dh, A2h/A3h are `Ground` (standing or crouching in the name); 2Fh/30h,
8Fh-92h, 9Eh/9Fh are `Jump` ("jumping" or "in air"); 87h/88h, 93h-96h, A0h/A1h are `Fall`; BFh-C4h are
`MoonwalkJump` (movement type Eh, as 25h/26h; C0h's table at `$91:AFAC` has 26h's rows, so the pad chart
reads them as ground turns). The turn's end hands over by the transition `$91:F36E` picks per pose: C0h
→ 19h with no rise (`Moonfall`). The take-off's and the straight jumps' back rows go to 2Fh/30h;
the falls' to 87h/88h; 4Ah's jump press to BFh.

**Start poses checked against the records** ($TEMP/vec-fix/chk.pl: each recorded vector's start,
lead-in, next and after pose against record N's `0A1C`, with aim, gun and turn from the pose's
name). Fixed: R14 (11h) and R135 (12h) are aimed `DownForward`, so aim down held changes nothing
and no aim step runs; R78 (70h), R126 (6Ch), R131 (08h), R146 (E4h) `DownForward`; R116 (6Eh) and
R140 (69h) `UpForward`; R46 (0Bh) has the gun `Drawn`; every recorded `Turning` pose has its turn
(M1, R1, R11, R12, R16, R17, R42, R64, R71, R72, R80-R83, R85, R87, R93, R94, R113, R114,
R132-R134, R141, R142, P11, P14, P18, P19, S1). M1's source was the start record (r03:12); the
header's is the after record, now r03:13. After the fixes the script reports no difference.

**Crouched, down and jump pressed together.** 27h's table (`$91:9EE2` + 2 × 27h) lists press down
(→ 37h) before press jump (→ 4Bh), and the lookup takes the first match. No record presses both.

**PF1** is item-morph-ball record 1310 → 1311: 27h (y radius 16) with run and jump pressed → 4Bh;
y 02C0.FFFF → 02B3.FFFF, 13 px: pose fit `$91:FDAE` keeps her feet for the new radius 19 (3 px),
then `$91:FC8A` lifts 10 px. The dumped radius `0B00` still reads 16 at 1311 and 19 at 1312: the
word lags the pose by a frame in the dump; y shows the push and the lift in the same frame. x is unchanged
(crouched: dash 0, so no move) and the base speed 3.4000 goes to 0.

**TouchedCells and OtherBlockKinds vectors** are constructed from the spec's rules: no dump
records the cells touched. World key `cells`: `DoorToRoom` / `DoorToNowhere` a door block whose
destination does / doesn't start a room change; `Spikes` / `AirWithSpikes` the spike block and spike
air; `BreaksToShots`, `HoldsGrapple`, `BreaksToBombs` the shot, grapple and bomb blocks;
`AirShotsActOn`, `AirBombsActOn` the shot and bomb air;
`ReactingBlock` / `ReactingAir` the special block and special air; `StandIn` the horizontal or
vertical extension block, `names` its target's corner. The unused air type behaves as plain air
and has no key (spec `OtherBlockKinds`).

## The pose map (gaps 6 and 7, 2026-11-07)

**What changed in the spec.** §2 gains the action `Landing` with the part `landed from` (`Jump`,
`Spin`), the part `legs` (`Together`, `Striding`), the gun `Drawn` on the landing that fires, the
turn's aim, the body during a change of shape, and the equipment seen only in the sprite (screw
attack, spring ball, the suit). With these, every sprite id the domain reaches is one §2 Pose,
except the spin and facing the screen, which the equipment decides.

**Sources.**

| Fact | Source |
| --- | --- |
| facing, movement type, the pose with no buttons | pose definitions `$91:B629` (bytes 0, 1, 2); a turn's byte 0 is the new facing, a moonwalk's the way she walks |
| landing poses: spin or wall jump (old movement type 3, 14h) → A6h/A7h; else by the shot direction (`$91:B62C`): up/up-forward/down-forward → E0h-E5h, forward with shoot held → E6h/E7h, forward or down → A4h/A5h | `$91:E95D`, table `$91:E9F3` |
| a landing ends into the standing pose of its aim (A4h, A6h, E6h → 01h; E0h → 03h; E2h → 05h; E4h → 07h) | `$91:B22D`..`$91:B253` (instruction F8) |
| a landing pose has no pose with no buttons (FFh), so the let-go row keeps it, aim included; a standing pose's is 01h/02h | `$91:82D9` (FFh: retain), `$91:B629` byte 2 |
| the spin: in a liquid without the gravity suit, 19h/1Ah; else screw attack → 81h/82h, space jump → 1Bh/1Ch, else 19h/1Ah; run on every change into movement type 3 (a jump, a spin reversed, a wall jump's end, the moonwalk turn's end) | `$91:F624`, `$91:F67F`..`$91:F74A` |
| the wall jump's spin is drawn by equipment too (one pose, three sequences) | `$91:B491` (instruction FB) |
| facing the screen: 9Bh with varia or gravity, else 00h; re-picked when equipment changes | `$91:E3F6`, `$91:E733` |
| a turn takes its pose from the shot direction of the pose before: standing `$91:F9C2`, crouching `$91:F9CC`, jumping `$91:F9D6`, falling `$91:F9E0`, the moonwalk with jump held `$91:F9EA`; the chart's rows only ever name the unaimed turns (25h, 2Fh, 87h, 43h, BFh) | `$91:F8D3`, `$91:F952`, `$91:F98A` |
| the air turns aimed down-forward and down are one sprite (91h, 95h) and end aimed down (18h, 2Eh); the crouched one (99h) ends down-forward (74h) | `$91:B401`, `$91:B415`, `$91:B429` |
| a jump turn's end: 2Fh → 52h (moving forward), 8Fh → 16h, 9Eh → 6Ah; a take-off's end: 4Bh → 4Dh, 55h → 15h, 57h → 69h, 59h → 6Bh | `$91:B3C5`, `$91:B3F7`, `$91:B43D`, `$91:B308`..`$91:B322` |
| legs: hold forward → 51h (moving forward), hold jump alone → 4Dh, hold shoot → 13h, in 4Bh, 4Dh, 51h, 13h, 15h, 69h's rows | transition table `$91:9EE2` |
| the morph's end: spring ball → 79h (ground) / 7Dh (air), else 1Dh / 31h | `$91:B4C8`, `$91:B4D1` (instruction F9, item 0002) |
| the body while changing shape: y radius 10h for 35h, 3Dh, F1h-F6h; 7 for 37h; 15h for 3Bh, F7h-FCh | `$91:B629` byte 6 |
| the crouched aimed turns (97h-9Ah, A2h, A3h) have the jump turn's movement type 17h; their tables are empty, so the chart's "crouched turning" row covers them | `$91:B629` byte 1 |

Records: 51h → E6h with shoot held (pad 8140, 8040, 0140) and 51h → A4h without, 13h → A4h with
the pad let go, 81h → A6h, 2Fh → 52h, 92h → 17h, 9Ah → 73h, 9Eh → 6Ah, 8Dh → 1Ah
($TEMP/pose-chart/all.txt). No record has a turn in the air meeting the floor (spec §11 item 12):
`$91:E95D` would index `$91:E9F3` by the turn's shot direction (FAh-FCh), past the table.

The [native pose map](../../../../crates/data/src/assets/samus/map.rs) pairs each supported ID
with body, action, facing, aim, gun, legs and worn equipment. Mirrored entries use consecutive
IDs. Use the sources above to distinguish equipment-dependent poses and unreachable states.

**The empty column (gap 7).** `$94:8B2B`'s offset 10h. Vertical move, down (`$94:8780`): A =
10h − (target bottom % 16) − 1, stop when A ≤ 0, so only a target bottom on row 15 stops, with
`$12` = `$12` + 0 and `$14` = 0 (a landing on row 15; the integrator's "never stops her" holds for
the check after a horizontal move only). Up (`$94:8707`): A = 10h − (15 − target top % 16) − 1 =
target top % 16, so only a target top on row 0 stops. After a horizontal move (`$94:87F4`): the
floor's A = 15 − bottom % 16 ≥ 0, never lifted; the ceiling's A = top % 16, so a top edge on row 0
is pushed 0 px and seated (`0DBA` = 1). Vectors: C-slope-ceiling-empty (target top on row 0:
stopped), C-slope-ceiling-empty-on (row 1: moves on), C-slope-floor-empty (target bottom on row
15: lands), all constructed.

## Pad, ground and camera witnesses

Read fresh presses separately from held buttons at `$91:81A9`. The first matching pose row
wins, including with both directions held (`$91:81F4`, R102, r04:307-308). SH1-SH3 exercise
shape changes. For running into a wall compare R18, R88, R117 and R149. The prospective
running pose checks blocks and solid enemies at `$91:EADE`, `$94:971E` and `$A0:A8F0`.

- AS4 (samus-space-jump-chain 12) starts running with zero speed and no pad. Follow lookup
  failure at `$91:8304` and the pose change at `$91:EBF5`.
- SL1-SL3 distinguish ground pull from retained vertical speed. The running handler uses
  `$90:923F` and the slope adjustment at `$94:84D6`. Check floor and ceiling contact against
  `$94:8742` and `$94:87B9`. The second and third bounces are constructed cases. The source
  thresholds are at `$91:F20A` and `$91:F245`.
- BG2 (samus-bomb-jump-vertical 1036) distinguishes falling at zero on the ground. Compare
  the ball and resizing handlers at `$90:92B8` and `$90:92C7` with standing at `$90:A383`.
  MT1 (chain-0232-D5A7 17-23) and MT2 cover the moonwalk jump turn. Check its facing and
  horizontal movement at `$91:F8D3` and `$90:8EA9`.
- At scroll time, `0B36 = 1` means rising, including the frame whose pull spends the rise.
  The remembered position is `0B14`.`0B16`. Compare it before and after the placement at
  `$91:FF42` and the distance calculation at `$90:96FF`. A zero-pixel placement is present.
  See [camera integration gaps](../world/world-camera.gaps.md) for terrain-quicksand 62, 75, 151 and
  389, and r05:400 for the end of knockback.

## Jump, landing and equipment witnesses

- Decode the jump-held count from `0AF4` and the animation instruction from `0A60`.
  `$90:E926` tests the count on the landing's next frame. Releasing Jump there still permits
  the stored press. The signed comparison with 9 also admits the low edge at 32777.
- Read enabled equipment at `09A2`. Hi-jump changes the wall kick at `$90:9984`. The
  spring-ball morph ending uses `$90:839A`. Space jump checks its item before its window at
  `$90:A46E`. A take-off at the vector start already has its upward speed (`$91:FBBB`).
- Pose fit can refuse the landing or substitute a crouch. Check the opposing solid-enemy
  and block tests at `$91:FDAE` and the return through `$91:F404`. Skipping `$91:F02D`
  preserves a skid. Compare C-fit-tunnel-aimed, C-fit-land-refused and C-fit-land-pushed.
  The ball's first-bounce threshold is at `$91:EA15` and `$91:EA2D` (C-bounce-under).
- The facing-screen poses have radius 24 at `$91:B629`. `$90:EC22` takes the frame-start
  radius from the pose. A pose-fit placement later that frame uses the new radius.
- The booster reads bit 2000h of `09A2`. Check the dash cap at `$90:9789` and the jump and
  kick speeds at `$90:9919` and `$90:99A6`. Use MB1-MB3, SB1-SB2 and WB1 for motion with
  the item. Include slope frames after a boosted dash. The old unboosted cap masked them.
  `$90:910C` tests the whole part of falling speed for equality with 5 before adding pull.

## Outputs during the frame

Decode dashing from `0B3C`. Capture it and signed vertical speed after the moves, before
the later pose change. The running handler sets momentum at `$90:9789`; leaving the run
can clear it later. `$90:973E` uses the same bit to decide whether to keep the dash.

Read the clip handoff from the ending pose's operand in the animation lists at `$91:B010`.
The riding handler at `$90:E8EC` skips ordinary pose choice. A changing body can land inside
its moves at `$90:A61C` and `$90:A640`. A wall jump checks the Jump let-go on the rise at
`$90:A734`, `$90:8FB3` and `$90:8FDC`. The spin equipment selection at `$91:F624` can
leave the same pose after an attempted handoff.
[EquippedSuitAndSpin](samus-equipment.decode.md#equippedsuitandspin-sources-and-mappings)
records the selection sources.
`TouchdownRequests` reads the prior selected sprite. The sprite projection uses the new action
and facing.

Use [the vectors](../../../../scenarios/vectors/samus-movement.toml) for individual pad, equipment,
world and pose inputs. The [played runs](../../../../scenarios/replay/movie-progress.toml) give the
current Ceres stops. The normal motion interval, contact responses and interrupted outputs
have their own comparisons below.

## Directional travel outputs

`TravelledDistances` supplies W1 `InheritedMotion` with the last collision-returned signed
additive travel for each direction. The quantity is not the magnitude of a left/up move.

| Quantity | RAM | Decode and encode |
| --- | --- | --- |
| left travel | `0DAA`.`0DAC` | join whole/fraction as a wrapping signed 32-bit quantity |
| right travel | `0DAE`.`0DB0` | join whole/fraction as a wrapping signed 32-bit quantity |
| up travel | `0DB2`.`0DB4` | join whole/fraction as a wrapping signed 32-bit quantity |
| down travel | `0DB6`.`0DB8` | join whole/fraction as a wrapping signed 32-bit quantity |

Two words represent one measured distance, so none adds a one-word RAM-shape item. For example,
left/up travel `-0.4000` encodes FFFF.C000, not 0000.4000. Negation borrows between the two words.

The writers after the block sweeps copy `$12`.`$14` without taking its magnitude: left
`$90:9393`..`$90:939A`, right `$90:93CE`..`$90:93D5`, up `$90:9431`..`$90:9438`, down
`$90:945F`..`$90:9466`. Enemy detection returns a nonnegative whole distance and zero fraction
on collision (`$A0:A8F0`..`$A0:AB44`); the direct movement helpers apply that distance and store
it, negating it for left/up (`$90:9842`..`$90:9870`, `$90:988D`..`$90:98BB`). Right/down store
it unchanged (`$90:9826`..`$90:9841`, `$90:9871`..`$90:988C`). They assign, never accumulate.
An accepted zero still replaces the previous value in that direction.

Flat stops `$94:8F49`..`$94:8FBA` and stepped stops `$94:8D2B`..`$94:8EF7` clear `$14`, clamp
`$12` in its signed direction, and independently snap the movement-axis subposition. Thus a
right/down stop may put her at fraction FFFF but reports fraction zero; a left/up stop reports
negative whole travel and fraction zero even if her old position had a fraction. Enemy contact
can clear y subposition independently (`$A0:AAC8`), including on a horizontal move. This is why
subtracting centres, even before/after a single collision, is not the receipt. A contact one
pixel beyond the nominal whole reach can report that integer distance as `SolidEnemies` says:
W13's downward distance is 2.0000 although its start speed is 1.DC00.

A non-square slope walk changes `$12`.`$14` before the ordinary horizontal writer
(`$94:84D6`..`$94:8585`). Its fractional result is reported. Non-square vertical stops
`$94:876D`..`$94:877A` and `$94:87E4`..`$94:87F1` set fraction zero; floor correction and
ceiling cancellation give the whole travel specified by `SlopesCarry`. The separate alignment
`$94:87F4`..`$94:8919` writes position, not these distances. The near-wall look and pose-fit/
shrink tests likewise never reach these writers. The aim-change step `$91:EADE`..`$91:EB6F`
uses `$94:971E` directly, without the ordinary directional writer: neither a successful aim
step nor its blocked result replaces the earlier ordinary travel. Pose-fit pushes, shrinking
and the take-off lift also leave it alone.

### Lifetime and the integration boundary

`$90:EB05`..`$90:EB1A` clears all eight words. Normal PRE `$90:E695` and its `$90:E6C9` variant
call W1 first, then this clear; `$90:E713` runs existing shots before the same clear. Normal POST
`$90:E725` supplies movement after that. A skipped clear retains the words, and a skipped move
without a clear retains each unmodified direction. Do not infer either operation from lag,
a position change, a stored handler pointer or the final speed. The surrounding caller decides
which interval starts; movement itself must expose its accepted fractional results.

The source boundary watch in $TEMP/collab/night-20261113/w1-observer/input-boundary-check.py
and its log establishes preceding-cut inputs at the cannon: five active transitions match
all watched inputs, including the distances, and the spawn boundary reads cut 156. The full
instrumented replay matches all 345 cached cuts. `D-inherited-cut` uses only RAM observations
from r10 155 and 156: the right distance changes from 4.6000 to 3.E000, as a braking run loses
0.8000, and the other distances are zero. W1 consumes 3 whole / 57344 fraction before the
interval clear. Its own `InheritedMotion` deliberately combines bytes from different named
distance parts; this amendment preserves all parts and does not change that arithmetic.

`player::movement::Outcome::travelled`, available through bridge `Ran::outcome`, reports the
complete fresh signed accepted travels, including their fractions. The engine keeps the
caller-held `TravelledDistances` in `State::movement_travel`, a pinned canonical model State.
Normal and elevator-carried PRE run the projectile pass before refreshing it; normal POST
stores the fresh output. The decoder reads all four paired signed quantities directly.
The named harness witnesses R2, R61, R144, W11, W13, W20 and the inherited cut compare all four
against their recorded end cuts with the same comparator used for a zero-travel null.
This is a bounded output proof: gap 38 names the missing receipt-write information needed for
movement under a skipped PRE. Weapon inheritance and broader caller variants remain unwired.
`after.travelled` checks the fresh normal-step results. `distance_history` checks only isolated
caller lifetime and selection of measured travels; it is not a replacement collision harness.

### Reference and proof boundary

The private Python reference is $TEMP/collab/night-20261113/s1-vector-fix/reference.py. It
recomputes the new accepted travels from the existing movement rules and invented geometry,
then independently compares the six recorded movement cases with their cached RAM. The
seventh recorded case is the boundary-watched inherited distance. It agrees with 26/26
movement expectation deltas and 7/7 lifetime histories; recorded distance agreement is 7/7
against a zero-distance null model's 0/7. The reference preserves
every original observation in 345 movement vectors and 64 pose steps, and the unchanged
landed-model baseline suite passes 15 tests. Its focused reference does not claim a new
movement free-run or wider weapon integration. Those need the next confined model and adapter.
The mutation probes for net displacement, fractional snapping, unsigned lengths, aim-step
replacement and accumulation each fail the focused reference. This proof covers the bounded
output delta, not all cached transitions; source-pinned interval guards and the next model
are required before a distance free-run score can be claimed.
The registered vector decoder accepts `after.travelled` and `distance_history`, requires each
directional expectation to name all four directions, and compares the model's movement outputs
and isolated caller histories separately.

**Vectors.** The amendment adds six arms. Its 423 vector ids comprise 352 movement vectors,
64 pose steps and seven distance histories. The 19 existing cases given new expectations and
seven additional movement cases contain no changes to the original observations.

### Leftward travel beside a block

`C-distance-left-block` starts falling left at speed 2.0000 and x 0106.8000.
`SpeedBuildsAndBrakes` gains 0.C000 in a fall, and `WordwiseTopSpeed` replaces
2.C000 with the falling cap 1.0000. Source `$90:9B1F`..`$90:9B50` performs
that gain and cap; the falling row is selected by `$90:9BD1`, as in the existing
speed table's decode. With no dash, the left move is -1.0000. Its target centre
is 0105.8000 and leading pixel is 0100 (256), outside the invented solid block
whose horizontal extent is 240..255. `$94:9543` sees the leading column at 256,
so `$94:8F6B`'s stop and fraction clear are not reached; `$94:974B` adds the
unstopped move, retaining fraction 8000. The observed distance is -1.0000 and
position is 0105.8000. A block nearby does not imply collision.

`C-distance-left-block-stopped` keeps the same geometry and adds a retained dash
of 1.0000. The capped speed remains 1.0000, so its left request is -2.0000.
Its target leading pixel is 255, inside the block. `$94:8F6B`..`$94:8F81` accepts
signed whole travel -1, clears both the accepted fraction and position fraction,
and `$94:9730` applies that travel. Its distance is also -1.0000, but its position
is 0105.0000. This pair checks the difference between an unstopped whole-pixel
move and a blocked move with the same accepted travel.

The private reference is $TEMP/collab/night-20261113/s1-vector-fix/reference.py.
It derives the gain and cap before collision and checks position.x for both
constructed cases. Every other observation of the amended spec is preserved.
The focused proof has 26 movement distance checks and seven lifetime histories;
352 movement vectors, 64 pose steps and seven histories give 423 vector ids.
The spec's six distance arms are unchanged. Setting the unstopped case's expected fraction to 0000 fails this position check,
even though its distance remains -1.0000.

### Vocabulary review

The following exact phrase additions to `scan_allow.txt` resolve inherited false positives.
Each is player vocabulary or existing recorded provenance, not an original routine name.
They add no single-word or broad-stem exemption. Their lexical scope is the exact normalised
phrase, so the adversary must review these additions before export.

| Phrase | Existing context | Why it is player vocabulary |
| --- | --- | --- |
| slope solid | header: blocks, slopes and solid enemies | two adjacent obstacles, coordinated in prose |
| pose turn | `TurningRound`: samus-input-poses turns | an existing record row followed by the visible turns it covers |
| change pose | `MovesAsShePosed`: she changes pose | a visible change of body and action |
| new pose | `PoseFitAfterMoves`: new pose's body and speeds | the visible pose chosen this frame |
| above below | `PoseFitAfterMoves`: what is above or below her | spatial relations of the obstacles around her |
| grapple walljump | samus-grapple-walljump, in the spec and eight vector sources | an existing recorded row id naming player actions; its identity stays intact |
| no block | `SolidEnemies`: an enemy decides the move and no block | the consequence of hitting a solid enemy |
| block below | `SlopesSlowTheWalk`: a solid block below a column | the obstacle underneath a surface |
| air spikes | `OtherBlockKinds` and vector kind `AirWithSpikes` | passable cells carrying a visible hazard |
| block shots | `OtherBlockKinds`: a block her shots break | the player's way to break it |
| block grapple | `OtherBlockKinds`: a block her grapple holds | a visible grapple anchor |
| no solid | vector header: a slope column has no solid pixel | the column's measurable shape |
| frame pose | vector header: a lead-in frame's pose | the visible pose in that frame |

## Transition firing aim

Animation-selected poses reach `$91:F433` directly from `$91:EBB3`: bypassing pose fit does
not bypass initialization or its pending-aim writers. `$91:F446` calls `$91:F468`, which
dispatches normal jumping to `$91:F543`; its non-shinespark arm reaches `$91:F5CF`..`$91:F5E6`.
The ordinary changed-pose and animation-selected paths therefore share the publication rules.
The model publishes from its final accepted pose. A taller supplied ordinary animation target
bypasses fitting too; initialization and its pending-aim writers are still admitted.

`TransitionFiringAim` sources: $91:F404-F422 only initializes a changed ordinary pose;
$91:F433/F468-F4A1 initializes its named family and repeats ground-turn initialization when
another turn becomes ground turning. $91:F543-F599 diverts a straight jump into shinespark;
$91:F5CF-F5E6 otherwise publishes the new pose firing direction on newly pressed shoot.
$91:F8D3-F903 publishes the old direction only when entering a ground turn from moonwalking;
$91:F952-F989 can turn the moonwalk jump into that ground turn. Other families do not write it.

Mapping: pending aim is $0B5E. Jump and moonwalk publications carry different high markers.
Decode zero as None and a nonzero word as Some(FiringDirection) from its low heading byte.
The full-word presence test preserves UpFacingRight even though its direction byte is zero.
Charge/release policy ($90:B82D-B83A) and turn eligibility ($90:DD74-DD79) read only presence;
muzzle selection ($90:BA5F-BA67) reads presence and the low heading byte, then clears pending.
None of these readers distinguishes the high markers or publication origin. The canonical
pending-aim field compares presence and direction; original source-word marker equality is
not compared or claimed. Pose heading is content from $91:B62C in each pose descriptor,
converted to named FiringDirection at the edge; no original direction code enters the model.
The fresh output means publication/no publication, not replacement by absent pending state.

Caller: $90:EB02-EB20 clears pending after ordinary/elevator/locked PRE. POST pose application
then publishes for the next PRE. Drawing $90:EB35-EB42/EAB3-EAD4 writes prior newly pressed
controls; demo restoration $90:E82D/E864 restores them. W1 remains their consumer.

Fresh M0 observation over 345 recovered records: pending only81; prior-new SHOOT only81/157.
80 PRE spin suppresses held/new shoot, POST enters straight jump and publishes;81 released
shoot makes no attempt but PRE clears pending, so82 has none.156 ordinary standing fires,
157 has count1/cooldown15 and prior-new shoot. Existing decode's private boundary oracle
matched345/345 cuts; that replay is prior evidence, not a fresh replay of this amendment.

Harness: compare publication using the independent preceding pose/controls and the actual
pose change outcome, never use following pending as an input. Only the ordinary pose path is
claimed. For a skipped PRE, no publication must preserve caller-held pending rather than clear
it. Equipment/cinematic forced pose initializations and shinespark are outside this amendment.
The constructed vectors reuse complete movement frames and add a publication expectation;
pose headings are invented typed content. C-aim-jump-press differs from its held/released cases
only in shoot press; both moonwalk variants use the old content heading, not the new pose.

AF3 `import::projectile` already imports `MuzzleAim::Aimed(Heading)`, `PreviousAim` and
`Forbidden`. All 22 source straight-jump descriptors and six moonwalking descriptors are Aimed;
the producer reads those semantic headings, and leaves other descriptor kinds distinct for W1.
No second ROM-content extraction is required. C-aim-same-pose is R126's full movement case with
a publication expectation: a straight jump already aimed down-forward keeps its pose on a new
shoot press and publishes none. Shinespark handover is not represented in this movement model;
it remains an explicitly excluded external pose boundary, not a guessed supported vector.

The clean producer's `FiringDirection` is separate from movement `Heading`. AF3's semantic
firing Heading converts variant-for-variant to this ten-choice domain type. The two vertical
facings and all four diagonals survive that conversion; no original codes reach the producer.
C-aim-jump-up enters the same upright jump interval as C-aim-jump-press, with an up-aimed pose
and invented UpFacingRight content. Its publication stays UpFacingRight; movement remains
unchanged because this pose change does not add a running aim step or change body height.

### Pending publication at external pose boundaries

The harness defers pending aim under the existing priority-knockback mask: $90:E73E's
hit request reaches $91:EB8E-EBC3 before the ordinary pose paths and bypasses F404
initialisation. Following Knockback identifies this writer; the preceding ordinary
request and newly pressed controls are retained as inputs.

Sand contact under $94:97B3 forces downward collision. With preceding SpinJumping,
$91:E95D/E9D8 selects LandingFromSpin instead of the ordinary jump. Pending aim joins
the block-inside push mask only for the independently decoded sand flag and old spin;
treadmills and ordinary solid-floor contact do not receive this additional mask.

At decompressor instructions $80:B1DD/B1DF, fixed saved bytes and six source returns
through Kraid graphics, mouth collision, main AI, enemy pass and gameplay establish a
cut before POST. `movement::cut` validates the complete grammar through $82:8B69 then
$82:896E using the shared checked stack-return decoder. Only that validated cut adds
pending aim to the existing unfinished-pass placement mask. Operand PCs, wrong banks,
missing callers and post-POST continuations never authorize it; x/y differences remain
compared. These are caller/input ownership boundaries, not clean producer rule changes.

## Supplied solid-enemy order

`$A0:A9B8` starts the interactive-enemy list and `$A0:AB81` advances it. Failed overlap or
negative-gap checks proceed to the next entry; touching (`$A0:AAC8`..`$A0:AB21`) and positive
gap (`$A0:AB22`..`$A0:AB80`) return immediately with the first qualifying entry. There is no
nearest-contact comparison. The caller must preserve the supplied order. Constructed complete-
frame witnesses `C-attempt-running-miss-touch`, `C-attempt-running-gap-touch` and
`C-attempt-running-touch-gap` check rejected prefixes, first accepted stops and reversed
eligible-box order (`SolidEnemies`). No recorded vector has two enemies in one move's reach.


## Accepted responses and touchdown requests

### Sources

`AcceptedFloorResponse` publishes actual movement responses rather than an end-cut contact
word. Upright and ball responses are deferred until the proposed pose survives fit;
`$91:F404`/`$91:FDAE` and `$91:FE82` establish refusal, and `$91:EFC4`/`$91:F010`
apply the accepted landing response. Changing-body movement clears vertical motion inside
the move at `$90:A640`; the pre-clear speed must be retained at that response, not recovered
from `speed_y_after`. Turning and grounded-ball contact map to no-change in
`$90:E676`, so their floor stop does not call the touchdown cue writer. Ground following
`$90:923F` is not a landing. These distinctions are the existing `Landing`/`FollowingTheGround`
rules.

`TouchdownRequests`: `$91:F010` calls `$91:F046` before its response. Old movement
and old pose are `$0A23`/`$0A20`. `$91:F056` gates the ending sound on cinematic activity;
`$91:F05B` selects screw-specific ending only for prior spinning with the prior selected
ScrewAttack sprite. Prior wall-jumping always offers SpinEnded. The
[pose map](../../../../crates/data/src/assets/samus/map.rs) recovers the prior sprite with
`figure_of`. Current items and the new figure cannot reconstruct that prior selection.
Ending requests at `$91:F06B`
and `$91:F074` are library 1, allowance 6, independently of appearance's normal-drawing
allowance 15. `$91:F078..F080` selects hard from whole vertical speed; `$91:F082..F085`
returns on zero fraction on the other branch. A total-speed test is wrong. The current
vertical magnitude words `$0B2E`/`$0B2C` are read after the frame's pull and before response.
`$91:F08F`/`$91:F09D` offer soft/hard in library 3, allowance 6. Cinematic branches
`$91:F08A`/`$91:F098` skip sound but reach `$91:F0A1`; fraction-zero reaches `$91:F0A4`
without the graphics opportunity. Wall-kick `$91:F2EB` offers the shared soft identity,
without the touchdown graphics opportunity and without that cinematic guard.
The shared [sound request type](../../../../crates/clean/types/src/lib.rs) carries the library
choice in `SoundLibrary` for `TouchdownRequests`.

The touchdown's `SpinEnded` call at `$91:F06B` reaches the library-1 entry
`$80:9049` with allowance 6. The drawing call reaches `$80:9021` later. Running
the two paths with identical invented FIFO contents at each length 0 through 15
gave rejection by touchdown and admission by drawing at lengths 6 through 14.
Both reject at 15. Running both producers in frame order with six initially waiting
appended only the drawing request; with five waiting, both appended.
[Bank 91](https://patrickjohnston.org/bank/91/) · [Bank 80](https://patrickjohnston.org/bank/80/)

Graphics are a separate consumer. `$91:F0A5..F0AA` dispatch by area; the Ceres entry
of `$91:F0AE` selects `$91:F0BE`, clearing atmospheric slots `$0AF0`/`$0AF2`. Other
area admission at `$91:F0C5` includes its own cinematic/room/liquid rules. Entering the
graphics opportunity neither promises visible dust nor bypasses those rules. Movement
owns the sound opportunities; samus-appearance part 2 owns the graphical admission. The
bounded Ceres bridge must respect the opportunity without inventing dust.

Horizontal slope scaling consumes exactly-zero vertical whole and fraction at the actual
move (`SlopesSlowTheWalk`), regardless of ground phase.

### Native harness and independent reference

Harness row `chain-any-0003-DFD7`, cuts 57 and 124: start in ordinary falling straight-jump
motion, accepted upright touchdown, cinematic inactive; independently predicted after-pull
whole below 5 and fraction nonzero. The cue found at the prior library-3 next slot is
`SamusLandedOrWallJumped`, allowance 6. Cut 157 separately offers `CeresDoorOpening`; it
is not the landing cue. No collision word or pose-history field injects these events.

In `boss-phantoon` at cuts 24 → 25, a plain spin lands in the spin landing pose.
Two `SpinEnded` entries advance the Samus queue's write index from an empty queue.
One is sent that frame and one remains waiting. In `chain-0232-D5A7` at cuts
319 → 320, a screw spin lands with nine sounds waiting. The only appended Samus
entry is `SpinEnded`, so the recorded cut agrees with rejecting the touchdown's
screw ending and admitting drawing's spin end. These cuts observe appends and
sender state. The individual offers and their allowances come from the source paths.

Prior selected-sprite witnesses cover mismatched current items, SpaceJump and OtherSuit,
and both wall-jump sprite choices. A proper refused oversized ball target and an accepted
crouching substitute separately prove that selected contact is not accepted touchdown.

The zero pre-response boundary vector uses a nonzero actual move with adjusted gravity;
a zero-distance move never evaluates blocks and cannot manufacture a touchdown.
Vectors contain only invented geometry and RAM-like observations; native content remains in
the importer-backed harness.

### Pose fit's cases

Independent source/geometry re-derivation of the fit cases uses $91:FE4C/FE64 for
the two growth looks, `$91:FFA7` for the old-half-height threshold, and `$91:FE82`,
`$91:F404` and `$91:EBEE` for refusal/substitution and deferred-response suppression.
For `C-output-refused`, the floor stop seats the old radius-7 ball at centre 281,
leaving 2 pixels above and 0 below within floor288/ceiling272. The supplied radius21
target grows14, so both looks stop: old half-height below8 restores Ball Falling.
For `C-output-substituted`, the floor stop seats old radius12 at centre180, leaving
8 pixels above and0 below within floor192/ceiling160. Growth9 passes the short8
upward look, then hits on the full9 look; the downward look also stops. Old radius
at least8 selects crouched Still radius16 and raises its centre4, preserving feet.
Neither case accepts the selected landing response. A separate bounded Python
geometry reference derives both choices from input geometry and supplied body sizes
before comparing the output; it agrees2/2. No expected pose or output is an input
to its decision. These invented sizes are not a claim that vanilla ball landing grows.

`C-touch-aim-step` starts upright Still, right-facing, with run, right and aim down held and
aim down newly pressed. Ground following reaches cell (32,192) first. The pad selects Running
DownForward; `$91:EADE..EB48` then makes its one-pixel rightward aim step. At centre
(40,171.FFFF), half-size (5,21), the step's line is column 32, rows 144, 160 and 176, in that
order, each reached Right. The prior Still pose makes a horizontal move of 0, which reaches no
cell.

`C-touch-lowering-look` supplies Down newly pressed as well as held: the ordinary pad chart
lookup `$91:81A9..82D9` tests required new presses, including non-jump buttons. Holding
Down alone does not select its crouching target. This witness therefore starts crouching
through the existing pad rule, then makes the lowering look, whose one cell it compares.

## Whole frames over solid enemies, slopes and pose fit

The `C-attempt-*` vectors are complete constructed frames. Each compares where the frame leaves
her (position, speeds, pose, seat, floor response and touchdown requests, as it gives them).

The ordinary standing path calls horizontal travel at `$90:A3CA` → `$90:9348`/`$90:934C`
and ground following at `$90:A3CD` → `$90:923F`. There is no zero-distance guard before
the horizontal request. Both completion paths of `$90:8EA9`..`$90:8F1F` call or tail-call
the left/right world request, including zero travel. Screen poses 0/9B branch at
`$90:A389`/`$90:A38E` through `$90:A392`; inactive elevator `$0E18` at `$90:A395` takes
`$90:A3A8` to `$90:A3E3` without a horizontal move, a pull or a slope check
(`SpeedBuildsAndBrakes`, C-attempt-screen).

Horizontal support `$94:87F4`..`$94:89AF` checks floor then ceiling, using the placed
centre for the second check. Setters `$94:8887`/`$94:8916` seat her; this support path has
no seated-clear writer. Ordinary vertical terrain clears seating at `$94:976F`.
Enemy-result branches after `$90:9408`/`$90:9449` return before terrain `$90:942D`/
`$90:945B`; thus a seated body stopped by an enemy retains seating. The fit-block path
`$94:96AB`..`$94:9762` has no such clear and calls bounds/query/clipping helpers rather
than the ordinary terrain entry. A nonzero fit look is not sufficient to clear seating
(`SlopesCarry`: a look never ends her seat).

`C-attempt-fit-push` begins a straight jump, following the pad with neither side held,
not a take-off. `$90:A431` calls `$90:8FB3`; the ordinary forward straight-jump pose
branches at `$90:8FC9` to `$90:8FDC`, bypassing `$90:8FD3`'s horizontal call and its
support checks. Take-off poses4B/4C and55..5A are different inputs. Its first move is
the downward one; the floor stop and the growth's fit follow.

Speed-derived ordinary horizontal travel is bounded before its world request on the admitted
speed path: `$90:8ECB`/`$90:8F05` call `$90:E4AD`; `$90:E4CA` compares the whole part with16,
and `$90:E4D1` returns15 without clearing the fractional word. The ensuing enemy requests
at `$90:9366`/`$90:93B4` precede terrain calls `$90:938F`/`$90:93CA`. The terrain handler
`$94:8FD4` reaches `$94:84D6`, which changes distance `$12`/`$14` while
preserving target `$20` used by the leading-edge scan `$94:9543` (`$94:9551`/`$94:955C`).
Thus the limited move precedes slope shortening; `TravelledDistances` remains the
signed accepted travel after shortening or collision, excluding independent subpixel snaps.

`C-attempt-slope-enemy-before-factor` uses the same Running start, whole-part limit1 and
half-factor slope with one invented enemy at(265,294), half-sizes(2,8). The submitted horizontal
request1.C000 puts the target whole258 and its subpixel extension at259. X separation6 is
strictly below summed radii7, and Y separation28 is below29. The starting gap is1, so the enemy
stops accepted travel1 before terrain. At the placed x258, floor support lifts1; the following
downward request misses this enemy across X (separation7 equals summed radii7), reaches the
slope and accepts0. The horizontal stop halts her run and selects AgainstWall, whose unchanged
height needs no fit. Final centre0102.0000/0109.FFFF; speed0. Shortening before the enemy
instead misses it horizontally and gives0101.E000, a source rule violation.

`C-attempt-taller-animation-handover` supplies invented Landing half-height19 and Still21,
centre0028.0000/00AD.FFFF, no pad and EndUnlessJump. Old-body horizontal0, the two slope checks
and ground pull1 come first; the pull hits floor192 and accepts0. `$91:EBB3` then calls `$91:F433`
directly, so there is no `$91:FDAE` fit despite growth2. The centre stays00AD.FFFF with the
selected taller body; fitting would incorrectly raise it to00AB.FFFF. The constructed body has
no height bound; this does not claim a growing vanilla animation.

`C-attempt-request-stages` uses the ordinary Running `C-seat-lift` entry with adjusted whole-
part limit1 and world factor `0.80` (hex1/256, exactly one half). Speed-derived2.C000 becomes
request1.C000 before terrain; the reached slope accepts0.E000. Floor support lifts1 and seats
her; the ground pull1 reaches terrain, accepts0 and clears the seat. Final position is
0101.E000/0109.FFFF, speed remains2.C000 and rightward accepted travel is0.E000.

## Her position after her moves

**What the original does.** The frame's Samus code (`$90:E725`) runs the movement handler
(`$90:E731` → `$90:E94B`), then updates the mini-map (`$90:E734` → `$90:A91B`), then the timer
handler, her animation, the hit interruption, the pose the collision result sets
(`$91:E8B6`) and the pose change (`$91:EB88`). The aim step (`$91:EADE`), pose fit's push
(`$91:F404` → `$91:FDAE`), the crouch take-off's lift (`$91:FC8A`) and the lowering
(`$91:ECDA`) all run inside `$91:EB88`, so the mini-map reads her position (`0AF6`, `0AFA`)
after the horizontal move, the near-wall test, the pull or vertical move and the elevator's
descent, and before all four. `$91:E8B6` writes only the prospective pose; the hit interruption
is knockback's, out of scope (§10).

**The records show the two positions differ.** interface-hud's decode notes (§How the spec was
made; §Ceres's free run) give the evidence: over the first cache, 8 pose-change frames
(chain-0012 769, chain-0057 65, chain-0059 263, chain-0097 155, 429 and 518,
samus-grapple-walljump 53, samus-screw-attack 524) show the mini-map's cell from before the pose
change moved her across a screen's edge, and every one matches with record N's position; on the
Ceres rows, chain-any-0005-E06B record 37 runs right with her pose changing every frame, x 250
at N and 256 at N+1, and the window and the explored cells show her room's first screen. The
qualified capture of chain-any-0003-DFD7 cuts 127 and 128 sees her position at the map's read
and at the cut differ in pixels, though not in block or screen. So the value is specified, as
`her position after her moves` (§1, `MovesAsShePosed`), not left to the cut: the end-of-frame
position would put the mini-map a frame early on each of those frames. The caches the lane has
hold only chain-any-0003-DFD7, so the 8 frames and record 37 are taken from those notes, not
re-run.

**Vectors.** No record captures her position at the map's read (the hit on `$90:A91B` peeks
nothing), so every vector that gives `position_after_moves` is constructed, its value worked
from the spec: C-after-moves-screen-edge (the step across x 256), C-touch-aim-step and
C-adj-aim-step (a step), C-fit-ceiling (a push down), C-fit-land-tunnel (the crouch instead),
C-shrink-floor (a lowering), C-cap and C-elevator (no step, push, lift or lowering).

**Harness.** interface-hud's interim mask (her position at the mini-map's turn) retires by
reading this output on the frames the mini-map runs, as interface-hud's notes name, with
chain-any-0005-E06B record 37 and the 13 rows they list as its check.

## The direct whole-frame step

The step is one whole frame: its outputs are State at the frame's end and the outputs §1 and
§1.4 name, ordered where they are lists (the touchdown requests, `TouchdownRequests`; the cells,
`TouchedCells`). Bus-cycle timing within the frame is T1's (MODEL §1 decision 35), so the spec
names no work list, no query point and no saved partial frame.

**Where each removed arm went.** Every arm of the removed entries, checked against the rest of
the spec:

- `PerformedCollisionTests`: the cells a move or look reaches, the first stop ending them, a move
  of 0 reaching none and a look's way are already stated at `TouchedCells` (its converted
  vectors below); the purposes, the vertical-motion tag and "no leading-edge test" for the slope
  checks and the inside cells were timing only.
- `MotionAttempts`: facing the screen moves her not at all, already stated at
  `SpeedBuildsAndBrakes` (now citing C-attempt-screen); pose fit's enemy and block looks, the
  8 px look and the far-side look, already stated at `PoseFitAfterMoves`; enemies before blocks,
  already stated at `SolidEnemies`; the terrain line at the unshortened target, already stated at
  `SlopesSlowTheWalk`; the limit before the factor, moved to `SlopesSlowTheWalk`
  (C-attempt-request-stages); enemies judging the limited move before the factor and an enemy
  stop leaving no shortening, moved to `SolidEnemies` (C-attempt-slope-enemy-before-factor). The
  publication, its order and its named results were timing only.
- `ReachedEnemyCandidates`: the first enemy in the world's order that she reaches deciding, even
  where a later one would stop her sooner, moved to `SolidEnemies` (C-attempt-running-miss-touch,
  C-attempt-running-gap-touch, C-attempt-running-touch-gap); the considered list and the empty
  list were timing only.
- `PerformedSupportChecks`: floor then ceiling, the ceiling read at the lifted centre, already
  stated at `SlopesCarry`; an aim step adds no slope check, already stated at
  `AimingAndShooting` (C-aim-slope); an enemy stop keeping her seat, already stated at
  `SlopesCarry`; a look never ending her seat, moved to `SlopesCarry` (original only, as it
  was).
- `PerformedBodyFit`: the fit's outcomes, already stated at `PoseFitAfterMoves` (now citing
  C-attempt-fit-push, C-attempt-fit-substitute, C-attempt-fit-refuse); an animation's end
  bypassing fit, already stated at `AnimationEnds` (C-attempt-taller-animation-handover).
- `PerformedMotionDecisions` and `SuspendedMovement`, with §12: the order the frame's rules act
  in (dash, then speed, then the move; the ground pull from the speed before a stop; the slope
  checks before the pull; the aim step after the moves; fit before the pose's effects) is already
  stated at `Dash`, `SpeedBuildsAndBrakes`, `WallsAndCeilings`, `FollowingTheGround`,
  `SlopesCarry`, `AimingAndShooting` and `PoseFitAfterMoves`; offering, completing, saving and
  resuming a partial frame were timing only.

**Vectors.** Dropped, as they test only the removed surface: the 8 `suspended_update`,
2 `resume_case` and 4 `decision_change_case` tables (their whole-frame bases stay: C-cap, R2,
C-aim-enemy-stop, C-aim-short, C-attempt-running-empty, C-attempt-aim-no-growth, C-adj-aim-step, C-adj-dash-gain,
C-answer-fall, C-answer-rise; a changed gravity is C-adj-gravity's, a rise let go R91's and
E2's), and four `[[vector]]`s that compared only the work list's tags over cells other vectors
reach: C-work-move-zero, C-work-move-nonzero, C-work-air-zero and C-work-no-raw-reads.
Converted, comparing the cells `TouchedCells` reports instead of the work list:
C-work-stop-first, -enemy-first, -fit, -lowering, -near-wall and -aim-change, now
C-touch-stop-first, C-touch-enemy-first, C-touch-fit-looks, C-touch-lowering-look,
C-touch-near-wall-look and C-touch-aim-step (the cells are the work list's, at their corners, with
the way the move or look reached them; C-touch-aim-step also compares her position). Kept, with
the work fields stripped and cited by the arms above: the 16 `C-attempt-*` vectors. Added:
`after.position_after_moves` on C-cap, C-elevator, C-fit-ceiling, C-fit-land-tunnel,
C-shrink-floor, C-adj-aim-step and C-touch-aim-step, and the new C-after-moves-screen-edge. The
file holds 413 vectors, 64 pose steps and 7 distance histories, against 416, 64 and 7 and the 14
timing tables before.

**The reference model.** The landed model, with a scratch patch that reads her position when
the frame reaches the pose choice (or the frame's end where nothing is chosen) and a vector test
that compares
`position_after_moves`, in a scratch worktree, never committed. On this file every vector, pose
step and distance history passes: 413 of 413, 64 of 64, 7 of 7. On the 8 vectors that give
`position_after_moves` it agrees 8 of 8; a model that does nothing (her start position) agrees 3,
and one that reports her end-of-frame position 2 (C-cap, C-elevator), so the output is not the
frame's end. Behaviour is otherwise unchanged, so the landed model's per-frame agreement over the
records holds as the notes above give it; no record holds the position at the map's read.

**Harness note.** Nothing the spec removed is compared. `movement-native-occupied-first-search`
and `movement-native-enemy-stop-terrain-absence` compare `movement.reached.complete` and
`movement.inside`; movement/soft-touchdown-57 and `-124` compare position, vertical speed,
the floor response, the sender offer and the graphics. Request, work, test, skip, body-fit and
floor-clip fields fall outside those comparisons. The mini-map's
early read takes `her position after her moves` from the step's output.

## Ceres rows: the spin's choices, a spin's skid ending, the straight jump's let-go (#738)

Three spec gaps the played rows chain-any-0002-DF8D and chain-any-0006-E0B5 stopped at
($TEMP/collab/diagnose-samus-rows/HANDOFF.md), traced against bank logs 90 and 91 and the
records (lock `scenarios/locks/lsnes.toml`, the CI cache's rows).

**1. A spin carried on counts choices of her pose (`WallJump`, §11 question 1).**
- Sources: `$90:9D38` (the near-wall test's gate: the old-old movement type `0A27` is 3 or 14h);
  `$90:E695` clears the prospective pose `0A28` to FFFFh each frame before the pose input runs,
  and `$90:E725` runs the movement handler (with the test, `$90:90BA`) before `$91:EB88`. `$91:EB88`
  shifts the old poses (`$91:EBF8`: `0A24`/`0A26` from `0A20`/`0A22`, then those from the pose)
  only on a branch that set a pose; with `0A28` still FFFFh it goes to `$91:EC10` and shifts
  nothing. `$91:81A9` leaves `0A28` FFFFh where the first fitting transition names her own pose
  (`$91:81E4`), and `$91:82D9` (no row fits) sets it to her pose. So a let-go row "kept" is a
  choice and a named row "kept" is none; the test of a frame reads the shifts up to the frame
  before.
- Evidence: chain-any-0002-DF8D. At 24 the spin is taken from the run (`0A1C` 19h, `0A24` 09h);
  the frame ending at 25 reads pad run + jump (no side: the let-go row), `0A28` 19h and `0A24`
  19h; the frame ending at 26 reads left + right + run + jump (the named row "forward and jump
  held"), `0A28` FFFFh, and the test readies: `0A96` Bh, `0AF8` FFFFh at x A9h. Over the 63 rows
  of the CI cache, of 3,823 frames starting in a spin, 642 (32 rows; 582 with a side held) have
  the spin two frame-starts old, counting the take-off, while `0A27` is not 3 or 14h; none
  the other way (scratch scan, record words only).
- A ceiling chooses (spec gate #738, finding 1). `$91:E8B6` runs before `$91:EB88` every frame;
  on "hit ceiling" (`$90:E606`/`$90:E611`, `0DC6` = 4) `$91:E8E5` sets `0A28` to her own pose
  (and `0A2E` = 5), so the old poses shift though her row keeps the spin by name. The other
  results' handlers are a landing or a fall (`$91:E8F2`) and the wall jump (`$91:EABE`); in a
  spin a landing and the kick give another pose, and a fall sets none (the check below). A spin
  reversed sets `0A28` to the other facing's spin (another pose).
- Evidence: samus-walljump-16 43 (also -22 and -28): left + jump facing left, the rise stops
  with `0B2E`.`0B2C` 0 and no pull, `0A28` 82h, `0A24` 0Ah → 82h, `0A27` 1 → 3; at 46 the
  reversal frame readies against the wall on her left (`0AF8` 0, `0A96` 1Bh at 47) and she kicks
  at 48. In the 63 rows the ceiling's mark (`0A2E` = 5 on a kept spin) comes only where the rise
  stops with no pull that frame (14 frames), the spec's ceiling; the frames whose rise ends at
  +0.1C00 (the pull acting that frame: a rise ended by `RisingAndFalling`) carry no mark.
- History check (scratch, record words only, game state 8 on both frames): her remembered choice
  before the latest, as the spec counts it, against `0A27` being 3 or 14h, on every frame in a
  spin after a seen take-off. Without the ceiling: 2,556 agree carried on, 759 agree not, 310
  disagree (5 rows, each from a ceiling frame). With it: 2,866 and 759 agree, 0 disagree.
- RAM: `0A1C`/`0A1F` pose and type, `0A20`/`0A23` old, `0A24`/`0A27` old-old, `0A28` prospective
  pose. The replay seeds the spin's memory from `0A27` and does not compare it (`parts` in
  `crates/verify/src/replay/played/samus.rs`).
- Integration note: a start in a spin has the spin chosen once (§1.2). The replay's seed
  (`crates/verify/src/replay/movement.rs`) gives a spin whose `0A27` is not 3 or 14h no memory,
  and the vector harness's start gives none to every start; both need "chosen once" for a start
  in a spin or a wall jump.
- What a choice records (round gate #738, finding 1): `$91:EBE7` writes the prospective pose to
  `0A1C`; on a refusal `$91:F404` → `$91:FDAE` → `$91:FE85` puts the old pose back (F404 returns
  carry set), and `$91:EBF8` then shifts `0A20` from `0A1C`: the pose she ends in. Whether the shift
  runs is decided by `0A28`, the pose chosen. Records (scratch, record words only, game state 8 on
  both frames): on all 415 frames of the 63 rows whose `0A28` is set and is not the pose she ends in
  (12 starting in a spin or a wall jump), `0A20` holds the pose she ends in, never `0A28`. The
  history check above, with such a frame counted as a choice recording either pose, still gives
  2,866 and 759 agree, 0 disagree: no recorded frame refuses a landing in a spin, so
  C-fit-land-refused-spin (constructed) is the case that tells them apart.
- A start in a wall jump (finding 2): taking a spin out of a wall jump shifts the wall jump's pose
  to `0A24`, so `0A27` is 14h on the spin's first frame: 29 of 29 such frames in the 63 rows
  (e.g. chain-0043-9AD9 25, 83h → 1Ah). The spin is carried on, as from a start in a spin.

**2. A spin's skid ending (`DriftInTheAir`, written once there; `SpeedBuildsAndBrakes` points
to it).**
- Sources: `$90:9069` → `$90:9B1F`: in mode 1 (`0B4A`, a skid) the brake below zero sets the
  speed 0 and mode 0 and returns carry clear (`$90:9069` runs it once: no speed-up step that
  frame); `$90:906E` then finds mode ≠ 1 and goes to the
  facing test, `$90:9076`: holding the side she faces → `$90:90A5`, mode 0 → 2 (carrying on);
  otherwise `$90:9093`, speed 0, mode 0. `$90:8EA9` moves her along her facing in modes 0 and 2.
- Evidence: chain-any-0006-E0B5 8 → 10: at 9 the spin is reversed by left at speed 0 (`0B4A` 1,
  `0B46`.`0B48` 0); the frame ending at 10 reads left + jump (facing left) and ends `0B4A` 2 at
  speed 0. SK1.
- Observability: every way out of a spin decides anew whether she carries on (a straight jump
  or fall by `Jumping`'s start, a landing, the kick), and a spin decides it each frame from the
  pad, so no later frame of hers tells carrying on at 0 from following the pad. Only her State
  does: the replay's `movement.run` at 0006:10. SK1 and C-spin-skid-end-let-go check the frame's
  quantities.

**3. The straight jump's let-go at speed 0 (`PadChart`).**
- Sources: `$91:82D9` → `$91:8304`: movement type 2 (normal jumping, take-offs included) gives
  the decelerate command, which at a base speed `0B46`.`0B48` of 0 becomes stop and consults the
  pose definitions' let-go pose (`$91:B62B` column); FFh keeps the pose. That column names the
  striding jump (51h, 52h) for the straight jumps aimed up, up-forward and down-forward (15h,
  16h, 69h-6Ch), and FFh for the others (13h, 14h, 17h, 18h, 4Dh, 4Eh, 51h, 52h) and for every
  take-off (4Bh, 4Ch, 55h-5Ah). The speed read is the frame's start: the pose input runs first
  (`$90:E6B3`). So taking off's last row is not the same: it keeps her pose at any speed.
- Evidence: chain-any-0006-E0B5 22 → 25: aim down pressed in the spin gives 6Ch at 23; the frame
  ending at 24 lets go at 1.6000 (kept, `0A2E` 1, speed 0 after); the frame ending at 25 lets go
  at 0: `0A2E` 2, pose 52h. LG1.

**Harness note.** No new compare. The replay compares the spin's effects through position and
the near-wall test's subpixel (0002:26), `movement.run` with its carrying on (0006:10) and
`movement.pose` (0006:25). Vectors: WS1, SK1, LG1 recorded; C-spin-named-row,
C-spin-skid-end-let-go, C-jump-letgo-moving constructed, worked from the routines above.

**The reference model.** The landed model with a scratch patch, never committed: the spin's
memory advanced by choices (a choice is a pose other than hers, or her situation's last row),
the spin's skid end as above, and the straight jump's at-rest row; plus the diagnosis's scratch
runner fixes for 0006's seed (the kept action, the seed's presses). Vectors: 419 of 419, pose
steps and distance histories all pass; the landed model fails WS1 and LG1 (417), and the frame
count with the take-off counted fails C-spin-named-row (418). Rows, played alone from cut 0:
0002 holds 281 of 281 cuts to its end (landed: stops at 26); 0006 holds 35 and stops at cut 36,
`movement.pose`, a landing from the striding jump outside these rules (landed with the runner
fixes: stops at 10). Its spin memory matches the game's (`0A27` ∈ {3, 14h}) at every cut she
spins: 31 of 31 (0002) and 22 of 22 (0006). A do-nothing model holds 0 cuts in either row: her
x moves at cut 1.

## Thrown back by a hit (#753, spec §12)

The hit's push and the backward leap, for Ceres Ridley's tail. Records: lean cache
SM_CACHE=$TEMP/collab/ci-cache/rows, `chain-any-0006-E0B5` (0006) and `any-intro-2219`;
`chain-0059-A293` (r05) 65 and 139 as further witnesses. Scratch readers:
$TEMP/collab/knock-753/scratch/kd.py (per record: pad, pose, movement type, facing, position,
speeds, dash, `0A52`, `0A54`, `18AA`, `18A8`, energy, handlers) and vals.py.

**The five hits of 0006** (record N is the state before frame N+1; frame N+1 reads record N's pad):

| Hit | Record | From | Pad at the hit | `0A54` | `0A52` | Leap (pose 50h) from | `18AA` 0 | End | After |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 609 | 27h crouched | none | 0 left | 1 up | 611 | 613 | 614 in 50h | let go 636 |
| 2 | 705 | 09h running, dash 1.A000 | 8280h | 1 right | 2 up | 706 | 709 | 710 in 50h | let go 728 |
| 3 | 801 | 51h jumping, falling | none | 1 right | 2 up | 803 (wall at x F0h) | 805 | 806 in 50h | jump only 824 |
| 4 | 897 | 51h jumping, falling | 0100h (forward) | 0 left | 4 down | none | 901 | 902 in 53h | 903 lands A4h |
| 5 | 993 | 19h spin | 0100h (forward) | 0 left | 4 down | 997 | 997 | 998 in 50h (rises 5 px) | leap on |

### Sources per entry

- **The hit (Ridley's output).** `$A6:CB0E`: tangible, `18A8` = 0 and not holding her, then
  `$A6:DFD9`: tail tip within Eh px; `$A6:E000` `18A8` = 60h, `$A6:E006` `18AA` = 5, `$A6:E009`
  to `$A6:E017` `0A54` = 1 (right) when `0AF6` ≥ the tail tip's x (`7E20A4`), else 0. Ridley runs
  in the main enemy routine (`$82:8B65`), after her current state handler (`$82:8B58`, her moves)
  and before the new state handler (`$82:8B69`). Other hitters' push times: `$A0:A57E` 5 (enemy
  contact), `$94:8EA2` and others Ah (spikes), `$94:9879` 10, `$8B:B91B` Bh (the intro demo's).
- **PushTime.** `18AA` is counted down at the frame's very end (`$A0:9169`, `$82:8BB3`), to no
  lower than 0. It counts whether a push is under way or not.
- **PushStarts.** `$90:DDE9` (the new state handler's hit check, after her moves): `18AA` ≠ 0
  and `0A52` = 0 → `$90:DE82` by movement type (`0A1F`, the pose she started the frame in):
  `$DEFA` (types 0, 1, 2, 3, 5, Dh, 10h, 14h, 15h; 6 through `$DEEA`) sets the special pose
  53h/54h by facing; `$DF15` (4, 8, 9, 11h-13h) keeps the pose; `$DEE2` (Bh, Ch, Eh, Fh, 17h-1Ah)
  and `$DEDD` (Ah, 16h) ignore it, leaving `18AA` to run, so a later frame can start it.
  `$91:ED4E` (command "start knockback"): `$91:ED6A` by the old movement type: `$EDB0` sets
  `0A52` 1/2 (up) or 4/5 (down, forward held in `8B`: right `0100h` facing right, left `0200h`
  facing left), `$EE27` (morphed) always up; handler `$DF38`. `$90:99D6`: `0B2E`.`0B2C` =
  5.0000 (`$90:9EE9`: 2.0000 in water and in lava or acid), `0B36` = 1. Pose fit: the special
  pose goes through `$91:EB88`'s ordinary pose change (`$91:ECD0` path), which raises a crouch
  starting it on a floor by 15h − 10h = 5 px (0006 609) and leaves a spin in the air (0006 993).
  The two values per kind (1/2, 4/5) differ only in name: `$90:DF44` sends 1, 2 to `$DF53` and
  4, 5 to `$DF64`; the side is `0A54`'s.
- **PushMoves.** `$90:DF53` (up): `$90:8EDF` (`$90:9BD1` the X speed table's knockback row, air
  `0001,8000,0005,0000,0000,8000`: gain 1.8000, top 5.0000, brake 0.8000; `$90:9A7E` with
  `0B4A`; displacement by `0A54`), `$90:90E2` (moves by the old speed, then `0B32` 0.1C00 off,
  direction kept), `$90:DF6E` (on a solid vertical collision: `0B4A`, `0B2C`/`0B2E`, `0B36`,
  `0B46`/`0B48` zeroed, bottom aligned; the handler and `0A52` stay, so the next frame builds from
  0 the push's side: r05 390-393, +1.8000 a frame on the floor, `0B36` = 0 after). `$90:DF64` (down): `$90:8EDF`, `$90:923F` (down by
  `0DBC`.`0DBE` + 1.0, or 1.0 on a slope), `$90:DF6E`. The dash: `$90:8EDF` doesn't call
  `$90:973E`, so `0B42` is kept (0006 705-709: 1.A000). The pad: the transition table of 53h
  (`$91:A8E4`) has one row, held `0280h` → 50h; 54h (`$91:A8EC`) held `0180h` → 4Fh; the pose
  definitions' let-go column is FFh for both (`$91:B8C1`, `$91:B8C9`), so nothing else changes
  it. The row's change applies at the frame's end (`$91:EB88`); that frame's motion is still the
  knockback handler's (0006 705 → 706: +4.4000 + 1.A000 right). With no row matched (or nothing
  pressed), `$91:82D9` → `$91:8304`: type Ah's command is 2 (stop), `$91:ECD0`: `0B4A` = 0 and
  `$91:DE53` (dashing ends) at the frame's end. `$90:9A7E` brakes on any non-zero `0B4A` (carrying
  on 2, skidding 1), so a brake lasts one frame: r05 65 → 66 brakes 1.0000 to 0.8000 (`0B4A` 2 → 0,
  `0B3C` 1 → 0), 67 builds to 2.0000. The run case: r05 139-143, 1.4000 → 2.C000 → 4.4000 → 5.C000
  → 5.0000 (WordwiseTopSpeed keeps 5.C000).
- **BackwardLeap.** 4Fh/50h: movement type 19h, direction byte 8 (4Fh) or 4 (50h) against the
  name's facing (`$91:B8A1`, `$91:B8A9`), so `0A1E` reads the travel. `$91:F8AE` sets the normal
  handler `$A337`; `$90:A7CA` is `$90:8FB3`, the straight jump's movement, with the air X speed
  table's 19h row (`0000,C000,0005,0000,0000,8000`: gain 0.C000, top 5.0000). Its rows
  (`$91:A3F6`, `$91:A40A`): held back + A → itself, forward + A → 52h/51h, A → 4Eh/4Dh;
  no row or no input → `$91:82D9`, the let-go column 4Eh/4Dh with command 2, stop (type 19h's
  `$91:8332` entry is 2 itself, so the base-speed test for 1 doesn't apply; the let-go and its
  dashing end are in "The backward leap let go" below). After the change the speed's magnitude
  `0B46` is kept and `0A1E` turns to the jump's facing, so the decoded signed speed flips (0006
  727 → 728: −5.0000 → +5.C000; 729: snapped to 1.4000). A floor in the leap chooses the landing described in
  [Landing from a backward leap](#landing-from-a-backward-leap).
- **The moonfall after a floor stop.** With `0B36` = 0 the leap's and the jump's `$90:8FB3` skip
  the let-go test and `$90:90E2` subtracts 0.1C00 from the magnitude each frame, moving her by the
  old one: r05 394-399, FFFF.E400 → FFFF.5800, no limit; she sinks 2 px as her body shrinks 15h →
  13h. The push ends at 400 in 52h (her own pose), the floor stopping her at 00AD.FFFF without a
  landing; 401 falls at 0.1C00, 402 lands in E5h.
- **PushEnds.** `$90:DDE9` with `18AA` = 0 and `0A52` ≠ 0: in type Ah (`$DE48`) the special pose
  29h/2Ah by facing, else her own pose (or `0A32` = 8 after a transition's end); command
  "knockback finished", `$91:F31D` (already in this note's C3 entry for r05:400): `0A52` = 0,
  handler `$A337`, bounce 0, `0B2C`/`0B2E` 0, `0B22` = 1, `0B36` = 2, bottom aligned; the pose
  written is ignored by `$91:EB88` (its `0A32` = 1 branch), so she keeps her pose.
- **AfterThePush.** A frame in 53h/54h under the normal handler: `$90:A5FC` (type Ah) is
  `$90:923F` only: no horizontal move, down by `0DBC`.`0DBE` (last frame's) + 1.0. The prospective
  pose from the end frame (29h/2Ah) applies; a floor met lands her (`A4h`/`A5h`, landing from a
  straight jump; 0006 903). any-intro-2219 181: 54h → 2Ah, +6.0000, speed 5.0000 kept, x unmoved.

### RAM mapping (added to State)

| Quantity | RAM | Decode |
| --- | --- | --- |
| push time left | `18AA` | as is |
| push side | `0A54` | 0 `Left`, 1 `Right` |
| push under way | `0A52` | 0 none, 1-3 `Up`, 4-5 `Down` |
| pose `Recoiling` | 53h (facing right), 54h (facing left) | upright, radius 15h |
| pose `Leaping` | 50h (facing right), 4Fh (facing left) | upright, radius 13h; `0A1E` is the travel, the facing is the name's |
| horizontal speed in `Recoiling` | `0B46`.`0B48`, `0A54` | rightward with `0A54` = 1 |
| horizontal speed in `Leaping` | `0B46`.`0B48`, `0A1E` | leftward when `0A1E` low byte is 4 (as §State) |
| the frame's hit (input) | `18AA` rising from 0 or rewritten by the hitter, with `0A54` | Ridley's tail: the `$A6:DFD9` path |

### Harness note

Compared, as the movement harness compares her motion, on the frames she starts in 53h/54h or
4Fh/50h, the push's start frame and the frame after a push ends: position, speeds, dash, pose,
and the knockback's three parts. The pose map's rows 4Fh, 50h, 53h, 54h (above, "unreachable")
become reachable. The hit is an input from Ridley's tail (boss-ceres-ridley part 4b); until it
exists the played run can't produce these frames. The frame after a push ends in the ball, a
push in a liquid and the push braking from a carrying-on start are not on record; the spec marks
them original only. A floor in the leap is on record (below) and out of scope. The old rule that deferred the end frame (`0A52` ≠ 0
and `18AA` = 0 under the normal handler, gap 33) now compares it.

**Harness cases for the push's poses' clips** (samus-appearance, content): 0006 609-614 and
897-903 (53h step 0 hold 2, then step 1 hold 10h), 611-616 (50h step 0 hold 8 counting down).
These are ordinary clips; appearance's `StartingClip` and `ClipPlays` play them.

**Chain-0059-A293 (r05) is a witness**, with a push time of 10 (another hitter; 9 left after the hit frame). Its frames 65-76,
139-145 and 390-400 are compared now that gap 33's deferral is gone; the integrator should index
them where r05 is an indexed case.

### The reference model

$TEMP/collab/knock-753/scratch/model12.py: §12's rules per frame over 0006's five hit windows
(each from the hit's frame to the frame after the push ends, and the leap to its let-go), seeded
from the record of each frame's start and run on that record's pad and the frame's hit (an
energy drop at the next record, its side `0A54`); on the push's start frame her own moves are the
record's. It compares x, y, the signed speeds, the push time left, the push under way and the
pose's class (`Recoiling`, `Leaping`, `Jumping`, `Falling`, `Landing`) per frame. 0006 windows
609-637, 705-729, 801-825, 897-904, 993-1000: 91 frames in §12's scope, model 91, do-nothing 0;
any-intro-2219 170-181: 12, model 12, do-nothing 0; r05 65-76, 139-145, 390-400 (the jump frames
395-398 are her own motion, not counted): 25, model 25, do-nothing 0. Planted faults: `push_gain`
1.4000 holds 81 of 91 (r05 16 of 25), `leap_top` 4.8000 holds 29 of 91, `push_brake` 0.4000 holds
r05 24 of 25. Vectors (vecrun.py): 26 of the 28 §12 vectors pass the model; C-push-waits (a
turn's own motion) is worked by hand, and PE4 (a lead-in through her own jump) is the per-frame
run's r05:400.

## An aimed crouched turn let go (0006:539, #753)

The played run stopped at 0006 cut 539 on `movement.pose`: a spec gap, not a seed or runner
artefact. 0006 534 → 535: crouched aiming down-left (74h), right pressed, starts the crouched
turn 9Ah (movement type 17h; decoded facing right, `DownForward`). 536-538 hold right; record
538's pad is empty, and at 539 she is 28h (crouched, facing left, `Forward`), x +0.C000 from the
turn's own move, `0B46` 0.C000. The cycle repeats every 6 frames (545, 551 ... 599), and at 607 the
turn's animation (`$91:B42E`: three steps of 2 frames, then `F8,73`) ends first and hands over 73h.
boss-phantoon 1794 shows the same from A3h.

Source: the turns aimed up, up-forward and down (97h-9Ah, A2h, A3h) share an empty transition
table, so a held button keeps the turn (`$91:81B9`). With nothing held `$91:81A9` takes
BRANCH_NO_INPUT → `$91:82D9` → `$91:8304`: type 17h's command is 2 (stop: `0B4A` = 0, `$91:DE53`
ends dashing), then the pose definitions' let-go column (`$91:B62B`), which is 28h for all six
(`$91:BAF9` for 9Ah), whichever way the turn faces. The unaimed crouched turns 43h/44h have FFh
there and keep the turn, as the chart's general row says. The animation end's pose
(`$91:EBB0`, super special) wins over the prospective one.

Vectors: P-crouch-turn-letgo (0006:539), P-crouch-turn-letgo-up (boss-phantoon:1794),
P-crouch-turn-end (0006:607), C-crouch-turn-letgo-left (99h, from the same column).

## The frame's two steps (#753, B1)

The original's frame: `$90:E692` (the current state handler: pose input, her moves) runs before
the main enemy routine (`$82:8B65`), where Ridley's tail judges the hit from `0AF6`/`0AFA` and the
body radius `0AFE`/`0B00` (the body she started the frame in: 0006 609 and 993 still show 10h and
0Ch), and Health's damage lands; then `$90:E722` (the new state handler) runs `$90:DDE9` (the
push's start and end), `$91:EB88` (the pose change: the special pose wins over the pad's, pose
fit, the aim step) and the frame's end counts `18AA` (`$A0:9169`). Every hit record shows the push
started in the hit's own frame (0006 609, 705, 801, 897, 993; r05 65, 139, 390: pose 53h/54h,
`0B2E` 5, `0B36` 1, and 0006 609's 5 px fit), so the reaction is the same frame's second step.
PK1 now also compares `position_after_moves` (00D8.2000, 00C0.FFFF) and `rising`.

## The knockback implementer's gaps (#753)

1. **C-push-waits.** A ground turn started from rest that follows the pad creeps 0.C000 the new
   way on that frame (`TurningRound`, R93, R94: the turn's top is 0 and WordwiseTopSpeed keeps
   0.C000 over 0 once), so the vector's x is 00FF.4000; the push's rules it checks are unchanged.
2. **The push poses' bodies** are content (§1.3): 53h/54h radius 15h, 4Fh/50h 13h (`$91:B8C1`,
   `$91:B8A1`). PK1 and PK5 now give Recoiling's 21 px in `after.pose`, as pose fit takes it; the
   records' 10h and 0Ch there are the old body, which holds until the next frame.
3. The vector header's ranges now read 1 to 45 and 0 to 45, as the spec does.
4. **Choices.**
   - Left, right and jump held in the leap: the leap's tables (`$91:A3F6` for 4Fh, `$91:A40A` for
     50h) list the left row (`0280h`) first; for 50h it keeps the leap, for 4Fh it is the
     striding jump 52h. C-leap-both-right, C-leap-both-left.
   - A push whose pose fit would refuse `Recoiling`: out of scope.
   - The end frame: `$91:EB88`'s knockback-finished branch runs `$91:F31D` and goes straight to
     the pose-changed tail, so the prospective pose (the pad's row or a landing) and its command
     (`0A2E`, the let-go) are both skipped, whatever pose the row names. Her animation's end on
     that frame is out of scope.
   - The ball's push (its moves, rows, let-go and end) is out of scope.

## The backward leap let go (0006:728, #753)

Room 6 (`chain-any-0006-E0B5`) 727 → 728 is hit 2's leap let go (record 727's pad 0100h: forward, no A). The record has
`0B3C` 1 → 0 and `0B4A` 0, with `0B42` 1.A000 kept (the run's dash, kept through the push and
the leap); at 729 `0B42` is 0 and `0B46` 1.4000, x +1.4000. Without the let-go a model keeps her dashing
and, the jump's start seeing a dash, has her carry on.

**Sources.** `$91:81A9`: no row of `$91:A40A`/`$91:A3F6` fits (each needs A held) → `$91:82D9` →
`$91:8304`: `$91:8332` for type 19h is 2, stored as the prospective command (stop). `$91:EB88`
takes the prospective pose 4Dh/4Eh (`$91:B8A9`/`$91:B8A1` byte 2), `$91:F404` runs the pose's
initialisation first: type 2's `$91:F543`, `$91:F59A`: `0B42` ≠ 0 → `$91:F5A9` `0B4A` = 2 (the
spec's carrying on, `Jumping`), else 0; then `$91:EBF0` runs the command: `$91:ECD0` `0B4A` = 0 and
`$91:DE53`, which clears `0B3C` (with `0B3E` and the boost colours) and leaves `0B42`. So the
let-go acts after the jump's start: she follows the pad and stops dashing, the dash kept, and
`Dash`'s "a dash she has while not dashing" takes it the next frame she moves. A row that fits
(A alone → 4Dh/4Eh, forward + A → 51h/52h) sets no command (`$91:81E4`), so with A held the
jump's start stands and `0B3C` is kept.

**Records.** Every leap frame with no push under way across the 63 cached rows that the pad
lets go (no A): boss-kraid-defeated 678 and 817, 0006 636 and 728, samus-screw-attack 166 and
598; only 0006 728 starts dashing with a dash. chain-0106-AD5E 109 is a further witness inside a
push (`0A52` = 1): `0B3C` 1 → 0, `0B42` 2.0000 kept, 0 at 110. With A held (0006 824,
samus-ceres-push 825) no record starts dashing. A floor in the leap: 0006 1030,
samus-ceres-push 621 and 716, event-zebes-awake 36 and 135, chain-any-0010-DF8D 87 and
boss-kraid-defeated 1073 (each lands in A4h/A5h); 0006's is past Ridley's flight.

**Vectors.** PL3 (0006:728) now compares `dashing` false, `dashing_after_moves` true and
`dash_lost` true; PL5 (0006:729) the next frame, its lead-in PL3's frame; C-leap-jump-held
(constructed: A alone keeps her dashing, carrying on with a dash) and C-leap-letgo-dash
(constructed: let go holding nothing, then a frame holding nothing: no move, dash gone). A
model without the let-go fails PL3, PL5 and C-leap-letgo-dash; one that takes the let-go before
the jump's start still fails C-leap-letgo-dash (she carries on, x +0.C000), so it checks the order.

**The reference model** ($TEMP/collab/movement-728/leapref.py, vecrun.py): per record pair
over the 63 cached rows, the frames she starts in the leap with no push under way, comparing x,
speed's size and way, dash, dashing, carrying on and the pose's class. Rows kept (A held): 223
frames, this spec 223, a spec without the let-go 223, do-nothing 0; let go: 6, this spec 6, without 5
(0006 728), do-nothing 0; the jump's next frame (x, speed, dash): 7, this spec 7, without 6 (0006
729), do-nothing 3. Excluded: 20 frames a wall stops the leap (samus-screw-attack 150-159,
582-591) and the 7 floors above. The Ceres rows alone: rows 132/132/132/0, let go 2/2/1/0.
vecrun.py agrees with all 11 leap vectors (PL1-PL3, PL5, C-leap-top, C-leap-gain,
C-leap-stride, C-leap-both-right, C-leap-both-left, C-leap-jump-held, C-leap-letgo-dash).

**Played runs:** with the let-go, `any-ceres-arrival` holds 2,714 cuts, `chain-any-0001-DF45`
2,491, `chain-any-0003-DFD7` 1,797 and `chain-any-0006-E0B5` 867, each stopping at room 6's cut
868, Unsupported on `Fault::RidleyFlying` (boss-ceres-ridley part 4c). Since part 4c-1a he takes
off and flies in production: they hold 2,743, 2,520, 1,826 and 896, each stopping at room 6's
cut 897 in `movement.pose`, where his tail hits her in flight (part 4c-1b).


## Landing from a backward leap

`chain-any-0010-DF8D:86` starts the witness with a right-facing backward leap and a
leftward horizontal speed of 5 px per frame. The held buttons for the next turn are run
and left. Jump has been released. The move carries Samus left by 5.C000 px and meets a
floor. At cut 87 the floor pose is a stowed jump landing facing left. Her centre is
`0049.C000,009D.F3FF` px, both speeds are zero, and the landing arms the next frame's
jump-history check. Jump is released, so its count is zero. The frozen played run holds
86 cuts and stops at `BackwardLeapLanding`. With the guard bypassed in the diagnostic run,
the first differing field is `movement.pose` at 87.

The grounded landing result for leap type 19h is in `$90:E676`. The landing selection
at `$91:E931..E950` replaces the pad's pose choice. The no-aim path at
`$91:E95D..E9D7` selects `A4h` or `A5h` from the travel direction in `$7E:0A1E`.
The two leap poses have no firing direction in `$91:B8A1..B8B0`. The shoot-dependent
landing is reached through a horizontal firing direction. The leap therefore takes
the stowed landing even with shoot held. The grounded response uses
`$91:F010..F039` and `$91:F1EC..F1FB` to stop the horizontal and vertical motion and
arm the next pad-choice check after pose fit accepts the landing. The airborne let-go
row still applies where the floor does not choose a pose.

The selection check matches all seven known leap landings. Holding the leap pose
matches zero. The room-2 witness and `boss-kraid-defeated:1073` cover both directions.
Jump remains held at `samus-ceres-push:621,716` and `chain-any-0006-E0B5:1030`.
`event-zebes-awake:36,135` has it released. The recorded pose vectors provide the floor
contact as an input. The constructed floor case exercises motion, pose fit, the accepted
stop and jump history on an invented flat floor. The shoot case catches the wrong gun
pose even if the landing's direction has been corrected.

## Jump history during a door passage

On every history-writing draw, `$90:EB42` calls `$90:EAB3..EAD4`. The update uses jump
in `$7E:008B` and in the previous draw's `$7E:0DFE`, against the binding in `$7E:09B4`.
It advances `$7E:0AF4` if both hold jump, otherwise clears it, then publishes the
current pad as the previous draw's. It neither runs the pad's new-pose choice nor
consumes the pending auto-jump handler in `$7E:0A60`. The passage's corresponding
draw paths are `$82:E2A7`, `$82:E2E8`, and `$82:E747` through `$A0:8871`.
A draw of the inanimate sprite alone does not write jump history.

| Cut in `chain-any-0009-DFD7` | Observation |
| --- | --- |
| 195–197 | The held press is sampled at the end of the first draw after the press. The history count stays zero. |
| 198–200 | Two interrupted cuts keep the count zero. The darkening draw completes at 200 and advances it to one. This is cut 723 in the chained run from room 5. Holding the movement State produces the first difference at `movement.jump-held`. |
| 203, 206, 209, 210 | Each draw adds one. The move and pose stay held. |
| 211–290 | The passage keeps the history at five through the blank and the end of placement. The final darkening work frame has no history-writing draw. |
| 291 | The first brightening draw raises the count to six on an interrupted cut. The work finishes at 292 without a second update. |
| 310–311 | Jump is released for the next draw. The interrupted draw at 311 publishes zero and the released button. |

The passage vectors name this row `rP3`. A scoped reference carries the count,
previous draw's button and pending landing or
animation-end memory for cuts 171 through 330. It reads the previous cut's sampled pad.
It admits the passage phase and cut timing to choose the 30 draw opportunities and compares
all 160 cuts. A model that holds seed
history matches 46 of 160 cuts. A model that updates only on work completion first
differs at 291. The `jump_history` vectors include four recorded and two constructed observations. The constructed cases vary
the prior controller poll independently of the previous draw. Substituting the
prior poll fails both. Clearing the pending landing memory fails the resampled case.

The production movement caller can share the count update with a history-writing draw
while preserving the landing memory. Carry the previous draw's held jump from the
admitted seed's `$7E:0DFE` across subsequent draws and dark intervals. The poll's new
press is not enough across a draw gap. The phase scheduling belongs to
[the passage](../../world/world-doors.md#whatruns) and the platform. The current passage adapter
publishes `Activity::Drawn` with completed work, which suffices for cut 200's draw.
The earlier brightening publication needs a separate scheduled opportunity if
production compares jump history at every cut. The observer check borrows those
opportunities and does not claim an integrated passage timing pass.

[Bank 82](https://patrickjohnston.org/bank/82) · [Bank 90](https://patrickjohnston.org/bank/90) · [Bank 91](https://patrickjohnston.org/bank/91) · [Bank A0](https://patrickjohnston.org/bank/A0)

## The aim of an upright fall with no matching pad row

The frame ending at `samus-ceres-push:905` reads the new Down press at cut 904.
Cuts 905 through 907 supply an empty pad, so cuts 906 through 908 keep the
rightward falling Down pose. The Up press at 908 chooses Up at 909, and the
empty pad at 909 returns it to Forward at 910. Both releases run with the
ordinary input and movement handlers. The earlier tail hit has finished its
recoil by the time either release is read. The same Down retention occurs in
`boss-kraid-defeated:802`, and `item-charge-beam:41` keeps the leftward falling
Forward pose with the gun drawn when shoot is released.

**Sources.** Bank $91's ordinary pad lookup at `$91:81A9` uses `$91:82D9` on
an empty pad or when no row matches a nonempty pad. The upright falling
movement type uses `$91:8332`'s command 8 regardless of aim or base speed.
`$91:82EC` reads each pose's no-input successor at `$91:B62B + pose * 8`.
The two Forward pairs and the Down pair retain themselves. The Up pair and
both diagonal pairs name the corresponding stowed Forward pose. Command 8
at `$91:EC8E` cancels the boost and clears the dash even when the pose holds.
The vertical reset helper at `$91:FB8E` leaves the vertical motion as it was
when the old movement type was already falling. For the Down pair, the forward
and fresh Down rows at `$91:AD94` and `$91:ADD2` still match before the fallback.

**Comparison.** In each recorded pose step, read held and newly pressed at
`008B` and `008F` from the preceding polled cut. Read the pose at `0A1C` on
both cuts and translate by the pose map in these notes. The pose steps compare
facing, action, aim and gun with no collision or animation handover. They
read no room or pose content. The constructed whole frame starts with a dash
and checks its disappearance after the move even though the pose stays Down.

The private reference scanned cached consecutive polled cuts with ordinary
movement and input handlers at both ends, no change in Health, an upright
falling starting pose, no direction, aim or shoot held, and a clear recorded
vertical collision result at the end. It compared the result's pose and
checked dash zero. All 379 selected pairs agreed. Holding the starting pose
matched 376 of those poses, including 47 of the 50 alternate Ceres pairs.
The record set has no selected release from either diagonal pose. The
constructed steps cover both diagonal defaults and a held button with no
matching row. The dash effect with a nonzero starting dash is checked over
an invented room.

## Moved aside by Ridley

| Entry | Original sources |
| --- | --- |
| GetawayArms | `$A6:AA54..AAAE` calls `$90:E119..E12D` after ordinary movement |
| GetawayStarts | `$90:E12E..E1C7`, pose and animation `$91:F433`, `$91:FB08`; pose body `$91:B8C1`, `$91:B8C5` |
| GetawayTravels | `$90:E1C8..E23A`, horizontal `$90:8F5F..8F85`, vertical `$90:8F86..8FB2`, contact cleanup `$90:DF6E..DF98` and `$90:EC7E..ECB5` |

`$90:8F62` chooses the horizontal speed row from the pose's movement family and
medium, then `$90:9A7E` applies the row with deceleration permitted. The dry recoil row's
increase and limit words start at `$90:9FCD`. The ordinary lateral conversion
`$90:E4E6..E5CD` adds dash with fractional carry and shifts the unsigned magnitude
right by the count in `0A66`, saturated at four. Draygon's goop changes that count
(`$86:8D99..8DC9` and `$86:8DEE..8DFB`). Neither Ceres route has it.
`$90:E464..E4E5` applies the stored side and adds signed `0B58:0B56` before
clipping only the signed whole word. The extra room displacement is zero in both rows.
The source lists unused writers at `$A0:AFA2..AFC5`. Use a caller-supplied value for
the constructed cases, with zero from the Ceres room. `$90:8F78..8F84` selects
the move and travel lane by the resulting sign. `$A0:A906..A911` checks actors
using the earlier stored side. `$90:939D..93A5` and `$90:93D8..93E0` clear the
block contact when the resulting move points against that side. The reversed
block case keeps its clipped X and still drops on that cut.
`$90:E193..E19C` sets the vertical speed and clears the pending bomb direction.
It leaves vertical heading and falling alone. Gm-pending-lift distinguishes both.
`$90:8F86` adds gravity only when the downward speed's pixel word is less than 5,
which cannot be reached by the witnessed shove. The vertical collision result is cleared
even if the floor limits the move. The release aligns the bottom to the previous pose;
the previous pose already names this recoil body, so this adds zero in both traces.

`$90:E6C0..E6C3` gives firing its previous interval before `$90:EB02..EB1C`
zeros it. The clear runs in the current-state turn, independent of the two
getaway handlers in the new-state turn at `$90:E738`. The original clears on
the start cut, then changes body height without a travel write. The arming
signal runs after ordinary movement and leaves its interval intact.
During travel the horizontal writers `$90:9350..93EB` and downward writers
`$90:9440..946D` fill the fresh interval with accepted displacements.
On a side stop no downward writer runs.

| Comparison | RAM and meaning |
| --- | --- |
| Phase | 0A58/0A5A = E90E/E12E pending, E90E/E1C8 travelling, A337/E0E6 ordinary |
| Travel side | `0A62` = 0 idle or pending, 1 left, 2 right |
| View left | `0911` whole pixel |
| Directional travel | Left `0DAA:0DAC`, Right `0DAE:0DB0`, Up `0DB2:0DB4`, Down `0DB6:0DB8`, signed whole:fraction |
| Centre | `0AF6:0AF8` X and `0AFA:0AFC` Y, whole:fraction |
| Pose and body | `0A1C` recoil poses 53h facing right / 54h facing left, `0A1E` facing and move family, 0AFE/0B00 half-sizes. `0A20..0A26` pose history |
| Horizontal base, dash | `0B46:0B48`, `0B42:0B44` magnitudes |
| Vertical speed | `0B2E:0B2C` pixel:fraction, `0B36` direction and `0B22` falling |
| Deferred requests | `0A56` pending bomb jump, `0A28..0A2C` pose choices and `0A2E..0A32` their commands |
| Collision bookkeeping | `0DC6` vertical result, `0DD0` current move contact, `0B4A` acceleration mode |

Use consecutive NMI records in `chain-any-0006-E0B5` and `samus-ceres-push`. Both
arm on 1262, after ordinary movement. Feed the flyby signal to movement after that
cut's ordinary move and compare the pending phase on that same cut. At 1263 select
the recoil pose and move its centre vertically before comparing the start cut.
The left witness's saved collision half-height is 19 there and 21 on 1264.
The right witness starts at height 21. Test travel against the established solid
room cells and solid actor boxes. The left witness hits the locked door on 1264 and
keeps X's fraction. The right witness stays on the floor on 1264–1268, reaches the
base speed limit on 1267, and stops sideways at 1269 with the block fraction.
On movie 1262 ordinary travel reports Down 6.C800. Start clears it. On 1264
the door stops the move and Left reports −1.0000. Alternate Right reports
1.8000, 3.0000, 4.8000, 5.0000 and 5.0000 on 1264–1268, then zero at the
wall on 1269. Down is zero in the entire alternate forced interval. Compare
all four distances through the release and observe the ordinary successor
on 1265/1270.
Keep the escape clock in its own owner, and compare the recoil clip through appearance.
No masks are needed for the movement fields above. Raw temporary collision scratch
and unwitnessed overlapping damage and clock states are outside this slice.

The side and pad-facing pose are independent in both records. The arming cut's
ordinary movement is supplied as a completed premise in the standalone model.
Run the behavioural reference from the prior flyby state at 1157 and deliver its
predicted request. Then run the movement reference from the completed movement
and scene solids. It compares centre, fractions, base speeds, recoil, body,
phase and the four travel distances across 2/2 movie cuts and 7/7 alternate
cuts. A cut-hold control agrees on 0/2 and 0/7 over that tuple. Coordinates alone hold on 0/2 and 2/7. Clearing the
mode on floor contact first differs at alternate 1264 in base speed. Reversing
the side split first differs at movie 1263 in travel side. Keeping the previous
interval first differs at movie 1263 in Down.
Omitting travel publication first differs at movie 1264 in Left and alternate
1264 in Right. Reporting contact by net fractional position change fails the
invented wall case. The ordinary successor is a phase boundary check. The
vector file uses invented solid geometry for contact and open-space controls.

### First ordinary recoil move

The speed conversion at `$90:E4E6..E5CD` also publishes the reduced unsigned
magnitude in `0DBC:0DBE` before side, carry, displacement limiting and contact.
The contact cleanup at `$90:DF6E..DF98` leaves that magnitude available after
clearing base and dash. Ordinary recoil `$90:A5FC..A606` uses the ground pull
at `$90:923F..9287`. With zero extra vertical displacement and no slope seat,
it adds 1 px to that last magnitude. The floor response uses the ordinary
straight-jump landing.

On the movie release at 1264, the attempted left displacement is −1.8000 and
the accepted Left is −1.0000. The reduced magnitude remains 1.8000. At 1265 the
drop attempts 2.8000, publishes Down 2.0000 and lands at Y 008B.FFFF, facing
right in pose A4. Using cleared base and dash, or using accepted Left as the
magnitude, misses this landing. On the alternate release at 1269 the magnitude
is 5.0000 and accepted Right is zero. The next drop attempts 6.0000 and is
already flush with the floor. It publishes zero Down and lands facing left in
pose A5. A shorter drop lands there too.

Gm-release-drop adds a signed carry to make the attempted left displacement
2.0000 in magnitude. The accepted magnitude is 1.0000, and the saved reduced
speed is 1.8000. It checks all three quantities separately and runs the real
ordinary successor with a nearby floor.

### Recorded pose choices across the shove

The arm at 1262 follows a resolved ordinary choice in each row. Its write changes
the handlers only (`$90:E119..E12D`), so the turn still reports the ordinary
choice. The equal-valued history there does not show the write itself.
The start at 1263 explicitly writes prior and older (`$90:E14F..E164`) and
clears the ordinary candidates. Both rows directly show recoil becoming prior
and the preceding pose moving to older.

On 1264 the prior remains recoil, and older advances from the previous pose to
recoil in both rows. The movie releases at that cut. On the alternate row,
1265 through 1269 continue to have a valid ordinary candidate for recoil with
no competing candidate. The ordinary resolver runs after the shove
(`$90:E738..E745`) and takes the candidate through `$91:EBE7..EC0D`. This
establishes a recorded choice and shift on those cuts, including the release
at 1269, even though the equal pose words alone cannot show the shift. A cut
with no candidate bypasses the history writes at `$91:EBD0`.

The movie's first ordinary cut 1265 and alternate 1270 both select jump landing,
with recoil moving to older. Current, prior and older carry the complete pose,
including facing and movement family. Gm-pose-history distinguishes a
same-pose choice from a pose carried without a choice by observing both the
output and the older pose on the first travel. The established
`RememberIntroPose` cases separately exercise ordinary same-pose and no-choice
turns.

### A different pose at the sideways stop

The sideways branches at `$90:E1FD..E217` and `$90:E21C..E236` apply
horizontal contact before restoring ordinary movement. Contact cancels boost
and clears dash at `$90:E5CE..E5FC`, then `$90:DF6E..DF98` clears downward
speed and heading. The pose resolver at `$90:E745` sees this stopped state.
The clear of `0DC6` at `$90:E1E6` leaves the retained candidates available
without a landing choice from the shove. The ordinary fit at `$91:F404..F432`
can substitute a pose. The ordinary candidate's command runs only if the
requested pose survived fit and initialization. `$91:EBF8..EC0D` remembers the
final pose with its facing and movement family once.

Both actual releases supply recoil, so neither isolates the interaction with
a different pose. Gm-release-choice supplies the upright forward-aim falling
pose and the ordinary effect at `$91:EC8E..EC9C`. Its body is shorter than
recoil's and fits. The effect at `$91:FB8E..FBB8` sets heading down at zero
speed when entering falling. This distinguishes applying the effect after
cleanup from discarding it or clearing its heading afterward. Boost would
give the same result in all three cases because contact cancels it first.
The next neutral cut dispatches to falling at `$90:A337..A34A` and
`$90:A58D..A5C9`. The fall moves by zero before gaining 0.1C00 downward
speed at `$90:90E2..9166`. With no pad, `$91:82D9..8303` and the falling
pose definition select falling again. Gm-release-no-choice bypasses the history writes
at `$91:EBD0` and uses the known recoil successor. Compare the saved state
and the next ordinary cut across a release restore in both cases.

The saved release speed represents the one ordinary cut directly after the
shove. The neutral falling successor uses `$90:9168..919E` and the vertical
speed at `$90:90E2..9166`. It bypasses the ground-pull load at `$90:9251..925A`.
That route can leave the shared last-horizontal-magnitude words intact. The
model's release speed represents the shove handoff only. Any later ordinary
use of horizontal magnitude follows that move's own rules.

The Falling pose initializer at `$91:F60D..F623` adjusts horizontal acceleration
only. Its jump transition at `$91:FBCF` selects `$91:FC07`, which returns
without changing speed or direction. The no-command entry at `$91:EFC3` also
returns directly. Gm-release-falling-no-command leaves heading cleared while
recording the same pose and history as Gm-release-choice. On the neutral
successor, the heading stays clear at `$90:90C4..90E1` and the zero-speed
move remains zero. The update at `$90:90E2..9166` uses the non-downward
arithmetic path. The airborne result for Falling has no pose effect
(`$90:E65A` and `$91:E8F2..E8FD`). The case compares heading and travel
on that cut. The candidate fits in both cases. A substituted pose follows the
ordinary command suppression rule at `$91:EBEA..EBF8`.

In Gm-release-falling-repeat, the prior and selected poses are both Falling.
The command can run on a repeat (`$91:F40E..F42E` and `$91:EBEA..EBF8`). Its
fall-start effect bypasses the vertical writes when the prior movement family
is already Falling (`$91:FB94..FB9D`). The repeated choice still shifts history.

The comparison without a saved handoff is a constructed preservation check of
the ordinary model's existing ground-state pull. It restores the same Falling
checkpoint with the shove-specific handoff absent and expects the ordinary
one-pixel pull in open space. The original dispatches ordinary moves by pose
family (`$90:A337..A34A`). This constructed ground-state comparison does
not stand for a separate recorded original Falling cut.

## A newly created Samus (#1060, spec §1.5)

`NewlyCreated` replaces the movement part of game's `start::fresh`
(`crates/game/src/production/played/start.rs`): her motion, the previous draw's jump button and
the travels. The new game's facing comes from screens-arrival's `ANewGameBegins` (#1091); the
appearance and figure `fresh` builds stay there. In the original
the creation routine writes the pose itself (`$91:E12F..E13E`), not its caller.
Records: lean cache SM_CACHE=$TEMP/collab/ci-cache/rows, `any-intro-0568` cuts 0-3 and
`any-ceres-arrival` cuts 0-4 and 190-193, read by the observer's scratch dumper
($TEMP/collab/samus-movement-1060-obs-ref/dump.py, local only).

### Sources

| Entry | Records | Original sources |
| --- | --- | --- |
| NewlyCreated | `any-intro-0568`:1 (the lend's creation, samus-intro-entry `R-opening-setup`); `any-ceres-arrival`:3 (the new game's start) | `$91:E00D` (initialise Samus): `$91:E013..E028` zeroes `0A02..0E0B`; `$91:E05D`/`$91:E080` pose input handler `0A60` = `E913` (normal); `$91:E08B..E094` the three pending choices `0A28..0A2C` = FFFFh; `$91:E0AD` movement handler `0A58` = `A337`; `$91:E12F..E13E` pose and both remembered poses 0 with their direction words; `$91:E150` knockback timer `18AA` = 0 |

What the records show, field by field (record N is the State the creation leaves):

| Quantity | `any-intro-0568`:0 → 1 | `any-ceres-arrival`:2 → 3 |
| --- | --- | --- |
| position `0AF6.0AF8`, `0AFA.0AFC` | 0000.0000, 0000.0000 both | 0028.5000, 0093.FFFF → 0080.0000, 0048.0000 (the start's place, written by the caller after `$91:E00D`; the arrival moves her to y 0000 at 192, screens-arrival's) |
| pose `0A1C`, `0A1E` | 0, 0 (facing the screen) both | 0Ah, 0104h (running left) → 0, 0 |
| speed `0B46.0B48`, `0B4A` | 0, 0 | 0002.C000, 0 → 0, 0: a zero magnitude with `0B4A` = 0 points her facing's way (State table above), right facing the screen |
| dash `0B42.0B44`, dashing `0B3C` | 0, 0 | 0, 0 → 0, 0 |
| vertical `0B2E.0B2C`, `0B36`, `0B22`; bounces `0B20` | all 0 | all 0 → all 0 |
| seat `0DBA` | 0 | 1 → 0 |
| jump held `0AF4`; handler `0A60`; previous draw's pad `0DFE` | 0; 0 → `E913`; 0 | 0; `E913`; 0 → the same (`0DFE` is inside the zeroed span, so the creation writes it) |
| remembered poses `0A20..0A26`; pending choices `0A28..0A2C` | 0; 0 → FFFFh | 0Ah/0104h and 02h/0004h → 0; 0Ah → FFFFh |
| knockback `18AA`, `0A54`, `0A52` | 0, 0, 0 | 0, 1 (Right), 0 → 0, 0 (Left), 0 |
| getaway `0A5A`, `0A62` | `E90E`, 0 | `E90E`, 0 → `E0E6` (the Ceres timer's handler, not the shove's), 0 |
| last horizontal move's speed `0DBC.0DBE` (the saved release speed's words) | 0 | 0002.C000 → 0 |
| travels `0DAA..0DB8` | 0 | 0 → 0 (inside the zeroed span) |

**Scope.** Both creators make her standing still facing the screen, and C-new-left is standing
still facing left, so the entry covers a standing creation only (spec §10). In another pose the
original differs from a plain reading: in the air `0B36` = 0 is the moonfall (no falling limit,
no jump), not §1.2's start of a fall; made spinning, the zeroed `0A20` means `$91:EBF8` shifts
pose 0 into `0A24` at the next change, so the spin is not carried on until one change later; in
`Recoiling` the vector reader reads the knockback's side for the pose with no push under way.

**The two settled points.** (a) The zero speed's way: the original keeps a magnitude, and its
way comes from her facing and `0B4A`; the creation leaves `0B4A` = 0, so it points her facing,
right facing the screen. The spec states it as an uncited "So" line from §1's rule for any zero
speed: no vector can check it (`motion = "Follows"` reads no way, and a zero speed prints `+`).
It and the spent push's side below go to the next cut's shape item: no way or side held while
none is read. (b) The spent
push's side: the creation zeroes `0A54`, which decodes `Left` (§12's RAM mapping). The side is
read by `$90:DF53`/`$90:DF64` only with a push under way (`0A52` ≠ 0, dispatched by
`$90:DF44`), and a push starts only from push time a hit gave, with its side (spec `PushTime`;
Ridley's tail at `$A6:E009..E017`), so no frame can show the creation's side.

**Remembered poses.** The original writes the prior and older poses as pose 0 (facing the
screen) and the pending choices as none. The spec holds "no choice before" instead: the one
reader of the earlier choice (`WallJump`'s spin carried on, `0A27` ∈ {3, 14h}) can't tell it
from facing the screen, which is neither a spin nor a wall jump. A standing creation facing
left (the constructed C-new-left) would leave the original's earlier poses at 0 until its caller
writes them; standing is neither a spin nor a wall jump either, so the spec's "none" is the same
to every reader.

**Body.** `$91:E00D` zeroes the body radii `0AFE`/`0B00` too (0 at both creations). Body size is
content the caller gives per pose (§1.3), not State, so the entry holds none.

### Harness note

Compared at the creation's cut, after the creator's place is written: position, pose, the two
speeds and the dash with their memory (`0B4A`, `0B3C`, `0B22`), bounces, the seat, jump held
(`0AF4`, `0A60` = `E926`), the previous draw's jump button (`0DFE` against the jump binding
`09B4`), the knockback's three parts, the shove's phase (`0A5A`: `E90E` idle, `E12E` pending,
`E1C8` travelling), and the four travels. The remembered poses are compared as above (pose 0
reads as "none" before). Masked by name, each read as idle: `0A5A`'s Ceres value `E0E6` (the
Ceres timer's handler, written by `$91:E09F`, not the shove's) and its 0 before the intro's
creation (no handler yet); any other `0A5A` fails the decode. Masked too: the radii (content).
The pending choices FFFFh are no choice, so they are not compared. No other mask is needed. The
creation is not a frame: nothing of §1's or §1.4's outputs is compared at its cut.

### The reference model

$TEMP/collab/samus-movement-1060-obs-ref/model.py (local only): `NewlyCreated` on every
`[[created]]` vector (3 of 3 agree), and on the two records' decoded State at the creation cut.
It compares 19 fields (the choices split into latest and before): 17 decoded, all 17 agreeing at
`any-intro-0568`:1 and at `any-ceres-arrival`:3, and 2 fixed by convention, which the decode
can't get wrong: the release speed (none while the shove is idle, read from `0DBC.0DBE` only
under a shove; the words are 0 at both cuts, from 0002.C000 at Ceres) and the earlier choice
(pose 0 in `0A20` reads as none). The shove's phase is decoded, with the masks above. A
do-nothing model (the record before the creation) agrees on all 19 at the intro, whose RAM is
all zero before the lend, and 13 of 19 at Ceres (it differs in the latest choice, knockback,
pose, position, seat and horizontal speed). No other table cites the entry; the model checks no
other entry.

## Her motion's spans and the room's refusals (#1062, #1090; spec §8)

`SamusMotionAsksSpans` restates, as spans of her body, the questions the block collision already
asks one block at a time. `TheRoomRefuses` has no counterpart in the original, which reads
whatever memory a block index reaches: it is the interface by which a room that can't answer
(world-blocks' `PastTheEdges` outside the room; a touch of an answered cell with no producer,
#1023) refuses the frame instead of game's recorded question. Bank log:
[Bank 94](https://patrickjohnston.org/bank/94).

### Sources

| Entry | Source |
| --- | --- |
| SamusMotionAsksSpans | the spans' lengths: `$94:9495` (Y span: `((0AFA + 0B00 − 1) − ((0AFA − 0B00) & FFF0h)) >> 4`, 16-bit, the count of blocks less 1) and `$94:94B5` (X span, the same with `0AF6`/`0AFE`); horizontal `$94:9543`: the top boundary's row `(0AFA − 0B00) >> 4` multiplied by the room width `07A5` through `$4202`/`$4203` (8 bits by 8 bits, so the row counts mod 256), plus the target edge `$20 >> 4`, then `X += 2 × width` per block (way `Down`); vertical `$94:959E` (left to right: the target row times the width plus `(0AF6 − 0AFE) >> 4`, `X += 2`, way `Right`) and `$94:95F5` (right to left: plus `(0AF6 + 0AFE − 1) >> 4`, `X −= 2`, way `Left`), chosen by `05B6` bit 0 in `$94:9763` (moves) and `$94:96E3` (looks); the near-wall test `$94:967F` and the aim step `$94:971E` both run `$94:9543`; pose fit's and the shrink's looks `$94:96AB` → `$94:96E3`; each scan stops at the first carry set (`$94:952C`/`$94:9515`); the inside points `$94:9B60`, one block each through `$94:9C1D`; the slope checks `$94:87F4` (one block at `0AF6` and the edge's row); the stand-ins `$94:9411`/`$94:9447` (block index ± BTS, or ± BTS × width, then re-dispatch) |
| TheRoomRefuses | no refusal in the original: the scans `$94:9543`, `$94:959E` and `$94:95F5` read a block index past the level data as whatever memory follows the room's blocks, which no producer supplies (world-blocks decode, `PastTheEdges`); a touch of an answered block is its reaction's carry (`$94:90CB`/`$94:9102`, `$94:932D`/`$94:934C`), which no producer feeds yet (#1023); game's adapter records both today (production/world.rs: `MotionRefusal::Outside` and `MissingTouchAnswer`) |

**The length.** The span's length is the count `$9495`/`$94B5` leaves plus 1. Across the room's
top or left edge the 16-bit subtraction wraps, so a top edge at FFF6h and a bottom at 001Fh give
`(001F − FFF0) mod 10000h >> 4` = 2, three blocks (C-refuse-past-top), where the model before
this delta asked `cell(top)..=cell(bottom)`, an empty range. The cells past the edge are counted
through the room's rows by world-blocks (`PastTheEdges`), not here.

**The order.** Each scan reads its blocks in its own order and returns at the first block whose
reaction sets carry, so the blocks after it are never read; the spec has the span asked whole and
its later cells unread (C-refuse-after-stop). A cell world-blocks reports outside the room after
the stop therefore refuses nothing: the original never reads it.

**The cells she is inside.** `$94:9B60` calculates each point's block through `$94:9C1D` and
then executes the inside reaction `$9B40 + (block type) × 2` for it, so every inside block's type
is read, not only a stand-in's: a refused inside cell refuses the frame (C-refuse-inside), before
any move.

**Stepped blocks across the edge** (`BlocksStopFlush`, C-step-past-top). `$94:8D2B` picks the
quarters by the block's place in the scan, not by its coordinates: the leading half from
`$20 & 8`; the scan's last block (`$1A` = 0) tests the half of her far edge (`0AFA + 0B00 − 1`,
`& 8`), its first (`$1A` = `$1C`) the half of her near edge (`0AFA − 0B00`, `& 8`), and every
block between both halves. Her edges are 16-bit, so a span that wraps across the room's top or
left edge tests the block at 4,095 from her near edge's half, as the spec's count mod 65,536 says.

**Stand-ins.** `$94:9411` (across) adds the signed BTS to the block index, `$94:9447` (down) adds
BTS × width, and both re-dispatch on the block reached, so a chain is followed index by index.
world-blocks' `StandIns` answers the cell `(x, y)` a stand-in stands for, always a cell of the room
(R2 refuses one outside), so a span of 1 cell at that cell reaches the same block.

**What game replaces.** production/world.rs: `MovementWorld::meets` (a `BodySpan` of one cell,
way `Right`), `Asking` with its `unanswered` record and `Unanswered`; the after-step raising in
played/samus.rs (both steps of the frame, ~217 and ~256) and played/intro_rooms.rs (~468).
The other `types::World` adapters: played/ceres_doors.rs' `WithDoors`
(~118-137) and verify's replay/native_search.rs `Guard` (~164-177). Since #1458 game asks
world-blocks' room through `types::World` and keeps no span answer or row check of its own. With the
row check (`PastTheRow`, read by the intro's first turn and native search) gone, the
intro's indexed first turns, the connected and native-search witnesses and the played run
any-power-on hold as before: no held frame asked about a cell past a row's end.

### Harness note

No record shows a refusal: a refused frame is the caller's typed Unsupported, as game's raised
`Unanswered` is today, so the replay baseline is unchanged where no cached frame asks about a
cell outside the room or touches an answered cell (world-blocks' open question 3). The span
vectors are constructed; their worlds answer a span by plain stepping (the vector file's
header), so the edge-crossing count stays world-blocks' to check (its `C-span-*` vectors).

## Stood facing left by the intro (spec §1.6)

`TheIntroStandsSamusLeft` replaces the movement lines of game's `Actor::stand_left`
(`crates/game/src/production/played/intro_rooms.rs`): `body.pose`, `choices.before` and
`choices.latest`. Its clip restart and figure (samus-appearance, #1064) and the carry's
`prior_pose`/`older_pose` (samus-intro-turns) stay. Records: lean cache, `any-intro-0568` cut
1650 (continued at `any-intro-2219` cut 0), `any-intro-2219` cuts 0-1, 395-396 and 1297-1298,
read by the observer's scratch dumper ($TEMP/collab/samus-movement-1062-ref/stood.py, local
only).

### Sources

| Entry | Records | Original sources |
| --- | --- | --- |
| TheIntroStandsSamusLeft | `any-intro-2219`:0 (the fight's start), :396 (the hand-off, samus-intro-turns' R-lock-handoff), :1298 (the discovery's start) | the hand-off: `$91:8739..8773` (`0A1C` = 2, `$91:F433` and `$91:FB08`, `0A20`/`0A22` → `0A24`/`0A26`, `0A1C`/`0A1E` → `0A20`/`0A22`, `0A60` = `E90E`); the room starts: `$8B:AECF..AF04` (the pose and the whole centres, samus-intro-entry decode) |

**RAM mapping.** Her latest pose choice is `0A20`/`0A22` and the one before it `0A24`/`0A26`; pose 0
in `0A24` right after a creation reads as none (§1.5's convention). Between the lend's creation and
the fight's start (`any-intro-0568`:1650) both are 0; at `any-intro-2219`:0 they are 2/0004h
(standing left) and 0 (facing the screen), and the pose `0A1C` is 2. The 0 in `0A24` at :0 is the
word that reads as none after a creation, so the record can't tell the shift to facing the screen
from an untouched word; the hand-off's routine shifts, and the room start's own writes of
`0A20`..`0A26` aren't traced (spec §11, question 26). At :395 → :396 and :1297 → :1298 all three are
2 before and after.

**What is kept, field by field.** Position: the stand keeps it, and the room's placement writes
the whole pixels after it (009B, 0073 at :0; 0178, 0093 at :1298, fractions 2000h/FFFFh kept).
The seat `0DBA` = 1 and the knockback's side `0A54` = 1 (Right) are kept at :1298. Every speed,
the dash, `0B36`, the bounces, jump held `0AF4`, the push and the shove are 0 or idle at all three
stands, so the records can't tell a stand that clears them from one that keeps them; game keeps
them and the hand-off's routine writes none of them (spec §11, question 23). `0A60` is written at
the hand-off (`E90E`) and by the room's demo (`E91D`); neither is the one-frame handler `E926`, so
"landed or ended the frame before" reads false before and after every recorded stand.

**Body.** `0AFE`/`0B00` are 0/0 at :0, from the lend's creation, and 5/15h (21) at :1, written by
samus-intro-turns' `SampleIntroBody` before the turn's movement; 5/21 at :396 and :1298. At the
new game's start they stay 0/0 from `any-ceres-arrival`:3 through :4996, every recorded cut of the
elevator's ride (the ride's handler runs no radius writer, `RidingTheElevator`'s source).

### Harness note

Compared at each stand's cut: pose, the two choices, and the kept State as `[[created]]` lists it,
except position, which the room's placement writes after the stand at the rooms' starts (masked
there by name, world-intro-rooms' `PlaceSamusInIntroRoom`). At :396 the record also holds the
locked turn after the stand, which changes nothing of her State at rest.

### The reference model

$TEMP/collab/samus-movement-1062-ref/model.py (local only) runs `NewlyCreated` on every
`[[created]]` vector, `TheIntroStandsSamusLeft` on every `[[stood]]` vector and on the decoded
records at the three stands against a do-nothing model, and, for `TheRoomRefuses` and
`SamusMotionAsksSpans`, the spans each refusal vector's frame asks up to its refusal, from its
start and its move's target, with its State unchanged. At the fight's start it reads
`0A24` = 0 as either facing the screen or none, which no rule tells apart. Its counts are in the
round's report.

## RingPush

[Bank 8B](https://patrickjohnston.org/bank/8B) orders the actor turn before the encounter
at `$8B:A373..A376`. The actor's visibility test at `$8B:8E0D` admits its movement and
reaction, then `$8B:8E23..8E29` spends one frame of push hold. The ring's contact branch
at `$8B:B918..B921` writes the full push hold to `$18AA` and rightward side to `$0A54`.
It leaves the push flag at `$0A52` and the pose at `$0A1C` alone. A ring can reach the
contact branch with the actor hidden, since contact uses the last whole X. The existing
emitter is `scenes::flashback::Effects::ring_knockback`. Its `RingKnockback` supplies
`direction` and `knockback_beats`. Game can pass them together as `types::Hit` once it
checks the duration as `PushFrames`.

| `any-intro-2219` cut | `18AA` | `0A54` | `0A52` | `0A1C` |
| --- | ---: | ---: | ---: | --- |
| 167, before contact | 0 | 0, Left | 0, none | 02h, standing left |
| 168, ring contact | 11 | 1, Right | 0, none | 02h, standing left |
| 169, first following visible turn | 10 | 1, Right | 2, Up | 54h, recoiling left |

All three cuts keep the same precise position at X `009B.0000` and Y `0073.FFFF`.
The rise of 5 px per frame first appears at 169. Compare side, hold, push and unchanged
pose and position in `R-ring-push-contact`. The following turn is a live-room observation.
`C-ring-push-next` uses an invented step with a flat surface to check `PushStarts` and `PushTime`
starting from the contact's State. The ring update emits no movement output.

The scoped flashback/zebes-encounter replay checks the ring's rightward side and full hold.
The required power-on witness in [Health's decode notes](samus-health.decode.md#ringprotection)
compares `intro-actor.push-hold` and the pose and centre across cuts 2387 and 2388 through
`opening_fields`. The existing production witness compares direction and push under way
indirectly through the later recoil motion. The contact vector compares those fields directly.
[Health's reference evidence](samus-health.decode.md#ringprotection) gives the consumer comparison
counts for both holds and direction.

## DrawnControls

The same logical Samus drawing call updates the jump duration and copies the
current physical held and newly pressed controls separately, even with empty
fresh input. The cannon reads saved fresh through the current file's live
shoot binding. See the restricted weapons decode's Ordinary cannon caller lifetime.

At `chain-any-0003-DFD7` 157 the draw retains the entering B, Left and X
as both held and fresh. At 158 the entering shoot binding still maps X,
which is absent from both current sets and present in the saved fresh set.
The shot launched at 157 also had current fresh X, so its outcome alone
cannot distinguish saved history. The control receipt at 158 can.

The independent observer check reads actual current physical sets and seeds
each span once. It carries both histories using independently located
draw visits. It agrees on 10/10 transitions and 20/20 fields across M0
cuts 156 to 158, M0 cuts 182 to 184 and the interrupted darkening cuts 194 to 200 in
`chain-any-0009-DFD7`. Holding each admission's initial history agrees on
3/10 transitions and 7/20 fields. Changed binding and scratch restoration
are constructed. No existing recording changes its shoot binding across
these visits, and scratch restoration establishes no production codec proof.

The continuous constructed controls sequences start with empty saved
sets and record A fresh with A and B held under the shoot binding X.
Missing and empty draws admit different retained fresh sets at the
restored A-bound reader. The separate B-bound reader has B held now
and in the saved held set, but absent from both fresh sets. Reading
saved held in place of saved fresh changes that receipt.

R-controls-launch uses cut 157 and R-controls-after-launch uses cut 158
in the row above. Their digital control sets and retained history are measured.
