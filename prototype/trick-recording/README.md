# Recording a changed segment

Use this evidence branch with the pinned replay data installed and lsnes rr2-beta23 available
on PATH or in `SM_LSNES`. Headless Linux uses xvfb-run and xauth. The commands run from the
repository root. First use builds the native programs and fetches the stock encrypted input
bundle from ci-data. Both commands accept `--bundle DIR` for an unpacked copy.

```sh
uv run --locked --project tools python prototype/trick-recording/run.py
uv run --locked --project tools oracle record-case camera/unchanged-centre-follow \
  --camera scenarios/replay/authoring/camera-follow.toml
```

Each command resolves a stock case in the validated catalogue, checks the ROM, original pads,
native save and preceding frame record, and applies the input edit in its TOML recipe.
Sample ranges are half-open. Both recordings include one look-ahead sample.
The control and candidate have different row IDs and pad pins. Each command prints the path of
its fresh private recording directory.

## Local iteration

| To check | Reuse the prepared input |
| --- | --- |
| Camera in the engine | `replay check` restores the recorded predecessor and runs one production step. [Camera commands](../../docs/ORACLE.md#author-an-ordinary-camera-follow-case) |
| The two landings in the original game | `shorten.py --pair "$PAIR"` creates a shared native checkpoint once. `repeat.py "$SHORT"` then plays 34 original frames and 8 changed frames. [Landing commands](SHORTEN.md) |

## What an agent can demonstrate

| Assignment | Evidence to return |
| --- | --- |
| Reproduce the first upright soft landing earlier and at a different whole-pixel X. | `run.py` records both 345-frame rows. The native decoder locates the first upright response in each watched trace, requires the cue handler and soft offer in order on the requested cut, and compares X at the two landing cut boundaries. The run writes control.toml for the approved stock case and oracle-outcome.toml for the original-game results. See [landing receipt](evidence/landing.toml). |
| Verify a changed ordinary camera follow. | `oracle record-case --camera` records both Morph Ball rows. Its scratch index appends a candidate with a pinned predecessor. The [camera recipe](../../scenarios/replay/authoring/camera-follow.toml) declares the frozen floor, edit and criterion. See [Camera authoring](../../docs/ORACLE.md#author-an-ordinary-camera-follow-case). |

The six landing edits cover samples 24–29. At the stock landing cut 57 and candidate cut 31
the original game executes the same class of landing at different X positions.
`first_upright_soft_touchdown_earlier_v1` requires watch coverage of all four sites.
At the first upright entry it requires the entry, cue and soft offer in order, no hard offer,
and a requested cut matching the recipe. Both cuts use the same pinned predecessor, so cut
indices can be compared directly. The candidate cut must be earlier and its whole-pixel X
must differ at the two landing boundaries.

The TOML receipt records the two input pins, watch coverage, event cuts, and first failed
condition. `known_case_reproduced` means the reviewed stock control reproduced its oracle
event and cut. A shorter recording can satisfy the predicate from its own shared predecessor.
The indexed production check writes control.toml.
`trajectory_diverged` compares the first upright responses by cut and whole-pixel X when both
are observed from the same predecessor. `criterion_satisfied` reports the complete predicate.
Absent comparisons are omitted. Full Magnet Stairs route completion has no witness in this trial.

To repeat the comparison on an existing capture, set `PAIR` to its directory and run:

```sh
target/verify/examples/landing_pair prototype/trick-recording/magnet-stairs.toml \
  "$PAIR/lsnes.toml" "$PAIR/cache"
```

On predicate failure the reader writes a TOML receipt and exits 1. Run the controls against
the full capture and save each receipt:

```sh
uv run --locked --project tools python prototype/trick-recording/check_landing.py \
  "$PAIR" "$PAIR/controls"
```

The controls substitute the stock candidate, reduce both PC lists to the upright entry, swap
the rows and cuts, remove the watch trace, and preserve its coverage header with no hits.
The [landing receipt](evidence/landing.toml) lists the first failure in each run.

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

## Repeat the native observer trial

The original movement recorder is in the [encrypted observer archive](https://github.com/JimLundin/sm-decomp/releases/download/ci-data/movement-touchdown-observer-v1-1d7098846ee01726.tar.xz.enc),
SHA-256 `1d7098846ee01726ab74cd6643eb5ee3bb9bd77b261c28c7d1a04babd59e3c76`.
The archive carries its original reproduction instructions. Open it in private storage.
Apply [linux-cut31.patch](linux-cut31.patch) with `patch -p1` from the extracted
`movement-touchdown-observer-v1` directory. The changed hooks cover cuts 0 through 32.

Set `PAIR` to the output of the landing command, `REPO` to the checkout root, `ROM`
to the installed local ROM, and `PROBE` to the patched observer directory. From Bash:

```sh
umask 077
args=(--rom "$ROM" --server "$REPO/tools/oracle/lsnes_server.lua"
      --seed "$PAIR/seeds/any-boundary/0003.lss"
      --pads "$PAIR/pads/trial-magnet-stairs-early-landing.pads"
      --lsnes "$(command -v lsnes)")
xvfb-run -a python3 "$PROBE/capture.py" "${args[@]}" --plain --out "$PAIR/plain"
xvfb-run -a python3 "$PROBE/capture.py" "${args[@]}" --out "$PAIR/instrumented"
cmp "$PAIR/plain/cuts.sha256" "$PAIR/instrumented/cuts.sha256"
python3 "$REPO/prototype/trick-recording/check_cut31_timing.py" "$PAIR/instrumented"
```

The observer saw Movement entry, pre-fit, soft offer, Contact ingress, dry graphics clear
and vertical stop. The preceding cut and offer ingress had an empty Contact queue. The next
Contact service on cut 31 saw one Land with zero intervening offers. The locked-load source
on cut 0 also had an offer and a service. All 33 complete cut hashes matched between the
plain and instrumented runs. [Bracket receipt](evidence/contact-bracket.txt)

The timing check normalizes the Linux PPU clock against the CPU beam at 887 traced
prefetch boundaries. Each of the three Contact offers executes two master ticks after
prefetch. The cut-30 predecessor holds Down and has no newly pressed Movement controls.
The predecessor, cut-31 ingress and next Contact service all show Ready progress. The
sound-disable, demo and explosion gates are clear at ingress. The table gives master
ticks since the locked load.

| Offer cut | Predecessor | Previous Contact service end | Prefetch | Execute | Next Contact service entry |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | | 81418 | 81420 | 178488 |
| 31 | 11081660 | 10921162 | 11205658 | 11205660 | 11283668 |

The separate [v17 sender archive](https://github.com/JimLundin/sm-decomp/releases/download/ci-data/m0-gameplay-sound-deed3fab55b6d610.tar.xz.enc)
provides the stock observations and cue aliases. The candidate's scoped index pins four
separate Movement and Contact fixture files and the encrypted native evidence. The
Movement input records the two live solid actors in roster order. The Movement
expectation uses the observed terrain-clipped travel, positions before and after fit,
vertical speed at the accepted response, and the separate Appearance opportunity.
[Scoped case](cut31-case.toml)

## Replay cut 31 in production

Set `PAIR` to the directory from `run.py`, `ROM` to the installed ROM, and `OUT`
to a new path under a private directory. From the repository root, download the
encrypted evidence to `PAIR`. The normalizer checks the archive, cut and cache digests,
writes the pinned fixtures, and builds a local index entry for the candidate.

```sh
umask 077
asset=movement-touchdown-cut31-8bc9f77d5692234c.tar.xz.enc
gh release download ci-data --pattern "$asset" --dir "$PAIR"
ARCHIVE="$PAIR/$asset"
cargo build --locked --profile verify -p verify --bin replay
uv run --locked --project tools python prototype/trick-recording/normalize_cut31.py \
  --pair "$PAIR" --rom "$ROM" --archive "$ARCHIVE" --out "$OUT" \
  --replay target/verify/replay
```

Add `--fresh-capture "$PAIR/instrumented"` to regenerate the fixtures from a new
observer run. The archive still supplies the case's origin pin and cue aliases. The
new native capture must reproduce the same cut digest and each normalized fixture pin.
The production runner must compare eight named fields, two outputs and one
restoration from the pre-entry checkpoint. [Comparison receipt](evidence/cut31.toml)

The duration-six window from a later shared checkpoint has a distinct row and cut
numbering. The [short replay proof](SHORTEN.md) maps its local cut 7 to cut 31 here.
The short row begins at original cut 24 and its first Contact offer is at local cut 7.
The sender packet reader requires source zero to be a locked-load offer at cut zero.
The checked mapping to the full row carries the production comparison for the short window.

## Check the local iteration path

In the camera run directory, set `REPLAY` to the compiled replay binary and `DATA` to
the replay installation. Both selected cases can share the fresh read-only cache.

```sh
index=scenarios/replay/index.toml
floor=scenarios/replay/trial-baseline.toml
selection=(--baseline "$floor" --case camera/unchanged-centre-follow --case trial/divergent-camera-follow)
data=(--rom "$DATA/sm.smc" --native "$DATA/native" --cache cache --bundle .)
"$REPLAY" check "$index" "${selection[@]}" "${data[@]}" --write serial.toml
"$REPLAY" check "$index" "${selection[@]}" "${data[@]}" --shard 0/2 --write left.toml & a=$!
"$REPLAY" check "$index" "${selection[@]}" "${data[@]}" --shard 1/2 --write right.toml & b=$!
wait "$a" && wait "$b" &&
  "$REPLAY" merge "$index" "${selection[@]}" --receipt left.toml --receipt right.toml --write merged.toml
```

The timings in [local-shards.toml](evidence/local-shards.toml) cover eight warm runs
of these two explicit case IDs, including launching the workers. First-build and lsnes
recording time are excluded. Each merged receipt equalled its single-process equivalent.
