# Samus's dress: decode notes

Observer, adversary, integrator and root only. The clean spec is [Samus's dress](samus-dress.md).

## Sources and mappings

### HerDress

- Source: [bank 90](https://patrickjohnston.org/bank/90/) `$90:ECC0..ECD4` and
  [bank 91](https://patrickjohnston.org/bank/91/) `$91:DEBA..DF10`. The suit-palette selection and
  the normal palette loaders read equipped items `$09A2`. Gravity (`0020h`) is tested before
  Varia (`0001h`). Selection `$0A74` reads Power `0`, Varia `2`, Gravity `4`.
- Source: [bank 90](https://patrickjohnston.org/bank/90/) `$90:841D..8489` and
  [bank 91](https://patrickjohnston.org/bank/91/) `$91:F624..F757`. Both the wall-jump clip branch
  and a selected spin test Screw Attack (`0008h`) before Space Jump (`0200h`) after their own
  submersion checks. The spin poses in `$0A1C` are plain `19h/1Ah`, Space Jump `1Bh/1Ch`, and
  Screw Attack `81h/82h`. The wall-jump branch sets its animation step in `$0A96` to `3`,
  `13`, or `23` for the same kinds, respectively.

## Recorded inputs and observations

The inputs retain only the four relevant items, read from `$09A2`. The expected suit is the
independent suit selection in `$0A74`. The expected spin is the selected pose or the wall-jump
clip's branch destination. The table names the producer opportunity and the cuts that bracket it.

| Vector | Cached row | Cuts | Spin observation |
| --- | --- | --- | --- |
| R-opening-spin | `chain-any-0003-DFD7` | 15 to 16 | a running pose gives way to a plain spin |
| R-varia-plain | `boss-phantoon` | 51 to 52 | a plain spin is selected with Varia switched on |
| R-varia-screw | `area-maridia` | 264 to 265 | a screw-attack spin is selected with Varia switched on |
| R-both-pairs | `samus-screw-attack` | 73 to 74 | wall-jump step 1 advances to step 23 |

Compare both outputs at each named cut. An unchanged suit selection at a spin opportunity is
an observation of the equipped suit. It supplies no timing evidence for the suit-selection
producer. The opening trace first requests the plain spin sound at cut 16. The appearance
[decode notes](samus-appearance.decode.md#native-prefix-evidence-and-admission) identify the
native request and the scope of its queue comparison.

An equipped Space Jump without Screw Attack has no witness in these rows. Constructed cases
derive its result from the independent branches listed above. The constructed grid tests every
combination of the two relevant suit items and the two relevant spin items.

## Dependent comparisons

- Appearance's `WallJumpBranch` and `SpinStarts` keep their existing vectors, holds, liquid
  predicates and sound windows. The first ordinary spin in Ceres is an earlier opportunity
  than `R-opening-spin`. The first plain request is at `chain-any-0001-DF45` cut 103, movie
  frame 8641 in `any-power-on`. Force the screw attack only on the appearance input to
  `turn_animation_inputs` for that spin selection. Keep movement and content on the recorded
  turn, so the first sound difference isolates appearance. If an earlier comparison stops the
  run, report its field and compare the changed request separately.
- `HurtColours` keeps its existing equipment-based restart and allowance as a compatibility
  rule in this migration. At restart the original's `$91:D94C` calls `$90:F41E`, which reads the
  active spin pose, or the wall-jump clip step ranges below 13, 13 to 22, and 23 or above. The
  original allows nine queued sounds there. The current model coverage for the restart is its
  constructed plain-spin case. The pulse's suit stays an observed input in this cut.
- Movement, room loading and health are separate migrations. Palette packs supply suit rows and
  sound packs supply the selected spin cue at runtime. The shared derivation supplies their keys.
