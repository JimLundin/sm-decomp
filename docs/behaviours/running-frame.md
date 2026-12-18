# The ordinary running frame

## Header

Area crate: `play`. MODEL decision 47 assigns the gameplay order to this crate.

Mechanisms: none

This entry covers admitted free running with a plain figure. The room's held
player, the entrance pad and the escape elevator are outside this entry.
Admission and installation of the candidate remain with game. This replaces
the game's choice of samples linking the ordinary player turn to camera
following and the early mini-map in the continuous played room.
The passage history entry separately covers the opportunity to write jump
history while movement is held. Doors supply passage phase and activity.

The player turn takes `player::PlayerFrame` and gives
`player::PlayerReport`. Camera receives `camera::Frame` with
`camera::Samus` from the completed movement. The optional map receives the
position for `hud::MiniMapInputs`. [Movement](samus-movement.md),
[Appearance](samus-appearance.md), [Camera](world-camera.md) and
[HUD](interface-hud.md) own the rules for their inputs and results.

| Quantity | Unit and domain type | Read by |
| --- | --- | --- |
| playing figure | one `player::appearance::Figure`, as the previous frame left it | player turn |
| early position | one `types::Position` after moves, in pixels and fractions | mini-map, in whole pixels |
| completed motion | one `player::movement::Outcome` and resulting `player::movement::Samus` | Appearance and Camera |
| candidate generation | one admitted player turn, with one resulting Appearance state | frame continuation |

## Entries

### RunningFrame

- kind: mechanic
- summary: the camera and mini-map each read her from the point in motion that they show.
- switch: none
- Free running → the player uses the carried figure and its live clip cues
  for movement. Appearance uses that figure and the movement's events, dash,
  descent, vertical speed and newly selected figure. The running turn
  reaches the live Appearance state once. Camera receives the completed
  player position and motion [R-running, R-running-release, C-moving-and-turning].
- Early mini-map present → supply her position after moves, before any
  displacement from aiming or fitting the new figure. Camera still receives
  completed motion [R-map-distinct, R-map-equal, C-moving-and-turning].
- Early mini-map absent → there is no early map sample. The player and
  camera still take their turns [C-moving-without-map].
- Player candidate refused → return the player's refusal. There is no new
  sample for camera or the mini-map and no candidate to install
  [C-player-candidate-refused].
- checked: oracle (R-running, R-running-release, R-map-distinct, R-map-equal);
  constructed (C-moving-and-turning, C-moving-without-map, C-player-candidate-refused).

### PassageJumpHistory

- kind: timing
- summary: a passage can sample the jump button while movement and pose choice hold.
- switch: none
- A cut that starts fresh work while the new room brightens → offer one
  history-writing visit, including when fade progress and picture publication are
  held [R-brightening-start, R-brightening-release, C-brightening-start].
- A continuation in brightening → offer no new visit, including when a pending
  picture publishes or the fade advances [R-brightening-continuation, C-brightening-hold].
- A passage in another phase → offer the visit when its room activity includes
  `rooms::doors::Activity::Drawn`. Otherwise hold the history
  [R-darkening-draw, R-last-darkening-hold, C-other-draw, C-other-hold].
- The visit supplies the sampled jump to [Jumping](samus-movement.md#jumping).
  Movement and pose choice stay with their existing owners. The schedule uses the
  phase the cut starts in, `session::modes::WorkStart` and the room's draw activity.
  The sprite encoder's result has no role in the visit.
- checked: oracle and constructed.

## Order that matters

The carried player's result supplies both samples after the player turn
returns. Appearance advances within that turn. The early position survives
subsequent player displacement and can be supplied at the HUD's existing
opportunity. Camera reads the completed position in the same admitted
frame. The two consumers have no dependency on each other's result.

The refusal rule applies at candidate generation. If a later room operation
or picture publication fails, the owner of that operation keeps its existing
fault and installation rules. The entry leaves HUD inputs other than the
early position, frame completion and picture staging and publication to
their owners.

## Source references

- [play's running frame](../../crates/clean/play/src/running_frame.rs)
  holds the player turn and the two samples in `RunningFrame::run`.
