# The baby's discovery

Mechanisms: types::program

In the second played scene of the intro, Samus approaches an egg. It rocks, cracks and scatters
shell fragments. The baby rises through the shell, sheds droplets and floats in place. Then it
follows Samus, passes in front of her and behind her, and cries twice more. The spent shell
cues page three. Samus and the baby are still visible in the return dissolve.

## Header

This F2 companion owns the placed egg and baby, their pictures and movement, the shell
fragments and droplets, the hatch and cry requests, the relative sprite order, and the
page-three cue. It owns when the demo takes a room turn and supplies its figures, and when
the encounter publishes a picture. These rules replace the scheduling decisions in game's
played discovery adapter and its live intro caller. The owner is `scenes::discovery`.

[The intro](screens-intro.md) sends `scenes::intro::DiscoveryRequest::StartDiscovery` alongside
the room setup and `FinishDiscovery` when the return dissolve's remaining count reaches zero.
Discovery returns `scenes::intro::DiscoveryReply::ReadyForPageThree` once. The intro prepares
page three on its next finished frame.
The demo supplies Samus's whole-pixel centre and camera scroll after her room turn.
It owns her controls, movement, appearance and projectiles. E1 draws the screen pictures.
The intro owns the dissolve, palette values, text and caret.
Audio U1 handles playing the ordered sound offers.
T1 says when the encounter advances a finished frame.

A position is a signed pixel coordinate with fractions in 65,536ths of a pixel. X increases
rightward and Y increases downward. Whole-pixel comparisons round toward the lower pixel.
Baby velocity uses signed eighths of a pixel per finished frame. Fractions appear in draw
positions only when they carry into another whole pixel.

## State and outputs

A caller can inspect or restore any valid snapshot. Positions in a restored encounter use the
same room coordinates as Samus. The dormant state has no encounter drawings. A newly placed
egg and baby have no picture until their first finished frame.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Egg | `Egg`: absent, waiting, hatching with an age in finished frames, or spent | `EggHatches`, `ShellScatters`, `PageThreeApproaches`; output |
| Baby's place | `Position` in room pixels | `BabyEmerges`, `BabyFollows`, `SlimeFalls`; output |
| Baby's motion | `BabyMotion`: absent, inside, rising with vertical speed and whether the baby has shed its droplets, hovering with frames left, or following with both speeds and a cry age | `BabyEmerges`, `BabyFollows`, `SlimeFalls` |
| Baby's pulse | `PulseAge`: observed finished frames since the first show in the current cycle, or no picture yet | `BabyPulses`; output |
| Pieces in flight | Up to six shell fragments and four droplets. Each has a `Position`, a content identity, and the number of finished frames of flight already applied | `ShellScatters`, `SlimeFalls`; output |
| Splashes | Each has the stopped droplet's `Position` and an observed age in finished frames since impact | `SlimeFalls`; output |
| Relative sprite order | `DiscoveryOrder`: `SceneFirst`, `SamusFirst` or `Hidden` | Discovery uses the incoming order for the room turn and the resulting order for the picture |
| Room work | Room turn and room figures, each requested at most once per cut | Demo and room picture producer |
| Picture publication | No publication, empty picture, or figures with `DiscoveryOrder` | Intro and E1 |
| Sound and cue | Ordered U1 offers, each with a sound identity and maximum waiting sounds. `DiscoveryReply`, `ReadyForPageThree` on the cue's cut and `Playing` on every other | Output to audio and the intro |

## Discovery content

The importer provides the typed scene content. A placed sprite supplies a drawing
reference and a palette reference. The sprite sheet and colours are installed by the intro
with the room. The drawings refer to those resources. The hatch, pulse and splash use
`types::program::clip::Clip` for their picture shows and `program::Frames` for their positive holds.
The encounter owns their cursors. It keeps hatch age for scatter and release. The pulse
and splashes keep their current program positions. For observation or restoration, the
position in a show corresponds to the preceding picture holds plus the part of the
current hold already spent. Pulse age starts again at zero on the first show of each
cycle. Splash age is zero on the impact cut.

