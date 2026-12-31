# Uncharged power-beam integration gaps

The [model](../../weapons/weapons-projectiles.md) has independently checked record and domain free
runs.
[Decode notes](weapons-projectiles.decode.md) establish the ordinary inputs and per-enemy
consumption boundary. Checked OrdinaryPower production now owns the model and proves a
one-seed prefix of 183 complete modeled State/owner/all544 OAM cuts through the selected
doorway. Whole-M0 acceptance remains0/345: actual passage execution is still unsupported.
Legacy remains the normal gate's explicit ownership path until wider integration is ready.

| Remaining capability | Checked ordinary support and required next change |
| --- | --- |
| Broader directional-travel caller lifetime | Ordinary PRE consumes pinned directional receipts, clears after the projectile pass and POST publishes accepted movement travels. Skipped and wider callers still need certified write/preservation receipts; net displacement or final velocity cannot substitute. |
| Wider retained camera-distance producers | The checked ordinary PRE consumes the pinned remembered-height fraction from the actual camera receipt. Broader skipped following and placement producers require their own certified lifetime; final camera travel cannot substitute. |
| General locked PRE and transition callers | Checked ordinary PRE consumes retained named pending aim and prior physical newly pressed controls under the configured shoot binding. General locked callers beyond supported paths and special control-restoration handlers remain unsupported. Presence/direction support does not claim raw pending-word equality. |
| Broader selection and stopped-time modes | Seed/Session admission checks actual equipment, charge, hyper, grapple, time and competing producer facts. Other modes must establish their own typed capability; icon selection alone is not beam eligibility. |
| Other actors, cross-effects and multibox contact | Owned W1 moves before per-processing-door C1 consumption, retaining the body for later opportunities. Supported single-box doors use current facts before AI/protection decrement. Other actors and special responses need temporal proof or an actual producer. |
| Room/elevator reset and passage execution | Ordinary movement retains a checked typed doorway through the completed touch and refuses the next passage dispatch. R1/R2 must supply actual reset, room loading and consumer work while preserving slot fractions; DoorLoading alone is not a reset event. |
| Complete ordered contact continuation | The quiet grid answers Air and Solid. A reactive cell refuses the whole turn. Some exterior and wide contacts make no query, so admission still requires a supported span and clearance for the muzzle and each saved body, including after motion. At x 244 in a 256-pixel room, the moved edge is readable but the next turn lacks clearance. W2 still needs to resolve aliases, continuation past the level and reactions in order. |
| Sound and wider protection consumers | FireSound/ImpactSound are disposed in the no-APU path. Protection has checked inactive-reader scope. Actual sound queue/APU output and other protection readers remain unsupported. |

AF3's importer supplies complete power content, muzzle descriptors and sprites. Production holds the
complete model as a plain value; PendingAimConsumed, directional inheritance, per-actor consumption
and global Impact/Samus/Flying/trail/history order have checked consumers in the bounded ordinary
path. The 183-cut claim covers modeled State, owner and all OAM bytes; it does not imply all output
streams, sound or a complete M0 row.

Unresolved wider-row differences remain visible in committed floors and coverage. The
16-field domain harness has no after-shot outputs in its inputs, and null receives the same
masks. R1 masks end those domain free segments; their aggregate held frames are not the
production one-seed receipt. Generic non-gameplay owner admission remains closed; only the
separately certified completed entry reference retains ordinary end-frame fields.

## Checked ordinary power beam

The selected weapons/contact recipe holds full clean shot, trail and spacing State, advances
the existing clean weapons owner and applies ordered current Ceres-door contact opportunities.
Its quiet geometry capability is intentionally bounded. Borrowed control, aim, camera and actor
opportunities limit the proof. Required terrain reactions, general actor policy, passage,
sound delivery or downstream drawing remain unsupported or explicitly excluded. Indexed witnesses
state the actual compared outputs.

## The exhaust at a creation and a room/elevator reset

