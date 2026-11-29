# Colour effects, decode and replay evidence

Companion to the [behaviour spec](world-palette-effects.md). Observer and integrator only; keep
these notes outside confined exports.

## Sources

The original's palette FX objects, [bank 8D](https://patrickjohnston.org/bank/8D).

| Behaviour | Original sources and interpretation |
| --- | --- |
| EffectStarts | `$8D:C4E9..C525` spawns an object: it scans the eight slots from index `0Eh` down to 0 and takes the first with ID 0, so the spec's place 1 is slot `0Eh` and place 8 is slot 0. With every slot in use it returns carry set and changes nothing (the dropped request). It sets the colour index to 0, the pre-instruction to RTS, the instruction pointer to the list and the instruction timer to 1, and runs the object's setup (`$C685` for every effect here), without processing the list. The spec's "0 samples shown, 0 frames left" is this state. `$C4D8` clears all eight IDs (the stop); it doesn't touch the palette. `places` is the slot count, 8: the spawn, the stop and the handler each loop `X` from `0Eh` down to 0, and the colour indices follow the IDs at `1E8D`, so no ninth slot exists (gate finding 2 of #1019; the spec's "a State with more places is not valid", C-restore-past-places). In the record at cut 1,014 the ID at `1E8B` (place 1) is `E1A8` and the word at `1E8D` is slot 0's colour index, 0; at 1,110 place 2's ID at `1E89` is `E1B0` and its colour index at `1E99` is `0102h`. |
| SampleShows | `$8D:C527..C549` runs the slots from `0Eh` down to 0 while palette FX objects are enabled (`1E79` bit 15). `$C54A..C594` decrements the instruction timer and, at 0, reads the list: `$C655` sets the colour index, a positive word is the next sample's timer, the colours follow and are written to the palette buffer `$7E:C000` from the colour index on, and `$C595` ends the sample, leaving the pointer after it. The timer the sample sets is its duration, so the spec's frames left is the timer minus 1. The handler runs once per finished frame, after the frame's requests, so a request's first sample shows on its own frame. |
| AfterTheLastSample | The list read at `$8D:C55B..C567` (inside `$C54A`) meets the instruction after the last sample on the frame the last sample's time ends. `$C61E` (go to) jumps back to the first sample, which `$C56A..C586` writes on that frame. `$C5CF` (delete) clears the ID, leaves the palette as it is, and returns out of `$C54A` with no write that frame. |

The domain's content is four effects, all with RTS setup and pre-instructions and no colour index
changes inside a sample:

| Content | Definition and list | Our format |
| --- | --- | --- |
| navigation light | `$8D:E1B8`, list `$C906`, which sets the colour index and goes to the shared section `$C892` | first colour 109 (index `00DAh`), fourteen 4-frame samples of two colours, starts over |
| engine accent | `$8D:E1A8`, list `$C87A` | first colour 95 (index `00BEh`), two 1-frame samples of one colour (`7FFF`, `0000`), starts over |
| caption brightening | `$8D:E1B0`, list `$C90E` | first colour 129 (index `0102h`), eight 3-frame samples of three colours, ends |
| caption dimming | `$8D:E1B4`, list `$C964` | the same colours as the brightening in reverse order, ends |

**Content's bounds** (gate finding 5 of #1019), checked against the four lists above in the bank
log and in the importer's reading of them:

| Bound | Navigation light | Engine accent | Caption brightening | Caption dimming |
| --- | --- | --- | --- | --- |
| samples, at least one | 14 | 2 | 8 | 8 |
| colours per sample, at least one | 2 | 1 | 3 | 3 |
| first colour + colours, at most 256 | 109 + 2 = 111 | 95 + 1 = 96 | 129 + 3 = 132 | 129 + 3 = 132 |

The bound of 65535 samples keeps samples shown a 16-bit count, the original's width: a list
lives in one 64 KiB bank and a sample takes at least 6 bytes (timer, one colour, done), so no
list holds more than 10,922 samples. A list whose colours ran past colour 255 would write past
the palette buffer `$7E:C1FF` into other RAM, which is no behaviour of the screen's colours; the
importer refuses one (`effect` checks `first_colour + width <= 256`).

The navigation light runs in these places from the station's explosion scene on: screens-explosion
sends a stop and then its start on its setup cut (cut 283 of the record, which holds two
finished frames: `R-two-frames`), and the flight's setup stops it (root ruling on the
#1019 spec gate, finding 1). The importer (`crates/import/src/zebes.rs`) decodes the four
effects into `types::colour_effects` and checks each list's layout, rejecting any other
instruction; the light's list goes to the shared section `$C892`. Its sprite twin
`$8D:E1AC` (list `$C88E`, index `01DAh`) never runs in the record and stays out.

`RefusedInput` has no source in the original: its content is fixed and its State is never
restored. The model refuses such a cut as `Unsupported`, which the flight carries as
`Fault::ColourEffect`.

Out of scope here: pre-instructions other than RTS, the colour-index instructions
(`$C5A2..C5CE`), the external call and the enabled flag (`$C4C2`, `$C4CD`). The flight never
disables palette FX objects. A later round that plays another scene's or a room's effects
extends the spec with these.

## RAM mapping

| Spec quantity | Record fields |
| --- | --- |
| places | slots `0Eh` down to 0 of `1E7D` (ID, 0 when free): place `p` is slot `10h − 2p` |
| a running effect's effect | the ID in `1E7D`, the definition address in bank 8D |
| samples shown | from the instruction pointer `1EBD`: 0 when it equals the list start; else (pointer − first sample's address) / (sample size in bytes), with the first sample at the list start + 4 (after the colour-index instruction) and size 4 + 2 × colours. For the navigation light the samples start at `$C892` and the size is 8 |
| frames left | instruction timer `1ECD` minus 1 |
| palette | the palette buffer `$7E:C000..C1FF`, two bytes per colour; the record's CGRAM equals it on every compared cut |

The colour index `1E8D`, the pre-instruction `1EAD` and the object timer `1EDD` are constant for
these effects and are not compared.

## Replay

The record is `chain-any-0011-DF45` in the pinned lean cache, the same row as
[screens-zebes](screens-zebes.decode.md). The flight's setup request arrives at cut 1,004; cuts
1,005 to 1,013 are lag cuts; the setup's stop and the engine accent's start are at cut 1,014, the
caption brightening's start at 1,110 and the dimming's at 1,334. The last flight cut is 2,123.

- Start from cut 1,004 with the navigation light running in place 1 and the record's palette.
  The content holds the light, so that State is valid. Feed the scene's requests on their cuts:
  at 1,014 a stop, then a start of the engine accent; a start at 1,110 and at 1,334.
- Advance once per finished frame: the cut's change in the finished-frame count `05B6`. Cut 283
  holds two; no cut from 1,005 on holds more than one.
- On every cut from 1,005 to 2,123 compare the eight places (ID, samples shown, frames held, as
  mapped above) and all 256 palette colours. No mask is needed: no other writer changes the
  palette buffer during the flight.
- The engine accent's first write at 1,014 and the dimming's at 1,334 repeat the colours already
  shown. The places' samples shown, not the colours, witness those writes.

Recorded vector edges, the cut that ends each vector (its before is the cut before):

| Cut | Vector |
| --- | --- |
| 283 (two finished frames, from cut 282) | R-two-frames |
| 1,006 | R-lag-holds |
| 1,014 / 1,015 / 1,016 | R-stop-and-start / R-alternates / R-starts-over |
| 1,110 / 1,111 / 1,113 / 1,134 | R-second-place / R-holds / R-next-sample / R-ends |
| 1,334 / 1,358 | R-free-place-reused / R-dim-ends |

The recorded vectors use invented colours and first colours, with the recorded effects' sample
counts, durations and endings: Port for the navigation light, Beacon for the engine accent, Glow
and Dim for the caption. The recorded colours are compared by the indexed replay above.

The observer's reference model, in `$TEMP/collab/palette-effects-1091-evidence` (the #1091 delta of
`palette-effects-1019-evidence`), agrees with all 36 vectors, 11 recorded and 25 constructed (7 of
them refused as Unsupported), and its adjusted vector fails at the reference `places`.
C-unknown-after-start and C-restore-past-places each fail a model mutant that every other vector
passes: one that checks only a cut's first start, and one that accepts a State with more than
`places` places. C-first-of-two-free lists two free places before a start, so a model that takes the
last listed free place fails it. Its places match the record at both edges of the 11 recorded
vectors, and each recorded vector's frames match the cut's change in the finished-frame count. Run
per cut from 1,004, it agrees on 1,119 of 1,119 cuts from 1,005 to 2,123 (places and all 256
colours); a do-nothing model agrees on 9, the lag cuts. With each sample held one frame longer it
agrees on 270. Started at cut 282 with the explosion's stop and the light's start at 283, through
the explosion scene, it agrees on 1,841 of 1,841 cuts from 283 to 2,123 (do-nothing: 36, the lag
cuts). A model that advances once per cut, whatever its frames, fails R-two-frames and C-two-frames.

## The engine's wiring

The flight (`crates/game/src/production/played/zebes.rs`) carries the model's State and hands
each cut's request and finished frame to the model. It follows the spec and starts a caption
effect beside a running one; the engine's old player replaced the running caption instead.
