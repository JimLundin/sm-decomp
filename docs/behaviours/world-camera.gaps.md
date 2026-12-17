# The camera following Samus: integration gaps

Where wiring [the spec](world-camera.md)'s model into the engine finds something that doesn't fit
(MODEL §5). Each gap names the frame, the field, the expected and actual values and the suspected
entry. The integrator files them; the observer answers them in the spec, or in the spec of the
domain the gap belongs to.

## The camera in the engine and the harness

The Tick's scroll steps the clean camera held in `State.camera` through
`game::world_camera_bridge`. The canonical pin checkpoints its view, remembered centre and
retained height fraction together. Movement publishes its pixel-only remembered-y placement
through the model API at the placement boundary, before an intervening checkpoint. That write
keeps the remembered fraction and receipt. An omitted following phase preserves the receipt;
ordinary following replaces it independently of view movement.

The projectile model's PRE consumer remains unwired. Retaining the camera output establishes
its producer and lifetime, not a whole-engine cannon gain. The verifier compares the receipt
independently, with unavailable remembered-y and placement inputs named separately from
view-only writers.

### C1. samus-movement must export `rising` (answered in samus-movement's spec; the export is its implementer's)

The spec's header asks for it (`AimingHeight`). Until it is exported the engine derives it at the
edge from her rise state as the engine keeps it, the vertical direction up (`0B36` = 1), which
holds from the rise's start through the frame that spends the rise; the harness reads the same
word at the scroll. Both agree on every compared frame, but the model's own export is what the
spec names, and what a samus-movement that no longer keeps that word would need.

Answer (samus-movement's observer, 2026-11-08): `rising` is an output of samus-movement's step, its
§1 table and `RisingAndFalling`'s two arms, checked by J2, E1, E3, R91, C-ceiling,
C-bounce-second and, as the camera's cases, C-rise-spent and C-rise-at-0. The frames the
records show agree with `0B36` = 1 at the scroll. Next: the implementer exports it and
`world_camera_bridge::her` reads it.

### C2. `camera_from` misses a placement under a block-inside push (answered: the push's; the harness masks)

terrain-quicksand 62, 75, 151 and 389, `position.y`: the model's camera moves (0000.C000, 0000.BC00,
0000.1400, 0000.2C00) where the oracle's holds (0000.9C00, 0000.9800, 0000.E400, 0000.FC00). Each
is a pose change under the quicksand's push (82h → 6Ch, 81h → 6Bh, A5h → 36h, A6h → F3h): the
original places the y the camera follows her from at her new y (her y at the scroll, 00A7, 00A8,
00B0, 00BB), so she didn't move and the view holds; samus-movement's step reports no placement
(`camera_from` her start y). Samus-movement's harness defers the push (its y is masked on those
frames), so its `camera_from` there is unchecked. Suspected: `PoseFitAfterMoves` (or the push's
own entry, when it comes) under the push. The camera's harness masks y on a pushed frame only
where her pose changes or samus-movement's step reports a placement, the frames whose
`camera_from` the push leaves unverified (98 on terrain-quicksand, adversary 49, F1); the other
pushed frames are compared and match.

