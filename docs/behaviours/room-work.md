# Room work and its clock

## Header

Area crate: `play`.

Mechanisms: none

Flow admits the selected room opportunity. Arrival preparation, a carried
`rooms::doors::Doors` and the supplied work timing select and bound the turn.
Room and passage share the opening draw and completion accounting. Arrival
and scene clocks keep their existing opportunities.

| Exchange | Owner and type |
| --- | --- |
| Carried passage phase | Rooms' `rooms::doors::Doors` |
| Work begins or continues | `session::modes::WorkStart` |
| Shared draw state | `shared_random::RandomSequence` |
| Work finishes | Rooms' `rooms::doors::Finishing` |
| HUD count | `hud::FrameCount`, eight-bit wrapping |
| Run's finished count | sixteen-bit wrapping, carried across room changes |

## Entries

### RoomWork

- kind: mechanic
- summary: choose the preparation, passage or ordinary room turn.
- switch: none
- Arrival preparing → visit Preparation once [R-arrival-prepares, C-preparation-crossing].
- Otherwise, carried doorway crossing → visit Passage once [R-return-crossing].
- Otherwise → visit ordinary Play once [R-magnet-stairs-play].
- Return the selected turn's result or refusal. Flow's stopped modes do
  not admit a room turn. A held player inside admitted Play continues
  to use the player's existing rule.
- checked: oracle (R-arrival-prepares, R-return-crossing, R-magnet-stairs-play);
  constructed (C-preparation-crossing).

### RoomClock

- kind: timing
- summary: room work starts the shared draw, and its completion advances the counts.
- switch: none
- An ordinary or passage opportunity starts new work → take one opening
  draw before gameplay consumes the sequence [R-return-opening, R-hall-bursts,
  R-shaft-bursts, C-ordinary-start]. Start from the explicitly admitted
  sequence when supplied, or the carried sequence.
- A continuation supplies the same sequence to its consumers without an
  opening draw [C-passage-continues]. An admitted consumer can still request
  its own draw.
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
  C-overrun).

## Order that matters

The opening draw happens first within the selected ordinary or passage
turn. The final shared sequence includes draws from those owners. Counts
update from the final Rooms report after that work. A continuation
can later finish a frame without another opening draw. The existing
checkpoint carries the HUD count, total count and shared sequence across
turns. Publication and rollback belong to the selected production caller.

### SelectedSystems

- kind: mechanic
- summary: the selected producers run once and a failed visit stops the remaining visits.
- switch: none
- On a selected production advance, Play visits available selected Movement,
  Appearance, Camera, Progress, Audio and Projectiles in that sequence. Each
  admitted owner has one opportunity. The current scoped adapter's Audio
  opportunity includes touchdown publication when the input is a selected
  touchdown. Its Movement result is available first [R-selected-touchdown].
- The selected Scene opportunity, if any, follows the selected room-system
  visits. Flow owns that Scene opportunity. Production carries the chosen
  owners and their inputs. The scope does not prescribe relative native order
  of independently imported observations [C-selected-all, C-selected-scene].
- An owner not selected is skipped. A refusal stops the remaining visits
  [C-selected-subset, C-selected-refuses]. The existing transaction installs
  owner State only after all selected operations succeed.
- A stopped mode that schedules no Play opportunity visits no room owner.
  Scene execution can continue without admitting room gameplay.
- checked: oracle (R-selected-touchdown); constructed (C-selected-all,
  C-selected-scene, C-selected-subset, C-selected-refuses).
