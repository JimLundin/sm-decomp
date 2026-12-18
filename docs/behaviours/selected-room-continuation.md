# Selected room continuation

## Header

Area crate: `play`.

Mechanisms: none

Flow supplies the selected room opportunity. This entry replaces
semantic sequencing in the ordinary and passage turns in
`crates/game/src/production/played.rs`. Population, player, late reach,
doors, Sound and passage load retain their existing rules. The
consuming receivers read the types below. Game holds the display sinks,
content-dependent presentation checks, and candidate installation.

### OrdinaryRoomContinuation

- kind: mechanic
- summary: the room reads one ordinary player's early and completed samples before late reactions.
- switch: none
- After `play::RunningCut`, apply the ordinary pad once to the
  `player::movement::Samus` candidate. An admitted player's completed
  `camera::Samus` remains the camera subject. A held player supplies
  the post-pad subject. Camera follows once [R-camera, C-ordinary].
- The body sample reads the completed `camera::Camera` and the earlier
  `player::PlayerReport`. The HUD receives the early `types::Position`,
  post-pad `player::pose::Pose` and accepted `types::WholeEnergy`. Carry
  `hud::HudState` and `hud::FrameOutputs` forward [R-map, C-ordinary].
- The flight and late reach receivers see the current movement in that
  order. Capture the draw offset before quake advances. The doorway
  receives the current `player::movement::Samus`, the completed camera,
  current palette and the HUD's `rooms::doors::PassageTimer`. The
  completed `rooms::doors::Exports` goes to subsequent consumers.
  Body and HUD carry their earlier samples [R-reach, C-ordinary].
- Return a refusal before the following semantic visit. Flow's withheld
  room opportunity is covered by the existing selected-scene proof.
  Test refusals in each admitted phase [C-refusal, C-late-refusal].
- checked: oracle (R-camera, R-map, R-reach);
  constructed (C-ordinary, C-refusal, C-late-refusal).

Game confirms room content before the running cut and prepares its
figure before passing the candidate to Play's sampling turn. Game stages
the clock between the sampling and reaction turns. After Play returns
the completed door export, Game retains picture staging and passes the
current actor cue and door report to the existing Play sound entry.

### PassageRoomContinuation

- kind: mechanic
- summary: the passage samples one accepted door export for the player and HUD.
- switch: none
- The existing `play::PassageCut` carries population and
  `rooms::doors::Exports`. Its exported position feeds the
  `player::State` used by jump history and then pad. The HUD's
  `hud::OutOfPlayInputs` and the player's pad admission read the same
  `rooms::doors::Report`. The existing shaft picture later receives the
  resulting figure [C-passage].
- checked: constructed (C-passage).

Game retains the passage clock and shaft picture boundaries and passes
the visited actor cue and current report to the existing Play sound
entry. Game installs pad, movement and jump history after Sound, then
applies the view, and then supplies the admitted request to the existing
Play load handoff. A refusal at any such boundary ends the current
work. The installed player, passage view and load completion preserve
their existing ownership.

The semantic turns carry typed candidates across these Game boundaries.
Their receiver contract has no drawing-enable flag or physical staging
callbacks. The integration must preserve the current ordering of the
fallible Game boundaries without exposing them as scheduling rules.
