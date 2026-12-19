# Record a scenario

Run from the repository root with replay data installed. Put lsnes rr2-beta23 on PATH or set
`SM_LSNES`. Headless Linux needs xvfb-run and xauth. Keep movies and generated files private.
Set `MOVIE` to your copy of [Sniq’s any% LSMV](https://tasvideos.org/3653M).

```sh
uv run --locked --project tools oracle record-case movement/ceres-moonfall --movie "$MOVIE"
```

The [recipe](ceres-moonfall.toml) checks a moonwalk turn into a spin and the first descent of at
least six pixels in one frame. The original drops 6.015625 pixels at cut 8718. Removing Jump at
8655 leaves Samus standing at 8662. Replay checks pose and height from cut 8654 through 8718,
restoring on every step. The command prints the private recording and receipt paths.

Use the [camera recipe](camera-follow.toml) to change a recorded input.
```sh
uv run --locked --project tools oracle record-case camera/unchanged-centre-follow \
  --camera scenarios/replay/authoring/camera-follow.toml
```

## Try a scene without a recording

[Two hatch programs](../fixture_hatch.toml) run through the production frame and replay
runner. Each has its own final cut, expected egg state and Page Three reply. The test checks
three or four cuts, restoring at each one. Change a hold in the clip to see the first
difference. Deleting an expected row also fails at the missing cut.

```sh
cargo test --locked -p verify --test authored_discovery
```

## Add an actor to a recorded room

[This Shutter](../fixture_shutter.toml) joins the room population without touching the movie.
With replay data installed, check the new occupant, closed interval, single Door offer and
restored turns alongside the recorded actors.

```sh
uv run --locked --project tools run witnesses \
  replay::played::tests::station_slots::the_added_shutter_opens_once_during_ordinary_replay
```
