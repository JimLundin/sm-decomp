# Which scene plays

## Header

The mode decides which scene follows the current scene on the new-file journey from power-on to
the Landing Site load. [Modes vectors](../../scenarios/vectors/modes.toml) cover mode
selection. [Flow handoff vectors](../../scenarios/vectors/flow-handoffs.toml) cover saved
entry and departure display. This round adds the music opportunities from power-on through
the flight to Ceres. Each scene reports when it is ready to hand on. The active
scene and the
report select the next owner. The report's timing comes from its producer.

Area crate: `flow`, module `modes`.

Mechanism spec: [Music request](audio-music-request.md) defines the music state, requests and replies.

Mechanisms: none

Flow owns the mode, the scheduling of work at a hand-on, and the
[departure rows](screens-departure.md). Those rows preserve the departure's rule IDs and
evidence while the implementation moves into flow. The [room frame order](running-frame.md)
is tracked by #1025 and belongs in `play`. Session owns progress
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

The opening schedule reads the menu's ordered `scenes::menu::FrameEnd` and
`scenes::cut::CutEnd` for the single-end Intro and Flight work. It receives
`scenes::file_select::FrameOfWork`, `scenes::options::LoadWorkEnd` (add),
the Intro's cut events under `IntroCutAdmission` and the flight's
`scenes::flight::FlightReport`. Add `flow::modes::MusicLoadTiming`, the platform's
permission for a set load to return during this cut, and
`flow::modes::OpeningWorkTiming`, which can admit work's end before a requested
frame end. The platform supplies the admitted cut timing under #1049.
Add `flow::modes::take_opening_cut` to use the selected `Mode` and the reports
to order music service, scene work and effects.

[Music request](audio-music-request.md) owns `sound::MusicRequestState`,
`sound::MusicReply`, selection, admission and hold. [Transport](audio-transport.md)
owns effect delivery and resident driver replies. This schedule forwards each scene's
ordered `sound::MusicRequest` offers and the live `sound::MusicReply` at the scene's
read. `scenes::intro::IntroCutEvent::Sampled` reports the Intro's new-work
sample and `scenes::flight::FlightReport::music_sample` reports the Flight's
readiness sample. Scene owners
retain their pad samples, stage and picture rules. Game carries the
checkpoint state and dispatches the entries Flow admits. The compared scope ends
at the flight's last work. Arrival startup and subsequent rooms and departures keep
their own timing, owners and scope.
At each reached effect step Flow forwards `sound::MusicEffects` to the effect sender.

The schedule replaces audio ordering assembled around the front-end and flight
continuations in `crates/game/src/frame/front_end.rs`, `front_end_admission.rs`,
`intro_timing.rs` and `flight_admission.rs`. The adjacent front-end and flight replay
adapters can then retire their scene music reply loans for this scope.

