# Which scene plays

## Header

The mode decides which scene follows the current scene on the new-file journey from power-on to
the Landing Site load. Each scene reports when it is ready to hand on. The active scene and the
report select the next owner. The report's timing comes from its producer.

Mechanisms: none

[World](../architecture/engine.md#the-world-state-world-1193) holds the live scene and its state.
The mode model reads its kind and the scene's end report. Game carries the scene's existing
typed outputs to their readers, including the chosen file, settings, brightness, room and
departure destination. The mode model selects the reader. The scenes supply their own values.
The platform supplies work opportunities and publication. The order within a scene is outside
this round.

This replaces the forward hand-ons in game production's `played/front_end.rs`
(`Screens::step`), `played/flight.rs` (the intro and arrival joins) and
`played/departure.rs` (the station and Landing Site load joins). The blackout's dispatch report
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
