# From the elevator to the Landing Site

Mechanisms: types::colour_effects, types::palette, types::whole_energy

Vectors: [screens-departure.toml](../../scenarios/vectors/screens-departure.toml).

## Header

The [blackout](screens-blackout.md) dispatches the station explosion once the elevator's save
is done. This domain carries the run from that cut to the Landing Site load: which scene
takes each cut, the random numbers the two cinematics draw, the room she left and the run
the flight inherits from the station. The [station explosion](screens-explosion.md) and the
[flight to Zebes](screens-zebes.md) own their own frames, pictures, sounds and hand-offs.
The Landing Site load owns its work and its own random draws. Health owns the energy the
flight restores (`EnergyRefilled`) and her start of play as the load begins (`PlayStarts`).
The game clock and the random sequence own their arithmetic.

It reads, on each cut: whether the cut finished, the station's stage as the cut begins (in
its dark opening, in setup, running, or handed off to the flight), whether the flight asked
for the Landing Site load on the cut, and the loader work offered. How many frames a finished
cut finishes is T1's, two on the station's setup cut
([screens-explosion G1](screens-explosion.gaps.md#g1-the-setup-cuts-two-frames-are-t1s-1049)).
The station takes one step on that cut, so this domain reads only whether it finished. On the
cut that begins with the station handed off it reads what the station hands on: the finished
frame count as the station's cuts left it, her Health ([samus-health](samus-health.md)'s
State) and her energy capacity, a `WholeEnergy` count, the subtitle choice, the palette and
sprites the station last published, the colour effects' places with the navigation light
running in them, and the destination. The flight starts with those values; this domain keeps
only the destination, for the load. It reads the room she left once, from the blackout's
dispatch, and keeps only its entry door.

This domain now decides the cinematics' random draws and the entry door, which the station's
gaps left to the engine in
[G3](screens-explosion.gaps.md#g3-the-departures-random-draws-and-entry-door-stay-game-rules-1018).

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| scene | Station, Flight or Loading | SceneTakesTheCut, CinematicRandomDraws |
| first cut | whether the station has yet to take a cut | CinematicRandomDraws |
| new work | whether the next cut begins new work | SceneTakesTheCut, CinematicRandomDraws |
| entry door | the door she entered the room she left through, or none | EntryDoorForgotten, the Landing Site load |
| destination | where the load takes her: LandingSite, from the flight's start until the load opens | SceneTakesTheCut, the Landing Site load |
| load opened | whether the Landing Site load has opened, once Loading | SceneTakesTheCut |

All of it is State: a caller can set any value above and read it back. The station's hand-on
values are an input on one cut, not State here. The subtitle choice is EnglishOnly or
WithJapanese. A destination is LandingSite or BackToCeres; only LandingSite can be carried. The
random number is the random sequence's; this domain says on which cuts it advances.

The flight asks for the Landing Site load only on a cut that finishes
([screens-zebes](screens-zebes.md) `LandingSiteLoadBegins`; a stalled cut sends nothing), so
Loading always begins with new work and the load can open. Loading without new work, where every
cut is refused [D-loader-waits], is a state a caller can set but a run never reaches.

### SceneTakesTheCut
- kind: Timing
- summary: The station takes the cuts until it hands off, then the flight, then the Landing Site
  load.
- switch: Fixed
- the blackout dispatches on a cut → the station takes that same cut as its first. The cut begins
  new work [R-dispatch-242].
- a cut while the station has not handed off → the station takes it [R-dark-243, R-setup-251,
  R-setup-283].
- the first cut that begins with the station handed off, its destination LandingSite → the
  flight starts with the values the station hands on that cut: the finished frame count, her
  Health and capacity, the subtitle choice, its last palette and sprites, the colour effects'
  places, and the destination, which this domain keeps. The flight takes that cut as its first
  [R-flight-1005, D-flight-starts].
- the station hands off with the destination BackToCeres → refused: no flight starts, the cut
  draws nothing and nothing changes [D-back-to-ceres-refused].
- a cut while the flight runs → the flight takes it. The flight asking for the Landing Site load on
  a cut → the scene becomes Loading [R-flight-1014, R-handoff-2123].
- loader work that opens the load, on a cut that begins new work while Loading → the load opens with
  the kept destination and the entry door [D-loader-opens].
- loader work that continues the load, once it has opened → accepted on any cut, whether or not it
  begins new work [D-loader-opens].
- an accepted loader cut → the next cut doesn't begin new work: the load runs as one frame of work
  across its cuts [D-loader-opens].
- refused, with nothing changed: opening on a cut that doesn't begin new work [D-loader-waits];
  opening a load already open [D-loader-opens]; continuing a load not yet opened
  [D-loader-continue-early]; loader work before Loading [D-loader-early]; a scene cut, finished or
  not, while Loading [D-loading-scene-cut].
- a scene cut finishes → the next cut begins new work. It doesn't finish → the next cut doesn't
  [R-setup-251, R-flight-1014].
- checked: oracle (R-dispatch-242, R-dark-243, R-setup-251, R-setup-283, R-flight-1005,
  R-flight-1014, R-handoff-2123); constructed (D-flight-starts, D-back-to-ceres-refused,
  D-loader-opens, D-loader-waits, D-loader-continue-early, D-loader-early, D-loading-scene-cut)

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
  R-flight-1005, R-flight-1014, R-flight-1015); constructed (D-station-stall, D-flight-stall,
  D-loader-opens)

### EntryDoorForgotten
- kind: Mechanic
- summary: Once the station's setup begins, the room she left keeps no entry door, so the Landing
  Site load starts her without one.
- switch: Fixed
- a cut that begins with the station in setup → the entry door becomes none. It stays none through
  the flight and is what the Landing Site load opens with [R-setup-251, D-flight-starts,
  D-loader-opens].
- the station in its dark opening → the entry door stays as the blackout left it [R-dark-243].
- checked: oracle (R-setup-251, R-dark-243); constructed (D-flight-starts, D-loader-opens)

## Source references

- [src/outcome.rs](../../crates/clean/screens_departure/src/outcome.rs)
  - `CinematicRandomDraws` (`RandomDraw`)
  - `SceneTakesTheCut` (`CutTaken`)
- [src/take.rs](../../crates/clean/screens_departure/src/take.rs)
  - `CinematicRandomDraws` (module, `flight_frame`, `station_draw`)
  - `EntryDoorForgotten` (module, `entry_door_kept`)
  - `SceneTakesTheCut` (module, `flight_starts`, `flight_takes`, `loader_accepted`, `loader_cut`,
    `next_cut_after`, `scene_cut`, `station_takes`, `take_cut`)
- [clean/types/src/departure.rs](../../crates/clean/types/src/departure.rs)
  - `EntryDoorForgotten` (`EntryDoor`)
  - `SceneTakesTheCut` (`DepartureScene`, `DepartureState::dispatched`,
    `FlightDestination::BackToCeres`)
- [game/src/production/played/departure.rs](../../crates/game/src/production/played/departure.rs)
  - `CinematicRandomDraws` (`Run::scene_cut`)
  - `SceneTakesTheCut` (`Fault::Timing`, `Run::load`, `Run::scene_cut`, `hands_on`)
- [verify/src/replay/departure/scoped.rs](../../crates/verify/src/replay/departure/scoped.rs)
  - `CinematicRandomDraws`
  - `EntryDoorForgotten`
  - `SceneTakesTheCut`
