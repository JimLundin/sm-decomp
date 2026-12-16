# Short Magnet Stairs recordings

From the repository root, use the same installed replay data and lsnes rr2-beta23 as the
landing pair recorder. Start with the private directory printed by
`prototype/trick-recording/run.py`.

```sh
uv run --locked --project tools python prototype/trick-recording/shorten.py --pair "$PAIR"
```

The command checks the supplied full pair against the stock lock and the landing recipe.
It writes a fresh private directory under `target/recordings`. The original pair is read
in place and remains available for a new equivalence check.

The stock input first differs from the candidate at sample 24. The movie ladder saves the
native state before that sample and the record from cut 23. It runs one additional step to
collect the pending native save. The short pad streams start at sample 24 and include the
preview immediately after each last cut. Both streams load the same checkpoint.

| Row | Original cuts, inclusive | Local cuts, inclusive | Steps | Preview sample |
| --- | --- | --- | ---: | ---: |
| Stock | 24 through 57 | 0 through 33 | 34 | 58 |
| Candidate | 24 through 31 | 0 through 7 | 8 | 32 |

The verifier compares the original rows at every common prefix cut, checks the raw checkpoint
predecessor against original cut 23, and compares every decoded short record and ordered watched
instruction trace with the corresponding full record. It rebases the cache index. The video
frame, CPU registers, cut metadata, memories, PPU fields and APU log keep their original values.
The native predecessor file carries the record without a trace sidecar. Its watched events are
checked in the original prefix.

`lsnes.toml` pins the new checkpoint and pads. `recipe.toml` gives the landing checker local cut
numbers. `equivalence.toml` records the conversion to original cut numbers and pins the native
predecessor and each row's cache and watch files. The command writes the equivalence receipt
after the comparison succeeds.

Reusing the checkpoint takes 42 emulator steps for the two captures. Building and proving it
once takes 25 additional steps plus a comparison with the existing full recordings. Capturing
the full pair takes 690 emulator steps. Keep the scratch directory private with the other
oracle inputs.
