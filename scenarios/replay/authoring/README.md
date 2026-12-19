# Try a replay scenario

From the repository root, test the [two hatch schedules](../fixture_hatch.toml) without a ROM.
```sh
cargo test --locked -p verify --test authored_discovery
```

With replay data installed, check that the [Shutter](../fixture_shutter.toml) offers Door once.
```sh
uv run --locked --project tools run witnesses \
  replay::played::tests::station_slots::the_added_shutter_opens_once_during_ordinary_replay
```

To record, put lsnes rr2-beta23 on PATH or set `SM_LSNES`. Headless Linux needs xvfb-run and xauth.
Keep captures private. Set `MOVIE` to [Sniq’s movie](https://tasvideos.org/3653M).
Try [moonfall at cut 8718](ceres-moonfall.toml) or edit the [camera input](camera-follow.toml).
```sh
uv run --locked --project tools oracle record-case movement/ceres-moonfall --movie "$MOVIE"
uv run --locked --project tools oracle record-case camera/unchanged-centre-follow --camera scenarios/replay/authoring/camera-follow.toml
```