Answer (samus-movement's observer, 2026-11-08): the rules that place her are samus-movement's
(`PoseFitAfterMoves` at 62 and 75, a body 7 px taller pushed up 7 px; `ShrinkingLowersHer` at 151
and 389, the crouch's 5 px), but the quicksand decides where they start and what they meet: it
carries her 1.C000 down and stops the look down at once (62, 75), and holds her up so the crouch
starts (151, 389). The model, with no push, grows about her centre or walks off, so no placement.
Samus-movement's spec §10 now says her outputs under a push are the push's.

### C3. `camera_from` where samus-movement's y differs (answered: a knockback's end, out of scope)

chain-0059-A293 400, `position.y`: model 0000.2000, oracle 0000.C400. Samus-movement's step puts
her and `camera_from` at 00AB, 2 px above her start y 00AD, where the original leaves her at 00AD
(samus-movement's own harness differs there on `position.y` and `vertical`, its known miss). The
camera follows the wrong placement. It closes when samus-movement's frame does. The camera's
harness masks y on the knockback's end only where her pose changes or samus-movement's step
reports a placement (adversary 49, F1; adversary 61, F1); the tail's frames before the end are
samus-movement's own motion, compared in both harnesses, and match.

Answer (samus-movement's observer, 2026-11-08): not a samus-movement miss. 391-393 are a knockback;
from 394 she falls in a jump pose with the knockback still on (direction 0, no falling limit),
which the harness's decode reads as the moonfall, and at 400 the floor ends the knockback: her
pose is kept and she is handed back falling at 0, not landed, so no pose fit and no 2 px push.
Samus-movement's spec §10 names the knockback's end; the decode notes ask the harness to defer it
as it defers the knockback's handler, which takes 400's y and placement out of both harnesses.

### C4. The engine has no knockback and never stops time (open, the engine's other domains)

`backwards` takes the skid and the moonwalk from the engine's State; the knockback's turn of the
lead needs the damage domain, which the engine doesn't have yet, so it is never set. The same
goes for `rising` during a knockback: samus-movement gives it outside one, but while a knockback
moves her its rise, and its tail's not rising, are the knockback's (the spec's §1.3 and §5;
adversary 42, M3), so the engine's edge can't give it there until the damage domain comes. Likewise
the engine has none of the states that freeze time (the x-ray scope, the reserve tanks' refill),
so whether time is stopped is an observed input (C7). The harness reads both from the oracle
(`0A52`, `0A78`) and matches on every compared frame (`TimeStopped` 95 of 95), so the model's
rules hold; the engine's edge gains them when those domains come.

### C5. Masks and skips beyond the harness note (open, to the camera's observer and samus-movement's)

The harness masks two cases the note doesn't list, and the note says "a pose change between N
and N+1 is not masked"; it should be amended to name them, or they go:

- **A hit's knockback start** (34 frames, y): her movement handler becomes the knockback's
  (`DF38h`) in the frame's pose change, which fits its body and writes the y the camera follows
  her from. Samus-movement defers the knockback and masks that frame too, so its `camera_from` there
  is not the original's (chain-0106-AD5E 257, 269, 281, 294, 306 differed before the mask).
- **A pose change where samus-movement's model gives no placement** (68 frames, y). On 9 her motion
  doesn't run (no gameplay pass, lag, a frame handler that runs no motion, the message box) yet
  her pose changes; on 59 her motion runs but samus-movement's model doesn't cover the frame (a pose
  outside its domain, such as 53h, 54h, B2h, B9h, or a deferred movement: grapple, bomb jump).
  Either way the placement is upstream's, not the camera's.

The message box's waits (the returns of the item pick-ups' calls of `$85:8080`, such as `$84:89CF`
in the missile tank's, and its own loops `$85:8271`, `$85:8425`) aren't in the strand's tables.
Samus-movement's harness now names them as the skip the known waits already give ("the main
thread waits in the message box"): 364 frames that were harness defects (361 in
samus-square-slope-reserve, the missile tank's box, and 3 in samus-bomb-jump-vertical). The camera skips the same frames
by its own rule (the requested-NMI count doesn't advance). The strand's tables should learn them.

### C6. Partial view resume and runtime camera placements (open)

The engine holds the clean Camera, including its independently retained vertical fraction,
through checkpoints and ordinary following. Movement publishes its pixel-only remembered-y
placement at its own write boundary. The receipt producer does not prove its weapons consumer.

A receipt-only record proof establishes source execution separately from camera outputs.
Its supported endpoint chains and finite callback capabilities are named in
[the decode contract](world-camera.decode.md#receipt-cut-execution-boundary). Unknown callbacks,
malformed chains and instruction operands are defects. Requested NMI kind or a live door handler
alone cannot establish one camera measurement. The supplemental proof admits ordinary
Requested gameplay with source-certified reverse-DMA and HDMA hardware channel guards.
Interrupted suffixes and door loading remain explicit defects until their asynchronous
writers, imported callbacks and restored decompression destinations are bounded.

The partial vertical tail retains the receipt but still finishes Remembering and may move or
clamp view. Full Camera resume at that tail is unsupported. Door passage also writes remembered
X/Y pixels at 82:E3D2/E3E2, preserving fractions. Runtime does not execute that passage yet;
its future room-loading/passage integration must publish both placements immediately into the
pinned Camera. Receipt-only retention does not retain its entire remembered centre unchanged.

The full-view harness uses completed-next remembered centre as its upstream position and
reports the resulting remembered centre without comparison credit. Its admission contract
provides no additional full-Camera, whole-engine or weapons gain from the separate receipt.

### C7. Time stopped and a boss's lead are observed inputs (open, their producers' rounds)

The camera reads whether time is stopped and the lead a boss sets (`TimeStopped`,
`TheLeadSetting`), and the engine has no producer for either: the x-ray scope and the reserve
tanks' refill stop time, and Crocomire and Kraid set the lead. Each frame's
`connected::inputs::CameraFrame` carries both, observed by the scoped case with their owners and
timing unproved:

- the connected loop reads time stopped at the camera's opportunity, and a lead set where `0941`
  changed between her motion's opportunity and the camera's;
- a played run reads both per cut, from the cut before and the cut itself;
- a seed, the new game's start and the early Map's fixture hold them from one image, so no lead
  is set there;
- the single-step camera cases hold `0941` unchanged across the step, so no lead is set.

The engine builds a room only in a door's passage, so a frame of play and the connected loop change
the lead with no room built; a passage frame builds one when the doors' call is the passage's
`load`. One cached row sets a lead: `boss-kraid-defeated` holds `Near` (`0941` = 2) in Kraid's room
from frame 0 to 1036, and a boss sets `Ahead` at frame 1037 with no door. No played run or case
reads that row, so no case yet shows a boss's lead. A played cut the doors run takes no boss's lead:
no boss runs there, and a change in `0941` on it is the camera's own reset as the room is built,
which production gives.

The single-step camera cases and a seed read her going backwards from the words the scroll reads:
`0A1E` holds the way she travels in her backward leap, so they read the leap's turn in her facing
and report no leap. A played run and the connected loop take the skid, the moonwalk, the push and
the leap from samus-movement's outputs and State.

## Content and comparison limits

- **Scroll areas past the room's table.** The camera reads the supplied run of screens below
  the room, then treats absent screens as closed. The original can read neighbouring RAM
  beyond that run. Admission must supply any retained scroll memory needed by a case;
  missing room-loading history is not simulated.
