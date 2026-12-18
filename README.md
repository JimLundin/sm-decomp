# sm-decomp

A Rust engine for Super Metroid. The first milestone replays the movie from power-on through
Ceres with gameplay and presentation matching the unmodified game at each frame cut.
Supply your own unheadered Japan/USA ROM at rom/sm.smc. From the repository root run

```sh
cargo build --release -p app
uv run --locked --project tools replay-data fetch rom/sm.smc "${TEMP:-/tmp}/collab/replay-data/current"
uv run --locked --project tools run case movement/D-inherited-cut
uv run --locked --project tools run played
```

The [dashboard](https://jimlundin.github.io/sm-decomp/) shows current reach and the first stop.
The [replay index](scenarios/replay/index.toml) declares each case's inputs and scope.
[Clean-room behaviour specifications](docs/behaviours/) define the rules.

The production runner advances the systems selected for a single `game::State`. A scoped replay
admits the state and content its selected systems need. Its checkpoint stores the world bytes,
the selection and the content and rules identity so the same runner can resume the next cut.

Original contributions are [MIT licensed](LICENSE). Super Metroid is a Nintendo trademark.
Reference sources include [lsnes](https://tasvideos.org/EmulatorResources/Lsnes) and
[Patrick Johnston's bank logs](https://patrickjohnston.org/bank/).
