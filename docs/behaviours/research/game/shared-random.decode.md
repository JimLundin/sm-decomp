# Shared random sequence decode and harness

Companion to the [shared random sequence](../../game/shared-random.md). Keep this note
outside confined exports.

## Sources and ownership

| Entry | Shared sequence evidence |
| --- | --- |
| PowerOnRandomReset | [Bank 80](https://patrickjohnston.org/bank/80#f8482) `$80:8515 to 853A` enables NMI, clears the audio ports, and waits from `$80:8523`. `$80:8534 to 8537` assigns `$0061` to `$7E:05E5` when the wait ends. The mapping check and file inspection then run at `$80:855F` and `$80:8564`. [Bank 82](https://patrickjohnston.org/bank/82#f893D) `$82:894F` enters the shared draw on the first main pass before the dispatch at `$82:896B`. |
| AdvanceRandom | $80:8111 reads and replaces the current sequence number. The ordinary gameplay dispatch at $82:894F and the draw sites at $A0:B8F7 and $A6:B324 enter that same update on the same word. These sites establish that completed draws share one sequence. |

The arithmetic inside the draw comes from the sequence update. The observations at its callers establish sharing across callers. A consumer reading the current number does not perform another draw.

[Bank 80](https://patrickjohnston.org/bank/80#f8111) at $80:8111–8145 reads
both halves of the shared sequence at $7E:05E5–05E6. It obtains a complete
first product and the low byte of the second product. The first product's
high byte participates in the high-byte addition. That addition starts
with carry set and its carry-out contributes one to the final word
addition. The final word addition wraps independently. Comparing the
intermediate wide value before truncation gives the same carry; reducing
the whole product modulo 65536 first can lose it.

The earlier [Ridley decode](../boss/boss-ceres-ridley.decode.md#inputs) used
the shorthand five times the previous number plus 273. The bank log
identifies the extra unit when the high-byte addition carries. The
simplified formula fails C-carried-overflow and C-high-product-overflow.
The current evidence concerns the ordinary Ceres prelude. It preserves the
earlier note's observed door timing and does not repeat the escape census.

[Gameplay dispatcher](https://patrickjohnston.org/bank/82#894F) calls the
advance before main gameplay. [Bank A0](https://patrickjohnston.org/bank/A0#B8F7)
and [bank A6](https://patrickjohnston.org/bank/A6#B324) have independent
call sites entering the same advance. They change the same $7E:05E5 word.
Ridley's door logic's read of that word is a consumer rather than an
additional demonstrated draw in the escape census. These uses establish
a shared sequence in the original. They do not establish the order or
count of draws across all production consumers.

## RAM mapping

| Quantity | Source | Comparison |
| --- | --- | --- |
| current number | $7E:05E5 before the actual opportunity | Compare the full little-endian word. |
| resulting number | $7E:05E5 at the completed advance | Compare the full word with no mask. Subsequent reads observe this value until the next draw. |

## Harness contract

Use the pinned lsnes row chain-any-0003-DFD7, two consecutive requested
native returns from postRTI9232, and the separate held-input control.
R-first samples the original advance from postRTI9232 to postRTI9233.
R-adjacent samples postRTI9233 to postRTI9234. The second input equals the
actual first terminal value both at the cut and when the next producer
reads it. The matched terminal numbers also persist to their requested
cuts in both trials. The reference matches two of two samples versus zero
for frozen state. It agrees with all eleven vectors and with an independent
byte-step projection for all 65,536 initial values. Planted loss of either
carry, saturation and recycling the final carry fail their named vectors.
Using the first starting value again fails the adjacent result.

The current timed service lasts 614 intrinsic master ticks in both
intervals. The actual timing owner writes two operand pairs and exposes
the first product's low and high samples and the second product's low
sample. It owns the physical samples throughout pauses or native
interruptions. The semantic state commits only after the actual operation.
Compare completed live device results and the sequence, and never supply
captured products or the terminal number as production input. The first
and adjacent intervals use the same exposure profile. Production proof of
a wrong-product rejection, split budgets, suspend and restore, and the
next cross-domain consumer remains an integration obligation.


## Work-start draws in passage contents

The main work loop calls the shared advance at `$82:894F` before it dispatches the game
state. The passage into Ridley's room (`chain-any-0005-E06B`) changes the number once
at each of cuts 140, 147, 148 and 178, each the first cut after a work start. The number
holds at the other 43 cuts from 140 through 186. In particular the requested cuts 146 and
177 still belong to work that started on an earlier interrupted cut. The room's load
draw is the first of the four. The three later starts feed the population's number.
Compare the complete number with the shared formula, and supply the work start as
borrowed timing on interrupted cuts. For vents, the room loader's decode notes compare
the number through the end of the contents and the waits from the families' own draws.

## Power-on reset and title continuation

The pinned lsnes row in `scenarios/locks/lsnes.toml` starts at power-on with no
seed record. It admits the movie pads and observes RAM. A second native capture
with instruction watches agrees with the installed cache on the selected fields.
All cut numbers name the end of an interval. In a native control, holding no
buttons through the first title turn left the reset and its first two draws
at the same cuts and numbers. It changed the visible skip progression later.

| Vector or control | Row cuts | Observation |
| --- | --- | --- |
| Native wait preceding the initialization | `any-power-on:253..261` | The upload's final packet is in 253, an overrun. The finished count is cleared at 256; the random word is still 0 throughout. The post-enable wait begins in interval 258. It waits out that display frame and three more, through the cut at 261. |
| R-power-on-reset | `any-power-on:261→262` | Consecutive overruns with count 0, screen blank, game state 0. The wait clears, the reset writes the full word once, and the cartridge mapping check is under way by the return at 262. Number 0 → 97. |
| R-power-on-checks | `any-power-on:262..270` | Checkpoints 262 to 267 are the cartridge diagnostic; the file inspection is in progress by 268 and through 270. All nine cuts hold 97, count 0 and game state 0. |
| R-power-on-first-draw | `any-power-on:270→271` | Main-loop entry and one completed draw precede first title dispatch. Number 97 → 758; count 0 → 1; game state 0 → 1. |
| R-power-on-title-load-draw | `any-power-on:271→272` | The next draw finishes as title loading starts; the work has not finished at this cut. Number 758 → 4063 and count stays 1. |
| R-power-on-title-load-completes | `any-power-on:273..308` | Number 4063 holds until 307. Cut 308 finishes two work frames and contains one draw, 4063 → 20588. |
| R-power-on-title-following-draw | `any-power-on:308→309` | One draw, 20588 → 37677. |

The reset vector projects only the number immediately before and after
the native write. The wait vector reads the same number before and after
the cartridge checks, with neither initialization nor a draw admitted.
Continue the same numeric sequence through the recorded advances and
constructed restored sequence. The boot's release supplies the first
production initialization opportunity. The earlier write is the
[retained timing gap](shared-random.gaps.md#g1-the-native-reset-precedes-its-first-production-read).

Compare the complete little-endian word at `$7E:05E5` against played
`front-end.random` at 271, 308, 309 and following requested returns.
The native advance in unfinished 272 is visible in raw records 272 to 307.
The opening frame owner carries 758 through those cuts, which the semantic
comparison excludes, and commits two numeric advances at 308 from its two
finished work opportunities, 758 → 4063 → 20588. This matches the native
terminal word even though just one native draw occurs within interval 308.
The next requested cut commits one advance and matches 37677. The movie's
timing schedule supplies work opportunities. A separate cache reader
supplies expected values. T1 owns the timing of the in-progress native draw.

For the production witness, start from power-on, compare the first title draw
and continue from the engine's carried sequence. Restore a boot cut before the
hand-on, a released cut and an interrupted title-load cut. A wrong seed or a
draw added at release must first differ at 271 on `front-end.random`. Remove
the settled-random loan from the played provider declaration and from the
movie's dependency ledger. Continue to use the native word only for comparison,
and keep all previously reviewed opening and downstream witnesses.
