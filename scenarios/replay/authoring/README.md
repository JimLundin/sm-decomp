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

Replay a saved camera case with its pinned references. Set `CASE` to the private case directory.
Supply `--replay-bin FILE` to use an existing executable and skip the build.

```sh
uv run --locked --project tools oracle vary reduce --replay-case "$CASE"
```

Listing inputs, recording variations and reducing a live difference need the local recorder
in `$XDG_DATA_HOME/sm-decomp/variation` (default `~/.local/share/sm-decomp/variation`).
Keep that recorder and its experimental plans outside the checkout.

## Samus appearance

Use the [played example](../../../crates/verify/src/replay/played/tests/samus_look.rs)
to write a [Pack](../../../crates/data/src/assets/samus/looks.rs) with
`canonical::try_to_bytes`. The file has no separate version header. Give it a name and one
or more replacements. Each replacement names a target figure and step, its original hold,
and a picture by figure and step. Use `samus.standing.right`, `samus.standing.left`,
`samus.crouching.right` or `samus.crouching.left`. A picture brings its existing uploads.
You cannot add art, change a duration or replace a control step.

```sh
cargo run --locked --profile verify -p app -- --check-content "$LOOK"
uv run --locked --project tools run witnesses \
  replay::played::tests::samus_look::named_look_changes_the_pending_and_published_played_body
```

Set `LOOK` to the pack file for the first command. The witness creates its own pack.
It replaces the first right-facing crouch picture with the standing picture at room cut
608, keeps the ten-turn hold and checks the next publication at 609. Choose a pack between
frames. A rejected change leaves the current appearance intact. Restoring a checkpoint
keeps the receiver's pack selection.

## Scene art coverage

Intro, Discovery, Flashback, Explosion and Zebes use `Scene<S, A>`. Flight keeps its
sprite pictures and colours with its own programs. The import and output round trip
covers standard BG3 and objects, Samus, the Intro caret and colours, station art,
Zebes and the English warning. Discovery and Flashback also have played checks.
Separate tests check the flyby, ribs and shaft.
