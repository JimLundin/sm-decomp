# Blackout in the shaft

Mechanisms: render::light, render::palette, types::supplies, types::whole_energy

Mechanism spec: its music requests are rows of the
[music request](audio-music-request.md#the-senders-rows): `sound::MusicRequest`.

Vectors: [screens-blackout.toml](../../scenarios/vectors/screens-blackout.toml).

## Header

Area crate: `scenes`, module `scenes::blackout`.

Receiver scope: admit the ordinary reach from live room play and exchange room work
with the scoped caller.

The rotating shaft reports that Samus reached the elevator during ordinary play. This
scene carries her from that report to the pending [station explosion](https://github.com/JimLundin/sm-decomp/blob/d45f84b0d/docs/behaviours/screens-explosion.md).
It owns the wait on the platform, dimming and the ordered handoff. The shaft decides
whether she reaches the elevator and continues to own its rotation, actors, platform and
beacon. Samus's movement and appearance owners apply the standing pose and lock.
Timer owns the remaining escape time. Save files owns the battery and its pending checks.
The scheduler supplies cuts: whether a cut begins new work or continues unfinished work, the
end of the vertical interval, the completion of the save and whether the display published at
the end of the cut. The scene decides what each cut does. It supplies its sound requests to
audio and the handoff to the explosion. Per room pass it asks the game clock to count one frame
of play time and the random sequence to advance once. The locked status bar and the escape
countdown are the [HUD](interface-hud.md)'s: the scene says on which passes the bar is drawn
and supplies the inputs `LockedStatusBar` lists. Samus's appearance owner supplies her standing
picture.

Screens Blackout owns the scene state and the inputs and reports specific to its work.
`scenes::blackout::ElevatorEntry` (add) receives the completed ordinary room pass
at the elevator. The lock comes from
[ElevatorReached](boss-ceres-ridley.md#elevatorreached) as `actors::shaft::rotation::ElevatorLock`.
The receiver checks the full hold specified there. The actor and appearance owners keep
the rest of the lock. The scoped
reach borrows the same full hold from that producer contract.
The already-carried fields use `scenes::blackout::BlackoutPicture`,
`scenes::blackout::TimerCentiseconds`, `scenes::blackout::TimerSprite`,
`scenes::blackout::FinishedPasses` and `scenes::blackout::StatusBarFrames`.
The scoped room supplier receives `scenes::blackout::RoomPass` and returns
`scenes::blackout::RoomPassResult` (add). The locked HUD reads
`scenes::blackout::OrdinaryHudInputs`, `types::supplies::Supplies` and
`types::WholeEnergy` as before.

The scene's terminal receipt is `scenes::blackout::DepartureHandoff`.
The existing bridge supplies the real platform carries in game and the receiving
`scenes::explosion::HandOn`. Flow wraps that receipt under
`flow::modes::ModeEnd::StationDispatched` and owns its handoff timing. See
[the mode handoffs](modes.md#order-that-matters) and
[the departure rows](screens-departure.md#scheduling-and-exchanges-in-flow) for the receiving
entries and their cuts.
Departure uses the same shared `FinishedPasses` count. Health and Run Progress remain
with the carried run and provide the status bar's current energy and supplies.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| phase | Shaft, Hold, Fade, AwaitBlank, Saving, Explosion, Dispatched | ElevatorStopsSamus, PlatformWait, DepartureHandoff |
| wait | room work passes remaining, 1 through 60 in Hold | PlatformWait |
| intended light | `ScreenLight` ([screen-light](screen-light.md)): `Lit` 1 through 15, or `Blank(0)`, forced blank | PlatformWait, DepartureHandoff, display |
| displayed light and pending picture | platform publication and carried room writes | DepartureHandoff, display |
| carried route | typed destination separate from current area and station | DepartureHandoff, save, explosion |
| frozen countdown | existing timer with position, digits and activity | PlatformWait, DepartureHandoff, drawing |
| pending save | active file, live capture and writing/check progress | save, DepartureHandoff |
| finished passes | published room passes, 0 through 65,535, wrapping | LockedRoomPass, DepartureHandoff, the HUD's count of finished frames |
| status bar frame count | 0 through 255, wrapping: carried from ordinary play, one more per published pass | LockedStatusBar, the HUD's frame count |
| carried run | finished passes, subtitle choice, the last published colours and sprites | DepartureHandoff, explosion |

Restore the scene phase with the corresponding pending room picture, scheduler counts, save
state and destination. A suspended cut may have completed room work without publishing its
picture. The active room, current placement, full Health State and the palette continue across
the handoff. Explosion setup owns subsequent changes to those that it uses.

### AdmitElevatorWork
- kind: Timing
- summary: The platform wait begins on the completed reach pass and carries that pass's picture
  across publication.
- switch: Fixed
- an ordinary room pass delivers the elevator lock → admit the wait with the actor's full hold
  and the countdown time and prepared timer sprites from the completed pass. Carry the intended
  light, the earlier published light, timer sprites and palette, and the two counts as they were
  at the start of this pass. The ordinary pass has already counted play time and drawn its random
  number and applied the elevator lock [R-entry-164, B-entry-held].
- admission takes lit levels 1 through 15 and the full actor hold in `ElevatorReached`.
  The intended light and earlier publication are carried independently. A malformed
  hold or a nonlit intended light refuses admission without consuming carried facts
  [B-entry-held, B-entry-bad-hold, B-entry-blank].
- live admission creates the scene from the completed ordinary pass. Once admitted,
  the live scene takes work and publication through its existing lifecycle
  [B-entry-held, B-entry-publish].
- a cut holds the reach pass's picture → keep the prepared picture and the earlier publication
  through continuation or a fresh opportunity before it publishes. On publication the prepared
  picture becomes visible under `CutsMakeWork`. Only a later new work opportunity runs the first
  locked room pass [B-entry-publish, B-entry-first-wait, R-entry-first-wait-165].
- checked: oracle (R-entry-164, R-entry-first-wait-165); constructed (B-entry-held,
  B-entry-publish, B-entry-first-wait, B-entry-bad-hold, B-entry-blank)

### RoomPassExchange
- kind: Timing
- summary: A room opportunity supplies one pass and the completed pass supplies the scene's
  countdown picture and reach.
- switch: Fixed
- new work grants a room pass under `CutsMakeWork` → supply its `RoomPass` before its result
  exists. Complete that pass with its own `RoomPassResult` once. The ordinary pass's result
  can admit the wait through `AdmitElevatorWork`. An ordinary result distinguishes
  continuing from reaching; the scoped reach carries the full hold from
  `ElevatorReached`. A locked result carries the prepared countdown picture
  for the wait or dim step of `PlatformWait` [B-exchange-ordinary, B-exchange-reach,
  B-exchange-locked].
- each granted pass accepts one result, tied to its grant. The exchange consumes
  the grant with that result in one work operation. The caller can only supply
  the result for that grant. A new offer, scene save or publication operates
  outside this operation. Reach data belongs to ordinary results. Publication applies
  to completed passes under `CutsMakeWork`
  [B-exchange-ordinary, B-exchange-reach, B-exchange-locked, B-exchange-terminal].
- an opportunity grants no room pass → there is no room result to consume. The terminal receipt
  is timed by `DepartureHandoff`. An already prepared room pass stays prepared until publication
  under `CutsMakeWork` [B-exchange-blocked, B-exchange-terminal, B-dispatch-once, R-dispatch-242].
- checked: oracle (R-dispatch-242); constructed (B-exchange-ordinary, B-exchange-reach,
  B-exchange-locked, B-exchange-blocked, B-exchange-terminal, B-dispatch-once)

### CutsMakeWork
- kind: Timing
- summary: Each cut runs room work, continues the interrupted work, or offers the explosion its
  turn.
- switch: Fixed
- a cut begins new work while the shaft runs, during the wait or while dimming, and the previous
  pass has been published → run one room pass [B-begin-room, R-reach-164, R-wait-200].
- a cut begins new work while a room pass is still unpublished, while awaiting the blank or while
  saving → no room work and no request; the clocks and the random sequence stay as they are
  [B-begin-unpublished, B-begin-unpublished-shaft, B-begin-unpublished-fade, B-begin-awaiting,
  B-begin-saving].
- a cut begins new work once the explosion is pending → offer the explosion a new work opportunity
  [B-dispatch-once, R-dispatch-242].
- a cut continues unfinished work → nothing changes [B-no-repeat].
- the save completes on a cut while saving → the cartridge finishes the write and the scene takes
  the completion. A completion at any other time does nothing [B-late-save].
- the display publishes at the end of a cut that holds an unpublished pass, outside the wait for the
  blank and the save → publish that pass, and the status bar frame count goes up by one. Otherwise
  the publication changes nothing [B-publish-twice, B-publish-awaiting, B-publish-saving,
  R-finish-241].
- the end of the vertical interval at any time other than awaiting the blank → nothing changes
  [B-vblank-hold].
- checked: oracle (R-reach-164, R-wait-200, R-finish-241, R-dispatch-242); constructed
  (B-begin-room, B-begin-unpublished, B-begin-unpublished-shaft, B-begin-unpublished-fade,
  B-begin-awaiting, B-begin-saving, B-late-save,
  B-publish-twice, B-publish-awaiting, B-publish-saving, B-vblank-hold, B-dispatch-once)

### LockedRoomPass
- kind: Timing
- summary: Each room pass counts one frame of play, draws one random number and shows the escape
  clock; the locked passes also draw her and the status bar.
- switch: Fixed
- a room pass during ordinary shaft work → the escape clock runs for one more frame and is shown at
  its new value [R-reach-164].
- a room pass during the wait or the dimming → the countdown is shown without counting. The HUD's
  `CountdownShown` governs this, from the elevator holding her (`LockedStatusBar`) [B-wait,
  R-wait-200].
- any room pass → count one frame of elapsed play time and advance the random sequence once. The
  scene's other cuts change neither; on the dispatch cut the explosion's first frame makes its own
  draw [B-begin-room, R-wait-200, R-blank-239, R-save-240].
- a room pass during the wait or the dimming → draw Samus's standing picture and the locked status
  bar (`LockedStatusBar`). A reach reported on such a pass is not read and changes neither
  [B-locked-picture, B-duplicate, R-wait-200].
- a room pass during ordinary shaft work → neither the standing picture nor the locked status bar.
  Ordinary play draws both [B-begin-room].
- checked: oracle (R-reach-164, R-wait-200, R-blank-239, R-save-240); constructed (B-begin-room,
  B-wait, B-locked-picture, B-duplicate)

### LockedStatusBar
- kind: Mechanic
- summary: On the platform the status bar is drawn as the elevator holds her, from what the last
  ordinary frame left and the carried owners' current values.
- switch: Fixed
- a wait or dimming pass draws the bar → the scene supplies these HUD inputs: who moves her, the
  station's elevator holds her; her energy now, as Health leaves it; the frame count, the status bar
  frame count as the pass begins; the count of finished frames, the finished passes; the countdown
  runs, only shows [B-locked-picture, R-wait-200].
- the same pass → supply the energy capacity, reserve and each ammunition stock from the carried
  `Supplies`. A scoped cut reads the same fields from observed supplies [B-locked-picture].
- the same pass → retain these HUD inputs from the last ordinary frame: her stock at frame start,
  screen-facing pose, position, room, map and mini-map settings [B-locked-picture].
- the same pass → the HUD's events are none: item select and item cancel not pressed, nothing
  collected, no selection dropped, no reason for no click, the mini-map not turned on, no new
  area, no boss encountered, Mother Brain not falling, no countdown start [B-locked-picture].
- checked: oracle (R-wait-200); constructed (B-locked-picture)

### ElevatorStopsSamus
- kind: Mechanic
- summary: Samus stops on the elevator and the escape clock holds.
- switch: Fixed
- ordinary shaft work reports the reach after Samus's movement and room drawing → ask for a standing
  pose with her current facing, cancel a pending pose change and lock her. Freeze the countdown
  at the value produced by that room pass. Admit the wait through `AdmitElevatorWork` [B-reach].
- A missing reach leaves the shaft running. A report during locked work leaves its ordinary wait
  progression alone [B-no-reach, B-duplicate].
- checked: oracle (B-reach, B-no-reach, B-duplicate)

### PlatformWait
- kind: Timing
- summary: The shaft keeps running through the wait and the fade.
- switch: Fixed
- a new work pass while waiting or dimming → draw the frozen countdown when active, then run the locked room, including its shaft, actors, weapon updates, game clock and shake. Keep both the drawing it prepares and the state it leaves [B-wait, B-dim, B-blank].
- a waiting pass ends → subtract one from the wait. At zero enter dimming with no delay between brightness steps and leave brightness alone for that pass [B-wait, B-enter-fade].
- a dimming pass ends → decrease brightness by one. From level 1 set forced blank and suspend after the room work to wait for the end of a vertical interval [B-dim, B-blank].
- A scheduler interruption after work holds room clocks, the prepared picture and its earlier publication until that work resumes [B-no-repeat, B-blank].
- checked: oracle (B-wait, B-enter-fade, B-dim, B-blank, B-no-repeat)

### DepartureHandoff
- kind: Mechanic
- summary: The blackout finishes the save and hands the scene to the explosion.
- switch: Fixed
- end of the vertical interval while awaiting blank → shut off the shaft's interrupt and raster work and prepare the gameplay display mode with only sprites on its primary image, with colour blending and window masking off. Select the Zebes flight route and capture the active file from the live Ceres area and station, including her actual energy and elapsed play time [B-save-start].
- save suspended after payload → hold the in-progress save, destination and room, along with the still-active timer and shaft stage. The earlier display publication and the pending final shaft picture both survive the interruption [B-save-start, B-save-restore].
- save completed → clear the shaft stage and timer activity. Retain the timer digits and affine
  pose. Mark the station explosion pending with its carried destination. A pending explosion cannot
  dispatch before the final room publication [B-save-finish]. Request `Silence`
  (`sound::MusicRequest`, delay `Usual`), then one silence on each of the three sound channels in
  order. The explosion owns its next setup and music requests [B-save-finish, B-save-restore].
- the requested display publication finishes the work → commit forced blank and the final prepared room picture with the updated display settings, count one finished work pass and retain the resulting state for the explosion. Keep the prepared timer sprites through the commit even after retiring the timer. This publication enables dispatch on a later work opportunity [B-publish, B-save-restore].
- a new work opportunity after the final room publication → dispatch the pending explosion once. The
  explosion takes that same cut as its first [B-dispatch-once, R-dispatch-242].
- the dispatch → carry the finished pass count, the subtitle choice (Japanese subtitles when
  the language is Japanese) and the colours and sprites last published:
  the published picture's sprites, and the display's colours as that publication left them. The
  Zebes flight route sends the explosion to the Landing Site [B-carry, B-carry-english,
  R-dispatch-242]. Health and Run Progress continue with the run on that cut.
- checked: oracle (B-save-start, B-save-finish, B-publish, B-save-restore, B-dispatch-once, B-carry,
  R-dispatch-242)

## Order that matters

Draw list: the countdown and her standing picture are rows of [the sprite draw
list](sprite-draw-list.md).

- On a scoped reach the ordinary `RoomPass` precedes `StandAndLock`
  [B-exchange-reach].
- On a wait or dimming pass the timer's sprites come first, then Samus's standing picture. The timer
  covers her where they overlap [B-locked-picture, R-wait-200].

## Source references

- [src/blackout/scene.rs](../../crates/clean/scenes/src/blackout/scene.rs)
  - `CutsMakeWork` (`Request::FinishSaveWrite`, `begin`, `publish`, `save_completed`)
  - `DepartureHandoff` (`MUSIC_STOP_DELAY`, `Request::CaptureEscapeSave`,
    `Request::DisableShaftInterrupts`, `Request::DispatchExplosion`, `Request::PrepareSpriteOnly`,
    `Request::PrepareStationExplosion`, `Request::Silence`,
    `Request::StopMusic` (replaced by `sound::MusicRequest`),
    `SILENCED_CHANNELS`, `destination`, `dispatch`, `publish`, `save_completed`, `subtitles`,
    `vertical_interval_ended`)
  - `ElevatorStopsSamus` (`Request::StandAndLock`, `shaft_pass`)
  - `LockedRoomPass` (`PLAY_FRAMES_PER_PASS`, `RANDOM_DRAWS_PER_PASS`, `Request::RoomPass`,
    `RoomPass`, `RoomPass::countdown`, `room_pass`)
  - `LockedStatusBar` (`locked_pass`)
  - `PlatformWait` (`PLATFORM_DIMS`, `RoomWork::Locked`, `dim`, `locked_pass`, `waited`)
- [src/blackout/state.rs](../../crates/clean/scenes/src/blackout/state.rs)
  - `CutsMakeWork` (`StatusBarFrames`)
  - `DepartureHandoff` (`BlackoutTimer`, `CarriedRun`, `FinishedPasses`, `FlightRoute`,
    `ShaftStage`)
  - `ElevatorStopsSamus` (`BlackoutTimer`, `WHOLE_WAIT`, `WaitPasses::WHOLE`)
  - `LockedStatusBar` (`CountdownRuns::OnlyShows`, `Mover::StationElevator`, `OrdinaryHudInputs`,
    `StatusBarFrames`, `StatusBarInputs`)
  - `PlatformWait` (`WaitPasses`, `WorkPass`)
- [game/src/production/blackout.rs](../../crates/game/src/production/blackout.rs)
  - `CutsMakeWork` (`State::begin`, `State::publish`)
  - `LockedRoomPass` (`State::room`)
- [game/src/production/blackout/hud.rs](../../crates/game/src/production/blackout/hud.rs)
  - `LockedStatusBar` (`LockedHud::prepare`)
- [game/src/production/played/hud.rs](../../crates/game/src/production/played/hud.rs)
  - `LockedStatusBar` (`super::State::ordinary_hud`)
