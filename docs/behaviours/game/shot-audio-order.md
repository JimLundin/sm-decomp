# Shot and room sound order

## Header

Area crate: `play`.

Mechanisms: none

Mechanism spec: [Sound effect offers](../audio/audio-sender.md).

This entry covers selected ordinary power-shot work and the order of effect
offers in admitted room and passage work. [Room population](population-schedule.md)
owns visits and supplies the actor contributions. [Ordinary running](running-frame.md)
owns the player samples. The player, Health, HUD, Rooms and the actors own
when they have something to offer. The [sender](../audio/audio-sender.md#effectjoins)
decides which offers join the queue. [Audio transport](../audio/audio-transport.md#requestdelivery)
delivers the oldest queued cue and waits for its reply. Flow admits gameplay work and service.
Projectile rules, collision rules and sprite encoding keep their own work.
The separately admitted shot and block effects keep their own producers and comparisons.
In ordinary prepared work, each firing and impact event gives its own
`sound::EffectOffer` to the room. The accepted result keeps all weapon events
and the room's ordered `sound::EffectOfferResult` values.
The [room turn](room-work.md#roomwork) determines which owners participate.

| Exchange | Receiver and type |
| --- | --- |
| Shot update | `projectiles::UpdateInput` and its existing world reader, returning `Vec<projectiles::Event>` |
| Ordered contact offer | `collision::ContactConditions` and `collision::DoorContact` from the admitted receiver, returning the optional `projectiles::ShotSlot` |
| Draw opportunity | existing `projectiles::DrawView` and `projectiles::FlickerPhase` |
| Effect offers and permission | `sound::EffectOffer` and `sound::EffectWork`, with `rooms::doors::Report` supplying the doorway facts |
| Actor sound contributions | Preserve the timing in `actors::population::PopulationFrame` and the actor's late room result. The Play port receives ordered `sound::EffectOffer` values at the actor turn, the actor picture or the late room opportunity. |
| Player sound contributions | The player report carries `player::PlayerSoundOffers` for the stride, clip, selected figure, palette and drawing opportunities. Each gives ordered `sound::EffectOffer` values. Movement carries its ordered touchdown offers in `player::movement::Outcome`. |
| Other producer contributions | `player::health::PlayedFrame::warning_sound` and `hud::HudEvent::Click` supply their offers. |
| Effect receipt | `sound::EffectOfferResult`, with `sound::SoundsWaiting` for Appearance's first boosting lap |
| Service and reply | `sound::EffectService` for an ordinary service for all groups, a music-held service or a withheld service. The selected shaft scope supplies `sound::SenderWork::Service` for Ambient with its `sound::Request`. |
| Service writes | `sound::EffectServiceResult` |

[Shot and room sound vectors](../../../scenarios/vectors/shot-audio-order.toml)
pair recorded turns with constructed controls. Compare `C-door-takes-place` with
`C-door-silent` to see how the earlier offer changes admission.

## Entries

### ShotWork

- kind: mechanic
- summary: draw the state left by the selected shot update and contact visits.
- switch: none
- A selected ordinary shot → advance weapon work once and visit each admitted
  contact once in supplied order [R-power-contact, C-contact-order].
- Draw selected → request the flying picture from the post-contact projectile state and give it to the existing sprite append consumer
  [R-power-flies, R-power-consumed].
- Draw absent → finish with the update and contact results
  [C-no-drawing]. If update refuses, issue neither contact nor draw
  [C-refused-update]. The existing selected production transaction owns
  state installation. A draw refusal also reaches that transaction.
- checked: oracle (R-power-contact, R-power-flies, R-power-consumed);
  constructed (C-contact-order, C-no-drawing, C-refused-update).

The Play port visits the admitted projectile owner's update, contacts, and
optional draw through one context. Contact order is supplied by the admission,
and the encoder owns insertion at the supplied cursor. Nothing in this entry
selects a projectile receiver from the live room.

### RoomSoundWork

- kind: timing
- summary: a room sound can take a waiting place before Samus's next sound.
- switch: none
- In ordinary prepared Power work, [the admitted weapon
  visit](population-schedule.md#prepopulationweapons) returns its events once.
  Give each firing and impact offer to [Sound](../audio/audio-sender.md#effectjoins)
  unchanged, in weapon event order, before delivering the prepared population.
  When a shot and an opening door both sound, the shot comes first. A shot
  bursting in the same turn gives its burst after its release. A carried shot
  can burst with no new release. Preserve repeated offers and keep non-sound
  events in the returned sequence without giving them to Sound
  [R-release-before-door, C-release-and-burst, C-two-impacts, C-supplied-shot-cue].
- The population or movement is held → keep the admitted weapon offers.
  The weapon visit is absent or gives no sound → keep the independent actor
  offers. A door marking a carried shot supplies no impact sound
  [C-shot-without-actors, C-impact-last-place, C-carried-shot-silent,
  C-quiet-weapon].
- An offer takes the last waiting place → a later offer to that queue reads
  the new count. Retain the results of refused admission due to a limit or
  permission and continue the other work
  [C-impact-last-place, C-weapon-limit, C-shot-muted].
- Preparation or the weapon update refuses → give no weapon or actor offers.
  An invalid weapon sound → report the first sound refusal before delivering
  the population or movement. A later refusal, including service, publishes
  none of the attempted work. Discard the working sender and all other local
  candidates on every refusal. A retry from the unchanged entering state
  gives the uninterrupted result once. The returned event sequence describes
  work already offered. A continuation grants no repeat
  [C-weapon-room-retry].
- In ordinary play, give the offers from the room actors' turns before the
  player's stride, clip and touchdown sounds. Early actor offers include a
  Ceres door opening, Ridley's roar and tail swish, the escape warning's
  typing beat and the shaft burst [R-door-then-land, R-actor-sound-moments,
  R-shaft-audible, C-door-takes-place, C-door-silent].
- When both are due, give the stride before the clip advances. Starting
  to boost reads the waiting count from [Sound's receipt](../audio/audio-sender.md#effectjoins).
  An accepted early actor offer in that queue and an accepted stride can
  each change the pace of the first boosting lap. The touchdown sound and
  the low-energy warning or its silence come later. At touchdown keep
  [Movement's offer order](../samus/samus-movement.md#touchdownrequests)
  [C-door-boosts-earlier, C-door-quiet-before-boost, C-boost-with-stride,
  C-boost-without-stride, C-boost-other-queue, C-boost-with-touchdown,
  C-boost-full-queue].
- The [pose's spin start](../samus/samus-appearance.md#spinstarts) follows the
  [clip offer](../samus/samus-appearance.md#walljumpbranch) when a new pose is
  selected. Give any resulting [touchdown sounds](../samus/samus-movement.md#touchdownrequests)
  after that selection and before the
  [hurt palette offer](../samus/samus-appearance.md#hurtcolours).
  Then give [Health's warning](../samus/samus-health.md#lowenergywarning), Samus's
  [drawing spin end](../samus/samus-appearance.md#spinends), and the
  [item highlight click](../interface/interface-hud.md#switchclick), at their own
  opportunities [C-landing-with-hurt-palette, C-landing-without-hurt-palette].
  The baby's cry follows [the baby's picture
  opportunity](../boss/boss-ceres-ridley.md#fightpictureorder). An early picture's
  cry belongs among the actor offers. A late picture's cry follows Samus's
  drawing sound and precedes the HUD click. The getaway's first flyby
  sound belongs to the late room opportunity after HUD
  [R-warning-before-drawing, R-actor-sound-moments,
  C-warning-with-highlight, C-warning-without-highlight,
  C-baby-early, C-baby-late, C-getaway-with-highlight, C-getaway-without-highlight].
- If play holds the player or an owner has no cue, give each other admitted
  owner its own opportunity. Preserve every offer and its result in the
  order offered, including across queues and when admission rejects it.
  The room's logical drawing opportunity still applies when its picture
  is discarded [C-baby-early, C-baby-late, C-baby-late-picture-discarded,
  C-door-silent, C-actor-while-player-held].
- Stepping into a crossing sets up the doorway's separate quieting turn.
  On its first [quieting](../world/world-doors.md#quieting), give Samus's
  quieting offer when due, then the room's silence, then change the permission
  for later offers. During the passage, the actors' and any held drawing
  sounds use the permission that applies at their opportunity. Last
  brightening gives its admitted actor and drawing offers while still held.
  On completion release the doorway hold, then give the
  [spin restart](../samus/samus-passage-spin.md#passagespinrestart) when due. A later
  ordinary turn uses that released permission
  [R-door-quieting, R-hall-silent, R-shaft-audible,
  C-fade-with-burst, C-fade-without-burst, C-ordinary-after-fade].
- An admitted service follows the work whose offers it can deliver.
  Doorway permission controls admission of new offers. Pending cues can
  still take a supplied service while the doorway holds new offers. Music
  can instead give an [interrupted delivery](../audio/audio-sender.md#interrupteddelivery)
  opportunity. An ordinary room service takes the actual replies it
  reads in Action, Ambient, Contact order. A selected Ambient-only service
  leaves Action and Contact as the offers left them. A withheld service
  leaves all three groups as the offers left them. An explicit absent
  reply can advance an admitted service. An absent offer leaves service
  eligible [C-service-only, C-service-with-reply,
  C-service-without-reply, C-ordinary-group-replies,
  C-door-hold-still-serves, C-music-holds-service].
- A reply names a cue in another group → return
  `sound::EffectRefusal::WrongQueue` and leave the carried sender and
  published sound results at their starting values. A valid retry gives
  its offers once [C-room-service-refused, C-room-service-retried].
- checked: oracle (R-door-then-land, R-actor-sound-moments,
  R-warning-before-drawing, R-door-quieting, R-hall-silent, R-shaft-audible,
  R-release-before-door);
  constructed (the C cases above).

Offer order is part of the Play schedule. Actors supply the occasion at
which their offers are due, including early and late offers of the same cue.
The player prepares one candidate using the carried figure and completed
motion. Give Appearance the count at the boost offer within
that candidate, including prior accepted offers, using the same admission
that produces the ordered receipts. Camera and the early mini-map retain
their samples. The existing selected producer and Sound refusal rules
still apply.

### Ordinary Power examples

The `weapon_offer_order` cases exercise the prepared ordinary schedule. The
weapon receiver supplies the listed events from one successful update.
The recorded comparison covers the order and admission of the two offers,
and each queue before service. Its test receiver and non-sound events are
constructed. All other examples, including impact timing and malformed-input
priority, are constructed.

Use the [sender rows](../audio/audio-sender.md#the-senders-rows) for Beam,
BeamImpact, Door, ShaftExplosion, Hurt and Land at their usual occasions.
Start with
the listed waiting cues in order, every omitted queue empty, all senders ready
and request lines absent. There is no demo or explosion suppression. Use
the stated sound permission. Withhold service unless a trial says otherwise.
The actor turn supplies its listed offers. Movement and later work are quiet.

`WithCannon` and `ShotsOnly` give one running weapon opportunity of the named
mode. `Held` gives none. In the event lists, `Fire` gives
`projectiles::Event::FireSound` with Beam, `Impact` gives
`projectiles::Event::ImpactSound` with BeamImpact, both on shot zero.
`OtherImpact` uses shot one. `Protect` gives ten frames of protection and
`Aim` gives `PendingAimConsumed`. `SubstituteFire` changes only the offer of
`Fire` to BeamImpact to check forwarding at the receiving boundary. No
ordinary firing producer is claimed to make that substitution. Compare the
whole returned event stream, including slots and supplied offers. Count owner
visits independently. Compare all offer results in order, all waiting queues,
unchanged service progress and the absence of writes when withheld.

Start each trial with the invented `weapon_setup.before` from the
[population examples](population-schedule.md#population-turn-exchange)
and the pending direction UpFacingRight. The test weapon receiver changes
the working cooldown from fifteen to fourteen and supplies the given events.
Compare the full pool and direction. Only a successful weapon visit clears
the direction. When `mark` requests it, the population consumes shot zero.
Only its consumption changes. These receiver inputs exercise the handoff
without requiring a particular terrain or firing decision.

In the retry example use ordinary service with all replies absent. Compare
the writes by group. Each written cue becomes that group's request and
awaited reply. The old cues leave first. The new ones remain in order.
At movement entry, including before a movement refusal, compare the working
batch's complete offer results before service.

For each refusal, use a fresh copy of the same entering state. The named
owner refuses when visited. Make the update refusal after the local cooldown
change. For `FireOccasion` and `ImpactOccasion`, substitute `Touchdown` on
that event only. For `Service`, replace Action's absent reply with Door.
Compare the first refusal and the attempted visits. Keep the entire entering
sender, shot pool, pending aim, actor and movement state and previous
published output. Return no candidate, new events, receipts or writes.
Discard the local work. Remove only the injected fault and compare retry
with uninterrupted success, including complete state and both event and
offer order. Apply the specified continuation to each accepted result with
no further work or service. Keep the sender and shot state unchanged.
No sound is offered again.

## What the examples prove

An integrated ordinary offer claim needs a carried sender and the admitted
work for each producer being claimed. A split room turn can reach work and
service on different cuts. Full sender delivery coverage also needs
independent service admission, with the actual ordinary replies for
Action, Ambient and Contact when read or the music owner's held effect
opportunity. The existing Ambient shaft service may
use its admitted reply; other groups can be tested at the offer boundary.
Proving passage readiness to continue loading and proving driver clip
playback are separate dependencies.

## Source references

- [Ordinary running](../../../crates/clean/play/src/running_population.rs)
  passes the single prepared visit's events to `RoomSoundWork` in
  `RunningCut::run_prepared` before delivering the population.
- [Room sound](../../../crates/clean/play/src/room_sound.rs)
  implements `RoomSoundWork` with `RoomSound::weapons`, `weapon_offer`,
  `RoomSound::population` and `RoomSound::finish`.
