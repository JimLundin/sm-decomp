# The gunship's flight to Ceres: behaviour spec

Mechanisms: render::light, render::palette, render::plane, types::program, render::budget,
  render::sprite, render::colour_effects

Mechanism spec: its music requests are rows of the
[music request](../audio/audio-music-request.md#the-senders-rows): `sound::MusicRequest`, and its
reply
`sound::MusicReply`.

What the player sees after the intro's last page: the screen is dark while the flight is made
ready and its music loads; then the gunship appears, seen from the front and turned, and rushes
toward the camera past streaking stars; with a white flash the view cuts to the gunship from
behind, flying away toward the station among drifting asteroids while the flash fades; then the
picture changes to the station's view and the words "SPACE COLONY" are typed out letter by
letter; after a pause the picture fades to black and the new game begins.
Vectors:
[`scenarios/vectors/screens-flight.toml`](../../../scenarios/vectors/screens-flight.toml).

## Header

**Area crate.** `scenes::flight`.

**Scope.** The flight carries its State, where the scene has got to, the turning plane that shows
the gunship (its angle, its zoom
and its position across the screen), the sprites (their places and motion), the white flash,
the label's step, the screen's brightness and the fade's count, from the State it begins with;
and what it hands the renderer each frame (the plane's transformation, the scroll, the flash,
the sprites it draws in their order, the label's letters), the requests for art and lights,
the music requests it hands to audio (U1) and the random draw each of its frames makes.

The flight holds the [shared plane pose](../game/plane.md#values). Its frame report gives the
matrix and whole-pixel scroll together as `PlaneTransform`, from the pose after the
stage and sprite motion. The drawing origin comes from the scene content and stays separate
from the transform.

**What it reads.**
- **Whether a request waits** (`sound::MusicReply`'s `waiting`): the flight waits in the
  dark while one does.
- **The scene** (content, the flight's scene in our format): how it is made ready (the plane's
  angle, zoom and place, the gunship drawing's origin in whole pixels, and the rushing stars'
place and speed), how it turns (the plane's angle
  and place, and the sprites placed, at most one of each kind, each with its place, drift and
  whether it wraps),
  the label program and the vortex program. The label program shows a letter at its place on
  the label layer or pauses. The caller chooses the language's label from the game's options.
  The vortex program selects one of two picture slots. A look pack can replace the art
  in those slots. The slot order, holds and loop stay fixed by the scene's program.
- **The sprites' looks** are ordered `render::sprite::SpriteFigure` content for
  each kind, including the two vortex looks. Flight selects the figure, origin,
  rank and colour row and offers them as `render::sprite::SpriteDrawRequest` values.
- **The sprite budget** is `render::budget::Rules` from the picture owner,
  part of the flight's configuration independently of which cut advances.
- **The two lights** added to `scenes::flight::state::SceneTurn` are the gunship's
  `engine_accent` and the station sprite's `navigation_light`. Each names a
  `render::colour_effects::ColourEffectRef` in the supplied effect content.

**What it hands the others, each frame:** the plane's transformation (four values) and its
scroll, to the renderer (the plane's drawing is the platform's); the flash, to the renderer's
colour blend; its ordered admitted `scenes::flight::DrawnSprite` references and
`render::sprite::SpriteFrame` from the shared draw list; each letter as its step begins, to
the tile writing; the screen's brightness, to the renderer; one draw of the game's random
number, to shared-random. On the first finished frame it asks audio to load and play the Ceres
flight tune. `scenes::flight::FlightReport::music_sample` (add, `Option<sound::MusicReply>`)
reports the actual readiness read to Flow and replay. After reporting completion, the flight
hands `scenes::arrival::HandOn` to the new game with the screen's brightness as it stands.
Its next frame of work is the new game's.

**Picture requests.** `scenes::flight::FlightReport::picture_requests` gives the
`scenes::flight::FlightPictureRequest` values for this frame in order.

- `InstallFlightArt` asks for the front drawing of the gunship on its plane, the
  sprite art and the starting palette. Restore ordinary drawing with no added flash.
- `ShowGunshipRear` asks to replace the front drawing with the rear drawing and
  add the flash at full strength to the plane, eligible sprites and backdrop. It
  carries no colour. Use `FlightReport::flash` on this and each following frame.
  The drawing stays in place and the blend stays enabled even when the flash
  reaches black. Both drawings use the same [plane view](screens-flight-display.md).
- `ClearStationLabel` (add) asks to empty the station label layer once, on
  reaching the station. Apply it before showing any letter from this frame.
- `ColourEffect(effects::palette::Request)` passes
  [the colour effects](../world/world-palette-effects.md#effectstarts) either
  `effects::palette::Request::StopAll` or `effects::palette::Request::Start` with the
  scene's reference. The receiver applies each request unchanged, in order.

In the vectors, `StopColourEffects` and `StartColourEffect` stand for the enclosed
`StopAll` and `Start` requests. Every stepped frame checks the whole list and the
reported flash against the expected final flash. An absent output or omitted list
expects an empty list. `FlightBegins` has no frame report.

**What it leaves.** The colour effects owner plays the engine and station lights.
Flight asks for the drawing and blend changes. The platform draws the supplied
art and blends the layers. Pixel comparisons belong to the platform.
The platform (T1) loads the flight's content, including
its colours, and owns the length of the load and the lag frames. Its music is
asked through the music request (`sound::MusicRequest`). The opening schedule supplies the
live reply at the flight's read. Saving the file as the new game begins is P2's. The shared
[draw list](../game/sprite-draw-list.md) owns origin admission, piece placement and slot allocation
for Flight's ordered capped requests. Writing a piece's picture, flips, size and colour
row into the screen's sprite table is the engine's encoding. What the random number is used for
is its readers'.

**What it extends.** The flight's frame report carries the music requests to audio,
picture requests, admitted sprite references, the shared sprite frame and the random draws.

**Notation.** Positions are pixels across the screen, x rightward and y downward, signed 16-bit
whole pixels with a fraction in 65,536ths (`-72.0`); a fraction written in hex is in
65,536ths (`.2000` is 1/8 px). Angles are in 256ths of a turn, written in hex (`20` is an eighth
of a turn, clockwise as the picture turns). Zoom is in 256ths, 0 to 32,767: 256 shows the plane
at its size, a larger zoom shows it smaller. Colours of the flash are 5-bit levels of red, green and blue, 0
to 31. Frames are frames of the flight; a frame here is one the game finishes (a lag frame is
the platform's and carries nothing of this domain over).

---

## 1. What the player can tell

### 1.1 Quantities

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| the flight's stage | `FlightStage`: `Starting`, `WaitingForMusic`, `RushingIn`, `FlyingAway`, `Label`, `FadingOut` or `Done` | what the screen shows | every entry |
| the plane's angle | 256ths of a turn, 0 to 255 | how the gunship is turned | `PlaneTransforms`; set by `FlightIsMadeReady`, `ViewTurnsAway`, `StationComesIntoView`, `FlightEnds` |
| the plane's zoom | 256ths, 0 to 32,767 | how large the gunship looks | `GunshipRushesIn`, `GunshipFliesAway`, `PlaneTransforms` |
| the plane's position | `(x, y)`, px with a fraction in 65,536ths, each signed 16-bit whole px | where the gunship stands on the screen | `StarsRushPast`, `GunshipFliesAway`, `PlaneTransforms` |
| the sprites | a set of sprites, at most one of each `FlightSprite` kind (`RushingStars`, `Station`, `SmallAsteroids`, `LargeAsteroids`, `Vortex`, `DistantStars`) with its place `(x, y)`, px with a fraction in 65,536ths on each; the rushing stars with their speed, 256ths of a px per frame, signed 16-bit; every other with its drift, 65,536ths of a px per frame, signed, and whether its horizontal drift wraps across 0 to 511 | where the stars, the asteroids, the vortex and the station are | `StarsRushPast`, `SpritesDrift`, `OutOfRangeSpritesAreLeftOut`, `SpritesDrawFrontToBack`; output (the sprite drawing) |
| the vortex's look | `VortexLook`: `First` or `Second`, read from its program's current show while the vortex is placed | which of its two pictures the vortex shows | `VortexAlternates`; output (the sprite drawing) |
| the flash | `(r, g, b)`, 0 to 31 each; black as the flight begins | how white the screen's backdrop glows | `FlashFades`; output (the renderer) |
| the label's progress | the label program's cursor, present in `Label`; the current show and its hold left in frames, 1 to 65,535 | when the next letter appears | `LabelIsTyped` |
| the screen's brightness | `ScreenLight` ([screen-light](screen-light.md)): a level, 0 to 15 (0 black, 15 full), and whether the screen is blank (`Blanked` below and in the vectors: it shows nothing at any level) or lit (`Shown`) | how bright the picture is | `PictureAppears`, `PictureDarkens`, `FlightEnds`; output (the renderer) |
| the fade's count | `FadeCount`, frames, 0 to 32,768 | when the picture next darkens | `PictureDarkens` |
| the fade's rhythm | frames, `d` (`PictureDarkens`): a rule, not State | how many frames each level holds | `LabelIsTyped`, `PictureDarkens` |

### 1.2 What it remembers: state a caller can hold

The stage, the plane's angle, zoom and position, the sprites (their places, and the rushing
stars' speed or each other sprite's drift and wrap, and the vortex program's cursor), the flash,
the label program's cursor, the brightness and the fade's count. A caller can build any
of them in any value this spec allows, read them back, carry them and restore them; a vector's
`before` builds them and its `after` reads them back.

### 1.3 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| a track waits | `sound::MusicReply`'s `waiting`: a request waits in the music request's queue as the frame's step runs | `PictureAppears` |
| sampled reply | `Option<sound::MusicReply>`, one reply per reached readiness read | `PictureAppears`, Flow and replay |
| the sprites' looks | `render::sprite::SpriteFigure` per kind, with first and second figures for the vortex | `PiecesArePlaced`, `SpritesDrawFrontToBack` |
| the two lights | two `render::colour_effects::ColourEffectRef` values from the scene's turn | `FlightLights` |
| the scene | content: made ready, the angle, the zoom (0 to 32,767), the plane's place (whole px) and the rushing stars' place and speed; the turn, the angle, the plane's place and the sprites placed, at most one of each kind (each a kind, a place, a drift and a wrap); the label and vortex programs, whose shows hold for 1 to 65,535 frames | `FlightIsMadeReady`, `ViewTurnsAway`, `StationComesIntoView`, `LabelIsTyped` |

### 1.4 What it reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| the plane's transformation | four signed 16-bit values `(a, b, c, d)`, in 256ths (`PlaneTransforms`) | output (the renderer's plane) |
| the scroll | `(x, y)`, the whole pixels of the plane's position, 16-bit | output (the renderer) |
| the flash | `(r, g, b)` as it stands | output (the renderer's colour blend) |
| admitted figures | ordered `scenes::flight::DrawnSprite` references, front first, with `Appearance`, whole-pixel origin and original `render::sprite::SpriteRequestIndex` | output |
| sprite frame | `render::sprite::SpriteFrame`: outcomes, writes and cleanup | output (the sprite drawing) |
| the random draws | a count of draws of the game's random number this frame, 0 or 1 (`EachFrameDrawsOnce`) | output (shared-random) |
| a letter typed | an event: the letter and its place, as its step begins | output (the tile writing) |
| the screen's brightness | `ScreenLight`, every frame | output (the renderer) |
| picture requests | ordered `scenes::flight::FlightPictureRequest` values, each `InstallFlightArt`, `ShowGunshipRear`, `ClearStationLabel` or `ColourEffect(effects::palette::Request)` | picture and colour effects owners |
| the music requests | an ordered list of `sound::MusicRequest`: `Set(ceres)` and `Track(station_theme)`, each with its `MusicDelay` | output (the music request) |
| the flight done | `bool`: the stage is `Done` | the caller: the next frame starts the new game |
| the hand-on | once the flight is done, what the new game begins with: the screen's `ScreenLight` as the flight left it (`Blanked` at 0 when the fade ends it); none while it plays (`FlightEnds`) | the new game (screens-arrival) |

---

## 2. In the dark, then the gunship appears

### FlightBegins
- kind: mechanic.
- summary: the flight begins in the dark with nothing placed, yet to be made ready; the model
  gives this State, and its caller builds no other.
- params: none.
- switch: Fixed.
- The intro's last page done → the flight's State: the stage `Starting`; the angle `00`, the zoom
  0, the plane's position `(0.0, 0.0)`; no sprites; the flash `(0, 0, 0)`; no label; the
  brightness `Blanked` at level 0; the fade's count 0 [R-begin]
- So the screen stays dark through the long first frame, whatever the intro left it at; that
  frame then makes the flight ready (`FlightIsMadeReady`) and overwrites the rest.
- checked: oracle (recorded case B1).

### FlightIsMadeReady
- kind: mechanic.
- summary: the flight's first frame makes it ready as the scene says: the plane shows the
  gunship from the front, turned and small, and the stars are placed to rush; the screen is
  dark and the flash black. The flight asks audio to load and play its tune.
- params: the load delay of 8 frames and the play delay of 14 frames. The angle, zoom and places
  come from the scene.
- switch: Fixed.
- `Starting`, the scene made ready with the angle `a`, the zoom `z`, the plane's place `(x, y)`
  and the rushing stars at `(p, q)` with speed `v` → the stage `WaitingForMusic`; the angle `a`,
  the zoom `z`, the plane's position `(x.0, y.0)`, fractions 0; the sprites: the rushing stars
  alone at `(p.0, q.0)` with speed `v`; the flash `(0, 0, 0)`; the brightness `Blanked` at level
  0. The frame reports `Set(ceres)` with delay `Usual`, then `Track(station_theme)` with delay
  `After(14)` [R-setup, C-setup-lit]
- Any stage other than `Starting` → an empty list of music requests [R-wait, R-appear, C-done]
- checked: oracle (recorded cases S1, S2, S3); constructed.

### PictureAppears
- kind: mechanic.
- summary: the flight waits in the dark while its music is still queued; on the first frame
  none is, the picture comes on at full brightness and the gunship starts to rush in.
- params: none.
- switch: Fixed.
- Work starting in `WaitingForMusic` → read the current reply once and return it in
  `FlightReport::music_sample` [R-wait, R-appear, C-appear-from-lit].
- Work starting in any other stage, or a cut with no readiness work → no sampled reply
  [R-setup, C-setup-lit, R-rush-first, C-done].
- `WaitingForMusic`, a track waits → the stage and picture hold [R-wait].
- `WaitingForMusic`, no track waits → the stage `RushingIn`, the brightness level 15, `Shown`
  [R-appear, C-appear-from-lit]
- So the stars take their first rush on that same frame (`StarsRushPast`). The picture appears
  with them already moving (R-appear).
- checked: oracle (recorded cases S2, S3); constructed.

## 3. The rush toward the camera, and the turn

### GunshipRushesIn
- kind: mechanic.
- summary: the gunship grows as it rushes at the camera, its zoom falling by 16 each frame
  until it would be too large, and then the view turns to follow it away.
- params: the zoom's step 16; the zoom it turns at, under 32.
- switch: Fixed.
- `RushingIn`, the zoom `z` at least 32 → the zoom `z − 16` [R-rush-first, R-rush-mid,
  C-last-rush]
- `RushingIn`, the zoom under 32 → the turn (`ViewTurnsAway`) [R-turn]
- checked: oracle (recorded cases R1, R2, R3); constructed.

### StarsRushPast
- kind: mechanic.
- summary: while the gunship rushes in, the stars streak past ever faster: their speed rises by
  half a pixel per frame each frame, and the stars and the plane both move by it, down and to
  the right alike.
- params: the speed's rise, 128 (in 256ths of a px per frame, each frame).
- switch: Fixed.
- `RushingIn`, the rushing stars placed with speed `v` → their speed `v + 128`; their place and
  the plane's position each move by `(v + 128) / 256` px on x and on y alike, fractions carried
  `(v + 128) × 256` in 65,536ths [R-appear, R-rush-first, R-rush-mid, C-last-rush]
- In any other stage, or with no rushing stars, nothing rushes (R-wait, R-turn).
- checked: oracle (recorded cases S3, R1, R2); constructed.

### ViewTurnsAway
- kind: mechanic.
- summary: the view cuts to the gunship from behind, turned the other way, with a white flash;
  the rushing stars go, and the sprites of the scene's turn appear (in the game, the station,
  the asteroids, a vortex and distant stars).
- params: the flash `(31, 31, 31)` (the angle, the place and the sprites are the scene's content).
- switch: Fixed.
- The turn (from `GunshipRushesIn`), the scene's turn with the angle `a`, the plane's place
  `(x, y)` and its sprites → the stage `FlyingAway`; the angle `a`; the plane's whole pixels
  `(x, y)` with their fractions left; the zoom left as it is; the flash `(31, 31, 31)`; the
  rushing stars gone and each of the turn's sprites placed at its place with fractions 0, with
  its drift and wrap [R-turn, C-turn-fraction]
- On this turn alone → request `ShowGunshipRear` before both lights. An empty set of
  turn sprites gives the same three requests and white flash [R-turn, C-turn-vortex,
  C-turn-no-sprites].
- checked: oracle (recorded case R3); constructed.

### FlightLights
- kind: output.
- summary: the flight gets its own colours in the dark. The engine flickers and the station
  lights pulse from the moment the view turns, even under the white flash.
- params: the two effects come from the scene's turn content.
- switch: Fixed.
- `Starting` → request `InstallFlightArt`, then stop all running colour effects.
  Start neither light [R-setup, C-setup-lit].
- After `ShowGunshipRear` on the turn (`ViewTurnsAway`) → start the engine accent,
  then the station sprite's navigation light. Send both references in that order
  even without sprites [R-turn, C-turn-fraction, C-turn-vortex, C-turn-no-sprites].
- Any other flight frame → no colour effect requests. A rush from zoom 32 to 16 starts neither
  light. Flying away, showing the label and fading out leave the effects running,
  including on the last blank frame
  [R-wait, R-appear, C-last-rush, R-away-first, R-station, R-fade-last, C-done].
- checked: oracle (setup publication and the two starts), constructed. The recorded setup
  finds the effect places empty. The stop is checked by its request.

## 4. Flying away toward the station

### GunshipFliesAway
- kind: mechanic.
- summary: the gunship shrinks as it flies away, slowly at first and then twice as fast, and
  drifts left by an eighth of a pixel each frame; once small enough the view changes to the
  station.
- params: the zoom's steps, 16 under 3,072 and 32 under 8,192; the zoom it ends at, 8,192; the
  plane's drift, −8,192 in 65,536ths (−1/8 px) on x.
- switch: Fixed.
- `FlyingAway`, the zoom `z` under 3,072 → the zoom `z + 16`; the plane's x `− .2000` [R-away-first]
- `FlyingAway`, the zoom from 3,072 to under 8,192 → the zoom `z + 32`; the plane's x `− .2000`
  [R-away-fast]
- `FlyingAway`, the zoom at least 8,192 → the station's view (`StationComesIntoView`) [R-station]
- checked: oracle (recorded cases A1, A2, A3); constructed.

### FlashFades
- kind: mechanic.
- summary: the white flash fades one level per frame on each of its colours, to black.
- params: the step, 1 level per frame.
- switch: Fixed.
- `FlyingAway`, the flash `(r, g, b)` → `(max(r − 1, 0), max(g − 1, 0), max(b − 1, 0))`
  [R-away-first, C-flash-floor]
- checked: oracle (recorded cases A1, A2); constructed.

### SpritesDrift
- kind: mechanic.
- summary: each placed sprite drifts sideways by its own speed every frame, whatever the stage,
  those that wrap coming back in on the other side of 512 px.
- params: none (each sprite's drift and wrap are its own).
- switch: Fixed.
- A drifting sprite at x `p` (with its fraction), its drift `s`, wrapping → x `(p + s)` with the
  whole pixels taken modulo 512 (0 to 511) [R-drift, C-drift-wrap]
- A drifting sprite that does not wrap → x `p + s`, signed 16-bit whole pixels [R-drift,
  C-drift-negative]
- The sprites' y never changes but in the rush (`StarsRushPast`).
- checked: oracle (recorded case D1, and the row's cuts 116-801 with the game's scene, harness
  case H1); constructed.

### VortexAlternates
- kind: mechanic.
- summary: the vortex plays its picture program while placed, even when it is outside the
  drawing range or the screen is blanked.
- params: none (the vortex program is scene content).
- switch: Fixed.
- Admitted vortex programs show the First slot, show the Second slot, then go back to the
  First show. Each slot occurs once in the program and has a positive hold. The reference
  holds are one frame each. The program uses the shared
  [program rules](../world/world-blocks.md#thescriptsrun).
- The turn places the vortex (`ViewTurnsAway`) → start its program and show its first picture
  on that frame [R-turn, C-turn-vortex]
- A vortex placed as the frame begins → run its program once before drawing. The reference
  program changes first to second [R-draw-order, C-far-vortex] and second to first
  [C-vortex-back, C-drift-negative]. A show held for more than one frame keeps its picture
  [C-vortex-holds-picture].
- No vortex placed → no look [C-done, R-fade-last].
- This drawing contract uses the admitted vortex programs and their carried
  samples. Existing snapshot admission for Flight is outside this scope.
- checked: oracle (recorded cases R3, V1, and the row's cuts 116 to 801, harness case H2);
  constructed.

## 5. The station's view and the label

### StationComesIntoView
- kind: mechanic.
- summary: the picture changes from the gunship's plane to the station's view, on which the
  label will be typed; the plane is put back square and at its size.
- params: the zoom 256; the angle 0; the plane's place `(0, 0)`.
- switch: Fixed.
- From `GunshipFliesAway` at the zoom's end → the stage `Label`; the zoom 256, the angle 0, the
  plane's position `(0.0, 0.0)` with fractions 0; the label's layer shown and emptied; the
  label program runs from its first row on this frame [R-station, C-label-content].
  Request only `ClearStationLabel` on this transition. Clear before typing, even
  when the first step pauses or the program ends immediately. Later letters,
  holds and fading never repeat this request [R-label-letter, R-label-hold, R-label-end].
  If it ends without a show, the stage is `FadingOut` and the fade's count is `d`
  [C-label-empty].
- checked: oracle (recorded case A3); constructed.

### LabelIsTyped
- kind: mechanic.
- summary: the label is typed one step at a time: each step shows its letter as it begins and
  holds for its frames; after the last step the picture starts to fade out.
- params: none (the label program is scene content).
- switch: Fixed.
- The program has a show for each letter or pause and an end after its last show. Its
  cursor advances by the shared [program rules](../world/world-blocks.md#thescriptsrun).
- `Label` → run the program once per finished frame [R-label-hold]. When a letter show begins,
  type that letter at its place. A pause begins without typing [R-label-letter, C-label-content].
- The program ends → the stage becomes `FadingOut` on this frame with count `d`. The first fade
  step belongs to the next finished frame [R-label-end, C-label-end-adjusted, C-label-empty].
- checked: oracle (recorded cases L1, L2, L3); constructed.

## 6. The fade out and the end

### PictureDarkens
- kind: mechanic.
- summary: the picture darkens one level every `d + 1` frames; at level 1 the next step blanks
  it.
- params: the rhythm, `d` = 1 frame; a rule from 0 to 32,768 frames.
- switch: **Parameter**, the rhythm (params).
- Each finished `FadingOut` frame → apply [LightFades](screen-light.md#lightfades)
  with the [picture_darkens row](screen-light.md#the-fade-table) and this scene's rhythm
  [R-fade-count, R-fade-step, C-fade-adjusted]. Give the resulting light and count to
  [FlightEnds](#flightends). A shown picture at level zero still waits for blanking
  [R-fade-last, C-fade-at-zero].
- checked: oracle (recorded cases O1, O2, O3); constructed.

### FlightEnds
- kind: mechanic.
- summary: once the picture is black and blanked, the flight is over: its plane and its sprites
  are cleared, and the next frame starts the new game with the brightness the flight hands on.
- params: none.
- switch: Fixed.
- `FadingOut`, after the fade's step, the brightness `Blanked` at level 0 → the stage `Done`; the
  angle 0, the zoom 0, the plane's position `(0.0, 0.0)`, no sprites, no label, the fade's count
  0; the flash left [R-fade-last]
- `FadingOut`, after the fade's step, any other brightness → the stage stays `FadingOut`
  [R-fade-step, C-fade-at-zero]
- A flight already in `Done` stays there. Supplied sprites still drift and a placed vortex's
  program still runs [C-done, C-vortex-holds-picture].
- The flight `Done` with the brightness `b` → the hand-on: the new game begins with `b`, the
  screen's brightness as the flight left it (`Blanked` at 0 when the fade ends it). Its next
  frame of work, whether that frame finishes or lags, is the new game's (screens-arrival), and
  the flight is not played again [R-fade-last, C-done, C-done-lit; the join of the rows,
  harness case J1].
- The stage anything but `Done` → no hand-on: the new game has not begun [C-fade-at-zero,
  R-setup, R-wait, R-rush-first, R-away-first, R-label-hold, R-fade-count].
- checked: oracle (recorded case O3, and the join J1); constructed.

## 7. The plane's transformation

### PlaneTransforms

- kind: mechanic.
- summary: each finished flight frame publishes the transform of its resulting pose.
- params: the [shared plane rule](../game/plane.md#planetransforms).
- switch: Fixed.
- A finished frame in any stage → publish the shared transform after the stage and sprite
  motion, including the cleared pose on the final cut
  [R-setup, R-rush-mid, R-turn, R-away-fast, R-station, C-done].
- checked: oracle; constructed.

Each finished frame also reports the [flight's display selection](screens-flight-display.md)
and the imported drawing origin in whole pixels. Both are separate from the transform.

## 8. The sprites drawn

Draw list: these sprites are rows of [the sprite draw list](../game/sprite-draw-list.md) in
`SceneObjects`.

### OutOfRangeSpritesAreLeftOut
- kind: mechanic.
- summary: a sprite placed far above or under the screen is left out that frame; it keeps its
  place and goes on moving, and takes none of the screen's pieces.
- params: the rows drawn, a whole-pixel y from −128 to 382.
- switch: Fixed.
- A placed sprite, its whole-pixel y `y` with `−128 ≤ y ≤ 382` → admitted [R-draw-order,
  C-far-edges]
- A placed sprite, `y < −128` or `y > 382` → left out; its place, drift and look go on as
  ever [C-far-edges, C-far-vortex]
- Its x does not decide it: a sprite anywhere across is admitted while its y is in range
  [C-far-edges, C-flight-admitted-figures]. The clip in `PiecesArePlaced` gives the piece
  positions and the [sprite budget](../game/sprite-budget.md) decides which fit.
- checked: oracle (R-draw-order); constructed (C-far-edges, C-far-vortex, C-pieces-edges,
  C-pieces-low, C-flight-admitted-figures); original only for out-of-range origins,
  which are absent from the shipped scene.

### SpritesDrawFrontToBack
- kind: mechanic.
- summary: the sprites are drawn in one order, nearest first: the rushing stars, the large
  asteroids, the station, the small asteroids, the vortex and the distant stars. Where two
  overlap the earlier shows in front, and when the screen runs out of pieces the later lose
  theirs first: in the game's scene the distant stars lose some of their pieces every frame.
- params: the order, front first: `RushingStars`, `LargeAsteroids`, `Station`, `SmallAsteroids`,
  `Vortex`, `DistantStars`.
- switch: Fixed.
- The sprites admitted this frame (`OutOfRangeSpritesAreLeftOut`) → give their figures
  in that order, each with its input request ordinal, its kind and whole-pixel place
  (`floor` of x and of y), with the vortex's look selected. Each rank is the
  figure kind's position in this order [R-appear, R-turn, R-draw-order,
  C-draw-order-all, C-far-edges]
- A figure uses all the remaining slots or receives none → the list keeps its
  admitted reference. Read its request outcome and surviving ordinary placements
  from the frame using the original request ordinal [C-flight-admitted-figures].
- For each figure, offer one `SpriteDrawRequest` in `SceneObjects` with its rank,
  `Capped` placing, the figure kind's colour row as `SpriteColours::Replaced`,
  zero art base, the cinematic origin window and `Parks` clip.
  Its written and capped counts come from the frame's request outcome
  [R-draw-order, C-pieces-hidden]
- A figure with no pieces stays in the admitted list and writes nothing
  [C-pieces-hidden, C-draw-order-all]
- No sprite admitted → an empty reference list and no planned writes [R-fade-last, C-far-vortex]
- checked: oracle (recorded cases S3, R3, V1, and every cut from 32 to 802 by the sprites the
  row holds, harness case H2); constructed (C-flight-admitted-figures).

### PiecesArePlaced
- kind: mechanic.
- summary: ordinary points use the sprite's place and its pieces' offsets. A
  parked piece spends a slot out of view.
- params: the draw list's parking clip.
- switch: Fixed.
- An admitted flight figure → use the shared
  [parking clip](../game/sprite-draw-list.md#spritepiecespark).
  Ordered `render::sprite::SpritePlacedPiece` writes give ordinary `SpriteDecodedPlace::Point`
  and `Parked` placements subject to the budget. The
  [ordinary placement view](../game/sprite-draw-list.md#spriteframeshowseachpiece)
  reports the points that survive. The flight fixture also checks parked writes in order
  [R-draw-order, C-pieces-hidden, C-pieces-edges, C-pieces-low].
- checked: oracle (the row's cuts 32 to 801, harness case H2, by the screen's sprite table with
  the game's looks); constructed.

## 9. The random number

### EachFrameDrawsOnce
- kind: mechanic.
- summary: every frame of the flight draws the game's random number once, from its first frame
  to its last; the flight reads none of it.
- params: one draw a frame.
- switch: Fixed.
- Any stage as the frame begins but `Done` → one draw (shared-random's `AdvanceRandom`) this
  frame [R-setup, R-wait, R-rush-mid, R-drift, R-label-hold,
  R-fade-last]
- The stage as the frame begins `Done` → none. The flight's next frame is the new game's, and
  its draw is the new game's (C-done).
- The draw falls as the frame's work begins; a frame whose work runs long shows it before it
  finishes (the platform's lag, T1), and the report carries it with the frame.
- checked: oracle (recorded cases S1, S2, O3, and every finished cut from 32 to 802, harness
  case H3); constructed.

---

## 10. Order that matters

- **Within a frame:** run the picture program once for a vortex present at the start of the
  frame. The vortex keeps showing a picture while its hold continues (`VortexAlternates`).
  Run the stage's step (§2 to §6). If the turn places a vortex, start its program and show its
  first picture on that frame. Then the stars rush (`StarsRushPast`) if the stage is
  `RushingIn`, and every placed sprite drifts (`SpritesDrift`). Publish the transform and
  scroll (`PlaneTransforms`) with the sprite list (§8) from the resulting State.
- **The sprites drawn** are listed front first (`SpritesDrawFrontToBack`), and the draw list
  processes their requests in that order, so the order decides which shows in front and which
  loses pieces
  when the screen runs out.
- So on the turn's frame the new sprites are drawn where they have drifted to, the vortex in its
  first look.
- So on the frame the picture appears the stars already rush (R-appear); on the turn the
  rushing stars are gone before they would rush, and the new sprites drift on the frame they
  are placed (R-turn); on the station's frame the transformation is the square one at 256.
- **Picture requests** belong to the finished frame that makes them. Admission, restoring
  a state and holding an unfinished frame issue none. A restored frame that still has to
  finish makes its requests once when it finishes. Apply them before
  [advancing the effects](../world/world-palette-effects.md#order-that-matters) on that
  frame. Each admitted light shows its first sample on the turn. A hold advances no light.
- **The turn's frame** changes neither the zoom nor the flash's fade: the zoom falls no further
  and the flash is first dimmed on the next frame.
- **The station's frame** does fade the flash and drift the plane before the plane is put back,
  so the plane's position ends at `(0.0, 0.0)` on it.
- **The label's last step** ends on the frame its hold runs out; the fade's first count is the
  next frame.

## 11. Out of scope, and who supplies it

- **The flight's loading and its lag (T1):** how long the first frame takes, and the frames that
  lag while the music loads.
- **The music request** takes the flight's requests (`sound::MusicRequest`) and supplies the
  reply (`sound::MusicReply`) through [Mode's opening work](../game/modes.md#openingmusicscenework).
- **The plane's drawing (E4, the platform)** uses the requested art and blend, the
  frame's flash and the scene's [shared transform](../game/plane.md#planetransforms).
- **The colours that cycle (R4):** [the colour effects](../world/world-palette-effects.md)
  own the running places, sample colours, destinations, holds and repeats. The renderer
  keeps the published colours when the new game takes over. The flight sends no further
  requests after its last frame.
- **The pictures (content, drawn by the platform):** the gunship from the front and from behind
  on the plane, the sprites' pictures and their animation, the label's letters, and the
  flight's colours as its content loads them.
- **The new game (P2, screens-arrival):** saving the file and the arrival, from the frame after
  the flight is done; the arrival's own State, which the new game builds from the brightness the
  flight hands on.
- **The outgoing picture:** its published colours belong to the renderer. Flight hands on the
  light in `scenes::arrival::HandOn`. The first room takes its own goal from
  [the Arrival entry](screens-arrival.md#anewgamebegins), and its display takes the room's colours
  from the ready report in [ArrivesAtTheTop](screens-arrival.md#arrivesatthetop).
- **[The sprite budget](../game/sprite-budget.md)** decides which of the frame's pieces the screen
  has room for,
  taken in the flight's order; the flight's are `Capped`.
- **The engine's encoding:** a piece's picture, flips, size and colour row written into the
  screen's sprite table, and a hidden piece written where it does not show.
- **Game-random:** the draw's arithmetic (`AdvanceRandom`) and the readers of the number.

## 12. Open questions

1. The flight is recorded once (the any% movie's new game): every frame of it is the same in
   every run, as no input reaches it.
2. The label's letters for another language are other content: the steps a language skips are
   the content's choice, not a rule here.
3. The flight draws one random number per frame (`EachFrameDrawsOnce`), and every
   cinematic scene shows its sprites with the same range of rows
   (`OutOfRangeSpritesAreLeftOut`). The flight vectors cover only this scene.

## Source references

- [src/flight/drawing.rs](../../../crates/clean/scenes/src/flight/drawing.rs)
  - `OutOfRangeSpritesAreLeftOut` (`CINEMATIC_SPRITE_WINDOW`, `drawn`)
  - `PiecesArePlaced` (`drawn`)
  - `SpritesDrawFrontToBack` (`DRAW_ORDER`, `drawn`)
- [src/flight/frame.rs](../../../crates/clean/scenes/src/flight/frame.rs)
  - `EachFrameDrawsOnce` (`FlightReport::random_draws`, `random_draws`)
  - `FlightEnds` (`FlightReport::done`, `hands_on`)
  - `FlightIsMadeReady` (`FlightReport::music`)
  - `FlightLights` (`FlightReport::picture_requests`)
  - `FlashFades` (`FlightReport::flash`)
  - `PictureAppears` (`FlightReport::music_sample`, add)
  - `LabelIsTyped` (`FlightReport::typed`)
  - `PlaneTransforms` (`FlightReport::plane`)
  - `SpritesDrawFrontToBack` (`FlightReport::sprites`, `FlightReport::sprite_frame`)
- [src/fade_rhythm.rs](../../../crates/clean/scenes/src/fade_rhythm.rs)
  - `PictureDarkens` (`Rules::picture_darkens`, `Rules::rhythm`)
- [src/flight/sprites.rs](../../../crates/clean/scenes/src/flight/sprites.rs)
  - `SpritesDrift` (`WRAP_WIDTH`, `drift`, `drift_one`)
  - `StarsRushPast` (`STAR_SPEED_RISE`, `rush`)
  - `VortexAlternates` (`advance_vortex`, `vortex_turn`)
- [src/flight/stages.rs](../../../crates/clean/scenes/src/flight/stages.rs)
  - `FlashFades` (`faded`, `fly_away`)
  - `FlightEnds` (`end`)
  - `FlightIsMadeReady` (`CERES_FLIGHT_TUNE`, `StageEvents::music`, `make_ready`)
  - `GunshipFliesAway` (`AWAY_BANDS`, `PLANE_DRIFT_LEFT`, `ZoomBand`, `fly_away`)
  - `GunshipRushesIn` (`RUSH_ZOOM_STEP`, `TURN_ZOOM`, `rush_in`)
  - `LabelIsTyped` (`StageEvents::typed`, `type_label`)
  - `PictureAppears` (`appear`)
  - `PictureDarkens` (`fade_out`)
  - `StationComesIntoView` (`start_station_label`, `FlightPictureRequest::ClearStationLabel`, add)
  - `ViewTurnsAway` (`FLASH_WHITE`, `turn_away`, `FlightPictureRequest::ShowGunshipRear`)
- [clean/scenes/src/flight/state.rs](../../../crates/clean/scenes/src/flight/state.rs)
  - `FlightBegins` (`State::begins`)
  - `FlightLights` (`SceneTurn::engine_accent`, `SceneTurn::navigation_light`)
