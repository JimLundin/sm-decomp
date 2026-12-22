# sm-decomp

A Rust engine for Super Metroid. The first milestone covers power-on through Ceres.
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

## Rust source audit

CI requires the shared workspace lints, separate test modules and exception checks.
The [source audit](.github/workflows/rust-audit.yml) runs daily and on manual dispatch.
It fails on any finding and saves the full report. Run it locally on committed HEAD
with `STANDARDS` pointing to the external checkout pinned in [pyproject.toml](pyproject.toml).

```sh
uv run --locked --project tools ci-steps rust-audit > /tmp/rust-audit.jsonl
```

Use [repair lanes](docs/behaviours/cleanroom/PROCESS.md) for clean-room model changes.
Restore `rules` to the Rust part in [checks.toml](checks.toml) when the audit passes.
