# Try a replay scenario

[Boot](../../../crates/app/README.md) or [ROM-free cases](../fixture_hatch.toml). Install lsnes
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
