# Reduce a camera replay mismatch

Prepare the camera source as described in [Camera follow](../CAMERA.md). Pass
that run directory, the failing hold and observation window, and the replay
binary that produced the difference.

```sh
uv run --locked --project tools oracle vary reduce \
  --source "$CAMERA_RUN" --duration 44 --first 1350 --last 1351 \
  --replay-bin "$FAILING_REPLAY"
```

To start with a sweep result, supply `--from-sweep "$RUN/results.toml"` and
`--variant "$INPUT_SHA256"` in place of the hold and cut flags. The reducer
checks that the selected input still has the same first difference.

The reducer records the original game and compares production on every trial.
It shortens the observation window around the first differing field and frame,
then tries shorter holds in increasing order. It accepts an edited trial only
when the same field differs at the same frame and the zero-edit control matches
over that window. The receipt lists the attempts and where the search stopped.

The printed short case directory contains the ordinary replay catalogue, pinned
inputs and recorded evidence. Keep that directory private. A second checkout
with the installed replay data can replay it without the source run or lsnes.

```sh
uv run --locked --project tools oracle vary reduce \
  --replay-case "$SHORT_CASE" --replay-bin "$FAILING_REPLAY"
```

Use the corrected replay binary in the same command to check the fix.

Each reduction probe captures the original from its pinned seed through the last cut, with
one preview input. The reduced window counts the production steps checked. Rechecking
the saved case restores the recorded predecessor and runs just those steps.
