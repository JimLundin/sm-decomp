# Varying the stair input

Prepare a short pair using the parent directory's SHORTEN.md, then run this scratch trial from the repository root.

```sh
uv run --locked --project tools python prototype/trick-recording/variation/sweep.py "$SHORT"
```

For each duration from zero through six, the trial copies that many initial edited samples onto the original controller stream and resumes the original inputs. Each run restores the same native checkpoint before sample 24, includes the preview input, and observes the original game through frame 57. The existing landing reader supplies the observed frame, even when it differs from the original six-frame recipe's expected cut. The trial uses that observation for the table.

Three workers and one worker separately record all seven inputs. The trial compares input hashes, lean record hashes and observed landing frames. Detailed recordings remain private. The checked-in receipt shows the measured durations and landing frames. Engine comparison and failure reduction are future work in #1556.
