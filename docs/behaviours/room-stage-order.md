# The late room reach

## Header

Area crate: `play`.

Mechanisms: none

This scheduling entry connects the completed ordinary player's movement
to the late room reach. The population, player, camera, appearance and
doorway retain their existing rules. Flow admits a room opportunity.
Physical publication remains with the platform.

### LateRoomReach

- kind: mechanic
- summary: use the player after ordinary motion when the room asks for its late reach.
- switch: none
- The admitted ordinary player and population produce their results.
  The room's late reach receives the completed `player::movement::Samus`
  and the separately carried earlier pose needed by the receiver
  [R-shaft-reach, C-completed-player].
- The late effect may update the figure for the following state. Camera
  and prior body readers retain the ordinary values they already sampled.
  Rooms receives the candidate after the late effects. A failed visit
  prevents later visits in this schedule [C-preserve-samples, C-refused].
- checked: oracle (R-shaft-reach); constructed (C-completed-player,
  C-preserve-samples, C-refused).

The advance uses existing RunningCut output. The reach receiver owns its
lock and standing-pose choices. The room adapter retains already-prepared
body and HUD results and passes the updated player and doorway inputs on.
The no-request case still executes the existing late owner's operation.
The room does not repeat ordinary motion. The schedule orders semantic
requests without taking exact video, encoder requirements, or publication
to decide whether the late owner is visited.
