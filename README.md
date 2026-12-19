# sm-decomp

A Rust engine for Super Metroid. The first milestone replays the movie from power-on through
Ceres with gameplay and presentation matching the unmodified game at each frame cut.

## Replay a scenario

From the repository root, find a case by ID, rule or fault name. Listing works without a ROM.

```sh
uv run --locked --project tools run list camera
```

Put your own unheadered Japan/USA ROM at `rom/sm.smc`. Fetch the pinned replay data once.
The runner builds what it needs.

```sh
uv run --locked --project tools replay-data fetch
uv run --locked --project tools run case camera/unchanged-centre-follow
uv run --locked --project tools run faults --case camera/unchanged-centre-follow
```

The last command checks the reviewed baseline, injects each assigned fault separately and
checks the original result after each one. Use `run faults --name NAME` to test one fault
or `run faults` to test them all. Use `run played` for the reviewed movie runs.
For a shorter movie window, `run list` prints its `run played --diagnostic` command
and the fault names. These diagnostics check the requested window through its last cut.

See [recording a changed segment](prototype/trick-recording/README.md) to prepare a new case.
Build the app separately with `cargo build --release -p app`.

The [dashboard](https://jimlundin.github.io/sm-decomp/) shows current reach and the first stop.
The [replay index](scenarios/replay/index.toml) declares each case's inputs and scope.
[Clean-room behaviour specifications](docs/behaviours/) define the rules.

Original contributions are [MIT licensed](LICENSE). Super Metroid is a Nintendo trademark.
Reference sources include [lsnes](https://tasvideos.org/EmulatorResources/Lsnes) and
[Patrick Johnston's bank logs](https://patrickjohnston.org/bank/).
