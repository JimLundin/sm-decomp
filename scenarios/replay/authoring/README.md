# Try a replay scenario

Run the [hatch schedules](../fixture_hatch.toml) without a ROM. For recording, install lsnes
rr2-beta23 or set `SM_LSNES`. Headless Linux needs xvfb-run and xauth. Keep captures private.
Set `MOVIE` to [Sniq’s movie](https://tasvideos.org/3653M) and `CASE` to a saved camera directory.

```sh
cargo test --locked -p verify --test authored_discovery
uv run --locked --project tools oracle record-case movement/ceres-moonfall --movie "$MOVIE"
uv run --locked --project tools oracle record-case camera/unchanged-centre-follow --camera scenarios/replay/authoring/camera-follow.toml
uv run --locked --project tools oracle vary reduce --replay-case "$CASE"
```

Add `--replay-bin FILE` to skip the build. Live variation and input listing need the private
recorder under $XDG_DATA_HOME/sm-decomp/variation. See the [camera input](camera-follow.toml).

## Samus appearance

[Encode a named pack](../../../crates/verify/src/replay/played/tests/samus_look.rs) between frames.
Check it with `cargo run --locked --profile verify -p app -- --check-content "$LOOK"`.

## Play the power-on prefix without a window

After [importing content](../../../README.md), use a movie and a separate timing file.
This example plays the first 167 cuts and asks for one more.

```sh
uv run --locked --project tools oracle movie-inputs "$MOVIE" movies/any.inputs --rom rom/sm.smc
mkdir -p scratch
{ for i in {1..17}; do echo 'unfinished hold'; done
  for i in {1..150}; do echo 'finished poll'; done
  echo 'unfinished hold'
} > scratch/boot.timing
cargo run --locked -p app -- --headless movies/any.inputs scratch/boot.timing
```

The movie has one four-digit hexadecimal controller word per video frame, starting at
frame zero. Timing starts at cut one. Each line supplies `finished` or `unfinished` for
work and `poll` or `hold` for the controller. A poll at cut 18 reads movie frame 18.
A hold keeps the previous sample. Work uses the sample from before the cut.

Ending the schedule after cut 167 succeeds. Asking for cut 168 in this example stops
with `SoundDriverUpload` because Game needs the driver's answer. A missing requested
sample stops with `EndOfInput`. The app borrows work and poll timing.
