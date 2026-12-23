# Shared random sequence

Mechanisms: types::bounded

Power-on sets the shared sequence. Each completed draw advances it and
returns the new number. [Vectors](../../../scenarios/vectors/shared-random.toml).

**Evidence limit.** The first observed use is at boot release. The exact moment of the
reset before that release is unproved.

## Header

**Scope.** The power-on reset and numeric advance of the game's shared random sequence,
including consecutive ordinary gameplay draws in Ceres and the work-start draws
between a passage's load and population placement. The title and each later caller
carry the sequence forward from the preceding draw.

**Owner.** The `shared_random` crate owns `RandomNumber` and `RandomSequence`.

**Reads.** The caller admits initialization, or supplies a carried
`shared_random::RandomSequence` and admits a draw. Room, boss and enemy consumers
use the same sequence through their respective integrations.

**Leaves to others.** The opening frame owner admits initialization at
[boot's release](../screens/screens-boot.md#settling) and owns when ordinary opening work
starts and its draws complete. [Flow](modes.md#titleafterboot) gives the first
work on release to the title. Outside opening, the frame owner places each
consumer's request. The physical timing owner supplies ordered requests, samples,
resumption and completion. Consumers own how a draw affects their behaviour.

## Memory and boundary

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| number | whole sequence value, 0..65535, `RandomNumber` | PowerOnRandomReset, AdvanceRandom, next consumer |
| drawn number | whole sequence value, 0..65535, `RandomNumber` | current consumer |

The current number is the complete sequence state. Every value can start
or restore a sequence, including zero. Read and restore the current
number exactly. The drawn number equals the newly advanced state. Reading
the current number without a draw leaves the sequence unchanged.

Let `lo` and `hi` be the low and high base-256 digits of the current number.
Here `div` is whole-number division and `mod` is the nonnegative remainder.

## Rules

### PowerOnRandomReset

- kind: mechanic
- summary: a power-on initialization starts the shared sequence at a fixed number.
- params: none
- switch: fixed
- Power-on initialization is admitted → start the existing
  `shared_random::RandomSequence` at `shared_random::RandomNumber(97)`
  [R-power-on-reset, C-power-on-replaces-prior].
- checked: oracle (R-power-on-reset) and constructed replacement.

### AdvanceRandom

- kind: mechanic
- summary: a completed draw advances and returns the shared random number.
- params: none
- switch: fixed
- Draw → let `biased = 5 * lo + 256 * ((5 * hi mod 256) + 1)`. Set the
  current number to `(biased + 17 + (biased div 65536)) mod 65536` and
  return that value [R-first, R-adjacent, C-zero, C-carry-low-product,
  C-before-final-wrap, C-final-wrap, C-before-carried-overflow,
  C-carried-overflow, C-high-product-overflow, C-max, C-restored, R-power-on-first-draw,
  R-power-on-title-load-draw, R-power-on-title-load-completes,
  R-power-on-title-following-draw, C-power-on-restored].
- checked: oracle (R-first, R-adjacent and opening draw continuations), with constructed
  initial states, boundaries and a restored continuation.

### PassageWorkStarts

- kind: mechanic.
- summary: a passage's room work opens with one shared draw.
- params: none.
- switch: none.
- [RoomClock](room-work.md#roomclock) admits new room work for the passage
  (`session::modes::WorkStart` is `Began`) → take one shared draw before the
  room and actors read the number [R-passage-start].
- RoomClock admits a continuation → keep the number through the opening.
  Admitted consumers can then draw [R-passage-continues].
- The passage's room opening follows RoomClock's work permission. The
  platform supplies its physical timing, including waits before or after
  the opening draw (T1).
- checked: oracle (the passage into Ridley's room and the placement numbers on the
  seventeen cached passages); constructed.

## Order that matters

The opening frame owner initializes the sequence as boot releases, before the
first ordinary draw on that opportunity [R-power-on-reset, R-power-on-first-draw].
A checkpoint restored before release still initializes on release. A checkpoint
restored after release resumes with its carried sequence [C-power-on-restored].
With neither initialization nor a draw, a carried number holds [R-power-on-checks].
Each later draw uses the current sequence [R-power-on-title-load-draw,
R-power-on-title-load-completes, R-power-on-title-following-draw].

The result becomes available when a draw completes. The next opportunity uses it,
including after a restore. Multiple consumers draw from the same state in the order
their caller establishes. A current-number read observes the most recent completed draw
and leaves the state intact.

## Source references

- [src/lib.rs](../../../crates/clean/shared_random/src/lib.rs)
  - `PowerOnRandomReset` (`POWER_ON_NUMBER`, `power_on_random_reset`)
  - `AdvanceRandom` (`DIGIT_BASE`, `RandomNumber`, `RandomSequence`, `advance_random`)
