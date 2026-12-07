# Colour effects

Mechanisms: render::colour_effects, render::palette

A colour effect changes a run of the screen's colours through timed samples: each sample holds
its colours for a number of frames, then the next one shows. An effect either ends after its
last sample or starts over. In the flight to Zebes the gunship's engine flickers and the
planet's caption brightens and dims this way, and before it the station's navigation light
pulses.
[Vectors](../../scenarios/vectors/world-palette-effects.toml).
[Integration gaps](world-palette-effects.gaps.md).

## Header

**Scope.** Playing colour effects on request: starting an effect, stopping every running effect,
advancing each running effect one finished frame, which colours each frame writes, how an effect
ends or starts over, how many run at once, and which write shows where two effects change the same
colour. One domain plays every colour effect, because the game plays them all in the same places.
It replaces the colour-effect player in the engine's flight to Zebes, which plays the flight's
engine accent and its caption fades. The station's navigation light becomes one of its effects.

**Reads.**
- **Requests** (borrowed): another part of the game asks to start an effect, naming it by its
  `ColourEffectRef`, or to stop every running effect. On its setup cut the station's explosion
  scene (screens-explosion) sends a stop and then a start of the navigation light. In the
  flight to Zebes the scene (screens-zebes, `GunshipAppears`) sends a stop, which ends the
  navigation light, and then a start of its engine accent on its setup frame, and starts the
  caption's brightening and dimming (`PlanetIsNamed`). Who asks, when, and for which effect are
  theirs.
- **The frame** (borrowed): the scheduler (T1) gives each cut its finished frames: usually one,
  none on a lag cut, and now and then two. Each finished frame advances the effects once; a
  cut's requests come before its first.
- **The palette** (borrowed): the screen's 256 colours as the frame finds them. The caller
  carries it; this domain writes into it.
- **Effect content** (imported): each effect's colours and timing, below. The importer supplies
  four: the navigation light, the engine accent, and the caption's brightening and dimming.

**Leaves to others.**
- Which effect starts when: the requesting owner's.
- Every other write to the palette: a room's colours, Samus's colours, fades of the whole
  screen's brightness. The screen's brightness is not one of the 256 colours, so a fade and an
  effect don't interact here.
- Showing the palette: the display transfer (T1, E2) shows the colours each frame leaves.
- Which frames advance the effects: the caller hands each cut to this domain, and the effects
  advance only on the finished frames it is handed. At the flight's hand-off the engine accent
  is still running; room loading (R2, #1023) stops the effects as it loads the Landing Site.

**Notation.** A colour is a `Colour`: three channels of 0..31, written as one 15-bit number with
red in bits 0 to 4, green in 5 to 9 and blue in 10 to 14. Colours in the palette are numbered
0..255.

## What an effect imports

A `ColourEffect` is the content of one effect:

| Field | Units and domain type |
| --- | --- |
| first colour | the palette number its samples start at, 0..255 |
| samples | a list of `ColourSample`, in the order they show |
| end | `EffectEnd`: `Ends` (the effect stops after its last sample) or `StartsOver` (the first sample follows the last) |

A `ColourSample` has a duration, 1..65535 finished frames, and a list of colours. They are
written to consecutive colours from the effect's first colour. Samples of one effect may hold
different numbers of colours.

Every effect meets these bounds, so content that breaks one is never played:

- it has at least one sample, and at most 65535;
- each sample has at least one colour;
- for each sample, the first colour plus its number of colours is at most 256, so every colour
  it writes is one of the screen's 256.

The importer supplies only effects within these bounds, and the model may hold content in a
form that can't break them.

## Memory and boundary

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| places | exactly `places` places (reference 8), each free or running one effect; place 1 advances first | EffectStarts, SampleShows, AfterTheLastSample |
| a running effect's effect | `ColourEffectRef` | SampleShows, AfterTheLastSample |
| a running effect's samples shown | a 16-bit count, 0 up to its number of samples: how many samples it has shown since it started or last started over. It also names the next sample: with `n` shown, sample `n + 1` shows next, or the effect ends or starts over once `n` is its number of samples | SampleShows, AfterTheLastSample |
| a running effect's frames left | a 16-bit count, 0..65534 finished frames: it counts down, one each finished frame, from the duration of the sample it last showed minus 1; at 0 the next sample, or the effect's end, is due on the next finished frame | SampleShows |

The places are complete State, and a State has one spelling: its `places` places, in order, each
free or running. Set and read all of them, carry them and restore them into fresh State. A valid
State holds exactly `places` places, and in every running place: an effect the content holds;
samples shown at most that effect's number of samples; frames left 0 when samples shown is 0 (it
was started and has not had a finished frame yet), and otherwise below the duration of the sample
it last showed. The game has exactly `places` places, so a State with more places or fewer is
not valid. `RefusedInput` says what happens to any other State.

What a frame publishes is the 256 colours with its writes applied. It is output, not this
domain's State: colours no effect writes this frame keep the value the frame found.

## Rules

### EffectStarts

