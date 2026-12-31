# Play the power-on prefix without a window

After [importing content](../../README.md), set `MOVIE` to the [movie](https://tasvideos.org/3653M).
Keep recordings private. This example requests one cut beyond the playable prefix.

```sh
uv run --locked --project tools oracle movie-inputs "$MOVIE" movies/any.inputs --rom rom/sm.smc
mkdir -p scratch
{ for i in {1..17}; do echo 'unfinished hold'; done
  for i in {1..150}; do echo 'finished poll'; done
  echo 'unfinished hold'
} > scratch/boot.timing
cargo run --locked -p app -- --headless movies/any.inputs scratch/boot.timing
```

The movie starts at frame zero with one four-digit hexadecimal controller word per frame.
Each line gives work (`finished` or `unfinished`) and input (`poll` or `hold`) from cut one.
Work uses the previous sample. A hold keeps it. A poll at cut 18 reads frame 18.
A missing requested sample stops with `EndOfInput`. Ending after 167 cuts succeeds.
Cut 168 needs the driver's reply, so the player stops with `SoundDriverUpload`.
