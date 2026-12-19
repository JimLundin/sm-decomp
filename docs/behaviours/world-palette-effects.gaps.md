# Colour effects: integration gaps

What wiring [the spec](world-palette-effects.md)'s model into the engine leaves to other rounds
(root, 2026-11-28). The integrator adds the gaps wiring finds; the observer answers them in the
spec, or in the spec of the domain a gap belongs to.

### G1. The shaft's dispatch starts the station with every place free (#1015)

The station now sends its stop and its light's start to this domain, and hands its places to the
flight. When the shaft dispatches the station (`escape_departure`), no owner before it runs colour
effects, so the station starts with every place free. The setup's stop comes before the station's
first advance, so no case reads those places and nothing seen depends on them. A seed at the
station's request reads its places from the record.

### G2. The Landing Site stop has no live receiver (#1023)

The engine accent is still present at the flight's hand-off and through the first cut of the
Landing Site load. The first cut without it is cut 60 of `any-zebes-arrival`. On a start load
or passage, `play::entry::RoomEntry::build` includes `Belonging::ColourEffects` in
`RoomEntry::let_go`.
The production departure flow can open the loading prefix with the flight's places still held.
The cue has no production consumer, and the indexed prefix ends before room initialization
and the clear. The receiving load owns when to clear the effects.
[Decode evidence](world-palette-effects.decode.md#sources).
