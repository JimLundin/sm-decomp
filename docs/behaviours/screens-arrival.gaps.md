# Her arrival at Ceres as a new game begins: open gaps

What [the spec](screens-arrival.md) leaves to other domains or to records not yet taken, found
while wiring the #1006 round (integrator, 2026-11-28). Each names the input, who should produce
it and how the engine stands in for it until then. The decode notes keep the addresses.

### G1. Her figure as she is made

`ANewGameBegins` hands on her place, her prior centre and her facing (`Screen`), and
samus-movement's `NewlyCreated` makes her movement State from them. Her look as she is made is
already samus-appearance's initialization (its §1.6). Her figure is still game's: its fresh actor
(`fresh`) puts the pose `NewlyCreated` makes in the plain sprite, until samus-appearance
(#1064, or its next round) takes it.
Game has no prior-centre field apart from her place, which is the same value at the new game.

### G2. The colours as the new game begins

The flight hands on the brightness alone (screens-flight's hand-on, #1014). The screen's colours
and their goal are world-doors' palette as it stands. Game's flight holds no colours, so the
replay reads both from the admitting record, an observed input of
the scoped run with its timing unproved. The continuous runs `any-power-on` and `any-fly-to-ceres`
also read them from the record, at the flight's hand-on cut partway through the run, with the same
timing unproved. Every record holds the goal colours black; the screen's colours are not.

### G3. The HUD before the status bar goes up

interface-hud has no value for a HUD that isn't up. Until the status bar goes up, under the forced
blank, the replay supplies the encoder's blank picture, never seen and never compared, and
`NewFileStatusBar` replaces it whole. interface-hud's next round needs a "not up" value.

### G4. Play time

A new file's play time is the file's (save-files, run-progress). The replay takes it from the
seed record.

### G5. The preparation's random draw

The preparation's frame of work draws the random number once as it begins. Game draws it
(`prepare_frame`) until shared-random states it (#1025).

### G6. When the loader begins the music pause and when the start is ready

Both are the start's loading's (R2 and C1, with T1's lag), borrowed from the records: the pause
begins on the first finished cut whose stack holds the music pause's caller, and the start is
ready as the game state turns to the fade in, 8 frames after the status bar goes up. The loader
must report both. Game refuses news on a frame it doesn't finish (`Fault::ArrivalNews`).

### G7. A seed inside the music pause

The music pause has no RAM of its own, so a seed record shows the status bar's wait only as up
(the HUD buffer written) or not. A seed is read as `NotBegun` or `Up`. No supported run seeds
inside the pause.

### G8. Other domains' State at the new game

Game's own start still sets the doors in play with no actors awaited
(world-doors), the station with nothing cleared and the stage calm (boss-ceres-ridley), and the
HUD's video mode (game's encoder). Each domain needs a new-game entry of its own.

### G9. The station she starts from

Which station a new file starts at is the fresh file's (save-files, #1020), not something the
ROM's table states. The import fixes it itself (`STATION = 0`, the first of the Ceres station's)
until save-files hands on the new file's station.

## Ceres arrival: the new game's HUD mode

Game selects small tiles and puts the HUD above the room at new-game setup. The display mode
still needs a model owner.
