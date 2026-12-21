# Passage room load completion

[Example vectors](../../../scenarios/vectors/passage-load-handoff.toml)

## Header

Area crate: `play`.

Mechanisms: none

The door export can request room loading. Rooms owns the request, the
matching completion and the readiness stages that later release room
and population activity. The loader owns the room and population result.
[RoomLoadPlacesActors](../world/world-room-loader.md#roomloadplacesactors) specifies
its pending draw count. This entry concerns delivery of the completion.

### PassageLoadHandoff

- kind: mechanic
- summary: carry one selected room load completion back to the doorway that requested it.
- switch: none
- A door export with no request → retain the existing staged room state
  without invoking the loader [C-no-load].
- A door export supplies `rooms::doors::PendingRoomLoad` → visit the
  loader once using that request's `types::DoorwayId`. The success
  returns the loader's opaque output and its optional
  `rooms::doors::RoomLoadCompletion` [C-one-load].
- Pass the returned completion to the same pending Rooms request.
  Rooms owns distinct refusals for a missing completion and for a reply
  to another doorway. A matching reply installs the placement music and
  pending draw count and returns the contents state to `BeforeSet`.
  A missing or foreign reply keeps the prior count. Rooms' acceptance
  releases the loader's result [C-one-load, C-missing-reply, C-foreign-reply].
- A loader refusal reaches the caller directly. There is no completion
  receipt to deliver [C-load-refused].
- checked: constructed (C-no-load, C-one-load, C-missing-reply,
  C-foreign-reply, C-load-refused).

Direct use retains prior installations and any changes the loader makes
before Rooms examines the reply. Selected production owns transactional
candidate discard. The Play result distinguishes the loader’s refusal
from `rooms::doors::RoomLoadCompletionRefusal`.
Population participation, deferred sound, exact transfers and physical
publication keep their existing owners. A valid completion is a semantic
Rooms answer and does not depend on physical publication.
