# Room work and its clock

[Example vectors](../../../scenarios/vectors/room-work.toml)

## Header

Area crate: `play`.

Mechanisms: none

On an admitted room opportunity, arrival preparation, the carried doorway phase
and the supplied work timing select and bound the turn.
[RoomSoundWork](shot-audio-order.md#roomsoundwork) orders sound offers within that turn.
Room and passage share the opening draw and completion accounting. Arrival
and scene clocks keep their existing opportunities.

| Exchange | Owner and type |
| --- | --- |
| Arrival preparation | `play::RoomPreparation` with `Preparing` and `Ready` |
| Carried passage phase | Rooms' `rooms::doors::Doors` |
| Work begins or continues | the platform's `session::modes::WorkStart` (T1) |
| Passage screen publication | `rooms::doors::PassagePublication`; the passage's counted finish follows [FinishedFrames](../world/world-doors.md#finishedframes) |
| Shared draw state | `shared_random::RandomSequence`, with an optional explicitly supplied starting sequence of the same type |
| Work finishes | Rooms' `rooms::doors::Finishing` |
| HUD count | `hud::FrameCount`, eight-bit wrapping |
| Run's finished count | sixteen-bit wrapping, carried across room changes |
| Resulting counts | `play::RoomCounts`, carrying `hud::FrameCount` and the total finished count |

## Entries

### RoomWork

- kind: mechanic
- summary: choose the preparation, passage or ordinary room turn.
- switch: none
- Arrival preparing → visit Preparation once [R-arrival-prepares, C-preparation-crossing].
- Otherwise, carried doorway crossing → visit Passage once [R-return-crossing].
- Otherwise → visit ordinary Play once [R-magnet-stairs-play].
- Execute only that turn through a `play::RoomWork` receiver port and
  return its result or refusal. Game translates its current arrival
  preparation fact at the port. A stopped Flow mode sends no room turn.
  A held player inside admitted Play continues to use the player's rule.
- checked: oracle (R-arrival-prepares, R-return-crossing, R-magnet-stairs-play);
  constructed (C-preparation-crossing).

### RoomClock

- kind: timing
- summary: room work starts the shared draw, and its completion advances the counts.
- switch: none
- An ordinary or passage opportunity `Began` → take one opening draw before
  gameplay consumes the sequence. Start from the explicitly supplied sequence when
  admitted, or the carried sequence [R-return-opening, R-hall-bursts, R-shaft-bursts,
  C-ordinary-start, C-opening-from-supplied, C-passage-opening-held,
  C-passage-service-returns].
- An opportunity `Continues` → carry its opening number to the consumers
  [C-passage-continues, C-continuing-from-carried]. An admitted consumer's own
  draw still advances the resulting sequence.
- The platform admits a continuation while preliminary service is held or
  while the slide's internal wait publishes → the opening number holds.
  The passage's separate finishing report determines which counts advance
  [C-passage-service-held, C-passage-slide-publishes].
- Rooms reports a finish → advance the total finished count modulo 65,536.
  Advance the HUD count modulo 256 on `Finished`. On `Restarts`, the new HUD count
  is 1 [R-return-publish, C-forced-restart, C-finished-wrap].
- Rooms reports an overrun → keep both counts. The room's update may
  already have prepared its next picture. The shaft's ordinary
  held-publication condition is resolved by Rooms before applying the count
  rule [R-return-ready, R-shaft-suspended, C-overrun].
- checked: oracle (R-return-opening, R-return-ready, R-return-publish,
  R-hall-bursts, R-shaft-bursts, R-shaft-suspended); constructed
  (C-ordinary-start, C-passage-continues, C-forced-restart, C-finished-wrap,
  C-overrun, C-opening-from-supplied, C-continuing-from-carried,
  C-passage-opening-held, C-passage-service-held, C-passage-service-returns,
  C-passage-slide-publishes).

## Order that matters

The opening draw happens first within the selected ordinary or passage
turn. The population projection additionally requires the carried sequence
from the passage load to placement under
[RoomLoadPlacesActors](../world/world-room-loader.md#roomloadplacesactors).
The final shared sequence includes draws from those owners. Counts
update from the final Rooms report after that work. A continuation
can later finish a frame without another opening draw. The existing
checkpoint carries the HUD count, total count and shared sequence across
turns. Play's clock functions return the chosen opening sequence and the
resulting counts. Production installs the resulting counts and final sequence
at the existing call points. Continuous room advance retains its existing
mutations, refused operations and physical publication. This schedule
grants no new whole-room rollback. The separate selected Production
entry keeps its existing candidate transaction.
