# Colour effects

Mechanisms: render::colour_effects, render::palette, types::program

A colour effect changes a run of the screen's colours through timed samples: each sample holds
its colours for a number of frames, then the next one shows. An effect either ends after its
last sample or starts over. In the flight to Zebes the gunship's engine flickers and the
planet's caption brightens and dims this way, and before it the station's navigation light
pulses.
[Vectors](../../../scenarios/vectors/world-palette-effects.toml).
The shaft dispatch starts with empty effect places. Earlier live effects are unproved.

## Header

**Scope.** `effects::palette` owns the running places and writes to the palette when the shared
program hands out a show. The station's navigation light, the flight's engine accent and its two
caption effects use the same player. Their programs follow
[TheScriptsRun](world-blocks.md#thescriptsrun).

[The Ceres actors](../boss/boss-ceres-ridley.md#beaconcycles) use the same shows and endings.
They select their own samples without taking a running place. Each show lasts one eligible
opportunity. A sequential effect advances its checked clip cursor when the actor asks for
the next show. An effect tied to elapsed time reads the show at the supplied step, wrapping
at the show count only if the ending repeats. An ended effect supplies no further sample.

**Reads.**
- **Requests** (borrowed): `effects::palette::Request` carries a start, a stop of all effects or
  a replacement of the active effects. A start or replacement names a
  `render::colour_effects::ColourEffectRef`. On its setup cut the station's explosion scene
  (screens-explosion) stops the effects and starts the navigation light. The flight
  (screens-zebes, `GunshipAppears`) replaces the running effects with the accent on its setup cut.
  The flight then starts the caption's brightening and dimming (`PlanetIsNamed`).
- The scheduler (T1) supplies `effects::palette::Cut::finished_frames`, from 0 through 255.
  The records show one on most cuts, none on a lag cut and occasionally two. Each finished
  frame advances the effects once. The cut's requests come before its first advance.
- **The palette** (borrowed): `render::Palette`, the screen's 256 colours as the frame finds
  them. The caller carries it and receives it with the effect writes applied.
- **Effect content** (imported): `render::colour_effects::EffectContent` supplies the navigation
  light, the engine accent, and the caption's brightening and dimming.

**Leaves to others.**
- Which effect starts when: the requesting owner's.
- Other writers supply the room and Samus colours. Whole-screen brightness has its own value.
- Showing the palette: the display transfer (T1, E2) shows the colours each frame leaves.
- Departure carries `render::colour_effects::ColourEffectsState` and the palette from the station
  to the flight. The engine accent is still running at the flight's hand-off and through the
  first cut of the load. Room loading owns the later stop as part of
  [RoomLoadLetsGo](world-room-loader.md#roomloadletsgo).

**Notation.** A colour is `render::Colour`. Palette numbers are in the inclusive range 0..255,
the 256 colours of `render::Palette`.

## What an effect imports

A `render::colour_effects::ColourEffect` gives a destination and a shared
`types::program::Program` of fixed-hold shows (`types::program::clip::Clip`).

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| destination | first palette number, 0..255, as an unsigned 8-bit number for cinematic effects, or a checked `render::ColourBand` for an actor | SampleShows |
| show colours | a list of `render::Colour`, one per consecutive palette number from the destination | SampleShows |
| show hold | `types::program::Frames`, 1..65535 finished frames in a running place, one eligible opportunity for an actor | SampleShows, RefusedInput |
| ending | a shared program row that goes back to the first show or ends the effect | AfterTheLastSample |

- An effect with 1..65535 shows followed by one ending → admit it if each show has at least
  one colour and fits its destination. An absolute show ends before palette number 256.
  An actor’s band starts within its owner’s visible colours and must fit the set. Resolve
  that band through the selected room version’s assignments at publication. The sample
  count fits the 16-bit comparison of progress. A show can cover a different number of
  colours from another show of the same effect [C-program-ends, C-program-loops,
  C-program-maximum-shows, C-last-colours].
- A list outside those bounds, with other rows, or with a jump anywhere except from the
  ending back to the first show → refuse it when constructed or read
  [C-program-missing-end, C-program-late-loop, C-program-interleaves-ends,
  C-program-empty-show, C-program-past-palette, C-program-too-many-shows, C-program-no-shows].
- A look pack replaces colours in a show → only the new colour values change. The show keeps
  its palette numbers, width and hold. All starts, stops, places, program rows and their order
  follow the same rules [C-show-original-colours, C-show-replacement-colours].

### Program admission cases

These cases apply to both construction and reading saved content. A show's fields are its hold
in finished frames and its invented colours, in palette order. The first show is show 0 here.

| Case | First palette number | Rows | Admit |
| --- | --- | --- | --- |
| C-program-ends | 254 | show (1, colours 1 and 2), end | yes |
| C-program-loops | 255 | show (65535, colour 1), go to show 0 | yes |
| C-program-missing-end | 0 | show (1, colour 1) | no |
| C-program-late-loop | 0 | show (1, colour 1), show (2, colour 2), go to show 1 | no |
| C-program-interleaves-ends | 0 | show (1, colour 1), end, show (1, colour 2), end | no |
| C-program-empty-show | 0 | show (1, zero colours), end | no |
| C-program-past-palette | 255 | show (1, colours 1 and 2), end | no |
| C-program-maximum-shows | 0 | 65535 copies of show (1, colour 1), end | yes |
| C-program-too-many-shows | 0 | 65536 copies of show (1, colour 1), end | no |
| C-program-no-shows | 0 | end | no |

## Memory and boundary

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| places | exactly `places` places (reference 8), each free or running one effect; place 1 advances first | EffectStarts, SampleShows, AfterTheLastSample |
| a running effect's effect | `render::colour_effects::ColourEffectRef` | SampleShows, AfterTheLastSample |
| a running effect's progress | `types::program::Cursor` with its hold in finished frames | SampleShows, AfterTheLastSample |

The caller can inspect, set, carry and restore the ordered places as complete State. State has
exactly `places` places. The [fixed clip rule](../enemy/enemy-interactions.md#effectclip) applies.
Each running place names an effect in the content and carries either a
cursor before the first show with a hold of one (`types::program::clip::START`), or a cursor on a
show with a hold from one through that show's duration. The repeat count is empty. The palette
is carried alongside the places. Restoring a valid State keeps the palette as supplied until a
show writes to it [C-start-without-frame, C-max-show-counts].

The vector file observes the cursor as two 16-bit counts. Before the first show, both are zero.
On show `n`, counting from one, samples shown is `n` and frames left is the cursor's hold minus
one. These counts fit 0..65535 samples and 0..65534 finished frames respectively. A carried place
written with these counts gives the same cursor on restore.

### Cursor admission cases

Each case supplies a single running `Long` in place 1, with the other places free, and asks for
one finished frame. The two shows are at rows 0 and 1, and the ending is at row 2.
The cut refuses the cursor and preserves the supplied places and palette.

| Case | Position | Hold | Repeat count | Request |
| --- | --- | --- | --- | --- |
| C-restore-before-later | before row 1 | 1 | empty | stop all |
| C-restore-before-longer | before row 0 | 2 | empty | none |
| C-restore-on-terminal | on row 2 | 1 | empty | none |
| C-restore-with-repeat | on row 0 | 1 | 2 | none |

## Rules

### EffectStarts

- kind: mechanic
- summary: a requested effect starts in the first free place and shows on its first finished frame.
- params: `places`, from 1 through 255, reference 8.
- switch: **Parameter**, `places`.
- A start of effect `e`, some place free → `e` runs in the free place that advances first, with
  its cursor before the first show [R-stop-and-start, R-second-place, R-free-place-reused,
  C-first-free, C-first-of-two-free, C-same-effect-twice, C-start-without-frame].
- A start, every one of the `places` places running → the request is dropped; the places are
  unchanged [C-full-drops, C-adjusted-places, C-ending-still-full].
- A stop → every place is free. Colours the stopped effects wrote stay as they are
  [R-stop-and-start, C-stop-all, C-start-then-stop].
- A replacement with effect `e` → free all the places and start `e` in place 1, keeping the
  palette so far [C-replace-on-lag].
- Several requests on one cut → each applies in order to the places the preceding request left
  [R-stop-and-start, C-start-then-stop, C-two-starts].
- checked: oracle (R-stop-and-start, R-second-place, R-free-place-reused); constructed.

### SampleShows

- kind: mechanic
- summary: each finished frame, an effect whose sample is due shows its next one; otherwise its
  colours hold.
- params: none
- switch: fixed
- Finished frame, an effect in a running place → run its program for one frame as
  [TheScriptsRun](world-blocks.md#thescriptsrun) states. While a hold counts down, this effect
  writes no colours [R-holds, C-long-counts, C-earlier-shows-over-holding, C-max-show-counts].
- The program hands out a show → use its hold as finished frames and write its colours
  from the effect's first palette number on this frame [R-stop-and-start, R-alternates,
  R-second-place, R-next-sample, R-free-place-reused, C-long-starts, C-last-colours,
  C-max-show-hold, C-show-original-colours, C-show-replacement-colours, C-narrower-show].
- No finished frame (a lag cut) → apply the requests. The programs take no step and the palette
  stays as supplied [R-lag-holds, C-start-without-frame, C-replace-on-lag].
- A cut with `k` finished frames → the cut's requests, then `k` advances one after another, each
  as one finished frame above [R-two-frames, C-two-frames].
- checked: oracle (every cut of the flight to Zebes); constructed.

### AfterTheLastSample

- kind: mechanic
- summary: when its last sample's duration has passed, an effect either starts over or frees
  its place.
- params: none
- switch: fixed
- The program reaches the ending that goes back to the first show → the first show writes
  its colours on that frame [R-starts-over, C-single-starts-over].
- The program ends → the place becomes free and this effect writes no colours
  [R-ends, R-dim-ends, C-single-ends, C-ending-still-full].
- checked: oracle (R-starts-over, R-ends, R-dim-ends); constructed.

### RefusedInput

- kind: mechanic
- summary: a cut whose requests or State the domain can't play is refused whole, before anything
  changes.
- params: none
- switch: fixed
- A cut with a start or replacement naming an effect absent from the content → Unsupported.
  The whole cut leaves the places and palette as supplied [C-unknown-refuses-cut,
  C-unknown-after-start, C-unknown-replacement].
- A cut given State outside the Memory and boundary rules → Unsupported before any request
  or advance. The places and palette stay as supplied [C-restore-unknown-effect,
  C-restore-shown-above-count, C-restore-held-before-first, C-restore-held-past-duration,
  C-restore-past-places, C-restore-before-later, C-restore-before-longer, C-restore-on-terminal,
  C-restore-with-repeat].
- checked: constructed. The game's content and requests never reach these cases.

## Order that matters

Within a cut the requests come before any finished frame and run once. An effect that ends on
this frame still holds its place during those requests. A start that finds every place running
is dropped even if one ends on the same frame [C-ending-still-full].

The advance goes through the places in order, from place 1. Where two effects write the same
colour on one frame, the later place's colour shows [C-later-place-shows]. An effect that only
holds this frame writes nothing, so an earlier place's write shows over it
[C-earlier-shows-over-holding].

## Source references

- [clean/render/src/colour_effects.rs](../../../crates/clean/render/src/colour_effects.rs)
  - `AfterTheLastSample` (`ColourEffect::new`)
  - `SampleShows` (`ColourEffect::replace_colours`)
  - `RefusedInput` (`ColourEffect::can_admit`)
- [types/src/program/clip.rs](../../../crates/clean/types/src/program/clip.rs)
  - `SampleShows` and `AfterTheLastSample` (`run`)
  - `RefusedInput` (`admits`)
- [src/palette/advance.rs](../../../crates/clean/effects/src/palette/advance.rs)
  - `AfterTheLastSample` (`finished_frame`)
  - `SampleShows` (`finished_frame`, `write_colours`)
- [src/palette.rs](../../../crates/clean/effects/src/palette.rs)
  - `AfterTheLastSample`
  - `EffectStarts`
  - `RefusedInput` (module, `play_cut`)
  - `SampleShows`
- [src/palette/refused.rs](../../../crates/clean/effects/src/palette/refused.rs)
  - `RefusedInput` (`check_state`, `check_requests`, `is_valid`)
- [src/palette/requests.rs](../../../crates/clean/effects/src/palette/requests.rs)
  - `EffectStarts` (`apply`, `start`)
- [src/palette/rules.rs](../../../crates/clean/effects/src/palette/rules.rs)
  - `EffectStarts` (`Rules::REFERENCE`, `Rules::places`)
