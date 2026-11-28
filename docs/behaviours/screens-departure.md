# From the elevator to the Landing Site

Vectors: [screens-departure.toml](../../scenarios/vectors/screens-departure.toml).

## Header

The [blackout](screens-blackout.md) dispatches the station explosion once the elevator's save
is done. This domain carries the run from that cut to the Landing Site load: which scene
takes each cut, the random numbers the two cinematics draw, the room she left and the run
the flight inherits from the station. The [station explosion](screens-explosion.md) and the
[flight to Zebes](screens-zebes.md) own their own frames, pictures, sounds and hand-offs.
The Landing Site load owns its work and its own random draws. Health owns the energy the
flight restores. The game clock and the random sequence own their arithmetic.

It reads, on each cut: whether the cut finished, the station's stage as the cut begins (in
its dark opening, in setup, running, or handed off to the flight), whether the flight asked
for the Landing Site load on the cut, and the loader work offered. It reads once, from the
blackout's dispatch: the finished frame count, her Health with its capacity, the subtitle
choice, the colours and sprites last published, the destination and the room she left.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| scene | Station, Flight or Loading | SceneTakesTheCut, CinematicRandomDraws |
| first cut | whether the station has yet to take a cut | CinematicRandomDraws |
| new work | whether the next cut begins new work: true after a finished cut | SceneTakesTheCut, CinematicRandomDraws |
| entry door | the door she entered the room she left through, or none | EntryDoorForgotten, the Landing Site load |
| carried run | Health and capacity, subtitle choice, destination; the station's finished frames, colours and sprites | SceneTakesTheCut, the flight |
| load opened | whether the Landing Site load has opened, once Loading | SceneTakesTheCut |

All of it is State: a caller can set any value above and read it back. The random number is
the random sequence's; this domain says on which cuts it advances.

### SceneTakesTheCut
- kind: Timing
- summary: The station takes the cuts until it hands off, then the flight, then the Landing Site
  load.
- switch: Fixed
- the blackout dispatches on a cut → the station takes that same cut as its first. The cut begins
  new work [R-dispatch-242].
- a cut while the station has not handed off → the station takes it [R-dark-243, R-setup-251,
  R-setup-283].
- the first cut that begins with the station handed off → the flight starts with the station's
  finished frame count, colours and sprites and the carried Health, capacity, subtitle choice and
  destination, and takes that cut as its first [R-flight-1005, D-flight-starts].
- a cut while the flight runs → the flight takes it. The flight asking for the Landing Site load on
  a cut → the scene becomes Loading [R-flight-1014, R-handoff-2123].
- loader work that opens the load, on a cut that begins new work while Loading → the load opens with
  the flight's destination. Later loader work continues it on any cut. Opening on a cut that doesn't
  begin new work, opening a load already open, or loader work before Loading → refused, nothing
  changes [D-loader-opens, D-loader-waits, D-loader-early].
- a cut finishes → the next cut begins new work. A cut doesn't finish → the next cut doesn't
  [R-setup-251, R-flight-1014].
- checked: oracle (R-dispatch-242, R-dark-243, R-setup-251, R-setup-283, R-flight-1005,
  R-flight-1014, R-handoff-2123, D-flight-starts, D-loader-opens, D-loader-waits, D-loader-early)

### CinematicRandomDraws
- kind: Timing
- summary: The cinematics draw one random number per frame of their own, on the cuts that frame
  lands on.
- switch: Fixed
- the station's first cut → one draw [R-dispatch-242].
- the station's other cuts while it is in its dark opening → no draw [R-dark-243].
- the station in setup or running, the cut finishes → one draw; it doesn't finish → no draw
  [R-setup-251, R-setup-283, R-stall-306, R-stall-333, D-station-stall].
- the flight, a cut that begins new work → one draw, finished or not; a cut that doesn't → no draw
  [R-flight-1005, R-flight-1014, R-flight-1015, D-flight-stall].
- loader cuts → no draw from this domain [D-loader-opens].
- checked: oracle (R-dispatch-242, R-dark-243, R-setup-251, R-setup-283, R-stall-306, R-stall-333,
  R-flight-1005, R-flight-1014, R-flight-1015, D-station-stall, D-flight-stall, D-loader-opens)

### EntryDoorForgotten
- kind: Mechanic
- summary: Once the station's setup begins, the room she left keeps no entry door, so the Landing
  Site load starts her without one.
- switch: Fixed
- a cut that begins with the station in setup → the entry door becomes none. It stays none through
  the flight and is what the Landing Site load reads [R-setup-251, D-flight-starts].
- the station in its dark opening → the entry door stays as the blackout left it [R-dark-243].
- checked: oracle (R-setup-251, R-dark-243, D-flight-starts)
