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
- The candidate carries its earlier `player::PlayerReport` and current
  `player::movement::Samus`. The body adapter reads that report with the
  completed `camera::Camera`. The HUD adapter reads early
  `types::Position`, post-pad `player::pose::Pose` and accepted
  `types::WholeEnergy` from the candidate. Carry `hud::HudState` and
  `hud::FrameOutputs` forward [R-map, C-ordinary].
- The sampled candidate continues through flight and late reach. The
  reach adapter uses `play::late_room_reach` and applies its receipt
  through the existing appearance owner. Capture the draw offset before
  quake advances. The door adapter reads the current movement and
  palette from the candidate and projects a `rooms::doors::PassageTimer`
  from the carried HUD state. It receives the completed camera.
  Carry `rooms::doors::Exports` alongside the earlier body and HUD
  samples [R-reach, C-ordinary].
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
  `rooms::doors::Report`. Jump and pad adapters use Play's existing
  admission entries. The HUD receipt can borrow area cells. The current
  Game passage supplies the same area. The shaft picture later reads
  the resulting figure [C-passage].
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
