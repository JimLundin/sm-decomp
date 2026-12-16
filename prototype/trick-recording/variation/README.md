# Replay variations

A case names the checkpoint, the original controller inputs, the observation and its owner.
The plan selects a case, an observation window and how many frames to keep the input edit.
Each duration starts at the same sample. The controller then resumes the original stream,
including its preview sample. The first duration is zero.

```text
                     same checkpoint and effective inputs
                                     |
                       +-------------+-------------+
                       v                           v
               original game                 scoped engine
                       |                           |
                       +--- compare named facts ---+
                                     |
                          field differs at frame N
                                     |
                      shorten the edit and the window
                                     |
                          replay the saved case
```

## Run locally

Prepare Magnet Stairs with the [short recording command](../SHORTEN.md), or prepare
Morph Ball camera with the [camera command](../CAMERA.md). Keep the resulting private
directory. Set SHORT or CAMERA_RUN to the path printed by the respective recorder.

```sh
V=prototype/trick-recording/variation
uv run --locked --project tools oracle vary list "$V/stairs.toml" "$SHORT"
uv run --locked --project tools oracle vary run "$V/camera.toml" "$CAMERA_RUN" --jobs 3
uv run --locked --project tools oracle vary run "$V/camera.toml" "$CAMERA_RUN" --variant "$INPUT_SHA"
```

Listing reads the pinned pads and prints their effective SHA-256 hashes without starting the
emulator. Set INPUT_SHA to a full ID from that plan's listing. Each distinct stream gets one result
in plan order. The stair recorder verifies the stock control before evaluating each variation.
The budget bounds enumeration. For iterations with prebuilt binaries, pass
`--tools DIRECTORY` containing oracle, replay and (for stairs) examples/landing_pair.

Each run writes results.toml and one subdirectory per input under the printed private
directory. Exit 0 means every input matched. Exit 1 means a named difference occurred.
Exit 2 means at least one comparison lacked evidence and no difference was found. Exit 3
reports an invalid plan, missing installation, failed capture or other run error.

## Read the results

| Case | Input edit | Original observation | Engine comparison |
| --- | --- | --- | --- |
| Magnet Stairs | Hold the changed direction for 0 through 6 frames from sample 24 | First soft landing at frame 57 for holds 0 through 5, frame 31 for hold 6 | Unsupported until the native landing fixture exists |
| Morph Ball camera | Hold for 0, 1 or 44 frames from sample 816 | Nine camera fields from each input's own recording at cuts 1350 and 1351 | One production camera step per cut, restored from the recorded predecessor |

The camera catalogue declares the borrowed movement and room inputs. Each cut checks
whether they satisfy the scoped case. The receipt retains each cut's outcome and names an
unsupported dependency when the replay reports one. An observed landing, a confirmed
absence through the window, and missing watch evidence are separate stair results.

A selected camera variant can be replayed repeatedly against a changed engine using
`oracle vary reduce --replay-case "$RUN/$INPUT_SHA"`. The private case contains the
ordinary catalogue, pinned input and cached original. Replay reads that recording without
running lsnes. See [reducing a difference](REDUCTION.md) for the fault trial and export.
The [trial receipt](result.toml) records the measured outcomes.
