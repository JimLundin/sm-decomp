# Colour effects: integration gaps

What wiring [the spec](world-palette-effects.md)'s model into the engine leaves to other rounds
(root, 2026-11-28). The integrator adds the gaps wiring finds; the observer answers them in the
spec, or in the spec of the domain a gap belongs to.

### G1. The departure chain starts the flight with every place free (#1015)

In the departure chain the flight starts with every place free (`departure::from_station`): the
navigation light the station's game code runs isn't carried into the flight. The setup's stop
comes before the flight's first advance, so no case reads those places and nothing seen depends
on them.

### G2. The station's navigation light still plays in game (#1015)

The station's explosion scene doesn't yet send its stop and its light's start to this domain.
Game's `explosion::colour_lights` plays the light itself, by the scene's age.

### G3. Room loading's stop has no producer (#1023)

At the flight's hand-off the engine accent is still running. The spec leaves its stop to room
loading (R2), which stops the effects as it loads the Landing Site. No room-loading model sends
that stop yet; #1023 makes room loading a clean domain.
