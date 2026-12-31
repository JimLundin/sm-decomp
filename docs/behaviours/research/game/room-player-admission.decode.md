# Room player admission evidence

The Ceres opening sequence holds Samus under the pad until its release.
The shaft reaches the elevator at local cut 164 and the locked picture
sequence later holds the standing player. These constrain visible player
movement and the existing owner facts. They independently prove neither
start-contact geometry availability nor the presence of a silent receiver
visit. The vectors use constructed owner facts to distinguish admission,
contact geometry and pad eligibility. The current mapping preserves the
production policy.

Flow's selected scene proof starts the supported Intro Playback scene with
a carried Movement state, compatible Movement content and no selected
Movement opportunity. It compares live scene StartBattle and actor output,
with the full Movement state held through checkpoint restore and direct
continuation. This proves the existing no-Play selection, without adding
or claiming a pause/resumption mode.

## New-file Ceres inputs

The production handoff can supply the existing Appearance and Camera inputs
from the continuous new-file route. The observation starts with the file
initialized by the opening and covers stock arrival, Ceres play and passages,
and the locked shaft's final room work. The departure's scenes have their own
opportunities. This evidence adds no consumer rule.

The production admission needs both the actual new-file handoff and the
closed, validated room content. A seeded flight also reaches the flight to
arrival handoff. `RoomGoal::Fresh` alone is insufficient because
`Production::seed_flight` accepts a caller-built continuation. A saved
Ceres arrival can carry empty stock yet still be a saved start.
`RoomAdmission::admit` also accepts independently assembled room snapshots.
A fresh claim must carry through the admitted room, approved passages and
genuine production checkpoint continuation. A restore needs the bound
content and rules. A content identity compares with an admitted identity
and does not establish that the initial content was stock. Certified
content covers the actual start, resident actors, room versions and
passage destinations. Current area, room ID, an empty inventory or the
verifier's choice of fixture is insufficient. Generic room seeds, seeded
flight and arrival, saved arrivals and altered content retain their
existing input supply and admission.
[New and saved arrival](../../screens/screens-arrival.md#anewgamebegins),
[Flow](../../game/modes.md#filestartroutes).

- **Start and inventory.** The new file clears equipped and owned items,
  the three ammunition stocks and reserves at `$81:B2CB`. Its player
  initialization clears suit selection, special colour time and stopped
  time (`$91:E018..E026`) and then installs dormant grapple at
  `$91:E0D5..E0D8`. The original interim zero in the grapple word is
  between those operations. [Run progress](../../run/run-progress.md#11-what-she-has),
  [bank 81](https://patrickjohnston.org/bank/81/),
  [bank 91](https://patrickjohnston.org/bank/91/).
- **Content closure.** The six Ceres rooms have 12 calm and escape versions
  at `$8F:DF45..E0FB`. All 12 have an empty placed-object list
  (`$8F:C8BB..C8C5`). The setup callbacks (`C96E`, `C976`, `C97B`)
  handle the escape shaft's solid door, haze and background. The room main
  callbacks (`E51F`, `E524`, `E525`, `E571`) return or service the shaft,
  debris and flyby. The two special Ceres doorway callbacks are `E4E0` and
  `E513`. These paths and the resident door, overlay, vent and Ceres Ridley
  actors supply no equipment or ammunition, no grapple activation, and no
  stopped-time, special suit colour time or boss camera lead. Ridley retreats
  or changes phase instead of supplying normal enemy drops. [Bank
  8F](https://patrickjohnston.org/bank/8F/),
  [Ceres Ridley](../../boss/boss-ceres-ridley.md).
- **Hurt suit.** Read `session::progress::Inventory::items_switched_on` at
  the player turn and use the common `player::equipment::Equipment`
  selector. The non-cinematic even pulse at `$91:D8F8` reads current
  equipment via `$91:DEBA`, with Gravity ahead of Varia and Power for
  neither. `OrdinaryDryColours` keeps its own completed suit reading.
  Prior native controls distinguish a stale completed suit latch from
  the live suit used by the pulse. [HurtColours](../../samus/samus-appearance.md#hurtcolours),
  [EquippedSuitAndSpin](../../samus/samus-equipment.md#equippedsuitandspin),
  [native suit controls](../samus/samus-equipment.decode.md#hurt-palette-source).
- **Grapple.** In standard poses `$90:DD40..DD5C` gives an active grapple
  precedence over frozen X-Ray and both over the selected slot. A dormant
  grapple can fire from selected, equipped Grapple Beam on the current
  or preceding shoot press. Fresh stock Ceres can supply
  `Reading::Read(GrappleActivity::Dormant)` to the existing hurt palette
  opportunity. The count-40 read occurs before the pose check at
  `$91:D911`. [HurtColours](../../samus/samus-appearance.md#hurtcolours),
  [bank 90](https://patrickjohnston.org/bank/90/),
  [bank 9B](https://patrickjohnston.org/bank/9B/).
- **Special suit colour time.** Shinespark readiness at
  `$91:F7B0..F7CA` requires full Speed Booster charge. Crystal Flash at
  `$90:D5A2..D666` needs each of the three ammunition stocks. Both can
  sustain special colour time. Debug and unused paths sit outside stock
  play. Fresh stock Ceres omits `Activity::SpecialColourTime`; the body
  reader projects it with `TimedSpecialColour::during`. The foot and body
  read sites are `$90:A40E` and `$90:85F6`. Hurt pulses, haze and the
  warning's colours are separate. [FootContact](../../samus/samus-appearance.md#footcontact),
  [ProtectionFlicker](../../samus/samus-appearance.md#protectionflicker).
- **Camera time and lead.** The stock new-file route supplies
  `camera::CameraTime::Running` to the existing ordinary follow. Its
  settling reads occur at `$80:A52C` and `$80:A735`. X-Ray, debug,
  automatic reserve refill and death can write stopped time. In the
  ordinary game loop, the scroll at `$82:8B8A` precedes the late health
  exit at `$82:8BAC`. Death or automatic reserves can therefore stop time
  after the view's ordinary turn. Pause, a terminal mode or countdown
  expiry keeps its own handoff. A stopped escape countdown or a held
  player can coexist with running camera time. `$88:8347` resets the
  carried lead when the room is built. The Ceres roster needs no boss
  lead event where the stock producers are Crocomire and Kraid.
  Ridley's pushes and backward travel keep their existing movement path.
  [TimeStopped](../../world/world-camera.md#timestopped),
  [TheLeadSetting](../../world/world-camera.md#theleadsetting),
  [WhatRuns](../../world/world-doors.md#whatruns),
  [CountdownTicks](../../interface/interface-hud.md#countdownticks).

### Checked opportunities

An uninterrupted original lsnes run from power-on used the pinned any%
pads. It sampled at the actual recorder capture. All 26 sampled fields
and the video index agree with the independently seeded cache rows at
movie cuts 8315 to 13311 inclusive (4,997 cuts). The following 1,884 samples
also agree through the end of that cache row. The Ceres interval includes
preparation, passages and locked room work. It contains 21 non-cinematic
even pulse-suit reads, seven count-40 grapple reads, 80 foot and 701
protected-body special colour reads (635 in ordinary mode and 66 in door
phases), 3,115 camera dispatches, 1,098 horizontal and 1,952 vertical
time-sensitive settling reads, and 11 room-build lead resets. The facts
at the scoped opportunities were Power, Dormant, inactive, running and
Ahead. Minimum energy was 24.

`any-ceres-arrival` cut 3 completes grapple initialization. Cut 193 has
a held player and an actual horizontal settling time read.
`chain-any-0001-DF45` cut 236 reaches the special colour read at foot
contact. `chain-any-0009-DFD7` cut 171 reaches the protected passage
body draw with no ordinary follow dispatch.

In `chain-any-0006-E0B5`, cut 615 reads inactive timed special colour,
which lets protection suppress the body on that draw. A native
reader-only change at 615 makes the body submit a map. Both takes still
request its tiles. The preceding cut 614 reaches the colour read and
submits the body in both takes. At cut 647, a reader-only change from
Dormant to Busy takes the grapple-resume sound branch. Both test writes
are restored immediately after their reads.

The five separate outside-Ceres seeded reruns reproduced their installed
lean data. `samus-grapple-release` has 66 Busy cuts, 50 with a different
or empty item selection. `samus-crystal-flash` has 251 timed-colour cuts
starting on 256. `boss-phantoon` has 86 timed-colour and 30 stopped cuts.
At 917 the X-Ray write precedes actual horizontal and vertical settling
reads. At `boss-kraid-defeated` 1037 the boss clears Near to Ahead before
the same follow. At `death` 276, the running-time follow dispatch precedes
the death freeze and neither axis takes a settling time read. These
controls establish scope and ordering in the original.

The first shaft's ordinary cut 140 reaches horizontal settling. A
reader-only stopped-time control at that cut changes the operand but
leaves the view unchanged. No observed same-room settling read in the
Ceres interval coincides with a whole-pixel change in its axis's camera
position. The settled camera output alone is insensitive to this borrow
on those opportunities. The existing `C-stopped` and `C-ease-right`
vectors distinguish the recipient rule where settling would move.

### Integration comparison

Verify the change through `Production::advance` on the existing
continuous flight-to-room route. Poison former verifier operands in
input copies before the normal room adapter. Keep the clean current
record for independent comparisons. Check the concrete time and boss lead
arguments at the correct camera receiver, including the absence of a
redundant boss event on an already Ahead camera. The special colour fault at the
live body consumer must still fail the hidden-body witness. Compare
checkpoint continuation with uninterrupted production. Seeded,
saved and altered entries must retain their normal validations and
the declared supplied readings. Retire the two combined arguments from
the fresh replay's borrowed list when that path stops reading them.
Keep them on every otherwise unchanged seeded route.

## WeaponOpportunity

The ordinary room reaches the entering player update before actor work. The
held arrival pad uses the no-op update in the arrival fade and opening pad
cuts. The Ceres shaft enters its locked update on 164→165 in
`chain-any-0011-DF45`. The original locked update advances shots directly.
Normal screen-facing update also bypasses the cannon clock and item controls.
Stopped, side-facing normal update reaches the cannon clock and the item
controls, then skips ordinary shot work while still stopped.
`xray-scan-9a44` 92→93 independently shows the stopped clock becoming 32.
These adjacent cases enter with empty pools. They provide no sensitive live
Power comparison. The source mapping is in the restricted [weapons
decode](../weapons/weapons-projectiles.decode.md#ordinary-cannon-caller-lifetime).

The existing native doorway watch excludes both the weapon visit and the
ordinary movement visit at `chain-any-0003-DFD7` 182→183, while draw and
actor work still run. This observation does not admit weapon choices for
other passage paths. There is no live Power witness for the pad, elevator,
stopped Ceres, or passage, no simultaneous pad and elevator lock witness,
and no production restoration or refusal claim.

The locked continuation example is constructed. It combines the observed
persistent shaft lock with the existing work/publication distinction in
RoomWork to reject duplicate grants. No existing record proves a live
locked Power shot across that boundary.
