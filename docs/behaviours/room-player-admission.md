# Player and pad opportunities in rooms

## Header

Area crate: `play`.

Mechanisms: none

This entry admits the existing ordinary player and contact readers, and
the pad opportunity during passage. It starts only after Flow has asked
for room gameplay. Actor, pad and player rules keep their owners. An
ordinary player held by a room device is distinct from a non-room scene
in which Flow has made no gameplay visit.

### RoomPlayerAdmission

- kind: mechanic
- summary: the room can hold her player turn while the other admitted owners keep their opportunities.
- switch: none
- Starting lock active → ordinary player held, start-of-frame population
  contact geometry withheld. The existing population still visits once
  [R-shaft-locked, C-locked].
- Pad holds and starting lock open → ordinary player held, contact
  geometry available [R-pad-held, C-pad-held].
- Neither holds → ordinary player admitted once with the existing
  population encounter and start contact geometry [R-pad-released, C-free].
- Passage report admits `rooms::doors::Activity::Projectiles` → visit the
  pad opportunity once. Otherwise keep the carried pad and cover
  [R-passage-pad, C-passage-pad, C-passage-held].
- checked: oracle (R-shaft-locked, R-pad-held, R-pad-released,
  R-passage-pad); constructed (C-locked, C-pad-held, C-free,
  C-passage-pad, C-passage-held).

Pass the carried hold facts to Play as typed facts. Play selects the
existing `ScheduledTurn` and `ContactGeometry` for `RunningCut`. This
decision leaves the returned encounter and health effects available even
on a held player turn. Do not name a particular actor in the new Play
admission surface. The ordinary player adapter may be lazy to avoid
evaluating a refused or held turn.

### SceneWithoutPlay

Flow's existing selected Scene visit runs with no scoped Play visits
when the six Play systems are absent. The world can still hold its
previous movement and camera while advancing a supported scene. Check
this through `Production::advance` with a changing scene and a sensitive
carried player or camera, including checkpoint restoration. This is
coverage of the existing no-Play opportunity, with no new pause mode.
