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

### G2. Room loading's stop has no producer (#1023)

At the flight's hand-off the engine accent is still running. The spec leaves its stop to room
loading (R2), which stops the effects as it loads the Landing Site. No room-loading model sends
that stop yet; #1023 makes room loading a clean domain.
