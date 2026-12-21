# Actor turns after the passage report

[Example vectors](../../../scenarios/vectors/post-door-actors.toml)

## Header

Area crate: `play`. This is a passage schedule.

Mechanisms: none

[World doors](../world/world-doors.md) owns `WhatRuns` and `FinishedFrames`.
The passage's phase before its turn comes from `rooms::doors::Doors`.
The door exports the changed scene and a `rooms::doors::Report`. Its
`Activity::Enemies` grants the actor opportunity for passages outside
brightening. The [brightening schedule](brightening-order.md) owns that
phase's actor opportunity. [The actors' shade read](../boss/boss-ceres-ridley.md)
owns how occupants respond to the changed light.

This entry covers admission to an actor turn. The population's members,
individual visitation, completion and picture publication stay with
their existing owners.

## Entries

### ActorsAfterDoorReport

- kind: timing
- summary: while a room goes dark, its occupants take their admitted turn under the door's new shade.
- switch: none
- Outside brightening, the door report admits actors → take one actor
  opportunity after the door's turn. During a ready darkening turn they
  receive the shade the door just prepared, including when the picture
  remains held [R-return-ready-held, R-ordinary-darkening, C-report-admits].
- Outside brightening, the door report holds actors → there is no actor
  opportunity. A later picture acknowledgment or the last darkening
  step can leave the population held [R-return-ready-held,
  R-ordinary-darkening, R-darkening-ends, C-report-holds].
- The cut began in brightening → the after-door route is held, even if
  the door's report admits actors. Only the brightening schedule can
  supply the actor opportunity [C-brightening-report].
- checked: oracle (R-return-ready-held, R-ordinary-darkening, R-darkening-ends);
  constructed (C-report-admits, C-report-holds, C-brightening-report).

## Order that matters

For the after-door route, the door's turn prepares the scene before the
actors read it. The resulting picture acknowledgment and the work start
do not grant an extra visit. Keep the carried phase from before the door
turn when selecting between brightening and after-door work.

## Source references

- [Play's after-door admission](../../../crates/clean/play/src/after_door.rs)
  uses the phase before the door's turn and the report from that turn.
