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

Original contributions are [MIT licensed](LICENSE). Super Metroid is a Nintendo trademark.
Reference sources include [lsnes](https://tasvideos.org/EmulatorResources/Lsnes) and
[Patrick Johnston's bank logs](https://patrickjohnston.org/bank/).
