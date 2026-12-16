# Divergent Morph Ball camera follow

With the pinned replay data installed and lsnes rr2-beta23 on the path or in
`SM_LSNES`, run from the repository root.

```sh
uv run --locked --project tools python prototype/trick-recording/camera.py
```

The script uses the release input bundle from the stock lock. For an offline run,
pass `--bundle DIRECTORY` with an already unpacked copy. The script verifies
the ROM, source pads, seed and seed record, edited pads, and candidate predecessor
against their pins. Raw inputs, caches and logs stay in the mode-0700 run
directory under `target/recordings/`.

The branch changes 44 horizontal samples in `[816, 860)`, before the compared
1232–1233 window. It records stock and candidate afresh with the same native
seed. The candidate case is appended to the scratch catalogue, and the branch
cache supplies the camera expectations. The frozen trial baseline records the
independently measured digest and counts from the original prototype run. It
is a trial rollup for this recipe. The scratch baseline also carries forward
the existing catalogue floors, and the script verifies the stock camera case
against its existing floor.

The candidate compares 9 fields at one changing cut, with 4 null fields,
0 null cuts and 1 restoration. Substituting the fresh stock camera observations
at that cut while preserving the branch predecessor and borrowed producers
fails on `camera.view.x.pixel` at cut 1233. Replaying the original branch
cache restores the candidate receipt.

To iterate on engine code, prepare the reference once. Use the run directory printed
by the authoring command for every subsequent check:

```sh
uv run --locked --project tools python prototype/trick-recording/camera.py --check "$CAMERA_RUN"
```

This rebuilds the checkout's native tools as needed, restores Camera from cut 1232
and compares its step at cut 1233 with the saved reference. It needs the installed
ROM and the prepared case and cache. It does not start lsnes. Set `SM_REPLAY_BIN`
to run an already built replay executable, including a selectable fault build. Add
`--write RECEIPT.toml` to retain the native result even when it reports a difference.
