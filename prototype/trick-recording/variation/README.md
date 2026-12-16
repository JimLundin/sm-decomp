# Controller input variations

The [Magnet Stairs](../magnet-stairs.toml) and [Morph Ball camera follow][camera-recipe]
recipes pin the source controller stream and edit. Prepare the private source directories
using [SHORTEN](../SHORTEN.md) and the [camera authoring guide][camera-authoring].
The sweep uses the installed replay data and pinned lsnes. Run these commands from
the checkout root.

```sh
V=prototype/trick-recording/variation
uv run --locked --project tools python "$V/sweep.py" list "$V/stairs.toml" "$SHORT"
uv run --locked --project tools python "$V/sweep.py" run "$V/stairs.toml" "$SHORT" --jobs 3
uv run --locked --project tools python "$V/sweep.py" list "$V/camera.toml" "$CAMERA_RUN"
uv run --locked --project tools python "$V/sweep.py" run "$V/camera.toml" "$CAMERA_RUN" --jobs 3
```

The plan lists the control and permitted durations in enumeration order. A
duration overlays that many samples beginning at the declared sample, then
resumes stock input. Other buttons, samples outside the edit, and the final
preview are preserved. The SHA-256 of the complete resulting stream identifies
the variant. Equivalent streams appear once. Pass `--variant FULL_SHA256` to
run one row or `--jobs 1` to run the plan serially. For each run the receipt is
`results.toml` in the printed private directory. Worker count does not affect
row order, inputs, observations, or verdicts.

## What is compared

- Magnet Stairs restores the pinned native checkpoint and predecessor record
  before sample 24. The existing landing reader checks the ordered upright
  soft-landing watch at requested frame cuts. It reports the first landing
  frame or qualified absence through the end of the contiguous window.
  Missing watch or cut coverage yields insufficient evidence. Through cut
  57 the seven durations give landing frames 57, 57, 57, 57, 57, 57 and 31.
  The stock recording is captured once per sweep and shared among workers.
  The short inputs directory can omit prepared caches. An engine verdict on
  occurrence, cut, and landing position needs a native fixture bound to each
  variant's recorded origin. With no native evidence supplied the engine
  verdict is unsupported. [Original-game receipt](result.toml)
- Camera follow restores the pinned Morph Ball recording checkpoint before
  applying the horizontal edit at sample 816. The oracle captures through
  the observation window using that exact stream. At each declared cut, the
  ordinary camera case restores the immediately preceding camera state,
  borrows the original movement and room producers, and checks nine facts
  through the production camera step. The Rust camera reader supplies the predecessor
  pin, observation digest, and before-and-after digest for every changed
  field. Passing replay receipts must match that cut's observation digest and
  field count. Holds 43 and 44 both admit the cut at 1233. The stock and one-frame
  holds report unsupported borrowed producers at that cut.

A sweep exits 0 for all matches, 1 for a named difference, 2 for unsupported
or insufficient evidence, and 3 for input or execution errors. For camera,
the receipt retains each cut's verdict and the first named difference, when
present. Unsupported cuts are visible even when another cut has a difference.

## Compare qualified stairs variants in production

First generate the full-pair native fixtures with
[normalize_cut31.py](../README.md#replay-cut-31-in-production). Set
`LANDING_OUT` to its output directory. The stock case uses the native fixtures
from the installed replay data.

```sh
uv run --locked --project tools python "$V/sweep.py" run "$V/stairs.toml" "$SHORT" \
  --landing-evidence "$LANDING_OUT" --jobs 3
```

The optional binding verifies the original full pair against its inputs and cache
pins. It checks the effective pad stream including preview and maps the short
checkpoint, frames, and watch traces to the original cuts. It then generates a
fresh production receipt for each qualified variant. Hold 0 uses the catalogue
case at cut 57, and hold 6 uses the scoped candidate at cut 31. Other holds
retain unsupported engine verdicts. The original landing frame is reported
separately from the production verdict and counts.

When supplying `--tools`, the directory needs the `oracle` and `replay` binaries,
`examples/landing_pair`, and `examples/compare_rebased` built from this checkout.

## Reduce and replay a camera counterexample

Use a production fault build in a separate checkout. For example, omit the
assignment in `camera_semantic::step` in
`crates/game/src/production/camera_semantic.rs` and build
`cargo build --locked --profile verify -p verify --bin replay`.

```sh
uv run --locked --project tools python "$V/reduce_case.py" \
  --source "$CAMERA_RUN" --replay-bin "$FAULT_REPLAY"
```

The reducer begins with hold 44 and cuts 1232 through 1233. It reruns the
oracle and production comparison for each probe. For this fault it retains
`camera.view.y.fraction` at cut 1233. The reduction also requires that the
original game's transition of that field retain the same digest and differ
from the unedited original. The stock engine comparison can still be
unsupported even when its original recording establishes that distinction.

The reducer first shortens the observation window, then tries the shorter
positive holds in the plan at that window. It records every probe and why it
stopped in `reduction.toml`. It saves the winning inputs, checkpoint,
reference, and generated ordinary catalogue into the printed case directory.
The checkpoint-to-observation path still includes the input edit. The reduced
camera observation window restores from the variant's record at cut 1232.

With the directory and installed replay data in a second checkout, run the
case without lsnes, the original source directory, or any sweep results.

```sh
uv run --locked --project tools python "$V/reduce_case.py" --replay-case "$CASE"
```

Use `--replay-bin "$FAULT_REPLAY"` for a separately built native fault binary.
A normal build passes the saved case. Keep the case directory and all raw
inputs, saves, and recordings in private storage.

[camera-recipe]: ../../../scenarios/replay/authoring/camera-follow.toml
[camera-authoring]: ../../../docs/ORACLE.md#author-an-ordinary-camera-follow-case
