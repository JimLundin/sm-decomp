# The late room reach

[Example vectors](../../../scenarios/vectors/room-stage-order.toml)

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
- At the existing late reach opportunity, pass the current
  `player::movement::Samus` after the pad and flyby effects, and the carried
  `player::pose::Pose` from the previous choices, to the reach owner once
  [R-shaft-reach, C-completed-player].
- Return that owner's optional lock/standing result or refusal to the
  existing caller [C-refused].
- checked: oracle (R-shaft-reach); constructed (C-completed-player,
  C-refused, C-no-reach).

The optional semantic result is a receiver-owned lock/standing receipt.
The owner supplies track and lock content. The existing caller applies
the receipt to Appearance and continues with its earlier camera, body
and HUD samples. This port does not resample them, run Rooms or accept
a physical publication flag.

An optional result without a receipt means the reach owner found no new
lock on that opportunity. It still received the current movement and
carried pose once [C-no-reach].
