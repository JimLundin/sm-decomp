# Station explosion: integration gaps

What wiring [the spec](screens-explosion.md)'s model into the engine leaves to other rounds. The
integrator adds the gaps wiring finds; the observer answers them in the spec, or in the spec of
the domain a gap belongs to.

## The scene in the engine

`game::production::played::explosion` runs the model. The departure holds the scene's State beside
the display's palette and the colour effects' State, and steps a copy of both each cut, committing
them with the cut's outputs only once every consumer accepts. Each cut gives the scene T1's
completion and U1's music reply as a `TrackReply` value. The scene's `StopColourEffects` and
`StartColourEffect` go to
`effects::palette::play_cut` in the order the scene asks, the start carrying the
`ColourEffectRef` the scene's content names, then one advance for each frame the cut finished. The
engine publishes the picture the step reports. On a cut whose picture is its draws, they go to the
sprite budget as the `Capped` draws `SceneDraw::budget` gives, in the scene's order, `exact::oam`
writes each piece at the column and row the scene gives, or parked when it hides, and the affine
plane of the scene's pose is handed over. A cut whose picture is none holds the sprite table and the
plane.
The departure reads the scene's stage and dark wait for its own first dark frame and the setup.
At the hand-off the flight receives the running light's places.

### G1. The setup cut's two frames are T1's (#1049)

The cut that completes the setup finishes two frames. How many frames a cut finishes is T1's,
which no model owns yet. `explosion::Cut::Finished` carries the count as an input; the cases
read it from the record's finished-frame counter, as an observed input with its timing unproved.
It moves the finished-frame count and the light's advances; the scene itself takes one step.

### G2. The shaft's dispatch starts the colour effects with every place free

No owner before the station runs colour effects, so the shaft's dispatch starts the station with
every place free (world-palette-effects G1). The setup's stop clears them before the first
advance.

### G3. The departure's random draws and entry door stay game rules (#1018)

On which station cuts the random number advances, and when the room she left forgets its entry
door, are screens-departure's rules now (#1018: `CinematicRandomDraws`, `EntryDoorForgotten`). The
game reads this scene's stage and dark wait as the cut begins and hands it to the departure's
model. The fault `departure-station-cuts-skip-their-draws` guards the departure's draws.

### G4. No shipped cut hides a piece or fills the table

No settled cut of the shipped scene hides a piece or reaches the sprite budget's cap, so the
parked encoding and the `Capped` stop are exercised by vectors and the budget's own cases only.

### G5. A refused step is typed Unsupported

A step whose picture puts a draw's origin outside rows 0 to 255 is the model's refusal,
`explosion::Fault::Origin`. The shipped scene never reaches one.

## Ceres blackout and departure

Game asks a copy of the blackout scene for its room pass before drawing the countdown. The
scene uses the countdown sprites on the same cut that requests their drawing. Game then checks
that the scene asks for the same pass with those sprites present. Game assigns the ordinary
pass to the player. The locked HUD reads its stock, room name and explored cells as the last
ordinary frame left them. The carried blackout witness compares the timer's sprite looks.
It excludes their positions and the rest of OAM.

The departure setup marks all colour effect slots free before the station begins. No producer
runs before that setup cut, and the witness stops before the station could read those slots.
