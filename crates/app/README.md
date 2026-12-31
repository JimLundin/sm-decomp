# Play the power-on prefix without a window

After import, set `MOVIE` to the [movie](https://tasvideos.org/3653M). Keep inputs private.

```sh
uv run --locked --project tools oracle movie-inputs "$MOVIE" movies/any.inputs --rom rom/sm.smc
mkdir -p scratch
{ for i in {1..17}; do echo 'unfinished hold'; done
  for i in {1..150}; do echo 'finished poll'; done
  echo 'unfinished hold'
} > scratch/boot.timing
cargo run --locked -p app -- --headless movies/any.inputs scratch/boot.timing
```

Movies use one four-digit hex pad word per frame from zero. Timing starts at cut one.
Work uses the prior sample. Each poll reads once (frame 18 first). A hold keeps the sample.
`playback::Bindings` pairs each control with one pad bit. Defaults bind A, B, X, Y, L, R,
Start, Select, Up, Down, Left and Right to themselves. Pass its `sampler` to `playback::run`.
Unknown timing stops with `InvalidTiming`, missing input with `EndOfInput`. Cut 167 succeeds.
Cut 168 stops before polling with `SoundDriverUpload` until the driver's reply is available.
