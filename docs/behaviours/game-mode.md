# Which scene plays and how its frame runs

## Header

The mode decides which scene follows the current scene on the new-file journey from power-on to
the Landing Site load. Each scene reports when it is ready to hand on. The active scene and the
report select the next owner. The report's timing comes from its producer.

Mechanisms: none

[World](../architecture/engine.md#the-world-state-world-1193) holds the live scene and its state.
The mode model reads its kind and the scene's end report. Game carries the scene's existing
typed outputs to their readers, including the chosen file, settings, brightness, room and
departure destination. The mode model selects the reader. The scenes supply their own values.
The platform supplies work opportunities and publication. The connected running frame
uses the order specified below.

This replaces the forward hand-ons in game production's played/front_end.rs
(`Screens::step`), frame/power_on.rs (the run's change from the screens to the flight),
played/flight.rs (the intro and arrival joins) and
played/departure.rs (the station and Landing Site load joins). The blackout's dispatch report
comes from the [blackout](screens-blackout.md#departurehandoff). The running mode can be checked
at a replay cut. A replay seed's initial mode is supplied by the caller.

| Quantity | Domain type and unit | Read by |
| --- | --- | --- |
| Current scene | `ModeKind`, one of the scenes named in the table below | All entries |
| Scene end | Optional `SceneEnd`, one typed report at the hand-on point | All entries |
| Next scene | Optional `ModeKind`, the incoming owner for work after the report | output |

The current scene is the mode portion of World state and can be restored by the caller.
The mode model keeps no additional state. Scene names and report names in the following table
are distinct typed values. A report is available once, at the producer's hand-on point.

| Scene | Legal scene end | Authority for the report |
| --- | --- | --- |
| PowerOn | BootSettled | [Settling](screens-boot.md#settling) |
| Title | FileSelectReady | [Leaving the title](screens-title.md) |
| FileSelect | OptionsReady | [Beginning options](screens-options.md#optionsbegins) |
| Options | NewFileReady | [OptionsLeave](screens-options.md#optionsleave), IntroBegins |
| Intro | IntroFinished | [IntroEnds](screens-intro.md#introends) |
| FlightToCeres | CeresFlightFinished | [FlightEnds](screens-flight.md#flightends) |
| Arrival | ArrivalFinished | [PlayBegins](screens-arrival.md#playbegins) |
| Rooms | ElevatorLocked | [ElevatorStopsSamus](screens-blackout.md#elevatorstopssamus) |
| Blackout | StationDispatched | [DepartureHandoff](screens-blackout.md#departurehandoff) |
| Station | ZebesFlightReady | [SceneBlacksOut](screens-explosion.md#sceneblacksout), Landing Site route |
| FlightToZebes | LandingLoadReady | [LandingSiteLoadBegins](screens-zebes.md#landingsiteloadbegins) |
| LandingLoad | none in this round | [SceneTakesTheCut](screens-departure.md#scenetakesthecut) |

### Connected running scope

This entry covers the ordinary running scope with a plain figure and its optional early mini-map.
It replaces the choice of turn and the values passed between owners in
production/connected.rs's frame. Game keeps admission and atomic installation
of each owner's returned state. The scope reads Movement, Appearance and Camera's existing types
and HUD's existing mini-map input. It leaves geometry, clip rules, following, graphics, sound
permissions and consumer implementation to their owning domains.

| Quantity | Unit and domain type | Read by |
| --- | --- | --- |
| playing figure | one Appearance Figure, as the previous frame left it | Appearance, Movement |
| early position | one Movement Position, after her moves | mini-map |
| completed motion | one Movement Outcome and the resulting Samus State | Appearance, Camera |
| completed turn | one successful connected frame | frame continuation |


## Entries

### TitleAfterBoot

- kind: mechanic and timing
- summary: after the startup settles, the title owns the screen.
- switch: none
- `PowerOn` with `BootSettled` → `Title` [R-title].
- checked: oracle (R-title).

### FileSelectAfterTitle

- kind: mechanic and timing
- summary: file select follows the title when it goes dark for the menu.
- switch: none
- `Title` with `FileSelectReady` → `FileSelect` [R-file-select].
- checked: oracle (R-file-select).

### OptionsAfterFileSelect

- kind: mechanic and timing
- summary: confirming the file hands on to its options.
- switch: none
- `FileSelect` with `OptionsReady` → `Options` [R-options].
- checked: oracle (R-options).

### IntroAfterOptions

- kind: mechanic and timing
- summary: the new-file choice hands on to the intro as the options screen goes dark.
- switch: none
- `Options` with `NewFileReady` → `Intro` [R-intro].
- checked: oracle (R-intro).

### FlightAfterIntro

- kind: mechanic and timing
- summary: the last page goes dark and the flight to Ceres takes over.
- switch: none
- `Intro` with `IntroFinished` → `FlightToCeres` [R-flight-to-ceres, C-flight-once].
- checked: oracle (R-flight-to-ceres); constructed (C-flight-once).

### ArrivalAfterFlight

- kind: mechanic and timing
- summary: the end of the Ceres flight hands on to the dark arrival.
- switch: none
- `FlightToCeres` with `CeresFlightFinished` → `Arrival` [R-arrival].
- checked: oracle (R-arrival).

### RoomsAfterArrival

- kind: mechanic and timing
- summary: the room owns ordinary play when the arrival fade reaches full light.
- switch: none
- `Arrival` with `ArrivalFinished` → `Rooms` [R-rooms].
- checked: oracle (R-rooms).

### BlackoutAfterElevatorLock

- kind: mechanic and timing
- summary: locking Samus at the escape elevator starts the blackout's room work.
- switch: none
- `Rooms` with `ElevatorLocked` → `Blackout` [R-blackout].
- checked: oracle (R-blackout).

### StationAfterBlackout

- kind: mechanic and timing
- summary: when the blackout dispatches, the station takes its first dark cut.
- switch: none
- `Blackout` with `StationDispatched` → `Station` [R-station].
- checked: oracle (R-station).

### FlightAfterStation

- kind: mechanic and timing
- summary: the station scene blanks and hands on to the flight to Zebes.
- switch: none
- `Station` with `ZebesFlightReady` → `FlightToZebes` [R-flight-to-zebes].
- checked: oracle (R-flight-to-zebes).

### LoadAfterFlight

- kind: mechanic and timing
- summary: the flight ends and the Landing Site load takes over.
- switch: none
- `FlightToZebes` with `LandingLoadReady` → `LandingLoad` [R-landing-load].
- checked: oracle (R-landing-load).

### SceneContinues

- kind: mechanic
- summary: the current scene keeps control when it has no applicable end to report.
- switch: none
- Any scene with no report → no hand-on. The scene keeps its mode [R-continues, C-no-end].
- A report paired with any scene other than its legal scene → no hand-on. The scene keeps its
  mode and the report starts nothing [C-flight-once, C-wrong-owner].
- checked: constructed (C-no-end, C-flight-once, C-wrong-owner).

### RunningFrame

- kind: mechanic
- summary: motion, the mini-map and the camera each read her at their own point in the frame.
- switch: none
- Ordinary running → Movement gets the playing figure's sprite and the Appearance cues that bear
  on her movement. Appearance uses that playing figure for the live clip and receives her
  movement events, dash, descent, vertical speed and newly selected figure. Camera follows
  with the completed Movement result
  [R-running, R-running-release, C-moving-and-turning].
- Early mini-map present → give the map her position after her moves, before any further
  displacement from aiming or fitting the new figure. Camera still follows completed Movement
  [R-map-distinct, R-map-equal, C-moving-and-turning].
- Early mini-map absent → the map has no turn [C-moving-without-map].
- checked: oracle (R-running, R-running-release, R-map-distinct, R-map-equal); constructed
  (C-moving-and-turning, C-moving-without-map).

## Order that matters

A scene's report changes the active owner before the next work that belongs to the receiver.
The report cut can still contain the outgoing owner's work. The boot's settling cut admits
the title's initial state, and the title plays its first finished frame on that same cut. The
title and file select finish their exit cuts before the next menu plays a frame.
Options and the intro admit their successors at the exit cut, before
either successor's next frame. Ceres arrival starts on the opportunity after the flight's
last cut. The arrival fade's last step and the elevator's reach are work of their outgoing
owners. The blackout dispatches at the start of new work after publishing the last room
picture, and the station takes that same cut. Station and Zebes flight publish their final
cuts before the next owner takes its first work.

### Connected running

Movement precedes the consumers of its result. The mini-map's earlier reading can be handed to it
after Movement returns if the early position is preserved. Appearance and Camera can independently
consume their Movement outputs in this scope. The schedule returns Movement, the optional MiniMap,
Appearance and Camera in that order. The Appearance cues that Movement uses concern the carried
figure and clip
and grant no permission to advance the live Appearance state twice.

The connected scope always reaches its selected owners on an admitted turn. A refusal leaves
the carried state and completed turn count intact. Admission requires the ordinary running
family available in this scope. Frame completion and hardware publication are outside this entry.
