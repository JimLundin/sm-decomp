# Connected running frame evidence

## Connected running order
The running vectors name the lock row `chain-any-0003-DFD7` as Ceres running.

Observer, integrator and gate material. Keep this section outside the export.

- Bank [82](https://patrickjohnston.org/bank/82), page SHA-256
  `a925e5aca5ee4596616fad8ff0c3f628bc86451ab583bb704a26f5ac412417f6`.
  Samus current-state handler at $82:8B58, before contact/enemy work and the new-state
  handler at $82:8B69. Scrolling is at $82:8B8A, drawing at $82:8B98. In bank 90,
  $90:A404..A419 checks the contact qualifiers and $90:E73B advances the live clip.
  See the Appearance decode for the carried clip cues and Movement decode for the early
  map read. The native turn never calls a pure Appearance look-ahead as a separate turn.
- The authenticated packets `connected-ordinary-v1` and `connected-run-slope-v1` supply
  current snapshots and their hashes. evidence.py checks all 227 member hashes and
  compares position ($0AF6..0AFC) and playhead ($0A94/96) over the 25 consecutive cuts.
  Previous position at Movement, previous playhead at Contact and Animation, and completed
  position at Camera each agree 25/25. Previous position substituted at Camera agrees 0/25.
  This establishes what each consumer reads. It cannot establish Appearance before Camera
  as a data dependency when joined through a completed Movement result.
- The existing 9-cut witness compares 153 fields and 36 outputs and restores 9 times.
  Its extra publication test reports five holds, four advances, wrap at 14 and a single
  Contact at 10 with graphics and Footstep offer. Audio delivery is outside this case.
  The 16-cut witness compares 272 fields and 64 outputs and restores 16 times. The
  indexed case retains its authentic conditions and the stale-Run fault at 141.
- The early-map fixture compares both axes, complete exploration and 15 cells at 79 and
  80. Early versus completed position differs only at 79. This is the existing
  wrong-sample fault witness, not evidence that a whole HUD turn has to run before
  Appearance. At 79 the case compares all selected carried owners, at 80 only the map.
  Preserve each cut's admitted producers and present output mask.
- Keep scope admission and candidate installation in game. A pure lookup against
  carried Appearance can precede Movement. Begin with the existing scopes and receipts
  and include checkpoint restoration. Run the existing map-position fault after imports.
  Plant a stale camera-input fault and require the first difference on a camera field
  in the running window. These controls change the input consumed in production.

## Continuous production exchange

- Use the ordinary free-running cut in `crates/game/src/production/played.rs`, inside `State::play`.
  `play_actors_and_samus` produces the player candidate, ultimately through
  `player::State::frame`. That call performs Movement and Appearance together.
  The current camera argument comes from completed Samus plus the movement
  outcome. The current HUD position comes from `PlayerReport::after_moves`.
  A later HUD opportunity does not change which position it gets.
- The landing pad can move the candidate before camera. When it holds her,
  ordinary movement is bypassed and `PlayerReport::after_moves` would return
  the held player's position, while Camera receives `Motion::Held`. The
  pad and elevator paths stay on their current routing. Observe and specify
  them with the broader room schedule before bringing them under it.
- The old vectors named a total order for independent consumers. The record
  distinguishes the position sources. Keep game’s current camera and HUD
  opportunity positions. Keep the two recorded observation masks and the
  existing carried state across restoration.
- A missing carried clip can fail the player's candidate before any live
  appearance update. A constructed refusal vector exercises that input with
  the map admitted. Verify that the fault returns and neither receiver
  gets a candidate-derived sample. The case claims no whole-frame rollback
  in the continuous played path.
- The vector test must check routed sample values, the optional map sample,
  actual candidate delivery, the single live Appearance update, and the
  short circuit on refusal. The recorded rows are checks on the production
  path, with witness procedures in the earlier section of this note.

## PassageJumpHistory

Use the independently carried jump history trace in
[samus-movement decode](../samus/samus-movement.decode.md#jump-history-during-a-door-passage).
The row `chain-any-0009-DFD7` is named rP3 in the movement vectors. The passage
admissions and the observed history fields must come from distinct readings.
These vectors keep only inputs used by their admission arm. The four constructed
cases vary the irrelevant input to distinguish the two admissions.

| Case | Cut and distinguished history write |
| --- | --- |
| R-darkening-draw | 200, held count 0 to 1 after the interrupted darkening continues |
| R-last-darkening-hold | 211, held count stays 5 on the last darkening work cut |
| R-brightening-start | 291, held count 5 to 6 on interrupted fresh work |
| R-brightening-continuation | 292, count stays 6 as that work finishes |
| R-brightening-release | 311, first draw after release clears count and remembered button |

The existing caller `played::passage::draws_jump` receives pre-cut phase,
`Timing.work_begun` and the door report. It chooses an input to
`player::State::passage_draw`. The new receiving schedule belongs in `play`.
`played::State::pass` still supplies the pad and stages the resulting history once.
The parent player model keeps the arithmetic; the new schedule holds no retained
state and changes no codec.

On the paired production receipt, carry the row from cut 0 through the selected
passage window. Cut 330 reaches the ordinary phase, then joined cut 331 carries
its first new ordinary turn from the next row. Run the enabled machine writer and
an independently selected discard sink on the same admitted work, pad and room
readiness. Compare the retained movement fields and prepared output separately.
The native expected jump count and previous-button observations remain on the
enabled side. The paired state proof also requires a held-cut comparison and a
fresh ordinary turn. An acknowledgment-only gating fault should first miss the
history change at 291. No sprite visibility, physical write or renderer success
supplies the history offer.
