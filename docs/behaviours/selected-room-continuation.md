# Selected room continuation

## Header

Area crate: `play`.

Mechanisms: none

Flow supplies the selected room opportunity. Room work, player admission,
population, late reach, the door export and the passage load each keep
their existing decisions. This entry specifies the receipts that each
ordinary or passage reader sees. It replaces the semantic sequencing
from `State::play` and `State::pass` in
`crates/game/src/production/played.rs`. Game supplies candidate adapters
and keeps the physical drawing, publication and installation points.
None of the phase inputs use a platform or drawing-enable flag.

### OrdinaryRoomContinuation

- kind: mechanic
- summary: the room reads one ordinary player's early and completed samples before late reactions.
- switch: none
- Once the selected population, player and health candidates exist, carry
  the early map position and completed player receipt forward. The pad
  receives the player candidate once. The held camera subject uses that
  result; an admitted player supplies the existing completed camera
  subject. The camera follows once [R-camera, C-ordinary].
- The body picture reads the completed camera and the earlier figure.
  The HUD reads the carried early map position, post-pad pose and
  accepted health. Preserve the current clock-picture boundary after
  the HUD observation [R-map, C-ordinary].
- Apply the flight effect and then the late reach to the current
  movement. Capture the displayed quake offset before the quake advances.
  The doorway receives the current player and palette, completed camera
  and HUD timer. Body and HUD retain their earlier samples [R-reach,
  C-ordinary].
- The current shot and sound rules retain their owners. The ordinary
  shaft sender reads the current actor cue and this door report after
  the picture staging boundary [R-sound, C-ordinary].
- A refusal is returned at its existing boundary, before additional
  opportunities. A withheld scene opportunity makes no room visits
  [C-refusal, C-scene].
- checked: oracle (R-camera, R-map, R-reach, R-sound);
  constructed (C-ordinary, C-refusal, C-scene).

### PassageRoomContinuation

- kind: mechanic
- summary: a passage's drawing and placement share the same accepted door export.
- switch: none
- The existing `play::PassageCut` carries the selected population and
  `rooms::doors::Exports`. Its exported figure feeds the admitted jump
  history and pad, then feeds the shaft picture preparation; take the HUD
  picture from the same report. The shaft sender receives that report and
  the updated actor cue after picture preparation [R-paired, C-passage].
- Preserve the Game boundary that installs the prepared passage player
  and applies the view before attempting room load. The
  `play::passage_load_handoff` consumes the admitted load once and gives
  its placement receipts to following passage picture, quake and
  installation. Carry prior values for withheld opportunities. A refusal
  terminates later visits at its existing boundary [R-placement,
  C-passage, C-passage-refusal].
- checked: oracle (R-paired, R-placement); constructed (C-passage, C-passage-refusal).

The continuation may use associated types for owner-supplied input and
result values. Keep an earlier body sample and a current player receipt
distinct. Pass the door report to its consumers; they receive a typed
export instead of rerunning the door opportunity. Game's existing drawing
and installation hooks are barriers with their current refusal behavior.
