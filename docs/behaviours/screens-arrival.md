# Her arrival at Ceres: behaviour spec

Mechanisms: types::bounded, render::light, render::palette

What the player sees as a new game starts: the screen stays dark while the station is made
ready and the status bar is put up in the dark. Then Samus is standing at the top of the
station's shaft, facing the screen, and the picture comes up from black to full brightness over
one second while she waits on the elevator's pad; once it is fully up, play begins. Written
behaviour first, from the oracle's records over time. Vectors:
[`scenarios/vectors/screens-arrival.toml`](../../scenarios/vectors/screens-arrival.toml).

## Header

**Area crate.** `scenes::arrival`.

**Scope: the first piece of the cinematics (the plan's F4), Samus's arrival.** This piece is the
arrival of a new game at Ceres: the moment the new game begins as the flight hands on, the
dark wait while the game makes the start ready, the moment the status bar goes up in that wait,
the moment she arrives, and the fade in up to play. It is the arrival's own State (where the
arrival has got to, the screen's brightness, the fade's count and the status bar's wait) and
what the arrival hands the other domains as the new game begins, as the status bar goes up and
on the frame she arrives. Later pieces of F4 add the flights, the station's explosion, the
ending and the credits. The same Ceres start is available when she chooses a file saved
at that arrival. `ASavedArrivalBegins` states what changes at that entry.

**What it reads.**
- **The flight hands on** (screens-flight): the frame the flight to Ceres has finished and the
  new game begins, with the screen's brightness as the flight leaves it. Which frame that is
  belongs to screens-flight.
- **Options hands on** ([SavedFile](modes.md#filestartroutes)): Arrival reads the released
  `scenes::arrival::SavedStart` (the receiving name of `save_files::SavedStart`) and
  the terminal `render::light::ScreenLight` of the Options picture. Flow owns the
  hand-on envelope and the dispatch opportunity. The Options boundary checks that
  its report and the selected route agree before release. The live frame clock,
  platform video and cartridge are carried beside the entry. The flight instead gives
  `scenes::arrival::HandOn`, its final light.
- **The music pause begins** (the start's loading, R2, with the platform's lag, T1; borrowed):
  the loader reports the frame on which it begins the pause it gives the room's music before the
  status bar goes up. Which frame that is is the loader's, so it is an input, true on one frame.
  The twenty frames counted from there are this domain's State, not one of the loader's fixed
  waits: the status bar going up is what the player sees of the arrival's own picture, so the
  arrival counts the pause (`TheStatusBarGoesUp`).
- **Whether the start is ready** (the start's loading, R2 and C1, with the platform's lag, T1;
  borrowed): the frame on which the game has made the start ready (the start's room in place
  with its enemies, the HUD up, the room's music loaded). How long that takes, its fixed waits
  included, is theirs, so it is an input, true on one frame.
- **The start** (content, the new game's start in our format): the room the game starts in, her
  place in it `(x, y)` as it loads, the view's place in it as it loads, the station she starts
  from, and the start's own goal colours for her block (sixteen colours, which are not her
  suit's). Its room and its enemies are the room loading's (R2, with the enemy framework's
  placing, C1).
- **Her suit's colours** (samus-appearance's content): the colours her suit shows as it stands,
  the power suit's at a new game: 15 colours over `render::palette::ColourOwner::Suit`, the
  colours its set shows (MECHANISMS' `render::palette` row, the seen colours), the same colours a
  room load lays over `Suit` (world-room-loader's `RoomLoadColours`).
- **The first room's goal colours** (`render::Palette`, the door passage's palette from
  world-doors): the opening's starting goal when the first room asks for it
  (`ANewGameBegins`). The room load lays its own goal colours over it
  ([`RoomLoadColours`](world-room-loader.md#roomloadcolours)). Her block, 192 to 207, takes the
  start's own colours when the status bar goes up (`TheStatusBarGoesUp`). A scoped start can
  supply its goal as it stands at that start.

**What it hands the others as the new game begins** (§1.4): the new game's start, to the owners that
hold it from then on: her place and her prior centre, both the start's place, and the way she faces
as she is made, the screen (the shared `Facing`, `Screen`), to samus-movement, whose `NewlyCreated`
makes her from them; the view's place and her place as the camera remembers it, to world-camera; the
station she starts from, to the door passage (world-doors); the goal colours as they stand, kept,
to world-doors' palette. Each receiving owner keeps its part of the start report (§5).

**What it hands the others as the status bar goes up** (§1.4): the moment, to interface-hud
(`NewFileStatusBar`, `NewFileMiniMap`); her block's goal colours, to world-doors' palette.

**What it hands the others, on the frame she arrives** (§1.4): her place and her pose, to
samus-movement and samus-appearance; the moment the arrival places the elevator's pad, with her
place then, to the station (boss-ceres-ridley §7.3, `PadPlaced`); the screen's colours; the
mini-map shown, to the HUD (interface-hud). Each frame of the fade in, the screen's
brightness, to the renderer.

**What it leaves.** The station's pad, which then holds her and lowers her, is the station's
(boss-ceres-ridley part 2). What her frame does while the pad holds her is samus-movement's and
samus-appearance's. Bringing in the room and placing its enemies are R2's and C1's; what the
status bar shows as it goes up is the HUD's (interface-hud), and when it goes up is this
domain's. Her State beyond her place, her prior centre and her facing as the new game begins is
not this domain's (§5). Starting the file (her energy, items, play time and the station's stage)
is the new file's (P2, run-progress). What plays in the fade in (her frame, the enemies, the
projectiles, the HUD, the random number, play time) runs as in play (§4); this domain only adds
the fade's step and says when play begins.

**What it replaces:** the engine's own new game: the start State it builds as the flight hands
on (her place and the way she faces as she is made, the view, the station, the goal colours), its
count of the music pause before the status bar goes up, and its start colours for her block.
At `scenes::arrival::NewGameStart` the new file takes its first-room goal. The renderer owns
the previous picture's publication.

**Notation.** Positions are whole pixels, x rightward and y downward, 16-bit, written in hex
(`0080`). Colours are 15-bit colours in hex, each named by its index among the screen's 256
colours (0 to 255). Frames are frames of the arrival; a frame here is one the game finishes (a
lag frame is the platform's and carries nothing of this domain over).

---

## 1. What the player can tell

### 1.1 Quantities

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| the arrival's stage | `ArrivalStage`: `Preparing`, `FadingIn` or `Playing` | whether the screen is dark, coming up, or she plays | every entry |
| the screen's brightness | `ScreenLight` ([screen-light](screen-light.md)): a level, 0 to 15, and whether the screen is blank (`Blanked` below and in the vectors) or lit (`Shown`) | how bright the picture is; a blanked screen shows nothing at any level | `PictureBrightens`, `PlayBegins`; output (the renderer) |
| the fade's count | `FadeCount`, frames, 0 to 32,768, inclusive: the frames left before the fade's next step | when the picture next brightens | `PictureBrightens`; set by `ANewGameBegins`, `TheStatusBarGoesUp` and `ArrivesAtTheTop` |
| the fade's rhythm | `FadeCount`, frames, 0 to 32,768, inclusive. The rule's value is `d` (`PictureBrightens`) | how many frames each level holds | `TheStatusBarGoesUp`, `ArrivesAtTheTop`, `PictureBrightens` |
| the status bar's wait | `StatusBarWait`: `NotBegun` (the music pause hasn't begun), `Pausing(n)` with `n` a `PauseFrames` count of the frames of the pause so far, 1 to 20 inclusive, or `Up` | the frame the status bar goes up, which sets the phase her cell blinks in on the mini-map once the picture comes up (interface-hud `HerBlink`) | `ANewGameBegins`, `TheStatusBarGoesUp`, `ArrivesAtTheTop` |
| the pause | frames, 20 (`TheStatusBarGoesUp`): a rule, not State | when the status bar goes up | `TheStatusBarGoesUp` |

### 1.2 What it remembers: state a caller can hold

The stage, the brightness (its level and whether it is blanked), the fade's count and the
status bar's wait: nothing else. A caller can build any of them in any value this spec allows,
read them back, carry them and restore them; a vector's `before` builds them and its `after`
reads them back.

The count saves as two little-endian bytes. In `Pausing`, the pause count saves as one byte.
Loading uses the same inclusive bounds as construction. The stage and wait keep their existing
saved forms. The rhythm uses the same checked quantity as the fade count and is a rule input.

### 1.3 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| the flight hands on | `scenes::arrival::HandOn`, an event with the screen's `ScreenLight` as the flight leaves it (screens-flight) | `ANewGameBegins` |
| the pause begins | `bool`: the loader begins the room's music pause this frame, the pause before the status bar goes up (the start's loading, R2, with T1's lag; borrowed) | `TheStatusBarGoesUp` |
| the start ready | `bool`: the game has made the start ready this frame (the start's loading, R2 and C1, with T1's lag; borrowed) | `StartsInTheDark`, `ArrivesAtTheTop` |
| the start | content: her place as the start loads her `(x, y)`, px, 16-bit; the view's place `(x, y)`, px, 16-bit; the station she starts from, a station of the start's area; the start's own goal colours for her block, sixteen 15-bit colours (the room is R2's) | `ANewGameBegins`, `TheStatusBarGoesUp`, `ArrivesAtTheTop` |
| her suit's colours | the 15 colours her suit shows, 15-bit, over `Suit` (samus-appearance's content, her suit as it stands; `render::palette`'s seen colours) | `ArrivesAtTheTop` |
| the room's goal colours | `render::Palette`, the door passage's goal. The opening or scoped start supplies it to `ANewGameBegins`. Room loading and `TheStatusBarGoesUp` write over it | `ANewGameBegins`, `TheStatusBarGoesUp`, `ArrivesAtTheTop` |

### 1.4 What it reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| the new game's start | `scenes::arrival::NewGameStart`, as the new game begins only: her place, the start's `(x, y)`, px; her facing as she is made, `Facing`, `Screen`; the view's place, the start's, px; her place as the camera remembers it, the start's, px, with no fraction; the station, the start's; the goal colours as they stand, all 256 kept | samus-movement `NewlyCreated` (her place, her prior centre, the same place, and her facing: she is made standing still facing the screen); world-camera (the view and her remembered place); world-doors (the station; the goal colours) |
| the status bar goes up | an event, on that frame only | interface-hud (`NewFileStatusBar`, `NewFileMiniMap`, with the frame count as it stands) |
| her block's goal colours | colours 192 to 207 of the goal, on the frame the status bar goes up: the start's own sixteen, in order; the other goal colours left as they are | world-doors (the goal the arrival's colours and later fades read) |
| she arrives | an event, on the arrival's frame only, with her place `(x, y)`, px, 16-bit, and her pose | samus-movement (her place; she stands still, facing the screen, with no speed); samus-appearance (her pose's look); boss-ceres-ridley (`PadPlaced`, with her place) |
| the room colours ready to publish | `scenes::arrival::Arrival::colours` (`render::Palette`), present through `scenes::arrival::ArrivalReport::arrival` on `ArrivesAtTheTop` | output (the renderer); world-doors (the colours a later fade starts from) |
| the mini-map shown | an event, on the arrival's frame | interface-hud |
| the screen's brightness | `ScreenLight` (§1.1), every frame | output (the renderer) |
| play begins | `bool`: the stage is `Playing` | the caller: from the next frame the game plays as in any room |

---

## 2. The Ceres start, the preparation and the arrival

### ANewGameBegins
- kind: mechanic.
- summary: as the flight hands on, the new game begins in the dark: her place is where the start
  puts her, she is made facing the screen, the view is where the start puts it, and the screen
  stays as the flight left it.
- params: none.
- switch: Fixed.
- The new file reaches its first room from the settled opening → the first room starts with a
  black goal in every set, available when the room asks for it. A scoped start that supplies
  the room's own goal colours uses them as supplied [R-begins, C-begins-goal].
- The flight hands on with the brightness `b`; the goal colours as they stand `g` (world-doors'
  palette); the start's place `(x, y)`, view `(vx, vy)` and station `s` → the stage `Preparing`, the
  brightness `b`, the fade's count 0, the status bar's wait `NotBegun`; the new game's start: her
  place `(x, y)`, her prior centre `(x, y)`, her facing `Screen`, the view's place `(vx, vy)`, her
  place as the camera remembers it `(x, y)` with no fraction, the station `s`, the goal colours `g`,
  every one kept [R-begins, C-begins-lit, C-begins-edge, C-begins-goal, C-begins-lit-goal]
- A blanked picture at hand-on → the display stays blanked through preparation and through
  `ArrivesAtTheTop`. The first visible picture uses the ready room colours and any changes on
  subsequent room turns through the turn `PictureBrightens` lifts the blank [R-begins,
  R-first-step].
- A scoped flown start with a shown picture at hand-on → keep its light. While the start is
  pending, the renderer holds the outgoing published colours. On a turn that publishes the
  ready `ArrivesAtTheTop` report, it takes the new room colours with the same light.
  `C-begins-lit-goal`, `C-arrival-picture-pending` and `C-arrival-picture-ready` check light, goal
  and the scene report. The renderer's held and ready colours are checked by
  `ArrivalColoursPublishAtReady`.
- A room colour whose goal the load leaves as it was → it keeps that goal. A drawing that
  selects that colour takes it from `ArrivesAtTheTop` unless that rule lays another colour over
  it [C-arrival-clear-goal, C-arrival-retained-goal].
- checked: oracle (recorded case N1); constructed.

### ASavedArrivalBegins
- kind: mechanic and timing.
- summary: a file saved at the Ceres arrival starts there again after Options goes dark, with
  its selected settings and saved supplies.
- params: none.
- switch: Fixed.
- Options gives `CeresBegins` with the selected file's `CeresArrival` route → admit
  `SavedArrivalReady` on the report cut, carrying the complete selected `save_files::RunSnapshot`
  and the final `types::options::Settings`. Keep the existing blank screen and carry the live
  video, clock and cartridge. Arrival does no work on this cut. A mismatched report and selected
  route leaves Options and the cartridge as they stood before the refused dispatch
  [C-saved-dispatch, C-saved-mismatch].
- Pending saved Arrival on the following cut → consume the entry once, begin `Preparing` at
  blank level 0 with fade count 0 and status bar `NotBegun`. Request
  `types::NamedStart::StationStart`, Ceres station zero. Use that station's content for the
  position, facing and camera outputs of `ANewGameBegins`. The selected restart point stays
  in the snapshot carried by save memory. The station's start does not use the stored area or
  station number as a second location selector [C-saved-first-work].
- On that start, the receiving owners use the final Options settings and the saved controls,
  health, inventory, active equipment, progress, remembered maps and accumulated play time.
  The station countdown starts inactive. Carry the active cartridge slot and the full snapshot,
  including fields retained only for save memory. Ceres's remembered map uses
  [ChooseFile](save-files.md#choosefile); the room and HUD apply their usual start rules.
  The start's initial picture stays blank. Room preparation sets up the gameplay picture and
  standard graphics on the inherited video, through their normal owners and encoding
  [C-saved-first-work, C-saved-restore].
- The first allowed work starts room preparation. The loader owns when each part is ready.
  The HUD reads the installed supplies when the bar goes up. Follow `StartsInTheDark`,
  `TheStatusBarGoesUp`, `ArrivesAtTheTop`, `PictureBrightens` and `PlayBegins` from there.
  Arrival gives the already loaded room to ordinary play at completion as in
  [the hand-on table](modes.md). A restored pending entry gives the same
  first work once. No stage of this receiver requests an arrival save, emits an arrival save
  receipt or leaves an arrival write pending. The cartridge image stays as it was at dispatch
  ([ArrivalSaves](save-files.md#arrivalsaves)) [C-saved-restore, C-saved-no-write].
- checked: constructed. The native movie's arrival is the flown path.

### StartsInTheDark
- kind: mechanic.
- summary: while the game makes the start ready, nothing of the arrival moves and the screen
  stays as dark as it was.
- params: none.
- switch: Fixed.
- `Preparing`, the start pending → keep the stage and brightness. `TheStatusBarGoesUp` can
  change the fade's count and supply its goal and status bar.
  `scenes::arrival::ArrivalReport::arrival`
  is absent [R-setup, C-setup-lit, C-arrival-picture-pending, C-bar-up-colours].
- While the flown start is pending, the loader's prepared room colours, including its beam
  colours, belong to the pending room. `ArrivesAtTheTop` supplies the renderer's first room
  colours [C-arrival-picture-pending, C-arrival-picture-ready].
- checked: oracle (recorded case S1); constructed.

### TheStatusBarGoesUp
- kind: mechanic.
- summary: in the dark, the game gives the room's music a pause of twenty frames, and on the
  frame after it puts up the status bar and sets her block's goal colours to the start's own.
- params: the pause, 20 frames.
- switch: Fixed.
- `Preparing`, the wait `NotBegun`, the pause begins → the wait `Pausing(1)`; nothing reported
  [R-pause-begins, C-pause-begins-lit]
- `Preparing`, the wait `NotBegun`, the pause not begun → the wait `NotBegun` [R-before-pause]
- `Preparing`, the wait `Pausing(n)`, `n` under 20 → the wait `Pausing(n + 1)`; nothing
  reported [R-pausing, R-pause-last, C-pause-again]
- `Preparing`, the wait `Pausing(20)` → the wait `Up`, the fade's count `d` (`PictureBrightens`'s
  rhythm); the status bar goes up; colours 192 to 207 of the goal take the start's own sixteen,
  in order, and the other goal colours are left as they are [R-bar-up, C-bar-up-colours,
  C-bar-up-and-ready]
- `Up`, at any stage → the wait `Up`; nothing reported [R-setup, R-first-frame, C-playing]
- The pause begins while the wait is `Pausing` or `Up` → it is not read: the wait moves as the
  arms above say [C-pause-again, C-bar-up-colours, C-up-pause]
- `FadingIn` or `Playing` with the wait `NotBegun` or `Pausing` → outside these rules: the
  status bar is always up before she arrives (`ArrivesAtTheTop`).
- The stage and the brightness are left as they are by every arm here, and the fade's count by
  every arm but the status bar's going up.
- So with the pause beginning on a frame `p`, the status bar goes up on frame `p + 20`: twenty
  frames of pause, `p` to `p + 19`, then the next (R-pause-begins to R-bar-up).
- checked: oracle (recorded cases P1 to P5); constructed.

### ArrivesAtTheTop
- kind: mechanic.
- summary: on the frame the preparation is done she appears at the top of the shaft, facing the
  screen, the room's colours go up on the screen and the mini-map shows; the fade in starts on
  the next frame.
- params: the arrival's height, 0 px (the top of the room); the colour the arrival turns
  black, 223; her colours, 192 to 207.
- switch: Fixed.
- `Preparing`, the start ready, the start's x `x` → the stage `FadingIn`, the fade's count `d`,
  the brightness left as it is; she arrives at `(x, 0000)`, standing still, facing the screen;
  the arrival places the pad with her at `(x, 0000)`; the mini-map is shown [R-arrival,
  C-arrival-adjusted, C-arrival-lit, C-bar-up-and-ready]
- The start ready while the status bar's wait isn't `Up` → outside these rules: the start's
  loading always puts the status bar up first, eight frames before in the record.
- So the player sees the mini-map on from the moment the picture first shows: the status bar
  goes up with it on (interface-hud `NewFileMiniMap`), and the arrival's showing it changes
  nothing they can see.
- The same arrival → `scenes::arrival::ArrivalReport::arrival` is present with the first complete
  room palette. Every colour takes the room's goal, then her suit's colours go over `Suit`,
  which `render` lays where her set shows them (193 to 207, in order), and colour 223 is black
  (`0000`). Her set's transparent first colour, 192, keeps its goal. This leaves the goal as it
  is after `TheStatusBarGoesUp` [C-arrival-colours, C-bar-up-and-ready, C-arrival-clear-goal,
  C-arrival-retained-goal, C-arrival-picture-ready].
- So the colours her suit shows are her suit's even where the goal holds others, and colour 223
  is black on the screen while its goal holds what the room gave it: a later fade heads for the
  goal (world-doors).
- checked: oracle (recorded cases S2, S3) for her place, the pad and the colours; constructed
  only for the mini-map shown: no row shows it change, since the map is already on as the
  start is made ready (§6).

## 3. The fade in

### PictureBrightens
- kind: mechanic.
- summary: each frame of the fade in counts down; when the count runs out the picture comes up
  one level and the count starts again, so each level holds `d + 1` frames.
- params: the rhythm, `d` = 1 frame; a rule from 0 to 32,768 frames.
- switch: **Parameter**, the rhythm (params).
- `FadingIn`, the fade's count `n` over 0 → the count `n − 1`, the brightness left as it is
  [R-first-frame, C-count-adjusted]
- `FadingIn`, the count 0, the level `l` under 15 → the count `d`, the level `l + 1`, `Shown`
  [R-first-step, R-step-mid, R-last-step, C-step-adjusted, C-step-from-shown]
- `FadingIn`, the count 0, the level 15 → the count `d`, the brightness left as it is, blanked
  or shown [C-full-blanked, C-full-shown]
- The longest count that still delays a brightness step is 32,768. That frame
  leaves 32,767. At zero the picture can brighten on the next frame and reload 32,768 when
  that is the rhythm. With a zero rhythm the picture can brighten on every frame. These
  limits keep a hold and a brightness step distinct.
- So from a blanked screen at level 0 the first step shows the picture at level 1, two frames
  after the arrival with `d` = 1, and level 15 is reached `2 × 15` = 30 frames after it
  (R-first-step, R-last-step).
- checked: oracle (recorded cases F1 to F4, every frame of the fade in in the cached rows);
  constructed (the adjusted rhythm, a fade from a lit or a full screen).

### PlayBegins
- kind: mechanic.
- summary: once the picture is fully up the fade in ends and she plays.
- params: none.
- switch: Fixed.
- `FadingIn`, after the fade's step, the brightness `Shown` at level 15 → the stage `Playing`,
  the fade's count 0 [R-last-step, C-full-shown]
- `FadingIn`, after the fade's step, any other brightness → the stage stays `FadingIn`
  [R-first-frame, R-first-step, R-step-mid, C-full-blanked]
- `Playing` → the stage stays `Playing`, the brightness and the count kept [C-playing]
- So a screen blanked at level 15 never comes up and the fade in never ends (C-full-blanked):
  no start leaves it that way.
- checked: oracle (recorded case F4); constructed.

---

## 4. Order that matters

- **The new game's first frame.** The flight hands on on the frame after its last
  (screens-flight); the new game begins on that frame, before any of the preparation's work,
  so the preparation's first frame already reads the start's place, view and station.
- **The status bar's frame.** The status bar goes up on the frame after the pause's twentieth, and
  her block's goal takes the start's own colours on the same frame. On a frame where both happen
  (a wait of `Pausing(20)` with the start ready), the bar goes up and she arrives. Neither reads
  what the other leaves, so their order decides nothing anyone sees: the status bar's report
  carries her block's goal, the start's own sixteen, and the screen's colours show her suit's
  colours over `Suit` and colour 223 black (C-bar-up-and-ready).
  The start is made ready later (eight frames later in the record), so on that frame the goal
  handed to world-doors already holds the start's own colours in her block, and the frame count
  interface-hud reads as the status bar goes up is that frame's.
- **The arrival's frame.** On the frame the preparation is done the game plays no frame of play: she
  arrives, the pad is placed and the colours go up, and none of the room's enemies or
  projectiles runs. The fade's first frame is the next one, so the pad's first run is the
  fade's first frame too (boss-ceres-ridley §7, Running).
- **A frame of the fade in** is a frame of play in every other respect, in play's order: her
  frame (held by the pad), the enemies, the projectiles, the HUD, the random number and play
  time, as on any frame of play. Then the fade takes its step (`PictureBrightens`), and then
  `PlayBegins` reads the brightness that step left. The colours the station's beacon sets on
  such a frame (boss-ceres-ridley `BeaconCycles`) are not touched by the fade: the fade changes
  brightness alone.
- **The fade's last frame** is the one whose step reaches level 15; the next frame is play, with
  nothing of the arrival left to run.

## 5. Out of scope, and who supplies it

- **The preparation's length (the start's loading, R2 and C1, with T1's lag):** which frame the
  start is ready on and which frame the music pause begins on, its fixed waits and its lag frames
  included. The twenty frames of the music pause are the one wait this domain counts, since the
  status bar going up is part of the arrival's own picture.
- **The random number as the preparation begins (shared-random, #1025):** the draw as the
  preparation's frame of work begins.
- **Loading the start room and placing its enemies (R2, C1):** the station's shaft, its two doors
  and the shaft's overlay; the room's colours written over the goal as it stood when the new game
  began. The start's own goal colours for her block (192 to 207) are content of the new game's
  start, put in the goal by `TheStatusBarGoesUp`.
- **The flight's end (screens-flight):** which frame the flight hands on, and the brightness it
  leaves.
- **Her State as she is made (samus-movement, samus-appearance):** the rest of her State as the
  new game begins. samus-movement's `NewlyCreated` makes her movement State from the reported
  place and facing: standing still, with no speed. Her look as she is made is samus-appearance's
  State at her initialization (its §1.6); her figure, the standing pose she is made in drawn
  plain, is samus-appearance's (#1064).
- **The doors' State at the new game (world-doors):** the doors in play, no doorway, no actors
  awaited.
- **The station's State at the new game (boss-ceres-ridley):** nothing cleared, no pad or cover
  before the arrival, the shaft not yet closing her escape, no Ridley, no warning.
- **The new file (P2, run-progress):** her energy, ammunition and items, play time from zero, the
  station's stage.
- **Her frame (samus-movement, samus-appearance):** standing still facing the screen from the
  arrival; held by the pad (boss-ceres-ridley §7.4) until it lets her go.
- **The pad and the cover (boss-ceres-ridley part 2):** placed with her place at the arrival.
- **The HUD (interface-hud):** what the status bar shows as it goes up for the new file; the
  mini-map following her once shown.
- **Audio (U1):** the room's music: its upload while the start is made ready, and asking for it
  on the arrival's frame (silence first, then the start room's track, through U1's queue).
- **The renderer:** showing the brightness and the colours.

## 6. Open questions

1. The start is recorded once (the any% movie's new game, a power suit, no items): a start in
   another room or with a suit is no row's; the arms state the arithmetic for any.
2. The fade in from other screens (the title, the intro's pages, the flights) is the same
   brightness fade in the records; whether those scenes share `PictureBrightens` is for their
   pieces (F2, F4) to decide.
3. The mini-map shown at the arrival has no recorded witness: the map is on in every cut of
   the row, so the HUD's round does not count it as evidence. What the player sees is the
   mini-map on from the first shown frame (`ArrivesAtTheTop`).
4. A new game that starts on Zebes (a file saved after Ceres) arrives by the gunship instead,
   a later F4 piece.
5. The pause is recorded once, twenty frames with no lag frame among them. A lag frame inside
   it would be the platform's and carry nothing (Notation), so it would lengthen the pause on
   screen; no row shows one.

## Source references

- [src/arrival/arrive.rs](../../crates/clean/scenes/src/arrival/arrive.rs)
  - `ArrivesAtTheTop` (module, `arrives_at_the_top`, `screen_colours`)
- [src/arrival/fade.rs](../../crates/clean/scenes/src/arrival/fade.rs)
  - `PictureBrightens` (module, `fade_in_frame`)
  - `PlayBegins` (module, `fade_in_frame`)
- [src/arrival.rs](../../crates/clean/scenes/src/arrival.rs)
  - `ArrivesAtTheTop` (`preparing_frame`)
  - `PictureBrightens` (`step`)
  - `PlayBegins` (`step`)
  - `StartsInTheDark` (`step`)
  - `TheStatusBarGoesUp` (`preparing_frame`)
- [src/arrival/new_game.rs](../../crates/clean/scenes/src/arrival/new_game.rs)
  - `ANewGameBegins` (module, `NewGameStart`, `a_new_game_begins`)
- [src/arrival/report.rs](../../crates/clean/scenes/src/arrival/report.rs)
  - `ArrivesAtTheTop` (`Arrival`)
- [src/fade_rhythm.rs](../../crates/clean/scenes/src/fade_rhythm.rs)
  - `PictureBrightens` (`Rules::picture_brightens`, `Rules::rhythm`)
- [src/arrival/status_bar.rs](../../crates/clean/scenes/src/arrival/status_bar.rs)
  - `TheStatusBarGoesUp` (module, `StatusBarUp`, `the_status_bar_goes_up`)
- [clean/scenes/src/arrival/state.rs](../../crates/clean/scenes/src/arrival/state.rs)
  - `ANewGameBegins` (`ArrivalState::new_game`)
  - `TheStatusBarGoesUp` (`MUSIC_PAUSE`, `PauseFrames`, `StatusBarWait`)
