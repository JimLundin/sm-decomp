# Player and pad opportunities in rooms

[Example vectors](../../../scenarios/vectors/room-player-admission.toml)

## Header

Area crate: `play`.

Mechanisms: none

**Weapon exchange.** The missing `play::WeaponWork` request has four forms. Absent
means no weapon request. Preparation carries the room's preparation visit. Play carries
`session::modes::WorkStart` for the granted room work. LivePassage requests an advance
of live shots during Passage. RoomWork and its caller supply this one request. Play
separately reads `play::RoomLock`, `play::PadHold`, `types::Facing` and
`projectiles::CannonClock`. The result is an optional `types::weapons::UpdateMode`
with its clock, or a missing `play::WeaponRefusal` result.

This entry admits the existing ordinary player and contact readers, and
the pad opportunity during passage. It starts only after Flow has asked
for room gameplay. Actor, pad and player rules keep their owners. An
ordinary player held by a room device is distinct from a non-room scene
in which Flow has made no gameplay visit.

### RoomPlayerAdmission

- kind: mechanic
- summary: a held player leaves other admitted owners their opportunities.
- switch: none
- Starting lock active → ordinary player held, start-of-frame population
  contact geometry withheld. The existing population still visits once
  [C-locked].
- Pad holds and starting lock open → ordinary player held, contact
  geometry available [C-pad-held].
- Neither holds → ordinary player admitted once with the existing
  population encounter and start contact geometry [C-free].
- Passage report admits `rooms::doors::Activity::Projectiles` → visit the
  pad opportunity once. Otherwise keep the carried pad and cover
  [C-passage-pad, C-passage-held].
- checked: constructed (C-locked, C-pad-held, C-free, C-passage-pad, C-passage-held).

Pass `play::RoomLock` (open or locked) and `play::PadHold` (released or
holding) as independent start facts. Play selects the existing
`play::ScheduledTurn` and `play::ContactGeometry` for `play::RunningCut`. This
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

### WeaponOpportunity

- kind: timing
- summary: the cannon and flying shots can have different opportunities while Samus is held.
- switch: none
- Absent or Preparation → return no weapon visit [C-weapon-no-work, C-weapon-preparation,
  C-weapon-passage-no-grant].
- Play continuation → return no second visit. Publication alone cannot open a fresh grant
  [C-weapon-lock-continuation].
- LivePassage → refuse that request. A passage pad opportunity does not request live weapon
  work [C-weapon-live-passage].
- Play beginning work with both pad hold and lock → refuse before offering Projectiles
  [C-weapon-both].
- Play beginning work, entrance pad holding and lock open → offer no weapon visit,
  even when she faces the screen [C-weapon-pad].
- Play beginning work with elevator lock active and pad released → offer ShotsOnly.
  Beginning work with lock open, pad released and Samus facing the screen also offers ShotsOnly
  [C-weapon-lock, C-weapon-screen, C-weapon-lock-on-next-grant].
- Otherwise, Play beginning work with both released → offer WithCannon. Supply the
  running or stopped clock unchanged with either offered mode
  [C-weapon-running, C-weapon-stopped].
- checked: constructed.

Use the turn and work admission from [RoomWork](room-work.md#roomwork), the existing
RoomLock and PadHold, the entering `types::Facing`, and the weapons clock. Projectiles'
[ShotSpacing](../weapons/weapons-projectiles.md#shotspacing) owns the clock and flight effects.

During elevator work, [AdmitElevatorWork](../screens/screens-blackout.md#admitelevatorwork),
[RoomPassExchange](../screens/screens-blackout.md#roompassexchange) and
[CutsMakeWork](../screens/screens-blackout.md#cutsmakework) supply the existing room grant
and publication. Sample the starting lock on its granted pass. Publication and continuation
spend no second grant. The passage pad visit remains under RoomPlayerAdmission.

Absent, Preparation and Play continuation return successful absence before testing
player hold state. Only a LivePassage request can return the passage refusal.
