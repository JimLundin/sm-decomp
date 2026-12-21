# Room population opportunities

[Example vectors](../../../scenarios/vectors/population-schedule.toml)

## Header

Area crate: `play`.

Mechanisms: none

## Entries

### RunningPopulation

- kind: timing
- summary: the admitted population gives movement its contact and blocking.
- switch: none
- When ordinary population and movement are admitted, offer the population
  once before offering movement. Movement receives the winning contact and
  blocking at the start of the cut [C-running-population-and-player].
- An admitted population still takes its turn while the player is held.
  A held population supplies no contact, blocking or candidate, and movement
  can still run [C-running-player-held, C-running-pad-player-held,
  C-running-population-held, C-running-both-held]. An admitted population
  can return a candidate without contact or blocking
  [C-running-quiet-population].
- A population refusal ends the cut before movement. A player refusal drops
  the returned population candidate and its staged owner output
  [C-running-population-refuses, C-running-player-refuses].
- checked: constructed. The ordinary contact and held-player replay
  witnesses check the production seam.

### PassagePopulation

- kind: timing
- summary: the room can offer the population on either side of door export.
- switch: none
- In brightening, a fresh `session::modes::WorkStart` offers the population
  before the door export. The export receives the resulting owner inputs.
  The fade has its own `rooms::doors::PassageWork` opportunity. A
  continuation in brightening holds the population even when its export
  reports `rooms::doors::Activity::Enemies`
  [C-brightening-population, C-brightening-fade-held,
  C-brightening-continuation].
- In other passage phases, export first. If its accepted report grants
  `Activity::Enemies`, offer the population once using the exported
  owner inputs. Otherwise hold the population
  [C-passage-after-export, C-passage-population-held].
- An early population refusal returns before export. A later population
  refusal drops the export candidate and staged owner outputs. If the
  export refuses after an early population succeeds, drop that population
  candidate and staged outputs with the export
  [C-passage-early-refusal, C-passage-late-refusal,
  C-passage-export-refuses].
- checked: constructed. The brightening and after-door replay witnesses
  check the production seam.

### Population turn exchange

Play sends the scheduled opportunity and the carried gameplay view through
the same receiving port at all three positions. The view supplies the
player's start `types::Position` and whether the owner can resolve player
contact geometry. The ordinary opportunity has the player present in
the room. A locked elevator can hold movement and withhold its contact
geometry while still offering the population. An entrance pad can hold
movement with contact geometry available. Passage presence is distinct
from both and has no player contact geometry. The owner resolves its
content and receives the start-of-cut state it owns. The reply holds a
population candidate, the winning `types::Hit` and its
`types::WholeEnergy` worth, frame-start `types::Hitbox` blocking and a
deferred owner payload. The population chooses its actors, their order,
and their contributions.

The ordinary and passage schedules take local owner inputs by value.
Actor work updates those local inputs. Passage export reads the local
palette after an early actor offer. Its exported palette feeds the late
offer. The random sequence carries across export. Each cut has at most
one population offer. A refusal identifies the actor, player or export
operation and returns no candidate tuple or owner payload. On success
the caller receives the candidates and the local inputs. A later
installation or publication fault keeps its current owner and behavior.

Camera and early mini-map consume the player's receipt at their current
opportunities. Deferred output reaches its owner at the opportunity that
reads it. [RoomSoundWork](shot-audio-order.md#roomsoundwork) places early actor
offers before the player's motion results and preserves the sound of a late
actor picture at that picture. Turning the shaft picture writer off still
leaves the admitted logical actor draw opportunity in place.
