# Recording a changed segment

Use this evidence branch with the pinned replay data installed and lsnes rr2-beta23 available
on PATH or in `SM_LSNES`. Headless Linux uses xvfb-run and xauth. The commands run from the
repository root. First use builds the native programs and fetches the stock encrypted input
bundle from ci-data. Both commands accept `--bundle DIR` for an unpacked copy.

```sh
uv run --locked --project tools python prototype/trick-recording/run.py
uv run --locked --project tools python prototype/trick-recording/camera.py
```

Each command resolves a stock case in the validated catalogue, checks the ROM, original pads,
native save and preceding frame record, and applies the input edit in its TOML recipe.
Sample ranges are half-open. Both recordings include one look-ahead sample.
The control and candidate have different row IDs and pad pins. Each command writes into a
fresh private directory under `target/recordings`.

## What an agent can demonstrate

| Assignment | Evidence to return |
| --- | --- |
| Reproduce the first upright soft landing earlier and at a different whole-pixel X. | `run.py` records both 345-frame rows. The native decoder locates the first upright response in each watched trace, requires the cue handler and soft offer in order on the requested cut, and compares X at those two events. `control.toml` checks the approved stock case. `oracle-outcome.toml` records original-game results for the pair. See [landing receipt](evidence/landing.toml). |
| Verify a changed ordinary camera follow. | `camera.py` records both Morph Ball rows. Its scratch index appends a candidate with a pinned predecessor. Send the stock, candidate, negative, and restored TOML receipts. The experiment's frozen comparison floor and edit are in [camera.toml](camera.toml). See [camera proof](CAMERA.md). |

The six landing edits cover samples 24–29. At the stock landing cut 57 and candidate cut 31
the original game executes the same class of landing at different X positions. Substituting
the stock row for the candidate reports expected cut 31 and observed cut 57. Removing watch
coverage also refuses the claim. A strong success condition for a different trick may need
different start and end events, field relations and a bounded search interval. Full Magnet
Stairs route completion has no witness in this trial.

## Storage and verification

```text
case -> catalogue row -> pinned native save + preceding record + controller stream
                               |                               |
                               |                            edit recipe
                               v                               v
                          stock capture                  candidate capture
                           lean.bin, lean.txt, optional hits.txt per row
                                               |
                           +-------------------+-------------------+
                           |                                       |
                    original-game result                 replay comparison
                    event + measured fact        restored owners + borrowed inputs
                                                             |
                                                   production step -> named facts
                                                             |
                                                  compare to independent recording
```

Raw state stays on the oracle side. The index names the row, cut window, rules, owners, borrowed
producers and expectations. For camera, the runner restores Camera from cut 1232, reads the
observed room and movement inputs, advances the ordinary production follow once, and compares
the resulting typed Camera fields with the independent recording at cut 1233. The candidate
floor binds the observation digest and counts to the scratch index. Accepting it for the
project still requires review. For touchdown, the production owners include Movement,
Appearance and the Contact sender. A frame-end record alone cannot supply the historical
timing of an offer inside that frame.

In git keep the recipe, identities, source and pad hashes, watch configuration, case
declarations and reviewed comparison floor. Keep native saves, controller streams, generated
caches and detailed probe evidence in private storage. The tested portable packages contained
encrypted inputs and a capture recipe. The camera package also carried its candidate catalogue.
Restoring required matching local ROM and binaries, access to the trusted package pin, and no
prior candidate cache. The separate restore trial used a clean directory on the same Linux VM.
Its early touchdown package isolated variants in separate folders under the same row ID. The
commands above give the candidate its own row ID.

## Implementation boundaries

| Issue | Deliverable |
| --- | --- |
| #1545 | Product authoring command from an existing case or supported movie, explicit criterion and branch recipe, recoverable private inputs, candidate/control receipts, reviewed case registration. Start with the changing camera witness. |
| #1548 | Reusable native touchdown capture for the alternate landing. The cut-30 predecessor holds Down. The current touchdown fixture admits Run, Left and Right. The existing passive observer supplies Movement entry, pre-fit, contact and graphics capture points. Qualify the sender timings and supply a freshly pinned fixture for cut 31. |
| #1481 | Shared mapping from recorded fields to typed owner observations. The trials use the existing production readers. |
| #1543 and #1544 | Select cases through declared rule membership and paths, run independent short windows locally in parallel, route continuous checks through hosted CI for cross-segment drift. A camera witness with borrowed room and movement inputs earns scoped coverage. |

Re-record during authoring or provenance checks. A developer iterating on Camera can reuse
the frozen private cache for repeated short engine comparisons. The normal and scheduled CI
routes retain their current behavior on this evidence branch.
