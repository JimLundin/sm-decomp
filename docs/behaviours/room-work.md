# Room work and its clock

## Header

Area crate: `play`.

Mechanisms: none

An admitted room opportunity uses the carried arrival preparation fact, the
`rooms::doors::Doors` and the supplied work timing select and bound the turn.
Room and passage share the opening draw and completion accounting. Arrival
and scene clocks keep their existing opportunities.

| Exchange | Owner and type |
| --- | --- |
| Arrival preparation | add `play::RoomPreparation` with `Preparing` and `Ready` |
| Carried passage phase | Rooms' `rooms::doors::Doors` |
| Work begins or continues | `session::modes::WorkStart` |
| Shared draw state | `shared_random::RandomSequence`, with an optional explicitly supplied starting sequence of the same type |
| Work finishes | Rooms' `rooms::doors::Finishing` |
| HUD count | `hud::FrameCount`, eight-bit wrapping |
| Run's finished count | sixteen-bit wrapping, carried across room changes |
| Resulting counts | add `play::RoomCounts`, carrying `hud::FrameCount` and the total finished count |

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
- An ordinary or passage opportunity starts new work → take one opening
  draw before gameplay consumes the sequence [R-return-opening, R-hall-bursts,
  R-shaft-bursts, C-ordinary-start]. Start from the explicitly admitted
  sequence when supplied, or the carried sequence.
- A continuation supplies the same sequence to its consumers without an
  opening draw [C-passage-continues]. An admitted consumer can still request
  its own draw. The resulting sequence carries the outcome of any such draw.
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
turns. Play's clock functions return the chosen opening sequence and the
resulting counts. Production installs the resulting counts and final sequence
at the existing call points. Continuous room advance retains its existing
mutations, refused operations and physical publication. This schedule
grants no new whole-room rollback. The separate selected Production
entry keeps its existing candidate transaction.

### SelectedSystems

- kind: mechanic
- summary: the selected producers run once and a failed visit stops the remaining visits.
- switch: none
- On a selected production advance, Play visits available selected Movement,
  Appearance, Camera, Progress, Audio and Projectiles in that sequence. Each
  admitted owner has one opportunity. The current scoped adapter's Audio
  opportunity includes touchdown publication when the input is a selected
  touchdown. Its Movement result is available first [R-touchdown-input,
  C-selected-touchdown].
- The selected Scene opportunity, if any, follows the selected room-system
  visits. Flow owns that Scene opportunity. Production carries the chosen
  owners and their inputs. The scope does not prescribe relative native order
  of independently imported observations [C-selected-all, C-selected-scene].
- An owner not selected is skipped. A refusal stops the remaining visits
  [C-selected-subset, C-selected-refuses]. The existing transaction installs
  owner State only after all selected operations succeed.
- A Scene-only selected advance visits the scene once and visits no scoped
  room owner. A stopped Flow mode independently leaves its continuous Play
  state unstepped.
- checked: oracle (R-touchdown-input); constructed (C-selected-touchdown,
  C-selected-all, C-selected-scene, C-selected-subset, C-selected-refuses).

The platform keeps its current checkpoint selection and validates the selected scope and the existing grouped Movement and Audio
admission before dispatch. Each owner keeps its existing borrowed input check.
It binds each selected room owner's existing dispatch token to the matching
named `Option<Turn>` field of `play::SelectedSystems<Turn>`. Play yields those
tokens in order. Flow owns `flow::SelectedFrame<Turn>`, which takes the Play
selection and one optional Scene token, and visits the Play sequence followed
by that Scene. Each visit receives the existing adapter and yields its
existing error. The platform needs no second schedule or error remapping.
