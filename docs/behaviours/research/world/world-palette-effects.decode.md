# Colour effects, decode and replay evidence

Companion to the [behaviour spec](../../world/world-palette-effects.md). Observer and integrator
only; keep
these notes outside confined exports.

## Sources

The original's palette FX objects, [bank 8D](https://patrickjohnston.org/bank/8D).
The scene requests and the handler's place in the frame are in
[bank 8B](https://patrickjohnston.org/bank/8B). The receiving load starts in
[bank 82](https://patrickjohnston.org/bank/82) and clears effects in
[bank 80](https://patrickjohnston.org/bank/80).

| Behaviour | Original sources and interpretation |
| --- | --- |
| EffectStarts | `$8D:C4E9..C525` spawns an object: it scans the eight slots from index `0Eh` down to 0 and takes the first with ID 0, so the spec's place 1 is slot `0Eh` and place 8 is slot 0. With every slot in use it returns carry set and changes nothing (the dropped request). It sets the colour index to 0, the pre-instruction to RTS, the instruction pointer to the list and the instruction timer to 1, and runs the object's setup (`$C685` for every effect here), without processing the list. The spec's "0 samples shown, 0 frames left" is this state. `$C4D8` clears all eight IDs (the stop); it doesn't touch the palette. `places` is the slot count, 8: the spawn, the stop and the handler each loop `X` from `0Eh` down to 0, and the colour indices follow the IDs at `1E8D`, so no ninth slot exists (gate finding 2 of #1019; the spec's "a State with more places is not valid", C-restore-past-places). In the record at cut 1,014 the ID at `1E8B` (place 1) is `E1A8` and the word at `1E8D` is slot 0's colour index, 0; at 1,110 place 2's ID at `1E89` is `E1B0` and its colour index at `1E99` is `0102h`. |
| SampleShows | `$8D:C527..C549` runs the slots from `0Eh` down to 0 while palette FX objects are enabled (`1E79` bit 15). `$C54A..C594` decrements the instruction timer and, at 0, reads the list: `$C655` sets the colour index, a positive word is the next sample's timer, the colours follow and are written to the palette buffer `$7E:C000` from the colour index on, and `$C595` ends the sample, leaving the pointer after it. The timer the sample sets is its duration, so the spec's frames left is the timer minus 1. The handler runs once per finished frame, after the frame's requests, so a request's first sample shows on its own frame. |
| AfterTheLastSample | The list read at `$8D:C55B..C567` (inside `$C54A`) meets the instruction after the last sample on the frame the last sample's time ends. `$C61E` (go to) jumps back to the first sample, which `$C56A..C586` writes on that frame. `$C5CF` (delete) clears the ID, leaves the palette as it is, and returns out of `$C54A` with no write that frame. |

The four admitted effects have RTS setup and pre-instructions and a fixed destination after
the first sample begins.

| Content | Definition and list | Our format |
| --- | --- | --- |
| navigation light | `$8D:E1B8`, list `$C906`, which sets the colour index and goes to the shared section `$C892` | first colour 109 (index `00DAh`), fourteen 4-frame samples of two colours, starts over |
| engine accent | `$8D:E1A8`, list `$C87A` | first colour 95 (index `00BEh`), two 1-frame samples of one colour, starts over |
| caption brightening | `$8D:E1B0`, list `$C90E` | first colour 129 (index `0102h`), eight 3-frame samples of three colours, ends |
| caption dimming | `$8D:E1B4`, list `$C964` | the same colours as the brightening in reverse order, ends |

**Content's bounds** (gate finding 5 of #1019), checked against the four lists above in the bank
log and in the importer's reading of them:

| Bound | Navigation light | Engine accent | Caption brightening | Caption dimming |
| --- | --- | --- | --- | --- |
| samples, at least one | 14 | 2 | 8 | 8 |
| colours per sample, at least one | 2 | 1 | 3 | 3 |
| first colour + colours, at most 256 | 109 + 2 = 111 | 95 + 1 = 96 | 129 + 3 = 132 | 129 + 3 = 132 |

The model's 65535-show bound keeps the projected sample count within 16 bits. The original saves
a pointer. The list lives in one bank and a sample takes at least six bytes, so the original's
lists are well inside the model's bound. The original uses the high bit of the word preceding
the colours to distinguish a command from a hold. The model uses the shared positive frame
range, including values above the original's 15-bit hold encoding. The screen's palette ends at
`$7E:C1FF`. Content admission checks the destination plus each show's width against 256.

The station setup clears the places at `$8B:C267`, enables the handler at `$C26B` and starts the
navigation light at `$C2A1`. Cut 283 finishes two frames and has the light on its first sample
with two frames left (`R-two-frames`). All places are already free before that cut, so the clear
is established by the bank log. The flight clears and re-enables at `$C771` and `$C775`, then
starts its accent at `$C784`. The caption starts at `$C9A9` and `$C9C1` leave the accent running.
The scene runs before the shared handler at `$A382`. The sprite navigation-light twin
`$8D:E1AC` stays outside this window.

The accent remains present at the last flight cut and at cuts 0 and 1 of `any-zebes-arrival`.
Cut 0 is the first receiving cut. The accent's first absent cut is 60. The start load follows
`$82:805F` into `$80:A07B`, where `$80:A0BE` clears the effects after the room-entry work has
begun. The separate passage path clears the same places at `$82:E4B9`.

Content admission and `RefusedInput` are model boundaries. The model refuses the whole cut as
`Unsupported`, which the flight carries as `Fault::ColourEffect`.

The admitted lists need only fixed destinations and consecutive colours. Pre-instructions
other than RTS, palette-index changes within a sample (`$C5A2..C5CE`), external calls and
changing the handler's enabled state remain outside this round.

## RAM mapping

| Spec quantity | Record fields |
| --- | --- |
| places | slots `0Eh` down to 0 of `1E7D` (ID, 0 when free): place `p` is slot `10h − 2p` |
| a running effect's effect | the ID in `1E7D`, the definition address in bank 8D |
| samples shown | from the instruction pointer `1EBD`: 0 when it equals the list start; else (pointer − first sample's address) / (sample size in bytes), with the first sample at the list start + 4 (after the colour-index instruction) and size 4 + 2 × colours. For the navigation light the samples start at `$C892` and the size is 8 |
| frames left | instruction timer `1ECD` minus 1 |
| palette | the palette buffer `$7E:C000..C1FF`, two bytes per colour |

The scoped replay compares the effect ID, samples shown and frames left for each place.
The observer checked that the colour index `1E8D` is zero before the first sample and equals
the imported destination in bytes from then on. The pre-instruction `1EAD` stays at RTS and the
object timer `1EDD` stays zero for all observed live places. These fields have no separate
comparison in the indexed case. CGRAM equals the buffer on cuts 283 through 2,123, including the
flight seed at 1,004. At the station seed at cut 282 the two differ, so the station-through-flight
reference starts with the WRAM buffer.

## Shared program projection

The importer reads the fixed palette destination and resolves any leading transfer to the
first sample. The two loops target their first sample. Emit one shared show per sample and a
final end or return to the first show. The importer and the model content boundary each check
their own input format. The raw list reader needs to distinguish holds from controls even
though the clean frame range is wider. The owner's frame conversion is the identity for these
shows. Write colours when the shared program hands out a show, and retire the place when the
cursor ends. A held show can remain current during another effect's write to the same colour.

| Recorded place | Admitted cursor | Compared place |
| --- | --- | --- |
| Free ID | Free | Free |
| Live ID, list start, timer 1 | Before first show, hold 1 | effect, shown 0, left 0 |
| Live ID, after sample n, timer h | On show index n − 1, hold h | effect, shown n, left h − 1 |

The repeat count is empty. Refuse a live ID absent from the content, a pointer outside the
sample boundaries or a timer outside the admitted hold. The last sample's pointer can stand
at the terminal instruction while its hold runs. Validate carries before projection, which
omits the repeat count and the index of a cursor standing before a row. Use the existing
comparison fields at the replay boundary so the comparison shape and digest remain meaningful.

## Replay

The record is `chain-any-0011-DF45` in the pinned lean cache, the same row as
[screens-zebes](../screens/screens-zebes.decode.md). The flight's setup request arrives at cut
1,004; cuts
1,005 to 1,013 are lag cuts; the setup's stop and the engine accent's start are at cut 1,014, the
caption brightening's start at 1,110 and the dimming's at 1,334. The last flight cut is 2,123.

- Start from cut 1,004 with the navigation light running in place 1 and the record's palette.
  The reference uses the flight's replacement at 1,014 and its caption starts at 1,110 and
  1,334. Indexed production supplies the requests through the scene.
- Advance once per finished frame: the cut's change in the finished-frame count `05B6`. Cut 283
  holds two; no cut from 1,005 on holds more than one.
- On every cut from 1,005 to 2,123 compare the eight places (ID, samples shown, frames left, as
  mapped above) and all 256 palette colours from the buffer, with no mask.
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

The earlier #1091 observer run agreed with all 36 vectors, 11 recorded and 25 constructed
(7 refusals), and its adjusted vector failed at the reference `places`.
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

## Shared program evidence

For #1178, a separate reference read the four list layouts from the original and compared all
eight places and 256 colours per cut. It also restored the projected cursor and palette from
each prior cut and compared one resumed cut with uninterrupted execution.

| Recorded cuts | Shared program | Hold prior cut | Equal restorations |
| --- | --- | --- | --- |
| Flight, 1,005 to 2,123 | 1,119 of 1,119 | 9 | 1,119 |
| Station setup through flight, 283 to 2,123 | 1,841 of 1,841 | 36 | 1,841 |

The 43 current cut vectors agree, including all 36 prior results and the 11 recorded
edges. The ten program admission cases and four direct cursor cases also agree. The cut
vectors keep the existing fixture syntax. The shared program tests cover construction,
content reading and direct cursor admission. The two look cases use invented
colour substitutions in otherwise identical programs.

Lengthening each show's hold by one first differs at cut 1,014 in place 1's hold. Removing
the flight's replacement first differs at cut 1,014 in place 1's effect. Advancing on a lag
cut first differs at cut 1,005 in place 1's cursor. Rewriting a held show fails
C-max-show-counts. These are reference-model faults. The production checks exercise replacement,
lag, content identity and the holds at the station and flight boundaries.

## The engine's wiring

The [station](../../../../crates/game/src/production/played/explosion.rs) and
[flight](../../../../crates/game/src/production/played/zebes.rs) already call
`effects::palette::play_cut` with their carried places and palette. Station setup sends a stop
and a start. Flight setup sends `ReplaceActive`. The caption requests start in free places.

The [importer](../../../../crates/import/src/zebes.rs) recognizes holds from 1 through 32,767.
A high bit introduces a command. It checks the ending and jump destination before
building the shared program. The
[record reader](../../../../crates/verify/src/replay/colour_effects.rs)
gets the sample count and hold directly from a recorded place. Only a seed converts that
evidence to a cursor. The comparison projects the played cursor to the prior fields.

The station and flight now store the effect reference and program cursor in each occupied
place. Both stored state and the content identity input have changed. Start from a fresh seed
for this format. Earlier checkpoints have no compatibility reader. The
[checkpoint witness](../../../../crates/verify/src/replay/played/explosion/tests.rs) round-trips the
last legal light hold in each scene, rejects an overlong hold on admission, and rejects
a changed colour on restore. The indexed runs resume play from the tested build's checkpoints.
Loading external looks belongs to the runtime content work.
