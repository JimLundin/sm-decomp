# Arrival at Ceres

[Arrival](../../screens/screens-arrival.md) begins when Flight hands the new file to the station.
The continuous run and a recording started inside Arrival have different inputs.

### G1. Her figure as she is made

`player::State::appears` builds Samus's movement, plain figure and appearance together.
Her previous centre equals her starting position. A separate previous centre would need
a start that distinguishes them.

### G2. The colours as the new game begins

Flight retains the outgoing picture while the loader prepares the room. A fresh file begins
with a black colour goal. A scoped recording supplies its own goal once at the seed. Room
art replaces only the colours it owns, so the untouched entries distinguish these origins.
The ready picture replaces the outgoing picture at arrival cut 192. The first lit sprite
sample follows at 194. The exact timing of the intervening work remains open under G6.

[First-room sources and controls](screens-arrival.decode.md#first-room-colours)

### G3. The HUD before the status bar goes up

`HudState::before_new_file` supplies the dormant HUD under blanking. The new-file status
bar draws the opening preview and energy gauge from the file's supplies. There is no
visible status bar to compare during the blank interval.

### G4. Play time

The running game carries the started file's play time through Flight. A recording that
begins inside Flight or Arrival supplies the time at that seed.

### G5. The preparation's random draw

The first opportunity to begin preparation advances the shared sequence once.
The checkpoint retains whether preparation began. Later waits do not spend another draw.
The timing of that first opportunity is still supplied.

### G6. Music and readiness

The declared [preparation schedule](../../../../scenarios/replay/index.toml) supplies graphics
and actor work, the final music wait at local cut 164 and readiness at 192. The harness
checks those declarations against a separate reading of the recording. The recorded
timing gives no evidence that the loader can predict either event. Readiness cannot
arrive on a frame that fails to finish its work.

### G7. A seed inside the music pause

A recording shows whether the status bar is up. It does not distinguish a pause in
progress from the other work before the status bar. No supported run starts mid-pause.

### G8. Initial room state

The new file enters with fresh progress and no earlier room screens. The room loader
installs the station's terrain, doorway rule, camera, scroll placements and population.
Game still sets the doors to ordinary play and the initial station stage to calm.
A checkpoint inside the room retains the live screens and pending scroll contacts.

### G9. The station she starts from

The importer maps `StationStart` to Ceres station zero. The fresh file still needs to
supply that choice if another starting station becomes available.

## The picture at the shaft

The ordinary tiled comparison uses the installed sprite bank once common art is ready.
The recorded view supplies sprite placement, sizes and surrounding colours. The turning
shaft, the doorway and standalone starts before common setup still use the recorded bank.
The shaft comparison takes the upper HUD band and the room below it from the recorded
aperture. Standalone room starts also supply the initial display layout. The full split,
haze and final composition remain open. Game selects small tiles and puts the HUD above
the room at setup.
