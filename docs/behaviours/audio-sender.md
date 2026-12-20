# Sound effect offers

## Header

Area crate: `sound`. This mechanism serves the scenes, rooms, actors, Samus, her shots,
the HUD and the room's block scripts. The sender decides when a sound is due. Sound decides which
queue it joins and how many cues can be waiting when it joins.
[Invented vectors](../../scenarios/vectors/audio-sender.toml).

Mechanisms: types::bounded

**Reads.** Each sender gives ordered `sound::EffectOffer` values. Each names a
`sound::CueId` and a `sound::EffectOccasion`. Sound reads the corresponding row in
`sound::EffectBank` admitted for the carried sender. Rooms and scenes can supply
authored offers. A frame gives Sound the `sound::OfferCurrent` facts that apply when
an offer is made. Room passages supply their hold and release opportunities.
A sender that has no cue gives no offer.

**Reports.** `sound::EffectOfferResult` identifies the cue, occasion, resolved queue
and allowance, its waiting count and sampled permission, and whether it joined.
Keep this output in offer order. Appearance can read the queue's waiting count at
its speed-boosting opportunity. Rooms still receive their existing
`rooms::doors::PassageSounds` input. Add `EffectOffer`, `EffectOccasion`, `EffectBank`,
`EffectOfferResult` to Sound before senders use them. Move `SoundsWaiting` from
Appearance to Sound.

A sender service returns `sound::EffectServiceResult` in Action, Ambient, Contact
order. Each group gives no write or a write carrying `sound::Request`. A write of
`Request::Absent` is explicit even when the line already carries absence. No write
leaves the line as it was. Add the service result to Sound before callers use it.

