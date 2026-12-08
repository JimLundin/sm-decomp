# Doors between rooms, part 1, the passage: open gaps

What [the spec](world-doors.md) leaves to other domains or to records not yet taken, found while
writing it (observer, 2026-11-13). Each names the rows, the frames and the quantity; the decode
notes keep the addresses. The integrator adds the gaps wiring finds; the observer answers them
in the spec, or in the spec of the domain a gap belongs to.

### G1. Doors up and down, and a doorway's own speed, have no record

No cached row passes a door up or down, or one whose doorway gives her speed: `SettingOff`,
`Sliding`, `Carrying` and `WhereSheLands` state them from the original only, with constructed
vectors. A short movie through a vertical door would check the 224 px slide, the up door's 32 px,
the 57-frame slide's still first frame, and, for a door up, the slide's step two frames after the
view sets off.

### G2. Colours other domains write during the fades

The passage's fades are exact over every frame of work but 29, each another domain's write:
- 17 in `boss-kraid-defeated` (colours 113 to 115): Kraid's corpse, rewritten at each enemy run
  while the room darkens (Kraid's family, C1).
- 12 in `chain-any-0010-DF8D` (colours 41 to 46, BG palette 2 colours 9 to 14): the Ceres door of
  the elevator room (B8's later piece, the elevator room), whose run cycles the elevator beacon's
  six colours by the frame count, at each enemy run while the fade's step is 0. In the passage
  that is the fade in's first frame of work, so the beacon's colours are set there and faded from
  there.

The harness masks both under their writer until those domains output them.

### G3. The colours the loading writes straight to the screen

While the screen is dark the room's loading writes some colours to the screen directly, not to
the colours it heads for (the enemies' palettes, sprite palettes 6 and 7; 182 colours over the
17 cached loadings). The harness reads them, an input, on the frame `Arriving` ends. R2 and C1
must output them; until then the engine's free run takes them from its own loading.

### G4. The waits' answers come from audio

`Quieting` waits for the sound requests to be sent and `Music { started: false }` for the music;
both answers are U1's. The music's is decoded from the music's queue as the frame of work finds
it: the queue takes one step at the frame of work's start (an entry whose delay runs out is
played and leaves the queue), then the music is ready when no entry is left (41 of 41 cached
waiting frames of work, `chain-any-0005-E06B` among them, 25 frames of work into Ridley's room).
U1 owns the queue's step. No indexed case witnesses the first-entry Quieting requests until the
played run carries the sound queue; until then the played run borrows the sounds sent and the
music ready at each cut.

### G5. Passage turn readiness and frame publication (T1)

The lock supplies both cut facts until T1 models them (MODEL §1 decision 35).
During the Ceres return fade five turns prepare their changes before a later
finished frame publishes them. T1 owns partial writes in a turn. The contents'
fetch has no cut of its own and waits for the slide, which the passage owns.
In the previously recorded passages it ended with the slide.

### G6. Her sounds at the door and at the end (samus-appearance)

The passage asks for `AtTheDoor` on its first frame of work and `SpinAgain` on its last; which
sound plays is hers. On record (18 doors, 16 ends): at the door, spinning or wall jumping, the
spin's end sound; otherwise, shoot not held and her charge under 16, a silence; otherwise none.
At the end, spin jumping: the screw attack's sound in the screw attack poses, the space jump's in
the space jump poses, else the spin's; wall jumping, by how far her animation has run, the screw
attack's, the space jump's or the spin's; otherwise none. samus-appearance's observer is to take
these into its spec.

### G7. A door into another area (integrator, 2026-11-28)

A held door whose doorway's room is in another area is refused as `Fault::NewArea` on the touch's
frame, before the frame is committed: the HUD's map of the other area and the area's loading
have no producer in the played loop. No cached row's touch leads into another area.

### G8. The doors' State has no durable codec (integrator, 2026-11-28)

`Doors` (with `Passage` and `Door`) derives no serde, and the crate's manifest lists serde only
as a dev-dependency, so the engine can't hold it in the State, since the codec needs serde
(MODEL decision 29), and the played owner that steps them has no checkpoint codec until it does. The
model asks for serde as a normal dependency: the manifest change is an engineer lane's, and the
derives on the State are the next implementer round's.

### G9. No case compares the held door itself (root, 2026-11-28)

No indexed case compares the held door directly: its doorway against the door the record holds,
or its dark flag against the two rooms' flags. Its effects are compared (the next room built, the
arrival, the fades), and planted faults on the door cells, the dark flags and the arrival each
move 9 to 17 played runs. The return-fade witness builds its touch from the door the record
names. A direct comparison of the held door goes to the domain's next round.

### G10. The top row drawn before an upward slide (observer, #1451)

For a door `Up`, the original draws the top row of tiles the slide first shows on
`BeforeTheSlide(0)`, the frame of work before the passage's load, from the old room's level
data, since the next room is built only on `BeforeTheSlide(1)` (decode notes: Building). The
passage no longer reports it as a call; drawing the tile layers is the video encoder's (E2). E2
states no row for which room's data that row is drawn from, so an encoder that draws it from the
next room shows another row on that frame than the original. No cached row passes a door up.
Owner: E2. Settled by: a passage up, comparing the tile layer at `BeforeTheSlide(0)` and
`BeforeTheSlide(1)`.

### G11. Ridley's silence as he is placed, beside the passage's own (observer, #1451)

Into Ridley's room the original asks, on `Arriving`'s second frame of work, the passage's silence
and the room's set (`ArrivingMusic`) and then Ridley's own silence as he is placed
(boss-ceres-ridley's `RidleyPlaced`, a sender row of the music request): `chain-any-0005-E06B`
records 179 and 184 (decode notes, the room's music). The room loader answers the population on
the load's frame, three frames of work earlier, so a placing that asks for music there would ask
before the passage's requests and three frames early, and the set would load at another frame,
moving the end of the passage's wait for the music. Neither request reaches the music today: game
wires no placing's music and reads the music's readiness from the records. Owners: this spec and
boss-ceres-ridley, before either request is wired. Settled by: a rule that a placing's music
requests at a passage join on `Arriving`'s second frame of work after the passage's own, checked
on `chain-any-0005-E06B`'s queue from 179 to 279.
