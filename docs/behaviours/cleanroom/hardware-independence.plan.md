# Hardware independence without losing original behaviour

Draft migration plan for [decision 50](MODEL.md#1-the-goal-and-what-is-exact).
The [domain plan](../../architecture/domains.toml) still sets the order of work. Take each
step where the lowest unmet rung needs it. Power-on through Ceres keeps its current scope,
timing allowances and acceptance criteria.

For each change, list the hardware values the game reads, who reads them and what would
change if they disappeared. Keep each observable effect in its model and move the encoding
to the edge. Follow the [repair rules](PROCESS.md#repair-lanes) for changes that preserve
existing rules and vectors. A new rule or a changed vector needs a clean-room round.

## What would convince us

Start two runs from the same checkpoint with the same content, rules, inputs and declared
timing. Have one produce the original hardware output. Run the other headlessly, with
no devices or exact encoder. At every frame boundary compare the full simulation state
and timed events, including pending changes, sound replies and save progress. Restore
the headless checkpoint with output enabled. The next visible picture and sound events
must agree with the uninterrupted run.

Agreement shows that the tested sequence is independent of the output path. Both runs
could share a mistake. With imported content and the default rules, compare gameplay and
presentation against independent observations of the original game. Check each named
behaviour on the frame it occurs, including what the native display actually shows.
Changing devices must never select a different rule or relax a limit.

## 1. Follow one value through a room transition

Start with [door alignment](../world/world-background-picture.md#slidekeepsthefrontaligned).
Today [the passage](../../../crates/game/src/production/played/room_bg1.rs) reads the
previously prepared front scroll from a staged display register. A shake can make that
value differ from the camera position. Skipping display work can skip the update itself.

1. Trace preparation, publication and the next read. Record which value each reader needs
   and when it changes. Include a departure after a shake and a restore during the slide.
2. Update the picture spec and have
   [the picture model](../../../crates/clean/render/src/level_lines/picture.rs) carry the
   prior front scroll alongside the alignment it already owns. Advance the picture even
   when the caller discards output. Give the encoder the resulting scroll.
3. Remove the register read. Compare front alignment and exposed lines with output enabled,
   discarded and resumed. Use `P-prior-shaken-scroll` and `P-restore-live` from the
   [picture vectors](../../../scenarios/vectors/world-background-picture.toml).

Check the back layer separately. In the
[world-background-picture/shaft-slide-scroll case](../../../scenarios/replay/index.toml),
cut 171 holds the old scroll. Cut 172 publishes the prepared scroll while the frame
is still unfinished. The comparison must still catch the
[`published-room-back-scroll-shifts` fault](../../../tools/mutants.toml).
This case borrows the publication opportunity and covers the back layer only. Add a
production comparison that would catch using the camera in place of the prior front scroll.

## 2. Move the remaining presentation decisions into their owners

Repeat the transition exercise for each read of encoded output. Migrate one consumer at a
time. Remove each redundant copy once its last reader takes the model's value.

- **Graphics.** Let `render` resolve [piece order](../game/sprite-draw-list.md),
  [overflow](../game/sprite-budget.md), palette changes and transforms. Preserve the
  reference rounding and clipping. When the sprite budget runs out, preserve which pieces
  disappear and whether overflow moves or resizes earlier pieces. Keep image resolution
  independent of world coordinates, animation holds and contact boxes.
  Check a crowded frame, a palette transition and a rotating scene across a restore.
- **Sound.** Let `sound` own request order, queue limits, replies and musical progress.
  A mixer consumes timed events. Run the constructed
  [door and boost cases](../game/shot-audio-order.md#roomsoundwork) with playback muted
  and enabled. The first boosting lap must still depend on the queue.
  Keep the [transport](../audio/audio-transport.md) checks separate from sequencer events
  and audible output. The current milestone makes no waveform fidelity claim.

## 3. Separate content and persistence from their encodings

These changes can proceed independently once the affected readers are known.

- **Content.** Have `game` admit the same typed content from the ROM importer and an
  independently authored source. Keep [cache identity checks](../../../crates/data/src/cache.rs)
  on the original import path. Validate references, dimensions and limits for both sources.
  A sprite frame describes pieces, offsets and colours. A song describes timed musical
  events with instruments and samples. Neither requires the author to supply SNES addresses.
  Exercise a small room with invented art and sound cues without opening a ROM. Change
  only the artwork and check that movement, collisions and cue timing stay the same.
- **Saves.** Keep restart choices, progress and
  [pending writes](../run/save-files.md#publication-and-continuation) in game terms.
  Narrow the [format boundary](../run/save-files.md#the-exact-format-boundary) so the
  original save adapter owns cartridge layout, checksum encoding and opaque bytes.
  Preserve the model's decisions about invalid slots and interrupted writes.
  Test a resume between payload and checks, a corrupt slot and a byte-exact round trip.
- **Checkpoints.** Retain all state needed to continue, including pending presentation and
  the identities of content and rules. Rebuild device resources on restore. Keep any state
  needed only for exact byte reproduction with that adapter. Verify that switching outputs
  neither repeats an event nor loses a pending change.

## 4. Replace borrowed timing with predictions

Keep `flow` responsible for scheduling and `play` for room update order. Preserve fixed-point
arithmetic, wraparound, input sampling and the order in which systems see each other's
results. Host refresh, audio callbacks and file latency must never decide those results.

For each borrowed wait, record what allows work to resume and what can still advance during
the wait. Compare the T1 timing prediction with the recording before removing that input.
Run again without feeding the recorded answer back. Include lag, loading, audio service and
publication during an unfinished frame. Report each remaining borrowed input separately.
Decision 46 allows a declared lag schedule through Ceres. Claim independent replay only
when the recording supplies controller inputs alone.

## 5. Prove the separation in a standalone build

Build with independently authored content and omit the ROM importer, original save codec,
SNES output encoder and emulator tools. Run the same sequence headlessly and with native
display, audio and storage. Change display refresh and audio buffering, then resume across
outputs. Require identical simulation results and timed presentation decisions. Compare
results on a second host architecture and check assumptions about word size, byte order
and arithmetic.

For every replacement follow the [replay transition](PROCESS.md#replay-transition).
Retain the original comparison and its fault detection until reviewed coverage replaces it.
Report the first differing frame and field. Keep missing behaviour explicit as `Unsupported`.
Report scoped results separately from [continuous replay](MODEL.md#6-how-progress-is-measured).
Extend the evidence as each later area becomes playable.
