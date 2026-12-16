# Short Magnet Stairs recordings

From the repository root, use the same installed replay data and lsnes rr2-beta23 as the
landing pair recorder. Start with the private directory printed by
[run.py](run.py).

```sh
uv run --locked --project tools python prototype/trick-recording/shorten.py --pair "$PAIR"
```

The command checks the supplied full pair against the stock lock and the landing recipe.
It writes a fresh private directory under target/recordings. The original pair is read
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

lsnes.toml pins the new checkpoint and pads. recipe.toml gives the landing checker local cut
numbers. equivalence.toml records the conversion to original cut numbers and pins the native
predecessor and each row's cache and watch files. The command writes the equivalence receipt
after the comparison succeeds.

Reusing the checkpoint takes 42 emulator steps for the two captures. Building and proving it
once takes 25 additional steps plus a comparison with the existing full recordings. Capturing
the full pair takes 690 emulator steps. Keep the scratch directory private with the other
oracle inputs.

## Run only the short inputs

Set `SHORT` to the directory printed by `shorten.py`. Run this after preparing the
checkpoint:

```sh
uv run --locked --project tools python prototype/trick-recording/repeat.py "$SHORT"
```

The command needs the installed ROM, pinned emulator, and the short directory's
seeds/, pads/, recipe.toml, lsnes.toml, and equivalence.toml. An
inputs-only copy of those files can reproduce the pair from a fresh private directory.
The two rows run in parallel. The command compares both recordings with their frozen
cache and ordered watch digests, runs the named landing predicate, and writes a fresh
outcome.toml under the printed output directory.

During preparation the predicate runs on the full source before cutting the prefix,
then on the short pair. This checks that a landing omitted by the checkpoint cannot
be silently relabeled as the first landing. The run compares X at each landing cut
boundary. Recording this pair establishes what the original game did.
Use the native Movement, Appearance and Contact fixture to check the engine at cut 31.
[Production replay](README.md#replay-cut-31-in-production)
