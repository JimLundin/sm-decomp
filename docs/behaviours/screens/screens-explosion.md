# The station explosion

Mechanisms: render::colour_effects, render::light, render::plane, types::program, render::budget,
  render::sprite

Mechanism spec: its music requests are rows of the
[music request](../audio/audio-music-request.md#the-senders-rows): `sound::MusicRequest`, and its
reply
`sound::MusicReply`.

**Evidence limit.** No recorded explosion hides a piece or fills the sprite
table. Only constructed examples exercise those outcomes here.

## Header

Area crate: `scenes`, module `scenes::explosion`.

Vectors: [station explosion](../../../scenarios/vectors/screens-explosion.toml), including
admission and producer observation cases.

The station receives the completed [elevator blackout](screens-blackout.md#departurehandoff)
through `scenes::explosion::HandOn`. The receiver owns its route check, opening state,
and inherited scene facts. The entry takes `scenes::blackout::FinishedPasses`,
`scenes::zebes::content::SubtitleChoice`, `types::NamedStart`, and `render::Palette`.
Health and sprites are opaque carries. `render::colour_effects::ColourEffectsState`
takes the positive place capacity supplied by the colour effect owner. The elevator's
music stop and three silence requests are already in flight at intake.
[Flow](screens-departure.md#scheduling-and-exchanges-in-flow) owns the mode change, first
opportunity, display selection, and the next scene's work. The station reports
`BeginZebesFlight` when it publishes its last picture, as in `SceneBlacksOut`.
`scenes::explosion::StationObservation` receives the station's pre-cut report.
The scheduled flight receives `scenes::zebes::HandOn` under `StationObservesCut`.

The elevator, save, escape countdown and gameplay state belong to their existing
owners. Button presses leave the scene unchanged.

T1 supplies completed scene frames. How many frames a cut takes, the setup's two
included, is T1's. The music request receives its requests. Each cut is given its reply, whether
a request still waits (`sound::MusicReply`'s `waiting`), as a value with the cut. E2 installs the
art. E4 draws the plane using the scene's [shared transform](../game/plane.md#planetransforms),
and E1 encodes the scene's sprite frame. The picture owner supplies
`render::budget::Rules` as scene configuration independently of the
cut's finished count. The draw list plans slots when the cut publishes.
The platform loads the space palette on the scene's
`ReplaceSpacePalette` edge. world-palette-effects stops the running colour effects and
runs the navigation light when the scene asks. The scene names the light by world-palette-effects'
own `ColourEffectRef`, so its start request carries that effect.
E3 owns the line-window presentation and draws the station flash on request. State
and outputs use imported `ExplosionScene` content.

Draw list: the scene's draws are rows of [the sprite draw list](../game/sprite-draw-list.md) in
`SceneObjects`.

## Values

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| Stage | `ExplosionStage`: Pending, WaitingForMusic, Revealing, Station, Departing, Holding, Dimming, Complete | All rules, the scheduler |
| Dark wait | `DarkFrames`, finished frames left in the dark, 0 through 9, while Pending | SceneStartsDark, StationPictureArrives, the scheduler |
| Light | `ScreenLight` ([screen-light](screen-light.md)): `Blank(0)` (Blanked) or `Lit(level)` (Shown) with level 1 through 15 | StationBrightens, SceneBlacksOut, output |
| Fade wait | `FadeCount`, 0 or 1 completed frame | StationBrightens, SceneBlacksOut |
| Pose | `PlanePose`, the [shared pose](../game/plane.md#values) | StationBrightens, StationBreaks, ShipDeparts, E4 |
| Plane drawing | `Station` or `Gunship` and the imported pivot in whole pixels | StationBreaks, E2, E4 |
| Picture age | Count of scene frames since pictures were placed, including the placement frame | SpaceDrifts, StationBursts, SceneDrawOrder |
| Picture | `scenes::explosion::ExplosionReport::picture` is an `Option<PublishedPicture>`. A `scenes::explosion::PublishedPicture` is a struct with the `render::sprite::SpriteFrame` and resulting `render::plane::PlaneTransform`. | output, SceneDrawOrder |
| Draws | Owned `scenes::explosion::SceneDrawDescription` values in the `ExplosionReport`, front first. Each contains its `DrawSubject` (a `BurstId` for a burst), selected `DrawingReference`, whole-pixel `Pair<i16>` origin and `PictureColours` reference including its typed colour row. | output, SceneDrawOrder |
| Asteroid x | `Fixed`, signed 16.16 pixels before wrapping into the field | SpaceDrifts, E1 |
| Burst state | Each live burst's unique `BurstId` (group and occurrence), `types::program::Cursor` in its track and `Pair<Fixed>` position | StationBursts, RestoredBurstCursor, SceneDrawOrder |
| Hold | Whole frames left, 1 through 65,535 while Holding | SpaceHolds |
| Music busy | `sound::MusicReply`'s `waiting`, given with each cut: whether a request still waits in the music request's queue after the music service on a completed WaitingForMusic frame | StationAwaitsMusic |

A valid snapshot can be restored without retransmitting one-time outputs. Setup is
scheduled while the display is blank. During scheduler stalls hold the last F4 picture
and emit no new F4 event [C-lag]. Audio and transfers can progress separately. A
restorable departure snapshot has already passed the last burst group's start. After
placement advance the sky and live bursts on every finished scene frame through
the handoff cut.
The scene returns its descriptions once on each admitted cut. A picture publication
also carries the `PlaneTransform` from the resulting pose (`SceneDrawOrder`). The imported
pivot stays with the scene's drawing content.
Page installs, effect starts, audio requests and the flow handoff are edges.

## Imported content

`ExplosionScene` describes the station's plane picture and graphics, the gunship front, the empty
lower half, common affine graphics and the rear gunship drawing needed by the next scene. It also
provides the sprite drawings and palettes, the initial space palette, the navigation light as
the `ColourEffectRef` of the colour effect world-palette-effects plays for it, and a
`StationFlashStyle` reference for the presentation owner. The
pivot is (52, 48) px. The common affine graphics and the back of the ship map
remain available to Zebes. Use transparent overflow around the plane.

The three sky pictures have drawing references. Large asteroids start at (80, 159)
and move right 1/4 px per frame. Small asteroids start at (128, 96) and move right 1/32 px per
frame. The purple background stays at (112, 87) and alternates its two drawings each frame
starting with the first. The importer supplies their positions, palette and pictures.
Asteroid starting anchors
are whole pixels. Their signed horizontal displacements use `Fixed`, in 65,536ths of a pixel
per frame.
`SceneDrawOrder` states the order they draw in.
The burst tracks contain positive frame lengths, optionally blank samples, a finite
repetition count, and their palette references. The importer checks references and that
composed timing and placement fit the admitted snapshot types.

Each sprite drawing lists its pieces in order with each piece's column offset and row
offset from the drawing's origin, in signed whole pixels. A column offset is −256 through
255 and a row offset −128 through 127.

## Opening

### StationAdmitsBlackout

- kind: mechanic and timing
- summary: the explosion receives the last shaft picture as it starts in the dark.
- switch: Fixed
- the live blackout hands on its Landing Site destination → take her Health, subtitle
  choice, finished pass count, last published palette and sprite picture, and that
  destination. Start in the dark state of `SceneStartsDark` with all colour effect
  places free at the supplied capacity. Admission emits no effect requests, music
  requests, page installs, or new picture [C-entry-only].
- the live blackout offers a different destination → refuse admission before any work.
  The carried values stay available to their owners [C-entry-route-refused].
- a stalled first opportunity keeps the inherited picture and counts. A finished
  first opportunity takes one dark wait frame and advances the finished count by
  the supplied completed frames. Both retain the carried values and emit no new
  scene picture. A restore before or during the wait resumes the same scene
  [C-entry-held, C-entry-finished, R-station-entry-242].
- checked: oracle (R-station-entry-242); constructed (C-entry-only,
  C-entry-held, C-entry-finished, C-entry-route-refused)

### SceneStartsDark

- kind: mechanic.
- summary: the screen stays black for nine frames before the scene is prepared.
- params: 9 finished frames.
- switch: Fixed.
- `BeginStationExplosion` → begin `Pending` with 9 dark frames left, nothing placed
  and the view blank [C-begin, C-begin-first, R-dark-first]. The live blackout
  supplies the entry described by `StationAdmitsBlackout`.
- `Pending`, dark frames left above 0, finished frame → subtract one. The screen
  stays black, and the cut publishes no picture and no events [R-dark-first, R-dark-last,
  C-dark-waits].
- `Pending`, any dark frames left, stalled frame → no change, and no picture [C-dark-stall].
- `Pending`, no dark frames left → setup runs. Its first finished frame completes it
  (`StationPictureArrives`) [R-setup, C-setup].
- checked: oracle; constructed.

### StationPictureArrives

- kind: mechanic.
- summary: the black screen changes to a prepared picture of the station in space.
- params: initial angle 0, zoom 256, scroll (−44, −112) px.
- switch: Fixed.
- `Pending`, no dark frames left, stalled frame → setup is still in progress. The
  screen stays black, and the cut publishes no picture and no events [C-setup-waits].
- `Pending`, no dark frames left, finished frame → setup completes. Install stage and
  sprite art, choose the station plane,
  use the initial pose, start the sky, and set fade wait to 1. The first complete published setup
  picture includes two sky updates. The cut's events go
  out in this order: install the art; replace the space palette with the imported
  palette; stop the running colour effects, then start the navigation light
  (`NavigationLightStarts`);
  request `Silence`, `Set(ceres)`, then `Track(escape)` (`sound::MusicRequest`), with delays
  `Usual`, `Usual` and `After(14)` respectively. Keep the view blank and enter
  `WaitingForMusic` [R-setup, C-setup].
- checked: oracle; constructed; replay setup witness.

### StationAwaitsMusic

- kind: mechanic.
- summary: the station stays dark until the audio service is ready.
- params: none.
- switch: Fixed.
- `WaitingForMusic`, music busy → hold the plane and light [R-music-waits].
- `WaitingForMusic`, music ready → enter `Revealing` without changing pose or light [R-music-ready].
- checked: oracle.

### StationBrightens

- kind: mechanic.
- summary: the station drifts into view and brightens.
- params: drift (−1/4, +1/16) px, zoom increase 1, one level every two frames.
- switch: Fixed.
- `Revealing` → apply drift and add 1 to zoom, held at 32,767, before advancing the light
  [R-reveal-wait].
- `Revealing`, wait 1 → set wait to 0 and keep the same light [R-reveal-wait].
- `Revealing`, wait 0 → raise the light one level, counting blank as zero,
  and set wait to 1 [R-first-light].
- The light reaches 15 → set wait to 0 and enter `Station` [R-full-light].
- checked: oracle.

### SpaceDrifts

- kind: mechanic.
- summary: asteroid fields drift in front of the purple background.
- params: asteroid horizontal anchors wrap at 512 px.
- switch: Fixed.
- Sky placement or any subsequent finished scene frame → advance both asteroids by
  their respective imported deltas with the fractions carried. Wrap each resulting signed
  x into [0, 512) px, including a negative result. Keep each y fixed. Use the sky age
  to select the purple background's alternating picture. The handoff cut still advances
  them [R-sky, C-sky-wrap, R-handoff].
- checked: oracle; constructed.

### NavigationLightStarts

- kind: mechanic.
- summary: the station's navigation lights start pulsing when the pictures are placed.
- params: the imported `ColourEffectRef`.
- switch: Fixed.
- `Pending`, setup completes → ask world-palette-effects to stop every running colour
  effect (`StopColourEffects`), then to start the navigation light (`StartColourEffect`),
  naming the content's `ColourEffectRef` as it stands. Both go after the space palette
  replacement and before the music requests on the same cut [R-setup, C-setup].
- The light's frames keep step with the picture age: its first frame is the placement frame.
  The setup cut is two of its frames, as T1 counts that cut. world-palette-effects runs it
  on finished frames only, so it holds on stalled frames [R-setup, R-audio-stall].
- Any later frame → no colour effect request. The scene never asks the light to stop. It runs
  on the handoff cut. From the next cut the flight to Zebes owns the colour effects: it
  keeps the light's last colours and replaces the effect at its own setup
  [R-music-waits, R-handoff, C-complete].
- The two colours the light changes in the palette, and its samples, are the imported effect's
  content, which world-palette-effects reads. The scene's content holds only the light's
  `ColourEffectRef`, the same reference world-palette-effects' content holds it by.
- checked: oracle; constructed; replay palette witness.

## Station and departure

### StationBursts

- kind: mechanic.
- summary: three bands of bursts cross the station before the final explosion.
- params: the shipped tracks and placements below. Offsets are screen pixels.
- switch: Fixed.
- Picture age reaches 129 → create the first group, using the ordered
  (horizontal offset, vertical offset, first picture delay) triples
  (16, −16, 1), (−16, 16, 16), (16, 16, 32), (−16, −16, 48), (0, 0, 64) [R-first-group].
- Picture age reaches 210 → create the middle group's first burst. Add another every 12 frames while the
  group remains active. Use the ordered offsets
  (14, −8), (8, 12), (−16, 12), (−8, −14), (0, 0), (16, 14).
  The age 273 cut ends the middle schedule [R-middle-start, R-middle-next].
- Picture age reaches 273 → create the last group using triples
  (8, −4, 1), (12, 8, 4), (−8, −10, 8), (−12, 12, 16) [R-last-group].
- On each placement, the initial screen anchor is the pivot minus the floor of
  the current scroll, plus the whole-pixel offset. Keep each axis in signed 16.16 pixels.
  Existing bursts drift (+1/4, −1/16) px
  on every finished frame, including when their animation is blank [R-drift]. The fraction
  carries into the whole pixel. Addition wraps over the signed 16.16 range.
- Every launch cut applies the burst's first drift and program update. Place the program
  before its first show with the initial picture delay. A delay of one starts the first
  show on the launch cut. Longer delays keep the burst hidden while it drifts
  [R-first-group, R-first-picture, R-drift].
- Put the groups in the order `Final`, `First`, `Middle`, `Last`, front
  first. Within each group order them by increasing occurrence. This order
  applies to held and advancing cuts. Remove a burst before drawing when its
  program ends [R-middle-next, R-last-group, R-flash, R-burst-end, C-held-burst-order].
- Each program follows the shared [program rules](../world/world-blocks.md#thescriptsrun). A pass is
  a sequence of shows with frame holds. A blank is a timed show with no drawing. Repeat the
  pass for the stated number of passes in total, then end the program.
  A track admits at least one timed show, optionally followed by one
  repeat back to the first show, then a single end. A blank counts as a
  timed show. Refuse any other shape when accepting the track, including
  a jump, an interior repeat, an empty pass and rows past the end.
- The first group shows six pictures of three frames apiece. The middle group
  plays that sequence six times. Each pass ends with 16 blank frames.
  The last group has seven passes. Each pass shows four pictures for five frames
  apiece, then blanks for eight frames. The final burst shows six pictures once
  for five frames apiece [R-first-picture, R-burst-end, C-loop].
- checked: oracle; constructed.

### StationBreaks

- kind: mechanic.
- summary: after the station has receded, a flash covers it and the ship appears.
- params: drift (−1/4, +1/16) px, station zoom limit 640, departing zoom 768.
- switch: Fixed.
- `Station` → apply the drift. If zoom at the start of the frame is below 640,
  add 1 to zoom and keep the station drawing [R-station-drifts, R-zoom-limit].
- `Station`, start zoom at least 640 → after drift, emit `StartStationFlash(style, center)`
  using the imported flash style and screen center at pivot minus floored scroll.
  Draw the final burst at this center plus its first drift. Ask E2 to install the
  gunship front in the upper map region, then the empty drawing in the lower region.
  Set zoom to 768 and enter `Departing`. Keep the palette effect and active bursts
  [R-flash, C-typed-flash].
- E3 receives the flash on the breakup cut and enables additive colour inside its window.
  On the second completed frame afterward it also enables the second background for the
  effect. E3 plays the imported window animation and its colour samples at the fixed
  center. When the animation ends, the window goes away and the layer selection persists
  until Zebes setup replaces it [R-flash].
- checked: oracle; constructed.

### ShipDeparts

- kind: mechanic.
- summary: the gunship turns and recedes until it disappears.
- params: drift +2 px along x, angle −1 modulo 256, zoom decrement 16.
- switch: Fixed.
- `Departing` → apply the drift and turn. If zoom at frame start is at least 16,
  subtract 16 and stay in `Departing` [R-turn-wrap, R-zero-zoom].
- `Departing`, start zoom below 16 → apply the drift and turn, keep zoom,
  enter `Holding` and start its hold [R-hold-start, C-short-hold].
- checked: oracle; constructed.

### SpaceHolds

- kind: mechanic.
- summary: after the ship disappears, space holds before the final fade.
- params: `hold_frames` 1 through 65,535, reference 192.
- switch: **Parameter**, `hold_frames`.
- `Holding`, more than one frame left → subtract one [R-hold-ticks, C-short-tick].
- `Holding`, one frame left → enter `Dimming` with fade wait 1, at full light [R-fade-start, C-short-end].
- checked: oracle; constructed.

### SceneBlacksOut

- kind: mechanic.
- summary: space dims to black and gives way to the flight to Zebes.
- params: one level of brightness every two finished frames.
- switch: Fixed.
- `Dimming`, wait 1 → keep the light and set wait to 0 [R-fade-wait].
- `Dimming`, wait 0, brightness above 1 → lower the light by one and set wait to 1 [R-fade-step].
- `Dimming`, wait 0, brightness 1 → blank, enter `Complete`, clear the fade wait
  and send `BeginZebesFlight` to T1 on this cut. Retain the final plane and draws under
  forced blank. Zebes begins Pending with the inherited palette, music and affine assets
  [R-handoff].
- `Complete` → the last picture stays, and the cut publishes no picture and no events
  [C-complete].
- checked: oracle; constructed.

### StationObservesCut

- kind: timing and output
- summary: the station describes the scene and its last picture before the next cut.
- switch: Fixed
- `Pending`, one or more dark frames → report `Dark` before work. This includes
  the cut that spends the last dark frame [R-observe-dark-last, C-observe-dark].
- `Pending`, zero dark frames → report `Setup` before work. A stalled setup
  keeps this observation and the earlier publication. On the cut that finishes
  setup, its opening observation is still `Setup`
  [R-observe-setup-stall, R-observe-setup-finish].
- `WaitingForMusic`, `Revealing`, `Station`, `Departing`, `Holding`, or
  `Dimming` → report `Running` before work. This includes the last station cut
  that publishes the forced-blank picture [C-observe-running, R-observe-end].
- `Complete` → report `HandOnPending` with `scenes::zebes::HandOn`: the
  finished count, full Health, subtitle choice, destination, last published
  palette and sprites, and the colour effect places as the last station pass
  left them. Restore preserves the report and its carried values. Observing
  does not advance the scene or consume the report
  [C-observe-complete, R-observe-flight].
- The same observation selects work and the opening/publication rules in
  [SceneTakesTheCut](screens-departure.md#scenetakesthecut) and
  [StationDisplay](screens-departure.md#stationdisplay). Flow takes the pending
  flight report on the next cut through its existing destination check
  [R-observe-end, R-observe-flight].
- checked: oracle (R-observe-dark-last, R-observe-setup-stall,
  R-observe-setup-finish, R-observe-end, R-observe-flight); constructed
  (C-observe-dark, C-observe-running, C-observe-complete)

## Order that matters

### RestoredBurstCursor

- kind: mechanic.
- summary: a carried burst must name an admitted delay or sample of its own track.
- params: the burst's track in `ExplosionScene`.
- switch: Fixed.
- Before stepping or reporting a carried scene, check for repeated burst
  identities and validate every burst's cursor against its track.
  `Before(0)` with a positive hold and no repeat counter keeps the
  burst in its first-picture delay. `On` must name a timed show (drawing or blank)
  with a positive remaining hold no greater than that show's hold
  [C-restored-burst-admission].
- A carried repeat counter on a valid show belongs to the track's repeated
  pass. It is positive and below the authored total passes. A blank is still
  a live and valid sample. A held cut preserves the cursor and reports a drawing
  only when that admitted sample has one [C-restored-burst-admission].
- A cursor that fails one of these checks →
  `scenes::explosion::ExplosionRefusal::InvalidBurstCursor`
  with the `BurstId`, before advancing or reporting on any cut. State, completed
  passes, displayed sprites and displayed plane hold [C-restored-burst-admission].
- A repeated identity in the carried state or the resulting candidate picture →
  `ExplosionRefusal::DuplicateBurstId` with the duplicated `BurstId` and the
  same atomic retention. An advancing cut also checks the live roster after
  launching and running its bursts, before committing any change
  [C-duplicate-burst-id, C-duplicate-after-launch].
- checked: constructed (C-restored-burst-admission, C-duplicate-burst-id,
  C-duplicate-after-launch).

### SceneDrawOrder

- kind: mechanic.
- summary: the sky and the bursts draw in one fixed order; pieces off the top or bottom hide.
- params: the draw list's parking clip and the scene's allowed origin rows.
- switch: Fixed.
- `Pending` → no draws, and the cut publishes no picture, finished or stalled
  [R-dark-first, C-dark-waits, C-dark-stall, C-setup-waits, C-begin].
- The setup cut, and every later finished cut through the handoff cut → the cut publishes
  the picture its draws describe and the transform of its pose after the scene update.
  The descriptions select their drawings from the resulting samples. Draw the plane
  with the scene's imported pivot [R-setup, R-sky, R-first-picture, R-flash,
  R-handoff, C-burst-sample-after-advance].
- Pictures placed → draw, first in front: the large asteroids, then each live burst showing a
  picture in the front-to-back order `StationBursts` gives, then the small asteroids, then the
  purple background's current drawing. A burst hidden by its first-picture delay or a blank
  sample has no draw [R-setup, R-first-picture, R-flash, C-draws].
- Each draw sits at its picture's place rounded down to whole pixels. The asteroids sit at their
  imported rows and the background at its imported place. Sky draws use the sky colours.
  Burst draws use their track's colours [R-first-picture, C-draws, C-draw-colours].
- The handoff cut draws its advanced picture. A `Complete` scene keeps its last draws
  under the blanked view and publishes neither a picture nor a transform
  [R-handoff, C-complete, C-complete-holds].
- Draw each offered figure with the draw list's
  [parking clip](../game/sprite-draw-list.md#spritepiecespark).
  The shared decoded placement gives its ordinary and parked writes in piece order
  [C-hidden-pieces].
- Offer the admitted draws as `Capped` requests in `SceneObjects` under the
  scene's sprite budget. The draw list places them in this order
  [replay sprite witness].
- A draw whose origin row is 0 through 255 → it draws as above [C-origin-top, C-origin-bottom].
- A step, finished or stalled and in any stage, whose resulting State's picture has a draw
  with its origin row outside 0 through 255 → refuse the step, whether or not the cut would
  publish a picture. The State stays as it was before the step, nothing is published (no
  picture either), and the refusal is reported. The shipped scene never reaches such a row
  [C-origin-refused, C-origin-below, C-origin-above, C-origin-stalled].
- An unfinished cut with valid carried cursors and origins → give the carried
  scene's ordered descriptions and their selected drawing references. Hold its
  last sprite publication and plane transform [R-audio-stall, C-lag].
- checked: oracle; constructed; replay sprite witness.

## Source references

- [src/explosion/bursts.rs](../../../crates/clean/scenes/src/explosion/bursts.rs)
  - `SceneDrawOrder` (`shown_drawing`)
  - `StationBreaks` (`FINAL_BURST`, `launch_final`, `screen_anchor`)
  - `StationBursts` (`AT_ONCE`, `BURST_DRIFT`, `FIRST_GROUP`, `LAST_GROUP`, `LAST_GROUP_AGE`,
    `MIDDLE_GROUP`, module, `WAVES`, `burst_frame`, `launch_scheduled`, `screen_anchor`, `update`)
- [src/explosion/departure.rs](../../../crates/clean/scenes/src/explosion/departure.rs)
  - `SceneBlacksOut` (`SCENE_BLACKS_OUT`, `black_out`)
  - `ShipDeparts` (`DEPARTURE_DRIFT`, `DEPARTURE_ZOOM_STEP`, `depart`)
  - `SpaceHolds` (`hold`)
- [src/explosion/draws.rs](../../../crates/clean/scenes/src/explosion/draws.rs)
  - `SceneDrawOrder` (`draws`, `sprite_frame`, `OriginOutsideRows`)
- [src/explosion/frame.rs](../../../crates/clean/scenes/src/explosion/frame.rs)
  - `SceneDrawOrder` (`ExplosionReport::picture`, `PublishedPicture`,
    `pictures_run`, `step`)
  - `SpaceDrifts` (`pictures_run`)
- [src/explosion/opening.rs](../../../crates/clean/scenes/src/explosion/opening.rs)
  - `NavigationLightStarts` (`start_navigation_light`)
  - `SceneStartsDark` (`wait_in_dark`)
  - `StationAwaitsMusic` (`await_music`)
  - `StationBrightens` (`STATION_BRIGHTENS`, `brighten`)
  - `StationPictureArrives` (`INITIAL_POSE`, `SETUP_MUSIC`, `prepare`)
- [src/explosion/plane.rs](../../../crates/clean/scenes/src/explosion/plane.rs)
  - `StationBreaks` (`STATION_DRIFT`, `drift`, `recede`)
  - `StationBrightens` (`STATION_DRIFT`, `drift`, `recede`)
- [src/hold.rs](../../../crates/clean/scenes/src/hold.rs)
  - `SpaceHolds` (`Frames`, `Rules::SPACE_REFERENCE`, `Rules::hold_frames`, `SPACE_HOLD_FRAMES`)
- [src/music.rs](../../../crates/clean/scenes/src/music.rs)
  - `StationAwaitsMusic` (`TrackReply`, replaced by `sound::MusicReply`)
- [clean/render/src/piece.rs](../../../crates/clean/render/src/piece.rs)
  - `SceneDrawOrder` (`GREATEST_PIECE_X`, `LEAST_PIECE_X`, `PieceOffset`)
- [src/explosion/sky.rs](../../../crates/clean/scenes/src/explosion/sky.rs)
  - `SpaceDrifts` (`BACKDROP_DRAWINGS`, module, `SKY_WIDTH`, `advance`, `backdrop_frame`, `place`)
- [src/explosion/station.rs](../../../crates/clean/scenes/src/explosion/station.rs)
  - `StationBreaks` (`DEPARTING_ZOOM`, module, `STATION_ZOOM_LIMIT`, `break_up`, `recede_or_break`)
- [clean/scenes/src/explosion/state.rs](../../../crates/clean/scenes/src/explosion/state.rs)
  - `NavigationLightStarts` (`ExplosionScene::navigation_light`)
  - `SceneStartsDark` (`DarkFrames`, `ExplosionState::begun`, `OPENING_DARK_FRAMES`)
  - `SpaceDrifts` (`PictureAge`)