The original's creation of Samus and its room/elevator reset both leave the missile exhaust as
it is, so a puff still alive then goes on aging and drawing. weapons-projectiles clears it at
both: `NewlyCreated` makes her with no puff in any of the 18 positions, and the reset leaves none
(Memory a caller holds). The likely case is the reset: a missile fired into a door leaves its
puffs alive across the passage. The original creates her as the intro begins, as an attract demo
loads, as the new game begins in Ceres, as the Landing Site load begins, and at every other start
already on Zebes (a save load, continue after game over); a puff alive when the scene before one
ends (a death before continue, one demo before the next) would show the difference there. No
record checks a puff across any of them: the three recorded creations have none
(W-created-intro, W-created-ceres, W-created-landing), and no vector puts one across a
reset. See the [decode notes](weapons-projectiles.decode.md#a-newly-created-samus).

## A restored zero exhaust hold

The original treats a zero exhaust hold as a free position and skips its presentation.
The clean `ExhaustSlot::Free` represents that absence. A caller can explicitly restore an
occupied `ExhaustSlot::Puff` with hold zero through serde. On the next presentation visit
its hold wraps to 65535 and its retained picture draws if in view. The existing
`restored_zero_exhaust_hold_wraps` test constructs this state directly.

Normal updates cannot create that occupied zero-hold state. Creation and reset make free
positions. A new puff has hold one and no displayed picture. When a hold ticks to zero,
the visit either loads a positive frame hold or frees the position before publishing it.
Skipped visits preserve the prior state. The difference is confined to an explicitly
constructed or restored occupied zero-hold state. See the
[decode notes](weapons-projectiles.decode.md#intro-fight-ordinary-missiles).

## Pending aim comparison

The comparison retains presence and firing direction. It omits the high publication marker
of the original writer.

## Played production input at the ordinary Power boundary

The scoped comparison and checked ordinary-power recipe above have their own entry
points. The played Game route still needs production owners for the inputs at
`chain-any-0003-DFD7` 156 → 157.

| Input | Owner and timing | Distinguishing evidence |
| --- | --- | --- |
| Offer and clock | Play admits the entering visit before population. The caller supplies independent cannon time. Projectiles spends spacing once before ordinary HUD controls. | The ordinary clock runs down after release. A live body at nonzero cooldown distinguishes ShotsOnly from an omitted visit. The empty Ceres lock cannot distinguish them. |
| Power eligibility | HUD resolves entering controls once using entering facing and stock. Dispatch reads the resulting selection and one-shot mode together with actual equipment, charge, grapple and pose eligibility. Later HUD work uses that same selection result. | The recorded release has unchanged selection. A changed selection and a competing action need constructed contrasts before widening admission. |
| Muzzle and view | Player supplies entering centre and applied pose history. Checked pose content supplies the current muzzle and earlier heading for fallback. Camera supplies its pre-follow view and retained vertical fraction. | The entering standing muzzle gives Y 393. Substituting the previous moving descriptor gives Y 390. The witness has a static camera and zero vertical fraction, so camera timing needs a separate contrast. |
| Inherited travel | Player carries four directional receipts from prior movement. A successful visit spends them before later movement publishes replacements. | Rightward inheritance contributes 768 speed units at launch. The opposing fraction used by the rightward calculation is zero. Centre displacement and the new turn's travel both miss this contribution. |
| Carried state | Projectiles owns cooldown and complete slots. Player carries aim and both raw draw samples. The offered visit clears pending aim even without launch. The logical draw writes physical history independently. | The saved fresh Shoot appears after the 157 draw, then is read with Shoot released on the next visit. An empty draw and an omitted draw must differ across restore and a changed binding. |

Read the entering inputs independently and compare the committed cuts through 166
from one seed. Keep the door consumption at 160 and removal at 161 as receiver
comparisons until the contact owner supplies its production event. Require exact
checkpoint continuation and a late refusal followed by retry against an
uninterrupted control. Compare the first differing input before comparing the shot.
The existing schedule vectors exercise the offer with supplied weapon context.
The producer contrasts above remain open until they exercise the actual owners.

### Scoped launch demonstration

The indexed case `weapons/ordinary-power-launch` starts with a vacant pool at
cut 156. Play admits one weapon visit, Projectiles spends the cooldown, HUD
resolves item controls and the weapon owner computes the release and first
movement. Only the comparison reads the recorded shot at cut 157. Restoring
the entering checkpoint and supplying the same observed inputs gives the
same shot state and outputs.

The [entering observations](weapons-projectiles.decode.md#scoped-launch-at-the-first-ordinary-visit)
supply cannon time, equipment activity and the other facts listed above. The
checkpoint holds the shots. It does not establish persistence of the borrowed
HUD, aim or controls. Constructed turns check a switch, a late HUD refusal
and retry. Live firing, sound delivery, protection, drawing and door contact
through cut 166 remain open.