- kind: mechanic
- summary: a requested effect starts in the first free place, and waits for no frame to show.
- params: `places`, from 1 through 255, reference 8.
- switch: **Parameter**, `places`.
- A start of effect `e`, some place free → `e` runs in the free place that advances first, with
  0 samples shown and 0 frames left. The frame's advance, if it has one, then shows its first
  sample [R-stop-and-start, R-second-place, R-free-place-reused, C-first-free,
  C-first-of-two-free, C-same-effect-twice, C-start-without-frame].
- A start, every one of the `places` places running → the request is dropped; the places are
  unchanged [C-full-drops, C-adjusted-places, C-ending-still-full].
- A stop → every place is free. Colours the stopped effects wrote stay as they are
  [R-stop-and-start, C-stop-all, C-start-then-stop].
- Several requests on one cut → each applies in turn to the places the one before it left: a
  start then a stop leaves every place free, and of two starts the first takes the free place
  that advances first [R-stop-and-start, C-start-then-stop, C-two-starts].
- checked: oracle (R-stop-and-start, R-second-place, R-free-place-reused); constructed.

### SampleShows

- kind: mechanic
- summary: each finished frame, an effect whose sample is due shows its next one; otherwise its
  colours hold.
- params: none
- switch: fixed
- Finished frame, a running effect with frames left `f` above 0 → frames left `f − 1`; it
  writes nothing [R-holds, C-long-counts, C-earlier-shows-over-holding].
- Finished frame, a running effect with 0 frames left and `n` samples shown, `n` below its
  number of samples → write sample `n + 1`'s colours to the palette from the effect's first
  colour on, samples shown `n + 1`, frames left the sample's duration minus 1
  [R-stop-and-start, R-alternates, R-second-place, R-next-sample, R-free-place-reused,
  C-long-starts, C-last-colours].
- No finished frame (a lag cut) → every place, and the palette, unchanged
  [R-lag-holds, C-start-without-frame].
- A cut with `k` finished frames → the cut's requests, then `k` advances one after another, each
  as one finished frame above [R-two-frames, C-two-frames].
- checked: oracle (every cut of the flight to Zebes); constructed.

### AfterTheLastSample

- kind: mechanic
- summary: when its last sample's duration has passed, an effect either starts over or ends,
  leaving its last colours on screen and freeing its place.
- params: none
- switch: fixed
- Finished frame, a running `StartsOver` effect with 0 frames left and all its samples shown →
  write its first sample's colours, samples shown 1, frames left the first sample's duration
  minus 1 [R-starts-over, C-single-starts-over].
- Finished frame, a running `Ends` effect with 0 frames left and all its samples shown → its
  place is free; it writes nothing, so its last sample's colours stay [R-ends, R-dim-ends,
  C-single-ends, C-ending-still-full].
- checked: oracle (R-starts-over, R-ends, R-dim-ends); constructed.

### RefusedInput

- kind: mechanic
- summary: a cut whose requests or State the domain can't play is refused whole, before anything
  changes.
- params: none
- switch: fixed
- A cut with a start naming an effect the content doesn't hold, wherever it comes among the
  cut's requests → Unsupported; no request of that cut applies, not even a valid one before it,
  and the places and the palette stay as the cut found them [C-unknown-refuses-cut,
  C-unknown-after-start].
- A cut given State that is not valid (Memory and boundary) → Unsupported before any request
  or advance; the places and the palette stay as given [C-restore-unknown-effect,
  C-restore-shown-above-count, C-restore-held-before-first, C-restore-held-past-duration,
  C-restore-past-places].
- checked: constructed. The game's content and requests never reach these cases.

## Order that matters

Within a cut the requests come first, in the order they are made, then the frame's advance. So
the stop and the start of the flight's setup leave the new effect alone in place 1, and an effect
started on a finished frame shows its first sample on that frame. An effect that ends on this
frame still holds its place while the frame's requests are made, so a start that finds every
place running is dropped even if one of them ends on the same frame [C-ending-still-full].

The advance goes through the places in order, from place 1. Where two effects write the same
colour on one frame, the later place's colour shows [C-later-place-shows]. An effect that only
holds this frame writes nothing, so an earlier place's write shows over it
[C-earlier-shows-over-holding].

## Source references

- [clean/render/src/colour_effects.rs](../../crates/clean/render/src/colour_effects.rs)
  - `AfterTheLastSample` (`EffectEnd`)
- [src/palette/advance.rs](../../crates/clean/effects/src/palette/advance.rs)
  - `AfterTheLastSample` (module, `Step::End`, `Step::Show`)
  - `SampleShows` (module, `Step::Hold`, `Step::Show`)
- [src/palette.rs](../../crates/clean/effects/src/palette.rs)
  - `AfterTheLastSample`
  - `EffectStarts`
  - `RefusedInput` (module, `play_cut`)
  - `SampleShows`
- [src/palette/refused.rs](../../crates/clean/effects/src/palette/refused.rs)
  - `RefusedInput` (module, `Unsupported`, `check_state`)
- [src/palette/requests.rs](../../crates/clean/effects/src/palette/requests.rs)
  - `EffectStarts` (module, `start`)
- [src/palette/rules.rs](../../crates/clean/effects/src/palette/rules.rs)
  - `EffectStarts` (`REFERENCE_PLACES`, `Rules::places`)