**Other owners.** [Audio transport](audio-transport.md#request-delivery) owns ordinary
delivery, release and replies. [InterruptedDelivery](#interrupteddelivery) covers the
sender's interruption on a held effect opportunity.
[Music requests](audio-music-request.md#changesholdtheeffects) own when effect service
is held. The driver and player own effect
playback. Sender rules and their order within each sender belong to the linked behaviours
in [The senders' rows](#the-senders-rows).

**Replaces.** The resolved offer input and touchdown conversion in
`sound::sender::Offer` and `Offer::produced`, and the cue-to-queue choice in
`sound::audio::CueId::group`. The offer shapes in `types::SoundRequest`,
`player::appearance::SoundOffer`, `scenes::discovery::scene::SoundOffer` and
`tilemap::block_program::SoundRequest` become the Sound exchange. The effect alternatives
of `game::production::played::front_end::Sound` carry that exchange.
`game::production::movement_touchdown` forwards the ordered offers, and
`game::production::played::shaft_sound` forwards the room's burst and permission
opportunities. The HUD click, menu sounds, Health's warning sounds, the passage's
silence, the blackout's silenced-channel list and the actors' sound-only reports
carry the shared offer. The HUD's status events, the warning's Off and On state,
the room's hold and release, and the passage's questions to Appearance still carry
their own domain facts. A fight cue still directs the intro and a room cue still
directs placement.

## Quantities

| Quantity | Type and units | Read by |
| --- | --- | --- |
| cue | `CueId`, a named effect | `EffectRows`, the queued request and playback |
| occasion | `EffectOccasion`, the named occasion of the offer | `EffectRows` |
| queue | `SoundGroup`, Action, Ambient or Contact | `EffectRows`, `EffectJoins`, audio transport |
| allowance | `CueAllowance`, one, three, six, nine or fifteen, the maximum cues waiting immediately after an accepted offer | `EffectJoins` |
| waiting | `sound::SoundsWaiting`, zero to fifteen cues in the selected queue before the offer | `EffectJoins`, Appearance's `BoostingLap` |
| permission | `OfferPermission`, Enabled, Disabled, Demo or Explosion | `EffectJoins`, `PassagePermission` |
| offer result | `EffectOfferResult`, Joined, AtLimit, Disabled, Demo or Explosion | output |
| interrupted delivery | `SenderProgress::AwaitInterruptedClear`, a wait for an absent reply | `InterruptedDelivery`, `SenderResumes` |
| service result | `sound::EffectServiceResult`, no write or one request-line write per group, in group order | output |

`SoundsWaiting` uses [the shared checked range](cleanroom/MECHANISMS.md#checked-ranges).
[Audio transport](audio-transport.md#saved-quantities) saves the three ordered queues,
service progress and request lines. Once a cue joins, its identity and queue place are
all admission needs to leave behind. The occasion and allowance matter at the offer.
One admitted bank stays with the carried sender through room and scene changes.
Saved queues and request lines refer to that same bank through the saved production
content identity.

## Entries

### EffectRows

- kind: mechanic
- summary: the named effect and occasion resolve to their queue and allowance.
- params: the effect bank.
- switch: **Parameter**, supplied effect rows.
- checked: constructed (C-resolve, C-altered-allowance, C-altered-queue,
  C-unknown-cue, C-unknown-occasion, C-malformed-bank, C-transaction-refused,
  C-boost-live-count).

- A bank admits a named cue → give the cue one queue and one allowance per admitted
  occasion. Reject repeated definitions of a cue or occasion, conflicting or missing
  queues, and allowances outside the declared choices [C-malformed-bank].
- An offer names an admitted cue and occasion → read that row once for the offer.
  Any other admitted cue or occasion uses its own row
  [C-resolve, C-altered-allowance, C-altered-queue].
- A cue or occasion has no row → return a typed content refusal for the selected
  work. Roll back its preceding queue changes, permission changes, request or
  playback state changes and unpublished offer results [C-unknown-cue,
  C-unknown-occasion, C-transaction-refused].

### SenderResumes

- kind: mechanic
- summary: restore an admitted sender with the same effect definitions and pending requests.
- params: none.
- switch: none.
- checked: constructed (C-restore-sender, C-restore-refused, C-service-contact-silence,
  C-held-empty-sender, C-interrupted-restore-refused).

- Sender state saved without a playback selection → validate each queue's cue
  group and the group of any cue in delivery progress or on the request line
  against the saved content's effect bank. Resume the FIFO, progress and line
  from that cut, without replaying any offer [C-restore-sender, C-service-contact-silence].
- A saved cue in the queue, progress or line is unknown or belongs to another
  group → refuse that sender state [C-restore-refused].
- A restored group in `AwaitInterruptedClear` has an absent request line → resume
  its interrupted wait [C-held-empty-sender].
- A saved group in `AwaitInterruptedClear` has a cue on its request line → refuse
  that sender state [C-interrupted-restore-refused].

The sender can carry a cue whose definition has no playable clip in this scope.
The availability of clips is checked when admitted operations need playback,
under the [transport boundary](audio-transport.md#effect-playback-and-resources).
The offer comparison needs only the sender and its chosen service inputs.

### InterruptedDelivery

- kind: quirk
- summary: a held music pass clears a delivery in progress, and the sender waits
  for the reply to that clear before retiring it.
- params: none.
- switch: none.
- checked: oracle (the Contact sender resumes after the music hold in two records),
  constructed (C-held-delivery, C-held-empty-sender, C-hold-keeps-delay).

- The [music request's effect step](audio-music-request.md#changesholdtheeffects) is
  held → present absence on each request line and clear the cue each sender remembers.
  Carry every FIFO and any remaining sender delay. A sender waiting for a cue's reply
  now waits for absence in `AwaitInterruptedClear` [C-held-delivery, C-held-empty-sender,
  C-hold-keeps-delay].
- Ordinary service in `AwaitInterruptedClear` reads a cue → present absence again
  and keep waiting. The cue may be the reply to the interrupted delivery
  [C-held-delivery].
- Ordinary service in `AwaitInterruptedClear` reads absence → enter `ClearDelay`
  with two services left. Leave the current line and waiting queue in place this
  service [C-held-delivery, C-held-empty-sender].
- The sender reaches `ClearDelay` or `AwaitClear` → use
  [RequestRelease](audio-transport.md#requestrelease), including the normal
  new clear and its reply before taking the next cue [C-held-delivery,
  C-held-empty-sender, C-hold-keeps-delay].

A restored interrupted delivery carries the wait for absence. The former cue has
already left the queue. The restore resumes the saved wait without reinserting it
[C-held-empty-sender]. A cut with no effect opportunity leaves the current line and
sender state in place [C-held-empty-sender].

### EffectJoins

- kind: mechanic
- summary: take each permitted cue if there is room under its allowance.
- params: none.
- switch: none.
- checked: oracle (19 opening offers, including two pairs at the same cut), constructed
  (C-ordered, C-spin-five, C-spin-six, C-spin-fourteen, C-spin-fifteen, C-restarted,
  C-small-limits, C-silent-effects, C-permissions, C-permission-overlap, C-waiting-count,
  C-boost-live-count, C-boost-five, C-airborne, C-screw-touchdown, C-item-switch-limit,
  C-service-contact-silence).

- The queue holds fewer cues than the allowance and sounds are enabled outside
  demo playback and explosion suppression → append the cue after those already waiting
  [C-ordered, C-spin-five, C-restarted, C-small-limits, C-airborne, C-screw-touchdown].
- The queue holds at least as many cues as the allowance → report the limit and
  keep the queue, including when sound is suppressed [C-spin-six, C-spin-fourteen,
  C-spin-fifteen, C-restarted, C-small-limits, C-permissions, C-item-switch-limit].
- The queue has space and sound is disabled → report Disabled and keep the queue.
  Otherwise, demo playback → report Demo and keep it. Otherwise, explosion suppression
  → report Explosion and keep it [C-permissions, C-permission-overlap].
- A sender gives a cue already waiting → evaluate the new offer in its own right
  [C-ordered, C-spin-five]. A sender gives no cue → send nothing to admission.
  A named silence is a cue and follows its own queue and allowance [C-silent-effects,
  C-service-contact-silence].
- Appearance reaches its speed-boosting opportunity → read the queue's waiting count at that
  offer, including any earlier joins to the same queue. The count includes neither the
  current offer nor an effect already taken from the queue for delivery. Appearance
  uses that count for [BoostingLap](samus-appearance.md#boostinglap) [C-waiting-count,
  C-boost-live-count, C-boost-five].
- Exactly five cues wait at the boost opportunity → Sound can admit the boost cue as
  the sixth. Appearance applies its existing stage-three fallback for the first lap
  described in its [gap notes](samus-appearance.gaps.md) [C-boost-five].

### PassagePermission

- kind: timing
- summary: the doorway's permission changes take effect at the opportunities it gives.
- params: none.
- switch: none.
- checked: oracle (opening passage entry and the escape shaft bursts), constructed
  (C-passage-hold, C-passage-release, C-passage-service, C-permission-overlap).
- An offer comes before a supplied hold or release → take the permission that applies
  before that change [C-passage-hold, C-passage-release].
- A supplied hold → disable offers until a release. A supplied release → enable the
  sounds permission from then on. Demo playback and explosion suppression keep their
  own facts [C-passage-release, C-permission-overlap].
- A supplied permission change with no cue of its own → apply it at that opportunity.
  Already waiting cues still take admitted sender services [C-passage-service].

### OffersBeforeService

- kind: timing
- summary: preserve the order of work that can put a cue in a queue.
- params: none.
- switch: none.
- checked: oracle (opening and shaft sender observations), constructed
  (C-ordered, C-spin-five, C-screw-touchdown, C-passage-service, C-service,
  C-service-contact-silence, C-no-service).
- Offers between two services → apply each at its scheduled opportunity to the queue
  left by earlier offers. Preserve offers within each opportunity and the order of
  the opportunities across owners [C-ordered, C-spin-five, C-screw-touchdown].
  [RoomSoundWork](shot-audio-order.md#roomsoundwork) places the ordinary room offers.
- A subsequent service is admitted → its oldest eligible cue is the oldest after
  those offers, as in [RequestDelivery](audio-transport.md#requestdelivery) and
  [RequestRelease](audio-transport.md#requestrelease) [C-service, C-passage-service,
  C-service-contact-silence].
- Work offers a cue with no sender service on that opportunity → admission can add
  a cue without delivering it [C-no-service].

[Opening work](modes.md#openingmusicpass) supplies the order of its effect
opportunities, including those in work that spans cuts. A
[music change's hold](audio-music-request.md#changesholdtheeffects) gives a distinct
effect opportunity. `InterruptedDelivery` states its effect on the sender.

## The senders' rows

Action includes Samus's spin and shots. Ambient includes the room's background effects.
Contact includes her footsteps and landings. Each name below selects its queue by its
content row. `Usual` is the named occasion for a cue with its ordinary allowance.
Several senders can use the same cue and occasion. Sender entries state their own
trigger conditions and how they select among cues.

| Sender and opportunity | Cue | Queue | Occasion and allowance |
| --- | --- | --- | --- |
| [Appearance](samus-appearance.md#footcontact), running stride | `Footstep` | Contact | Usual, 6 |
| [Appearance](samus-appearance.md#boostinglap), start of boosting | `Boosting` | Contact | Usual, 6 |
| [Appearance](samus-appearance.md#spinstarts), spin start or the wall-jump clip's spin branch | `PlainSpin`, `SpaceJump`, `ScrewAttack` | Action | Usual, 6 each |
| [Appearance](samus-appearance.md#hurtcolours), spin resumes during hurt recovery | `PlainSpin`, `SpaceJump`, `ScrewAttack` | Action | HurtSpinRestart, 6 each in the retained rule |
| [Appearance](samus-appearance.md#spinends), normal drawing ends a spin, including in the air, or [Samus ends it at the doorway](samus-appearance.md#atthedoor) | `SpinEnded` | Action | Usual, 15 |
| [Appearance](samus-appearance.md#atthedoor), the doorway asks Samus for quiet | `SamusSilence` | Action | Usual, 15 |
| [Appearance](samus-appearance.md#hurtcolours), hurt pulse | `Hurt` | Action | Usual, 6 |
| [Movement](samus-movement.md#touchdownrequests), an accepted touchdown ends a spin or wall jump | `SpinEnded`, or `ScrewAttackEnded` for the selected screw-spin | Action | SpinEnded: Touchdown, 6. ScrewAttackEnded: Usual, 6 |
| [Movement](samus-movement.md#touchdownrequests), touchdown or accepted wall kick | `Land`, `HardLand` | Contact | Usual, 6 each |
| [Health](samus-health.md#lowenergywarning), warning starts or stops | `LowEnergyWarning`, `ContactSilence`, respectively | Contact | Usual, 6 each |
| [Weapons](weapons-projectiles.md), ordinary power beam release and its burst | `Beam`, `BeamImpact`, respectively | Action, Ambient, respectively | Usual, 15 and 6, respectively |
| [File select](screens-file-select.md) opens, a menu cursor moves, a file is chosen, or [options](screens-options.md) accepts a selection | `ContactSilence`, `MenuCursor`, `FileChosen`, `MenuSelected`, respectively | Contact for opening, Action for the other three | Usual, 6 each |
| [HUD](interface-hud.md#switchclick), the item highlight moves | `ItemSwitchClick` | Action | Usual, 6 |
| [Intro text](screens-intro.md#letteristyped), typing click | `IntroClick` | Contact | Usual, 6 |
| [Discovery](screens-discovery-sound.md#discoverysoundchoices), shell scatters or baby cries | `DiscoveryHatch`, `DiscoveryCry`, respectively | Ambient, Contact, respectively | Usual, 6 each |
| [Ceres door](boss-ceres-ridley.md#opening) starts opening | `Door` | Contact | Usual, 6 |
| [Shutter](actor-shutter.md), constructed opening | `Door` | Contact | ShutterOpening, 1 |
| [Ridley and the baby at Ceres](boss-ceres-ridley.md), roar or cry | `RidleyRoar`, `CeresBabyCry`, respectively | Ambient, Contact, respectively | Usual, 6 each |
| [Ridley](boss-ceres-ridley.md#tailswishes), tail swish | `TailSwish` | Contact | Usual, 6 |
| [Ridley](boss-ceres-ridley.md#getawaypicture), first getaway picture | `RidleyGetaway` | Ambient | Usual, 6 |
| [Ceres warning](boss-ceres-ridley.md#warningtyping), audible typing beat | `WarningStroke` | Ambient | Usual, 3 |
| [Shaft](boss-ceres-ridley.md#overlayrumbles), burst | `ShaftExplosion` | Ambient | Usual, 6 |
| [Passage](world-doors.md#quieting), first quieting work | `BackgroundSilence` | Ambient | Usual, 15 |
| [Appearance](samus-passage-spin.md#passagespinrestart), spin resumes after passage release | `PlainSpin`, `SpaceJump`, `ScrewAttack` | Action | PassageSpinRestart, 9 each |
| [Blackout](screens-blackout.md#departurehandoff), save completes | `SamusSilence`, `BackgroundSilence`, `ContactSilence` in order | Action, Ambient, Contact | Usual, 15 for the first two. Blackout, 15 for ContactSilence |
| [Block scripts](world-blocks.md#sounds), crumbling a crumble, shot or power-bomb block | `BlockCrumbles` | Ambient | Usual, 1 |
| Block scripts, speed-block contact | `BlockBreaksOnContact` | Ambient | Usual, 1 |
| Block scripts, the bomb block's contact or break signal | `BlockBreaksOnContact`, `BlockCrumbles`, respectively | Ambient | BombBlock, 3 each |
| Block scripts, super missile block breaks | `BlockCrumbles` | Ambient | SuperMissileBlock, 6 |

`MenuCursor` can occur twice on one file-select opportunity. Options can move the cursor
and make the selection sound on the same opportunity. The constructed Shutter uses a
row supplied with its room content. Discovery's and the blocks'
ordered content signals carry the offer. A plain bomb can skip a block script's leading
sound as described by [world blocks](world-blocks.md). The
[cinematic missile](weapons-projectiles.md#missilerelease)
has no firing or impact offer. The warning typewriter and the intro typewriter have
different cues. The baby's discovery cry and the cry heard at Ceres also have different cues.

## Order that matters

- A touchdown's spin ending comes before any contact sound from that touchdown.
  Normal drawing can supply a second `SpinEnded` later in the frame. With both
  offers due, sound enabled and no intervening service, five cues waiting in
  Action admit both, six to fourteen admit only drawing, and fifteen admit neither.
  An airborne end has only the drawing opportunity [C-spin-five, C-spin-six,
  C-spin-fourteen, C-spin-fifteen, C-airborne, C-screw-touchdown].
- The first passage work follows [Quieting](world-doors.md#quieting) and
  [AtTheDoor](samus-appearance.md#atthedoor), with Samus's offer then the room's silence
  ahead of the hold. [RoomSoundWork](shot-audio-order.md#roomsoundwork) places the
  shaft's offer before release on the last brightening work.
  [PassageSpinRestart](samus-passage-spin.md#passagespinrestart) offers after release.
- Keep each assembled sequence at the time its owner gives it. In the opening passage
  approach, the power beam's offer precedes the actor's opening sound. On blackout's
  save completion the music request precedes the three group silences.
- Use the scheduled service opportunities to advance the queues. Queue order supplies
  each group's delivery order, and audio transport supplies the order of servicing the groups.