- `Home` gives the egg and baby's shared starting anchor. The shipped anchor is (112, 155).
- `ShellPictures` gives a closed picture, a finite hatch program and a spent picture.
  It marks the displayed hatch frame on which
  the shell scatters and the baby comes free. Markers name ages relative to the first hatch
  frame, which is age zero. Use the spent picture at the end of the hatch program.
- `BabyPictures` is a nonempty looping picture program, from
  round through stretched, wide and stretched in the shipped scene.
- `Fragments` has six placed pictures with anchors and individual horizontal drifts.
  `Droplets` has four pictures with individual horizontal drifts. All drifts are signed
  pixels per finished frame. A fragment or droplet carries a finite series of signed vertical
  displacements, one in pixels for each frame of flight. The displacements are applied
  directly to position. The track for each fragment ends at the latest frame on which it can
  still be drawn. A droplet uses its last descent speed until impact if it reaches the end
  of its series.
- `SplashPictures` gives a nonempty finite program of impact pictures.
  `HatchSound` and `CrySound` name the sound resources with a queue allowance of six each.

The importer checks the references, that both hatch markers fall within the finite
program, that the summed holds fit in a frame count of at most 65,535, that the movement tracks are
nonempty, and that the final droplet displacement is positive. Positions and displacements
are checked to keep the supported scene inside the signed room coordinate range. The
shipped demo's movement yields one droplet release. A rising snapshot retains whether
the release has already happened.

## Encounter rules

### EggHatches

