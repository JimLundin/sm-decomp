# Actor turns while the new room brightens

[Example vectors](../../../scenarios/vectors/brightening-order.toml)

## Header

Area crate: `play`. This is a room gameplay schedule.

Mechanisms: none

This entry covers the order of the actor turn and the fade step while the
new room brightens on the Ceres passages. [World doors](../world/world-doors.md)
`TheFades`, `WhatRuns` and `FinishedFrames` own the fade phase, its
participation rules and finishing report. [Ridley](../boss/boss-ceres-ridley.md)
`FadeStepsTaken` owns the way an actor reads the shade. The
[shared random sequence](shared-random.md) owns draws when work starts.
The schedule does not choose when work starts or when the picture becomes
visible. It receives the admitted new-work opportunity
`session::modes::WorkStart` and the admitted work for the fade
`rooms::doors::PassageWork`. The remainder of passage, room placement,
the visits within a population and picture publication stay with their owners.

| Quantity | Unit and domain type | Read by |
| --- | --- | --- |
| admitted new work | one `session::modes::WorkStart` | actor turn |
| admitted fade progress | one `rooms::doors::PassageWork` | world doors |
| actor turn | one opportunity while the new room brightens | room actors |

## Entries

### BrighteningActorTurn

- kind: timing
- summary: the actors take their turn under the shade at the start of each new brightening work frame.
- switch: none
- New brightening work → the actors have one turn under the carried shade.
  This includes the room at the escape shaft
  [R-ordinary-interrupted, R-ordinary-boss-door, R-shaft-interrupted].
- Continuing brightening work → there is no second actor turn on that
  work. The fade can take its admitted step or keep the current shade
  [R-ordinary-interrupted, R-ordinary-boss-door, R-shaft-interrupted].
- checked: oracle (R-ordinary-interrupted, R-ordinary-boss-door, R-shaft-interrupted,
  R-ordinary-same-cut, R-boss-door-same-cut, R-shaft-same-cut);
  constructed (C-start-and-step, C-continuation-keeps-shade,
  C-start-holds-shade, C-continuation-steps-fade).

## Order that matters

If the actors take a turn and the fade steps in the same cut, the actors
read the shade the previous cut left. The fade applies its step after the
actor turn, as in `FadeStepsTaken`
[R-ordinary-same-cut, R-boss-door-same-cut, R-shaft-same-cut, C-start-and-step].
A picture acknowledgment by itself grants no new actor turn.

## Source references

- [Play's admitted brightening turns](../../../crates/clean/play/src/brightening.rs)
  supply the pre-fade actor opportunity. The room doors still receive their
  own typed work input to produce the fade and finishing report.
