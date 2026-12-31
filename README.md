# sm-decomp

A Rust engine for Super Metroid. The first milestone covers power-on through Ceres.
See the [plan for hardware independence](docs/behaviours/cleanroom/hardware-independence.plan.md).
Listing needs no ROM. For replay, put the unheadered Japan/USA ROM at rom/sm.smc and fetch once.
```sh
uv run --locked --project tools run list camera
uv run --locked --project tools replay-data fetch
uv run --locked --project tools run faults --case camera/unchanged-centre-follow
```
The last command checks the baseline, detects assigned faults and verifies recovery.
Use `run case ID` for replay, `run faults --name NAME` for one fault or `run played` for movie runs.
[Recording and looks](scenarios/replay/authoring/README.md) · [Cases](scenarios/replay/index.toml)
Timings go to stderr. The [dashboard](https://jimlundin.github.io/sm-decomp/) shows the first stop.
Import with `cargo run --locked --profile verify -p import --bin import-content -- rom/sm.smc`.
Check the private cache with `cargo run --locked --profile verify -p app -- --check-content`.
Reimport after a ROM, schema or importer change.
[Behaviour guide](docs/behaviours/README.md) · [Research](docs/behaviours/research/README.md)
[Test inputs](docs/behaviours/cleanroom/DESIGN.md#tests-with-private-inputs)
Original contributions are [MIT licensed](LICENSE). Super Metroid is a Nintendo trademark.
