# Ceres Ridley and the escape

Mechanisms: types::bounded, render::palette, types::quake, render::budget, types::program,
  render::sprite, render::colour_effects

Mechanism spec: its music requests are rows of the
[music request](../audio/audio-music-request.md#the-senders-rows): `sound::MusicRequest`.
Room loader: [the room loader](../world/world-room-loader.md)'s `RoomLoadPlacesActors` row: the
family's
placing answers the loader's population (`actors`), whose giving is the old room's actors'
leaving, and its reply's colours are the loader's to lay.

What the player sees the doors of the Ceres station do: a closed door that slides open as Samus
comes near and shuts behind her once she has gone, the hiss it makes as it opens, the door in the
shaft that becomes a wall once Ridley has fled, and the station shaking during the escape, which the
doors start; and, as a new game begins, the elevator's pad lowering her down the shaft and
letting her go, the shaft's beacon pulsing and its platform turning; and, as she enters Ridley's
room, its door slamming shut behind her and staying locked until Ridley is beaten, the two
walls his getaway puts up, and Ridley waiting in the dark with the baby, which now and then
cries and glows.
Vectors:
[`scenarios/vectors/boss-ceres-ridley.toml`](../../../scenarios/vectors/boss-ceres-ridley.toml).

Mechanism spec: the shaft vent and Ridley's picture use
[the sprite draw list](../game/sprite-draw-list.md) in `render::sprite`.

Mechanism spec: station actor placement and turns are rows of
[actor slots](../enemy/actor-slots.md).
The door, the roar, the baby and the tail give ordered `sound::EffectOffer` values.
Their [cue and occasion rows](../audio/audio-sender.md#the-senders-rows) use Sound's
[EffectRows](../audio/audio-sender.md#effectrows).

**Evidence limit.** Ridley's body contact and reactions to shots remain open.
Recorded warnings use English. Constructed examples cover the Japanese subtitle delay.

## Header

**Scope.** The Ceres doors and the shaking they start during the escape (§1 to §6),
the elevator pad, beacon and platform as Samus arrives (§7 to §9), and the door, walls
and waiting Ridley in his room (§10 to §12). From [Ridley's waking](#13-part-4a-ceres-ridley-wakes)
the fight and getaway lead into the warning, steam and tilting shaft. The
[station's actors](#22-part-6-the-stations-actors-together) share a turn order and
one hit per frame. [Ridley's picture](#23-part-7-ridleys-picture-piece-by-piece)
sets the order and colours of his parts.

**The Ceres door program.** The `actors::door` family plays the room's imported door rows on
[`types::program`](../world/world-blocks.md#thescriptsrun). Its placement variants enter that same
family. It reads `actors::population::inputs::Inputs` for Samus's position and the turn's
stage, boss outcome, random number and shake time. Its turn gives the opening offer
and `actors::population::stage::ShakeStart` to the station. The held
presentation supplies drawing and the contact exchange below. `actors::population` owns
placement and turn order.
[Door passage](../world/world-doors.md) owns the trip between rooms and names the turns it offers.
[ShaftDoorSeals](../world/world-shaft-entry.md#shaftdoorseals) owns the room's block changes.
The shaft's overlay has its own turns (§18).

**Figure inputs and outputs.** The `actors` vent and Ridley modules read
imported `render::sprite::SpriteFigure` values, with `types::ContactBoxOffsets`
for the figures' local geometry. The door reads its species' `types::Radius`.
It offers movement a `types::Hitbox` when it blocks and offers
`collision::DoorContact` to the [power-beam contact owner](../enemy/contact.md). The vent
offers a placed `collision::ContactEdges` to `EdgesTouch`. The shaft and fight picture
give `render::sprite::SpriteDrawRequest` to the draw list, with one ordered request
for each independently placed part. Their terms for a part's origin and opportunity
are set here. The receiving draw list owns clipping and the cursor.

**Ridley's roar and takeoff picture.** `actors::bosses::ridley` reads the imported Ceres
roar and takeoff programs from its `actors::bosses::ridley::waking::RidleyContent`.
Both use [`types::program`](../world/world-blocks.md#thescriptsrun). The existing
`RidleyPhase` and flight turns supply the opportunities in `ReadyToRoar`, `Roars`
and `TakesOff`. The picture gives the actor's drawing its
`actors::bosses::ridley::roar::RidleyLook`. The boss turn carries the roar's offer.
Takeoff's movements use the boss's
existing position, speed and phase. The boss, the baby, the tail, the
wings and the ribs keep their existing turns. The room's drawing and sound
service retain their own rules.

**The baby Ridley holds.** `actors::bosses::ridley::baby` reads its imported picture
program from `actors::bosses::ridley::waking::RidleyContent`. It plays the shows with
[`types::program`](../world/world-blocks.md#thescriptsrun) and uses the boss turn's supplied random
number. The held show gives Ridley's picture a `BabyLook`, and `BabyHeld` supplies its
position. The program's entrance signals give the boss turn its cry offer and
`RidleyRun::colours` its `BabyColours`. `ColourRun` gives the colour selection to the
existing `Baby` owner (§23.1, `ColoursWhere`). The boss supplies the
existing opportunities. [GetawayPicture](#getawaypicture) and the sound service use their own rules.

**The vents' puff programs.** `actors::vent` runs the imported puff shows and
the hidden rest in [`types::program`](../world/world-blocks.md#thescriptsrun). The facing
selects the program for both a room vent and a wall-mounted vent. The actor
keeps its one placement draw, first wait, room anchor and view check. A mounted
vent also keeps its `ActorClock`, `VentDrawOffset` and the existing
`MountedVentParticipation` receipt. The incoming `render::sprite::SpriteFigure`
supplies `collision::ContactEdges` through `PuffReach`. The resulting figure
supplies the existing draw request. `PuffTouches` gives `types::Hit` through
`VentTurn`.
The station's actor work still owns turns and replacement.

**The elevator pad's picture.** The elevator pad is owned by `actors::shaft::pad`.
Its supplied picture rows use
[`types::program::clip::Clip`](../world/world-blocks.md#thescriptsrun).
The [arrival](../screens/screens-arrival.md) places the pad and floor cover. The arrival's
fade-in and later room work supply the existing projectile opportunities. `PadCoverStep`
reports the
`types::Fixed` height and the `PadFigure` at its resulting position. Pad presence
gives `play::PadHold` for the player's next opportunity. The same actor keeps
placement, its independent wait, carry and release. The floor cover keeps its own
test after the pad's work. The later shaft rotation and elevator lock remain in §19.

**The shaft overlay's picture.** The station's head actor, `actors::shaft::overlay`,
reads its supplied figure and hold through
[`types::program::clip::Clip`](../world/world-blocks.md#thescriptsrun). Its existing actor
turn supplies the opportunity. The held show supplies the figure identity and
the overlay supplies its anchor for the existing shaft draw. The overlay's
phase controls when the show retires and gives lights, bursts and rotation
their existing intents. The separate door actor owns its contact and blocking
through [ShaftWall](#shaftwall) and the door's other rows.

**What the third piece reads and leaves.** Its door and walls read what a door reads (§1.3) and
whether Ridley is beaten (progress, P1). Ridley reads whether a door's passage is under way
(world-doors) and the random number. It hands the HUD (interface-hud) that a boss is
encountered, Ridley in Ceres, as he is placed; the rule that turns the mini-map off for it,
`BossBlanksTheMap`, is the HUD's own. It gives audio (U1) the music's stop, the boss turn the
baby's cry,
the screen's shaking (R3) the stop of any shake and progress (P1) the stage. Ridley's fight,
his drawing once he wakes and the getaway that places the walls are later pieces (§5).

**What the second piece reads and leaves.** It reads her position from samus-movement (§7.3),
the moment the arrival places the pad, which frames the pad and the cover run and which the
shaft's overlay runs (the enemy framework, C1; the caller steps each piece on those frames,
§7.3), the count of finished frames (the coordinator of time, T1), how far a door's fade has
got (the door passage, world-doors) and the station's stage. It hands samus-movement her height
while the pad carries her and whether she is held (§7.4); her pose as she arrives, what her frame does while
she is held, and the arrival itself are not this domain's (§5).

**What it reads from samus-movement:** her position, in whole pixels, as it was at the end of the
last frame (§1.3). Nothing else of her.

**What it reads from progress (P1) and the escape:** the station's stage (`Stage`, §1.3): calm,
Ridley's getaway, or the escape.

**What it reads from the random numbers:** the frame's random number as the doors read it (§1.3).

**What it reads from the screen's shaking (the room's effects, R3):** how many frames the shake
has left when the door runs (§1.3).

**What the enemy framework (C1) must supply.** A door is one of the room's enemies, and four
things it needs belong to every enemy, so they are the framework's, not this spec's:
1. **Running.** Each frame the enemies run, every eligible door takes one turn, and the framework
   counts
   the run on the enemy's own frame count. The order of the Ceres actors' turns, the doors'
   among them, is this domain's (§22, `ActorsTakeTurns`). The reference door policy
   [admits processing outside the view](#doorparticipation). When the enemies are held,
   including room loading and part of a door's passage, a door holds its state (`Waiting`).
2. **Drawing.** While a door is shown, the framework draws its figure (§1.4) at its position,
   relative to the camera, in the doors' palette (`TheDoorsColours`), among the other enemies; a
   hidden door is never shown. The figures are imported content: which sprites, where, flipped how.
3. **Solid contact.** While a door blocks her motion, its box (§1) stops her as a wall does
   (samus-movement). Her motion reads the solid interaction membership selected when the frame
   began. Power shots use the separate processing membership and the door's current
   `collision::DoorContact` before that door runs. [DoorContactVisit](#doorcontactvisit)
   supplies the current door and initial protection to [contact](../enemy/contact.md).
   Touch has no response. Drawing reads the resulting door state (§4).
4. **Placing.** When a room starts, the framework places each door from the room's content: its
   kind, its facing and its position, in the state `RoomStart` names. The getaway's walls are
   the exception: Ridley's getaway places them (a later piece), in the same state.

The getaway walls never block her motion. Their placement and drawing remain
[GetawayWalls](#getawaywalls)'s. [Contact](../enemy/contact.md) names the doors admitted for power
shots.

**Not in this spec** (§6 names who supplies each): the framework's four parts above; what the
shake does to the view and how it counts down (R3); the sound queue and what happens to a request
it can't hold (audio, U1); fading the doors' colours in with the room (the door passage,
world-doors); the room's other enemies but Ridley's waiting (§12). The shaft's overlay is part 2's
(§7).

**Notation.** Positions are whole pixels, x rightward and y downward, each a 16-bit number written
in hex (`0123`). A door's position is the centre of its box. Frames are frames the door runs
(Header, the framework's first part).

---

## 1. What the player can tell

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| its kind | `DoorKind`: `Door`, `GetawayWall`, `RidleyDoor` or `ShaftDoor` (below) | whether it becomes a wall, slams shut or stands in for the room's sides | `RoomStart`, `ShaftWall`, `RidleyRoomStart`, `GetawayWalls`, `EscapeShakes`, `TheDoorsColours` |
| its facing | `Facing`: `Left` or `Right`: the way it opens, the side its figures are drawn for | which figures it shows | every entry that takes a figure |
| its position | x, y: px, 16-bit | where it is drawn and where its box is; how near she is | `SheIsNear`; output (drawing, solid contact) |
| its phase | `Phase` (below) | whether it is shown, solid, opening or closing | every entry |
| its wait | remaining hold as `types::program::Frames`, 1 to 65,535 actor runs before its next step | when it next looks for her or shows its next figure | `Waiting`, `DoorProgramRestores` |

The door's box is centred on its position and takes the whole-pixel x and y half-sizes
from its imported species. The held presentation supplies its figure and contact state
([Solid](#solid)).

**Kinds**, listed alphabetically (the order means nothing):
- `Door`: a door between two rooms.
- `GetawayWall`: one of the two walls Ridley's getaway puts up at the sides of his room, `Left`
  or `Right`: shown during the getaway only, and never in her way (`GetawayWalls`).
- `RidleyDoor`: the door of Ridley's room, facing `Right`: it slams shut behind her as the room
  starts and stays locked until Ridley is beaten. It then uses the ordinary right-facing rows
  and keeps its own kind and shake reach (`RidleyRoomStart`, `SlamShut`, `LockedIn`).
- `ShaftDoor`: the shaft's door: a left-facing door until Ridley's getaway, a wall from then on
  (`ShaftWall`).

**Phases**, listed alphabetically (the order means nothing):
- `Closed`: shown, solid, its closed figure; it looks for her each time its wait runs out.
- `Closing(n)`, `n` from 1 to 4: shown, solid, showing the n-th figure of its closing.
- `Lingering`: the door of Ridley's room just after the room starts: hidden, passable, open.
- `Locked`: the door of Ridley's room, shut while he lives: hidden, solid; Ridley draws it.
- `Open`: hidden, passable; it looks for her each time its wait runs out.
- `Opening(n)`, `n` from 1 to 4: shown, solid, showing the n-th figure of its opening.
- `Placed`: as the room placed it: shown and solid, with no figure; its first run starts it.
- `Slammed`: the door of Ridley's room the frame it is shut: shown, solid; Ridley draws it too.
- `Slamming(n)`, `n` from 1 to 4: shown, solid, showing the n-th figure of its slam.
- `Standing`: a getaway wall during the getaway: shown, passable.
- `Starting`: hidden, passable; it looks for her once, when its wait runs out, to choose its first
  phase.
- `Unseen`: a getaway wall outside the getaway: hidden, passable.
- `Wall`: the shaft's door once Ridley has fled: hidden, solid.

The admitted presentations are listed under [DoorProgramRestores](#doorprogramrestores).

**Figures**, by look and facing: `Closed`, `Ajar1`, `Ajar2`, `Ajar3` and `Open` (from closed to
open), and `Side` (a getaway wall), each facing `Left` or `Right`, so twelve figures. Which sprites each is belongs to the doors'
content. The table describes the reference show figures by presentation.

Cells: phase, look, facing

| Phase | Its figure |
| --- | --- |
| `Placed` | none |
| `Starting` | `Closed`, facing `Right`, whichever way the door faces |
| `Closed` | `Closed` |
| `Opening(1)` to `Opening(4)` | `Ajar1`, `Ajar2`, `Ajar3`, `Open` |
| `Open` | `Open` when it faces right; `Closed` when it faces left |
| `Closing(1)` to `Closing(4)` | `Open`, `Ajar3`, `Ajar2`, `Ajar1` |
| `Wall` | `Closed`, facing `Left` |
| `Lingering` | `Open` |
| `Slamming(1)` to `Slamming(4)` | `Open`, `Ajar3`, `Ajar2`, `Ajar1` |
| `Slammed`, `Locked` | `Closed` |
| `Standing`, `Unseen` | `Side` |

The figure faces the door's way unless the table says otherwise. The figure of a hidden phase
(`Lingering`, `Locked`, `Open`, `Starting`, `Unseen`, `Wall`) is never drawn by the framework, but the door holds it all the same, and it is
compared: a vector's `after` names it.

### 1.2 What it remembers: state a caller can hold

A door carries its original kind, facing and room position, and its
`types::program::Cursor`. A placed door has a cursor before its entry. A running door holds a
presentation. The presentation gives the phase, figure, visibility, contact and Ridley draw
participation. The program has one clock and uses no repeat count. The engine carries
its cursor through runs, saves and restores. A caller may start part-way through as described in
[DoorProgramRestores](#doorprogramrestores). A vector's `before` and `after` name the
presentation and hold so they can be checked without depending on the serial form of step indices.

The cursor's remaining hold is `types::program::Frames`, a positive word from 1 to 65,535
([checked range](../cleanroom/MECHANISMS.md#checked-ranges)). Reference shows have holds of 1,
2 or 5 actor runs. A hold of 1 runs out on the next run (`Waiting`).

### 1.3 What it reads (Inputs)

The station gives `actors::population::inputs::Inputs` for each turn.

| Input | Type | Read by |
| --- | --- | --- |
| where she was | `types::Pair<types::Px>`, whole pixels at the end of the last frame (samus-movement) | `SheIsNear` |
| the station's stage | `actors::population::stage::Stage` | `RoomStart`, `ShaftWall`, `EscapeShakes`, `TheDoorsColours`, `GetawayWalls` |
| the random number | `u16`, the frame's random number as it stands when the doors run | `EscapeShakes` |
| the shake's frames left | `u16`, frames as the door runs, after any earlier actor's start this frame (R3) | `EscapeShakes` |
| Ridley's outcome | `actors::bosses::ridley::outcome::RidleyOutcome` as the door runs (progress, P1) | `LockedIn` |

### 1.4 What it reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| shown | `bool`, from the held presentation | output: the framework draws its figure (Header) |
| solid | `bool`, from the held presentation | output: contact offers (`Solid`) |
| its figure | a figure (§1), or none, from the held presentation | output: drawing |
| movement contact | `Option<types::Hitbox>` (`Solid`) | samus-movement |
| power-shot contact | `collision::DoorContact` (`Solid`) | [contact](../enemy/contact.md) |
| a sound | `sound::EffectOffer` on a door turn that begins opening (`Opening`) | the station's turn receipt and Sound |
| a shake | `Option<actors::population::stage::ShakeStart>` (`EscapeShakes`) | output: the station passes it to the shared [quake](../world/world-quake.md) (R3) |
| drawn with Ridley | `bool`, from the held presentation (`DrawnWithRidley`) | output: Ridley's drawing (§12.4) |
| the doors' colours | `actors::population::stage::DoorColours` at placement (`TheDoorsColours`) | output: the target colours for the passage fade (world-doors, §22.5) |

---

## 2. A door's run

### DoorProgramRows
- kind: mechanic.
- summary: one set of door rows gives each placement its first picture, the ordinary slide
  and the special waits and releases.
- params: imported shows, their holds and the continuations named by the door entries below.
- switch: Fixed.
- A newly placed door → take its authored entry, selected by kind and facing.
  The first held show is the one named by `RoomStart`, `RidleyRoomStart` or `GetawayWalls`
  for this placement and stage. The same first-show rule applies through any instant
  choices or jumps [D-start-first-run, D-start-left-first-run, D-shaft-wall,
  R-first-run, W-first-run, W-right, DP-program-admission].
- A running door → give its `types::program::Cursor` one turn of
  [TheScriptsRun](../world/world-blocks.md#thescriptsrun). `Waiting` governs the point at which a
  row resumes. The ordinary continuations are `Polling`, `Opening` and `Closing`.
  The special continuations are `ShaftWall`, `SlamShut`, `LockedIn` and `GetawayWalls`.
  Their choices read the current actor input. A choice and the start of its selected
  show occur within the same run [DP-ordinary-carry, DP-ridley-carry, DP-shaft-left-carry,
  DP-shaft-barrier-carry, DP-side-wall-carry].
- Admit the authored program before placing actors. From every placement entry and from
  the end of every show admitted by `DoorProgramRestores`, each possible combination of
  stage, proximity and Ridley's outcome on one turn must lead to a held show that the
  actor's kind and facing admit, with the phase and opening cue count given by
  `Opening` and the other named continuations. All choices on the turn read the same
  inputs. An instant route that goes outside the program, cycles without reaching
  a show, reaches an incompatible show or gives a different cue count → refuse
  the content [DP-opening-offer-admission]. The shaft's ordinary left circuit and
  Ridley's ordinary right circuit after lock release follow `DoorProgramRestores`
  [DP-program-admission, DP-ordinary-carry, DP-shaft-left-carry, DP-shaft-barrier-carry,
  DP-ridley-carry, DP-side-wall-carry].
- A show begins → start with its supplied hold and apply its override when supplied.
  `Starting`, `Closed` and `Open` use the poll override from `Polling`. `Opening(n)`
  and `Closing(n)` use the shared slide override from `Opening` and `Closing`.
  `Slamming(n)` uses the slam override from `SlamShut`. All other authored shows use their own
  fixed holds. A show with a
  different hold role for its phase → refuse the content, even if its supplied length
  matches the reference length. A saved remaining hold follows `DoorProgramRestores`
  [DP-hold-role-admission, DP-ordinary-carry, DP-ridley-carry, DP-side-wall-long-hold,
  DP-authored-show, R-slam-adjusted, R-released-poll].
- A show → use its supplied figure, visibility and contact. Its Ridley draw participation
  must agree with `DrawnWithRidley` for its kind and phase. The reference presentations are
  in §1 and §11. A held show keeps all of those observations
  [DP-ordinary-carry, DP-ridley-carry, DP-side-wall-long-hold, DP-authored-show,
  DP-program-admission, DP-borrowed-art].
- The opening cue is a signal on the ordinary branch defined by `Opening`. A lock release
  uses the ordinary right-facing closed show as specified by `LockedIn`. The starting show
  for a door placed in Ridley's room is the lingering show [DP-ridley-carry, R-first-run].
- checked: oracle (the Ceres chain rows); constructed (carried programs, a changed authored
  show, and their restores).

### DoorProgramRestores
- kind: mechanic.
- summary: when play resumes the door continues from its saved presentation and remaining hold.
- params: none.
- switch: Fixed.
- A cursor before the matching placement entry or on a show admitted for its kind and facing,
  with an exact positive hold → carry the named presentation. Accept the full positive word,
  including holds longer than the authored row. On a paused opportunity the saved state stays
  as it was. A running hold keeps the presentation through its countdown, then follows its usual
  next row [DP-ordinary-carry, DP-ridley-carry, DP-side-wall-long-hold, DP-long-hold,
  DP-placed-long-hold].
- An ordinary door admits its own facing's ordinary shows. A shaft door admits the ordinary left
  shows and its barrier. Ridley's door admits `Lingering`, the slam and lock shows, and the
  right-facing `Closed`, `Opening`, `Open` and `Closing` shows. Each getaway wall admits its
  own two side presentations. Each kind admits its matching placed entry
  [DP-shaft-left-carry, DP-shaft-barrier-carry, DP-ridley-carry,
  DP-side-wall-carry, DP-invalid-restore].
- A cursor on an instant signal, choice or jump, at a before-position other than its designated
  entry, outside the program, or on a position assigned to another variant → reject it. A cursor
  carrying a repeat count also fails. A hold
  outside the positive word range fails before a cursor can be constructed [DP-invalid-restore].
- checked: constructed (the placed, held, released and rejected restores).

### Waiting
- kind: mechanic.
- summary: a door counts its wait off by one each run, and steps when it runs out.
- params: none.
- switch: Fixed.
- A run with a wait over 1 → the shared program decreases its hold by one and keeps its
  presentation. It emits no program signal and makes no proximity choice. The turn can still
  start an escape shake [D-start-wait, D-closed-wait, D-opening-wait, D-open-wait, D-shake-wait].
- A run with a wait of 1 → the door steps, by its phase's entry below, takes the figure of its new
  phase and starts its new wait [D-closed-far-stays,
  D-open-near-stays, D-shaft-wall-again]
- So a door that steps into the phase it was in, as a closed door that doesn't see her does,
  starts a whole new wait (D-closed-far-stays).
- On a frame the framework doesn't run the door, nothing of it changes (Header, Running): the
  harness's frames of the room loading and the door's passage.
- checked: oracle (the harness, every run of a door in the cached rows); constructed (every vector).

### SheIsNear
- kind: mechanic.
- summary: a door sees her when she was within a set distance of its position on both axes at the
  end of the last frame.
- params: the reach, `r` = 48 px.
- switch: **Parameter**, the reach (params).
- On each axis, the gap is the difference of the two 16-bit positions, `(door − her) mod 2^16`,
  taken as its negation `mod 2^16` when its bit 15 is set.
- Both gaps under `r` → she is near [D-closed-near-opens, D-closed-left-of, D-closed-edge-y,
  D-wrap-near, D-start-near-opens, D-reach-adjusted, D-reach-adjusted-both]
- Either gap `r` or more → she is not near [D-closed-edge-x, D-closed-far-y, D-wrap-far,
  D-start-far-closes]
- So a gap of `8000` is not near: its negation is itself (D-wrap-far); and her position left of
  the room (`FFF0`) is 24 px from a door at `0008` (D-wrap-near).
- So her position is the one before she moves this frame: the door that sees her at 47 px opens
  even if this frame's move takes her 50 px away (§4).
- checked: oracle (every look in the cached rows); constructed (the edges, wrapping, the adjusted
  reach).

### RoomStart
- kind: mechanic.
- summary: a door placed by a room's start is shown and solid with no figure for its first frame,
  then hidden and passable until it chooses, two frames later, to stand open or closed.
- params: the poll, `Polling`'s.
- switch: Fixed.
- The room places it → `Placed`, wait 1 [D-placed-calm, D-placed-escape]
- `Placed` steps, a `Door`, or a `ShaftDoor` with the stage `Calm` → `Starting`, its wait the poll
  [D-start-first-run, D-start-left-first-run, D-shaft-before-getaway, D-poll-adjusted-start]
- `Placed` steps, a `ShaftDoor` with the stage `Escape` or `Getaway` → `Wall` (`ShaftWall`)
  [D-shaft-wall, D-shaft-wall-getaway]
- `Starting` steps, she is near → `Open`, its wait the poll, no sound [D-start-near-opens,
  D-start-left-near, D-poll-adjusted-started]
- `Starting` steps, she isn't near → `Closed`, its wait the poll [D-start-far-closes]
- So a door she comes through, near it as the room starts, is open already when she can see it,
  and makes no sound; the far door is closed (D-start-near-opens, D-start-far-closes).
- checked: oracle (every room start in the cached rows); constructed.

### Polling
- kind: mechanic.
- summary: a door that is closed or open looks for her every few frames.
- params: the poll, `p` = 2 frames.
- switch: **Parameter**, the poll (params).
- `Closed` steps, she isn't near → `Closed`, its wait `p` [D-closed-far-stays, D-poll-adjusted]
- `Open` steps, she is near → `Open`, its wait `p` [D-open-near-stays, D-poll-adjusted-open]
- checked: oracle (every poll in the cached rows); constructed (the adjusted poll).

### Opening
- kind: mechanic.
- summary: a closed door that sees her hisses and slides open over four figures, staying solid
  until it is open; then it is hidden and she can pass.
- params: the hold, `h` = 5 frames for each figure.
- switch: **Parameter**, the hold (params).
- `Closed` steps, she is near → `Opening(1)`, its wait `h`, and exactly one `Door`
  offer on the `Usual` occasion from this door. Every other Ceres door continuation gives
  zero opening offers [D-closed-near-opens, D-closed-left-of, D-closed-edge-y, D-wrap-near,
  D-hold-adjusted-opening, DP-opening-offer-admission, S-two-doors-open].
  The station's per-door turn receipt records the offer. Sound resolves its usual
  allowance of six.
- `Opening(n)` steps, `n` under 4 → `Opening(n + 1)`, its wait `h`, whether she is near or not
  [D-opening-step, D-opening-ignores-samus, D-hold-adjusted-opening-step]
- `Opening(4)` steps → `Open`, its wait the poll [D-opening-last, D-opening-last-left,
  D-poll-adjusted-opened]
- So the door takes `4 × h` frames, 20, from the hiss to being passable, solid and shown all that
  while, then is hidden: the open door is the room's own picture behind it.
- checked: oracle (the nine openings in the cached rows); constructed.

### Closing
- kind: mechanic.
- summary: an open door that no longer sees her shows itself again and slides shut over four
  figures, without a sound and without looking for her until it is closed.
- params: the hold, `h` = 5 frames for each figure.
- switch: **Parameter**, the hold (params).
- `Open` steps, she isn't near → `Closing(1)`, its wait `h`, no sound [D-open-far-closes,
  D-hold-adjusted-closing]
- `Closing(n)` steps, `n` under 4 → `Closing(n + 1)`, its wait `h`, whether she is near or not
  [D-closing-step, D-closing-ignores-samus, D-hold-adjusted-closing-step]
- `Closing(4)` steps → `Closed`, its wait the poll [D-closing-last, D-poll-adjusted-closed]
- So a door she turns back to while it closes finishes closing, then opens again at its next look
  (D-closing-ignores-samus, then D-closed-near-opens).
- checked: oracle (the closings in the cached rows); constructed.

### ShaftWall
- kind: mechanic.
- summary: once Ridley has fled, the shaft's door is an unseen wall.
- params: none.
- switch: Fixed.
- `Wall` steps → `Wall`, wait 1, whether she is near or not [D-shaft-wall, D-shaft-wall-again]
- So a shaft door that started before the getaway goes on as a left-facing door: only the
  room's start turns it into the wall (`RoomStart`, D-shaft-before-getaway).
- checked: oracle (the shaft's wall in the escape's last two rows, recorded cases R15 and R16);
  constructed.

### Solid
- kind: mechanic.
- summary: a door blocks in the phases that show it, and as the wall; hidden doors that are open
  or starting let her through.
- params: the species' `types::Radius` in whole pixels, 8 across and 32 down for the reference door.
- switch: Fixed.
- Phase `Closed`, `Opening(n)`, `Closing(n)`, `Placed` or `Wall` → solid for the reference
  presentation [D-closed-far-stays, D-opening-step, D-closing-step,
  D-start-first-run, D-shaft-wall]
- Phase `Slamming(n)`, `Slammed` or `Locked` → solid [R-slam-start, R-slam-last, R-locked]
- A solid presentation of an ordinary, shaft or Ridley door → give movement a
  `types::Hitbox` centred on the door with its species' half-sizes. The reference
  box extends from −8 to 8 px across and −32 to 32 px down. A getaway wall supplies
  no movement box [D-species-contact, DP-contact-placed, DP-contact-barrier].
- For an ordinary or shaft door, a solid presentation with a figure, including the hidden
  barrier, → give `collision::DoorContact::Box` using the species box. A solid `Placed`
  ordinary or shaft door → give `WithoutFigure` [DP-contact-placed, DP-contact-barrier].
- Phase `Open`, `Starting`, `Lingering`, `Standing` or `Unseen` → give movement no box.
  An ordinary or shaft door with a passable presentation → give `collision::DoorContact::Passable`
  [D-open-near-stays, D-start-wait, R-first-run, W-first-run, W-hides, DP-contact-placed].
- Her touch while it is solid does nothing to her or to it (Header, Solid contact; original
  only).
- checked: oracle (whether it is solid, every frame of the cached rows); original only (her touch); shot selection and consumption are checked by
  [contact](../enemy/contact.md); constructed (D-species-contact, DP-contact-placed,
  DP-contact-barrier).

### Shown
- kind: mechanic.
- summary: the held presentation supplies the figure and whether it is shown.
- params: none.
- switch: Fixed.
- Phase `Closed`, `Opening(n)`, `Closing(n)` or `Placed` → shown: its figure is drawn (Header,
  Drawing; `Placed` has none, so nothing is drawn) [D-closed-far-stays, D-opening-step,
  D-closing-step, D-start-first-run]
- Phase `Slamming(n)`, `Slammed` or `Standing` → shown [R-slam-start, R-slam-last,
  W-first-run]
- Phase `Open`, `Starting` or `Wall` → hidden: nothing is drawn [D-open-near-stays, D-start-wait,
  D-shaft-wall]
- Phase `Lingering`, `Locked` or `Unseen` → hidden [R-first-run, R-locked, W-hides]
- checked: oracle (whether it is shown, and its figure, every frame of the cached rows).

## 3. The station

### EscapeShakes
- kind: mechanic.
- summary: during the escape, each door keeps the station shaking: whenever the screen is still,
  a door's run starts a small shake, and now and then a strong one.
- params: the chance of a strong shake, `c` = 128 in 4,096; the small shake, 1 px for 2 frames;
  the strong shake, 3 px for 4 frames.
- switch: **Parameter**, the chance and the two shakes (params).
- Every run of a door, whether it steps or not, with the stage `Escape`, and the shake's frames
  left 0, and the random number's low 12 bits, `random mod 4096`, under `c` → a strong shake
  [D-shake-strong, D-shake-high-bits, D-shake-adjusted]
- The same, with `random mod 4096` `c` or more → a small shake [D-shake-small, D-shake-small-bit8,
  D-shake-wait, D-shake-adjusted-small, D-shake-adjusted-small-pixels]
- The shake's frames left over 0, or the stage `Calm` or `Getaway` → no shake [D-shake-busy,
  D-shake-calm, D-shake-getaway]
- A shake a `RidleyDoor` starts, in any phase, is `Back`; any other door's is `Whole`
  [R-released, R-shake-strong-back, D-shake-strong]
- A `GetawayWall` never starts a shake [W-hides]
- So with two doors in a room, the first to run starts the shake and the second, which reads the
  frames left after it, doesn't (§4).
- checked: oracle (the 860 frames the doors ran in the escape in the cached rows); constructed.

### TheDoorsColours
- kind: mechanic.
- summary: when a room with doors starts, the doors' owner takes the doors' colours, another
  set during the escape.
- params: none (the two colour sets are the doors' content).
- switch: Fixed.
- A door placed, the stage `Calm` → the doors' colours are the `Calm` set, over `Doors`
  [D-placed-calm, W-placed]
- A door placed, the stage `Escape` or `Getaway` → they are the `Escape` set, over `Doors`
  [D-placed-escape, D-placed-getaway, W-placed-getaway, R-placed-escape]
- A `RidleyDoor` placed, the stage `Calm` → the `Calm` set, over `HisDoor`: while Ridley is
  in the room his colours hold the doors' [R-placed-calm]
- So the doors' fade goal names its owner, never a place among the screen's colours: `render`
  lays the set where that owner's set shows it (MECHANISMS' `render::palette` row).
- checked: oracle (two harness cases, H1 and H2, whose colours are the game's content);
  constructed (which set).

## 4. Order that matters

- The doors run before she moves: the position they read is hers at the end of the last frame
  (`SheIsNear`).
- Her motion uses the solid interaction membership selected when the frame began: a door
  opening this frame still blocks her movement, and a door starting to close is not yet in that
  membership. Shots instead meet each processing door with its current contact state before
  that door runs; earlier actors' changes remain visible. Drawing reads the resulting door state
  (`Solid`, `Shown`, [contact](../enemy/contact.md)).
- The doors take their turns in the room's order (§22). A shake one starts is visible to the
  next actor. The opening show, cue and quake can be given on the same turn
  (`EscapeShakes`, DP-ridley-carry).
- The opening sound is asked for in the run that takes `Opening(1)`'s figure.
- Part 2: the pad and the cover run after her own frame (§7.3). So on the pad's last run she is
  let go after her frame, and her own motion first runs the next frame; the view and the HUD
  that frame see the height the pad left her at.
- Part 2: the pad runs before the cover, so on the frame the pad sets her on the floor the cover
  sees her there and is gone the same frame (`CoverHides`).
- Part 3: in his room Ridley is the first of the enemies, so the door and the walls run after
  him: the stage and whether he is beaten are as his run that frame leaves them. On the frame the
  escape starts the door is let go and the walls hide (R-released, W-hides).
- Part 6 (§22) states the order of all the station's actors together: whose shake is under
  way, which number the doors read, which touch hurts her, when the walls join and when the
  actors leave.

## 5. Out of scope, and who supplies it

- **The enemy framework (C1):** counting each door's runs; drawing its figure; her shots; the
  door's content at the room's start (Header). The order of the Ceres actors' turns, the frame's
  one hit, the boxes that block her and the actors leaving and arriving are §22's.
  - When C1 specifies actor scheduling, the five §22 entries that follow the framework's
    schedule of the enemies move to C1: `ActorsTakeTurns` (an actor placed this frame takes no
    turn), `FirstTouchWins`, `SolidAsTheFrameBegan`, `ActorsLeave` and `ActorsArrive`.
- **The screen's shaking (R3):** moving the view and the enemies with each shake, and counting its
  frames down.
- **Audio (U1):** the sound queue and its limit.
- **The door passage (world-doors):** fading the doors' colours in with the room; its fade's
  steps, which the beacon reads (§7.3); which of a passage's frames run the enemies, and so the
  shaft's overlay (`WhatRuns`).
- **The random numbers:** the number and when it steps.
- **Progress and the escape (P1, B8's later pieces):** the station's stage.
- **Later pieces of B8:** Ceres Ridley from his waking on (§12): his fading in, his fight, his
  getaway, which places the getaway's walls and sets the stage, and his drawing of the door and
  the baby then; the shaft's rumble and its beacon during the escape.
- **Progress (P1):** whether Ridley is beaten.
- **The HUD (interface-hud):** what a boss encountered does to the mini-map (`BossBlanksTheMap`).
- **The arrival (the new game, P2, and Samus's arrival, F4):** starting the game in the shaft,
  setting her where she stands and her pose facing the screen, the room's music; the moment it
  places the pad (§7.3). Before that the room is loaded (R2); after it the screen's brightness
  comes up, a step every two frames, with no colour changed: that is not a door's fade, and the
  beacon steps through it (§7.3).
- **Her frame while she is held (samus-movement, samus-appearance):** while the pad holds her
  (§7.4), nothing of her moves or changes but what the pad does to her height; the mini-map
  still follows her (the HUD, H2).
- **Drawing the pad and the cover (C1, AF3):** their figures at their positions, relative to the
  camera; which sprites each figure is (content).
- **The shaft's overlay (C1, AF3):** the room places it among the shaft's actors and gives it
  its turns. Its figure and tiles are content. The overlay's own turns and when its figure
  shows in the escape are in §18. The figure has no contact.
- **The beacon's colours and the platform's two looks (content):** the eight sets of six colours
  and the two pictures are the shaft's content; this domain names which one shows. Showing a
  colour set on the screen is the renderer's; putting the platform's look on the screen is
  the line and plane effects' (E4).
- **The count of finished frames (the coordinator of time, T1):** counting the frames the game
  finishes, and which frames finish (lag). It is not the HUD's frame count (interface-hud), which
  counts mod 256 and starts again at each door (world-doors' `FinishedFrames`).

## 6. Open questions

1. Her touch on a blocking door remains original-only. The recorded ordinary power-shot contact
   is covered by [contact](../enemy/contact.md);
   other beam families remain outside that first piece.
2. `Getaway` with a door placed: no row places one in that stage (Ridley's getaway places its
   walls the frame before the getaway starts, still `Calm`). The arms that read it follow the
   original.
3. Part 2: the pad's placing is recorded once (the arrival); her height there is 0. Heights below
   the floor at placing, and a pad placed in a room other than the shaft, are no row's: the arms
   that read them follow the original's arithmetic.
4. The shaft's overlay now includes its turns in the escape (§18).
5. Part 3: no row enters Ridley's room once Ridley is beaten, or in the getaway or the escape: the
   arms for the door placed then (`RidleyRoomStart`, `TheDoorsColours`) and for Ridley placed
   once beaten (`RidleyPlaced`) follow the original.
6. Part 3: where Ridley's drawing puts the door it draws, and how the screen's shake moves it, are
   answered in Part 7 (§23, `DoorWithHim`).
7. §22.5: a Ridley entry and a `RidleyDoor` entry in one population both lay sprite row 2; the
   order between his room's colours and the door's set follows the population's order, which
   no vector here pins (Ridley's room's population order is the original's). Owner: this spec.
8. The beacon's colours (`BeaconCycles`) and the warning's glow (`WarningGlow`) still reach the
   screen by place in game, not by owner as `ColoursWhere` gives his. The station owns this
   remaining colour assignment.

---

## 7. Part 2, the shaft as she arrives: what the player can tell

A new game starts with her at the top of the shaft, on the elevator's pad, facing the screen.
For a second nothing moves but the shaft's lights. Then the pad lowers her one pixel a frame
to the shaft's floor, 72 px down, and lets her go: from the next frame she plays. Below the pad,
a cover hides the shaft's floor until she stands on it. Before the escape the beacon's lights
pulse through a cycle of colours and the platform below turns.

**Notation.** Part 2 writes its positions, heights and counts in decimal; y is downward, so
the floor at 72 px is below her start at 0.

**Running.** Part 2 is two pieces, and the caller steps each on its own schedule (§7.3).
- **The pad and the cover** (§8) hold state. They run once on each frame of play, and on each
  frame of the room's fade-in, the pad first; running them is the enemy framework's projectile
  runner (C1, AF3). The doors' and the overlay's turns are §22's. The caller steps them on
  the frame the arrival places them and on each frame they run. On a frame they don't run it
  doesn't step them, and nothing of them changes. The fade-in starts on the frame after the
  arrival and runs them on each of its frames, so their first run is always the next frame's.
- **The beacon and the platform** (§9) remember nothing. They are the shaft's overlay's: one of
  the shaft's enemies, neither a door nor a wall, which the shaft's content alone places. The
  overlay takes its turn on each frame the enemies run, at the head of the shaft's actors
  (§22); during a door's passage those are only the passage's frames of work that run the
  enemies (world-doors, `WhatRuns`), every third frame in the recorded passages. The caller
  steps them on each frame the overlay runs. On a frame it doesn't run, and in every other
  room, the caller doesn't step them: no beacon step and no platform look, and the screen keeps
  what it shows.

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| the pad | present or gone | whether she is held and the pad is drawn | every entry of §8 |
| the pad's wait | frames, 0 to the wait `w` (`PadWaits`): the runs before it starts lowering her; 0 once it has | when she starts down | `PadWaits` |
| the pad's position | x, y: px, 16-bit | where the pad is drawn | output (drawing) |
| the pad's picture | the fresh clip entry or the held show with a positive `types::program::Frames` hold. The row supplies `AlternatingLook::First` or `Second` | which figure is drawn and when it changes | `PadFlickers`, `PadPictureRestores`; output (drawing) |
| the cover | present or gone | whether the cover is drawn | `CoverHides` |
| the cover's position | x, y: px, 16-bit | where the cover is drawn | output (drawing) |
| the beacon's step | 0 to 7: the place in its cycle of eight colour sets, or none | the beacon's colours | output (the screen's colours) |
| the platform's look | `PlatformLook`: `First` or `Second`, or none (`PlatformTurns`) | which of its two pictures shows | output (the planes, E4) |

### 7.2 What it remembers: state a caller can hold

The pad carries its presence, wait, position and one picture cursor. Its look
follows from the supplied clip. The cover carries its own presence and position.
Whether she is held follows from the pad. `PadPictureRestores` states how to
resume the saved state. The beacon's step and the platform's look continue to
follow the count of finished frames on the frame they show.

### 7.3 What it reads (Inputs)

**The pad and the cover.** The caller steps them on the frame the arrival places them and on each
frame they run (§7, Running); a step reads one of these two.

| Input | Type | Read by |
| --- | --- | --- |
| the arrival places the pad | an event, with her position then: x, y, px, 16-bit (the arrival, §5) | `PadPlaced` |
| the pad's and cover's opportunity | placement, an offered actor turn, or no turn as in §7 | `PadPlaced`, `PadWaits`, `PadFlickers`, `PadCarries`, `CoverHides` |
| her height | `types::Fixed` y: whole px, 16-bit, and its fraction (1/65,536 px). Read her position's y after her own frame when the pad runs | `PadCarries`, `CoverHides` |
| the pad's pictures | the supplied loop of authored looks and positive holds in eligible pad turns | `PadFlickers`, `PadPictureRestores` |

**The beacon and the platform.** The caller steps them on each frame the shaft's overlay runs (§7,
Running); a step reads all three.

| Input | Type | Read by |
| --- | --- | --- |
| the count of finished frames | frames, 16-bit, wrapping: the frames the game has finished (a lag frame isn't one) as the last frame left it; it never starts again, at a door or anywhere, unlike the HUD's frame count (T1, §5) | `BeaconCycles`, `PlatformTurns` |
| the passage's fade | `PassageFade` (a `types` item), listed alphabetically: `Brightening(t)`, `t` 0 to 14, or `Darkening(t)`, `t` 0 to 13 (the actors don't run in its last step), as world-doors' phase stands when the overlay runs; or `None`, outside a door's fade, including the screen's brightness coming up at the arrival (§5) and a passage's frames before its fade | `FadeStepsTaken` |
| the station's stage | `Stage` (§1.3) | `BeaconCycles`, `PlatformTurns` |

### 7.4 What it reports (Outputs)

A step of the pad and the cover reports the first three; a step of the beacon and the platform,
the last two.

| Output | Type | Read by |
| --- | --- | --- |
| she is held | pad presence, read as `play::PadHold` | samus-movement and samus-appearance (§5) |
| her height | `types::Fixed` y in `PadCoverStep::samus_y`, with its fraction carried through the pad turn | samus-movement, the view and the HUD that turn |
| the pad's and the cover's figures and positions | `PadCoverStep::figures`, with the pad's optional `PadFigure` and the cover's optional position. Neither is drawn on placement. The pad's held look is available from its current row | drawing (C1) |
| the beacon's step | 0 to 7, or none (`BeaconCycles`) | output: the screen's colours take the step's colour set (the renderer); none leaves them as they are |
| the platform's look | `PlatformLook`, or none (`PlatformTurns`) | output: the planes (E4); none leaves the picture as it is |

## 8. The pad and the cover

### PadPlaced
- kind: mechanic.
- summary: the arrival puts the pad under her and the cover below it, and from then on she is
  held.
- params: the wait `w` (`PadWaits`); the pad 28 px below her; the cover 97 px down the room.
- switch: Fixed.
- The arrival places the pad, with her at `(x, y)` → the pad present, its wait `w`, its position
  `(x, (y + 28) mod 2^16)`, no look; the cover present at `(x, 97)`, with no figure until its
  first run; she is held. The pad's picture is at its fresh entry [E-placed, E-placed-low,
  E-placed-adjusted, E-placed-drawn, AP-fresh].
- Placement offers no program run. The next offered turn draws the first authored
  pad look and the cover at its position [E-first-run, E-first-drawn, AP-fresh].
- checked: oracle (the arrival, recorded case A1); constructed.

### PadWaits
- kind: mechanic.
- summary: the pad holds her still for a second before it starts to lower her.
- params: the wait, `w` = 60 frames; a rule from 0 to 32,768 frames.
- switch: **Parameter**, the wait (params).
- A run with the pad's wait over 1 → the wait drops by one; her height and the pad's position
  stay as they are. Its picture can take its turn [E-first-run, E-first-drawn,
  E-wait-counts, E-wait-two, AP-independent].
- A run with the pad's wait 1 or 0 → the wait is 0 and `PadCarries` checks her
  height on that same turn [E-wait-last, E-carry, AP-fresh, AP-independent].
- The first opportunity for lowering is the pad's `max(1, w)`th offered turn after
  placement [E-placed-adjusted, E-wait-last, AP-fresh]. An omitted turn spends
  neither the wait nor the picture hold [AP-fresh, AP-independent].
- checked: oracle (recorded cases A2 to A5); constructed (the adjusted wait).

### PadCarries
- kind: mechanic.
- summary: each run once its wait is over, the pad lowers her one pixel and is drawn 28 px below
  where she stood, until she stands on the shaft's floor; then it lets her go.
- params: the floor, `f` = 72 px.
- switch: **Parameter**, the floor (params).
- A run that lowers her, with her height `y` and `(y − f) mod 2^16` 32,768 or more → the pad's
  position becomes `(x, (y + 28) mod 2^16)`, her height `y + 1` [E-wait-last, E-carry,
  E-carry-to-floor, E-wrap-above, E-floor-adjusted-above]
- A run that lowers her, with `(y − f) mod 2^16` under 32,768 → her height becomes `f`, the pad is
  gone and she is no longer held. The release takes precedence over advancing a
  held show, including one with more than one run remaining. Her next ordinary
  player opportunity uses the released state [E-floor, E-below-floor, E-wrap-below,
  E-floor-adjusted, AP-release].
- So she reaches the floor on one run and is let go on the next: from 71 px a run sets her at
  72, and the run after leaves her there and ends the pad (E-carry-to-floor, E-floor).
- So a `y` past the floor's (lower on the screen) by less than 32,768 puts her on the floor at
  once, and one past it by 32,768 or more counts as above it and is lowered as any other
  (E-below-floor, E-wrap-below, E-wrap-above).
- The pad's x never changes.
- Every run, whatever it does to her height in whole pixels → her fraction of a pixel stays as
  it was [E-carry-fraction, E-floor-fraction, AP-independent, AP-release].
- checked: oracle (recorded cases A5 to A8, every run of the pad in the cached rows);
  constructed (the wrap, the heights past the floor, the adjusted floor).

### PadFlickers
- kind: mechanic.
- summary: the pad shows its supplied pictures in a loop while it holds her.
- params: the authored rows and their holds. The reference uses `First` for one
  offered turn, then `Second` for one, then the first row again.
- switch: Fixed.
- A present pad that survives an offered turn runs its
  [picture clip](../world/world-blocks.md#thescriptsrun) once. The first opportunity begins
  the first show at its authored hold. While a show has more than one turn left,
  spend one turn and keep its look. With one left, begin the next authored show
  at its full hold. The last show returns to the first without a blank turn
  [E-first-run, E-first-drawn, E-wait-counts, E-wait-two, E-wait-last, E-carry,
  AP-fresh, AP-independent, AP-duplicate-look].
- The held show gives `PadFigure` the authored look and the position
  `PadCarries` leaves. Carry can change the position while the figure holds.
  An omitted pad turn keeps its wait, position and current show. A drawing
  opportunity can still read that held look and position [E-carry-to-floor,
  E-wrap-above, AP-fresh, AP-independent].
- Leaving the pad absent gives no pad figure from that turn, including on
  release before the held show ends [E-floor, AP-release].
- checked: oracle (the arrival and early play, including altered hold and
  figure controls), constructed.

### PadPictureRestores
- kind: mechanic.
- summary: a saved pad continues its picture and carries her on the same eligible
  turns as before saving.
- params: the admitted clip and the separately saved wait.
- switch: Fixed.
- A present pad can carry the fresh entry with no look, or an on-show cursor
  with one through the selected show's authored hold and no repeat count.
  Keep its position and `PadWait` in `0..=32,768`, independent of the show.
  A held show supplies the authored look, including when both rows use
  the same look. A missing pad has no cursor [AP-fresh, AP-independent,
  AP-duplicate-look, AP-release, AP-invalid-restore].
- A fresh pad starts before its first show. Resume a held show from its saved
  row and remaining hold. Read the look from that row even if a different row
  displays the same look [E-first-run, E-wait-counts, AP-row-identity].
- For an active restore, refuse a cursor before a row, on a return, outside the clip, or
  with zero hold, more than the authored hold or a repeat count. Refuse a
  settled picture or a cursor in an absent pad [AP-invalid-restore].
- A saved pad released at the floor keeps that absence on later room turns.
  A saved cover on its own can still do its height test. The arrival is the
  entry that places a new assembly [E-cover-alone, E-cover-stays, AP-release].
- checked: constructed (fresh, held, same-look, reordered and refused restores).

### CoverHides
- kind: mechanic.
- summary: the cover hides the shaft's floor below the pad until she stands on the floor.
- params: the floor `f` (`PadCarries`).
- switch: Fixed.
- A run of the cover with her height `f` → the cover is gone [E-carry-to-floor, E-cover-alone,
  E-cover-adjusted, E-below-floor, E-floor-adjusted-above, AP-release, AP-cover-during-wait]
- A run of the cover with any other height → the cover stays where it is [E-carry,
  E-wait-last, E-cover-stays]
- On the ordinary descent the cover goes on the frame she reaches the floor, one frame before the
  pad (§4).
- checked: oracle (every run of the cover in the cached rows); constructed.

## 9. The beacon and the platform

The beacon, Ridley’s eye and body, and the warning heading use
[SampleShows](../world/world-palette-effects.md#sampleshows) and
[AfterTheLastSample](../world/world-palette-effects.md#afterthelastsample).
Each actor supplies its clock. The selected room version assigns the sets for their
colour owners. Each show changes the current palette and leaves the target alone.

### FadeStepsTaken
- kind: mechanic.
- summary: how many steps of a door's fade the screen has taken when the shaft's actors run.
- params: none.
- switch: Fixed.
- `Darkening(t)` → `t + 1` steps: the passage darkens the colours before the actors run
  [L-dark-first, L-dark-last, L-recorded-dark]
- `Brightening(t)` → `t` steps: the passage brightens them after the actors run, so the fade
  in's first frame of work has taken none [L-bright-first, L-bright, L-recorded-bright]
- `None` → 0 steps [L-none]
- The steps taken are what `BeaconCycles`, the overlay's turns (§18) and the warning's glow
  (`WarningGlow`) read as the fade's steps.
- checked: oracle (as `BeaconCycles`, the 14 runs of `chain-any-0001-DF45` with steps 1 to 14,
  and the fade in's first frame of work in `chain-any-0010-DF8D`); constructed.

### BeaconCycles
- kind: mechanic.
- summary: each turn of the shaft's lights chooses the beacon's colour set before
  a door's fade has taken a step.
- params: the rhythm, `r` = 8 frames a step; a rule from 1 to 65,535 frames.
- switch: **Parameter**, the rhythm (params).
- A turn of the lights with the fade's steps taken 0 → the beacon shows
  step `(count / r) mod 8` of its cycle, with `count` the count of finished frames and `/`
  dropping the remainder [B-step, B-step-next, B-step-wrap, B-getaway, B-rhythm-adjusted,
  B-arrival, B-count-not-hud, B-escape]
- The same with the fade's steps taken 1 or more → no step: the beacon's colours are left as
  the fade makes them [B-fade, B-fade-last]
- Each show writes six colours in slots 9 through 14 of the beacon’s tile set, row 2
  in the station. After a fade, read the step due at the current count.
- So the beacon moves on every `r` frames; where its content repeats a colour set, the screen
  shows no change at that step.
- checked: oracle (the recorded pre-escape turns and the first escape turn); constructed
  (the wrap, the fade and the adjusted rhythm).

### PlatformTurns
- kind: mechanic.
- summary: each turn of the lights chooses one of the platform's two alternating looks,
  two frames each.
- params: none.
- switch: Fixed.
- On a turn of the lights, `(count / 2) mod 2` 0 → the platform's look
  `First` [P-first, B-fade, B-escape]
- The same with `(count / 2) mod 2` 1 → the platform's look `Second` [P-second, B-getaway,
  B-fade-last]
- So the platform turns while a door's fade is under way too (B-fade, B-fade-last).
- checked: oracle (the recorded pre-escape turns and the first escape turn); constructed.

---

## 10. Part 3, Ridley's room as she enters: what the player can tell

She comes into Ridley's room by its door. Behind her the door stands open a moment, then
slams shut in four quick figures and locks: no longer drawn as a door of its own, but drawn by
Ridley's drawing, and still in her way. The room is dark. Ridley is at his place, but his
colours are black, so only the baby he holds can be seen; every so often it cries and glows.
Ridley waits a fixed while from the end of the door's passage, then wakes (a later piece). Once
he is beaten, as the escape starts, the door is an ordinary door again and lets her out. During
his getaway two walls stand at the room's sides.

**Running.** The door and the walls are Ceres doors (Header, Running), and in his room they
run after Ridley, at the head of his room's actors (§22). The framework runs Ridley on each frame
the enemies run, the passage's frames of work included; the caller steps him (§12) on the frame the
room places him and on each frame he runs. On a frame he doesn't run, nothing of him or the baby
changes.

Part 3's door and walls are the doors' kinds `RidleyDoor` and `GetawayWall`, with the phases
`Lingering`, `Slamming(n)`, `Slammed`, `Locked`, `Standing` and `Unseen` (§1); they read whether
Ridley is beaten (§1.3) and report whether Ridley draws the door (§1.4). Part 3 writes its
positions in hex, as part 1 does.

## 11. The door of Ridley's room and the getaway's walls

### RidleyRoomStart
- kind: mechanic.
- summary: the door of Ridley's room, placed as the room starts, stands open behind her a moment.
- params: the authored pause, 2 frames in the reference program.
- switch: Fixed.
- `Placed` steps, a `RidleyDoor` → `Lingering` with its authored hold, whatever the stage, whether
  Ridley is
  beaten and wherever she is [R-first-run, R-first-run-escape, DP-authored-show]
- So the door she has come through is hidden and lets her by for its first two runs in the
  reference program.
- checked: oracle (recorded case N2, the room start in the cached rows); constructed.

### SlamShut
- kind: mechanic.
- summary: then it slams shut over four figures, quickly and silently, near her or not.
- params: the slam's hold, `s` = 2 frames for each figure.
- switch: **Parameter**, the slam's hold (params).
- `Lingering` steps → `Slamming(1)`, its wait `s`, no sound [R-slam-start, R-slam-adjusted]
- `Slamming(n)` steps, `n` under 4 → `Slamming(n + 1)`, its wait `s`, near her or not
  [R-slam-step, R-slam-near, R-slam-adjusted-step]
- `Slamming(4)` steps → `Slammed`, wait 1 [R-slam-last, R-slam-adjusted-last]
- So the door is shut `4 × s` frames after its slam starts, 8, solid from the slam's first
  figure.
- checked: oracle (recorded cases N4 to N6, every run of the slam in the cached rows);
  constructed (the adjusted hold).

### LockedIn
- kind: mechanic.
- summary: the shut door stays locked while Ridley lives, looking every 2 frames whether he is
  beaten; then it is a closed door like any other, which opens as she comes near.
- params: the lock's look, every 2 frames; the poll `p` (`Polling`).
- switch: Fixed.
- `Slammed` steps → `Locked`, wait 2, whether Ridley is beaten or not [R-locked, R-slammed-beaten]
- `Locked` steps, Ridley not beaten → `Locked`, wait 2, wherever she is [R-locked-again,
  R-locked-near]
- `Locked` steps, Ridley beaten → `Closed`, its wait the poll [R-released, R-released-poll]
- From then on it steps by the ordinary right-facing rows and can open with the opening sound.
  The actor still has the `RidleyDoor` kind for [EscapeShakes](#escapeshakes) [R-released-opens,
  DP-ridley-carry].
- checked: oracle (recorded cases N7 to N11, every run of the lock in the cached rows);
  constructed.

### DrawnWithRidley
- kind: mechanic.
- summary: while the door of Ridley's room is shut, Ridley's drawing draws it.
- params: none.
- switch: Fixed.
- Ridley's door in `Slammed` or `Locked` → eligible for Ridley's draw. The framework
  still reads the show's own visibility and figure. In the reference presentation `Slammed`
  is visible and `Locked` is hidden [R-slam-last, R-locked, DP-borrowed-art].
- Any other door presentation → no borrowed draw [R-slam-start, R-released,
  DP-program-admission].
- On the reference slam's closing run the framework draws the newly shut door. Before
  the fight, Ridley's early picture still reads the door as it was when his own turn began.
  On the next run Ridley can draw it through `DoorWithHim` (§23)
  [R-slam-last, R-locked, RP-door-still].
- checked: oracle (every run in the cached rows); constructed (borrowed draw and incompatible
  authored participation).

### GetawayWalls
- kind: mechanic.
- summary: during Ridley's getaway two walls stand at his room's sides; they look for nobody.
- params: none.
- switch: Fixed.
- A `GetawayWall` reaches its choice on every ordinary run because its shows hold 1; the stage
  `Getaway` → `Standing`, wait 1 [W-first-run, W-right, W-standing, W-near].
- An externally restored longer hold keeps its saved presentation until that hold expires
  [DP-side-wall-long-hold].
- The same, the stage `Calm` or `Escape` → `Unseen`, wait 1 [W-calm, W-hides]
- So the walls show from their first run in the getaway until the escape starts, and are never
  in her way.
- checked: oracle (recorded cases N12 to N15, every run of the walls in the cached rows);
  constructed.

## 12. Ceres Ridley as she enters

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| his phase | `RidleyPhase`, listed alphabetically: `Awake` (his waiting is over: a later piece runs him), `Holding` (placed, the door's passage still under way), `Waiting` | when he wakes | `RidleyWaits` |
| his wait | frames, 0 to `w` − 1, while `Waiting` | when he wakes | `RidleyWaits` |
| his look | `RidleyLook`: `Rest`, facing left; none before his first run | which figure is drawn | output (drawing) |
| his position | x, y: px, 16-bit | where he is drawn and the baby held | `BabyHeld` |
| the baby's show | `New` before its first run, or a held `Fidget(i)` for `i` 0 to 7 or `Glow(j)` for `j` 0 to 11. Its remaining hold, `types::program::Frames`, counts actor runs | its look, when it cries | `BabyFidgets`, `BabyCries`, `BabyProgramRestores` |
| the baby's look | `BabyLook`: `First`, `Second` or `Third`; none while `New` | which of its figures is drawn | output (drawing) |
| the baby's position | optional whole-pixel x and y, wrapping at 16 bits | where it is drawn | output (drawing), `BabyProgramRestores` |

He is shown and passable: the framework draws his look at his position, in colours that stay
black until he wakes; she, her touch and her shots go through him, and he doesn't hurt her.

### 12.2 What he remembers: state a caller can hold

His phase, wait, look and position, and the baby's program cursor and optional position.
Its look and runs shown follow from the current show and its authored hold. A caller
can restore the state as `BabyProgramRestores` says.

### 12.3 What he reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| Ridley beaten | `bool` (§1.3), as the room places him | `RidleyPlaced` |
| a passage under way | `bool`: a door's passage is under way as he runs (world-doors' `passing`) | `RidleyWaits` |
| a baby opportunity | one existing ordinary held-baby turn supplied by Ridley, or a skipped turn | `BabyHeld`, `BabyFidgets`, `BabyCries` |
| the random number | the supplied 16-bit number, as the doors read it (§1.3) | `BabyCries` |

### 12.4 What he reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| a boss encountered | Ridley in Ceres, as he is placed | interface-hud (`BossBlanksTheMap`) |
| the music's stop | `sound::MusicRequest` `Silence`, `Usual`, from his placement; the passage delivers it at the population's opportunity (world-doors' `ArrivingMusic`) | the music request |
| the shake's stop | the screen's shake ends, as he is placed | the screen's shaking (R3) |
| the stage | `Calm`, as he is placed | progress (P1) |
| his room's colours | as he is placed, these goal colours: `Baby` and `HisDoor` take what his room's content holds for them; every colour `Doors` shows turns black, and with them `Ridley`'s, the colours he is drawn in, because the two share the set (§22.5's owners) | the passage's fade (world-doors) |
| the baby's colours | `Option<BabyColours>` in `RidleyRun::colours`. `Glow1`, `Glow2`, `Glow3` and `Rest` name the supplied colour sets, which the screen shows over `Baby` (`ColoursWhere`) | the screen's colours (the renderer) |
| the baby's cry | `sound::EffectOffer` for `CeresBabyCry` on the `Usual` occasion (`BabyCries`) | the boss turn and Sound |
| his drawing | his look at his position, the baby's look at its position, and the door of his room while it is drawn with Ridley (`DrawnWithRidley`) | his picture (§23) |

### RidleyPlaced
- kind: mechanic.
- summary: as she enters his room he is placed at his place, in the dark, the baby in his hold;
  the mini-map goes blank, the music stops and the station stops shaking.
- params: his place, x 186, y 169 (px, decimal).
- switch: Fixed.
- The room places him, Ridley not beaten → `Holding`, no look, at his place whatever the room's
  content says; the baby `New`; shown and passable; a boss encountered, the music's stop, the
  shake's stop, the stage `Calm` and the room's colours [K-placed]
- The room places him, Ridley beaten → he isn't placed, and none of those happen
  [K-placed-beaten]
- So he is placed before the door of his room, whose colours follow his (`TheDoorsColours`).
- checked: oracle (recorded case K1); constructed.

### RidleyWaits
- kind: mechanic.
- summary: once the door's passage into his room is over he waits a fixed while in the dark, then
  wakes.
- params: the wait, `w` = 512 frames; a rule from 1 to 32,768.
- switch: **Parameter**, the wait (params).
- A run, `Holding`, a passage under way → `Holding` [K-first-run, K-held-elsewhere]
- A run, `Holding`, no passage under way → `Waiting`, wait `w` − 1 [K-first-wait,
  K-wait-adjusted, K-wait-adjusted-wake]
- A run, `Waiting`, wait over 0 → wait one less [K-wait-counts, K-fidget-next]
- A run, `Waiting`, wait 0 → `Awake`: from this run on a later piece runs him [K-wake]
- Every run → his look `Rest` [K-first-run]
- So he wakes on the `w + 1`-th frame he runs after the passage, 512 frames after the first.
- checked: oracle (recorded cases K2 to K5, every run of him in the cached rows until he
  wakes); constructed (the adjusted wait).

### BabyHeld
- kind: mechanic.
- summary: the baby stays in his hold.
- params: the hold, 16 px left of him and 22 px down.
- switch: Fixed.
- An offered baby turn, including one that only counts the current show → its position is
  `((x − 16) mod 2^16, (y + 22) mod 2^16)`, where `(x, y)` is his whole-pixel position
  at that opportunity. During flight this is after his move and before the takeoff
  picture's hop (§15) [K-first-run, K-held-elsewhere, L-hop-first, L-hop-second, BP-placement].
- A skipped turn → the held position and show stay as they were, with no cry or colour
  selection. A passage can still offer an ordinary baby turn as in `K-first-run`. A pause
  supplies no turn. The last coast still offers a baby turn. The getaway picture that follows it
  stops
  the ordinary baby turns [K-first-run, BP-placement, BP-opportunity, BP-cry-arrival].
- checked: oracle (the entry and the two fight routes with interrupted turns, hops and
  the handoff to the getaway); constructed.

### BabyFidgets
- kind: mechanic.
- summary: the baby fidgets through the supplied shows.
- params: the imported fidget looks and holds. The reference content has eight shows,
  `Fidget(0)` to `Fidget(7)`, with ten actor runs each and looks `First`, `Second`,
  `Third`, `Second` twice over.
- switch: Fixed.
- With a baby opportunity, replay the held baby's family of
  [TheScriptsRun](../world/world-blocks.md#thescriptsrun). The first turn shows `Fidget(0)` with
  its full hold and no colour selection or cry. Each later offered turn with a hold
  above one spends one run of that hold and gives no entrance signal, for both fidget
  and glow shows [K-first-run, K-first-wait, K-wait-counts, K-glow-counts, BP-placement].
- From a completed `Fidget(i)` with `i` under 7 → show the next fidget at its full hold
  with its authored look and no entrance signal. From the completed last fidget →
  `BabyCries` chooses the next show on this turn [K-fidget-next, K-calm, K-cries, BP-quiet-choice].
- The held show supplies its look. Drawing reads it and the current held position and
  follows the boss's existing draw opportunities (§23) [K-first-run, BP-placement,
  BP-opportunity].
- Admit the authored program before play when it supplies one positive-held show for
  every named fidget and glow. Each name identifies just one row for `BabyProgramRestores`.
  The fresh entry is `Fidget(0)` and the continuations follow these fidgets and
  `BabyCries`' choice, glow and return. Each arrival gives that continuation's
  entrance outputs and ends the turn holding its chosen show.
  An authored repeat count, termination, a missing or duplicate show name, or a
  route that cannot reach its next held show → refuse the content
  [BP-program-admission, BP-placement, BP-quiet-choice, BP-cry-arrival, BP-glow-return].
- checked: oracle (every offered baby turn in both fight routes); constructed.

### BabyCries
- kind: mechanic.
- summary: at the end of each fidget cycle the baby may cry and glow, then fidgets again.
- params: the supplied glow looks, holds and colours. The reference `Glow(0)` to `Glow(11)`
  hold for 6, 5, 4, 3, 2, 3, 4, 5, 6, 7, 8 and 9 actor runs respectively. Their looks are
  `First`, `Second`, `Third`, `Second` three times over. They select `Glow1`, `Glow2`,
  `Glow3`, `Glow2` three times over.
- switch: Fixed.
- The last fidget's hold completed → the family's choice reads the turn's supplied random
  number. Odd goes straight to the first fidget with no cry or palette selection. Even
  offers one cry at the baby's picture, selects the first glow's colour and begins
  its show on that same turn. The family reads parity only at this choice
  [K-calm, K-cries, F-baby-cries, BP-quiet-choice, BP-cry-arrival,
  S-roar-and-cry, S-swish-and-cry].
- On completing a glow, except the last → select the next glow's authored colour and show
  it at its full hold. On completing the last glow → select `Rest` and begin the first
  fidget on that same turn, regardless of parity. Each palette selection is a turn output,
  including when the incoming colours already have those values [K-glow-next,
  K-glow-last, BP-cry-arrival, BP-glow-return].
- The reference fidget cycle lasts 80 baby turns and a glow lasts 62. The existing
  `ColourRun` uses the palette selection. The boss turn carries the offer (§12.4)
  [K-cries, K-glow-last, F-baby-cries].
- checked: oracle (the choice, selected palette and queue-request opportunities on both
  fight routes); constructed.

### BabyProgramRestores
- kind: mechanic.
- summary: a restored baby resumes its held show and chooses the next one on the next eligible turn.
- params: the supplied picture program.
- switch: Fixed.
- `New` is the placed state, with no look or held position. Its first opportunity starts
  at the program's entry. Restore a current show by admitting an on-show cursor with
  a remaining hold from one through that show's authored hold and no repeat count.
  Recover the look from the admitted show and keep the saved optional position. A
  current look with no saved position gives no drawing until a baby turn supplies the
  position [K-placed, K-held-elsewhere, BP-placement, BP-opportunity,
  BP-held-without-position, BP-invalid-restore].
- A saved show carries the result of its entrance. Restoring it gives no cry or colour
  selection. A skipped turn preserves both the admitted state and its position. At
  the last fidget's next choice use the random number of the newly offered turn
  [BP-quiet-choice, BP-cry-arrival, BP-glow-return, BP-opportunity].
- Refuse an active cursor before a row, on a branch or an entrance signal, on an
  absent row, with a repeat count, or with a hold outside the show. Refuse a settled
  baby cursor and a `New` state supplied with an active hold or position
  [BP-invalid-restore].
- checked: constructed (fresh, active, skipped and refused checkpoints).

## 13. Part 4a, Ceres Ridley wakes

His waiting over (`RidleyWaits`), Ridley's eye lights up out of the dark: over about a second
it brightens to its full colour and holds. Then his body fades in from black, a little every
other frame, for about half a second. As his body reaches its full colours he turns tangible and
the fight's music starts. A moment later he opens his jaws and roars, his jaws wide for over a
second and a half, then shuts them and sits a while before he takes off. The baby goes on as
part 3 says, held, fidgeting and now and then crying.

**What this part reads and leaves.** It reads nothing beyond part 3's inputs (§12.3), the random
number for the baby, and the content for his fades and the roar picture (§13.1).
It hands the screen his colours, the enemy framework (C1) that he is tangible,
the music request the fight's track, and the boss turn receipt the roar cue.
His next part starts on the takeoff handoff. Left to others:
his tail and wings, which move from his body's fade on, and the hit his tail gives her (part 4b,
with health's `TailHit`, H1); her knockback (samus-movement) and her hurt colours
(samus-appearance); her shots against him and his flash when they hit (C1 and a later part);
his flight (part 4c); drawing his figures (C1, as in §12).

**Running.** As in §10: the caller steps him on each frame he runs; on a frame he doesn't run,
nothing of him or the baby changes. His position doesn't change in this part. Runs below are
the frames he runs.

### 13.1 What the player can tell

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| his phase | `RidleyPhase`, part 3's and, listed alphabetically: `BodyFading`, `EyeFading`, `ReadyToRoar`, `Roaring`, `TakingOff` (his roar over: part 4c runs him). Part 3's `Awake` is his eye's fade with no step shown | which colours change, when he is tangible, when he roars | every entry of this part |
| the eye's steps shown | count, 1 to the eye's steps' count, while `EyeFading` | how bright his eye is | `EyeFadesIn` |
| the body's sets shown | count, 0 to the body's sets' count less 1, while `BodyFading` | how far his body has faded in | `BodyFadesIn` |
| the body's runs | runs since his body last took a set, or since its fade began, 0 to `p` − 1, while `BodyFading` | when it takes its next set | `BodyFadesIn` |
| his phase wait | existing `RemainingTurns<READY_RUNS>` (0 to 4 runs) or `RemainingTurns<ROAR_RUNS>` (0 to 252 runs) | when the phase starts or leaves the roar | `ReadyToRoar`, `Roars` |
| the roar's picture | a `types::program::Cursor` on the chosen show, or its settled last show | his look, whether he is roaring | `Roars`, `RidleyPictureRestores` |
| his look | `RidleyLook`: part 3's `Rest`, and `Open` (his jaws open) and `Wide` (his jaws wide, roaring), all facing left | which figure is drawn | output (drawing) |
| the eye's steps | content: a list of at least one step, each naming one of the eye's colour sets; the game's has 64 | how his eye brightens | `EyeFadesIn` |
| the eye's colour sets | content: sets of three colours | his eye's colours | output |
| the body's colour sets | content: a list of at least one set of eleven colours, in order; the game's has 16 | how his body fades in | `BodyFadesIn` |

### 13.2 What he remembers: state a caller can hold

His phase with its count, runs or wait, the current picture and position, and the baby as
part 3 says (§12.2). While he roars, the selected program's show supplies the look and roaring
fact (§13.4). The clock for leaving the roar is the boss phase's. The picture's remaining
hold counts eligible picture runs. A caller can restore both as specified by
[RidleyPictureRestores](#ridleypicturerestores).

### 13.3 What he reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| the random number | 16-bit, as part 3 (§12.3) | the baby (`BabyCries`) |
| his content | `actors::bosses::ridley::waking::RidleyContent`, including the two colour programs and the two picture programs | `EyeFadesIn`, `BodyFadesIn`, `Roars`, `TakesOff`, `RidleyPictureRestores` |

### 13.4 What he reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| the eye's colours | none, or one of the eye's colour sets: the screen shows it at once as the last three of his colours, over `Ridley`, the owner he is drawn in (`ColoursWhere`) | the screen's colours (the renderer) |
| the body's colours | none, or one of the body's colour sets: the screen shows it at once as the first eleven of his colours, over `Ridley` and over `RidleySpecies`, his species' own, which none of his figures in this part wears (`ColoursWhere`) | the screen's colours (the renderer) |
| tangible | `bool`: phase `ReadyToRoar`, `Roaring` or `TakingOff`; before, she, her touch and her shots go through him (§12) | the enemy framework (C1): her touch and her shots; his tail's hit (part 4b) |
| moving | `bool`: any phase from `BodyFading` on: his tail and wings move, and the baby is drawn with them | his tail and wings (part 4b); drawing (C1) |
| roaring | `bool` from the show while the phase is `Roaring` | his tail's whip sound and his fireballs (parts 4b and 4c) |
| the fight's music | `sound::MusicRequest` `Track(station_theme)`, `Usual`, on the run he turns tangible | the music request |
| the roar | `sound::EffectOffer` for `RidleyRoar` on the `Usual` occasion, from the `Opening` show's entrance signal (`Roars`) | the boss turn and Sound |
| taking off | phase `TakingOff`: from that run on part 4c runs him | part 4c |
| his drawing | his look at his position, and the baby as in §12.4 | drawing (C1) |

The number shown in each fade identifies the last show for the shared clip cursor.
On restore, the eye may have shown its last sample. The body must still have a
sample to show. The eye’s samples put eleven black colours before its three colours.
Each body sample keeps the last eye colours after the eleven body colours. Only
those eleven body colours also go to his species owner.

### EyeFadesIn
- kind: mechanic.
- summary: once awake his eye lights up out of the dark, one step of its fade each run.
- params: the eye's steps and colour sets (content, §13.1).
- switch: Fixed.
- A run, `Awake` → `EyeFading`, 1 step shown; the eye's colours: the set the first step names
  [F-eye-first, F-eye-one-step]
- On ordinary entry into his room → the passage's
  [brightening](../world/world-doors.md#thefades) finishes before `RidleyWaits` starts its wait.
  His first eye step follows the wait, with his body already black in the lit room. The
  first eye step in the game's content still shows black [F-room-fade, F-eye-first, F-eye-step].
- A run, `EyeFading`, `n` steps shown, `n` under the steps' count → `n + 1` steps shown; the
  eye's colours: the set step `n + 1` names, the same set as the last run's or not [F-eye-step,
  F-eye-same-set, F-eye-last]
- A run, `EyeFading`, every step shown → `BodyFading`, 0 sets shown, 0 runs; no colours; moving
  from this run on [F-eye-done, F-eye-one-step-done]
- Every run before `Roaring` → his look `Rest` [F-eye-first, F-body-last, F-ready-counts]
- So with the game's 64 steps his body's fade begins on the 65th run after he wakes.
- checked: oracle (recorded cases F1 to F4, every run of the fade in the cached rows);
  constructed.

### BodyFadesIn
- kind: mechanic.
- summary: then his body fades in from black, one colour set every `p` runs; with its last set
  he turns tangible and the fight's music starts.
- params: the pace, `p` = 2 runs; a rule from 1 to 255. The body's colour sets (content).
- switch: **Parameter**, the pace (params).
- A run, `BodyFading`, its runs + 1 under `p` → its runs one more; no colours [F-body-wait,
  F-body-adjusted-wait]
- A run, `BodyFading`, its runs + 1 = `p`, `s` sets shown, `s + 1` under the sets' count →
  `s + 1` sets shown, 0 runs; the body's colours: set `s + 1` [F-body-first, F-body-set,
  F-body-adjusted-set, F-body-pace-one]
- A run, `BodyFading`, its runs + 1 = `p`, `s + 1` the sets' count → `ReadyToRoar`, wait 4; the
  body's colours: the last set; tangible from this run on; the fight's music [F-body-last,
  F-body-adjusted-last]
- So the game's 16 sets at the pace 2 take 32 runs: the first shows on the body's 2nd run, the
  last, with the music, on its 32nd.
- checked: oracle (recorded cases F5 to F8, every run of the fade in the cached rows);
  constructed (the adjusted pace).

### ReadyToRoar
- kind: mechanic.
- summary: tangible, he holds still a moment before he roars.
- params: the wait, 4 runs (set by `BodyFadesIn`); the roar's wait, 252 runs.
- switch: Fixed.
- A run, `ReadyToRoar`, wait over 0 → wait one less [F-ready-counts, F-ready-last]
- A run, `ReadyToRoar`, wait 0 → `Roaring`, phase wait 252, and the first authored
  show with its full hold [F-ready-roars, FP-roar-program].
- So he starts his roar on the 5th run after he turns tangible.
- checked: oracle (recorded cases F9 to F11); constructed.

### Roars
- kind: mechanic.
- summary: he opens his jaws and roars, shuts them, and sits until the phase starts his takeoff.
- params: the imported shows and holds below. `ReadyToRoar` names the boss phase wait.
- switch: Fixed.
- `ReadyToRoar` gives its start → show the roar's first picture on that run with its full
  hold. A running `Roaring` turn with phase wait above zero → spend one phase run and give
  an active picture [TheScriptsRun](../world/world-blocks.md#thescriptsrun) one run
  [F-ready-roars, F-roar-counts, F-roar-wide-counts, FP-roar-program].
- Admit the roar as a straight sequence beginning with a quiet positive-held show.
  The one roar cue enters the timed `Opening` show, the first voiced show.
  Earlier timed shows are quiet. All timed shows from the cue onward are voiced.
  The program ends with one quiet settled show. Refuse a different voice progression, a missing or
  repeated cue, a hop or
  a lift. Holds and looks come from the authored shows. The settled show keeps its look
  through the remainder of the phase wait [F-roar-opens, F-roar-wide, F-roar-shuts,
  F-roar-rests, F-roar-held, FP-roar-program, FP-program-admission, FP-roar-presence-admission,
  S-roar-and-cry].
- A running `Roaring` turn beginning with phase wait zero → start `TakingOff` and give its
  first show on that run (`TakesOff`). Drop any pending roar advance. The resulting
  actor reports roaring false and issues no skipped cue
  [F-roar-last, F-roar-flies, F-roar-flies-early, FP-roar-deadline, FP-roar-live-exit].
- For the reference holds the cue is heard on the roar's seventh run, his jaws are wide from
  its fifteenth for 96 runs, he stops roaring on its 119th and starts takeoff on its 254th
  [F-roar-opens, F-roar-wide, F-roar-rests, F-roar-flies].
- checked: oracle (the Ceres fight and alternate route, including the independent cue watch)
  and constructed (the held, skipped and restored program).

| Roar show | Reference figure | Reference hold in actor runs | Roaring |
| --- | --- | --- | --- |
| Waiting | `Rest` | 6 | no |
| Opening | `Open` | 8 | yes |
| Wide | `Wide` | 96 | yes |
| Closing | `Open` | 8 | yes |
| Resting | `Rest` | settled | no |

### RidleyPictureRestores
- kind: mechanic.
- summary: resuming Ridley's active or settled picture preserves the next eligible show and cue.
- params: the admitted content and the named boss opportunity.
- switch: Fixed.
- A matching program with a current timed show → admit its checked cursor on that show.
  Remaining hold is `types::program::Frames`, from one through that show's authored length
  in actor runs. There is no repeat count. A checkpoint on the terminal show admits the
  settled presentation, with no remaining picture hold. Its figure still comes from the
  terminal show [FP-roar-program, FP-takeoff-program, FP-takeoff-settled].
- A checkpoint in `Roaring` admits the roar picture, active or settled. Carry the boss phase
  wait independently of the eligible show's remaining hold. A zero wait is admitted from any roar
  show. It hands off before the roar advances.
  No run offered → keep both waits, the held figure and any settled state, and give no cue or
  movement event [F-roar-flies-early, FP-roar-program, FP-roar-deadline, FP-roar-live-exit].
- A checkpoint in `TakingOff` admits a held timed takeoff show whose continuation
  reaches the lift after the saved hold expires. A missing picture or a picture
  at or beyond the lift's show → refuse the checkpoint
  [FP-pre-lift-restore, FP-takeoff-program, FP-picture-invalid].
- `Rising`, `Slowing`, `Hovering`, an attack, `Retreating`, `CoastingAbove`, `FakeRetreat`
  and a getaway phase admit the takeoff show entered by the lift, a later timed show,
  or the settled picture. A held show with a lift still ahead fails admission. A
  phase that offers no picture work keeps its carried state. These phases require
  a takeoff picture
  [FP-pre-lift-restore, FP-takeoff-settled, FP-takeoff-flight-exit,
  FP-takeoff-attack-choice, FP-takeoff-fake-retreat, FP-picture-invalid].
- A restored takeoff show carries its exact remaining hold, position and speed. A
  hop or lift on the held show's entrance already happened. Advance from the held
  show on the next eligible turn without repeating that entrance event
  [FP-pre-lift-restore, FP-takeoff-program, FP-takeoff-settled].
- Before the roar begins, the actor carries its own look. A checkpoint that carries an
  admitted show gets its look from the show alone
  [FP-roar-program, FP-takeoff-settled, FP-picture-invalid].
- A cursor before a show, on an event or outside the program → refuse it. A terminal
  presentation needs the settled form. Refuse a repeat count, a hold greater than the
  selected show's authored hold or a zero hold. A `Roaring` restore with no picture or
  with a takeoff picture fails admission [FP-picture-invalid].
- checked: constructed (the held, settled, mismatched and refused checkpoints).

**The baby goes on.** On every run of this part the baby runs as part 3's `BabyHeld`,
`BabyFidgets` and `BabyCries` say, and its colours and cry are reported as in §12.4; every F-
vector carries it [F-baby-cries].

## 14. Part 4b, his tail at rest and its hit

From the moment he starts moving (§13.4) until he takes off, Ridley's tail hangs still behind
him, its tip a little right of him and below. When he is tangible and her protection has run
out, she is hit as soon as her body comes within reach of the tip: she loses energy and is pushed
back, away from the tip. In the movie she stands at the tip as he turns tangible and again each
time her protection runs out, so she is hit three times before he takes off.

**What this part reads and leaves.** It reads his phase and position (§13), her position, her body
and her protection as the frame starts (samus-movement, samus-health) and the random number
(§12.3). It hands the frame's hit to her energy (samus-health) and to her motion (samus-movement),
and the tail's place to drawing. Ridley reports the hit's worth. Samus-health applies it with
the reduction for her suit and gives her protection. Samus-movement supplies the push, its
leap and its poses. Samus-appearance supplies her hurt colours. Part 4c-1b (§17) supplies the
moving tip for `TailHits` and the whip's sound. The enemy framework (C1) draws the wings and
tail segments. His fake retreat, after her 100th hit on him, ends the tail's hits.

**Running.** As in §13: on each run that ends in `BodyFading`, `ReadyToRoar` or `Roaring`, this
part's entries run after §13's, so the run he turns tangible can hit. A run that ends before
he moves leaves the tail as it was, and the run he takes off is part 4c's, tail included.

### 14.1 What the player can tell

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| the tail's place | x, y: px, 16-bit: where the tip and all seven of its segments are while it rests; none before he moves | where the tail is drawn; where it reaches her | `TailHits`; output (drawing) |
| the tail's curl | count, 8 to 23; 16 when he is placed | how tightly the tail curls once it moves (part 4c) | `TailCurls`; part 4c |
| the tail's reach | px, `t` | how close she can come to the tip unhurt | `TailHits` |
| the frame's hit | none, or a hit with its side (`Side`: `Left` or `Right`, the way it pushes her) and its push time (`PushFrames`, frames: 5) | she loses energy and is pushed back | output |

### 14.2 What he remembers: state a caller can hold

§13.2's, and the tail's curl: nothing else. The tail's place follows from his position while it
rests. A caller can build him in any state this part allows and read it back.

### 14.3 What he reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| her position | x, y: px, 16-bit, as the frame starts: where the last frame left her, before her moves this frame (samus-movement) | `TailHits` |
| her body | her half-width and half-height, px, of the body she started the frame in, read from her movement's content (its body size for the pose she began the frame in); not an output of her movement | `TailHits` |
| her protection | frames, as the frame starts (samus-health's remaining protection) | `TailHits` |
| the random number | 16-bit, the one the baby reads on the same run (§12.3) | `TailCurls` |

### 14.4 What he reports (Outputs)

The hit is this part's alone: neither reader judges the reach, the side or the push time again.
The frame runs in this order: his run reads her position, her body and her protection as the
frame starts, and reports the frame's hit; Health applies the hit; then her moves, and her
movement's reaction in the same frame starts the push.

| Output | Type | Read by |
| --- | --- | --- |
| the frame's hit | none, or a hit with its side and push time (§14.1), made on his run, before her moves that frame | samus-health, in the same frame (the frame's `Impact`, worth 15 whole energy); samus-movement, in the same frame, in its reaction step after her moves (its §12 input, the frame's hit: `PushTime` and the push that follows) |
| the tail's place | as in §14.1 | drawing (C1) |

### TailAtRest
- kind: mechanic.
- summary: from the moment he starts moving until he takes off, his tail hangs still: its tip and
  all its segments at one place behind him.
- params: the place, 32 px right of his position and 16 px down (he faces left).
- switch: Fixed.
- A run that ends in `BodyFading`, `ReadyToRoar` or `Roaring` → the tail's place
  `((x + 32) mod 2^16, (y + 16) mod 2^16)`, with `(x, y)` his position [T-rest-first,
  T-rest-intangible, T-hit-left, T-wrap, T-wrap-across, T-wrap-y]
- A run that ends before he moves reports no tail's place [T-curl-still].
- So the tail's place doesn't move in this part: his position doesn't.
- checked: oracle (recorded cases T2 to T7, every run 577-866 of the cached rows); constructed
  (the wrap).

### TailCurls
- kind: mechanic.
- summary: now and then, at random, the tail's curl changes; it shows only once the tail moves
  (part 4c).
- params: the change, at a random number of 65,280 or more, to 8 + (the random number mod 16).
- switch: Fixed.
- He is placed → curl 16 [T-placed]
- A run that ends in `BodyFading`, `ReadyToRoar`, `Roaring` or runs the tail in flight (§17),
  the random number `n` 65,280 or more → curl `8 + (n mod 16)` [T-curl-least, T-curl-most,
  T-curl-recorded, FT-curl-flight]
- Otherwise the curl stays: a random number under 65,280, or a run that ends before he moves
  [T-curl-below, T-rest-first, T-curl-still].
- checked: oracle (recorded cases T1 and T8; every run of the cached rows from his placing to
  the escape); constructed.

### TailHits
- kind: mechanic.
- summary: tangible, he hits her when her body comes within reach of his tail's tip and her
  protection has run out; she is pushed away from the tip.
- params: the tail's reach, `t` = 14 px (rule `tail_reach`); a rule from 0 to 255. The push
  time, 5 frames. The hit is worth 15 whole energy, his damage in Ceres. Samus-health takes it off (`TailHit`).
- switch: **Parameter**, the tail's reach (params).
- Use [`RadiiOverlap`](../enemy/contact.md#radiioverlap) for her body as the frame starts and the
  tail tip with radius `t` on both axes. For push direction, `dx` is her x less the tip's x
  modulo 65,536, interpreted as signed 16-bit.
- A run, tangible, her protection 0 as the frame starts, the tail tip overlaps her body →
  the frame's hit, worth 15, push time 5; side `Right` when `dx` ≥ 0, else `Left` [T-hit-left,
  T-hit-right, T-hit-jumping, T-hit-ready, T-reach-x-inside, T-reach-y-inside, T-side-left,
  T-wrap, T-wrap-across, T-wrap-y, T-reach-adjusted, FT-hit-rising, FT-hit-hovering, FT-reach-reference]
- Otherwise there is no hit: she out of reach on either axis [T-reach-x-edge, T-reach-y-edge,
  T-reach-adjusted-edge, T-curl-least, FT-reach-adjusted], her protection over 0 as the frame starts
  [T-protected, FT-protected], or he not tangible [T-rest-first, T-rest-intangible, T-curl-still].
- So her side is judged on where the last frame left her: at the tip's x or right of it she is
  pushed right. With her protection of 96 frames she is hit every 96 frames while she
  stays in reach.
- checked: oracle (recorded cases T2 to T7: every run 577-866 of the cached rows, three hits; W6, W7, W21 in flight);
  constructed (reach edges and adjusted reach at rest, the flight y edge with and without
  adjusted reach, and wraps on both axes).

## 15. Part 4c-1a, his take-off and flight

His roar over, Ridley takes off. He crouches and hops twice, then springs into the air and rises
fast, slows, and hovers near the top right of the room, drifting to a
point of his own above her, until she is down to her last energy and he gives up (part 4c-2) or
he turns to an attack (later parts). In the movie he rises for 20 frames, slows for 16 and
hovers for 79 before he gives up.

**Part 4c-1 is specced in two pieces, by mechanism.** This piece, 4c-1a, is his body's flight:
his take-off's figures and hops, his rise, his slowing, his hover and the pull to his point,
his move by his speed within the room's bounds, and where the flight hands over. The second,
4c-1b, is his tail in flight: its motion, its whips and their sound, and the place of its tip,
on which part 4b's `TailHits` judges the two hits the movie shows in his flight (cuts 897 and
993, both pushing her left). The tail in flight is §17.

**What this part reads and leaves.** It reads his phase and position (§13), her energy
(samus-health), the hits he has taken from her shots (a later part counts them) and the random
number (§12.3). It hands drawing his look and position, her touch, her shots and his tail
that he stays tangible and moving (§15.4), the screen's shaking (R3) a shake when he meets the
room's left side fast, and the parts after it the bound he met and the run he gives up or
attacks. Left to others: his tail in flight (4c-1b); his wings' flapping (§21), which
follows his speed and supplies a look to drawing (C1); his retreat (4c-2) and his fake retreat, after her
100th hit on him (a later part); his attacks (later parts); his colours as her hits on him add
up (a later part: with fewer than 50 hits nothing changes, and his colours on a hovering run
with 50 or more are that part's); her knockback and hurt colours at the tail's hits
(samus-movement, samus-appearance).

**Running.** As in §13: every frame he runs is a run, and on a frame he doesn't run nothing of
him changes. On a run from takeoff, his phase's rule (`TakesOff`, `Rises`,
`SlowsDown`, `Hovers`) comes before his move by his speed (`Flies`). His tail
runs next (4c-1b), then the baby takes its held position from the move
(`BabyHeld`). His takeoff figure then advances, with its hops and lift-off
(`TakesOff`). A hop shows in the baby's place one run late.

### 15.1 What the player can tell

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| his phase | `RidleyPhase`, part 4a's and, listed alphabetically: `FakeRetreat`, `Fireballs`, `Lunge`, `Swoop` (later parts run him), `Hovering`, `Retreating` (part 4c-2 runs him), `Rising`, `Slowing`; `TakingOff` is his take-off | how he moves | every entry of this part |
| his position | x, y: px, 16-bit, each with a fraction, 0 to 255 in 1/256 px | where he is drawn and the baby held | `Flies`, `Rises`, `SlowsDown`, `Hovers`, `PulledToHisPoint`; output |
| his speed | x, y: 1/256 px per run, each a signed 16-bit number, −32,768 to 32,767; x rightward, y downward | how fast he moves | `Flies`, `Rises`, `SlowsDown`, `PulledToHisPoint` |
| the takeoff picture | a `types::program::Cursor` on the current show, or its settled last show | his look, his hops, his lift-off | `TakesOff`, `RidleyPictureRestores` |
| his look | `RidleyLook`: part 4a's, and `TakeOff1` and `TakeOff2`, his take-off's two crouches, facing left | which figure is drawn | output (drawing) |
| his hover's runs | count, 0 to 123: the runs he has hovered without reaching his point; 0 from his placing | when he turns to an attack | `Hovers` |
| the bound he met | none, or `Bound`, listed alphabetically: `Bottom`, `Left`, `Right`, `Top`, on this run | which side of the room stopped him | output (later parts) |

### 15.2 What he remembers: state a caller can hold

§14.2's, and his speed, his position's fractions, the takeoff picture and his
hover's runs. [RidleyPictureRestores](#ridleypicturerestores) states the picture's admission. The
bound he met is the run's alone. Any speed from −32,768 to 32,767
is allowed in every phase (`PulledToHisPoint` states its cap for each). A caller can build him in
any state this part allows and read it back.

### 15.3 What he reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| her energy | energy, as it stands when he runs: any hit of an earlier frame taken off (samus-health) | `Hovers` |
| his hits taken | count, 0 to 65,535, as it stands when he runs: how many of her shots have hit him since he was placed, a shot of the same frame included (counted by a later part, her shots against him) | `Hovers` |
| the random number | 16-bit, the one the baby reads on the same run (§12.3) | `Hovers` |

### 15.4 What he reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| his drawing | his look at his position (whole px), and the baby as in §12.4 | drawing (C1) |
| tangible | `bool`: true on every run of this part, in every phase from `TakingOff` through `Hovering` and on the run he turns to an attack (§13.4's `tangible`, which this part extends to `Rising`, `Slowing`, `Hovering` and the attacks' first run) | as in §13.4: her touch and her shots (C1); his tail's hits (part 4b's `TailHits`, on 4c-1b's tip) |
| moving | `bool`: true on every run of this part, as in §13.4 | as in §13.4 |
| roaring | `bool`: false on every run of this part; nor does any run of it ask for the fight's music or the roar | as in §13.4 |
| the bound he met | as in §15.1 | his attacks (later parts) |
| a shake | none, or a shake of the `Back` layers (§1.4), moving sideways, 3 px for 12 frames (`Flies`) | the screen's shaking (R3) |
| giving up | phase `Retreating` or `FakeRetreat`: all he does on that run and after is part 4c-2's or a later part's | part 4c-2, a later part |
| an attack | phase `Fireballs`, `Lunge` or `Swoop`: from the next run on a later part runs him | later parts |

### TakesOff
- kind: mechanic.
- summary: he crouches, hops twice, then springs into the air and returns to his resting picture.
- params: the imported shows, holds and hops below. The reference lift-off speed is
  (0, −352) in 1/256 px per actor run.
- switch: Fixed.
- Admit the takeoff as a straight sequence beginning with a positive-held show and ending
  with one settled show. Each of the two hops enters a distinct timed show. The first
  hop's show holds before the second hop can occur. The one lift enters a later timed
  show before settlement. A missing or extra hop or lift, two events entering one show,
  a hop after the lift, or a roar cue → refuse the content. The supplied holds, looks,
  hop offsets and lift speed govern the admitted sequence [FP-program-admission,
  FP-hop-entrance-admission, FP-takeoff-program, FP-takeoff-settled].
- `Roars` gives the phase handoff → `TakingOff` with speed (0, 0) and the first takeoff
  show on that run. That first run uses the existing start for the wings and flight tail
  [L-takeoff, FT-takeoff, FP-start, FP-roar-deadline, FP-roar-live-exit].
- `TakingOff` → before the move, select speed (0, 0). From the next eligible turn after the
  first show, while taking off or continuing ordinary flight, give the takeoff picture
  one run of [TheScriptsRun](../world/world-blocks.md#thescriptsrun)
  [L-figure-counts, L-rise-counts, FP-takeoff-program].
- A hop or the lift row comes after the current move, the tail's and wings' placements,
  and the baby's hold. A hop adds the row's offset to his whole pixels, each mod 2^16,
  keeping his fractions. The next move is the first to constrain that new position.
  His body uses the new position and show. The baby follows the hop at its next run
  [L-hop-first, L-hop-second, L-hop-wrap, FP-hop-picture, FP-takeoff-program].
- The lift row → give `Rising` with zero horizontal speed and the supplied vertical speed,
  and start the new show. The first rising movement is the next eligible turn. The raised
  show continues while the flight owner moves him
  [L-lift-off, L-rise-counts, FP-takeoff-program].
- The terminal show → keep its supplied look, with no remaining picture work
  [L-figure-rest, L-slow-counts, FP-takeoff-settled].
- A hover turn that selects an attack → advance the picture in that ordinary flight
  opportunity. A turn starting in the attack keeps the carried show
  [FP-takeoff-attack-choice].
- A turn taken by retreat or fake retreat → keep the carried show. A paused turn keeps
  the entire State [FP-takeoff-flight-exit, FP-takeoff-fake-retreat, FP-takeoff-settled].
- checked: oracle (the Ceres fight and alternate route, including watched hops and lift)
  and constructed (changed show content, carry and restore).

| Takeoff show | Reference figure | Reference hold in actor runs | Event entering the show |
| --- | --- | --- | --- |
| Poised | `Rest` | 3 | start of takeoff |
| First hop | `TakeOff1` | 4 | (+1, −12) px hop |
| Second hop | `TakeOff2` | 5 | (−4, −8) px hop |
| Raised | `TakeOff1` | 17 | lift |
| Settled | `Rest` | settled | none |

With these rows he hops on the fourth and eighth takeoff runs, lifts on the thirteenth
and reaches the resting picture on the thirtieth.

### Rises
- kind: mechanic.
- summary: he rises faster and faster until he is high enough, then starts to slow.
- params: the rise's pull, 16 (1/256 px per run, upward, each run); the height, y 112.
- switch: Fixed.
- A run, `Rising` → his y speed 16 less, mod 2^16 [L-rise-counts]
- Then, his y less 112, as a signed 16-bit number, negative → `Slowing`, and `SlowsDown` runs on
  this run too [L-rise-slows, L-rise-hovers]
- His y here is his whole px as the run starts, before he moves.
- checked: oracle (recorded cases L5, L7); constructed.

### SlowsDown
- kind: mechanic.
- summary: rising, he slows until he is high enough, then hovers.
- params: the slowing, 20 (1/256 px per run, downward, each run); the height, y 80.
- switch: Fixed.
- A run, `Slowing` → his y speed 20 more, mod 2^16 [L-slow-counts, L-rise-slows]
- Then, his y less 80, as a signed 16-bit number, negative → `Hovering`, from the next run
  [L-slow-hovers, L-rise-hovers]
- checked: oracle (recorded cases L7 to L9); constructed.

### Hovers
- kind: mechanic.
- summary: he hovers, drifting to his point; once she is nearly out of energy he gives up,
  and once he reaches his point, or has hovered a while, he attacks.
- params: his point, (192, 100); her energy's limit, 30; his hits' limit, 100; his patience,
  124 runs; the attacks, by the random number mod 16: 0 to 3, 9 and 15 `Fireballs`, 4 to 8
  `Lunge`, 10 to 14 `Swoop`.
- switch: Fixed.
- A run, `Hovering`, his hits taken 100 or more → `FakeRetreat`, whatever her energy: all he
  does on this run is a later part's [L-fake-retreat, L-fake-retreat-low]
- A run, `Hovering`, his hits taken under 100, her energy under 30 → `Retreating`: all he does
  on this run is part 4c-2's [L-gives-up, L-energy-edge-low]
- Otherwise he is pulled to his point (`PulledToHisPoint`) and then:
  - he is near it, his x within 16 px of 192 and his y within 16 px of 100, each difference
    taken mod 2^16 as a signed number → an attack, by the random number; his hover's runs 0
    [L-near, L-near-x-edge, L-attack-lunge-first, L-attack-lunge-last, L-attack-fireballs-9,
    L-attack-swoop-last, L-attack-fireballs-15]
  - not near, his hover's runs + 1 under 124 → his hover's runs one more, `Hovering`
    [L-hover-pull, L-energy-edge, L-hits-edge, L-not-near-edge, L-not-near-y-edge]
  - not near, his hover's runs + 1 of 124 or more → an attack, by the random number; his hover's
    runs 0 [L-patience]
- On a run he turns to an attack he still moves (`Flies`); from the next run on a later part
  runs him.
- Near is judged on his position as the run starts, before he moves.
- So in the movie he hovers 79 runs, never near his point, and gives up the run after the
  tail's second hit in his flight leaves her at 24.
- checked: oracle (recorded cases L10 to L14, every run 916-994 of the cached rows); constructed.

### PulledToHisPoint
- kind: mechanic.
- summary: each run he hovers, his speed on each axis is pulled to his point: harder the
  farther he is, three times as hard while he moves away from it.
- params: the pull's divisor, 16; the top speed, 1,280 (1/256 px per run) each way.
- switch: Fixed.
- Each axis on its own. Here `p` is his whole px on the axis, `q` his point's, `v` his
  speed on it. `D` is `(p − q) mod 2^16`; the point is ahead (right of him, or below) when `D`
  is 32,768 or more, behind when it is 1 to 32,767. The pull `d` is
  `max(1, floor(g / 16))`, with `g` = 65,536 − `D` when the point is ahead and `D` when it is
  behind. The odd unit `c` is 1 when `p` ≥ `q` as unsigned 16-bit numbers, else 0: 0 when the
  point is ahead and 1 when behind, except far apart as unsigned numbers: ahead with `p` 32,768
  or more above `q` (as when he is above the room's top) it is 1, and behind with `q` 32,769 or
  more above `p` it is 0. Each new speed is taken mod 2^16 as a signed number.
- `p` = `q` → his speed on that axis stays [L-pull-at-point]
- Ahead, `v` ≥ 0 → `v + d + c` [L-hover-pull, L-pull-apart]
- Ahead, `v` < 0 → `v + 3d + c + e`, with `e` = 1 when `v + 2d + c` ≥ 0, else 0
  [L-pull-turns, L-pull-away, L-pull-turns-early, L-pull-turns-late]
- Then, ahead, the new speed less 1,280, taken mod 2^16 as a signed number, not negative →
  1,280 [L-pull-top, L-pull-wrap]
- Behind, `v` < 0 → `v − d − (1 − c)` [L-pull-behind]
- Behind, `v` ≥ 0 → `v − 3d − (1 − c) − e`, with `e` = 1 when `v − 2d − (1 − c)` < 0, else 0
  [L-pull-back, L-pull-back-turns]
- Then, behind, the new speed plus 1,280, taken mod 2^16 as a signed number, negative → −1,280
  [L-pull-bottom]
- So turning back to his point costs one more than three pulls, on the run he turns, and any
  speed from −1,280 to 1,280 stays within it.
- checked: oracle (recorded cases L10, L11, L13: every run 916-993 of the cached rows,
  one turn at 963); constructed (each branch, the caps, the odd unit far apart).

### Flies
- kind: mechanic.
- summary: he moves by his speed, kept within the room's bounds; meeting the left side fast, he
  shakes the room.
- params: the bounds, x 40 to 224 and y −32 to 176 (px); the shake's speed, 640; the shake,
  `Back`, sideways, 3 px for 12 frames.
- switch: Fixed.
- A run from his take-off on, after his phase's rule: his x, in 1/256 px (his whole px × 256 +
  his fraction), gains his x speed, mod 2^24 [L-hover-pull, L-fraction-carry]; then
  - his whole x less 40, as a signed 16-bit number, negative → x 40, his fraction kept, his x
    speed 0, the bound `Left`; and a shake when the larger of his two speeds' sizes, taken
    before this stop, is 640 or more [L-bound-left, L-bound-left-slow]
  - otherwise his whole x less 224 not negative → x 224, his fraction kept, his x speed 0, the
    bound `Right` [L-bound-right]
- Then the same for y, against −32 (`Top`, no shake) and 176 (`Bottom`) [L-bound-top,
  L-bound-bottom, L-rise-counts]
- The bound he met is y's when he met one, else x's, else none [L-bound-corner].
- So a speed of 256 moves him 1 px a run.
- checked: oracle (every run 867-994 of the cached rows: no bound met); constructed (each
  bound, the shake's edge, the corner).

**Where the tail's hits read her.** His runs come after her pose has been read from her
controls and before her moves: the hits his tail gives her in his flight (part 4b's `TailHits`
on 4c-1b's tip) read her position as the frame starts, where the last frame left her, and the
body she started the frame in, as part 4b's §14.3 says.

**The baby in his flight.** `BabyHeld` holds as part 3 says, at his position as his move leaves
it: on a hop's run, before the hop (recorded case L2) [L-hop-first, L-hop-second].

## Part 4c-2, Ridley leaves the room

When her energy falls below the limit in `Hovers`, he changes course and flies above the room.
He still carries the baby, drifts sideways, and swings his tail as he leaves her behind.
He can pass his point before he stops pulling toward it. He coasts farther up, until the
room's upper limit stops him. His getaway picture and the walls take their colours while the
station is still calm.

This part runs from the real retreat selected by `Hovers` through the placing of the walls.
The next run starts the getaway picture. His retreat after her hundredth shot takes the
`FakeRetreat` handoff in §15. A caller can hold and restore the body, baby and tail in §§12–17,
including each of these phases of the real retreat.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| his retreat | `RidleyPhase` continues with `CoastingAbove`, `GetawayReady` and `Retreating`. In `CoastingAbove` he has 0 through 63 more runs to coast before he stops | `FliesOutOfReach`, `GetawayBackdrop`, the getaway |
| the person he can hit | her whole-pixel position, body half-sizes and protection at the start of the frame (§14.3) | `TailHits` |
| placing the walls | a pair of `GetawayWall` placements, left and right, at the room's wall positions in its content | the actor framework, `GetawayWalls`, `TheDoorsColours` |
| preparing the colours | the three current colour selections in `GetawayBackdrop`, with the colours supplied by the room's content | drawing |

His position, fractions and speed use §15.1's units. The tail and baby read the same random
number as in §12.3. He stays tangible and moving on each run, including the run that places
the walls. `BabyHeld` uses his whole-pixel position after his move. The baby's own fidgets and
cries continue. The tail can still swish or hit her. A hit passes its side and five-frame push
to her movement and its worth of 15 whole energy to her health. He neither roars nor requests
music here. The door still reads `Calm`. The station's stage, her progress and the countdown
keep their incoming values through these runs.

### FliesOutOfReach

- kind: mechanic.
- summary: he pulls away from her, then coasts once he is high enough above the room.
- params: his point is (192, −128) px. The pull's divisor is 15. His upper bound is −192 px.
  His coast lasts 64 runs including its first run.
- switch: Fixed.
- `Hovers` selects the real retreat, or he starts the run `Retreating` → pull each speed by
  `PulledToHisPoint` using the retreat's point and divisor, including its odd unit, turn and caps.
  Move by `Flies` with the retreat's upper bound [RT-first-pull, RT-pull-divisor, RT-near-samus]
- His whole y before that move is at or below the height of his point
  (`signed16(y + 128) >= 0`, y increasing down) → stay `Retreating`, even when this move
  crosses the point [RT-at-height, RT-crosses]
- His whole y before that move is above the point (`signed16(y + 128) < 0`) → this run's pull
  is the last. He ends it `CoastingAbove` with 63 more runs to coast [RT-coasts]
- `CoastingAbove` with more runs to coast → take one run off. Carry the speed into `Flies`
  with the same retreat bounds. A bound can stop him on one axis while he keeps moving on the
  other [RT-momentum, RT-ceiling, RT-last-coast]
- On these rising and coasting runs → swing the tail at the position left by his move, as in
  §17. He cannot aim a new whip in either phase. A whip already in motion can finish, and the
  usual curl, recovery, swish, stretch and hit still apply [RT-first-pull, RT-near-samus]
- `CoastingAbove` with zero runs left at the start → stop both speeds before his move and
  prepare the room by `GetawayBackdrop` [RT-walls]
- checked: oracle (real retreat, crossing the point, coasting, upper bound and stop). Constructed
  at the exact height and with her in reach on a chance to whip.

### GetawayBackdrop

- kind: mechanic.
- summary: when he finishes coasting, the two wall actors are placed and the picture takes its colours.
- params: the wall positions, the colours the getaway body's set shows and the walls' eight
  colours are content.
- switch: Fixed.
- His coast ends → place the left and right getaway walls in `Placed` (§11). Set the colours
  of Ridley's flyby picture, the room's wall tiles and the wall figures, as given by
  `ColoursWhere`. He ends this run `GetawayReady`, with the station still `Calm`
  [RT-walls, RT-walls-and-tip]
- The tail on this last run → keep its swing directions, angles, lag, marks, pace and offsets.
  It keeps each segment's swinging state. Relink its places from the stopped body with those
  offsets (`TailBends`), and apply `TailStretches` with the stretching each segment brought
  in. `TailCurls`, `TailSwishes` and `TailHits` still apply [RT-walls, RT-walls-and-tip]
- checked: oracle (body stops, walls placed, colours reach the screen). Constructed with a
  fast, stretching tail and her within reach of the last tip.

## Part 4c-3, Ridley flies past with the baby

When his offscreen retreat leaves him `GetawayReady`, Ridley appears against the
room as a turning picture. The baby moves in his grasp and his wings beat. As he
flies past, the scenery shakes and Samus is pushed aside. When the
picture has gone the room is ready to show its warning.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| his getaway | `GetawayReady` from part 4c-2, `FlyingPast` with the number of pictures already shown, or `WarningReady` | `GetawayPass`, the self-destruct warning |
| where the picture is and how far it has turned | a pair of signed whole pixels and a turn in 65,536ths, carried in `FlyingPast` | `GetawayPass`, `GetawayPicture` |
| the baby's beat and the wings' beat | a place in the baby's four-beat cycle and one in the wings' two-beat cycle | `GetawayPicture` |
| Ridley's path and art | room content. Each picture supplies a signed scroll change in whole pixels and a zoom in 256ths, 0 through 2,048. The room supplies nine sets of body colours, the baby's three looks and the wings' two looks | `GetawayPass`, `GetawayPicture` |
| finished frames | the game clock's count at the start of this frame | `GetawayPicture` |
| the station's stage, his sound, the push and the quake | a change to `Getaway`, the getaway sound, a request to move her aside, a diagonal shake of the back layer and the actors | the walls, sound transport, her movement and the room quake |
| the picture | the room view or the flyby plane, its scroll and pivot in whole pixels, its four drawing coefficients in 256ths, the selected body colours and any changes of look | drawing |

The caller can set, read and restore his getaway. A path has at least one
picture. In `FlyingPast` the count runs from one through the length of that
path. `GetawayReady` includes the first picture on the run that starts it. The animation beats count from zero. The room
starts them at zero and a restored getaway carries both. His airborne body, tail and held-baby motion end when the flyby begins. The path in Ceres has
112 pictures. Its motion is independent of her controls, position and health.
The quake owns its remaining time and displacements. Her movement owns the
direction, pose, travel and release of the push. His pass deals no damage.

### GetawayPass

- kind: mechanic.
- summary: Ridley flies across the room and turns as he passes her. His pass
  shakes the scenery and pushes her aside.
- params: the path is content. Positive scroll changes move the view right
  and down on the picture.
- switch: Fixed.
- `GetawayReady` on his next run → set the stage to `Getaway` and request
  the getaway sound once, on the second effects channel with a six-sound limit. Start the path at scroll (−128, 32) px with a turn of 1,
  keeping both animation beats. Show its first picture this run
  [G-first, G-first-between-beats]
- A picture remains → add its scroll change to the incoming scroll, wrapping
  each signed coordinate at 16 bits. Add 48 to the turn modulo 65,536.
  Show this picture by `GetawayPicture` at its own zoom. Count it as shown,
  including the last picture [G-before-pass, G-pass, G-last, G-wrap]
- On the 105th run of his pass, counting the first picture as one → ask her movement to move her aside.
  Start a diagonal 3 px shake of the back layer and the actors for 64 frames.
  On the surrounding pictures he makes neither request. If a shorter path has just
  shown 104 pictures, the same push and shake accompany its return to the room
  [G-before-pass, G-pass, G-after-pass, G-pass-on-return]
- `FlyingPast` with the whole path already shown → return to the room view
  with zero scroll, pivot and drawing coefficients. Hand off `WarningReady`.
  The stage stays `Getaway`. Only the room is shown on this run
  [G-room, G-short-room, G-pass-on-return]
- checked: oracle (both paths through his room, including their different pushes).
  Constructed for a restored turn, colour and scroll.

### GetawayPicture

- kind: output.
- summary: his picture turns and grows. The baby's look and his wings change
  to the beat of the game clock.
- params: the flyby pivots about (64, 64) px. Beyond its picture the plane is
  transparent. Drawing uses the whole 256th of a turn, `a = floor(turn / 256)`.
  For angle `a`, let `s(a) = trunc(256 × sin(2πa / 256))`, with exact
  quarter turns. Truncation is toward zero.
- switch: Fixed.
- A picture at zoom `z` → show it at the new scroll about the flyby pivot.
  Its drawing coefficients are `(c, s, −s, c)`, where
  `c = trunc(s(a + 64) × z / 256)` and `s = trunc(s(a) × z / 256)`.
  Select the body's set `floor(z / 256)`, counted from zero, for the 15
  colours of Ridley's flyby body, over `Flyby` (`ColoursWhere`)
  [G-first, G-negative-turn, G-pass]
- A picture on a count of finished frames divisible by four → advance the baby
  one beat, wrapping after the fourth. Show the look of the new beat in the
  cycle `First, Middle, Third, Middle`. Otherwise keep her beat and picture
  [G-first, G-baby-alone, G-first-between-beats, G-wrap]
- A picture on a count divisible by eight → advance the wings one beat,
  alternating `First` and `Second`, and show the new look. Otherwise keep
  their beat and picture [G-first, G-baby-alone, G-first-between-beats, G-negative-turn]
- checked: oracle (the turn, zoom, body colours, baby and wing pictures).
  Constructed for a negative drawing coefficient and wrapping scroll.

**Order that matters.** The walls see the new stage on their first run. The
first sound and picture occur that same frame. The pass comes after her moves
and before the quake's update. Her movement can show her new pose on the
following frame. The quake spends its first frame on the pass itself.
The run after the last picture restores the room. The warning takes its first
step on the following run.

## 16. Part 5, the escape's steam

As she runs through the third and second rooms on her way out, steam vents in the station's
floors, walls and ceilings blow puffs. From the room's start each vent waits a moment, each its
own, then blows a puff that grows out of it and thins away over 21 vent turns, rests unseen
for 64 vent turns, and puffs again. Its turns count while the vent is in view. A puff that touches
her
throws her back as a hit does: she recoils, pushed away from the vent, is protected for a while
and flashes, but loses no energy. In the movie a puff touches her twice: once in room 3, once in room 2.

**What this part reads and leaves.** It reads each vent's facing and position (the room's content,
placed as the room starts, R2), the random number each vent's placing draws (the random numbers,
G2; where the vents' draws fall among the room's other placing draws is R2's to give), the camera
(world-camera), her position and body (samus-movement) and her protection (samus-health). It hands
the frame's hit to her energy (samus-health) and to her motion (samus-movement), and each vent's
puff to drawing. Left to others: the push, its poses and its leap (samus-movement §12); the
protection a hit grants (samus-health's `TailHit`, on the frame's impact, `Impact`, here worth 0
whole energy); her hurt colours (samus-appearance); drawing the puffs, whose sprites are content
(C1); her shots meeting a puff (C1); the shaft's vents in the escape, drawn where the turning room
puts them (§20).

**Running.** The vents take their turns once on each frame the enemies run, in the room's
order among its actors (§22, `ActorsTakeTurns`). A cut may capture only part of a pass.
A vent keeps its state on a cut that gives it no turn. An offered turn first tests the room-grid
window (`VentInView`).
A selected vent tests contact with its incoming state (`PuffTouches`), then advances its
first wait or picture (`VentWaits`, `VentPuffs`, `VentRests`). The draw sender sees
the resulting figure. A room load supplies fresh occupants through `ActorsLeave` and
`ActorsArrive`. Like
every hitter, the vents read her position, body and protection as the frame starts, before she
moves this frame, as Ridley's tail does (§14.3): the frame's hit is made before her moves, and
her movement's reaction later in the frame starts the push.

### 16.1 What the player can tell

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| its facing | `VentFacing`, listed alphabetically: `Down`, `Left`, `Right`, `Up`: the way its puff blows | which way the puff grows; where it reaches | `PuffReach`; output (drawing) |
| its position | x, y: px, 16-bit | where the puff is drawn and reaches | `VentInView`, `PuffReach`, `PuffTouches`; output |
| its phase | `VentPhase` (below), and a `types::program` show cursor once the first puff starts | whether a puff is out, which figure, when the next comes | every entry of this part |
| the puff's reach | local box offsets in signed whole pixels, translated to `collision::ContactEdges` by its room origin | where the puff touches her | `PuffTouches` |
| the frame's hit | none, or the shared hit (§14.1): its side (`Side`: `Left` or `Right`, the way it pushes her) and its push time (`PushFrames`, frames: 5) | she recoils and flashes, her energy unchanged | output |

**Phases**, listed alphabetically (the order means nothing):
- `Placed(w)`: as the room placed it, never run; `w` from 1 to 32, its wait. Nothing is drawn,
  but it reaches one pixel (`PuffReach`).
- `Puffing(k, n)`: the visible program row `k`, from 1 to 7, with `n` runs remaining
  in its authored hold. The row names its figure in that facing's content.
- `Resting(n)`: the hidden program show, with `n` runs remaining from 1 to 255
  (`VentRests`).
- `Waiting(w)`: no puff yet; `w` from 1 to 32, the runs before its first.

The puff's seven figures, from a small puff at the vent to a thin one far from it, are drawn
from the content for its facing. The same keyed figure supplies its pieces and reach.

### FigureContactFamilyImport

- kind: mechanic.
- summary: the Ceres content importer validates contact reactions across each figure family.
- params: the authored figures and their ordered parts and source boxes.
- switch: Fixed.
- For each family, compare the pair of touch and shot reactions across all
  source boxes. An agreeing family supplies one reaction pair and its ordered
  local box geometry. An empty set of boxes supplies no reaction pair. A
  difference in either reaction refuses the family
  [C-figure-contact-family].
- The vent's visible puff figures across all facings share one family. The
  placed invisible vent is a separate one-figure phase, with its own native
  touch reaction. Its one point box and invisible draw remain available.
  Ridley's body looks form their own family across parts and looks
  [C-figure-contact-family].
- checked: constructed (C-figure-contact-family).

### 16.2 What it remembers: state a caller can hold

Each vent carries its fixed facing and room anchor, its placement or first wait before the
first puff, and one current picture cursor once puffing starts. Visibility, the held figure
and its reach follow from that state and the authored program. A mount also carries its
drawing offset and actor clock (§20). `VentProgramRestores` states the saved forms.

### 16.3 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| the random number | 16-bit: the number the vent's placing draws, one draw per vent, in the room's order (G2) | `VentPlaced` |
| the camera | x, y: px, 16-bit: the view's top left as the last frame left it (world-camera) | `VentInView` |
| the puff program | a facing's ordered visible shows, authored holds and a hidden repeating rest | `VentPuffs`, `VentRests`, `VentProgramRestores` |
| the puff figures | ordered pieces and local boxes in `render::sprite::SpriteFigure`, keyed by `VentFacing` and `PuffFigure`; the placed phase's own invisible figure | `PuffReach`, drawing |
| her position | x, y: px, 16-bit: where she is as the frame starts, before she moves this frame (samus-movement) | `PuffTouches` |
| her body | her half-width and half-height, px, of the body she started the frame in, read from her movement's content | `PuffTouches` |
| her protection | frames, as the frame starts (samus-health's remaining protection) | `PuffTouches` |

### 16.4 What it reports (Outputs)

The hit is this part's alone: neither reader judges the reach, the side or the push time again.
It is the same shared hit Ridley's tail gives (§14.4), holding only its side and push time. Its
worth is each hitter's to state: a puff's is 0 whole energy (`PuffTouches`), and production
hands that worth to samus-health with the hit.

| Output | Type | Read by |
| --- | --- | --- |
| the frame's hit | none, or a hit with its side and push time (§16.1) | samus-health, in the same frame, as the frame's impact (`Impact`), an eligible hit worth 0 whole energy: she keeps her energy and gains its protection; samus-movement, in the same frame, in its reaction step (its §12 input, the frame's hit) |
| shown | `bool`, per vent: a visible program show | drawing (C1) |
| its figure | optional `PuffFigure` with the vent's facing, selected by the held show | drawing (C1) |

### VentPlaced
- kind: mechanic.
- summary: placed with the room, each vent waits a random 1 to 32 runs before its first puff.
- params: none.
- switch: Fixed.
- The room places a vent, its placing's random number `r` → `Placed(1 + (r mod 32))`
  [ST-placed-least, ST-placed-most, ST-placed-high]
- checked: oracle (the shaft's eleven waits at placement and the last shared draw),
  constructed.

### VentInView
- kind: mechanic.
- summary: a vent runs only while it is in view, or nearly: out of view its puff stops where it
  is and touches nothing.
- params: the window: from 8 px left of the view's left edge to 264 px right of it, and from
  8 px above the view's top to 248 px below it, each end included.
- switch: Fixed.
- Inside the [actor participation window](#actor-participation-window) with a fixed
  horizontal half-width of 8 px and no bypass → the vent
  runs: it meets her and steps [ST-view-left-edge, ST-view-right-edge, ST-view-top-edge,
  ST-view-bottom-edge, ST-view-wrap]
- Otherwise → nothing of it changes, and it gives no hit, whatever it reaches [ST-out-left,
  ST-out-right, ST-out-top, ST-out-bottom, ST-out-touching]
- checked: oracle (recorded cases ST14 to ST18; every frame of rooms 3 and 2: 814 vent-runs
  out of view, the left, right and bottom edges met at 0 and 1 px past); constructed (the top
  edge, the wrap).

### VentWaits
- kind: mechanic.
- summary: its first turn starts its wait. When the wait runs out its first puff comes.
- params: the first wait from `VentPlaced`.
- switch: Fixed.
- A selected turn, `Placed(w)` → test the placed contact as usual and enter the hidden
  `Waiting(w)` without spending a run of `w` [ST-first-run, ST-placed-touched, SP-first-wait].
- A selected turn, `Waiting(w)` with `w` over 1 → `Waiting(w − 1)` [ST-wait, SP-first-wait].
- A selected turn, `Waiting(1)` → start the facing's first visible show with its authored
  figure and full hold. The first eligible puff is therefore on vent turn `w + 1`
  [ST-wait-ends, SP-first-wait, SP-replacement].
- checked: oracle (first selection, wait, and first visible show in the entry, corridor,
  and mounted rows); constructed.

### VentPuffs
- kind: mechanic.
- summary: each puff shows the facing's supplied sequence of pictures, then rests.
- params: the authored visible shows and holds. Each reference facing has seven rows
  showing its figures 1 to 7 in order, three vent turns per row.
- switch: Fixed.
- An eligible turn of the current show follows
  [TheScriptsRun](../world/world-blocks.md#thescriptsrun).
  A visible show with remaining hold above one spends one run and keeps its figure
  [ST-puff-counts, ST-hit-left, SP-authored-rows].
- With one run remaining on a visible show before the last, the same opportunity installs the
  next row's authored figure and its full hold. The order and hold are those of the supplied
  program [ST-puff-next, ST-hit-right, ST-touch-before-step, SP-authored-rows].
- With one run remaining on the last show, the same opportunity enters the hidden rest with
  its full hold (`VentRests`). The reference puff is visible for 21 eligible turns
  [ST-puff-last, ST-rest-adjusted, ST-rest-adjusted-one, SP-rest-start].
- The resulting visible show selects a `PuffFigure` in the same set for drawing and reach.
  A hidden show and the first wait give no draw. A retained show outside the view window
  keeps its figure and hold. The actor's draw opportunity still determines whether it is offered
  for drawing [ST-wait-ends, ST-puff-last, ST-out-touching, SP-authored-rows, SP-mounted].
- checked: oracle (every selected ordinary and mounted opportunity in the vent rows);
  constructed (including altered holds and figure selections).

### VentRests
- kind: mechanic.
- summary: between puffs the vent stays hidden until its next visible show.
- params: the rest, `p` = 64 runs (rule `steam_rest`), with admitted values 1 to 255.
- switch: **Parameter**, the rest (params).
- The picture program's hidden rest begins → hold it for that turn's `steam_rest` as a
  `types::program::Frames` hold [ST-puff-last, ST-rest-adjusted, ST-rest-adjusted-one,
  SP-rest-start].
- A selected turn with the hidden hold above one spends one run of the carried hold.
  A selected turn with one remaining loops to the first visible show at its full authored
  hold. A restored rest keeps its saved count even when a future rest uses a different rule
  [ST-rest, ST-rest-first, ST-rest-adjusted-counts, ST-rest-ends,
  ST-rest-ends-untouched, SP-rest].
- The reference repeating cycle uses 85 eligible vent turns, 21 visible and 64 hidden
  [ST-puff-last, ST-rest-first, ST-rest-ends].
- checked: oracle (rest entry, counting and visible return); constructed (adjusted rests
  and resuming a carried rest).

### VentProgramRestores
- kind: mechanic.
- summary: a vent resumes its saved wait or picture on the next eligible turn.
- params: the vent's facing, mount and admitted program.
- switch: Fixed.
- `Placed` and `Waiting` restore the saved first count in `1..=32`, with no active
  picture cursor. Only `Placed` supplies the invisible placed contact figure
  [SP-first-wait, SP-invalid-restore, ST-placed-touched, ST-waiting-untouched].
- A visible restore identifies the current row of the facing's program. Its on-show cursor
  has no repeat count and holds from one through that row's authored hold. Its figure comes
  from the row. A hidden rest restores on the rest show with its `1..=255` remaining
  and no repeat count, including a count above the current rest rule
  [SP-authored-rows, SP-rest, SP-invalid-restore].
- A restore preserves actor facing, anchor, and any mounted clock and draw offset.
  No turn or a skipped vent preserves the cursor and mounted state, and gives no new
  hit or mounted draw. The next selected turn reads contact from the held incoming figure
  and presents its resulting figure as usual [SP-first-wait, SP-authored-rows, SP-mounted].
- A station checkpoint, for an ordinary or a mounted vent → use the carried
  vent facing to select the program, then admit the row and hold against that program.
  The held row is a position in that facing's program, and the selected show supplies
  its own figure [SP-authored-rows, SP-mounted,
  SP-mounted-facing].
- Refuse an active cursor before a row, on the return control, or
  outside the program. Refuse a zero hold, a visible hold above the selected show's hold, a
  rest above 255, a repeat count, a settled picture or an active cursor on a placed or
  initial-wait state [SP-invalid-restore].
- A replacement population starts from each new vent's placement draw and facing, even
  if its slot was occupied by a vent before the load. Its first eligible turn starts the
  new wait [SP-replacement, P-vents-draw, P-vent-mounted].
- checked: constructed (new placement, held/visible/hidden restores, mount and invalid
  cursors).

### PuffReach
- kind: mechanic.
- summary: a puff follows its facing's sequence of figures. The last two thin
  figures still show and have no reach.
- params: the placed figure and the facing's puff figures.
- switch: Fixed.
- A visible show as the turn begins → select the program's figure for the vent's facing.
  Adjusted figures may supply several local boxes. Translate the edges of
  each by the vent's room origin modulo 65,536 on each axis and test them through
  [`EdgesTouch`](../enemy/contact.md#edgestouch). The
  turning wall's projected offset applies to drawing alone. Reference figures
  1 to 5 carry one box and figures 6 and 7 carry none
  [ST-hit-left, ST-hit-right, ST-edge-left-in, ST-edge-right-in, ST-edge-top-in,
  ST-edge-bottom-in, ST-wrap, ST-figure-6, ST-figure-7, ST-look-and-reach, SP-authored-rows].
- `Placed(w)` → use the invisible placed figure's one point at the vent's origin
  [ST-placed-touched, ST-placed-missed].
- `Waiting(w)` or `Resting(n)` → no reach [ST-waiting-untouched, ST-rest-ends-untouched].
- A turn advances the puff before drawing → the drawing uses the same content
  set with the resulting figure key. A change to a figure's pieces alone leaves
  its reach unchanged [ST-touch-before-step, ST-look-and-reach].
- checked: oracle (ST9 to ST13, both recorded touches, and the shaft cuts in the
  decode note); constructed (the edge tests, wrap and ST-look-and-reach).

### PuffTouches
- kind: mechanic.
- summary: a puff that touches her once her protection is spent hits her: she is pushed away
  from the vent and loses no energy; the frame has at most one hit.
- params: the push time, 5 frames; the hit's worth, 0 whole energy (handed with the hit to
  samus-health's `Impact`).
- switch: Fixed.
- Use [`EdgesTouch`](../enemy/contact.md#edgestouch) for the reach in the phase the vent started the
  run
  in and her body as the frame starts. For push direction, `dx` is her x less the vent's x
  modulo 65,536, interpreted as signed 16-bit.
- A run of a vent in view, its reach present, her protection 0 as the frame starts, no earlier
  vent's hit this frame, at least one of its boxes touches her body → the frame's single
  hit, push time 5, worth 0 whole energy. Side `Right` when `dx ≥ 0`, else `Left`.
  The phase advances as usual regardless of how many boxes touch
  [ST-hit-left, ST-hit-right, ST-edge-left-in, ST-edge-right-in,
  ST-edge-top-in, ST-edge-bottom-in, ST-side-level, ST-wrap, ST-placed-touched,
  ST-touch-before-step, ST-second-vent, ST-look-and-reach]
- Otherwise this vent gives no hit: she out of reach on either axis [ST-near-miss,
  ST-edge-left-out, ST-edge-right-out, ST-edge-top-out, ST-edge-bottom-out, ST-placed-missed],
  her protection over 0 as the frame starts [ST-protected-room-2, ST-protected-after-hit,
  ST-protected-one], an earlier vent's hit this frame [ST-first-vent], or no reach
  [ST-figure-6, ST-figure-7, ST-waiting-untouched, ST-rest-ends-untouched].
- checked: oracle (recorded cases ST9 to ST13: the two hits, room 3 at the left and room 2 at
  the right, and every other in-view run of the rows with no hit); constructed (each edge, the
  order of two vents, the wrap).
## 17. Part 4c-1b, his tail in flight

As Ridley takes off his tail swings loose. The swing travels from its base to its tip.
Once he hovers he can whip the tail toward Samus. Its segments stretch in turn, then
draw in as they settle. The tip hits her twice in the movie, once as he rises and once
as he hovers.

**What this part reads and leaves.** It reads the phase and position his flight supplies (§15),
her position, body and protection as the frame starts (§14.3) and the random number (§12.3).
Aiming assumes the ordinary Ceres loadout, with no missiles. Aiming when missiles
are available belongs to the round that covers that equipment.
It supplies the seven segment positions to drawing (C1), a swish request for audio (U1), and
the hit from the tip to her health and movement (§14.4). Production runs these rules
from take-off through the last hover. C1 owns the segment sprites. The retreat and
the fake retreat own their changes to the tail and to his ability to hit. The tail
reports no hit while he holds her or carries the baby off in his fake retreat.

### 17.1 What a caller can hold

A caller can set and read back the tail state in the supported phases. Before take-off,
§14.2 holds its curl. From take-off through hovering, the state also holds the following
quantities in a chain of seven segments, ordered from base to tip.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| pace | `SwingPace`, 1, 2 or 8 angle units per run | `TailFollows`, `TailSwings`, `TailSwishes` |
| mark | optional `TailAngle`, the angle the segments aim for ahead | `TailSwings` |
| swish count | `SwishRuns`, 0 to 15 runs | `TailSwishes` |
| swinging | bool per segment, whether the swing is active | `TailFollows`, `TailWhips`, `TailRecovers`, `TailSwings` |
| lag | per segment, `Counting` with a nonnegative count of angle units, or `Passed` once it has passed the swing along | `TailFollows` |
| way | per segment, `Ahead` or `Back`, the swing's direction | `TailFollows`, `TailSwings` |
| angle | `TailAngle` per segment, a 16-bit count of 256ths of a turn, increasing toward the back around the resting angle of 16,384 | `TailWhips`, `TailSwings`, `TailBends` |
| length | `TailLength` per segment, in 1/256 px, 2 px at the base, elsewhere from 0 to its cap in `TailStretches` | `TailBends`, `TailStretches` |
| stretching | bool per segment, whether it extends toward the length threshold | `TailStretches` |
| offset | per segment, x and y in signed 16-bit whole px | `TailBends` |
| place | per segment, x and y in unsigned 16-bit whole px | base only, `TailWhips`; all, output (drawing) |

A present mark is `16,128 + d` or `16,384 + d`, with `d` in 0 through 23 or
232 through 255 as in `TailWhips`. A caller supplies a mark in that range or supplies
no mark. The lag count reaches at most 30 before passing the swing. A segment can be held or
swinging while counting. A segment that passed the swing stays swinging until it settles
and starts counting again. Her position uses the same whole-pixel units as his and the
tail's places. The tail uses his position from `Flies`, before any hop. The run that selects a retreat stays
tangible and moving. Part 4c-2 owns that run, including its tail. This part uses his
phase after the phase rule, including any attack selected on that run.

### 17.2 Outputs

The seven places go to drawing in base-to-tip order. The boss turn gives Sound a
`sound::EffectOffer` for `TailSwish` on the `Usual` occasion (`TailSwishes`).
The hit is the shared event from §14.4. Her health applies the energy loss and
protection, and her movement applies the push.

### 17.3 Order that matters

On the take-off run `TailComesLoose` supplies the initial shape. The curl and swish count
use this run's random number (§12.3) and the pace before any change in pace, respectively.
A whip aims from the last run's base place. A new mark or recovery pace applies to the
same run. Segments pass the swing along and bend in base-to-tip order. Their places use
the lengths as the run starts. Their new lengths affect places on the next run. `TailHits`
uses the resulting tip and her position, body and protection as the frame starts. Its
worth is 15 whole energy and its push lasts 5 frames, as at rest.

### TailComesLoose

- kind: mechanic.
- summary: his tail starts swinging along its entire length as he takes off.
- params: starting pace 1, no mark, swish count 0. Base to tip, the initial lengths are
  2, 8, 8, 8, 8, 8 and 5 px. Angle `16,384 + 16i` for segment `i` numbered from the base at 0.
- switch: Fixed.
- He takes off → all seven segments swing `Ahead`, each counting lag from 17. Each starts
  at the resting place (§14) with offset (0, 0) and stretching false [FT-takeoff, FT-takeoff-tight]
- checked: oracle (W1); constructed (take-off with a tighter curl).

### TailFollows

- kind: mechanic.
- summary: each segment waits for the swing to reach it, then waits for its curl before moving.
- params: the curl from `TailCurls` and this run's swing pace.
- switch: Fixed.
- Swinging and counting below the curl → add the pace to its lag and keep its angle and
  offset this run [FT-lag-counts, FT-lag-edge, FT-takeoff-tight]
- Swinging and counting at or above the curl → its lag becomes `Passed` and it can
  move this run. If there is a following segment, it starts swinging this run in the
  passing segment's way [FT-takeoff, FT-passes-on, FT-lag-edge]
- Swinging and already `Passed` → it can move on this run without passing the swing again
  [FT-swing-ahead, FT-turn-ahead]
- checked: oracle (W1, W2, W16 to W18); constructed (curl and lag edges).

### TailSwings

- kind: mechanic.
- summary: each segment swings between its limits. A whip can pull a segment to a mark
  ahead, where it settles once the segment before it has settled.
- params: forward limit 16,368, back limit 16,448. Let `a` be the segment's angle and `p`
  the pace. Compare the angle differences below as signed 16-bit values after wrapping.
- switch: Fixed.
- Ready to move `Back`, `a + p - 16,448` negative → increase angle by `p`, wrapping
  at 16 bits [FT-swing-back]
- Ready to move `Back`, `a + p - 16,448` zero or positive → stop at 16,448 and turn
  `Ahead` [FT-turn-back]
- Ready to move `Ahead` → use the mark as the forward limit if there is one, else
  16,368. With a mark it starts stretching
  [FT-whip-stretch]
- Ready to move `Ahead`, `a - p - 1 - limit` zero or positive → decrease angle by `p`,
  wrapping at 16 bits [FT-swing-ahead, FT-ahead-exact]
- Ready to move `Ahead`, `a - p - 1 - limit` negative, with no mark or the preceding
  segment still swinging → set angle to 16,368 and turn `Back` [FT-turn-ahead, FT-aim]
- Ready to move `Ahead`, `a - p - 1 - limit` negative, with a mark and the segment is the
  base or the preceding segment has settled → set angle to the mark, stop swinging,
  turn `Back`, set lag to `Counting(0)` and keep the previous offset this run
  [FT-whip-settles, FT-swish]
- checked: oracle (W2, W4, W8, W9, W13, W14, W20); constructed (exact forward step and back swing).

### TailWhips

- kind: mechanic.
- summary: hovering or on an attack, he can whip his swinging tail at a spot below
  her. A chance to whip can occur even if she is far away.
- params: 128 px of horizontal reach from him, 24 px below her for his aim, and a chance
  on 16 out of 256 random values.
- switch: Fixed.
- All seven segments swinging, and he is `Hovering`, `Fireballs`, `Lunge` or `Swoop`:
  - `n mod 256` at least 240 → try mark `16,384 + d` [FT-aim-chance, FT-aim-rejected]
  - `n mod 256` below 240 and `abs(signed16(her x - his x)) < 128` → try mark
    `16,128 + d` [FT-aim, FT-reaim, FT-aim-near, FT-aim-attack]
- A mark tried and strictly below the base's angle as an unsigned number → set the
  mark to that angle and set pace 8 [FT-aim, FT-aim-chance, FT-aim-attack]
- A mark tried at or above the base's angle → keep mark and pace [FT-aim-rejected]
- No mark tried → the mark and pace stay as they were unless `TailRecovers` changes
  them [FT-chance-rising, FT-hit-rising, FT-aim-far, FT-restart, FT-lag-counts]

To obtain `d`, measure `dx` right and `dy` down from the base's last place to the point
24 px below where she began the frame. Take each as a wrapping signed 16-bit difference.
Let `u` be the integer quotient of 256 times the low eight bits of the lesser magnitude
divided by the low eight bits of the greater magnitude, then divided by 8 again, discarding
the remainder at both divisions. With zero divisor, the first quotient is 65,535.
Compute the bearing below mod 256. Directly down has bearing 0, directly right 64.

Cells: `x` and `y` denote `dx` and `dy`; `u` is the quotient above.

| Magnitudes | x ≥ 0, y ≥ 0 | x ≥ 0, y < 0 | x < 0, y ≥ 0 | x < 0, y < 0 |
| --- | --- | --- | --- | --- |
| `abs(y) >= abs(x)` | `u` | `128 - u` | `-u` | `128 + u` |
| `abs(y) < abs(x)` | `64 - u` | `64 + u` | `192 + u` | `192 - u` |

- Bearing 24 through 231 inclusive → use `d = 232` [FT-clamp-24]
- Otherwise → use the bearing as `d` [FT-bearing-0, FT-bearing-1, FT-bearing-2, FT-bearing-3, FT-bearing-4,
  FT-bearing-5, FT-bearing-6, FT-bearing-7, FT-bearing-zero, FT-clamp-23]
- checked: oracle (W5, W6, W8, W9, W12); constructed (chance, aim edges, bearing rows and
  zero divisor, attack hand-over).

### TailRecovers

- kind: mechanic.
- summary: when all segments settle, a new swing starts from the base.
- params: her x threshold, 112 px.
- switch: Fixed.
- Every segment held as the run starts → the base swings in its current way, clear the mark,
  and set pace to 1 if her unsigned x is below 112, otherwise 2 [FT-restart, FT-restart-slow]
- checked: oracle (W15); constructed (the lower side of the threshold).

### TailStretches

- kind: mechanic.
- summary: a whip stretches the tail, then the segments draw in again until they reach
  their resting lengths.
- params: growth 240 and shrinkage 128, in 1/256 px. The stretch threshold is 12 px. Base
  length is fixed. The remaining segments' caps are 24, 24, 22, 22, 18 and 5 px. Their
  resting thresholds are 8, 8, 8, 8, 8 and 5 px.
- switch: Fixed.
- A segment after the base, stretching after its swing → add 240 to length in 1/256 px, stopping at
  the segment's cap [FT-whip-stretch, FT-stretch-caps]
- A segment after the base, stretching after its swing and already longer than 12 px → clear stretching
  for future runs, with this run's growth still applied [FT-stretch-past, FT-stretch-edge]
- A segment after the base, without stretching and above its resting threshold
  → subtract 128, even when that takes it below the threshold [FT-shrink, FT-shrink-edge]
- A segment after the base, without stretching and at or below its resting threshold →
  keep length [FT-shrink-stops, FT-shrink-edge]
- The base's length update → keep both its length and the stretching state left by its
  swing [FT-whip-stretch, FT-stretch-caps]
- checked: oracle (W9 to W11, W19); constructed (caps, threshold and undershoot).

### TailBends

- kind: mechanic.
- summary: the curve of the tail comes from linking the offsets of its seven segments.
- params: the tail's anchor is 32 px right and 16 px down from his position before a hop.
- switch: Fixed.
- A segment outside the lag wait and not settling this run → replace its offset with
  `(floor(S(b) * l / 256), floor(S(b + 64) * l / 256))`. Here `l` is the whole part
  of the length in px, `b` is its new angle plus the preceding segment's new angle
  (base uses its own angle only), and `S(k) = trunc(256 * sin(2π * (k mod 256) / 256))`,
  truncated toward zero [FT-takeoff, FT-swing-ahead, FT-hop, FT-hit-rising]
- A run → put the base at the anchor plus its offset, and each following segment at
  the preceding segment's place plus its own offset. Both coordinates wrap mod 2^16
  [FT-hop, FT-whip-settles, FT-lag-counts, FT-hit-hovering, FT-place-wrap]
- checked: oracle (W1 to W3, W6, W13, W16, W21); constructed (coordinate wrapping).

### TailSwishes

- kind: mechanic.
- summary: while the tail swings fast, it makes a swish every sixteen runs.
- params: pace threshold 8, period 16 runs.
- switch: Fixed.
- Pace below 8 as the run starts → set count 0 [FT-lag-counts]
- Pace at least 8 as the run starts and count below 15 → add 1 [FT-whip-stretch,
  FT-restart, FT-swish-next]
- Pace at least 8 as the run starts and count 15 → offer the whip's swish and set
  count 0 [FT-swish, S-swish-and-cry]
- checked: oracle (W9, W14 to W16); constructed (the run before the swish).

## Part 4c-4, the self-destruct warning

The room returns in `WarningReady`. [WarningTakesHisPlace](#warningtakeshisplace) selects
the ordinary run on which the warning begins.
The warning owns its words and colours and the single start of the escape. Its owner
is `actors::warning`. The imported English lettering and Japanese subtitle delay
follow
[the shared program rules](../world/world-blocks.md#thescriptsrun).

**Reads.** Through `actors::warning::WarningInputs`, the room scheduler supplies ordinary
runs, the count of finished frames at the start of each run and whether a door passage
is active. The fade's steps taken come from the passage's fade by `FadeStepsTaken` (§9),
as the shaft's lights read them. The file supplies `types::options::Language` when the
heading hold ends. The room supplies the current foreground colours and checked warning art.

**Leaves to others.** The music offer uses the warning sender row in
[the music request](../audio/audio-music-request.md#the-senders-rows) and `sound::MusicRequest`.
The stroke comparison ends at the producer's `actors::warning::WarningStroke` offer.
[Run progress](../run/run-progress.md) receives `session::progress::Report::Defeated` for the Ceres
MainBoss in the reference rules. Room loading reads the selected progress key as Ridley defeated.
[The countdown](../interface/interface-hud.md) receives `hud::StartTime` and owns its wait,
ticks, display and place.
`LockedIn`, `GetawayWalls` and `EscapeShakes` consume `actors::population::stage::Stage`.
[Door passage](../world/world-doors.md) owns the change of room and showing the stopped countdown
in transit. Drawing applies `actors::warning::picture::WarningPictureUpdates` over the
existing room layers. Samus continues her ordinary play.

### What a caller can hold

| Quantity | Type and units | Read by |
| --- | --- | --- |
| the warning | `WarningPhase` with `WarningReady`, `SettingArt`, `Heading`, `SubtitleWait`, `Typing`, `EscapeReady` or `Escape` | the warning entries |
| art progress | `WarningArtProgress` in `SettingArt`, the number of ordinary runs already spent loading art, from 1 to one less than the schedule length | WarningArt |
| heading hold | ordinary runs left, 1 through 128 in `Heading` | WarningHeading |
| subtitle progress | a `types::program::Cursor` in `SubtitleWait`, with positive ordinary runs until placement | WarningHeading |
| English typing | a `types::program::Cursor` in `Typing` or `SubtitleWait`; a live show names the most recently consumed cell and remaining ordinary runs | WarningTyping |
| early-end rest | ordinary runs left before the next completion opportunity, from the program’s terminal rest down to 0 in `Typing` | WarningTyping |
| heading glow | a `types::program::Cursor` on one of sixteen single-turn colour looks numbered 0 through 15 | WarningGlow, drawing |
| warning picture | loaded art, current warning colours and the text cells written so far, carried by drawing | output |
| current foreground colours | two pairs of existing room colours, one for each warning text palette | WarningArt |
| current language | English or Japanese subtitle enabled | WarningHeading |
| qualified run and glow conditions | ordinary room run and passage activity are booleans. The fade's steps taken are 0 to 14 (`FadeStepsTaken`): a palette fade is active while they are over 0. The count is in finished frames, wrapping at 65,536 | all entries, WarningGlow |
| warning content | immutable checked art schedule, heading cells, English lettering and Japanese subtitle programs, sixteen ordered glow palettes | WarningArt, WarningHeading, WarningTyping, WarningGlow |
| escape start | stage `Escape`, Ceres boss defeat, countdown start at the selected time (1:00.00 under the reference rules) | doors, walls, quake, run progress, countdown |

The caller can set, read and restore the phase and its progress, the glow, and the
current picture. A fresh room starts at glow look zero. The art schedule loads
countdown sprite art, foreground text art and the returning door art over
successive runs. Each run can carry several updates. Content names the destination within the appropriate sprite or background
sheet and the exact cells it replaces. The schedule is built from the content's batches
(`WarningSchedule`); the room's has fourteen runs. Runs one through six update the
countdown sprite sheet. Run seven finishes that sheet and begins foreground
text art. Runs eight through eleven continue and finish the foreground text art.
Runs twelve through fourteen load the door art. The final run places the
heading after the last door batch.
Drawing applies the named updates in order and preserves the rest of each sheet.
The schedule is checked before use. The first run and each subsequent art run have
at least one update. Each update fits its named sheet and has complete tiles.
The checked heading and subtitle cells refer to tiles available by the end of
this schedule. The English cells refer to the same prepared foreground art.

Text updates are foreground tile cells. The heading uses palette 6 at high priority.
The English letters use palette 5 at high priority. The subtitle uses palette 7 at
high priority. For the station's content, `EMERGENCY` starts at column 11, row 6.
The three English lines start at column 5 on rows 8, 10 and 12. They read
`SELF DESTRUCT SEQUENCE`, `ACTIVATED EVACUATE` and `COLONY IMMEDIATELY`.
A blank cell in the English text consumes time and leaves its underlying tile in
place. The Japanese subtitle occupies four tile rows beginning at column 10,
row 20. Its first two rows are twelve tiles wide and the other two are eleven.
The importer supplies positioned English shows, each with an optional glyph and a hold
in ordinary runs, with stroke offers timed to audible shows. The Japanese subtitle has
a delay and places its rows together on expiry. Glyphs and subtitle rows fit the foreground
plane and use the prepared lettering. The English program has at least one cell and ends. Its
content gives the number of quiet runs
from an early ending to the following completion opportunity, as a separate terminal rest.
The shipped content has 58 English cells, including four blanks, and a terminal rest of two runs.

A cell hold is `types::program::Frames`, from 1 through 65,535 ordinary runs. It includes
the cell's first run. A zero number of additional waiting runs, as at the first shipped
cell, gives a hold of one. The last cell follows the same positive range. The terminal rest
is a count of additional ordinary runs from 0 through 65,534. It is distinct from the last
cell hold and allows one following completion opportunity within the positive program range.
A zero terminal rest gives that opportunity on the next ordinary run. The subtitle delay
is from 1 through 65,535 ordinary runs, including the run that places it. A one-run delay
places the subtitle on the first ordinary run after heading expiry. The English route
has no subtitle delay.

The English start stands before its first cell. An active cell cursor belongs to its
admitted program and has 1 through that show's full hold left. A waiting subtitle has
1 through its admitted delay left, and an early-end rest has 0 through its admitted
terminal rest left. Restore those progress values with the same content and the
already placed tiles.

Drawing retains placed cells and their palette assignments when their colours
change. It uses the ordinary foreground scroll and layer priority. A door passage
can fade the room and carry the countdown display while the warning itself rests.
Restore the drawing state alongside the phase and glow so already written cells
and art remain present. The room load owns disposal of the previous room's picture.

### WarningSchedule

- kind: mechanic
- summary: the warning's art arrives over successive runs: the clock's sprites first, then the
  lettering and the doors, the two sheets meeting on one run.
- params: none. The batches are content: the clock's sprite batches in order, at least one,
  and the foreground batches in order, the lettering's then the doors', at least one.
- switch: Fixed
- Each sprite batch but the last → one run of its own, in order [WS-station, WS-two-sprites,
  WS-recorded]
- The last sprite batch → the next run, followed on that same run by the first foreground
  batch [WS-station, WS-one-each, WS-two-sprites, WS-one-sprite, WS-recorded]
- Each foreground batch after the first → one run of its own, in order [WS-station,
  WS-one-sprite, WS-recorded]
- So `n` sprite batches and `m` foreground batches take `n + m − 1` runs: the station's seven
  and eight take fourteen. `WarningArt` applies run `k`'s batches on the warning's `k`-th art
  run.
- checked: oracle (`chain-any-0006-E0B5` cuts 1271 to 1284, WX1 to WX14); constructed.

### WarningArt

- kind: mechanic
- summary: restore the colours and load the art used by the warning and clock.
- params: `music`, the Ceres track `escape` (reference) or `station_theme`.
- switch: **Parameter**, the track offered on the last art run.
- `WarningReady` on a run → copy slots 1 and 3 from foreground palette 0 into
  the same slots of the heading’s tile set (6 in the station). Copy slots 1 and 3 from
  foreground palette 1 into the same slots of the English text’s set (5 in the station).
  The glyphs use those same owners. These separate writes preserve slot 2. Keep their
  other colours and the glow look. Apply the first scheduled art updates and count the run
  [WX-first, WX-one-art-run].
- `SettingArt` on a run → apply the next scheduled art updates and count the run
  [WX-art, WX-overlap].
- An art run with further runs in the schedule → `SettingArt` with the count
  just reached [WX-first, WX-art, WX-overlap].
- The final art run → place the heading, enter `Heading` with 128 runs left and make the
  `WarningArt` track offer with the usual music delay [WX-heading, WX-one-art-run,
  WX-authored-music].
  [Music sender rows](../audio/audio-music-request.md#the-senders-rows).
- checked: oracle (WX1 through WX14), with constructed art in vectors.

### WarningHeading

- kind: mechanic
- summary: the heading holds before the warning text begins.
- params: the subtitle program places all four rows on its 32nd ordinary run in the station.
- switch: Fixed
- `Heading` with more than one run left → spend one run [WX-hold, WX-record-hold].
- `Heading` expires, English → enter `Typing` with the English program ready to show
  its first cell on the following ordinary run [WX-english, WX-record-typing-ready,
  WX-program-english].
- `Heading` expires, Japanese subtitle enabled → enter `SubtitleWait` with the same
  English start and arm the full subtitle delay. Count its first run on the following
  ordinary run [WX-japanese, WX-program-subtitle, WX-program-subtitle-first].
- `SubtitleWait` on an ordinary run while the subtitle delay holds → keep the subtitle
  absent and allow English typing to take its run [WX-subtitle-wait, WX-short-text,
  WX-program-subtitle].
- The subtitle delay expires on an ordinary run → place all subtitle rows and finish the
  subtitle program. English typing also takes its run [WX-subtitle, WX-subtitle-with-end,
  WX-program-subtitle, WX-program-subtitle-first].
- checked: oracle (WX15 through WX16). Japanese timing is original only, with constructed
  vectors.

### WarningTyping

- kind: mechanic
- summary: the English letters appear one at a time, with audible strokes on the marked shows.
- params: the English program has a timed show per positioned cell, stroke offers on
  audible shows and an end. An authored glyph's show determines whether it offers a stroke.
  In the station the first cell holds for one run and each later cell holds for three.
  The first printed letter is silent and every second printed letter is audible there.
  The station's alternation counts printed letters only.
- switch: Fixed
- `Typing` or `SubtitleWait` on an ordinary run → run the English program once when
  it is live. A continuing hold produces no glyph or stroke [WX-rest, WX-record-rest,
  WX-program-english].
- A glyph show begins → place its tile at the show's position. An audible show offers the
  warning stroke in the second effects channel with a queue limit of three on that same run
  [WX-first-letter, WX-second-letter, WX-last, WX-program-english].
- A blank show begins → keep the underlying cell and spend the blank's full hold. A blank
  contains no stroke offer. A new row's first cell follows the previous cell's hold
  [WX-blank, WX-last, WX-program-english].
- The English program ends with no subtitle wait active after this run's subtitle step →
  enter `EscapeReady`. This includes the run that places the subtitle [WX-finished,
  WX-subtitle-with-end, WX-program-english].
- The English program ends with the subtitle wait still active after this run's subtitle
  step → cancel the subtitle and spend the program’s terminal rest in `Typing` without glyph
  or stroke. Each ordinary run with a positive rest spends one run. The next ordinary run
  after the rest reaches zero enters `EscapeReady` [WX-short-text, WX-short-text-rest,
  WX-program-short, WX-program-zero-rest].
- checked: oracle (WX17 through WX19), with constructed text in vectors.

### WarningGlow

- kind: mechanic
- summary: the heading changes colour in a sixteen-look cycle.
- params: none
- switch: Fixed
- An ordinary run starting in `Heading`, `SubtitleWait`, `Typing`, `EscapeReady` or `Escape`,
  finished-frame count divisible by four, the fade's steps taken 0 and no passage
  active → advance the look by one mod 16 and replace slots 1 through 3 in
  the heading’s tile set with that look’s colours
  [WX-glow, WX-wrap, WX-start, WX-subtitle-wait, WX-subtitle].
- Any other run → keep the glow and issue no glow palette update
  [WX-heading, WX-hold, WX-fade, WX-fade-last, WX-passage, WX-stopped].
- checked: oracle (WX15 through WX22); original only for the palette fade and
  Japanese wait cadence, with constructed vectors.

### WarningEnds

- kind: mechanic
- summary: once the warning finishes, the escape begins on the next run.
- params: `countdown_seconds`, a whole-second integer from 0 through 5999, default 60.
  The bound is the HUD start-time range from 0:00 through 99:59.
- switch: **Parameter**, the initial countdown time and the shared encounter progress key.
- An ordinary run starting in `EscapeReady` → enter `Escape`, set the station
  stage to `Escape`, report defeat at the selected [progress key](#populationstage) and start
  the countdown at `(countdown_seconds div 60, countdown_seconds mod 60)` minutes and
  seconds [WX-start, WX-authored-countdown, WX-authored-zero, WX-authored-limit,
  WX-authored-progress]. Zero issues a start at 0:00. The HUD applies its ordinary
  [start](../interface/interface-hud.md#countdownbegins), wait and expiry rules.
  Run Progress receives the [defeat report](../run/run-progress.md#bossesdefeated).
- An ordinary run starting in `Escape` → keep `Escape` and issue no new start
  or defeat [WX-escape].
- A cut without an ordinary room run → retain warning phase and progress and
  issue no art, text, palette, sound, stage, progress or start request [WX-stopped,
  WX-record-stopped, WX-program-english, WX-program-subtitle, WX-program-short].
- checked: oracle (WX19 through WX22), with constructed continuation cases.

### Order that matters

The last flyby run leaves `WarningReady` and the room picture intact. The reference warning
starts loading on the next ordinary run. The delayed replacement starts loading one eligible
turn later. The heading appears and the music is offered
on the last art run. The hold and glow start on the following ordinary run.
Leaving the heading arms the first English cell for the following ordinary run in
both languages. Read the language on that heading expiry. The armed subtitle keeps its
own progress across later language inputs [WX-program-subtitle, WX-program-short].
The Japanese subtitle appears during English typing. On the
run that places the subtitle, its four rows are applied before that run's
letter update. `WarningGlow` uses the phase at the start of the run.

`EscapeReady` still has stage `Getaway`. On the following ordinary run the
stage reaches the room actors and quake before they finish. The defeat and
countdown start reach progress and the countdown in that same frame. Ordinary
play ticks the countdown by its own rules. Play that requests a passage still
runs the clock on the request cut. The passage keeps the clock state and owns
when to show it. It can omit the clock sprites on its first step and draw the
held time on the next step, as it does for this room. The warning
stays in `Escape` until the room is replaced.

### EncounterAdmission

- kind: mechanic
- summary: select checked rules for the encounter before it begins.
- params: none.
- switch: none.

The reference encounter uses immutable defaults. A caller may supply authored encounter rules
before admitting an encounter. Keep the selected rules through held passes, restore, escape
activation and later population placement in the same run. The reference rules are used when
no override is supplied. A warning definition uses the existing warning art, heading, text and
glow inputs and existing phase flow. [WarningSchedule](#warningschedule) checks the ordered
sprite and foreground art. Definition names are unique within the supplied encounter. The
shipped reference definition is immutable. Constructed paired fixtures supply their own common
art inputs when exercising the same selection.

The caller supplies the same admitted rules and content at restore, including the same resolved
definition identity. Saved encounter state carries replacement progress. Restore checks it against
those rules and the restored head.

- A fresh preplay candidate uses the only supported trigger, `WarningReady` at the existing
  head slot, one of the two replacement timings, names a supplied Warning definition, and
  selects a supported Ceres track (`escape`
  or `station_theme`), and supplies a countdown and progress key in range → admit it when
  the slot and references are available.
- A missing or incompatible definition, duplicate name, unavailable head slot for the
  replacement, unsupported trigger or successor family, immediate replacement cycle, absent
  named track in the admitted set, or value outside the countdown or progress-key boundary
  → refuse the candidate with the validation reason before publication. Validate prospective
  rules independently of any live checkpoint. Keep any existing live run with its previous
  rules, resolved definition, replacement, art, countdown and progress state
  [E-authored-rejections].
- Admission accepts only the existing Ridley-to-Warning replacement. A Warning has no
  replacement on admission or its first turn, so there is no immediate chain to follow.
  The final art turn may offer music and place the heading. Only the existing
  `EscapeReady` turn starts the countdown and reports defeat.
- checked: constructed (E-authored-rejections, S-authored-successor).

### Supported boundary

The played acceptance scope uses the two recorded English routes. A production
request with the Japanese subtitle enabled is Unsupported before any warning
updates unless the imported subtitle and that route have been qualified.
English admission needs the complete common art schedule, heading, English lettering
program and glow looks. The station importer admits the shipped three-row text format with
its opening pace and terminator. The model also takes checked programs with different
holds and terminal rests. Japanese admission also needs the subtitle program and its art. The
caller checks the content when admitting
a fresh or restored warning. Absent or incompatible art for the admitted
language, an unestablished run opportunity, or a restore without complete
warning and drawing state is Unsupported.
The pure warning rules include the Japanese hold and positioned subtitle for
checked content. The door and countdown handoff uses their existing qualified
room and passage paths. Prior to a passage, a restored `Escape` also needs
the actual countdown state, the incoming finished-frame count and the room
actors' state. A passage restore additionally needs the passage owner's state.

## 18. The overlay in the shaft

The shaft places the overlay at every stage, at the head of its actors. The
whole door above the elevator is its figure. The shaft also places its separate
door actor, which can become the escape wall. The overlay has no movement
block, touch hit, or shot response. The caller supplies the overlay's ordinary
actor opportunity, including while the colours come up in the passage.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Overlay phase | `Opening`, `Rumbling` with its counts and next point, or `Hidden` | OverlayStands, OverlayRumbles |
| Picture | Fresh entry, held show and remaining `types::program::Frames`, or retired | OverlayPicture, OverlayPictureRestores |
| Picture content | Supplied visible figure identity, positive hold in offered turns, and loop | OverlayPicture, OverlayPictureRestores |
| Anchor | Whole room pixels from placement | OverlayAppears, OverlayPicture, OverlayRumbles |
| Stage | `Stage` (§1.3), as the turn reads it (`StageAsLeft`) | OverlayAppears, OverlayStands, OverlayRumbles |
| Rumble turns | Whole overlay turns remaining, 0 through 48 | OverlayRumbles |
| Time to next burst | Whole overlay turns, 0 through 4. Zero is due on this turn | OverlayRumbles |
| Next burst point | One of four points near the anchor, in their order below | OverlayRumbles |
| Light inputs | The frame count and whether the palette fade has taken a step | BeaconCycles, PlatformTurns |
| Burst random number | One shared random draw, read when a burst is due | OverlayRumbles |
| Burst intent | `Smoke` or `SmallExplosion`, with centre in whole room pixels | The dust and explosion player |
| Start rotation | An event at the end of the rumble | The shaft's rotation |

`Opening` lasts from placement to the first escape turn. `Rumbling` holds
the counts and the next point. `Hidden` still receives turns for the lights.
The burst points in order, relative to the anchor, are `(2, 12)`,
`(-2, 22)`, `(0, 4)`, and `(-4, -8)` px.

### OverlayAppears

- kind: mechanic.
- summary: the shaft prepares the overlay as its actors arrive.
- params: the overlay anchor, tiles and picture are content.
- switch: Fixed.
- Placement enters `Opening` at the fresh clip entry with no figure. Request
  the overlay's tile upload and apply `TheDoorsColours` for the stage. Calm
  uses the calm colours. Getaway and Escape use the escape colours
  [C-overlay-placed, C-overlay-placed-calm, OP-placement].
- The overlay remains the head occupant alongside the door actor.
  Replacement by a room population can create a fresh overlay
  [OP-placement, OP-finish].
- checked: oracle (calm arrival, escape passage and stage control), constructed.

The overlay's tiles use the sprite plane. The platform's looks write only
their low part of the affine room tilemap. The renderer and platform own
transfers and when the prepared picture appears.

### OverlayStands

- kind: mechanic.
- summary: before the escape the shaft's door stands whole, and the lights run on its turns.
- params: none.
- switch: Fixed.
- A turn in `Opening`, the stage `Calm` or `Getaway` → take one turn of
  `BeaconCycles` and `PlatformTurns` and offer the picture its turn. Keep
  `Opening`, with no burst, sound or rotation request
  [C-overlay-stands, C-overlay-stands-faded, OP-picture].
- checked: oracle (the shaft's calm turns and a Getaway stage control), constructed.

### OverlayPicture

- kind: mechanic.
- summary: the supplied show gives the overlay's figure from its first turn until the rumble hides
  it.
- params: one visible show, its positive hold and a return to that show.
  The reference uses the whole overlay figure held for one turn.
- switch: Fixed.
- An offered turn that leaves the phase `Opening` or `Rumbling` runs the clip
  once. The first turn enters the show at its full authored hold. With more
  than one turn left, spend one and keep the figure. With one left, enter
  the show again at its full authored hold on that turn
  [OP-picture, OP-rumble, OP-supplied-figure].
- Give the shaft's figure receipt the selected figure identity and the
  whole-pixel anchor. The shaft's drawing owner still applies its
  opportunity, view, shake and composition rules
  [OP-picture, OP-supplied-figure].
- Without an offered turn, preserve the picture and phase. A publication
  can still present a prepared figure. The hide action takes precedence
  over advancing the show, and later hidden turns carry no picture
  [OP-picture, OP-finish].
- checked: oracle (calm and escape shows, held cuts, and altered hold and
  figure controls), constructed.

### OverlayPictureRestores

- kind: mechanic.
- summary: a saved overlay continues its picture with its existing phase against the supplied clip.
- params: the admitted clip, overlay phase, anchor and actor clock.
- switch: Fixed.
- A fresh picture is the clip's start cursor and is admitted with the
  placed phase `Opening` and placement clock. A held picture is on the
  supplied show, with one through its authored hold and no repeat count.
  It is admitted with `Opening` or `Rumbling`. The row supplies its figure
  identity. `Hidden` carries the retired projection with no active
  cursor [OP-restore, OP-finish].
- Refuse a cursor on a return or outside the clip, a misplaced before
  cursor, zero or excessive remaining hold, and a repeat count. Refuse
  fresh with `Rumbling` or a used placement clock, retired with a
  visible phase, and any active cursor with `Hidden`
  [OP-invalid-restore].
- A restored show continues from its saved hold on its next offered turn.
  The phase, anchor and actor clock resume with it. A held cut preserves
  them. A restored hidden overlay still supplies lights on later turns
  [OP-restore, OP-finish].
- checked: constructed (fresh, active, retired and refused restores) and
  oracle (carried suffixes across the phase and publication boundaries).

### OverlayRumbles

- kind: mechanic.
- summary: the door rumbles, then the overlay disappears and the shaft can rotate.
- params: 48 rumble turns, five turns between bursts, smoke for a draw below 16,384.
- switch: Fixed.
- A turn in `Opening`, in the escape → take one turn of `BeaconCycles` and
  `PlatformTurns`. Start `Rumbling` with 48 turns, next burst due and the
  first point selected. The picture receives that turn
  [C-overlay-first, OP-rumble].
- A turn in `Rumbling` with turns left and time left to the next burst → subtract one
  from both counts [C-rumble-waits, OP-rumble].
- A turn in `Rumbling` with turns left and a burst due → subtract one from turns left.
  Draw once from the shared random sequence and ask for smoke below 16,384 or a small
  explosion otherwise, at the next point. Ask for the explosion sound with queue limit 6.
  Wait 4 turns and move to the next point, wrapping after the fourth
  [C-rumble-smoke, C-rumble-burst, OP-rumble].
- A turn in `Rumbling` with no turns left → `Hidden`. Retire the picture
  and ask the shaft to start rotating [C-rumble-finishes, OP-finish].
- A turn in `Hidden` → step the lights [C-hidden-lights, OP-finish].
- checked: oracle (the shaft's entry and completed rumble), constructed.

The lights pause through the rumble, including its final turn. A burst is a
request to the effect player, which controls the slot, picture and lifetime.
The sound sender controls whether the sound can enter its queue. A cut
without an actor turn preserves the overlay and spends none of its counts.

## 19. The shaft tilts and Samus reaches the elevator

Room setup supplies the first affine matrix, the pivot and the first sample and hold.
The [overlay](#18-the-overlay-in-the-shaft) gives the room the event that lets it
start turning. The shaft takes its turn after Samus's movement and the room's
actors. The display consumes the affine view. The elevator scene consumes the
arrival once, and the shaft keeps taking turns while that scene runs its hold
and fade.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Shaft turning | A boolean, set by the end of the rumble | ShaftTilts, ElevatorReached |
| Next sample | One position in the ordered tilt track and a direction along that track | ShaftTilts |
| Hold | Whole shaft turns before the next sample can be used | ShaftTilts |
| Tilt track | At least two samples. Each gives a hold in turns, a diagonal and a cross term in signed 8.8 | ShaftTilts |
| Matrix | Four signed 8.8 entries in A, B, C, D order | The display and the mounted vents |
| Samus's centre | Whole room pixels after her movement, x then y | ElevatorReached |
| Vertical speed | Signed speed after her movement, fractional part included | ElevatorReached |
| Her facing | Facing after her movement | ElevatorReached |
| Earlier pose | The exact earlier pose used for appearance transitions. The reach distinguishes the two destination poses and treats every other pose as `Other`. | ElevatorReached |

Cells: the low and high ends of the track are the first and last samples.
The direction describes the next sample's turn along the track. The caller
can restore the hold, the next sample and the current matrix independently.

### ShaftTilts

- kind: mechanic.
- summary: the shaft follows the same tilt track back and forth.
- params: the ordered track is content.
- switch: Fixed.
- A shaft turn before the rumble's end → hold the setup view [C-tilt-waits].
- The first shaft turn after the overlay asks to turn → enable turning and use
  the same count and sample decisions as later turns [C-tilt-starts].
- A turning shaft with a hold above zero → decrement the hold [C-tilt-holds].
- A turning shaft with a hold of zero → show the next sample's matrix
  `[diagonal, cross, -cross, diagonal]` and take its hold. Advance one place
  along the track. When the new next sample reaches an end, set its direction
  toward the other end [C-tilt-samples, C-tilt-upper, C-tilt-lower].
- checked: oracle (the shaft's turn and its last cut before blackout), constructed.

The turn that enables rotation uses the hold seeded by room setup.
The view keeps the same pivot. An interrupted cut can contain the shaft's
completed turn before the scene has finished its work.

### ElevatorReached

- kind: mechanic.
- summary: Samus reaches the elevator when she settles near its middle.
- params: x range (112, 144], y range [75, 128), in whole room pixels.
- switch: Fixed.
- The shaft is turning during ordinary play, her centre is in both ranges and
  her vertical speed is zero → request the elevator scene. Choose the standing
  pose for her side, using the right pose for a centred facing. Cancel pending
  pose changes and lock her. Give the scene a hold of 60 turns and start both
  its fade values at zero [R-reaches-elevator, C-elevator-right].
- If the earlier pose equals the selected standing pose, preserve the
  current animation frame and remaining count [C-elevator-standing, C-elevator-centred].
- If the earlier pose differs, ask Samus appearance to start the selected
  standing clip [R-reaches-elevator, C-elevator-right].
- checked: oracle (the shaft's elevator reach), constructed.

The reach reads the position after motion. It leaves that position where it
was. The shaft can publish a new matrix on the reach turn. The scene's
hold and fade keep the shaft live and do not ask for another reach.


## 20. Steam on the tilting shaft wall

The shaft's mounted vents blow left or right. A leftward mounted vent uses
the leftward vent's wait and puff. A rightward one uses the rightward wait and puff.
The mount's position, the view test and the reach for contact all use the room
grid. Drawing follows the tilt and applies the projected offset to the mount.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Mount | Room anchor in whole pixels, and whether it turns with the shaft | VentDrawFollowsShaft, VentInView, PuffTouches |
| Shaft view | Pivot in whole pixels, and diagonal and cross terms in signed 8.8 before the vent's turn | VentDrawFollowsShaft |
| Offset | Signed whole pixels x and y, carried from the previous view turn | Drawing |
| Mounted vent participation | `Ran` or `Skipped` for this offered actor turn | output to C1's [ActorShake](../enemy/enemy-interactions.md#actorshake) and [ShaftActorDraw](../enemy/enemy-interactions.md#shaftactordraw) |

Each mounted vent starts with zero offset. The puff stays anchored for contact
even while the apparent origin moves. Drawing uses the offset with the regular
puff figure, leaving the figure and its hold to the vent's regular turns.

### VentDrawFollowsShaft

- kind: mechanic.
- summary: the graphic's anchor follows the room's picture when a mounted vent runs.
- params: the affine view from the shaft's turn.
- switch: Fixed.
- A mounted vent runs with its anchor `(x, y)`, pivot `(p, q)`, diagonal `d` and
  cross term `s` → put its drawing offset at
  `(floor(d * u / 256) + floor(s * v / 256) - u, v - floor(-s * u / 256) - floor(d * v / 256))`,
  with `u = x - p` and `v = q - y` [C-vent-offset, C-vent-identity].
- A mounted vent waits out a turn → keep its drawing offset [C-vent-keeps-offset, SP-mounted].
- checked: oracle (all shaft vent opportunities to the last room turn), constructed.

Each product rounds down before the additions and subtractions. The vent reads
the view it starts with. On a turn where the shaft picks a new sample, that sample
can be available to a vent on its next turn. The drawn offset is independent of
the room coordinates used for movement contact.

### MountedVentParticipation

- kind: output.
- summary: a mounted vent can take its turn with its puff hidden and no touch.
- params: none.
- switch: Fixed.
- A mounted vent receives an actor turn and passes `VentInView` → report `Ran` together
  with any touch. Report `Ran` even when there is no shown puff or no opportunity for
  contact [C-mounted-hidden-ran, C-mounted-shown-ran, R-mounted-first-turn].
- A mounted vent receives an actor turn and fails `VentInView` → report `Skipped` with
  no touch. Its phase and projected offset hold, even if it still has a puff from an
  earlier turn [C-mounted-outside-skipped, R-mounted-first-outside].
- A cut offers no actor turn → the vent has no new turn result and the recipient
  spends no turn on it [R-mounted-held, SP-mounted].
- checked: oracle and constructed.

## 21. Ridley's ordinary fight picture

At first the baby and the door are drawn ahead of the room's actor layers.
When Ridley's body begins to fade in, his tail and wings precede those layers,
his body occupies its actor layer, and the baby and door follow the layers.
The tail tip turns as the last two links swing. His wings beat faster when he
flies up.

B8 supplies the ordinary wings' look and the tail's drawing intent. It reads
Ridley's animation opportunity, his facing and speeds, his tail's places
and angles. The actor framework supplies accepted shots and the hurt-colour
cycle. The body and baby retain their existing look and position outputs. The door retains
its own position, phase and quake response. Imported actor art (AF3) owns the
maps. The room renderer and exact encoding own projection, clipping, allocation
of sprite slots and publication. Samus and weapons keep their own draw
producers. The flyby in §16 has its own art and beats. This part replaces no
ordinary wing model.

### 21.1 State and outputs

| Quantity | Type and units | Read by |
| --- | --- | --- |
| ordinary wing clock | `FightWings` with a `WingBeat` numbered 0 through 9 and a remaining count of 0 through 32 beat units | WingsBeat, FightParts |
| post-move speed | x and y from §15, in signed 1/256 px per run, after bounds and before the take-off figure changes | WingsBeat |
| visibility and facing | animation opportunity and tail visibility as booleans; facing left, front or right | WingsBeat, FightParts, FightPictureOrder |
| current hurt colours | `FightFlash` reads remaining hurt frames, accepted shots in contact order and the current turn of the shared four-run flash cycle | FightParts |
| hurt refresh | optional new remaining hurt frames after accepted shots, before the actor timer spends its run | output, actor framework |
| tail tip look | `TailTipLook`, a direction in sixteenths of a turn, numbered from down toward right | output, actor drawing |
| wing and tail intents | wing beat, facing and whole-pixel anchor when drawn; seven tail positions in whole px in tip-to-base draw order and the tip look when drawn; a normal or hurt colour selection shared by both | output, actor drawing |
| baby and door placement in the room picture | `FightPictureOrder`, either before the room layers or after them; ordinary baby availability | output, room drawing |

A caller can restore any wing count with any beat in its range. The count
and beat hold across a pause and stay independent of the flyby. The normal
colour selection is the default. Early parts read the cycle turn that the
actor layers will read later in the same room run.

### 21.2 Order that matters

On the run the body starts fading in, the ordinary wings can already beat.
They read the speed after the body's move. The tail and wings use the anchor
before any take-off hop. The baby also uses its existing pre-hop anchor.
The body uses its look and position after the take-off figure changes. The
run the figure springs into the air still shows the wing beat of the stationary
speed. The next run reads its new rising speed. [FP-start, FP-ready, FP-spring,
FP-rise, FP-hop-picture, FP-order-late]

Within the early parts, the tip precedes the links in order back to the body,
and wings follow. When the baby and attached door use the same draw
opportunity, baby precedes door. In the layered room pass, the existing
Samus and weapon slots precede Ridley's body. The late baby and
door follow all those layers. The renderer advances the cursor by actual
encoded pieces in this order. Changes in Samus's visible pieces can move
the door even on otherwise identical Ridley looks. Clipped pieces follow
their own map's encoder rule. [FP-order-early, FP-order-late, FP-order-escape]

### WingsBeat

- kind: mechanic.
- summary: Ridley's ordinary wings keep a ten-beat cycle driven by flight speed.
- params: initial beat 5 with 0 remaining, take-off count 8, and renewed count 32.
  The pace in beat units per run is 12, 14, 16, 18, 28, 32, 40 or 48 for
  speed bands 0 through 7. Divide the larger absolute speed by 64, dropping
  the fraction, take the remainder modulo 16 and cap the band at 7. Use pace
  zero at rest and at the two simultaneous extreme negative speeds. Half
  the selected pace applies at zero or downward vertical speed.
- switch: Fixed.
- Placed → beat 5 and count 0. [FP-place]
- An ordinary animation run → subtract the pace. On the first take-off run,
  start from count 8. If the result is negative, show the next beat cyclically
  and set the count to 32. [FP-start, FP-ready, FP-spring, FP-rise, FP-equal,
  FP-falls, FP-wrap, FP-bands, FP-extreme]
- No ordinary animation run → keep the beat and count. [FP-hold, FP-order-escape]
- checked: oracle (fight row, cuts 576 through 1158); constructed (pace bands,
  countdown equality and wrap, extreme speeds, pause).

### FightParts

- kind: mechanic.
- summary: wings turn with Ridley's facing, the tail tip follows its links
  and both take the current hurt colours.
- params: the tip look is `floor(((a + b + 8) mod 256) / 16)` for the tail's
  last two angles `a` and `b` in the units of §17. At rest the tip uses
  direction 11. A hurt selection applies with at least two remaining hurt
  frames,
  on the second half of the current four-run flash cycle, indexed from zero.
- switch: Fixed.
- Ordinary parts draw with Ridley facing left or right → offer the current
  facing and wing beat at his pre-hop anchor. Facing front omits the wings.
  [FP-parts-front, FP-parts-right, FP-hop-picture, FP-tail-hidden, FP-spring]
- Visible ordinary tail at rest → offer its common place and resting tip look.
  A visible tail in flight → offer the seven places and the rounded tip look
  from its two last angles. A hidden tail offers no pieces.
  [FP-parts-rest, FP-parts-front, FP-parts-right, FP-tip-edge, FP-tail-hidden, FP-hop-picture]
- A shot accepted against Ridley → set his remaining hurt frames to
  `13 + (remaining mod 2)`. Apply each accepted shot before taking the
  current colour selection. The actor framework spends the regular timer
  run. [FP-hurt-shot, FP-hurt-odd]
- On a hurt selection → give both parts the hurt colours. Otherwise give
  them the normal colours. [FP-parts-rest, FP-parts-right, FP-flash-edge]
- checked: oracle (fight row, cuts 577 through 1157); constructed (alternate facing,
  hidden tail, rounding edge and flash threshold).

### FightPictureOrder

- kind: mechanic.
- summary: the baby's ordinary picture and attached door change place in
  the draw order as the fight starts.
- params: none.
- switch: Fixed.
- Before ordinary animation begins → the baby and attached door draw
  before the room layers. [FP-order-early]
- With ordinary animation active before the getaway → the ordinary baby and
  attached door draw after the room layers. [FP-order-late]
- From the getaway onward → keep the late opportunity for the attached door
  while it is attached. The ordinary baby's picture has ended. [FP-order-escape, FP-door-released]
- checked: oracle (fight row cuts 7, 576, 577, 682, 702, 1158, 1262 through 1264 and 1586).

### 21.3 Ridley's ribs

The ordinary fight shows three ribs looks. The ribs open, widen, then open
again before closing. They keep their own beat while Ridley's wings respond
to his movement. The room's drawing receives the selected ribs look and
publishes its two imported object strips at the next requested display
upload. The strips remain in the display memory after Ridley leaves
in the room. The flyby's art belongs to §16.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| ribs beat | `RibBeat`, the next beat within the cycle of closed, opening, wide and closing | RibsBeat |
| ribs wait | `RibWait`, 1 through 20 eligible runs until the next reveal | RibsBeat |
| selected ribs look | `RibLook`, either closed, partly open or wide | output, room drawing |

Opening and closing use the same partly open look. They are distinct
beats because different looks follow them. Restore any beat with any
wait in its range. A reveal emits one look once. The display owns any
pending upload independently of the animation's current beat and wait.

### RibsBeat

- kind: mechanic.
- summary: Ridley's ribs cycle in the ordinary fight, including while he retreats.
- params: a new Ridley starts with the closed beat and one run left. Each
  reveal starts a wait of 20 eligible runs until the next reveal.
- switch: Fixed.
- Placed → start with the closed beat and one run left. [RB-place]
- Ordinary animation run with more than one run left → spend one run.
  Keep the beat and emit no new look. [RB-hold-look, RB-resume]
- Ordinary animation run with one run left → emit the current beat's look,
  advance to the next beat and start the full wait. After closing, the next
  beat is closed. [RB-first, RB-opening, RB-wide, RB-closing, RB-wrap, RB-walls]
- No ordinary animation run → keep the beat and wait. Emit no new look.
  [RB-before-motion, RB-after-walls, RB-paused]
- checked: oracle (fight row, cuts 0 through 1614), constructed (pause,
  resume and cycle wrap).

The first body fade and the turn that places the getaway walls still give
Ridley an ordinary animation run. The flyby's first turn gives no ordinary
animation run. The renderer selects the two strips for each reveal and
queues them in top-then-bottom order during Ridley's room work. A paused
display keeps the previously published strips and its queued work. The
next requested display upload publishes that work in queue order.

## 22. Part 6, the station's actors together

Each frame the station plays, its actors take their turns one after another. In Ridley's room
Ridley goes first, then the door she came through, then the two walls once his getaway puts
them up. In the shaft the overlay goes first, then the shaft's door, then the steam on its
walls. The other rooms run their doors and vents in the order the room places them. What one
actor does can change what a later one sees in the same frame: the station already shaking, a
fresh random number, the stage the escape has reached. Only one actor's touch throws her back
in a frame. As she passes into the next room the old room's actors all leave, and the next
room's actors take their place, in the order the next room places them.

**What this part reads and leaves.** It reads the room's actors in the order the room places
them and, on a door's passage, the next room's actors as room loading (R2) places them, what
each actor's own
turn gives (§§2 to 20), the frame's random number (G2), the shake's frames left as the frame
starts (R3), and the stage and whether Ridley is beaten (P1). It gives the room's quake the
shakes in the order they start, her health and her motion the frame's one hit, her motion the
boxes that block her (`types::Hitbox`, `types::World`'s solid enemies), the fade the
walls' colours, drawing the colour sets each turn shows, and the engine each turn's results in
order. Left to others: which frames the actors run and where those frames fall among her own
work (the frame's order and the door passage); what each actor's own turn does (§§2 to 20); how
the quake counts its frames down (R3); what the next room places (R2).

**Who runs the turns.** The station visits eligible occupied slots in order.
[DoorParticipation](#doorparticipation) selects the doors for ordinary work. Each occupant
that runs leaves one `ActorTurn`. The first touch, solid boxes, walls joining and room replacement
follow this part's rules. The caller supplies Ridley's or the warning's result from its
own entry. The station runs the overlay, lights, vents and doors from the actors held in
the slots. Each door reads the shake, random number, stage and defeat as the earlier
actors left them, so a vector states each door in full, in part 1's form.

**Actor-slot rows.** This family uses [actor slots](../enemy/actor-slots.md#ceres-station-actors)
for room
replacement and ordered turns. A room load places the supplied population in order in adjacent
slots starting at 0. Each actor is identified by its slot ordinal.

### 22.1 What it remembers: state a caller can hold

| Quantity | Type and units | Read by |
| --- | --- | --- |
| the room's actors | `StationActors`, the occupied actor slots in ascending order. Only the first slot can hold `Ridley` (§§12 to 17), `Warning` (part 4c-4), `Lights` or `Overlay` (§§9 and 18). Ordinary actors are `Door` (§1, the walls included), `Vent` and `MountedVent` (§16, §20) | `ActorsTakeTurns`, `WallsJoin`, `ActorsLeave`, `ActorsArrive` |

A caller can construct the dense population with actors in the states their entries allow, and
read the occupied slots back. [The Ceres slot row](../enemy/actor-slots.md#ceres-station-actors)
states population admission and the capacity bound.

Each admitted contact door carries `collision::ProtectionFrames` in whole actor visits,
from 0 through 65,535 as defined by [contact](../enemy/contact.md#quantities). Placement
initializes it to zero. `DoorContactVisit` reads and spends it. A completed-turn
checkpoint retains the occupied slots, their door state and protection alongside the
admitted family content and rule identity. The Actors owner compares the effective
family participation choice when admitting a completed-turn restore. An omitted choice
resolves to the same identity as explicit `ProcessOffScreen`. A valid different choice
refuses with `DoorParticipationMismatch`. An unknown choice refuses at admission with
`UnsupportedDoorParticipation`. Both are variants of `actors::DoorParticipationRefusal`.
A refusal preserves the installed population, protection, door holds and rule identity
[C-door-state-restored].

### 22.2 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| ordinary population grant and entering view | the scheduled population opportunity and the starting camera `types::Position`, from [Population Schedule](../game/population-schedule.md#runningpopulation) | `DoorParticipation` |
| door participation and bypasses | `actors::DoorParticipationPolicy` and entering selection facts, fixed at admission for the turn. Room-wide and frozen participation require their own admitted producers | `DoorParticipation` |
| current contact facts | `collision::ContactFacts` holds `collision::ActorUpdates`, `collision::Interactions` and two independent `collision::ContactTime` values at the visit, supplied by the room caller and carried unchanged by Play to Actors. The weapon owner holds the current `projectiles::State` | `DoorContactVisit` |
| the shake's frames left | frames, 0 to 65,535, as the frame starts, before any actor's turn (R3) | `ShakesInOrder` |
| the random number | 16-bit: the frame's number as the actors start their turns (G2) | `BurstDrawsFirst` |
| the stage and Ridley beaten | `Stage` and `bool`, as the frame starts (P1) | `StageAsLeft` |
| her as the frame starts | her position, body and protection (§14.3), or none during a door's passage | `FirstTouchWins` |
| his getaway | his state as the frame starts: whether he is `WarningReady` (§15, part 4c-3's table) | `WarningTakesHisPlace` |
| his turn | `ActorTurn` for Ridley at the head gives none, or any of the shake he starts (`Flies`), his tail's touch on her with its side and push (`TailHits`), the stage his getaway sets (`GetawayPass`), the walls placed as his coast ends (`GetawayBackdrop`), the colour sets he shows (`BabyCries`, `EyeFadesIn`, `BodyFadesIn`, `GetawayBackdrop`), and a flyby turn's push, shake and picture colours (`GetawayPass`, `GetawayPicture`) | `ShakesInOrder`, `StageAsLeft`, `FirstTouchWins`, `WallsJoin`, `ColoursTogether`, `FlybyEffects` |
| the warning's turn | `ActorTurn` for the warning gives whether it starts the escape (`WarningEnds`), and the glow's colours if it shows them (`WarningGlow`) | `StageAsLeft`, `ColoursTogether` |
| the overlay's turn | `OverlayTurn`: whether it draws for a burst (`OverlayRumbles`), and the beacon's colour set if it shows one (`BeaconCycles`). The burst reads the number the frame's draw returns, the next after the frame's number; the station makes that draw, once (`BurstDrawsFirst`), and the caller doesn't advance the sequence for it | `BurstDrawsFirst`, `ColoursTogether` |
| a vent's turn | `VentTurn`, per vent: optional puff touch with side and push (`PuffTouches`); a mounted vent also reports `MountedVentParticipation` | `FirstTouchWins`, output |
| the next room's actors | a `StationActors` list, during a door's passage, on the passage's one load, as the loader gives the next room's population (world-room-loader's `RoomLoadPlacesActors`): the actors the family's answer to the next room's population places, in the population's order, with the stage Ridley's placing sets when it places him (`RidleyPlaced`). They are `actors`' own State (§22.5's `PopulationPlaced`), not a list a caller assembles; part 6's vectors state them as that answer leaves them | `ActorsLeave`, `ActorsArrive` |

The giving of the next room's population is the old room's actors' leaving: on the passage's one
load, the old room's actors leave (`ActorsLeave`) and the next room's
arrive (`ActorsArrive`), so the first of the next room's actors takes the head.
The frames of the passage around that call show none of the actors (world-doors' `WhatRuns`).

### 22.3 What it reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| the turns' results | in turn order, one per actor that took a turn: its slot ordinal, and what its turn did that a later turn or the engine acts on: the shake it started, the number it drew, the stage and Ridley beaten it set, whether its touch became the frame's hit, the actors it placed and the colour sets it showed. A door's phase, step and wait after its turn are in the list (22.1), in part 1's form, not in its result | the engine, which carries each turn out in this order; a cut part-way through the turns finds those before it carried out |
| ordinary door selection | `actors::PopulationSelection`, returned to Actors through the generic [`play::PreparedPopulation`](../game/population-schedule.md#population-turn-exchange) port | `ActorsTakeTurns` |
| door opportunities | `actors::DoorContactReceipt` in visit order. Each contains `actors::slots::Slot`, occurrence (zero-based visit ordinal in 0 through 31 within this pass, bounded by Ceres slot capacity), `collision::ContactConditions`, `collision::DoorContact` and optional `projectiles::ShotSlot` | Actors collects the weapon replies here and returns its receipts as owner results carried opaquely by Play |
| effect offers | ordered `sound::EffectOffer` values from this population turn | Sound |
| the shake under way | none, or the last shake an actor started this frame, with its strength, length, layers and motion, and the slot ordinal of the actor that started it | the room's quake (R3), which then takes its own update |
| the frame's hit | none, or the shared hit (§14.4) with its worth and the slot ordinal of the actor it came from | samus-health and samus-movement, the same frame |
| the boxes that block her | `types::Hitbox` list: the boxes the actors answered as the frame began, before any turn (`SolidAsTheFrameBegan`) | samus-movement, as `types::World`'s solid enemies |
| the colours shown | the colour sets the turns show, by name, each set's colours staying in the result of the actor that shows it; and the walls' colour set for the fade's goal, with its owner, `Doors` (`TheDoorsColours`) | drawing; the fade (world-doors) |
| the flyby's effects | the push for her movement, the shake and the picture's body colours of a flyby turn (`GetawayPass`, `GetawayPicture`), taking effect after her moves (`FlybyEffects`) | samus-movement, the room's quake, drawing |
| the stage and Ridley beaten | as the turns leave them | progress (P1), the next frame |

**What it answers when asked.** The room's actors, as they stand, answer the boxes that block
her: a `types::Hitbox` list, each the box (§1) of one of their doors, in the room's order
(`SolidAsTheFrameBegan`). Asking takes no turn and changes nothing, so a caller can ask on a
frame the actors don't run.

### ActorsTakeTurns
- kind: mechanic.
- summary: on each frame the actors run, each takes one turn, in the room's order.
- params: none.
- switch: Fixed.
- A frame the actors run → offer turns to the eligible occupants in ascending slot order
  ([`SlotsTakeTurns`](../enemy/actor-slots.md#slotstaketurns)), with ordinary door eligibility
  from [DoorParticipation](#doorparticipation). The turns' results come in that order
  [S-his-shake-first, S-two-doors, S-doors-in-turn,
  S-burst-recorded, S-no-burst, S-two-doors-open]
- A frame the actors don't run → no actor takes a turn. Nothing of any actor changes, and none
  starts a shake, draws a number, touches her or shows a colour [S-no-turn]
- A mounted vent offered a turn reports [`MountedVentParticipation`](#mountedventparticipation).
  Its own `VentInView` test determines whether it runs. A held pass offers no turns
  [R-mounted-first-turn, R-mounted-first-outside, R-mounted-held].
- An actor placed by an earlier turn this frame → it takes no turn this frame. Its first turn
  is on the next frame the actors run (`WallsJoin`) [S-walls-placed]
- So a cut part-way through the turns finds the earlier actors' turns taken and the later
  ones' not yet; the later ones take theirs before the frame ends.
- checked: oracle (every frame of the cached Ceres rows on which the actors ran, the part-way
  cuts included); constructed.

### DoorParticipation
- kind: mechanic and timing
- summary: a Ceres door can run beyond the view, and the entering view fixes eligibility for this
  pass.
- params: horizontal extent from the actor's half-width in whole pixels, with a 256 px view span.
  The vertical limits use the fixed offsets 8 px above and 248 px below the starting view.
- switch: **Toggle**, door family participation. The reference `ProcessOffScreen` choice admits a
  door beyond the view and is the default when omitted. The alternative `ViewportOnly` requires the
  window unless another admitted
  bypass applies.
- Fresh actor work → take membership from the existing slots and starting view before the due weapon
  visit. Apply any due [pre-pass occupant replacement](../enemy/actor-slots.md#ceres-station-actors)
  first. Preserve the selected occupants in ascending slot order for the turn. An arrival during a
  turn first participates on the next eligible pass. A held population makes no selection or visits
  [R-door-visits-157-161, C-door-entering-view, C-door-state-restored].
- Vacant, removed or reserved for respawn → exclude that slot, even if a bypass would apply. A valid
  door with an admitted room-wide off-screen choice, its own `ProcessOffScreen` choice or admitted
  frozen participation → include regardless of the view. Otherwise apply the [actor participation
  window](#actor-participation-window). Unsupported admission inputs must be refused at their
  boundary. This row supplies no production writer for the room-wide or frozen bypass
  [C-door-viewport-only, C-door-window-edges].
- Changing the family choice changes eligibility only. Preserve the door's identity, content,
  contact shape and protection. Visibility, tangibility and movement blocking have separate rules
  [C-door-viewport-only, C-door-visit-identity].
- checked: oracle (order and advancement, see decode); constructed (R-door-visits-157-161,
  C-door-viewport-only,
  C-door-window-edges, C-door-entering-view, C-door-state-restored).

### Actor participation window

Read the whole-pixel components of the actor centre and starting camera `types::Position`
as unsigned values from 0 through 65,535, the coordinate wrap. The door has a
`types::Radius` horizontal half-width `w` in whole pixels from 0 through 65,535, the
full width of that quantity. The reference door has half-width 8.

For centre `(x, y)` and starting view origin `(cx, cy)`, the
window includes the actor when all four differences are nonnegative: `x + w − cx`, `cx + 256 + w −
x`, `y + 8 − cy` and `cy + 248 − y`. Reduce each entire difference modulo 65,536 and interpret it as
a signed 16-bit integer. Zero belongs inside on each edge. Vertical extent does not depend on the
actor's radii. [VentInView](#ventinview) fixes `w` at 8 px and supplies its own admission rules.

### DoorContactVisit
- kind: mechanic and timing
- summary: each supported door meets current shots just before changing its own show.
- params: none.
- switch: Fixed.
- Resolve the selected occurrence against the current slot and validate its family and saved state
  before spending protection or interpreting an absent shape. A slot replacement during the pass
  cannot inherit the selected occurrence. The supported Ceres changes are the due replacement
  before selection and the walls joining after selection. Other admitted mid-pass same-slot
  replacement policies require a separate rule or a refusal [C-door-visit-identity]. The ordinary
  and shaft door single-box, no-response family
  can offer a visit. The slot-0 [overlay](#overlaystands), a validated RidleyDoor and a validated
  GetawayWall are exclusions from this ordinary-beam producer and keep their own actor turns.
  Other required contact families, multiple boxes and unproved responses → refuse the capability. A
  malformed saved door must fail [DoorProgramRestores](#doorprogramrestores) even if
  no figure could be drawn. An unselected occupant has no visit. A supported, selected passable
  door supplies a `Passable` receipt and retains protection [C-door-visit-validation].
- Held population or disabled actor updates → no door visit, receipt, protection spend or ordinary
  advancement. A door outside the retained selection also has none [C-door-protection-held].
- An enabled selected ordinary or shaft door, either contact clock stopped → report the guarded
  visit and retain the ordinary phase and hold. A tangible door still spends positive protection.
  A distinct stopped-time actor action requires its own proven capability or a refusal
  [C-door-protection-spent].
- Actor updates enabled, selected and currently tangible → read the actor's protection at entry. A
  positive count spends one and skips this contact, including a count of one. Either stopped contact
  clock, suppressed interactions, a missing figure and an empty shot pool still allow that spend.
  Held population, disabled actor updates, absent membership or current intangibility → no spend. A
  later visit reads the remaining count [C-door-protection-next, C-door-protection-held,
  C-door-protection-spent].
- At each admitted door visit, build `collision::ContactConditions` from the retained processing
  membership, current permissions, both current contact clocks and protection at entry. Read the
  current shape by [Solid](#solid), including [Opening](#opening) and [ShaftWall](#shaftwall). The
  last solid opening hold supplies its entering box even when the turn will finish opening. A placed
  figureless blocker supplies `WithoutFigure`. The hidden tangible shaft barrier supplies its box.
  [SolidAsTheFrameBegan](#solidastheframebegan) describes the movement boxes separately
  [C-door-last-solid-hit, C-door-visit-validation].
- Use [ContactAllowed](../enemy/contact.md#contactallowed) with the live permissions, the entry
  protection, and the current shot pool after any admitted weapon update. With no weapon visit the
  pool remains as carried. Offer the contact to its receiver before advancing this actor. The
  weapon owner takes Collision’s `collision::ContactConditions` and `collision::DoorContact`,
  applies consumption to its shot and returns `Option<projectiles::ShotSlot>` to Actors. A later
  actor
  reads the effects already produced this pass, including a shot already marked consumed that can
  still be selected under [FirstPowerShot](../enemy/contact.md#firstpowershot).
  [FirstTouchWins](#firsttouchwins) governs Samus's touch hit and leaves later beam visits available
  [R-door-visits-157-161, C-door-visit-identity, C-door-protection-next].
- Report every admitted door opportunity with its slot, zero-based occurrence among the pass's door
  opportunities, conditions, shape and optional consumed shot. This includes misses, guarded
  contacts and visits with an empty pool. If slot 1 is the only offered door, its occurrence is 0.
  An inactive actor or a known contact exclusion offers no receipt. Restore the population and
  protection between completed turns, then derive membership and occurrence again from the restored
  occupants. A held or refused candidate makes no committed advance or spend. In-flight checkpoints
  and passage with live shots remain outside this rule [R-door-visits-157-161,
  C-door-visit-identity, C-door-state-restored].
- checked: oracle (entry facts and receiver, see decode); constructed
  (R-door-visits-157-161, C-door-visit-identity, C-door-protection-next, C-door-protection-held,
  C-door-protection-spent,
  C-door-last-solid-hit, C-door-visit-validation, C-door-state-restored).

### ShakesInOrder
- kind: mechanic.
- summary: a shake one actor starts is already under way when a later actor takes its turn.
- params: none.
- switch: Fixed.
- A door's turn, no earlier actor has started a shake this frame → it reads the frames left as
  the frame started [S-two-doors, S-busy-start, S-doors-in-turn]
- A door's turn after an earlier actor started a shake this frame → it reads the length of the
  last shake started, so it starts none of its own (`EscapeShakes`) [S-his-shake-first,
  S-two-doors]
- An actor starts a shake while one is under way → the new shake replaces it [S-replace]
- After the last turn → the shake under way is the last one started, or, with none started,
  the one the frame began with; the quake's update follows [S-his-shake-first, S-two-doors,
  S-busy-start, S-replace]
- So in his room, were he to meet his room's side fast during the escape, his sideways shake
  would be the one that runs, and the door, whose turn follows his, would start none. No row
  has both.
- checked: oracle (the escape's shakes, two doors to a room, as `EscapeShakes`); constructed
  (his shake and a door's).

### BurstDrawsFirst
- kind: mechanic.
- summary: in the shaft, the overlay's burst takes its random number before the shaft's door
  reads one.
- params: none.
- switch: Fixed.
- The overlay's turn draws for a burst (`OverlayRumbles`) → every later door reads the number
  that draw returns [S-burst-strong-to-small, S-burst-small-to-strong, S-burst-recorded]
- The overlay's turn draws nothing → the doors read the frame's number [S-no-burst]
- The overlay's draw advances the frame's number, as any draw does (G2). The station makes it
  once, and it is the only advance of the sequence for the burst: the caller makes none
  [S-burst-strong-to-small, S-burst-small-to-strong, S-burst-recorded]
- So a burst can turn the door's strong shake into a small one, or a small one into a strong
  one, as the door's chance reads the drawn number.
- checked: oracle (S-burst-recorded: the draw advancing the number, the number after the frame's
  turns at the shaft's three recorded bursts); constructed (S-no-burst, S-burst-strong-to-small,
  S-burst-small-to-strong: each side); original only for the order: the overlay is at the head, so
  its turn comes first (`ActorsTakeTurns`); the records can't tell the order, as on those bursts on
  frames its door started a shake the drawn number and the frame's fall on the same side of the
  chance.

### StageAsLeft
- kind: mechanic.
- summary: the doors and walls read the stage and whether Ridley is beaten as the head's turn
  leaves them.
- params: none.
- switch: Fixed.
- His getaway's first picture this turn sets `Getaway` (`GetawayPass`) → the door and walls read
  `Getaway` [S-getaway-walls-first]
- The warning's turn starts the escape this frame (`WarningEnds`) → the door and walls read
  `Escape` and Ridley beaten: the door of his room is let go and the walls hide on that turn
  [S-escape-start, R-released, W-hides]
- No such change this frame → they read the stage and Ridley beaten as the frame started
  [S-two-doors, S-locked-stays]
- checked: oracle (his room's getaway and the escape's start, `chain-any-0006-E0B5`); constructed.

### FirstTouchWins
- kind: mechanic.
- summary: only one actor's touch hurts her in a frame: the first in the room's order.
- params: none.
- switch: Fixed.
- Each actor that can touch her (his tail, a puff) reads her as the frame starts. The first
  touch in the room's order → the frame's hit, with that actor's worth: his tail's 15 whole
  energy (`TailHits`), a puff's 0 (`PuffTouches`) [S-tail-before-puff, S-first-puff]
- A touch after the first this frame → no hit of its own [S-tail-before-puff, S-second-puff]
- No actor touches her, or she is unavailable as during a door's passage → no hit [S-no-touch,
  S-no-touch-passage]
- So were his tail and a puff on her in one frame, she would take the tail's hit and lose 15
  energy. No room holds both.
- checked: oracle (the movie's two puff hits and Ridley's tail hits); constructed (both in one
  frame, two puffs).

### SolidAsTheFrameBegan
- kind: mechanic.
- summary: the actors answer the boxes of their solid doors, in the room's order; her motion
  meets those they answered as the frame began.
- params: none.
- switch: Fixed.
- A door, its kind not `GetawayWall`, solid in its phase (`Solid`) → its box (§1), centred on its
  position, is among those the actors answer, in the room's order [S-solid-before,
  S-solid-order, S-solid-asked]
- A passable door → its box is not among them [S-solid-before, S-solid-asked]
- A `GetawayWall` → never among them, solid or not [S-solid-walls]
- Ridley, the warning, the overlay and a vent → no box among them [S-solid-walls,
  S-solid-asked, S-solid-warning]
- A frame the actors run → the boxes it reports are those the actors answered as the frame
  began, before any turn: a door's turn that makes it solid or passable changes them from the
  next frame [S-solid-before, S-solid-next]
- A frame the actors don't run → they answer as they stand, and nothing of them changes
  [S-solid-asked]
- So a door that opens this frame still stops her this frame, and a door that starts closing
  stops her from the next.
- checked: oracle (as `Solid`); constructed.

### WallsJoin
- kind: mechanic.
- summary: the walls his getaway puts up join the end of the room's actors and take their first
  turn the next frame.
- params: none.
- switch: Fixed.
- His turn places the walls (`GetawayBackdrop`) → append the left wall and then the right
  wall after the existing occupants as a pair, both `Placed` with a wait of 1. They take no turn
  this frame. In the recorded placement, Ridley and his door were the two prior occupants,
  so the walls joined at slots 2 and 3 [S-walls-placed].
- The next frame the actors run → the walls take their turns after every actor that was there
  before them, his and the door's [S-walls-first-turn, S-getaway-walls-first]
- checked: oracle (`chain-any-0006-E0B5`, the frame the walls are placed and the one after);
  constructed.

### WarningTakesHisPlace
- kind: mechanic.
- summary: once his flyby has returned the room, the warning takes his place at the head.
- params: trigger `WarningReady`, replacement timing `WhenReady` or `NextEligibleTurn`,
  and the name of a supplied warning definition. Reference timing is `WhenReady` and the
  reference successor resolves to the reference warning definition.
- switch: **Parameter**, the replacement timing and named warning successor.
- At the head, Ridley, his getaway `WarningReady` as the advancing pass starts
  (`GetawayPass`), and the replacement is due → the selected warning replaces him in
  occupied slot 0 in place, before the pass selects its eligible occupants. The replacement
  preserves the rest of the roster. The warning takes that slot's turn from `WarningReady`
  (part 4c-4) and publishes its first output on that turn [S-warning-head,
  S-authored-successor].
- The same ready head on its first eligible turn under `NextEligibleTurn` → retain him
  ready for one more eligible turn, then replace him at the start of that next eligible
  turn. On the extra turn he leaves the returned room picture, stage and progress as they
  stood, and the other occupants take their ordinary turns [S-authored-timing].
- A held pass → leave replacement progress, the roster and output as they stood [S-authored-timing,
  S-escape-start].
- A saved head Ridley ready under the same `WarningReady` trigger and `NextEligibleTurn`
  rule → restore his wait progress of 0 before or 1 after the extra turn. The due turn still
  replaces him before occupant selection [E-authored-timing-restore].
- An out-of-range waited value, or waited progress supplied for any other head, phase, trigger
  or timing → refuse the checkpoint before any visit or publication [E-restore-rejections].
  Replacement or room exit discards the progress.
- At the head, the warning → it takes the turn [S-escape-start]
- checked: oracle (his room from the flyby's end to the escape's start,
  `chain-any-0006-E0B5`); constructed.

### ActorsLeave
- kind: mechanic.
- summary: as she passes into the next room, the old room's actors all leave.
- params: none.
- switch: Fixed.
- The next room's population given (22.2) → clear the old room's slots before placing the
  new population ([`ReplaceRoomOccupants`](../enemy/actor-slots.md#replaceroomoccupants))
  [S-leave-all]
- The stage and Ridley beaten stay as they were [S-leave-all]
- checked: oracle (his room cleared whole in `chain-any-0006-E0B5`); constructed.

### ActorsArrive
- kind: mechanic.
- summary: the next room's actors join the list as room loading places them, in the
  population's order.
- params: none.
- switch: Fixed.
- Room loading places the next room's actors, after the old room's have left (22.2) → they occupy
  adjacent slots in the population's order, starting at slot 0 [S-arrive-escape,
  S-arrive-ridley]
- It places Ridley → the stage becomes the one his placing sets (`RidleyPlaced`)
  [S-arrive-ridley-stage]
- It places no Ridley → the stage stays as it was [S-arrive-escape, S-arrive-ridley]
- checked: oracle (each room start of the cached Ceres rows, with the placing whole, for the
  list); constructed (the stage his placing sets: no record shows when it is set, as the stage
  is `Calm` before and after).

### ColoursTogether
- kind: output.
- summary: the colour sets a turn shows reach the screen that turn; the walls' colours go to the
  fade's goal.
- params: none.
- switch: Fixed.
- A turn of his that shows colour sets (`BabyCries`, `EyeFadesIn`, `BodyFadesIn`,
  `GetawayBackdrop`) → each reaches the screen that turn, on the colours its entry names
  [S-colours-waking, S-walls-placed]
- The sets one turn of his shows go over different owners, or over different colours of one
  (`ColoursWhere`). The baby's goes over `Baby`. His eye's or his body's goes over `Ridley` as his
  colours, and his body's over `RidleySpecies` too; the eye fades in wholly before the body, so no
  turn shows both. The getaway's three go over `Flyby`, `WallTiles` and `Doors`. His body's
  set and the getaway's never come in one turn: the body fades in before he takes off, and the
  getaway's come as his coast ends. So no set covers another's colours, and the player can't
  see their order [S-colours-waking]
- The overlay's turn shows the beacon's set (`BeaconCycles`), or the warning's turn shows the
  glow's (`WarningGlow`) → it reaches the screen that turn, the only set any turn shows that
  frame [S-colours-beacon, S-colours-glow]
- His turn places the walls → their colour set (`TheDoorsColours`, as it gives for the stage)
  goes to the fade's goal over `Doors`, the owner every wall and door kind but his own door's
  colours go over, and the getaway's three reach the screen [S-walls-placed]
- checked: oracle (the waking's and the getaway's colours, `chain-any-0006-E0B5`); constructed.

### FlybyEffects
- kind: mechanic.
- summary: a flyby turn's push, shake and colours take effect after her moves.
- params: none.
- switch: Fixed.
- A flyby turn asks to push her aside (`GetawayPass`) → the push goes to her movement after her
  moves this frame, so it first moves her the next frame [S-flyby-pass, G-pass]
- A flyby turn starts its shake → it starts after her moves and replaces any shake under way;
  the quake's update follows and spends its first frame [S-flyby-pass, G-pass]
- A flyby turn selects the picture's body colours (`GetawayPicture`) → they reach the screen
  that frame [S-flyby-pass, S-flyby-picture]
- checked: oracle (the flyby in `chain-any-0006-E0B5`, as `GetawayPass`); constructed.

### 22.4 Order that matters

The actors' turns come before her moves and read her as the frame starts (§4). Colour sets are
carried with the slot's turn result, with the wall fade goal and flyby timing as stated in
`ColoursTogether` and `FlybyEffects`. Each turn reads what earlier ones left: the shake under
way, the number the overlay drew, the stage and Ridley beaten. The engine carries out the
turns' results in turn order. A flyby turn's effects take effect after her moves. The walls
placed in a turn first run on the next frame.
Every order here is in the vectors' `after` tables.

When the opening roar and the baby's cry are due on one turn, Ridley offers
the roar from his opening show before the baby offers its cry at its picture
[S-roar-and-cry]. When the swish and cry coincide, the tail's turn offers the
swish before the baby offers its cry at its picture [S-swish-and-cry]. Each
door that starts opening gives its own offer in slot order [S-two-doors-open].
Sound applies [EffectJoins](../audio/audio-sender.md#effectjoins) in offer order.

### 22.5 The room loader's population

The loader supplies `actors` with the next room's ordered population and starting random
number ([world-room-loader](../world/world-room-loader.md), `RoomLoadPlacesActors`). Game supplies
`StationProgress` separately from the carried stage and the run's defeated bosses.
`actors::population` places the station roster in entry order. An entry after a placed
Ridley reads the stage he set (`PopulationStage`). The [Shutter](../enemy/actor-shutter.md) has
its own slots and turns after the station roster. The loader refuses an unhandled
`Other` entry at version selection (`FamilyNotTaken` in `RoomLoadRefuses`).

The placement answer gives both rosters, the resulting stage, colours, music and draw
count, or refuses the population as a whole. `ActorsLeave` releases the old occupants and
`ActorsArrive` installs the placed actors (`PopulationPlaced`). The next frame reads that
roster for `ActorsTakeTurns`.

Each `actors::PopulationEntry` has a place and an `actors::ActorFamily`. The entries
used by the station roster are

- `Door` with its facing, `RidleyDoor`, `ShaftDoor`, or `GetawayWall` with its side.
- `ShaftOverlay`, which is separate from the shaft door.
- `Vent` with a facing of `Down`, `Left`, `Right` or `Up`, or a mount of `ShaftLeft`
  or `ShaftRight` on the shaft's turning wall.
- `Ridley`, which needs no parameter.

The family's colours, as content gives them, each with its owner: the doors' `Calm` and `Escape`
colours, and his room's own colours for the baby and for his door. The owners are
`render::palette::ColourOwner::Actor` owners the content names (world-room-loader §4), each
`Actor(n)` with `n` the content's owner id, independent of the set it takes: `Doors`, the colours
every door kind and the overlay share; `HisDoor`, his door's own; `Baby`, the baby's. Each colour of
the reply names the owner whose set it lays over. His turns' colours (`ColoursWhere`) go over four
more owners the content names: `Ridley`, the colours he is drawn in, which the content gives the
set `Doors` takes, so the two show the colours laid last (MECHANISMS' `render::palette` row);
`RidleySpecies`, his species' own, the owner the room's species list gives his species and the
room loads with his colours (world-room-loader's `RoomLoadColours`), one owner, not a second id;
`Flyby`, the colours his flyby picture is drawn in; and `WallTiles`, the colours of the walls'
tiles on the room's background. `Flyby` and `WallTiles` take sets of the room's tiles, the others
sets of the sprites. The family's reply and his turns' colours are both `actors::ColourRun`s: the
family's own colours, each over its owner, which `render::palette::Palette::lay` lays. Which set
each owner takes is `render`'s (MECHANISMS' `render::palette` row). Ridley darkening the doors'
colours takes no colours from content.

### PopulationStage
- kind: mechanic.
- summary: the stage each entry reads is the station's, until a placed Ridley sets his.
- params: `progress_key`, a pair of `types::Area` and
  `types::BossKind`. The admitted encounter keys are Ceres/MainBoss
  (reference) and Ceres/MiniBoss. The second key exercises the existing per-kind progress
  distinction in the same area. This encounter does not select another area's progress.
- switch: **Parameter**, the key read for Ridley's defeated outcome.
- Given a new population or a later return → read the same key that `WarningEnds` writes.
  Publish `actors::bosses::ridley::outcome::RidleyOutcome` in
  `actors::population::roster::StationProgress`, including in a room without a Ridley
  occupant. Placement and [LockedIn](#lockedin) read that outcome. Rooms'
  [RoomLoadSetsUp](../world/world-room-loader.md#roomloadsetsup) reads it from the
  placement snapshot for haze. Other keys retain their own values
  [P-authored-progress-marked, P-authored-progress-other, E-progress-door].
- An entry before any placed Ridley in the population's order → it reads the station's stage
  as the run gives it [P-door-escape, P-overlay-escape]
- An entry after a Ridley placed in this population → it reads the stage his placing sets,
  `Calm` (`RidleyPlaced`) [P-ridley-stage]
- checked: constructed (ActorsArrive's S-arrive-ridley-stage holds the stage itself).

### PopulationPlaced
- kind: mechanic.
- summary: each entry becomes its actor, in the population's order, as the family's own placing
  states.
- params: none.
- switch: Fixed.
- A `Door` entry → a `Door` facing its facing, at its place, `Placed` with a wait of 1
  (`RoomStart`) [P-door-escape, P-kinds]
- A `RidleyDoor` entry → a `RidleyDoor` facing right; a `ShaftDoor` entry → a `ShaftDoor`
  facing left; a `GetawayWall` entry → a `GetawayWall` facing its side; each `Placed` with a
  wait of 1 [P-kinds, P-ridley-beaten]
- An `Overlay` entry, at any stage → the overlay at its place, `Opening`, its tiles asked for
  (`OverlayAppears`); before the escape it stands (`OverlayStands`), and in the escape it
  rumbles (`OverlayRumbles`) [P-overlay-escape, P-overlay-calm]
- A Ridley entry, Ridley not beaten → Ridley placed (`RidleyPlaced`) [P-ridley-stage]
- A Ridley entry, Ridley beaten → nothing placed and nothing given [P-ridley-beaten]
- A vent entry → it draws once, in the population's order: the first vent from the number
  given, each later one from the number the draw before it gave; and is
  `Placed(1 + (r mod 32))` facing its facing (`VentPlaced`); a `ShaftLeft` or `ShaftRight` vent
  faces left or right and is mounted (§20) [P-vents-draw, P-vent-mounted]
- The reply says how many numbers the family drew: one per vent placed [P-vents-draw,
  P-vent-mounted, P-door-escape]
- The reply → its placed actors are the station's actors (22.1), `actors`' own State, in the
  population's order, Ridley or the overlay at the head (`ActorsArrive`); the next frame's turns
  read the list as held (`ActorsTakeTurns`), so the population's order is the order the actors
  take their turns. An entry that places nothing adds nothing, and the next actor takes its
  place in the order [P-door-escape, P-kinds, P-ridley-stage, P-ridley-beaten, P-overlay-escape,
  P-overlay-calm, P-vents-draw, P-vent-mounted]
- checked: constructed.

### PopulationColours
- kind: mechanic.
- summary: the family replies with the colours its placed actors give, in the population's
  order, each over the owner it names.
- params: none.
- switch: Fixed.
- A door entry of any kind, or an overlay entry → the doors' colours its stage gives
  (`TheDoorsColours`), over `Doors`; a `RidleyDoor` at the stage `Calm` → over `HisDoor`
  instead [P-door-escape, P-kinds, P-overlay-calm, P-ridley-beaten]
- A Ridley placed → his room's colours over `Baby` and over `HisDoor`, then the doors'
  colours darkened to black, over `Doors` (`RidleyPlaced`) [P-ridley-stage]
- A vent → no colours [P-vents-draw]
- The family's colours are the colours each owner's set shows, and `render` lays them where
  the set shows them (MECHANISMS' `render::palette` row), so the reply names no place in a set.
- checked: constructed.

### PopulationUnsupported
- kind: mechanic.
- summary: a population the original's rows don't show is refused, not guessed.
- params: none.
- switch: Fixed.
- A `ShaftLeft` or `ShaftRight` vent at a stage other than `Escape`, or in a population with no
  overlay entry → `Unsupported` (owner this spec) for the whole population: nothing placed, no
  colours, nothing drawn. No row places a mounted vent outside the escape shaft,
  and the family reads no view to tell [P-vent-unsupported, P-vent-unsupported-no-overlay]
- `Unsupported` → the station's actors stay as they were [P-vent-unsupported,
  P-vent-unsupported-no-overlay]
- That the shaft's view is turned whenever a mounted vent is placed is a content fact, not
  this family's check: the only version holding mounted vents is the shaft's escape version,
  and every way into it runs the shaft's entry rule (world-room-loader § The content,
  Mounted vents)
- checked: constructed.

## 23. Part 7, Ridley's picture, piece by piece

In his room, Ridley's picture is put together from figures: his tail's seven links and its
tip, his wings, his body, the baby he holds and the door of his room while it is shut. This
part says which figure each piece of his picture shows, where each piece of a figure appears
on the screen, which pieces are left out at the screen's edges, which colours each piece takes,
and in what order the pieces are drawn. The order matters to the player: the sprite table
holds a fixed number of pieces, so the order decides which pieces vanish when it fills, and
pieces drawn earlier show in front of later ones.

**What this part reads and leaves.** It reads what §§12 to 21 give his picture: his look and
position and the baby's (§12.4), his tail and wings (`FightParts`), the place of the baby and
the door in the order (`FightPictureOrder`), and the actor right after him, his room's door,
with whether it is drawn with him (`DrawnWithRidley`) before and after its turn. It reads the
view (the room's camera, world-camera) before and after this frame's scroll, the shake's frames
left (R3), and his own shake and run count (the enemy framework, C1). The figures are imported
content (AF3), in the shared [figure shape](../game/sprite-draw-list.md#spritefigurecontent).
The body looks use ordered parts with both their pieces and local contact boxes.
The ordinary Ceres drawing uses only the body pieces. His body contact and the
reactions of its different parts are a later round. Left to others: how many slots
the sprite table has and which slot each piece takes (the sprite budget, 23.1); writing each
piece's bytes at that slot (exact encoding); Samus's picture and her shots' (samus-appearance,
weapons-projectiles); where the room's other pictures fall in the frame (23.1).

### 23.1 What it hands the sprite draw list

Each figure is a `render::sprite::SpriteDrawRequest` with the selected figure, origin,
colour treatment, clip and placing. The baby uses its own content palette. Every other
request replaces it with the palette `PartPalettes` gives. Use the shared
[sprite budget](../game/sprite-budget.md) with the following placings.

- the tail's figures, the wings, the baby and each admitted body part: `Wrapping`;
- the door drawn with him: `Capped`.

The picture comes in three groups, in this order:
- the **early** draws, made during his own turn: before the pictures of Samus, her shots and the
  room's other actors;
- the **body**, after Samus's picture and her shots' pictures;
- the **late** draws, after every other actor's picture and the body.

The frame's draw list places the other actors. This entry orders the parts within each group.

Draw list: these draws are rows of [the sprite draw list](../game/sprite-draw-list.md): the early
draws in
`ActorsDuringTurns`, the body at his actor depth, the late draws in `ActorsLast`; the frame's order
is that spec's.

The early draws are made during his turn, before the door's turn and before the view scrolls
this frame. So they read the view before this frame's scroll, and the door as its last turn left
it. The body and the late draws come after every turn and the scroll: they read the view after
the scroll, and the door as its turn this frame leaves it.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| the view before the scroll | x, y: px, 16-bit: the room's camera as this frame's turns run, before it scrolls | `TopEdgeClip` (the early draws) |
| the view | x, y: px, 16-bit: the room's camera after this frame's scroll | `TopEdgeClip` (the late draws), `BodyParts` |
| the actor after him | his room's door, when the actor right after him is a door: its position, and whether it is drawn with him (`DrawnWithRidley`) before its turn this frame and after it | `PictureOrder`, `DoorWithHim` |
| his own shake | frames left, 0 to 64, as the framework holds it when his body is drawn (C1, which the quake starts, R3), and his run count, the framework's count of his turns | `BodyParts` |
| the shake's frames left | frames, 0 to 65,535: for a late door, the shake under way after the actors' turns (§22.3), before the quake counts this frame; for an early door, as his turn finds it | `DoorWithHim` |
| a figure | a `render::sprite::SpriteFigure` with ordered pieces and ordered local contact boxes | drawing reads pieces |
| a body figure | ordered parts, each with an offset (`Pair<i16>`, whole px) and a `SpriteFigure` | `BodyParts` |
| his picture | early, body and late `SpriteDrawRequest` groups with their offers in order | output: the sprite budget, then exact encoding |
| his shake after the draw | frames left, one fewer than before, when his body was drawn with frames left over 0 | output: the enemy framework (C1) |

### PictureOrder
- kind: mechanic.
- summary: his tail and wings are drawn first, his body among the room's actors, and the baby
  and the door either before them or after them.
- params: none.
- switch: Fixed.
- A visible tail (`FightParts`) → seven early draws, one for each place of the tail, from the
  tip back to the base (`TailFigures`) [RP-order-parts, RP-order-late, RP-recorded-fight]
- Wings (`FightParts`) → one early draw after the tail's [RP-order-parts, RP-order-late,
  RP-recorded-fight]
- The baby and the door before the room layers (`FightPictureOrder` `Before`) → after the tail
  and wings, the baby's draw, if it is drawn, then the door's, if the actor after him is drawn
  with him before its turn (`DoorWithHim`), as early draws [RP-order-early, RP-recorded-waiting,
  RP-door-slam, RP-recorded-slam]
- The baby and the door placed behind the room layers (`After`) → the same two draws, baby
  first, as the late draws; the door's if the actor after him is drawn with him after its turn
  [RP-order-late, RP-recorded-fight, RP-recorded-getaway, RP-door-late-reads-after,
  RP-door-let-go, RP-recorded-released]
- His look drawn (§12.4) → the body draw, after Samus's picture and her shots' and before the
  late draws (`BodyParts`) [RP-order-early, RP-order-late, RP-recorded-fight]
- The tail, the wings and an early baby → placed from the view before this frame's scroll; the
  body and the late baby → from the view after it [RP-early-view, RP-early-view-before]
- No tail, no wings, no baby, no door, or no look → no draw for it; the others keep their
  order [RP-order-parts, RP-recorded-waiting, RP-recorded-getaway, RP-recorded-released]
- So when the table fills during the late draws, the door loses its pieces first, and a change
  in the count of Samus's pieces moves the door to other slots though nothing of Ridley changed.
- So on the frame his door is shut, before his fight, he doesn't draw it: the room draws it
  (§12, `DrawnWithRidley`), and he draws it from the next frame on.
- checked: oracle (`chain-any-0006-E0B5` cuts 7, 682, 702, 1158 and 1586, the slots each draw
  takes; `chain-any-0005-E06B` cut 310, the frame the door is shut). The view never moves on a
  frame his room's actors run in the cached rows, so the two views are constructed.

### TailFigures
- kind: mechanic.
- summary: the tail's tip shows its turn, the links grow thicker toward his body, and the wings
  show their beat.
- params: none.
- switch: Fixed.
- The first place (the tip) → the tip's figure for the tip's look (`TailTipLook`, 0 to 15)
  [RP-tail-figures, RP-recorded-fight]
- The second and third places → the outer link's figure [RP-tail-figures]
- The fourth and fifth → the middle link's figure [RP-tail-figures]
- The sixth and seventh → the base link's figure [RP-tail-figures]
- The wings → the wing figure for `FightParts`' facing and beat (content) [RP-clip-wrap,
  RP-order-late]
- checked: oracle (as `FightParts`, the prepared tail's pieces); constructed.

The link figures are listed alphabetically: `Base`, `Middle`, `Outer`. The tip figures are
numbered as the tip's look.

### TopEdgeClip
- kind: mechanic.
- summary: a piece of his tail, his wings or the baby that reaches past the top or the bottom
  of the picture is left out whole.
- params: the shared `LeavesOut` clip with rows 0 through 223.
- switch: Fixed.
- A figure drawn at a room position `p` → it is placed on the screen at `p − view` on each axis,
  16-bit wrapping, read signed [RP-tail-figures, RP-clip-wrap]
- Offer the figure with [`LeavesOut`](../game/sprite-draw-list.md#spritepiecesleftout) using
  rows 0 through 223. The shared clip places each piece or omits it with no slot
  charge [RP-tail-figures, RP-clip-top, RP-clip-bottom, RP-clip-wrap].
- checked: oracle (the fight row's prepared tail and wings, which first differ at cut 1027 when
  clipped pieces are kept); constructed.

### BodyParts
- kind: mechanic and quirk.
- summary: his body is drawn part by part; a part well beyond the screen's edges is left out
  whole, and a piece that falls off the top or the bottom keeps its slot but doesn't show.
- params: the parts' admission window and
  [sinking clip](../game/sprite-draw-list.md#spritepiecessink).
- switch: Fixed.
- His look at position `p` → the body figure of that look, placed at `p − view` on
  each axis, 16-bit wrapping, read signed [RP-body, RP-body-cull]
- His own shake with frames left over 0 → the body's place moves one pixel left when his run
  count mod 4 is 2 or 3, one pixel right when it is 0 or 1, before its parts are placed; the
  draw spends one of the frames left. With none left → it stays [RP-body-jitter-left,
  RP-body-jitter-right, RP-body-still]
- His shake moves the body alone: the tail, the wings, the baby and the door stay where their
  own entries put them [RP-body-jitter-left]
- A part → calculate each signed 16-bit origin coordinate `p` by adding the body's
  coordinate `b` and the part's offset `a`. On that axis let `k = 1` when
  `(b mod 65,536) + (a mod 65,536) ≥ 65,536` and zero otherwise. Test `p + k`
  against −128 through 383 on each axis. Outside on either axis → the part offers
  no pieces. Inside → offer it at the unadjusted origin `p`. This admits −129
  and excludes 383 when the addition carries [RP-body-cull, RP-body-gone,
  RP-body-part-window].
- An admitted part uses `SinksCarryingColumn` and `Wrapping`. Its pieces
  keep their positions and settings through the same draw-list rules as other
  extended actor figures. Offer one request per part in content order. The next
  part starts at the cursor its preceding part left
  [RP-body, RP-body-hidden, RP-body-carry, RP-body-part-window, RP-body-part-draw].
- All parts outside the window → the body offers no pieces and takes no slots
  [RP-body-gone].
- checked: oracle (chain-any-0006-E0B5 cuts 577, 682, 702, 866, 870, 874,
  879 to 881, 1027 to 1028 and 1082 to 1084, selected body spans). Constructed
  (RP-body, RP-body-cull, RP-body-hidden, RP-body-carry, RP-body-part-window,
  RP-body-part-draw, RP-body-gone, RP-early-view, RP-early-view-before,
  RP-body-jitter-left, RP-body-jitter-right, RP-body-still). An onscreen shake
  and the large-piece column carry are constructed.

### PartPalettes
- kind: mechanic.
- summary: his tail, wings and body share one palette, the hurt palette while he is hurt;
  the baby keeps its own and the door its own.
- params: none.
- switch: Fixed.
- With `Normal` for his parts (`FightParts`) → the tail, wings and body use
  Ridley's owner, assigned row 7 in Ceres, shared with `Doors`
  (`TheDoorsColours`) [RP-order-late, RP-body, RP-recorded-fight, RP-figure-colours].
- `Hurt` → those requests use `Owner(Flashing)`, row 0 in Ceres, including for adjusted figures
  authored with a nonzero row [RP-hurt, RP-figure-colours].
- No parts this run (no `FightParts`) → the body uses Ridley's owner
  [RP-order-early, RP-recorded-waiting, RP-figure-colours].
- The baby uses `Own`, so each piece keeps its authored row
  [RP-order-early, RP-order-late, RP-hurt, RP-figure-colours].
- The door drawn with him uses the `HisDoor` owner, row 2 in Ceres
  (`TheDoorsColours`) [RP-door-still, RP-recorded-door-shift-1, RP-figure-colours].
- checked: oracle (the part colours, as `FightParts`; the body's palette taken from them agrees
  with the room's own choice when it draws him on all 1,113 cuts of his fight in
  `chain-any-0006-E0B5`; the door's pieces at every cut it is drawn with him);
  constructed (RP-figure-colours).

### DoorWithHim
- kind: mechanic and quirk.
- summary: the door he draws stays where it is in the room, shakes sideways with the station,
  and parks the pieces it can't show.
- params: the shifts, −4 px and −1 px.
- switch: Fixed.
- The door he draws is the actor right after him, his room's door: the room's content places
  it there (§22, `ActorsArrive`). The input holds a door only when the actor after him is one
  (23.1); with no door in it → no door draw [RP-order-parts]
- The door at room position `(x, y)` when eligible for the borrowed draw → use Ridley's
  supplied closed-door figure at `x` plus the shift and line `y mod 256`. The draw uses
  the same figure for either eligible beat. The view leaves the screen origin fixed
  [DP-borrowed-art, RP-door-still, RP-door-view, RP-recorded-door-still].
- The shake's frames left `f`, `f mod 4` = 2 → the shift is −4 px [RP-door-shift-4,
  RP-recorded-door-shift-4]
- `f mod 4` = 3 → −1 px [RP-door-shift-1, RP-recorded-door-shift-1]
- `f mod 4` = 0 or 1 → 0 px, whatever the shake's layers or motion [RP-door-still,
  RP-door-shift-0, RP-recorded-door-still]
- The door uses [`Parks`](../game/sprite-draw-list.md#spritepiecespark). Its origin row
  after the door's projection is always from 0 to 255 [RP-door-still, RP-door-park,
  RP-door-park-low].
- The draw is `Capped` (23.1) [RP-door-park]
- checked: oracle (`chain-any-0006-E0B5`, every cut the door is drawn with him: 1,585 of
  1,585 agree; held unshaken, 1,553); constructed.

### ColoursWhere
- kind: output.
- summary: each colour set his turns show goes over the owner whose colours the pieces or the
  picture that wear it are drawn in.
- params: none.
- switch: Fixed.
- Each set goes over its owner as an `actors::ColourRun` (§22.5), its colours that owner's
  colours in order from the first (MECHANISMS' `render::palette` row); a set shorter than the
  owner's colours leaves the rest as they are. His colours, over `Ridley`, are fourteen: his
  body's eleven, then his eye's three. The owners are §22.5's [RP-colours-eye, RP-colours-body,
  RP-colours-getaway]
- The baby's set (`BabyCries`) → its fifteen colours over `Baby` [RP-colours-eye]
- The eye's set (`EyeFadesIn`) → his colours over `Ridley`: his body's black, the colour his
  placing set as the fade's goal and the room already shows when it finishes brightening,
  then the eye's set [RP-colours-eye, F-room-fade, F-eye-first]
- The body's set (`BodyFadesIn`) → his colours over `Ridley`: the body's set, then his eye as its
  fade left it, the set its last step names; and the body's set over `RidleySpecies`
  [RP-colours-body, RP-colours-body-eye]
- The end of the coast (`GetawayBackdrop`) → the fifteen colours for Ridley's flyby body over
  `Flyby`, and the same eight wall colours over two owners. `WallTiles` colours the tiles of the
  room's walls. `Doors` colours the getaway wall figures that appear at the sides when the
  flyby begins (`GetawayWalls`), sharing their colours with the doors that use that owner
  (`TheDoorsColours`) [RP-colours-getaway]
- The flyby's body colours (`GetawayPicture`) → their fifteen over `Flyby` [RP-colours-flyby]
- So the eye's and body's fade changes the doors' colours too, and his body shows in the hurt
  colours the frames he is hurt, while the door of his room keeps its own.
- checked: oracle (the waking's and the getaway's colours, as `ColoursTogether`: on every frame
  of `chain-any-0006-E0B5` from 145 to 1269, his owners' colours as these sets leave them).
  Constructed. The room's tiles already hold the walls' eight in the recording, so the
  constructed case distinguishes the `WallTiles` lay.

### 23.2 Order that matters

The early draws are made during his turn: they read his tail, wings and baby as his turn
leaves them, the door as its last turn left it, the view before this frame's scroll, and the
shake's frames left as his turn finds them. The body and the late draws read every actor as
the turns leave it (§22), the view after the scroll, and the shake's frames left after the
turns and before the quake counts this frame: a shake started this frame is in it. Within a
draw, the pieces come in the figure's order. The early draws come before Samus's picture, the
body after hers and her shots', and the late draws after every other picture of the room. Every
order here is in the vectors' `after` tables.

## Source references

- [src/population/encounter.rs](../../../crates/clean/actors/src/population/encounter.rs)
  - `EncounterAdmission` (`WarningCandidate::warning_rules`, `WarningEncounter::admit`,
    `WarningEncounter::begin`, `WarningEncounter::restore`)
  - `WarningTakesHisPlace` (`LiveWarningEncounter::advance`, `LiveWarningEncounter::save`,
    `LiveWarningEncounter::leave`)
  - `PopulationStage` (`WarningRules::progress`)
- [src/population.rs](../../../crates/clean/actors/src/population.rs)
  - `WarningTakesHisPlace` (`ActorTurns::head`, `Replacement::step`, `waiting_turn`)
- [src/bosses/ridley/outcome.rs](../../../crates/clean/actors/src/bosses/ridley/outcome.rs)
  - `PopulationStage` and `WarningEnds` share `CeresDefeat` for the run's boss identity.
- [src/bosses/ridley/colours.rs](../../../crates/clean/actors/src/bosses/ridley/colours.rs)
  - `ColoursWhere` (module, `RidleyRun::colour_runs`, `RidleyRun::flyby_colours`)
- [src/passage_fade.rs](../../../crates/clean/actors/src/passage_fade.rs)
  - `FadeStepsTaken` (`FadeSteps`, `FadeSteps::taken`)
- [src/bosses/ridley/fight/picture.rs](../../../crates/clean/actors/src/bosses/ridley/fight/picture.rs)
  - `FightParts` (`FightColours`, `FightFacing`, `FightFlash`, `FightParts`, `FlashHalf`,
    `TailIntent`, `TailTipLook`, `WingIntent`)
  - `FightPictureOrder` (`FightPictureOrder`, `FightPictureStage`)
- [src/bosses/ridley/fight/ribs.rs](../../../crates/clean/actors/src/bosses/ridley/fight/ribs.rs)
  - `RibsBeat` (`FightRibs`, `RibBeat`, `RibWait`)
- [src/bosses/ridley/fight/wings.rs](../../../crates/clean/actors/src/bosses/ridley/fight/wings.rs)
  - `WingsBeat` (`FightWings`, `WingCount`)
- [src/bosses/ridley/tail/flight.rs](../../../crates/clean/actors/src/bosses/ridley/tail/flight.rs)
  - `GetawayBackdrop` (`FlightTail::run`)
- [src/shaft/lights.rs](../../../crates/clean/actors/src/shaft/lights.rs)
  - `BeaconCycles` (`Lights::step`)
  - `PlatformTurns` (`Lights::step`)
- [src/bosses/ridley/art.rs](../../../crates/clean/actors/src/bosses/ridley/art.rs)
  - `BodyParts` (`RidleyArt`)
  - `TailFigures` (`LinkFigure`, `RidleyArt`)
- [src/bosses/ridley/picture.rs](../../../crates/clean/actors/src/bosses/ridley/picture.rs)
  - `BodyParts` (`HisPicture::body_draw`, `body_piece`, `body_pieces`, `shaken`)
  - `DoorWithHim` (`door_draw`, `door_shift`)
  - `PartPalettes` (`HisPicture::parts_palette`)
  - `PictureOrder` (`HisPicture::side_draws`, `HisPicture::body_draw`, `HisPicture::early_draws`,
    `HisPicture::late_draws`, `HisPicture::tail_and_wings`)
  - `TailFigures` (`HisPicture::tail_and_wings`)
  - `TopEdgeClip` (`clipped`)
- [src/shaft/overlay.rs](../../../crates/clean/actors/src/shaft/overlay.rs)
  - `OverlayAppears` (`OverlayPlacement`, `OverlaySpriteUpload`, `ShaftOverlay`,
    `ShaftOverlayPhase`, `place_shaft_overlay`)
  - `OverlayRumbles` (`BurstPoint`, `BurstWait`, `OverlayTurn`, `RumbleBurst`, `RumbleParticle`,
    `RumbleTurns`, `ShaftOverlayPhase`, `StartShaftRotation`, `overlay_figure`,
    `turn_shaft_overlay`)
  - `ShaftTilts` (`StartShaftRotation`)
- [src/shaft/rotation.rs](../../../crates/clean/actors/src/shaft/rotation.rs)
  - `ElevatorReached` (`EarlierShaftPose`, `ElevatorAnimation`, `ElevatorLock`, `ShaftPlacement`,
    `elevator_reached`, `turn_shaft`)
  - `ShaftTilts` (`ShaftRotation`, `TiltDirection`, `TiltSample`, `TiltTrack`, `turn_shaft`,
    `turn_shaft_rotation`)
- [src/clock.rs](../../../crates/clean/actors/src/clock.rs)
  - `DoorParticipation` and `VentInView` share `is_in_window`.
- [src/population/participation.rs](../../../crates/clean/actors/src/population/participation.rs)
  - `DoorParticipation` (`DoorParticipationPolicy::is_selected`, `ContactPopulation::prepare`,
    `ContactPopulation::restore`)
  - `DoorContactVisit` (`PopulationSelection::visit`, `DoorState::meet`, `DoorContactReceipt`)
- [src/population/roster.rs](../../../crates/clean/actors/src/population/roster.rs)
  - `ActorsTakeTurns` (`StationActors::schedule`, `ScheduledActors::take_turns`)
- [src/vent.rs](../../../crates/clean/actors/src/vent.rs)
  - `VentDrawFollowsShaft` (`MountedVent`, `MountedVent::run`, `VentDrawOffset`,
    `projected_vent_offset`)
  - `VentInView` (`MountedVent::run`)
- [src/warning.rs](../../../crates/clean/actors/src/warning.rs)
  - `WarningArt` (`sound::MusicRequest`, `WarningEffects`, `WarningEffects<'a, T>::load_art`,
    `WarningInputs`)
  - `WarningEnds` (`CountdownStart`, `EscapeActivation`, `WarningEffects`, `WarningInputs`,
    `WarningRules::activation`)
  - `WarningGlow` (`WarningEffects`, `WarningInputs`, `WarningInputs::allows_glow`, `step_glow`)
  - `WarningHeading` (`WarningEffects`, `WarningEffects<'a, T>::subtitle_and_type`, `WarningInputs`,
    `hold_heading`)
  - `WarningTyping` (`WarningEffects`, `WarningEffects<'a, T>::type_next`)
- [src/warning/picture.rs](../../../crates/clean/actors/src/warning/picture.rs)
  - `WarningArt` (`WarningArtUpdate`, `WarningColourPair`, `WarningColourWrite`, `WarningContent`,
    `WarningForeground`, `WarningPalette`, `WarningPictureUpdates`, `WarningPictureUpdates<'_,
    T>::copy_colours`, `WarningSheet`)
  - `WarningGlow` (`WarningColourWrite`, `WarningContent`, `WarningPalette`,
    `WarningPictureUpdates`, `WarningPictureUpdates<'_, T>::glow_colours`)
  - `WarningHeading` (`WarningContent`, `WarningPalette`,
    `WarningPictureUpdates`, `WarningTextWrite`)
  - `WarningTyping` (`WarningContent`, `WarningContent::can_accept_phase`, `WarningPalette`,
    `WarningPictureUpdates`, `WarningTextWrite`)
- [src/warning/schedule.rs](../../../crates/clean/actors/src/warning/schedule.rs)
  - `WarningSchedule` (`warning_schedule`, `is_ordered`)
- [src/warning/text.rs](../../../crates/clean/actors/src/warning/text.rs)
  - `WarningHeading` (`PositionedGlyph`, `WarningSubtitle`)
  - `WarningTyping` (`PositionedGlyph`, `WarningEnglishCell`, `WarningEnglishProgram`,
    `WarningEnglishProgram::new`, `WarningEnglishProgram::cells`,
    `WarningEnglishProgram::terminal_rest`, `WarningStroke`, `WarningTerminalRest`)
- [clean/actors/src/bosses/ridley/fight.rs](../../../crates/clean/actors/src/bosses/ridley/fight.rs)
  - `RibsBeat` (`RibLook`)
  - `WingsBeat` (`WingBeat`)
- [clean/actors/src/bosses/ridley/getaway/progress.rs](../../../crates/clean/actors/src/bosses/ridley/getaway/progress.rs)
  - `GetawayPass` (`FlybyProgress`, `FlybyTurn`, `GetawayState`, `PushAside`)
  - `GetawayPicture` (`FlybyBabyBeat`, `FlybyBeats`, `FlybyWingBeat`)
- [clean/actors/src/bosses/ridley/outcome.rs](../../../crates/clean/actors/src/bosses/ridley/outcome.rs)
  - `WarningEnds` (`CeresDefeat`)
- [clean/types/src/ceres_shaft.rs](../../../crates/clean/types/src/ceres_shaft.rs)
  - `ShaftTilts` (`ShaftView`)
- [clean/actors/src/warning/state.rs](../../../crates/clean/actors/src/warning/state.rs)
  - `WarningArt` (`WarningArtProgress`, `WarningPhase`, `WarningState`, `WarningState::ready`)
  - `WarningEnds` (`WarningPhase`, `WarningState`)
  - `WarningGlow` (`WARNING_GLOW_LOOKS`, `WarningGlow`, `WarningState`)
  - `WarningHeading` (`HeadingHold`, `WarningPhase`, `WarningState`)
  - `WarningTyping` (`WarningPhase`, `WarningState`, `WarningTypingProgress`)
