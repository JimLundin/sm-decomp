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

## Check local content

Import once from the same unheadered ROM. The importer prints the private cache path.
The app can validate the base alone or with a
[Samus appearance pack](scenarios/replay/authoring/README.md#samus-appearance).
The check exits after loading. It does not start a play session.

```sh
cargo run --locked --profile verify -p import --bin import-content -- rom/sm.smc
cargo run --locked --profile verify -p app -- --check-content
```

A different ROM hash, schema or importer revision needs a fresh import. The loader rejects a
damaged file or a mismatched key. Keep the cache and appearance packs outside version control.

## Check named Rust states

Replay uses the project's stable toolchain. The separate compiler check for stored states
and behaviour selectors needs a pinned nightly. Install its components once.

```sh
rustup toolchain install nightly-2026-11-25 --profile minimal --component rustc-dev,llvm-tools-preview --no-self-update
uv run --locked --project tools ci-steps named-cases
```

Original contributions are [MIT licensed](LICENSE). Super Metroid is a Nintendo trademark.
[lsnes](https://tasvideos.org/EmulatorResources/Lsnes) · [Bank logs](https://patrickjohnston.org/)
