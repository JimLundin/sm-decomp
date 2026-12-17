# Recording a changed segment

Install the pinned replay data. Set `SM_LSNES` to lsnes rr2-beta23 or put it on PATH.
Headless Linux requires xvfb-run and xauth. Run from the repository root.

```sh
P=prototype/trick-recording
uv run --locked --project tools python "$P/run.py"
uv run --locked --project tools python "$P/shorten.py" --pair "$PAIR"
uv run --locked --project tools python "$P/repeat.py" "$SHORT"
V=$P/variation
uv run --locked --project tools oracle vary list "$V/stairs.toml" "$SHORT"
uv run --locked --project tools oracle record-case camera/unchanged-centre-follow \
  --camera scenarios/replay/authoring/camera-follow.toml
```

Set `PAIR` to the directory printed by run.py and `SHORT` to the one printed by shorten.py.
To reduce a sweep difference, see `uv run --locked --project tools oracle vary reduce --help`.
Keep native saves, controller streams and frame records private.
Use `run` in place of `list` to record the variations. [Stairs recipe](magnet-stairs.toml)
