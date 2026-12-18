# Shot and room sound order

## Header

Area crate: `play`.

Mechanisms: none

This entry covers selected ordinary power-shot work and the room sound
opportunity that receives a burst cue and doorway permission. The room's
population provides its contacts and burst cue. Projectile rules, collision
rules, sound transport and sprite encoding keep their own work.

| Exchange | Receiver and type |
| --- | --- |
| Shot update | `projectiles::UpdateInput` and its existing world reader, returning `Vec<projectiles::Event>` |
| Ordered contact offer | `collision::ContactConditions` and `collision::DoorContact` from the admitted receiver, returning the optional `projectiles::ShotSlot` |
| Draw opportunity | existing `projectiles::DrawView` and `projectiles::FlickerPhase` |
| Room sound | `rooms::doors::Report` carries hold and release facts, `sound::RumbleCue` supplies the resulting cue, and `sound::audio::Request` supplies the optional existing service input |

## Entries

### ShotWork

- kind: mechanic
- summary: the flying picture is drawn after the shot has a chance to be consumed.
- switch: none
- A selected ordinary shot → advance weapon work once and visit each admitted
  contact once in supplied order [R-power-contact, C-contact-order].
- Draw selected → request the remaining flying picture from the post-contact
  projectile state and give it to the existing sprite append consumer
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
- summary: the room's sound opportunity reads the actor result and the doorway's permission.
- switch: none
- On an existing shaft-burst sender opportunity → visit the carried
  `sound::RumbleSender` once with a `sound::RumbleTurn` formed from the
  current actor cue, this turn's Rooms hold/release facts and the supplied
  optional service request. A missing cue leaves the permission and service
  visits eligible [C-service-only].
- A hold applies to the current offer. Release leaves this offer under the
  permission it had and affects later offers. The sender reports a generated but disabled
  offer without carrying it into the queue. Sound's existing sender visit
  owns hold, offer, release and service, including serving an offered cue
  on its accepted turn
  [R-hall-silent, R-shaft-audible, C-release-with-cue].
- checked: oracle (R-hall-silent, R-shaft-audible); constructed
  (C-service-only, C-release-with-cue).

The Play sender call takes the room result and the typed sound cue. It
does not need the actor identity, sound device state or any display output.
The game's current allowance validation stays an adapter check. The existing ordinary and passage opportunities that
feed game’s shaft burst sender determine when this call is made. The existing Audio selection for standalone transport and touchdown
remains independent.
