# Room population opportunities

[Example vectors](../../../scenarios/vectors/population-schedule.toml)

## Header

Area crate: `play`.

Mechanisms: none

**Weapon exchange.** An offered `types::weapons::UpdateMode` and
`projectiles::CannonClock` precede the population opportunity. The weapon owner receives
`projectiles::CannonInput` and owns `projectiles::State`. The entering pending
`types::weapons::FiringDirection` comes from Player.

## Entries

### RunningPopulation

- kind: timing
- summary: the admitted population gives movement its contact and blocking.
- switch: none
- When ordinary population and movement are admitted, offer the population
  once before offering movement. Movement receives the winning contact and
  blocking at the start of the cut [C-running-population-and-player].
- Prepare an admitted ordinary population from the entering gameplay view before the
  weapon visit. Carry the owner's prepared selection through the one
  [weapon opportunity](#prepopulationweapons). Then visit that population once with the
  carried selection and current shots. An absent weapon visit leaves the shots available
  as they entered. A later view cannot change the prepared selection
  [C-population-select-before-weapons, C-population-pad-shot, C-population-lock-shot].
- Forward the two contact clocks independently of the cannon clock. Advancing a flying
  shot grants no contact by itself [C-population-lock-stopped].
- An admitted population still takes its turn while the player is held.
  A held population supplies no contact, blocking or candidate, and movement
  can still run [C-running-player-held, C-running-pad-player-held,
  C-running-population-held, C-running-both-held]. An admitted population
  can return a candidate without contact or blocking
  [C-running-quiet-population].
- A population refusal ends the cut before movement. A player refusal drops
  the returned population candidate and its staged owner output
  [C-running-population-refuses, C-running-player-refuses].
- If a weapon refusal follows population preparation, return the weapon refusal with
  no population or movement visit and no candidate. A later population refusal after a
  weapon visit still returns no candidate. If movement refuses after the population
  returns a staged result, discard that result and report the movement refusal.
  A new attempt receives the same caller-supplied entering state. Use the local candidate boundary
  [C-population-weapon-refusal].
- checked: constructed. The ordinary contact and held-player replay
  witnesses check the production seam.

### PassagePopulation

- kind: timing
- summary: the room can offer the population on either side of door export.
- switch: none
- In brightening, a fresh `session::modes::WorkStart` offers the population
  before the door export. The export receives the resulting owner inputs.
  The fade has its own `rooms::doors::PassageWork` opportunity. A
  continuation in brightening holds the population even when its export
  reports `rooms::doors::Activity::Enemies`
  [C-brightening-population, C-brightening-fade-held,
  C-brightening-continuation].
- In other passage phases, export first. If its accepted report grants
  `Activity::Enemies`, offer the population once using the exported
  owner inputs. Otherwise hold the population
  [C-passage-after-export, C-passage-population-held].
- An early population refusal returns before export. A later population
  refusal drops the export candidate and staged owner outputs. If the
  export refuses after an early population succeeds, drop that population
  candidate and staged outputs with the export
  [C-passage-early-refusal, C-passage-late-refusal,
  C-passage-export-refuses].
- checked: constructed. The brightening and after-door replay witnesses
  check the production seam.

### Population turn exchange

Play sends the scheduled opportunity and the carried gameplay view through
the same receiving port at all three positions. The view supplies the
player's start `types::Position` and whether the owner can resolve player
contact geometry. The ordinary opportunity has the player present in
the room. A locked elevator can hold movement and withhold its contact
geometry while still offering the population. An entrance pad can hold
movement with contact geometry available. Passage presence is distinct
from both and has no player contact geometry. The owner resolves its
content and receives the start-of-cut state it owns. The reply holds a
population candidate, the winning `types::Hit` and its
`types::WholeEnergy` worth, frame-start `types::Hitbox` blocking and a
deferred owner payload. The population chooses its actors, their order,
and their contributions.

For the ordinary visit, preparation receives the player and camera start
`types::Position` values and the population grant. The generic receiving
port is `play::PreparedPopulation`. Actors returns `actors::PopulationSelection`
through this port after applying due occupant replacement and choosing membership.
Play carries the value unchanged across weapon work and returns it to Actors for
the population visit along with the current `projectiles::State`. The Play caller
supplies `collision::ContactFacts` with the current `collision::ActorUpdates`,
`collision::Interactions` and two
independent `collision::ContactTime` values for Samus and the population. Play
forwards them unchanged, separately from player geometry and `projectiles::CannonClock`.
Actors combines them with current actor membership, protection and shape for Collision,
and consumes its contact receipts. Play returns the owner's ordered results and deferred
payload opaquely on candidate acceptance. Movement still reads the population's
frame-start blocking and winning player contact.
The preparation and visit are parts of the one admitted population opportunity.
Preparing a selection grants no second population visit and does not install the selection.

The constructed examples use the local invented weapon setup below. The population
receiver prepares from its entering view. On the visit it observes the prepared view,
current weapon state, contact facts and player geometry. It returns the supplied opaque
contact receipts and deferred payload. Only accepted candidates return either stream to
the caller. The accepted weapon candidate includes the effects of contact
on its own shots. Reported hits and deferred output do not establish that the
weapon state changed.

In C-population-pad-shot and the movement refusal pair of C-population-weapon-refusal,
use each case's entering pending direction. The receiver asks Projectiles to
mark the indicated shot under [EndingShot](../weapons/weapons-projectiles.md#endingshot).
Compare the shot at the visit, after the mark and on acceptance. Here the
position uses 1/65536 px and the hold and cooldown count updates. Preserve
the entire entering state across refusal. Compare retry with an uninterrupted
attempt from that state, including both output streams and their order.
For the refusal pair, follow acceptance with one identical weapon opportunity.
For the pad case, run both the quiet example and the carried hit from the same
entering state. The latter supplies its own receiver mark and receipt. Both
receive the unchanged shots and pending direction at the independent population
visit without a weapon update or movement. The mark changes only the accepted
shot's consumption state. Use the stated next offer after the carried hit.
On both continuations admit the weapon visit once with the same released shoot
input and no further contact. Compare removal, count, cooldown and pending aim.
Play does not derive eligible slots, contact, or progression from those observations.

The ordinary and passage schedules take local owner inputs by value.
Actor work updates those local inputs. Passage export reads the local
palette after an early actor offer. Its exported palette feeds the late
offer. The random sequence carries across export. Each cut has at most
one population offer. A refusal identifies the actor, player or export
operation and returns no candidate tuple or owner payload. On success
the caller receives the candidates and the local inputs. A later
installation or publication fault keeps its current owner and behavior.

Camera and early mini-map consume the player's receipt at their current
opportunities. Deferred output reaches its owner at the opportunity that
reads it. [RoomSoundWork](shot-audio-order.md#roomsoundwork) places early actor
offers before the player's motion results and preserves the sound of a late
actor picture at that picture. Turning the shaft picture writer off still
leaves the admitted logical actor draw opportunity in place.

### PrePopulationWeapons

- kind: timing
- summary: an admitted ordinary weapon visit precedes the room population.
- switch: none
- [WeaponOpportunity](room-player-admission.md#weaponopportunity) offers a visit →
  give Projectiles its entering inputs before the population takes its turn. Clear the
  entering pending firing direction after the weapon visit, even when there was no
  available attempt. This includes ShotsOnly and stopped WithCannon. The later pose
  update can publish a new direction for the following weapon visit
  [C-weapon-before-population, C-locked-weapon-before-population,
  C-stopped-weapon-before-population, C-weapon-without-population,
  C-locked-stopped-weapon].
- Projectiles refuses an admitted visit → return that refusal before population or movement.
  Return no candidate and preserve the entering pending direction. Use Projectiles'
  [world refusal rule](../weapons/weapons-projectiles.md#order-that-matters) for the weapon
  candidate. This adds no rollback for the rest of the room [C-weapon-receiver-refuses].
- No weapon visit → preserve the carried weapon state and pending direction up to
  the independent population visit. An admitted contact can still mark a carried
  shot. Movement has its own admission
  [C-held-weapon-before-population, C-population-pad-shot].
- checked: constructed.

An admitted weapon visit runs once even when the population is held. A stopped
WithCannon still visits its owner once.

Use the optional WeaponOpportunity offer and `Option<types::weapons::FiringDirection>`
from [TransitionFiringAim](../samus/samus-movement.md#transitionfiringaim).
Projectiles owns [ShotSpacing](../weapons/weapons-projectiles.md#shotspacing) and its
update state. This order grants no target, hit, HUD or passage weapon visit.
In prepared ordinary Power work, [RoomSoundWork](shot-audio-order.md#roomsoundwork)
receives the ordered `Vec<projectiles::Event>` from this same validated visit.
The room caller discards its staged sound and other local candidates on refusal.
This introduces no second update, service or wider rollback.

The constructed comparisons use the shared invented Power setup in the vector file.
Use that setup as the receiver's entering state, content and world answers. Overlay
only each case's offered mode, clock and pending direction. The common shoot input
is released. The schedule invokes Projectiles' `BeamTurn` for each admitted visit.
Sample slot zero's position in 1/65536 px units, clip hold and cooldown in updates,
and the retained pending direction at the population visit. When the population is
held, sample the same fields at the end of the schedule. Count the weapon and
population visits independently of those state comparisons, including stopped time.
The later Player publication replaces the retained heading when present. If movement
publishes nothing, preserve the result of the weapon admission
[C-weapon-before-population, C-held-weapon-before-population].

For the refused example use a receiver stand-in that refuses its first offered visit with
the given owner refusal. Give the population and movement both due visits. Compare the
attempted weapon visit, absence of a candidate, and the retained pending direction
and weapon state. The stand-in checks the scheduling boundary independently of a world
failure and requires no projectile simulation.

## Source references

- [Play's running population](../../../crates/clean/play/src/running_population.rs)
  implements `RunningPopulation` with `PreparedPopulation` and `RunningCut::run_prepared`.
  `WeaponVisit::stage` applies `PrePopulationWeapons` before the prepared visit.