- kind: mechanic.
- summary: the egg waits for Samus, then rocks and opens.
- params: Samus's approach threshold is x 169 px. The hatch program is an imported sequence
  of picture shows with frame holds, followed by End. It uses the shared
  [program rules](world-blocks.md#thescriptsrun).
- switch: Fixed.
- Absent, on `StartDiscovery` → place egg and baby at `Home`, set the egg waiting and the baby inside,
  clear the encounter's motion, and set `SceneFirst`. Pictures begin on the first finished
  frame after placement, which may be the completion of the same game frame [R-placement, C-start].
- Waiting, Samus's x at least 169 → show the closed picture [R-first-draw, C-boundary].
- Waiting, Samus's x below 169 → start the hatch program and show its first picture on this
  cut. The first picture has age zero [R-trigger, C-trigger].
- Hatching on a further finished frame → run the hatch program once. Include the active
  picture for its whole hold [C-next-picture]. Scatter and release keep their own timing
  relative to the first hatch picture [R-break, R-release].
- checked: oracle; constructed.

### ShellScatters

- kind: mechanic.
- summary: the shell breaks, and fragments arc away.
- params: floor y 168 px.
- switch: Fixed.
- On the scatter marker → place the fragment cohort and offer `HatchSound` once. Apply the first
  flight step on this frame [R-break, C-burst].
- Fragment in flight with a remaining displacement → add its drift to X and add the next vertical
  displacement to its Y. Keep the picture when whole-pixel Y is less than 168, otherwise
  remove it before draw [R-fragment-motion, R-fragment-floor, C-fragment-floor].
- Fragment with its track exhausted → remove it before draw [R-fragment-exit, C-fragment-exit].
- checked: oracle; constructed.

### BabyEmerges

- kind: mechanic.
- summary: the baby rises above Samus then holds still.
- params: the rise aims 32 px above Samus's centre. Acceleration is 1/8 px per frame per
  frame, the speed limit is 17/8 px per frame in either direction, and the hover lasts 128 frames.
- switch: Fixed.
- Baby inside, on the release marker → start rising with vertical speed zero and droplets still to shed.
  The first movement is on the following finished frame [R-release, R-rise, C-burst].
- Rising with whole-pixel y no greater than the target (`baby_y <= samus_y - 32`)
  → increase vertical speed toward +17 eighths. Otherwise decrease it toward −17 eighths.
  Move by the new speed [R-rise, R-rise-limit, R-turn, C-rise-equal].
- After a rising step with speed nonnegative → hold the new place for 128 frames
  [R-hover-start, C-hover-start].
- Hovering → decrease the hold by one. On the frame it reaches zero, become following with
  both speeds zero and cry age zero, at the same place [R-hover, R-follow-ready, C-hover-end].
- checked: oracle; constructed.

### SlimeFalls

- kind: mechanic.
- summary: the rising baby sheds droplets that burst against the floor.
- params: rise trigger y 145 px and floor y 168 px.
- switch: Fixed.
- Rising, droplets still to shed and whole-pixel y 145 before the rise step → put the droplets at
  the baby's whole-pixel anchor, mark them shed, offer `CrySound`, and apply their first flight step on the same
  frame [R-slime, C-slime].
- Rising with droplets already shed, including a restored rise that still rounds to y 145
  → keep the existing droplets on their normal path and issue no new cry [C-slime-repeat].
- Droplet in flight → add its drift and vertical displacement. While `y < 168` it
  keeps flying and counts the applied step. At `y >= 168` it enters splash at the
  resulting position, drops its flight age and shows the first splash picture at age zero
  [R-slime-flight, R-impact, C-impact].
- Splash at its stopped place → run its imported picture program. Its rows are picture shows
  with frame holds and End. Remove the droplet before draw on the cut when the program ends
  [R-splash, R-splash-end, C-splash-end].
- checked: oracle; constructed.

### BabyPulses

- kind: mechanic.
- summary: the baby's shape cycles through its pulse, even behind the egg.
- params: the imported baby pulse program. Its picture shows hold for their frame counts.
  After the final picture, the program goes back to its first show.
- switch: Fixed.
- Baby placed and taking its first finished frame → show the first picture at pulse age zero
  [R-first-draw, C-first-pulse].
- Baby still present on a later finished frame → run the pulse program once and keep its
  current show. The wrap begins the first show on the same cut that the final hold expires
  [R-pulse, C-pulse-advance, C-pulse-loop].
- checked: oracle; constructed.

### BabyFollows

- kind: mechanic.
- summary: the baby chases Samus and cries twice.
- params: target `(samus_x, samus_y - 8)`; acceleration 1/8 px per frame per frame per axis.
  Speed limits ±20/8 px per frame horizontally and ±17/8 px per frame vertically.
- switch: Fixed.
- Following, on each axis where target is at or beyond the baby's whole-pixel place
  numerically → increase the speed one eighth toward its positive limit and apply the
  new speed [R-follow, R-follow-cap, C-follow-equal].
- Following, on each axis where the target is less → decrease the speed one eighth
  toward its negative limit and apply the new speed [R-order-left, C-follow-cap].
- Following with negative new horizontal speed → `SceneFirst` [R-order-left, C-follow-cap].
- Following with zero or positive new horizontal speed → `SamusFirst`
  [R-follow, R-order-zero, C-follow-equal].
- Following, cry age below 128 → add one to the age. Offer `CrySound` when that age reaches
  64 or 128 [R-cry-one, R-cry-two, C-cry].
- Following at age 128 → keep the age at 128 and issue no cry [R-quiet, C-quiet].
- checked: oracle; constructed.

### PageThreeApproaches

- kind: mechanic.
- summary: the hatch calls for the next page, then the room's figures disappear into the dissolve.
- params: the imported hatch duration and the intro's finish signal.
- switch: Fixed.
- Hatch program ends → enter spent, show the spent picture and send
  `ReadyForPageThree` on that cut. The baby and room retain their normal turns [R-page-cue, C-page-cue].
- Spent before `FinishDiscovery` → keep showing the spent picture without sending the cue
  again. The baby continues its pulse and movement [R-return-start, R-before-hide, C-spent].
- Spent on a finished cut with `FinishDiscovery` → after the room turn, remove the drawings
  and publish `Hidden`. Following motion, cries and the pulse do not advance on
  that cut [R-hide, C-hide].
- Absent after removal → remain hidden with no encounter effects [R-after-hide, C-absent].
- Ordinary unfinished cut → preserve the snapshot and produce no encounter events [R-return-start, C-lag].
- checked: oracle; constructed.

### DiscoveryRoomTurn

- kind: mechanic.
- summary: one room turn precedes the encounter, and the room draws while it remains visible.
- params: cut completion, intro request and discovery order.
- switch: Fixed.
- `StartDiscovery` places the actors before room work is decided. An unfinished cut can
  place them and still leave both pictures unseen [R-placement, C-start].
- An unfinished cut requests neither the room turn nor room figures and publishes no
  picture. It holds encounter motion, sound and cue. A finish request takes effect only
  on the finished cut carrying that request [R-return-start, C-lag, C-unfinished-finish].
- A finished cut requests the room turn once when the order after placement is
  `SceneFirst` or `SamusFirst`. The encounter uses the resulting Samus centre for
  its movement and hatching. Any page-three cue follows the room turn
  [R-page-cue, C-trigger, C-finished-start].
- On the finished cut carrying `FinishDiscovery`, the visible room gets its final turn.
  The demo owns the last control and pose decisions. Apply the finish after the room
  turn and before encounter motion or picture selection [R-hide, C-hide].
- On each finished cut, select the picture using the resulting `DiscoveryOrder`. When
  visible, request room figures once and publish them with the encounter figures in the
  selected order. When hidden, request no room figures and publish an empty picture for
  these groups. The next hidden cut has no room turn either
  [R-order-zero, R-hide, R-after-hide, C-follow-equal, C-hide, C-absent].
- checked: oracle; constructed.

## Order that matters

Draw list: the encounter's pictures are rows of [the sprite draw list](sprite-draw-list.md) in
`SceneObjects`, and `DiscoveryOrder` chooses the frame's order among its played intro scene rows.

In back-to-front terms, the airborne and splashing droplets are behind the shell fragments,
which are behind the baby, which is behind the shell. Within a cohort, the first listed
picture has foreground precedence. The intro's caret, when drawn, has precedence over
discovery within the cinematic group. `SceneFirst` puts this group ahead of Samus and her
projectiles in sprite priority. `SamusFirst` reverses the groups. `Hidden` omits the
encounter, Samus and her projectiles, and the intro can still draw its caret. Each placed
room picture subtracts the room's whole-pixel scroll from its rounded anchor. E1 applies
clipping and the picture's own tile priorities.

Each cinematic drawing supplies one `render::sprite::SpriteDrawRequest` with its
imported figure in content order. The intro supplies the imported caret figure and
samples its picture and anchor from the same finished `scenes::intro::IntroReport`.
A blank caret sample supplies no request. Subtract
the whole-pixel picture view from each cinematic anchor once. A visible encounter reads
the view after room motion. When the room stops, the intro uses its carried picture view.

The cinematic rows use `SceneObjects`, `Parks`, `Capped`, zero art base and the drawing's
replacement colour row. Their origin window includes rows −128 through 382 and accepts
any column. A parked piece uses one place in the frame's budget. Size, picture, priority
and flips come from the imported piece. The first listed drawing in each cohort has the
lower rank. The caret uses sprite colour row 6 and goes first within `SceneObjects`.
On a `SamusFirst` cut the room still precedes the caret. Samus and her
projectiles give their own requests in `Samus` and `SamusShots`.

| Publication | Requests and application |
| --- | --- |
| Unfinished | No new sprite frame. Retain the last published picture. |
| Finished, visible | Use the resulting order on this cut. Compose the encounter, any caret, and both room layers once against one budget. |
| Finished, hidden | Omit the encounter and room layers. Publish the caret alone when shown. A finished frame with no requests clears the earlier sprite picture. |

The consumer replaces the placing in `production::played::discovery::Discovery::draw`
and `Discovery::draw_figure` and the concatenation in `Publication::sprites`. The
encounter supplies drawing rows and order. The intro and room picture owners supply
their own rows. They meet in the same production composer before the platform
publishes the frame. The platform receives a new frame on a finished publication
and retains the published picture across a cut with no new frame. Prepared and
published output have separate proof boundaries.

The indexed discovery/egg-to-page-three case must call that production composer.
Its invented room piece witnesses both relative orders, and its existing observations
cover the visible encounter pieces and their absence at hide. A planted swap of the
visible order rows must fail that comparison. Constructed vectors cover the cinematic
origin window, parking and a mixed-owner budget. The native production-report witness
samples the real caret and compares its prepared sprite entries and cohort precedence,
using an invented room request. It checks that an interrupted cut emits no new report
and a finished hidden cut can carry the caret alone. Real Samus and projectile requests,
a live picture-view provider, tile and palette installation, and physical sprite
publication remain separate work.

[Recorded and constructed vectors](../../scenarios/vectors/screens-discovery.toml)

## Source references

- [src/discovery/baby.rs](../../crates/clean/scenes/src/discovery/baby.rs)
  - `BabyEmerges` (module, `emerge`, `hover`, `rise`)
  - `BabyFollows` (`BabyCall::Cries`, module, `follow`)
  - `SlimeFalls` (`BabyCall::Sheds`, module, `rise`)
- [src/discovery/egg.rs](../../crates/clean/scenes/src/discovery/egg.rs)
  - `EggHatches` (module, `advance`, `picture`)
  - `PageThreeApproaches` (module, `advance`, `picture`)
- [src/discovery/encounter.rs](../../crates/clean/scenes/src/discovery/encounter.rs)
  - `EggHatches` (`Encounter::place`)
  - `PageThreeApproaches` (`hide`)
- [src/discovery/pulse.rs](../../crates/clean/scenes/src/discovery/pulse.rs)
  - `BabyPulses` (module, `advanced`, `age`, `at_age`, `picture`)
- [src/discovery/rules.rs](../../crates/clean/scenes/src/discovery/rules.rs)
  - `BabyEmerges` (`Rules::hover_frames`, `Rules::rise`, `Rules::rise_height`)
  - `BabyFollows` (`Rules::first_cry`, `Rules::follow`, `Rules::follow_height`, `Rules::last_cry`)
  - `EggHatches` (`Rules::approach_x`)
  - `ShellScatters` (`Rules::floor_y`)
  - `SlimeFalls` (`Rules::floor_y`, `Rules::shed_y`)
- [src/discovery/scene.rs](../../crates/clean/scenes/src/discovery/scene.rs)
  - `BabyEmerges` (`ShellPictures`)
  - `EggHatches` (`PictureShow`, `ShellPictures`)
  - `PageThreeApproaches` (`ShellPictures`)
  - `ShellScatters` (`FragmentContent`, `ShellPictures`)
  - `SlimeFalls` (`DropletContent`)
- [src/discovery/shell.rs](../../crates/clean/scenes/src/discovery/shell.rs)
  - `ShellScatters` (module, `flown`, `fly`, `scatter`)
- [src/discovery/slime.rs](../../crates/clean/scenes/src/discovery/slime.rs)
  - `SlimeFalls` (module, `fall`, `flown`, `shed`)
- [src/discovery/state.rs](../../crates/clean/scenes/src/discovery/state.rs)
  - `BabyEmerges` (`BabyMotion`)
  - `BabyFollows` (`BabyMotion`)
  - `BabyPulses` (`Pulse`)
  - `EggHatches` (`Egg`)
  - `ShellScatters` (`FlyingFragment`)
  - `SlimeFalls` (`DropletStage`, `Slime`, `SlimeDroplet`)