The platform calls flow for front-end mode handoffs, shaft dispatch and departure cuts.
[Scene bridge](../../crates/game/src/frame/scene_mode.rs) ·
[Front-end runner](../../crates/game/src/frame/front_end.rs) ·
[Shaft dispatch](../../crates/game/src/production/escape_departure.rs) ·
[Departure runner](../../crates/game/src/frame/departure.rs)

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
| Options | NewFileReady ([OptionsLeave](screens-options.md#optionsleave)) | Intro takes `scenes::intro::HandOn` (add), below. | The fade reaches the way out at 567. Admit on the following dispatch at 568. Intro first works at 569 [C-hand-on-intro, C-music-opening-launch]. |
| Intro | IntroFinished ([IntroEnds](screens-intro.md#introends)) | `scenes::flight::HandOn` (add) receives the carried finished-frame count and `shared_random::RandomSequence`. | Admit 7512; first work 7513 [C-hand-on-ceres-flight]. |
| FlightToCeres | CeresFlightFinished ([FlightEnds](screens-flight.md#flightends)) | `scenes::arrival::HandOn` (add) receives the final `render::light::ScreenLight`. | End 8314; admit and first work on 8315 [C-hand-on-arrival]. |
| Arrival | ArrivalFinished ([PlayBegins](screens-arrival.md#playbegins)) | Play continues with the room assembled at the start by `play::RoomEntry::build`. The world carries player and run state beside it. Arrival publishes its final light through render. | Admit 8537 after the last fade; first work 8538 [C-hand-on-rooms]. |
| Rooms | ElevatorLocked ([ElevatorStopsSamus](screens-blackout.md#elevatorstopssamus)) | `scenes::blackout::ElevatorEntry` (add) receives the lock and the completed ordinary reach pass. | Admit on the reach at 13236; first locked room work 13237 [C-hand-on-blackout]. |
| Blackout | StationDispatched ([DepartureHandoff](screens-blackout.md#departurehandoff)) | `scenes::explosion::HandOn` (add) receives the blackout report and carried run, as in the [departure rows](screens-departure.md). | 13314, same cut [C-hand-on-station]. |
| Station | ZebesFlightReady ([StationObservesCut](screens-explosion.md#stationobservescut)) | `scenes::zebes::HandOn` receives the inherited run and Landing Site destination. | End 14076; admit and first work on 14077 [C-hand-on-zebes-flight]. |
| FlightToZebes | LandingLoadReady ([LandingSiteLoadBegins](screens-zebes.md#landingsiteloadbegins)) | `rooms::LandingLoadEntry` (add) receives `types::NamedStart` and `Option<types::DoorwayId>`. | Admit 15195; first new work on 15196 [C-hand-on-load]. |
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
  The frame that reaches `OptionsStage::HandedOn` completes its outgoing pass.
  The next dispatch opportunity takes that exit from `scenes::options::NextPiece`
  on either a zero-end or one-end cut and supplies the mode end. A two-end cut
  starting at that stage refuses the whole cut under `OpeningMusicPass`
  [C-music-opening-launch, C-music-options-dispatch-without-end,
  C-music-options-dispatch-ends].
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
- checked: oracle (R-arrival); constructed (C-hand-on-arrival, C-music-flight-finish).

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
Options and the intro admit their successors at the exit cut. Their next scene
work begins on the following opportunity in the witnessed run. Ceres arrival starts
on the opportunity after the flight's last cut. The arrival fade's last step and the
elevator's reach are work of their outgoing
owners. The blackout dispatches at the start of new work after publishing the last room
picture, and the station takes that same cut. Station and Zebes flight publish their final
cuts before the next owner takes its first work.

### IntroCutAdmission

- summary: Ordinary cuts can give the Intro all its opportunities. An interruption can
  separate work and publication.
- kind: timing
- switch: none
- Intro is the active recipient and its first work is eligible, ordinary one-frame completion
  → admit new work, scene work end, room actor advance and prepared-frame publication. An ordinary hold
  admits no work. Preserve the completion supplied on either cut [C-admit-ordinary,
  C-admit-ordinary-hold].
- Eligible Intro, exceptional timing with one unambiguous declaration → admit new work,
  room advance and publication as supplied. An explicit offer of none of these permissions
  is valid. Preserve the cut's separate completion and let the Intro resolve the effects
  [C-admit-split, C-admit-empty].
- Eligible Intro with admitted cut timing → offer its scene work end at an admitted
  requested frame end, or at an early work end admitted by `OpeningWorkTiming`. Intro
  resolves that opportunity against its pending scene-only work. The publication permission has its own
  admission [C-music-opening-launch, C-admit-ordinary, C-admit-ordinary-hold,
  C-admit-resume-at-end].
- Exceptional timing identified as requiring a declaration, with the permissions missing
  or with incompatible declarations for the same cut → return typed coverage Unsupported
  before Intro changes state. The declaration provider identifies the exceptional cuts
  without inspecting model effects [C-admit-missing, C-admit-conflicting].
- The Intro is inactive, or its first work is still ineligible → withhold Intro admissions
  under Flow's hand-on and mode rules [C-admit-ineligible].
- checked: constructed.

## Music around opening work

A pass is one turn of the opening's work. A cut may end a pass, hold it open, or carry
two requested frame ends. Flow keeps whether the next pass can start, whether work
remains open, whether an Options dispatch still awaits its effect and requested end,
or whether work and effects have ended and their requested frame end is still ahead.
After an Intro pass retires, its producer can still have a prepared picture awaiting publication.
The music owner keeps whether its service awaits a set load. Scene State
keeps the active recipient and any admitted work that must continue. The world carries
all of these across a cut or checkpoint. At a hand-on the music owner stays with the
world. The next scene uses the existing owner and first-work opportunity.

| Quantity | Domain type and unit | Read by |
| --- | --- | --- |
| Opening cut's work timing | Existing ordered `scenes::menu::FrameEnd` completions or scene-equivalent timing, one cut. Intro also uses `IntroCutAdmission`. | `OpeningMusicPass`, `OpeningMusicSceneWork` |
| The cut admits a pending set load's return | `flow::modes::MusicLoadTiming`, `NoReturn` or `MayReturn`, one cut | `OpeningMusicLoad` |
| Work can finish before a requested frame end | `flow::modes::OpeningWorkTiming`, `AtFrameEnd` or `MayEnd`, one cut | `IntroCutAdmission`, `OpeningMusicPass` |
| Outer pass | Awaiting the next pass, work open, awaiting the options dispatch's effect and requested end, or awaiting the requested frame end after work and effects, one pass at a time | `OpeningMusicPass`, `OpeningMusicLoad` |
| Retained Intro publication | `scenes::intro::Publication` (add), the scene's prepared-picture status at cut entry and its returned publication | `OpeningMusicPass`, `OpeningMusicSceneWork` |
| Deferred mode end | An optional `ModeEnd` carried only at its admitted hand-on boundary | `OpeningMusicPass`, `OpeningMusicSceneWork` |
| An opening set still loading | Pending progress from `sound::MusicRequestState` | `OpeningMusicLoad` |
| Work's scene return | `ModeEnd` where a hand-on occurs, `scenes::file_select::FrameOfWork` at a File Select frame end, `scenes::options::LoadWorkEnd` for early Options work, `scenes::intro::IntroCutEvent::WorkCompleted` for a completed Intro frame | `OpeningMusicPass`, `OpeningMusicSceneWork` |
| Sampled reply and offers | `sound::MusicReply` per actual read, ordered `sound::MusicRequest` offers per work opportunity | `OpeningMusicSceneWork`, outputs |

### OpeningMusicPass

- summary: each pass gets music service before its work and one effect step after that work.
- kind: timing
- switch: none
- Power-on before settling → leave the gameplay music service and effect step idle. Boot
  keeps its own upload and logo timing [C-music-boot-settles].
- `BootSettled` → use `TitleAfterBoot` to admit Title on that cut. Open the first pass
  with service, then its work and effect step [C-music-boot-settles].
- Opening scene eligible for new work, the preceding pass has ended → open a pass on
  the next cut. Run one service at its start, including when its work extends past
  this cut. Once service is available, use the scene's admitted work
  [C-music-title-two-work, C-music-file-select-waits, C-music-opening-launch,
  C-music-flight-handoff].
- A pass that remains open → continue the same pass on later cuts. A requested
  File Select frame end whose report is `FrameOfWork::GoesOn` advances that menu's
  step and keeps the outer pass open. Its effect step waits for `Ends`
  [C-music-file-select-waits].
- A cut finishing zero frames reaches Title with service available → give Title the
  unfinished end. Its existing [TitleLoads](screens-title.md#titleloads) hold rule
  blanks the screen while setup is open. The pass stays open and spends no effect step
  [C-music-title-zero-end].
- Options already at `HandedOn` at cut entry and service available → allow its
  dispatch to report `NextPiece` with zero or one requested end. Follow
  `FileStartRoutes` for admission. On a zero-end cut, admit the receiver and preserve
  the dispatch pass awaiting its effect and requested end. Further holds leave it
  there. The requested end spends that pass's one effect step and retires it.
  A one-end dispatch spends effects and retires on its report cut. In either case,
  the receiver first works on an opportunity after retirement. No cut repeats
  the dispatch or starts another service while the dispatch pass is waiting
  [C-music-options-dispatch-without-end, C-music-options-dispatch-ends].
- The admitted work ends → apply its offers and run one effect step. If the requested
  frame end is also reached, retire the pass. Otherwise keep the pass awaiting that
  frame end. A cut with work still ahead spends no effect step
  [C-music-title-two-work, C-music-file-select-waits, C-music-flight-load, C-music-flight-finish,
  C-music-options-early-work, C-music-intro-early-work].
- An unfinished cut reports `scenes::options::LoadWorkEnd::Ended` or
  `scenes::intro::IntroCutEvent::WorkCompleted` → deliver the work and spend the effect step at that
  cut. The later requested frame end admits any pending publication and retires the pass
  without a second effect step or repeat work. If the published Intro picture reports
  `IntroFinished`, admit Flight on that cut and start its pass on the following cut
  [C-music-options-early-work, C-music-intro-early-work, C-music-opening-launch,
  C-music-intro-final-publication].
- A requested Intro frame end retires completed work while the producer reports
  publication pending → the Intro keeps its prepared picture after retirement. Flow
  uses the producer's pending status at the next cut entry. A cut with publication
  withheld keeps the picture pending. When publication is admitted, forward only
  that permission and consume the publication once. This applies on
  both unfinished and requested-end cuts. These cuts consume no fresh music service,
  new frame work, offers or effect step. A requested end on a retained-publication cut
  belongs to that continuation. A new pass starts at the next eligible work
  opportunity. The scene's restored prepared frame supplies the same pending status
  [C-music-intro-final-publication, C-music-intro-final-unfinished-publication,
  C-music-intro-retained-publication, C-music-intro-retained-requested-publication].
- Retained Intro publication reports `IntroFinished` → admit Flight on the
  publication cut and start its pass on the following cut under `FlightAfterIntro`.
  An ordinary retained picture leaves Intro eligible for its next admitted work
  [C-music-intro-final-publication, C-music-intro-final-unfinished-publication,
  C-music-intro-retained-publication, C-music-intro-retained-requested-publication].
- Intro publishes its final picture on an unfinished cut while its completed work
  still awaits the requested end → hold the `IntroFinished` report with Intro
  as the active owner. The later requested end consumes the report and admits
  Flight. No second publication, service or effect step belongs to the outgoing
  pass. Flight starts its own service on the following opportunity
  [C-music-intro-terminal-before-end].
- `MayEnd` with Options active → ask Options for its early load-work result under
  [OptionsLoadWorkCompletes](screens-options.md#optionsloadworkcompletes).
  `NoWork` leaves the pass open and spends no effects [C-music-options-early-work].
- `MayEnd` paired with a requested frame end, an owner other than Options or Intro,
  or a pass already awaiting its requested frame end → return timing coverage Unsupported.
  Preserve the state at cut entry and release no work, service or effects
  [C-music-inconsistent-work-timing, C-music-file-select-two-end-refused].
- An open Intro pass reaches a requested frame end without a `WorkCompleted` report for
  that pass → timing coverage Unsupported. Keep the cut's entry state and release no
  partial outcomes. A pass already awaiting its requested end can retire using that end
  [C-music-intro-end-without-work, C-music-intro-early-work].
- A cut admits two finished frame ends → consume the first result before admitting
  the second. If the first closes the pass, run its effect step and then a fresh
  service before the second work. If the first goes on, the second continues that
  pass. Each work has its own ordered offers and end report. Existing scene coverage
  decides whether the two work results are supported
  [C-music-title-two-work, C-music-two-work-continuation].
- Options or File Select refuses a two-end cut whose first frame reaches a way out.
  The cut preserves scene and music state and releases no scene reports, offers, service
  or effects. The [Options](screens-options.md#menu-work-and-departures) and
  [File Select](screens-file-select.md#order-that-matters) rules allow the second frame
  to reach a way out. For Options, the exit dispatch still waits for its next
  opportunity. A Title way out on the first frame also leaves the
  second frame outside Title and refuses the whole cut
  [C-music-two-end-refused, C-music-file-select-two-end-refused, C-music-title-way-out].
- A two-end cut starts with Options already at `HandedOn` and its owner returns
  `NextPiece` → `OpeningCutRefusal::SceneWayOut`. Preserve scene, sound, pass and
  mode at cut entry and release no partial outcome [C-music-options-dispatch-ends].
- checked: oracle (opening journey), constructed (C-music-boot-settles,
  C-music-title-two-work, C-music-file-select-waits, C-music-two-work-continuation,
  C-music-opening-launch, C-music-flight-handoff, C-music-flight-load, C-music-flight-finish,
  C-music-options-early-work, C-music-intro-early-work, C-music-inconsistent-work-timing,
  C-music-intro-end-without-work, C-music-intro-final-publication,
  C-music-intro-final-unfinished-publication, C-music-intro-retained-publication,
  C-music-intro-retained-requested-publication, C-music-intro-terminal-before-end,
  C-music-title-zero-end, C-music-options-dispatch-without-end, C-music-options-dispatch-ends,
  C-music-two-end-refused, C-music-file-select-two-end-refused, C-music-title-way-out).

### OpeningMusicLoad

- summary: the music can change its set while the same pass still awaits the load.
- kind: timing
- switch: none
- Service selects a set and the admitted timing permits return on the same cut →
  let the music owner finish that load before scene work [C-music-load-returns-at-once].
- Music service starts a load and its return is still ahead → carry the open pass and
  pending service. Expose its live reply at each cut. Work that needs the service
  and the pass's effect step both wait [C-music-flight-load].
- A continuation is admitted or restored with a pending set load and a pass awaiting
  its start, effects or retirement → `OpeningCutRefusal::InvalidContinuation` before admission, service,
  load return or work. Keep the pass and music state at cut entry
  [C-music-restore-load-without-pass].
- A requested frame end is supplied while a set load still waits and `NoReturn` applies →
  timing coverage Unsupported. Preserve the cut's entry state and release no work, service
  or effects [C-music-flight-load].
- Pending service and `MayReturn` → finish that service once. Admit the waiting
  pass's work and effect step at their own opportunities. The next service belongs
  to the next pass [C-music-flight-load, C-music-load-returns-before-work].
- `MayReturn` without a pending load, including a repeated permission after it has
  returned → no load completion and no new service from the permission. The opening
  pass and scene rules continue to apply [C-music-load-permission-alone,
  C-music-load-returns-before-work].
- checked: oracle (split title, Intro and flight loads), constructed
  (C-music-flight-load, C-music-load-returns-at-once, C-music-load-returns-before-work,
  C-music-load-permission-alone, C-music-restore-load-without-pass).

### OpeningMusicSceneWork

- summary: a scene reads the music reply for its own work and submits each offer once.
- kind: timing and output
- switch: none
- Options reports `NewFileReady` → finish the Options pass and admit Intro. Intro's
  first work is the next eligible opportunity under `IntroAfterOptions`
  [C-music-opening-launch].
- A scene reports a way out with no recipient in this schedule → complete the outgoing
  pass with its work, offers and effects. Use the scene's typed way out as the boundary.
  On the following cut, return `OpeningCutRefusal::UnscheduledWayOut` before another
  pass is committed. An Options `NextPiece` for an unsupported route is refused
  atomically at its dispatch opportunity. A restore keeps the scene's way out.
  This includes Title's `OpeningPlays` and
  `DemoBegins`, File Select's `TitleReturns`, `CopyBegins` and `ClearBegins`, and Options'
  `FileSelectAgain` and `ControlsBegin`. A way out on the first of two requested
  ends takes the whole-cut refusal in `OpeningMusicPass`. Saved starts use
  `FileStartRoutes`
  [C-music-title-way-out, C-music-file-select-way-out, C-music-options-way-out].
- Intro admits new work → service precedes its reply read. Report the value the
  scene actually samples. Resuming room work or publishing a prepared picture keeps
  that sample under [IntroWorkBegins](screens-intro.md#introworkbegins)
  [C-music-opening-launch, C-music-intro-sample, C-music-intro-early-work].
  The first setup samples the supplied interface reply. The scene's readiness rule first
  uses the reply in the later opening wait.
- Intro reports its first setup completion → use the offers delivered by
  [IntroOpeningSetupCompletes](screens-intro.md#introopeningsetupcompletes) on that
  cut. Apply both before the pass's effect step [C-music-opening-launch].
- A scene reports a delivered offer → give it to the carried
  music owner on that cut in the producer's order. Completing or restoring work that
  already submitted an offer preserves its effects and does not submit it again
  [C-music-opening-launch, C-music-title-two-work, C-music-intro-sample].
- Intro reports `IntroFinished` → complete its outgoing pass and admit the flight
  under `FlightAfterIntro`. Carry the existing music state. Flight first uses it
  on its own pass [C-music-flight-handoff, C-music-intro-final-publication,
  C-music-intro-final-unfinished-publication, C-music-intro-terminal-before-end].
- Flight asks whether its music is ready → give its work the reply after its pass's
  service, including a set load that just returned. Observe the read using the
  [flight report](screens-flight.md#pictureappears). Its work or picture can finish
  after the pass opens [C-music-flight-handoff, C-music-flight-load].
- Flight reports `CeresFlightFinished` → apply the final Flight pass's effects,
  keep the resulting music state and use `ArrivalAfterFlight`. Arrival admission and
  first work become eligible on the following cut [C-music-flight-finish, C-hand-on-arrival].
- A continuation with a deferred `ModeEnd` must name an end belonging to the
  authoritative active owner at the boundary where that end waits. A mismatch
  returns `OpeningCutRefusal::InvalidContinuation` before consuming the end,
  admitting its receiver, servicing music or calling the scene. Refusal preserves
  the whole continuation [C-music-restore-end-wrong-owner].
- A deferred end here is either Intro's `IntroFinished` awaiting the outgoing
  pass's requested end or Flight's `CeresFlightFinished` awaiting following-cut
  admission after retirement. A restore pairs each end with that waiting
  boundary. An incompatible end and pass return `InvalidContinuation` with
  the same atomic refusal [C-music-intro-terminal-before-end, C-music-flight-finish,
  C-music-restore-end-wrong-pass].
- checked: oracle (opening launch, resumed Intro work and flight), constructed
  (C-music-opening-launch, C-music-title-two-work, C-music-intro-sample,
  C-music-flight-handoff, C-music-flight-load, C-music-flight-finish, C-music-intro-early-work,
  C-music-intro-final-publication, C-music-intro-final-unfinished-publication,
  C-music-intro-retained-publication, C-music-intro-retained-requested-publication,
  C-music-intro-terminal-before-end, C-music-restore-end-wrong-owner,
  C-music-restore-end-wrong-pass,
  C-music-title-way-out, C-music-file-select-way-out,
  C-music-options-way-out).

Cut timing supplies opportunities. The music owner chooses selections and retains their
progress. The existing scene reports choose the recipient and distinguish continuation
from new work. A supplied return permission cannot schedule work, set a recipient,
choose an offer, or supply the reply. A fresh or restored run compares the live reply
on every eligible cut and the actual sample at each selected scene read.
Fixture producers capture the passed reply at the read. The expected reply is a
separate observation used for comparison.

## Source references

- [hand_on.rs](../../crates/clean/flow/src/modes/hand_on.rs)
  - Mode exits and `SceneContinues` (`exit`, `hand_on`)
- [file_start.rs](../../crates/clean/flow/src/modes/file_start.rs)
  - `FileStartRoutes` (`file_start_end`)
- [leave.rs](../../crates/clean/scenes/src/options/leave.rs)
  - `FileStartRoutes` (`WayOut::file_begins`)
