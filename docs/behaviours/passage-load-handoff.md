# Passage room load completion

## Header

Area crate: `play`.

Mechanisms: none

The door export can request room loading. Rooms owns the request, the
matching completion and the readiness stages that later release room
and population activity. The loader owns the room and population result.
This entry concerns delivery of its completion.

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
  Rooms owns refusal for a missing or foreign completion. Do not
  hand the loader's result further until Rooms accepts
  [C-missing-reply, C-foreign-reply].
- A loader refusal reaches the caller directly. There is no completion
  receipt to deliver [C-load-refused].
- checked: constructed (C-no-load, C-one-load, C-missing-reply,
  C-foreign-reply, C-load-refused).

The engine's current room view and partial mutation on direct use precede
this handoff. Selected production owns transactional candidate discard.
Population participation, deferred sound, exact transfers and physical
publication keep their existing owners. A valid completion is a semantic
Rooms answer and does not depend on physical publication.
