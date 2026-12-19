# sm-decomp

A Rust engine for Super Metroid. The first milestone covers power-on through Ceres.
Listing needs no ROM. To replay, put the unheadered Japan/USA ROM at rom/sm.smc and fetch once.

```sh
uv run --locked --project tools run list camera
uv run --locked --project tools replay-data fetch
uv run --locked --project tools run faults --case camera/unchanged-centre-follow
```

The last command checks the baseline, detects each assigned fault and verifies recovery.
Use `run case ID` for replay, `run faults --name NAME` for one fault or `run played` for movie runs.
[Recording](scenarios/replay/authoring/README.md) · [Cases](scenarios/replay/index.toml).
Timings go to stderr. Use `RAYON_NUM_THREADS=1` for a serial `run played` comparison.
The [dashboard](https://jimlundin.github.io/sm-decomp/) shows reach and the first stop.
Build the app with `cargo build --release -p app`. See the [behaviour specs](docs/behaviours/).

Original contributions are [MIT licensed](LICENSE). Super Metroid is a Nintendo trademark.
[lsnes](https://tasvideos.org/EmulatorResources/Lsnes) · [Bank logs](https://patrickjohnston.org/)
