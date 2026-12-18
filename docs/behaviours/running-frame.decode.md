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
- The schedule is the model's typed output. Keep the scope admission, unauthorised-input
  refusal and candidate commit in game. A pure lookup against carried Appearance can
  run before Movement; the live appearance state advances only once. Begin with the
  existing scopes and receipts, include checkpoint restoration, and run the existing
  map-position mutant after imports. Plant a stale camera-input fault and require a
  first-camera-field difference in the running window. A pure permutation of independent
  consumers would be a poor fault control.
