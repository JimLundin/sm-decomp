# Which scene plays and how its frame runs

## Header

The mode decides which scene follows the current scene on the new-file journey from power-on to
the Landing Site load. [Modes vectors](../../scenarios/vectors/modes.toml) cover mode
selection. [Flow handoff vectors](../../scenarios/vectors/flow-handoffs.toml) cover saved
entry and departure display. Each scene reports when it is ready to hand on. The active
scene and the
report select the next owner. The report's timing comes from its producer.

Area crate: `flow`, module `modes`.

Mechanisms: none

Flow owns the mode, the scheduling of work at a hand-on, and the
[departure rows](screens-departure.md). Those rows preserve the departure's rule IDs and
evidence while the implementation moves into flow. The [room frame order](#connected-running)
is carried here as existing evidence for #1025 and belongs in `play`. Session owns progress
and time. The platform supplies work opportunities and publishes what the owners return.

`flow::modes::ModeEnd` (moved) is the end report the scheduler receives.
`flow::modes::HandOn` (add) carries the selected incoming owner and when it can take work.
The routing result carries its supplied entry value unchanged. It uses the same
carrier for any receiver, leaving the choice of concrete entry type to that receiver.
A flow-only fixture can select a mode using an invented entry value. Owners below
flow report exits and receive entry through their own types. Use the named owner's report
and entry seam, with the scheduler's bridge above
the owners. The table names the entry contracts; #1352 and #1017 own how the receiver
turns the contract into entry State.

This replaces the selection in game's `frame/scene_mode.rs`, `frame/front_end.rs`,
`production/escape_departure.rs`, and the mode decisions in `production/played/front_end.rs`
and `production/played/departure.rs`. Platform encoders stay with their outputs.

| Quantity | Domain type and unit | Read by |
| --- | --- | --- |
| Current scene | `Mode`, one of the scenes named in the table below | All entries |
| Scene end | Optional `ModeEnd`, one typed report at the hand-on point | All entries |
| Next scene | Optional `Mode`, the incoming owner for work after the report | output |

The current scene is the mode portion of World state and can be restored by the caller.
The mode selection table keeps no additional state. The departure rules own their
cut readiness and kept entry values. Scene names and report names in the following table
are distinct typed values. A report is available once, at the producer's hand-on point.

Report means the producer's observable end. Admission selects and carries an incoming
owner. First work is when that owner can step. The hand-on has one of three work
opportunities: this cut, the following cut, or the next cut that begins new work.
Admission may prepare an entry on the report cut without stepping the incoming owner.

| Scene | End report and authority | Receiving entry data | Admission and first work |
| --- | --- | --- | --- |
| PowerOn | BootSettled ([Settling](screens-boot.md#settling)) | Title takes the final `render::light::ScreenLight` through `scenes::title::TitleState::begun`. | 271, same cut [C-hand-on-title]. |
| Title | FileSelectReady ([Leaving the title](screens-title.md)) | FileSelect takes `render::light::ScreenLight` through `scenes::file_select::FileSelectState::begin`. | Admit 392; first work 393 [C-hand-on-file-select]. |
| FileSelect | OptionsReady ([OptionsBegins](screens-options.md#optionsbegins)) | `scenes::options::HandOn` (add) receives the existing `scenes::options::FileStart` plus the retained chosen `save_files::RunSnapshot`. | Admit 464; first work 465 [C-hand-on-options]. |
| Options | NewFileReady ([OptionsLeave](screens-options.md#optionsleave)) | Intro takes `scenes::intro::HandOn` (add), below. | Admit 568; first scene work 569 in the witnessed run [C-hand-on-intro]. |
| Intro | IntroFinished ([IntroEnds](screens-intro.md#introends)) | `scenes::flight::HandOn` (add) receives the carried finished-frame count and `shared_random::RandomSequence`. | Admit 7512; first work 7513 [C-hand-on-ceres-flight]. |
| FlightToCeres | CeresFlightFinished ([FlightEnds](screens-flight.md#flightends)) | `scenes::arrival::HandOn` (add) receives the final `render::light::ScreenLight`. | End 8314; admit and first work on 8315 [C-hand-on-arrival]. |
| Arrival | ArrivalFinished ([PlayBegins](screens-arrival.md#playbegins)) | `play::RoomEntry` (add) receives the already loaded room as an opaque carried value. The world carries player and run state beside it. Arrival publishes its final light through render. | Admit 8537 after the last fade; first work 8538 [C-hand-on-rooms]. |
| Rooms | ElevatorLocked ([ElevatorStopsSamus](screens-blackout.md#elevatorstopssamus)) | `scenes::blackout::Surroundings` receives the elevator observation and carried room facts. | Admit on the reach at 13236; first locked room work 13237 [C-hand-on-blackout]. |
| Blackout | StationDispatched ([DepartureHandoff](screens-blackout.md#departurehandoff)) | `scenes::explosion::HandOn` (add) receives the blackout report and carried run, as in the [departure rows](screens-departure.md). | 13314, same cut [C-hand-on-station]. |
| Station | ZebesFlightReady ([SceneBlacksOut](screens-explosion.md#sceneblacksout)) | `scenes::zebes::HandOn` (add) receives the inherited run and Landing Site destination. | End 14076; admit and first work on 14077 [C-hand-on-zebes-flight]. |
| FlightToZebes | LandingLoadReady ([LandingSiteLoadBegins](screens-zebes.md#landingsiteloadbegins)) | `rooms::LandingLoadEntry` (add) receives `rooms::NamedStart` and `Option<types::DoorwayId>`. | Admit 15195; first new work on 15196 [C-hand-on-load]. |
| LandingLoad | none in this round | The loader owns any further room entry. | [Departure loader rows](screens-departure.md#scenetakesthecut). |

The arrival-to-play entry forwards the already loaded room opaquely, as in
C-hand-on-rooms. [#1352](https://github.com/JimLundin/sm-decomp/issues/1352) owns the concrete
room entry and its installation.
The room frame starts on the opportunity the table gives it, using #1025's order.

The Options-to-Intro entry is `scenes::intro::HandOn` (add in `scenes::intro`).
It carries the selected `types::options::Settings` (language, weapon reset, moonwalk)
and the chosen file's `save_files::PlayerProfile`. Intro uses current energy, reserves,
owned and equipped gear, control bindings and ammunition from that file. Preserve the
control bindings even when options changes a special setting. These are durable inputs.
[#1017(a)](https://github.com/JimLundin/sm-decomp/issues/1017) owns deriving initial intro
and actor State, timing, pending work and visibility. Intro entry work depends on that
issue's cut policy.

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
- `Options` with `NewFileReady` → admit Intro on the join after the leave fade,
  with the selected settings and chosen profile [R-intro, C-file-intro, C-hand-on-intro].
- The receiving intro uses the selected settings. The settings still present in the file
  belong to the unchanged file data. Bindings and directions stay as the file supplied them
  [C-file-intro].
- checked: oracle (R-intro); constructed (C-file-intro, C-hand-on-intro).

### FileStartRoutes

- kind: mechanic and timing
- summary: the chosen file's restart point selects who receives the file and settings.
- switch: Fixed
- At file select's options opening opportunity, no recognized `FileBegins` from save memory
  → options admission is Unsupported. There is no menu exit report, the file select state
  is carried and no menu work runs [C-file-unknown].
- The menu owns when its `scenes::options::WayOut` is offered, including the fade for Intro,
  Escape and CeresArrival, and the immediate start path without a fade for InPlay. The
  receiving flow bridge takes the existing `types::options::FileBegins`, interpreted once
  from the four start-game menu exits. IntroBegins offers Intro; EscapeBegins offers Escape;
  CeresBegins offers CeresArrival; PlayContinues offers InPlay. The bridge produces a
  `flow::modes::ModeEnd` as follows [OptionsLeave](screens-options.md#optionsleave).
- Intro → `NewFileReady`, using `IntroAfterOptions` [R-intro, C-file-intro].
- Escape → `SavedEscapeReady`, selecting Station with `scenes::explosion::SavedStart`
  (add) [C-file-escape].
- CeresArrival → `SavedArrivalReady`, selecting Arrival with `scenes::arrival::SavedStart`
  (add) [C-file-ceres].
- InPlay → `SavedRoomReady`, selecting Rooms with `play::SavedStart` (add)
  [C-file-in-play]. The start choice skips the fade; the start path offers the
  hand-on at its dispatch opportunity.
- The three saved entries carry `save_files::RunSnapshot` and selected
  `types::options::Settings`. The snapshot keeps the restart location, profile,
  progress, maps and retained data. The selected settings can differ from those
  in the profile. Admission to these entries reports Unsupported until #1352
  owns saved entry. Flow still selects the target and passes the payload unchanged.
- Back to file select and controller settings remain menu exits outside this round
  [OptionsLeave](screens-options.md#optionsleave).
- checked: constructed (C-file-escape, C-file-ceres, C-file-in-play, C-file-unknown).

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
Options and the intro admit their successors at the exit cut. Their next scene
work begins on the following opportunity in the witnessed run. Ceres arrival starts
on the opportunity after the flight's last cut. The arrival fade's last step and the
elevator's reach are work of their outgoing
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
