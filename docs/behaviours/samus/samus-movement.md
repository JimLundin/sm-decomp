# Samus moving through the world: behaviour spec

Mechanisms: types::button, types::suit

What the player sees Samus do when she runs, stops, turns, crouches, rolls, jumps, spins, falls,
wall-jumps and lands, and how the world's blocks, slopes, solid enemies, floors, walls and
ceilings stop her. Vectors:
[`scenarios/vectors/samus-movement.toml`](../../../scenarios/vectors/samus-movement.toml).

## Header

**Scope.** Area crate `player`, module `player::movement`.
One domain, because the player sees one thing: Samus moving through
the world. It covers her speeds and position, how her pose follows from input and the world where
that changes her speeds, and her collision with blocks, slopes and solid enemies.

**Not in this spec yet** (each an input where it feeds us; §10): animation timing, liquids,
bomb jumps, grapple, the shinespark (and what the speed booster starts there), pushes
from conveyors and quicksand, and what a cell she reaches then does
(`TouchedCells` says which she reaches; `OtherBlockKinds` how each kind meets her motion). The
speed booster's part in her motion is in: her dash's cap (`Dash`) and the faster start of her jumps
(`Jumping`). A hit's knockback and the backward leap are in (§12); the damage and the hit itself
are samus-health's and the hitter's. The [flashback](../screens/screens-flashback.md#ringssweep)
gives a late ring push in the intro (§12, `RingPush`). Ridley's flyby shove is §13.

**A newly created Samus** (§1.5). Another owner creates her: the intro's lend
([samus-intro-entry](samus-intro-entry.md)'s `SamusEntersTheIntro`) and the new game's start
([screens-arrival](../screens/screens-arrival.md)'s `ANewGameBegins`). The creators hand this domain
her
place (her position, §1). Her pose (§2) as she is made is the intro's lend's for its creation
(samus-intro-entry's `SamusEntersTheIntro`); the new game's, facing the screen, comes from
screens-arrival's `ANewGameBegins`, which hands it on with her place. Where and how she is made
are the creator's; the rest of her State as she is made is this domain's (`NewlyCreated`). This
includes
her motion, the previous draw's jump button and her travels.

**Stood facing left by the intro** (§1.6). The intro stands her still facing left as each of its
rooms starts ([world-intro-rooms](../world/world-intro-rooms.md)' `PlaceSamusInIntroRoom`) and as
its
playback hands her over ([samus-intro-turns](samus-intro-turns.md)' `FinishIntroControlTurn`, the
standing-left hand-off). What that does to her movement State is this domain's
(`TheIntroStandsSamusLeft`): her pose and her two latest pose choices.
[Appearance](samus-appearance.md#placedstandingleft)
owns her clip and figure. The pose history of the intro's
carry is samus-intro-turns' (`RememberIntroPose`).

**The room she asks about** (§8, `SamusMotionAsksSpans`, `TheRoomRefuses`). Her motion meets the
room through the shared `types::World`, the room as Samus meets it. Its
question is a span of her body in [world-blocks](../world/world-blocks.md)' words (its §1.3, her
motion's
questions): a first cell `(x, y)`, each 0 to 4,095; the way it steps, `Down`, `Left` or `Right`;
and its length, 1 or more cells. Its answer is world-blocks' §1.4 "what her motion meets of a
span", one answer per cell in the span's order, where the room may refuse a cell. A touch of a
cell answered per touch is a question too (`OtherBlockKinds`), which the room may refuse; the
solid enemies, in the room's order, are not a question it refuses (`SolidEnemies`). The span and
its answer are shared `types` items, and world-blocks answers them itself as `types::World`,
which refuses a span cell only when it falls outside the room.
A refused frame carries the question and the room's reason. The room counts cells
under [PastTheEdges](../world/world-blocks.md#pasttheedges), so a cell past the right
edge can be answered from the next row.

**Room contacts.** `TouchedCells` gives ordered `types::ReachedTouch` and
`types::InsideTouch` values. The
room answers each successful span element with a `types::SpanCell` containing its
`types::Cell` in the room and the existing `types::Block`. Both receipts carry the answered room
cell for the
blocks. Each reached receipt contains its existing `types::Touch` for doors and
movement observations. Inside receipts keep the existing reported coordinate and
carry `types::InsidePoint`. A refused
span or touch keeps its existing question coordinate. [World
blocks](../world/world-blocks.md#7-order-that-matters)
owns what the contacts do and when those effects reach the camera.

**Equipment.** The player turn supplies `player::equipment::Equipment` from
[EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin) for `HowSheIsDrawn`.
Movement gives Appearance its
selected figure as `player::appearance::Figure` with the `player::pose::Sprite` it chose.
The sprite choice uses the suit and spin selected for that turn.

**Notation.** A quantity written `P.S` is a pixel part and a subpixel part, each 16 bits, in hex:
`2.C000` is 2.75 px. A signed one has a sign in front: `-4.E000` is 4.875 px a frame upward or
leftward. Positions are her body's centre; x grows rightward, y grows downward. A frame reads the
pad the player holds when it starts.

**Switches.** Each entry's `switch` says how it may be changed: `none`, it is fixed, the numbers it
names included; `parameter`, the numbers its `params` give may be set to other values (the values
given are the vanilla game's, the ones the vectors check); a **Toggle**, a named rule of its own
that may stand in for it (`WordwiseTopSpeed`'s `Exact`). Where `params` name a table, as
`SpeedBuildsAndBrakes`' do, its numbers are parameters too; the rows of a table whose `params` read
"none (the table is data)", the pose chart's, are fixed.

---

**Controller exchange.** The player reads the intro's returned
`types::save_files::ControlBindings` and a `player::controls::ControllerSample`.
Each sample carries
two `types::Set<types::ControllerButton>` values, held and newly pressed. Each may be any
subset of the twelve buttons. The player
returns two `types::Buttons` sets. The HUD reads the same pad and bindings. Either
owner can refuse its input with the affected `types::save_files::Control`.

## 1. What the player can tell about Samus

Every quantity here is something the player sees or can measure frame by frame.

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| accepted floor response | optional `FloorResponse`, carrying the response kind and signed `VerticalSpeed` in 1/65536 px/frame immediately before that response | a touchdown, bounce or continued turn has different sound and motion | output (sound transport and samus-appearance); `AcceptedFloorResponse` |
| touchdown cue opportunities | ordered named `SoundRequest`s, each with its sound identity, library and queue allowance | touchdown and ending a spin can sound separately | output (sound transport); `TouchdownRequests` |
| touchdown graphics opportunity | `bool` | a touchdown can start dust or a splash when appearance admits it | output (samus-appearance); `TouchdownRequests` |
| transition firing aim | optional `FiringDirection`, defined below; a publication, not a distance | a shot made while her pose changes keeps the intended gun direction | output (weapons-projectiles `CannonOrigin` through caller-held pending aim) |
| latest directional travels | `DirectionalTravels`, a complete map from named `Direction` (Down, Left, Right, Up) to signed `TravelDistance`, wrapping `P.S` in 1/65536 px | how far each ordinary move got after the world stopped it; firing carries these distances into a shot, including fractions | output (weapons-projectiles `InheritedMotion`); caller-held memory as `TravelledDistances` says |
| position | x, y: `P.S`; wraps mod 2^32 | where she is drawn | every move; output |
| her position after her moves | x, y: `P.S` | the mini-map shows the cell her moves leave her in, before the aim change's step and the pose change move her, so a step or a push that takes her across a screen's edge shows there a frame later | output of the frame's first step (§12): the mini-map of the HUD's domain reads it (a hitter reads her position as the frame starts instead); each frame works it out, so it isn't State; `MovesAsShePosed` |
| horizontal speed | signed `P.S`, rightward positive | how fast and which way she walks, runs or drifts, before the dash | `SpeedBuildsAndBrakes`, `TurningRound`, `DriftInTheAir`, `Landing`, `WallsAndCeilings` |
| dash | `P.S` ≥ 0 | the extra speed from holding run, added the way she is moving (her facing when her horizontal speed is 0); it carries into a jump or the ball (the mockball), and with the speed booster her jumps start faster by it | `Dash`, `TurningRound`, `Jumping` |
| vertical speed | signed `P.S`, downward positive; at 0, also whether she is falling (§1.2) | how fast she rises or falls; on the ground, a speed she keeps without moving by it, except as the ball or while her body changes shape | `RisingAndFalling`, `Jumping`, `Landing`, `Moonfall`, `FollowingTheGround`; output (samus-appearance reads `vertical speed after her moves`, §1.4) |
| bounces | count 0..=2 | how many times the ball has bounced since it last rested | `Landing` |
| the y a placement put her at, if any | y: `P.S`, or none | the screen scrolls after her vertical move as measured from where pose fit or a change of shape placed her this frame (`PoseFitAfterMoves`, `ShrinkingLowersSamus`), a placement of 0 px included, so the scroll doesn't chase those placements; with none, it measures from where it last saw her. The camera reads only its pixel part and keeps its own subpixel; the subpixel given is hers at the frame's start (`PoseFitAfterMoves`) | output (the camera's domain reads its pixel part; each frame works it out, so it isn't State) |
| rising | `bool`, at the frame's end | the view aims lower while she rises, so it shows more above her; her vertical speed can't tell it at a rise at 0, or on the frame whose pull spends the rise, where the speed already points down (`RisingAndFalling`) | output (the camera's domain reads it) |
| pose | §2 | the sprite | every behaviour; output |
| dashing | `bool`, at the frame's end | her run's pace and, with the speed booster, its stages towards boosting (samus-appearance); her dash can't show it, since crouched she goes on dashing with a dash of 0 (`Dashing`) | `Dashing`; output |

### 1.2 What she remembers

Some of what she does depends on what came before. These are behaviours, told by what the player
sees; how the model keeps them is the implementer's choice. A vector shows them by its lead-in
frames (the vectors' format), never by a value in its start, with three exceptions: falling at
0 on the ground (below), which a start gives as `falling`, and jump held through and dashing
(below), which a start may give.

- **Carrying on.** Her horizontal motion either follows the pad (it builds while she holds a side,
  and in the air it stops when she lets go) or carries on by itself (it brakes on the ground and
  keeps building in the air with the pad let go). It carries on after a jump or a fall she started
  with a dash (`Jumping`), while a spin jump drifts (`DriftInTheAir`), through a wall jump
  (`DriftInTheAir`), and while she skids (`TurningRound`). It follows the pad again once she stops
  braking (`SpeedBuildsAndBrakes`), halts, lands (`Landing`), hits a wall or ceiling
  (`WallsAndCeilings`), or takes off (`Jumping`), or stops steering during a turn
  (`TurningRound`).
- **Skidding.** A skid is her moving against her facing: she turned round, or reversed a spin, and
  travels against her new facing (the old way, unless she was already skidding, `TurningRound`). A
  turn from a standstill is a skid of zero: its first frame brakes, so she doesn't creep until the
  frame after (`TurningRound`). Whether she skids is output: the camera leads her backwards while
  she does, a skid of zero included, which a speed of 0 can't show (MT2).
- **Her dash.** The dash she builds running stays hers, through jumps and into the ball, until a
  halt takes it, for as long as she is dashing; a dash she has while not dashing is lost the next
  frame she moves (`Dash`).
- **The moonfall** (`Moonfall`).
- **How long jump has stayed held** across draws that update jump history: a count from 0
  to 65,535, which a landing or a turn's end can make a press. Read by `Jumping` (jump held through).
- **Landed or ended the frame before**: `bool`, whether, the frame before, she landed or a turn's
  or a landing's animation ended and handed over its pose; it lasts one frame. Read by `Jumping`
  (jump held through), whose press comes the frame after.
- **Jump held through is state a caller gives and reads back.** A caller starting mid-play (a
  saved moment, a frame from a record) gives both parts: any count from 0 to 65,535, and either
  value of the frame before, in any pose. At the end of every frame it reads both back, as the
  next frame starts from them. Nothing else in her start limits them: standing still with a count
  of 5 and the frame before `true`, jump held counts as a press on her first frame and she takes
  off (C-held-built), and the counts past the window act as `Jumping` says (C-held-long,
  C-held-edge, C-held-wrap).
  A vector gives them as `before.jump_held` and `before.handover`, and compares them as
  `after.jump_held` and `after.handover` (C-held-landed).
- **A spin carried on**, which can ready a wall jump (`WallJump`). A start in a spin or a wall
  jump has that pose chosen once, the choice before it neither a spin nor a wall jump.
- **Dashing** (`Dashing`): whether she is dashing, from a run with run held until something
  ends it. Like jump held through it is State a caller gives and reads back, in any pose and
  with any dash: a vector gives it as `before.dashing` (default false) and compares it as
  `after.dashing`. It is also what keeps her dash hers: a start with a dash and not dashing has a
  dash she is to lose (`Dash`), so a start whose dash stays hers gives `dashing`.

A vector starts at a moment where none of this is in play: her motion follows the pad unless she
is skidding, a dash she has is hers to keep only as `dashing` says (below), and a vertical speed of 0 means she stands on the ground,
except in the air: in a jump (its take-off included, and the spring ball's hop, which is in the
air from the frame it starts until a landing rests it), a spin, a fall or a wall jump, and in a
turn in a jump or a fall, where it means she has just started to fall. Every other pose is on the
ground. The take-off counts as in the air because the moment she changes into it she is rising
(`Jumping`), so in scope it never starts at a vertical speed of 0, and its upward speed is a rise,
not one kept on the ground (J3, W16). On the ground a vertical speed other than 0, downward or
upward, is one she keeps there, or that the ball moves by (`FollowingTheGround`): the speed itself
shows it, so a start may have one. An upward one there is a rise she keeps (`RisingAndFalling`,
C-ground-rise-kept).

**Falling at 0 on the ground.** The ball, or her body while it changes shape, can be on the ground
and falling at a vertical speed of 0, which moves her unlike no vertical speed
(`FollowingTheGround`). In any other pose on the ground she keeps it and moves as with none, until
she leaves the ground or changes shape (`FollowingTheGround`, BG3). Only a push hands her back so
(a bomb jump's end, at its peak, beyond this spec, or a knockback's end, §12): otherwise a landing
leaves her no vertical motion, the ball falling at 0 walks off the same frame, and a change of
shape falling at 0 grows the speed the same frame. So no lead-in short of a knockback reaches it, and a start
says it outright: the vectors' `before.falling`. A vertical motion, on the ground, is a vertical speed other than 0
or falling at 0.

### 1.3 What she reads from the world and the player (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| prior selected sprite | shared `Sprite` (`Plain`, `ScrewAttack`, `SpaceJump`, `OtherSuit`) from the actual figure selected before movement; independent of current items and the figure newly selected this frame | `TouchdownRequests` |
| cinematic | `MovementCinematic`, active or inactive | `TouchdownRequests` |
| cannon headings | imported named `FiringDirection` for each ordinary straight-jump and moonwalking pose; the gun direction, independent of walking-facing | `TransitionFiringAim` |
| pad | held: run, jump, shoot, left, right, up, down, aim up, aim down; just pressed: each of them, held this frame and not the frame before | most behaviours |
| items switched on | `types::Set<types::Item>` from `session::progress::Inventory::items_switched_on` | the item checks below |
| her equipment | `player::equipment::Equipment` from [EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin) | `HowSheIsDrawn` |
| world | the shared `types::World` (the header): the answers to the spans of her body she asks, cell by cell (`SamusMotionAsksSpans`), and to each touch of a cell answered per touch (`OtherBlockKinds`), each of which the room may refuse (`TheRoomRefuses`); and the solid enemies, in the room's order, which it never refuses (`SolidEnemies`) | §8 |
| spin turned far | `SpinTurn`, `FarEnough` or `NotFarEnough` | `WallJump` |
| her animation's end | none, an end, or an end unless a jump: the end her animation reaches this frame, known from the frame's start (samus-appearance's `ClipEnds`) | `PoseFollows`, `AnimationEnds` |
| elevator | `ElevatorMotion`, moving or held | `RidingTheElevator` |
| the frame's hit | none, or a hit with its side and push time (§12), known before her moves and read by the frame's second step (§12, the frame's two steps) | `PushTime` |
| frame parity | `Even` or `Odd`: the game's frame count, alternating every frame | `BlocksStopFlush` |
| body size | each pose's half-width and half-height in px (`radius`): the game's data, for any pose, the one the step chooses included. A frame's moves use the body of the pose she starts it in; the chosen pose's body is read within the frame only where it grows (`PoseFitAfterMoves`) or a change of shape lowers her (`ShrinkingLowersSamus`), and otherwise first holds on the next frame, so a record's body at a frame's end can still be the body she started it in (J1's spin start shows 21 px). While a moving elevator carries her facing the screen (`RidingTheElevator`), the caller gives, as the body of the pose she starts the frame in, the body she had as the ride began, which the ride keeps, not the body of facing the screen (her y there is the elevator's). After a creation (§1.5) her body is 0 px by 0 px until a frame's start gives her pose's: in the intro, its room's first turn gives the standing body, 5 px by 21 px, before her moves (any-intro-2219:1); after the new game's start it stays 0 by 0 through every recorded cut of the elevator's ride that follows (any-ceres-arrival:3 to :4996), the body she had as the ride began. The intro's stand (§1.6) leaves her body as it was | §8, `PoseFitAfterMoves` |

**The items she reads**, of progress's `Item`s, and what each changes. "With" an item, here and
below, means with it switched on:

| Item | What it changes here |
| --- | --- |
| `HiJumpBoots` | her jump and wall jump speeds (`Jumping`) |
| `SpaceJump` | the jump again in a spin (`Jumping`) and the wall jump's let-go (`PadChart`) |
| `MorphBall` | without it, a change into `Morphing` is refused (`PoseFollows`) |
| `SpringBall` | the ball's hop (`PadChart`) and which ball a morph ends in (`AnimationEnds`) |
| `ScrewAttack` | the wall jump's let-go (`PadChart`) |
| `GravitySuit` | the liquid boundary, outside scope (§10) |
| `SpeedBooster` | her dash's cap (`Dash`) and the speed every jump and wall jump starts at (`Jumping`); what else it does starts the shinespark and is out of scope (§10) |
| `Bombs`, `GrappleBeam`, `XRayScope` | none of her motion: what they do is other domains' (§10) |

### 1.4 What a frame reports for her animation (Outputs)

Samus-appearance steps her animation in two halves (samus-appearance §6): the end it reaches, before this
domain's step, and the rest after it, from the step's results. These are the results it reads,
each an output of the step; none is State.

| Output | Type | Read by |
| --- | --- | --- |
| dashing after her moves | `bool`: `dashing` as her moves leave it, before the pose change (`Dashing`) | samus-appearance (`RunPace`, `BoostStages`) |
| dash began, dash lost | `bool` each (`Dashing`) | samus-appearance (`BoostStages`) |
| handed over | `bool`: her animation's end handed over her pose this frame (`AnimationEnds`) | samus-appearance (`HandOverSlowdown`) |
| heading down | `bool`, as her moves leave it, before what they met acts and before the pose change (`RisingAndFalling`) | samus-appearance (`RisingHold`) |
| vertical speed after her moves | signed `P.S`, downward positive: her vertical speed (§1) at the point `heading down` is read, before what her moves met acts and before the pose change (`RisingAndFalling`) | samus-appearance (`FastFall`) |

It also reads, as they are: the pose she starts the frame in and the one she ends it in (§2; the
one an animation's end hands over is `AnimationEnds`' choice), the standing animation's restart
(`AimingAndShooting`) and the near-wall test's outcome (`WallJump`).

### 1.5 A newly created Samus

When another owner creates her (the header), she has no past: her whole State is made from the
creation's place and pose, and nothing of a State she had before carries over. In the new game's
start she was running left, seated on a slope and last pushed right as the intro ended, and the
new Samus keeps none of it (N-ceres). The creation reads nothing else, and it is not a frame: she
makes no move, the pad and the chart choose no pose, and no output of §1 or §1.4 is reported. Her
first frame starts from the State below. The entry covers a creation standing still, aimed
forward, facing left, right or the screen (§2), as both creators make her; a creation in any
other pose is out of scope (§10).

### NewlyCreated
- kind: mechanic.
- summary: a newly created Samus stands at rest where and as she is made, with nothing under way
  and nothing remembered.
- params: none.
- switch: none.
- A creation at a place, standing still, aimed forward, facing left, right or the screen (§2) →
  her position is the place, its subpixel parts included, and her pose is the one she is made in
  [N-intro, N-ceres, C-new-left]
- So her body, which the caller gives each frame (§1.3), is 0 px by 0 px until a frame's start
  gives her pose's (§1.3, body size).
- → her horizontal speed is 0 and her dash 0, and she is not dashing (`Dashing`). Her motion
  follows the pad and she isn't skidding (§1.2) [N-intro, N-ceres, C-new-left]
- So her zero speed points the way she faces, as any zero speed does (§1's dash).
- → her vertical speed is 0 and she isn't falling at 0 (§1.2), so standing she has no
  vertical motion; her bounces are 0 [N-intro, N-ceres, C-new-left]
- → she isn't seated on a slope (`SlopesCarry`) [N-intro, N-ceres, C-new-left]
- → jump held through is a count of 0, with nothing landed or ended the frame before (§1.2), and
  the previous draw's jump button (`Jumping`) is up [N-intro, N-ceres, C-new-left]
- → the pose she is made in counts as her latest pose choice, with none before it, so it is
  neither a spin nor a wall jump (§1.2, a spin carried on) [N-intro, N-ceres, C-new-left]
- → no push time is left and no push is under way (§12). The knockback's side is `Left`: no
  rule reads a side before a hit gives one (`PushTime`), so the player can't tell it
  [N-intro, N-ceres, C-new-left]
- → no shove from Ridley's flyby is pending or under way, and no release speed is saved (§13)
  [N-intro, N-ceres, C-new-left]
- → her latest directional travels are all four zero (`TravelledDistances`), so firing before her
  first ordinary move hands a shot no motion [N-intro, N-ceres, C-new-left]
- checked: oracle (N-intro, N-ceres); constructed (C-new-left).

### 1.6 Stood facing left by the intro

The intro stands her still facing left at three moments (the header): as the Zebes fight's room
starts, the first after the lend's creation, and as the discovery's room starts, both
world-intro-rooms' `PlaceSamusInIntroRoom`; and at the playback's standing-left hand-off,
samus-intro-turns' `FinishIntroControlTurn`. Like a creation, the stand is not a frame: she
makes no move, the pad and the chart choose nothing, and no output of §1 or §1.4 is reported. Her
place at a room's start is world-intro-rooms', written after the stand.

### TheIntroStandsSamusLeft
- kind: mechanic.
- summary: the intro stands her still, aimed forward, facing left, and keeps the rest of her
  State.
- params: none.
- switch: none.
- The intro stands her → her pose is standing still, aimed forward, facing left (§2)
  [R-stand-fight, R-stand-handoff, R-stand-discovery, C-stand-turns, C-stand-kept]
- → that pose counts as her latest pose choice, and the latest choice she had before it counts as
  the one before (§1.2, a spin carried on) [R-stand-fight, R-stand-handoff, R-stand-discovery,
  C-stand-turns, C-stand-kept]
- So at the fight's start the choice before is the latest the lend's creation left, facing the
  screen (R-stand-fight). The record there shows the same as it shows for no choice before, and
  no rule tells the two apart: the earlier choice is read only for a spin carried on, and neither
  is a spin (§11, question 26). At the hand-off and the discovery, standing left already, both
  choices are standing still facing left.
- → the rest of her State is kept: her position, its subpixel parts included, her speeds and
  dash, whether she is dashing, falling, skidding or carrying on, her bounces, her seat on a slope,
  jump held through and the previous draw's jump button, the knockback, the flyby shove and her
  travels [R-stand-fight, R-stand-handoff, R-stand-discovery, C-stand-turns, C-stand-kept]
- So her body, the caller's (§1.3), is as it was: 0 px by 0 px at the fight's start, from the
  lend's creation, until the room's first turn gives the standing body before her moves; 5 px by
  21 px at the hand-off and the discovery. No rule here reads her body between the stand and that
  turn.
- Leaves to: her clip's playhead and her figure
  ([PlacedStandingLeft](samus-appearance.md#placedstandingleft)),
  and the pose history of the intro's carry (samus-intro-turns' `RememberIntroPose`).
- checked: oracle (R-stand-fight, R-stand-handoff, R-stand-discovery); constructed
  (C-stand-turns, C-stand-kept).

---

### BoundActions
- summary: after the intro, Samus responds to the player's own jump, run, aim and
  shoot buttons in Ceres.
- kind: mechanic.
- switch: none.
- params: none.
- On a new-file Station turn → use the bindings from [ChooseFile](../run/save-files.md#choosefile)
  returned by [IntroLendsSamusEquipment](samus-intro-entry.md#introlendssamusequipment).
  The usual directions request left, right, up or down respectively. Demo play, saved
  arrivals and other direction maps are outside this rule. [C-bound-default, C-bound-swap,
  C-bound-shared]
- A held or newly pressed button → include every bound run, jump, shoot, aim up or aim
  down action in the corresponding set. Count a press independently of the held sample.
  Ignore buttons without a corresponding action. [C-bound-default, C-bound-swap, C-bound-shared]
- Two actions on the same button → request both and leave the same sample available for
  [item controls](../interface/interface-hud.md#bounditemcontrols). [C-bound-shared,
  C-bound-items-shared]
- An unrecognised movement assignment → refuse the sample with the affected control.
  No input is consumed. [C-bound-refuse, C-bound-mixed]
- **Order that matters.** More than one unsupported assignment → the Station caller
  reports the first movement refusal in Run, Jump, Shoot, AimUp, AimDown order before any
  item refusal. Both owners must accept before the turn runs. This only identifies
  unsupported input. [C-bound-refuse, C-bound-mixed, C-bound-items-refuse]
- checked: constructed (the bound action cases).

### DrawnControls

- kind: mechanic
- summary: the next cannon can distinguish a fresh press at the previous draw from a held button.
- switch: none
- Logical player draw visit after the cannon and pose updates → remember the physical
  held and newly pressed sets separately.
  The same visit supplies Jumping's held sample [R-controls-launch, R-controls-after-launch].
- No draw visit → keep both sets. An admitted draw with an empty newly pressed set replaces
  the old newly pressed set with empty [C-controls-missed-draw, C-controls-empty-draw].
- At the next cannon visit, map the retained physical fresh set through the current file's
  shoot binding. Current held and current fresh remain separate samples.
  Read the carried history before the current draw can replace it
  [C-controls-remapped, C-controls-released, C-controls-held-is-not-fresh,
  C-controls-current-fresh-released].
- Checkpoint the carried controls. Restore through the supported Player State
  representation and compare both physical sets before the next reader or writer
  [C-controls-restored, C-controls-remap-after-skip, C-controls-remap-after-empty].
- checked: oracle (R-controls-launch, R-controls-after-launch); constructed (C-controls-missed-draw,
  C-controls-empty-draw, C-controls-remapped, C-controls-released, C-controls-restored,
  C-controls-remap-after-skip, C-controls-remap-after-empty, C-controls-held-is-not-fresh,
  C-controls-current-fresh-released).

Player retains the two physical `types::Set<types::ControllerButton>` fields in its
controller sample. The missing retained shape is `player::controls::DrawnControls`.
A caller starting mid-play supplies both sets from the last draw. In the constructed
sequences the starting history is explicitly empty. The reader uses
`types::save_files::ControlBindings` under BoundActions. Projectiles receives the
separate `projectiles::ShootButton` and `projectiles::ShootPress` inputs under
[HoldingShoot](../weapons/weapons-projectiles.md#holdingshoot)
and [ShotSpacing](../weapons/weapons-projectiles.md#shotspacing). The three supplied
fields of `projectiles::CannonInput` are `shoot`, `new_press` and `previous_new_press`.
Apply BoundActions' independent sample and refusal rules before supplying them.
The draw visit in passage is owned by
[PassageJumpHistory](../game/passage-jump-history.md#passagejumphistory).

## 2. Her pose as the player sees it

| Part | Values |
| --- | --- |
| body | `Upright`, `Crouched`, `Ball`, `SpringBall` |
| action | `AgainstWall` (pressed to the wall she ran into), `Crouching`, `Leaping` and `Recoiling` (§12), `Falling`, `Jumping` (a straight jump, or the spring ball's hop), `Landing` (the moment she touches down from a jump, a fall or a spin, before she stands still), `Moonwalking`, `Morphing`, `Rolling`, `Running`, `Spinning`, `StandingUp`, `Still`, `TakingOff`, `Turning` (on the ground or in the air), `Unmorphing`, `WallJumping` |
| facing | `Left`, `Right`, `Screen` (facing the player; counts as `Right` wherever a side is needed, the way her speed points included: C-screen-skid) |
| aim | the arm's direction: `Forward`, `Up`, `UpForward`, `DownForward`, `Down`; it changes only the sprite, except for `AimingAndShooting` |
| turn | for `Turning` only, the turn she is in: `Fall` (in a fall), `Ground` (on the ground, upright or crouched), `Jump` (in a take-off or a straight jump), `MoonwalkJump` (the moonwalk's jump, still on the ground). The player sees it as what she was doing when she turned; `AnimationEnds` hands over a pose by it, and the pad chart reads `MoonwalkJump` as a turn on the ground. `Fall`, `Jump` and `MoonwalkJump` are upright: crouched she turns only from the crouch, on the ground (`PadChart`), so a crouched turn is always `Ground`; how a crouched turn aimed up, down or up-forward moves her with a vertical speed she keeps on the ground is open (§11, question 22) |
| landed from | `player::pose::LandedFrom`, the source of a `Landing`: `Jump` (a straight jump or a fall, upright), `Spin` (a spin or a wall jump). The two look different, and one lasts longer than the other. Both move her as standing still |
| gun | `Drawn` (her gun held out in front, a sprite of its own), `Stowed`; only upright `Running`, `Jumping` and `Falling` aimed `Forward`, and `Landing` from `Jump` aimed `Forward` (drawn firing), show it `Drawn`; every other pose has it `Stowed`. It changes only the sprite and the pad chart's rows (`PadChart` says what draws and stows it) |
| legs | `Striding` (drawn moving forward), `Together`; only an upright `Jumping` aimed `Forward` with the gun `Stowed` can be `Striding`, every other pose has them `Together`. It changes only the sprite (`PadChart` and `AnimationEnds` say which) |

The `turn`, `landed from`, `gun` and `legs` values are listed alphabetically; their order means
nothing.

**Forward** is the side she faces, **back** the other side; holding forward means holding the pad
towards her facing.

**Aim in a turn.** While `Turning` she keeps the aim she had just before (`PadChart`), apart from
one case `TurningRound` gives.

**Her body while it changes shape** is the body she changes into: crouched while `Crouching` or
`Unmorphing`, a ball while `Morphing` (whether it is the spring ball is decided when the animation
ends, `AnimationEnds`), upright while `StandingUp`.

**What the sprite shows beyond these parts** follows from the inputs, and moves her the same
(`HowSheIsDrawn`).

The ball `Still` is the ball at rest. While her body grows or shrinks, she moves as
`SpeedBuildsAndBrakes` says. The frame a crouch or a morph starts, she is lowered
(`ShrinkingLowersSamus`); the frame a taller pose starts, pose fit places her (`PoseFitAfterMoves`).


### HowSheIsDrawn
- kind: output.
- summary: her action, facing and equipment give the sprite for her pose.
- params: none.
- switch: none.
- `Spinning` or `WallJumping` with `Spin::ScrewAttack` or `Spin::SpaceJump` from
  [EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin) →
  the corresponding `Sprite::ScrewAttack` or
  `Sprite::SpaceJump` [original only]
- Otherwise facing the screen with `Suit::Varia` or `Suit::Gravity` from `EquippedSuitAndSpin` →
  their shared `Sprite::OtherSuit` [original only]
- Otherwise → `Sprite::Plain` [original only]
- The first liquid rule will distinguish entering a spin from continuing one. Liquid
  effects and animation progress are outside this rule's scope (§10).
- checked: original only in the movement vector file, which compares the pose parts.
  The [player turn tests](../../../crates/clean/player/tests/samus_appearance_retained.rs)
  compare the three spin sprites with their sound offers.
  The [elevator test](../../../crates/clean/player/tests/samus_movement_vectors.rs)
  varies the items in C-elevator and compares the front-facing sprite and the rest of the turn.

---

## 3. On the ground

### SpeedBuildsAndBrakes
- kind: mechanic.
- summary: how her horizontal speed builds towards a top speed, brakes and halts, by what she is
  doing.
- params: the speed-up step and the top speed for each activity (the table); the brake, 0.8000 a
  frame.
- switch: parameter, the top speed's test is `WordwiseTopSpeed`'s.

| She is | Speeds up by | Top speed |
| --- | --- | --- |
| running | 0.3000 | 2.C000 |
| rolling as a ball | 0.C000 | 3.4000 |
| moonwalking | 0.C000 | 0.8000 |
| in a straight jump or the spring ball's hop | 0.C000 | 1.4000 |
| in a spin jump or a wall jump | 0.C000 | 1.6000 |
| falling, upright or as a ball | 0.C000 | 1.0000 |
| turning round | 0.C000 | 0.0000 |

- Cells: running; rolling as a ball; moonwalking; in a straight jump or the spring ball's hop; in
  a spin jump or a wall jump; falling, upright or as a ball; turning round.
- A frame whose pose moves her → she moves horizontally by `speed + dash × way`, `way` being +1
  or −1 as her horizontal speed points (her facing when it is 0) [R2, R61, R144, J1]
- A skid whose speed is 0 when she moves, one braked to exactly 0 this frame → the move of 0 goes
  the old way, against her facing, not along it [CE1, C-skid-zero-enemy]
- So only a solid enemy shows it: a move of 0 reaches no cells and blocks never stop it
  (`TouchedCells`, `BlocksStopFlush`), but an enemy against her on the old side halts her and
  clears her y subpixel (`SolidEnemies`). A skid of 0 at the frame's start brakes below zero
  first, so it moves the new way.
- Left and right both held → her motion reads it as the side she faces held, never as back held
  [original only]
- Following the pad while running, moonwalking, rolling or turning, or in the air as §5 says →
  each frame she gains the step, `speed + step`, up to the top speed (`WordwiseTopSpeed`), and
  moves along her facing [R2, R61, R76, R95, R97, C-cap]
- Carrying on along the ground → she brakes instead, `speed − 0.8000` a frame [R133, R1, R87]
- Carrying on along the ground, braking would take her below zero → she stops (horizontal speed
  0) and follows the pad again; a spin's skid ends as `DriftInTheAir` says [original only]
- Standing, crouched or against the wall → the pad doesn't move her: she moves by her dash only,
  then halts (horizontal speed 0, dash 0, following the pad) [R77, R47, R49, R107, R18,
  C-attempt-idle-empty, C-attempt-idle-zero-touch]
- While her body changes shape, or as the ball at rest on the ground following the pad with a
  vertical motion (a vertical speed, or falling at 0: §1.2, `FollowingTheGround`) → she moves by
  her dash only and keeps both speeds [R48, R89, R128, R129, BG1, BG2]
- Facing the screen → she doesn't move at all and keeps her speeds: no move, no ground pull and
  no slope's lift or push [C-elevator, C-screen-skid, C-attempt-screen]
- The ball at rest on the ground, following the pad, with no vertical motion → it moves by its
  dash only and halts after that move [R43]
- The ball at rest, braking or skidding → it rolls like running, with its own speeds, and keeps
  its dash (the mockball) [original only]
- checked: oracle (the running, ground and turning vectors; samus-mockball,
  samus-bomb-jump-vertical; BG2, the ball at rest falling at 0; CE1, a skid braked to 0 moving
  the old way); original only (braking below zero: R98 and R123 start `Still` following the pad,
  so they halt as standing does; left and right both held); constructed (C-screen-skid, facing
  the screen she keeps her speed; C-skid-zero-enemy, a skid braked to 0 on the ground).

### Dash
- kind: mechanic.
- summary: the extra speed she builds running with run held, and its cap, higher with the speed
  booster.
- params: the gain, 0.1000 a frame; the cap, 2.0000, and 7.0000 with the speed booster.
- switch: parameter.
- With the speed booster → the cap `c.s` is 7.0000; without it, 2.0000 [MB1, SB1, SB2, WB1,
  C-booster-dash, C-booster-dashcap-a, C-booster-dashcap-b, C-dashcap-b]
- Running with run held, the dash before the step has `below(pixel, c) or below(subpixel, s)`
  (`below` as `WordwiseTopSpeed` gives it) → it grows, `dash + 0.1000` [R2, R61, R97, R144,
  C-dashcap-a, MB1, SB1, C-booster-dash, C-booster-dashcap-a]
- Running with run held, neither part below → it becomes the cap [C-dashcap-b, SB2,
  C-booster-dashcap-b]
- So without the booster 2.F000 grows to 3.0000 and then snaps to 2.0000, and with it 7.F000 grows
  to 8.0000 and then snaps to 7.0000 (both invisible in vanilla: growing from below, the dash
  meets its cap exactly). With the booster 3.0000 grows on (C-booster-dash), and without it
  snaps to 2.0000 (C-dashcap-b).
- **Building speed.** From a standstill with run held her speed reaches its top, 2.C000, within 15
  frames, and the dash grows 0.1000 a frame: 2.0000 after 32 frames, and with the booster 7.0000
  after 112. A frame's move is her speed and her dash together, `speed + dash`: 4.C000 at most
  without the booster and 9.C000 with it (SB2), well inside the 15 px a move may go
  (`BlocksStopFlush`). Her top speed itself is the same with the booster or without.
- **What ends the dash** is the same with the booster or without: a halt (standing, crouched,
  against the wall, a wall stop, the ball letting go: MB4), a pose change that halts her, a turn
  or a spin reversed (the dash joins her speed), the end of a turn, and a dash she has while
  not dashing (below). It carries through jumps and spins and into the ball (MB3, the mockball: the ball
  rolls 3.4000 and the booster's 5.0000, 8.4000 a frame).
- No other moving activity gains dash, taking off included (`Jumping`; W16, R95, R133).
- Not dashing (`Dashing`), with a dash → the next frame she moves, the dash is gone (0) before
  that move [C-dash-lost-not-dashing, C-takeoff-loses-dash]
- So dashing, the same move keeps it (R8J, C-dash-kept-dashing).
- So a dash she is to lose is a dash she has while not dashing: a pose change that ends her
  dashing and leaves the dash's value on her leaves one. It is gone (0) in any other moving
  activity too. Standing and against the
  wall (`SpeedBuildsAndBrakes`), a wall stop (`WallsAndCeilings`), a turn's end
  (`AnimationEnds`), the falling ball letting go (`DriftInTheAir`) and a spin reversed
  (`TurningRound`) each take it (0).
- checked: oracle (running vectors with run held; W16 for a dash lost; the speed booster: MB1
  samus-mockball:27, the dash growing past 2.0000; SB1 and SB2, samus-shinespark-right:74-75,
  growing to 7.0000 and held there; WB1 item-wave-beam:7, 2.0000 growing to 2.1000; MB3 and MB4,
  samus-mockball:101 and 110, the ball rolling with the booster's dash, then letting go);
  constructed (C-dashcap-a and C-dashcap-b, the cap's part-by-part test without the booster, and
  C-booster-dash, C-booster-dashcap-a and C-booster-dashcap-b, with it; C-dash-lost-not-dashing
  and C-dash-kept-dashing, a dash outside a run with run held lost while not dashing and kept
  while dashing).

### Dashing
- kind: mechanic and output.
- summary: she dashes from a run with run held until a halt, a turn or the pad's let-go ends it;
  her dash's size doesn't say whether she does.
- params: none.
- switch: none.
- A frame's moves run in two parts for her dashing: her moves (`MovesAsShePosed`, the pose she
  starts the frame in), then the pose change. `dashing after her moves` is `dashing` once the
  first part is done.
- Running with run held → she is dashing from her moves on [C-dash-begins, C-dash-kept-run, W20]
- Her moves as standing still not facing the screen (a landing's too), as against the wall, as
  any turn, or her moves halting her (a wall stop, `WallsAndCeilings`; either ball at rest on
  the ground following the pad with no vertical motion; either ball falling, following the pad
  with neither side held) → she stops dashing in her moves, a dash her run began that frame
  included [C-dash-stand, C-dash-landing-moves, W17, C-dash-against-wall, C-dash-turn-moves,
  C-dash-begins-wall, C-dash-jump-wall, C-dash-ball-rest, C-dash-spring-rest, C-dash-ball-fall]
- The pose change taking a let-go effect of the pad chart other than `none` (she follows the pad
  again, as running, dash 0, or horizontal speed 0, dash 0, following the pad: `PadChart`), the
  backward leap's let-go (`BackwardLeap`), a spin
  reversed, or either ball turning round → she stops dashing at the pose change, after her moves
  (a wall jump's let-go with the screw attack or space jump takes no effect, `PadChart`)
  [AS1, MB4, PL3, C-dash-letgo-run, C-dash-letgo-crouched, C-dash-fall-letgo, C-dash-spin-reversed,
  C-dash-ball-turn, C-leap-letgo-dash]
- So anything else leaves her dashing as she was: crouched, where her dash is 0 (C-dash-crouched),
  facing the screen, whose moves don't end it, and on the elevator's ride, where no pose is
  chosen (`RidingTheElevator`; C-dash-screen), a spin let go (C-dash-spin), the frame she lands, until the
  landing's own moves (C-dash-landing), the frame a turn starts, though her dash joins her speed,
  until the turn's own moves (C-dash-turn-start), and a let-go effect that a landing or an
  animation's end replaces (`PoseFollows`: C-dash-landing-letgo, C-dash-takeoff-end).
- Not dashing at the frame's start, dashing from a run in her moves → `dash began` [C-dash-begins,
  W20, C-dash-begins-wall]
- Dashing at the frame's start or from a run in her moves, not dashing at the frame's end →
  `dash lost` [C-dash-stand, C-dash-letgo-run, C-dash-begins-wall, W17, AS1, MB4]
- So a run into a wall that starts her dashing reports both: the dash began, and the wall stop
  ended it (C-dash-begins-wall).
- checked: oracle (the records' `dashing` on every frame of play in the domain, each rule on
  the frames it alone decides: a run with run held starting it, 89; ended in her moves by a
  running wall stop 9, standing 5, a landing's moves 13, a turn's moves 12, a wall stop in the
  air 5; at the pose change by "as running" 19, "she follows the pad again" 9, the ball's halt
  2, a fall's "dash 0" 3, a spin reversed 15, a ball turning 3, the backward leap's let-go 1
  (PL3); and kept crouched, against 13
  frames a crouch ending it would miss; W20 a dash begun, W17 one ended by a landing's moves, AS1 and MB4
  at the pose change, and the recorded vectors' `after.dashing`); constructed only (no record
  decides them: against the wall's own moves, C-dash-against-wall; either ball at rest,
  C-dash-ball-rest and C-dash-spring-rest; the falling ball, C-dash-ball-fall; facing the screen
  and the elevator's ride, C-dash-screen; a let-go replaced, C-dash-landing-letgo and
  C-dash-takeoff-end); constructed besides (C-dash-begins, C-dash-kept-run, C-dash-begins-wall,
  C-dash-stand, C-dash-crouched, C-dash-letgo-crouched, C-dash-turn-start, C-dash-turn-moves,
  C-dash-letgo-run, C-dash-spin, C-dash-spin-reversed, C-dash-landing, C-dash-landing-moves,
  C-dash-ball-turn, C-dash-fall-letgo, C-dash-jump-wall, C-leap-letgo-dash).

### TurningRound
- kind: mechanic.
- summary: turning round, or reversing a spin, makes her skid the old way and brake before she
  goes the new way.
- params: none of its own (turning's speeds are `SpeedBuildsAndBrakes`').
- switch: none.
- Turning round, on the ground or in the air, reversing a spin (a spin facing the other way: any
  spin, from its first frame on, §1.2), or the ball turning round → her dash joins her horizontal
  speed, `speed + dash` (dash 0), and she keeps travelling the old way, now against her new
  facing: a skid [R1, R80, R87, SR1]
- She brakes until the speed is spent (`SpeedBuildsAndBrakes`, `DriftInTheAir`), then builds the
  new way (turning's top speed is 0, so only the creep below). When the turn ends she loses her
  dash (`AnimationEnds`).
- Every turn and every spin reversed leaves her skidding, whatever she was doing before: her
  speed, the dash added, then points against her new facing.
- The moonwalk's two turns, its jump and the one holding the way she walks, the turns that keep
  her facing (`PadChart`) → they leave her skidding too: her speed points against her facing,
  back the way her sprite looks, though the moonwalk carried her along her facing [MT2, CE3,
  C-moonwalk-turn]
- So the turn's first frame brakes that speed to 0 (the moonwalk's top speed, 0.8000, is one
  frame's brake), and only the camera, which reads the skid, shows which way it pointed.
- A spin reversed while she is already skidding (travelling against her old facing, which is the
  way she now faces) → that frame she moves the old way (`MovesAsShePosed`), and from the next
  frame the same speed points the other way, back along her old facing, and goes on braking as a
  skid [W14]
- So turning from a standstill slides her 0.C000 every other frame the new way: the speed goes 0,
  0.C000, 0, because turning's top speed is 0 and `WordwiseTopSpeed` keeps 0.C000 over 0 once
  (R93, R94).
- A crouched turn is a turn like any other: her dash joins her speed and she skids, so from a
  standstill its first frame brakes and she creeps from the frame after [CE4, C-crouch-turn-skid]
- Turning with no button held at all, on the ground or in the air, or on the ground holding only
  buttons that bring no pose change (run, shoot or jump alone: the chart's last row for turning
  on the ground, `PadChart`) → her skid ends after that frame's move: she keeps her horizontal
  speed, which now follows the pad and points along her new facing [R133, R64, R11, R12]
- So a skid braked to exactly 0 ends there too.
- Turning in the air holding any such button → she keeps skidding: the speed still points the old
  way, and the skid ends only as `SpeedBuildsAndBrakes` says, when braking would take it below
  zero [R141, R142]
- Turning on the ground over a drop → she sinks by the ground pull (`FollowingTheGround`: her
  speed, subpixel part included, plus 1 px) a frame instead of falling [W11, TL4]
- In the air she turns under gravity (`RisingAndFalling`), except in the moonfall, where a turn
  sinks as this one on the ground does (`Moonfall`).
- A turn in a jump or a fall begun aimed `DownForward` → it is aimed `Down`, and ends so
  (`AnimationEnds`) [original only]
- A turn in a jump or a fall has one sprite for `DownForward` and `Down`, and it is `Down`.
  Crouched, the same sprite is `DownForward`; no grounded pose aims `Down`.
- checked: oracle (samus-input-poses turns, samus-screw-attack; R133 for letting go, R11 and R12
  (samus-input-poses:120-121) for run held on the ground: braked to 0 at 120, she creeps 0.C000 at
  121, which a skid kept at 0 would not; R141 for run held in the air; SR1 for a spin reversed in
  its first frame, which skids; TL4 for the sinking onto a floor; W11 for the sinking over air,
  subpixel and all; W14 for a spin reversed while skidding; MT2 for the moonwalk's jump, chain-0014-96BA,
  as chain-0232-D5A7:18 and samus-input-poses:119 show it too; CE3 for the moonwalk's turn
  holding the way she walks; CE4 for a crouched turn's skid); constructed (the sinking;
  C-moonwalk-turn, C-crouch-turn-skid); original only (the aim of a turn begun aimed
  `DownForward`).

### Firing directions

`FiringDirection` names where the gun fires. It is distinct from movement's four-way
`Heading`: diagonal firing and the facing retained while firing vertically are observable
parts of the cannon direction. All ten variants below are valid pose-content inputs and
publication values; a publication forwards its supplied variant unchanged.

| Variants | Player-visible meaning |
| --- | --- |
| `Left`, `Right` | horizontally left or right |
| `DownLeft`, `DownRight`, `UpLeft`, `UpRight` | diagonally in the two named directions |
| `DownFacingLeft`, `DownFacingRight` | straight down with the gun on the left-facing or right-facing body |
| `UpFacingLeft`, `UpFacingRight` | vertically upward with the gun on the left-facing or right-facing body |

The two vertical facings must remain distinct even though their shots travel along the same
axis. These are named choices, not angles rounded to a movement direction.

### TransitionFiringAim
- kind: output.
- summary: a pose change can preserve the gun direction for a following cannon attempt.
- params: none.
- switch: none.
- An ordinary pose change enters an upright straight jump, shoot pressed this frame, with no
  shinespark handover → publish the new jump pose's cannon heading [C-aim-jump-press, C-aim-jump-up].
- A ground turn begins from moonwalking, its moonwalk-jump variant included → publish the
  old moonwalking pose's cannon heading, whether shoot is held or released [C-aim-moonwalk-turn,
  C-aim-moonwalk-jump].
- Any other ordinary pose change, or ordinary selection keeps the same pose → no publication
  [C-aim-jump-held, C-aim-jump-released, C-aim-same-pose].
- This output publishes only a new heading. The caller retains pending aim across save and
  restore as an optional FiringDirection. The interval lifetime and ordering are in
  [PrePopulationWeapons](../game/population-schedule.md#prepopulationweapons).
- The heading comes from pose content, not her horizontal speed or the new turn's facing.
  Moonwalking faces the way she walks while her gun points back, so its content heading matters.
- checked: oracle (M0:80 to 81, pending at 81 and absent at 82);
  constructed (C-aim-jump-press, C-aim-jump-up, C-aim-jump-held, C-aim-jump-released, C-aim-same-pose,
  C-aim-moonwalk-turn, C-aim-moonwalk-jump).

### AimingAndShooting
- kind: quirk and output.
- summary: changing into another running pose steps her 1 px forward.
- params: the step, 1 px.
- switch: parameter.
- A frame whose pose is chosen, by the pad chart and not replaced by what her moves met
  (`PoseFollows` items 2 and 3), as a running pose other than the one she is in (running with
  another aim, but also from standing, from a landing, or from any pose whose pad chart row leads
  into running) → she moves 1 px forward, by the facing she had at the frame's start, after that
  frame's moves and the ground pull, without a speed change [A1, W12, W17, W18,
  C-attempt-aim-no-growth, C-touch-aim-step]
- Running, the pad chart's let-go row keeping her running pose (no other row fits and her
  horizontal speed at the frame's start isn't 0, `PadChart`) → the kept pose counts as chosen: she
  moves the 1 px forward on top of the braking move, every frame she brakes so, the frame her dash
  joins her speed and the frame braking takes the speed to 0 included [AS1, AS2, AS3]
- So a row whose next pose is the one she is in already (forward held, running forward) brings
  no step (C-cap), and a landing or a fall that replaces the pad's running pose brings no step, and an animation's
  end handing over a pose neither brings nor cancels it.
- A block or a solid enemy in the way of the step puts her against the wall instead
  (`WhatSamusMovesMet`), so a standing start next to a wall with the pad asking to run leaves her
  against it. Against the wall with forward held is the same: the row into running brings the
  step, the wall she is against stops it, and she stays against the wall where she is (R18, R88,
  R117, R149). A wall stop that frame while running puts her against the wall too, without a step
  (`WhatSamusMovesMet`).
- A solid enemy within the step's reach (`SolidEnemies`) → it stops the step with no move at all
  [C-aim-enemy]
- One she already touches still clears her y subpixel, as any test against one does
  (`SolidEnemies`; C-aim-enemy). A block in the way stops it as any horizontal move
  (`BlocksStopFlush`): by whole pixels up to the face, at most the 1 px, with her x subpixel
  written FFFF or 0, so a face less than a pixel ahead moves her that part of a pixel
  (C-aim-short).
- After the step → the floor and ceiling checks of `SlopesCarry` don't run, so it can leave her
  bottom edge in a sloped floor's solid part [C-aim-slope]
- Standing, unaimed and not landing, holding shoot → the standing animation restarts [original
  only]
- checked: oracle (A1, the step; W12 standing into running, W17 and W18 a landing into
  running, W19 standing into running against a wall; R18, R88, R117 and R149 against the wall
  with forward held; AS1 the let-go frame her dash joins her speed, AS2 the next, braking, AS3 the
  frame braking takes her speed to 0); constructed (C-aim-short, C-aim-enemy, C-aim-enemy-stop,
  C-aim-slope, C-cap); original only (the shot).

### RidingTheElevator
- kind: mechanic.
- summary: facing the screen on a moving elevator, she goes down with it.
- params: the descent, 1 px a frame.
- switch: parameter.
- Facing the screen on a moving elevator → she moves down 1 px a frame, and nothing else of hers
  changes, her speeds, dash, dashing and pose included [C-elevator, C-dash-screen]
- On that ride, whatever the pad → she keeps the pose she has, and the frame reports nothing
  handed over [C-elevator-jump, C-elevator-side]
- So the ride is decided before a pose is chosen: jump pressed, which on foot takes off
  (C-elevator-jump), and a side held, which on foot turns or runs (C-elevator-side), change
  nothing.
- A solid or stepped block stops that move as any downward move (`BlocksStopFlush`); a sloped
  surface under her there is out of scope.
- So a stop of that move is found at the bottom edge of the body the caller gives for the ride
  (§1.3).
- checked: constructed (C-elevator; C-elevator-jump and C-elevator-side, a pad held on the
  ride).

---

## 4. Leaving the ground

### Jumping
- kind: mechanic.
- summary: how she takes off, starts a spin or a hop, jumps again with space jump, and takes off
  again with jump held through a landing.
- params: jump 4.E000 upward (hi-jump 6.0000); wall jump 4.A000 (hi-jump 5.8000); ball bounce
  1.0000, and an adjusted one at least 1.0000 (the rise after bounce 1 is it less 1 px,
  `Landing`); the crouch lift 10 px; space jump's window, 2.80 to 5.00; jump held through, a
  count of 1 to 8 frames (and 32,777 to 65,535); with the speed booster, a jump or a wall jump
  starts faster by half the dash's pixel part and all of its subpixel part (the share's arithmetic,
  the half and the carry lost, is fixed: only whether it applies, by the item, and the speeds it
  adds to are the game's to set).
- switch: parameter.
- The first poses of a straight jump (taking off) → she doesn't steer: she moves by her dash only
  and follows the pad; she gains no dash (`Dash`); she doesn't move vertically and the pull
  doesn't act [J3, W16]
- A dash she has while not dashing (§1.2) is gone (0) before that move, so taking off from a
  crouch she doesn't move at all and the jump that follows follows the pad (W16); dashing, she
  moves by it and keeps it (C-takeoff-loses-dash, C-takeoff-keeps-dash).
- The frame she changes into a take-off → she starts rising at the jump speed, without moving
  vertically that frame [J2, PF1]
- The frame she changes into a take-off from a crouch without aim → she is also lifted, `y − 10`
  (`PoseFitAfterMoves` says when) [PF1]
- Starting a spin jump, or the spring ball's hop from the ground → she rises at the jump speed
  [J1, C-spring-hop]
- **The speed booster's higher jump.** With the speed booster, a rise that starts at the jump
  speed or the wall-jump speed (a take-off, a spin start, the spring ball's hop from the ground
  and again on landing with jump held, space jump's jump again, a wall jump's kick) → it starts
  faster by her dash as the frame's moves left it, `d.e`: from the speed `p.s` it would have, the
  pixel part is `p + ⌊d ÷ 2⌋` and the subpixel part `(s + e) mod 2^16`, the carry out of the
  subpixel part lost [MB2, WB1, R8J, C-booster-carry, C-booster-walljump, C-booster-space-jump,
  C-booster-hop, C-booster-spring-land]
- So it gains half the dash's pixel part, rounded down, and all of its subpixel part: a dash of
  5.0000 adds 2 px (MB2: 6.0000 with hi-jump becomes 8.0000), 0.F000 adds 0.F000 (R8J: 6.F000),
  2.1000 adds 1.1000 (WB1: the dash grown that frame, 7.1000). Where the subpixel parts carry, the
  carry is lost: J1's spin start, its dash 1.7000, rises at 4.5000 with the booster, slower than
  4.E000 without (C-booster-carry). Without a dash, or without the booster, the speed is the
  plain one (SJ1 has the booster and no dash).
- A take-off comes from standing, a landing, a crouch or a turn, which leave her no dash (they
  halt her, or the dash joined her speed), so in vanilla it gains nothing. The ball's bounces
  count as no jump: each rises at the bounce speed, with the booster too (C-booster-bounce).
- Starting a straight jump or a fall with a dash → she carries on along her facing, so a running
  jump keeps its drift [original only]
- Starting a straight jump or a fall without a dash → she follows the pad [W16, J3]
- With space jump, falling in a spin, jump pressed, her fall speed read as 8.8 `v` (its pixel
  part's low byte and its subpixel's high byte) with `2.80 ≤ v < 5.00` → she jumps again, rising
  at the new speed that same frame [SJ1]
- So without space jump the same press does nothing: she falls on, and the pad chart's row for
  the spin keeps her spinning (C-space-jump-no-item).
- **Jump held through** (§1.2): a count of successive draws with jump held after its press.
- On a draw that updates jump history, jump held now and on the previous such draw → the count
  goes up by 1 [JH1, JH2, JH3, JH4]
- On that draw, jump up now or on the previous such draw → the count is 0
  [JH1, JH2, JH3, JH4]
- The caller carries the previous draw's jump button and replaces it with the current one
  after the update. During a door passage these draws can continue while motion and pose
  choice are paused. Each draw updates the count and preserves the landing or animation-end
  memory. The passage holds history between these draws. The `jump_history` vectors give
  the count in draws (`frames`), `last_draw_held` and `handover` in the initial and
  expected history. The inputs `drawn` and `held` say whether the cut includes a
  history-writing draw and whether jump is held. Constructed cases also give the
  controller's `pressed` signal so the fixture can distinguish the poll from the draw.
- The count goes from 65,535 to 0, and a count of 32,777 to 65,535 (jump held about 9 minutes or
  more) acts as one of 1 to 8 does below; 32,776 doesn't [C-held-wrap, C-held-long, C-held-edge,
  C-held-long-edge]
- The frame after one on which she landed from a straight jump, a backward leap, a fall, a spin or a
  wall jump (`WhatSamusMovesMet`'s rows into `Landing`, where pose fit takes the change, pushing her
  or not), or on which the animation of a turn or of a landing ended and handed over its pose
  (`AnimationEnds`), with the count at 1 to 8 → jump counts as just pressed for the pad chart that
  frame (`PadChart`), and the count is 0 before that frame's end adds to it [JH1, JH2, JH3, JH4,
  C-held-9, C-held-built, C-held-landed]
- So a landing that pose fit refuses or turns into the crouch (`PoseFitAfterMoves`) is no
  landing here: the frame after it, jump held doesn't count as pressed (C-fit-land-tunnel-held,
  C-fit-land-refused).
- Jump let go on that frame → it still counts as just pressed for the pad chart; only the frame's
  end sees it let go, and puts the count at 0 [C-held-let-go]
- So JH3 with jump let go on the landing's next frame takes off all the same (C-held-let-go).
- So with jump held through a landing she takes off from it the next frame (JH1-JH3), unless the
  count has passed 8 (C-held-9: 9). A turn's end on the way, at a count of 1 to 8, starts it
  again (JH4: pressed at 96, it is 2 at a turn's end, 7 at the next, and 1 at the landing, not 10;
  frames numbered by their start).
- The press counts only where a row names jump pressed: the fall's rows don't, and a landing
  outranks the pad (`PoseFollows`; JH4). The other rules that read a press see the pad as it is.
- checked: oracle (J1, J2, J3, and the take-off and spin vectors; W16, a take-off from a crouch
  with run held; SJ1, space jump's jump again with hi-jump; the speed booster: MB2,
  samus-mockball:42, WB1, item-wave-beam:7, and R8J, r08:187, spin starts with a dash; the crouch
  lift open: question 6;
  JH1-JH4, jump held through a landing from a straight jump and a fall, JH4 through two turns'
  ends); constructed (C-held-9, a count of 9; C-held-let-go, jump let go on the landing's next
  frame; C-held-built, C-held-long, C-held-edge, C-held-long-edge and C-held-wrap, counts a
  caller gives at the start, and C-held-landed, the two parts read back after a landing;
  C-fit-land-tunnel-held, a landing crouched instead, and C-fit-land-refused, a landing
  refused; C-walljump-hijump, the wall jump's speed
  with hi-jump; C-space-jump-no-item, the press in the window without space jump; C-spring-hop,
  the spring ball's hop; the speed booster: C-booster-carry, the carry lost, C-booster-walljump,
  C-booster-space-jump, C-booster-hop and C-booster-spring-land, each kind of rise with a dash, and
  C-booster-bounce, a bounce with one).

### FollowingTheGround
- kind: mechanic.
- summary: on the ground she is pulled down onto the floor after each horizontal move.
- params: the extra 1 px.
- switch: parameter.
- On the ground, after her horizontal move → she is pulled down by that frame's speed plus 1 px,
  `|speed| + dash + 1`, subpixel part included (1 px on a slope, `SlopesCarry`), and the floor
  stops her flush (§8; a sloped floor as `SlopesCarry` says, C-slope-roll-carry,
  C-slope-roll-carry-next, C-slope-run-off) [R2, R61, R144, W11]
- So 0.C000 pulls her 1.C000: with no floor in reach she moves all of it, her y subpixel included
  (02A9.0000 becomes 02AA.C000, W11); on a floor the flush stop hides the subpixel part.
- Walking off a ledge (the pull finds no floor) with no upward vertical speed, unless she is
  turning or her body is changing shape → she moves the whole pull, subpixel part included, and
  falls from rest from there: vertical speed 0, falling, bounces 0 [P6, C-slope-run-off]
- Walking off so with an upward vertical speed, one she keeps on the ground → she keeps that speed
  instead and rises on from there, as in the air (`RisingAndFalling`); bounces 0 [C-ground-rise]
- So a rise that a change of shape carries into a pose on the ground (the unmorph's end in the air,
  `AnimationEnds`) lasts: she keeps it there and doesn't move by it, and walking off she rises on
  in the fall's pose until the pull spends it (record only: item-charge-beam 7-16, the crouch
  rising at 2.4000 walks off and rises on in the fall; item-reserve-tank 520-521, the crouch
  rising at 2.2400 pulled 1.0000 into the fall, as C-ground-rise).
- On the ground (standing, running, crouched, turning on the ground, moonwalking, against the
  wall) → her vertical speed is kept as it is, whatever it is, and so is falling at 0 (§1.2):
  she doesn't move by it (the pull above is her only vertical move), the pull of
  `RisingAndFalling` doesn't grow it, and the floor under her doesn't land her, so it never halts
  her [HV1, HV2, HV3, AS3, AS4, C-slope-carry-kept, BG3]
- So falling at 0 changes nothing in these poses: she moves exactly as with no vertical speed, a
  walk off a ledge included (she falls from rest either way), and nothing on the ground ends it.
  Only leaving the ground does (a jump or a spin start sets the jump speed), or a change of shape
  shows it: crouching or morphing from it, she moves by it under the pull (below), 0 px, and the
  speed grows to 0.1C00 where with no vertical speed she would be pulled onto the floor (BG3).
- The kept speed plays no part in the pull either: on a sloped floor she is pulled and stopped
  exactly as with no vertical speed (`SlopesCarry`; C-slope-carry-kept). What it does change on a
  slope is the walk: a sloped floor shortens a move only at a vertical speed of exactly 0
  (`SlopesSlowTheWalk`), so a run with a kept speed covers its whole speed down or up a slope.
- While her body changes shape, or as the ball on the ground (the spring ball too), with a
  vertical motion (a vertical speed, or falling at 0: §1.2) → she moves by it under the pull
  (`RisingAndFalling`) instead of being pulled down onto the floor, and a floor she meets stops
  her as `Landing` says [HV4, BG1, BG2]
- So the ball falling at 0 moves 0 px, and a move of 0 is never stopped by blocks
  (`RisingAndFalling`): it is a walk off the ledge, as below, and she falls from rest where she
  was (BG2).
- So a change of shape that ends before a floor stops it leaves her the speed it reached (HV3),
  and the ball keeps its speed on the floor, still growing it (BG1); a move by it that finds no
  floor is a walk off the ledge, as above. With no vertical motion (no vertical speed, and not
  falling at 0) both are pulled onto the floor as standing is.
- So crouching from a run she comes to keep a downward speed: +0.E000 grows to +1.3400 in the
  crouch (samus-shinespark-left 151-155), and she keeps it crouched, through a turn on the ground
  and into the take-off at 196 (HV3). The kept speed ends when she leaves the ground: a jump or a
  spin start sets the jump speed (`Jumping`), and walking off a ledge she falls from rest, as
  above.
- checked: oracle (every ground vector; W11, a turn on the ground over air; the kept speed: HV1
  standing, HV2 turning on the ground, HV3 crouched, HV4 the crouch moving her by it, AS3 running
  and braking; samus-mockball and
  the four shinespark rows run with +0.E000 from their first frame, and samus-space-jump-chain
  and the three wall-jump rows run, brake, stand and turn with it; BG2, the ball on the ground
  falling at 0, samus-bomb-jump-vertical:1037); constructed (BG1, the ball at rest moving by its
  vertical speed: no record has the ball on the ground with one; BG3, standing falling at 0, kept
  into a crouch: no record has her upright on the ground and falling at 0).

### MovesAsShePosed
- kind: timing and output.
- summary: a frame's moves follow the pose she started it in, and the frame reports where they
  leave her.
- params: none.
- switch: none.
- The frame she changes pose → she still moves as the pose at the frame's start says: what she is
  doing, her speeds, and what a landing or a fall does, come from the pose at the frame's start
  [J1, J2, A1, W12, W14]
- Each frame → its first step (§12, the frame's two steps) reports `her position after her
  moves` (§1): where her horizontal move, the
  near-wall test, the ground pull or her vertical move, and the elevator's descent leave her,
  before the aim change's step (`AimingAndShooting`) and before the pose change's push, lift and
  lowering (`PoseFitAfterMoves`, `ShrinkingLowersSamus`) [C-after-moves-screen-edge,
  C-touch-aim-step, C-adj-aim-step, C-fit-ceiling, C-fit-land-tunnel, C-shrink-floor, C-cap,
  C-elevator]
- So on a frame without a step, a push, a lift or a lowering it is her position at the frame's
  end (C-cap, C-elevator), and otherwise it differs from it by them: standing still at 00FF.0000
  with the pad asking to run, her moves leave her at 00FF.0000 and the step takes her to
  0100.0000 (C-after-moves-screen-edge).
- checked: oracle (J1, J2, A1); constructed (C-after-moves-screen-edge and the other vectors that
  give `position_after_moves`).

### PoseFitAfterMoves
- kind: timing and mechanic.
- summary: when her new pose is taller, she is pushed clear of what is above or below her, or the
  change is refused or becomes a crouch.
- params: the 8 px look; the old body's half-height under which she can't take the crouch
  instead, 8 px (the ball's).
- switch: parameter.
- A frame ends in this order: her moves (horizontal, the ground pull or her vertical move, then
  the aim change's step), then what they met (a landing, a fall, a ceiling, a wall), then the pose
  change. Within the pose change, pose fit's push comes first, then the new pose's speeds (a
  jump's rise, `Jumping`), then the crouch take-off's 10 px lift.
- A crouch take-off's frame → the push is found from where her moves left her, before the lift:
  her y is the moves' y plus the push, less the lift, `y + push − 10` [PF1]
- A push found after the lift would differ wherever a block is within 10 px above her.
- Fitting an ordinary selection is part of the frame's step: it follows from the pose the step chose, the pose she had,
  their bodies' sizes (§1.3) and the world.
- An ordinary chosen pose differs from the one she had, doesn't face the screen, and has a body taller by
  g px, `g = new half-height − old half-height > 0` → from where her moves left her, at her old
  size, she looks g px up and g px down; otherwise there is no push [PF1, PF2, PF3, U1]
- Each look is a vertical test move of g whole px from her position, subpixel included, stopped as
  a move is, against solid enemies (`SolidEnemies`) or against blocks (`BlocksStopFlush`, its
  `Even`/`Odd` rule included, and the sloped floors of `SlopesCarry` for a look down).
- A look up → it passes every sloped ceiling [original only]
- What a sloped floor does to a look up is open (§11, question 18).
- The looks → run one after another, each seeing what the ones before it wrote: solid enemies up,
  solid enemies down, then the enemy's far-side look (below; only with an enemy on one side
  alone); then blocks up, blocks down, then the block's far-side look (only with a block on one
  side alone) [C-fit-tunnel, C-fit-land-tunnel]
- So the block look up writes her y subpixel before the block look down does, and the enemy looks
  all run before a block look writes it.
- A look refuses the change → the looks after it don't run [original only]
- Against blocks, a look of 8 px or more (the far-side look and `ShrinkingLowersSamus`'s included)
  → it is stopped by whatever a look of 8 px the same way would stop, with the room that look
  found; only when nothing stops the 8 px look is it the look of its own distance
  [C-fit-step-ceiling, C-fit-step-floor, C-fit-step-enemy]
- Against blocks, a look of under 8 px → it is that look alone, however much her body grows
  [C-fit-ceiling]
- So a stepped block decides by the half that 8 px reaches: a ball unmorphing (g = 9) with her top
  edge against a stepped block's solid lower half finds no room above, though 9 px would reach its
  air upper half; and in C-fit-ceiling the far-side look of 6 px is one look, with no 8 px look
  before it. The room on a side is how far its look got: its whole distance where nothing stopped
  it.
- A look stopped → it doesn't move her, but what stops it writes to her as a stop would (a block
  her y subpixel, FFFF looking down and 0 looking up; a solid enemy right against her clears it to
  0; a sloped floor leaves it), and the write stays whatever pose fit then decides, a refusal
  included [C-fit-ceiling, C-fit-tunnel, W13]
- A look down that a stepped block stops seats her on a slope (`SlopesCarry`).
- With nothing in reach on either side there is no push: she grows about her centre (record only:
  area-norfair:38).
- Something on one side only → the far side is looked at once more for `g − room` (blocks at her
  old size; for a push from a solid enemy, solid enemies at her new size), and unstopped, she is
  pushed away from it by `g − room` in whole px, keeping the subpixel her looks left: up from what
  is below her, down from what is above her [PF1, PF2, PF3, U1, C-fit-ceiling,
  C-attempt-fit-push]
- So on a floor with nothing above, her feet stay where they were: a body that grows by n px
  raises her centre by n px.
- A block and a solid enemy on the same side → the enemy's far-side look comes first and can
  refuse the change; then the block's far-side look and push follow, by the block's room, as if
  the enemy were not there [C-fit-land-refused, C-fit-land-pushed]
- That far-side look stopped, or something above her and something below her (blocks or solid
  enemies, in any mix) with her old body under 8 px half-height (the ball) → the change is
  refused [C-fit-ball-tunnel, C-fit-land-refused, C-attempt-fit-refuse]
- Something above her and something below her, her old body 8 px half-height or more → she takes
  crouched `Still` instead, aim `Forward`, facing as before the change; with an old body shorter
  than the crouch she rises by the difference, her feet staying where they were, and there is no
  other push [C-fit-tunnel, C-fit-land-tunnel, C-attempt-fit-substitute]
- A block on one side and a solid enemy on the other → each side's far-side look runs first, as
  in the one-side case (the enemy's, then the block's), and either one stopped refuses the change
  before the crouch or the ball's refusal is reached [C-fit-step-enemy]
- A refused change, or the crouch taken instead → the frame ends in the pose she had or in the
  crouch, and none of the chosen pose's effects on her speeds and dash come: not its pad chart
  row's (a rise, a halt, a brake, the dash joining her speed), not what her moves met (a landing's
  stop of her speeds: her horizontal and vertical speeds, and whether she carries on or skids,
  stay as her moves left them), and the crouch has no take-off (no rise and no 10 px lift)
  [C-fit-land-tunnel, C-fit-tunnel, C-fit-ball-tunnel, C-fit-land-tunnel-skid, C-fit-land-refused]
- So a landing refused leaves her in the pose she landed from, still falling at the speed her
  fall reached (C-fit-land-refused).
- So a landing crouched instead leaves her crouched, a pose on the ground, with the downward speed
  her fall reached: she keeps it there without moving by it (`FollowingTheGround`), so the next
  frame the pull holds her on the floor and the speed stays (C-fit-land-tunnel-next). It is no
  landing for jump held through either (`Jumping`, C-fit-land-tunnel-held).
- The block looks reach cells as a vertical move of their distance would, reported with the way
  `Look` (`TouchedCells`). Solid enemies decide their looks and leave no cells. What a reacting
  cell does with a look is `TouchedCells`' (§11, question 17).
- **Where a placement put her** (§1, an output of the step): the camera's scroll measures her
  vertical move from it, so pose fit's push is not a move the camera chases.
- Pose fit moves her this frame (a push, or the crouch taken instead raising her) → she is placed
  at her y pixel just after that, with the subpixel her y had at the frame's start [PF1, PF2,
  PF3, U1, W13, C-fit-ceiling, C-fit-land-tunnel]
- So the crouch taken instead from an old body already the crouch's height (crouched, aimed or
  not) raises her 0 px and leaves her unplaced, though her pose changes (C-fit-tunnel-aimed).
- So the push's pixels and the frame's moves before it are not followed, the subpixel part of
  those moves is, and what comes after the push is: the crouch take-off's 10 px lift (PF1: from
  02C0.FFFF, pushed 3 px to 02BD, lifted to 02B3.FFFF, placed at 02BD.FFFF).
- So any other frame, a growing body that finds nothing or a refused change included (and not a
  change of shape, `ShrinkingLowersSamus`), has no placement (W11, C-fit-step-enemy).
- checked: oracle (PF1, item-morph-ball:1311: crouched to the take-off, the body grows 3 px and
  she rises 3 px, then the 10 px lift, in one frame; U1, crouched to standing, 5 px; PF2, a
  landing from a jump, 2 px; PF3, a landing from a spin, 9 px; the push up from a floor in every
  recorded landing on a flat floor; area-norfair:38, a body growing 9 px in open air, no push);
  constructed (C-fit-ceiling, pushed down from a ceiling, the look's subpixel write kept, and the
  looks' cells with a far-side look under 8 px; C-fit-tunnel, a take-off between a floor and a
  ceiling crouches instead; C-fit-ball-tunnel, unmorphing there is refused; C-fit-step-ceiling and
  C-fit-step-floor, the 8 px look against a stepped block, and in C-fit-step-ceiling the cells of
  a 9 px far-side look and its 8 px look; C-fit-step-enemy, a stepped block above and a solid
  enemy below; C-fit-land-tunnel, a landing crouched instead keeps her speeds,
  C-fit-land-tunnel-next the frame after it, C-fit-land-tunnel-held its jump held through, and
  C-fit-land-tunnel-skid a skid kept through it; C-fit-land-refused, a spin landing on a solid
  enemy refused by the block's far-side look, block and enemy on the same side, and
  C-fit-land-pushed, the same landing pushed by the block's room;
  C-fit-tunnel-aimed, the crouch taken instead from a body already the crouch's height: no
  placement); original only
  (the looks' cells of the harness case W15 and of C-near-wall-item, a body growing 7 px in open
  air, which the record doesn't show; the enemy's far-side look's refusal, the mixed and
  same-side cases beyond C-fit-step-enemy and C-fit-land-refused, a look up passing a sloped
  ceiling, the seat, and the cells' reactions); the placement: how far the records' screen may
  move up or down the next frame (PF1, PF2, PF3, U1, W13 after a push, W11 on a frame without
  one); constructed for the cases no record has: C-fit-ceiling (a push down), C-fit-land-tunnel
  (the crouch taken instead, rising 4 px), C-fit-tunnel-aimed (the crouch taken instead, no rise:
  none), C-fit-step-enemy and C-fit-land-refused (a refusal: none).

### ShrinkingLowersSamus
- kind: mechanic.
- summary: the frame she starts to crouch or morph, she is lowered; a change of shape started
  from a bouncing ball ends its bounce.
- params: the crouch's 5 px; the morph's 9 px.
- switch: parameter.
- The frame she starts to crouch (`Crouching`, aimed or not) or to morph (`Morphing`) → after her
  moves, as the pose change's effect, she looks down the pose's own distance (crouch 5 px, morph
  9 px) at her new size, a block look as pose fit's are (`PoseFitAfterMoves`, the 8 px rule
  included; solid enemies don't stop it), and is lowered by the room it finds, `y + room`, in
  whole pixels, her subpixel as it is [SH1, SH2, SH3, C-shrink-floor]
- Where nothing stops it, that is the whole distance. Where a block is within reach of
  her new feet, she is lowered only as far as the block's face, and the look writes as a stop
  would: her y subpixel FFFF, or a seat on a stepped block (original only).
- On the ground this keeps her feet where they were (an upright body of half-height 21 becomes a
  crouched one of 16; a crouched one of 16 becomes the ball's 7): the look reaches only the row her
  feet are in, which is air, so she is lowered the whole distance.
- The distance is the pose's own, not the shrink: morphing from a straight jump or a fall aimed
  `Down`, whose body is shorter than the crouch, lowers her 9 px all the same, so in the air her
  feet drop below where they were, unless a floor close under her feet ends it sooner
  (C-shrink-floor).
- The look reaches cells as pose fit's do, reported in `TouchedCells` with the way `Look` after
  the frame's moves. A frame has either this look or pose fit's, never both (original only): one
  body shrinks, the other grows.
- Starting to crouch or morph leaves her speeds and dash as they are: the rows into `Crouching`
  and `Morphing` have no other effect (SH3, R48, R89).
- Starting a change of shape from the ball (or the spring ball) after it has bounced, its bounces
  1 or 2 → at the pose change her vertical motion ends: vertical speed 0, not falling, bounces 0
  [C-unmorph-on-bounce]
- So she then moves as a change of shape with no vertical motion does (`FollowingTheGround`),
  her speed as her moves left her reported before it ends (C-unmorph-on-bounce: −0.E400), and no
  bounce outlasts the ball: a change of shape, the poses after it and the ball she next becomes
  all start with bounces 0.
- A crouch or a morph starting this frame, aimed or not, and also standing up aimed `Forward`
  (`StandingUp`) or unmorphing (`Unmorphing`), which lower her 0 px → she is placed at her y pixel
  just after the lowering (and after pose fit's push, for a body that grows), with the subpixel
  her y had at the frame's start (`PoseFitAfterMoves`) [SH1, SH2, SH3, C-fit-ceiling, C-place-0]
- So in the air the morph's 9 px are not followed (SH3: from 0094.B7FF, lowered to 009D.B7FF and
  placed there), and a placement of 0 px is a placement still: unmorphing in open air she is
  placed at her start y (C-place-0).
- A change refused, or the crouch taken instead, starts no change of shape, so it has no
  placement of its own (`PoseFitAfterMoves`, C-fit-step-enemy).
- Standing up aimed `Up`, `UpForward` or `DownForward` has no lowering, so only pose fit places
  her; on a floor its look down always finds the floor, so it pushes her or refuses the change.
- checked: oracle (SH1, r02:95, standing to crouching, 5 px; SH2, samus-bomb-jump-vertical:849,
  crouched to morphing, 9 px; SH3, r04:312, a straight jump aimed `Down` to morphing in the air,
  9 px on top of her fall, her speeds and dash kept; SH1-SH3 also for the placement,
  by how far the records' screen may move); constructed (C-shrink-floor, a morph in the
  air 2 px above a floor: the 8 px look stops on it, she is lowered 5 px, her y subpixel FFFF,
  and the look's one cell; C-fit-ceiling, unmorphing, for the placement; C-place-0, a placement of
  0 px at her start y; C-unmorph-on-bounce, unmorphing on a bounce's rise); original only (a
  seat on a stepped block; the placement on a frame she starts standing up).

---

## 5. In the air

### RisingAndFalling
- kind: mechanic.
- summary: gravity, the fall's limit, and when a rise ends.
- params: the pull, 0.1C00 a frame; the fall's limit, pixel part 5.
- switch: parameter.
- Each frame in the air → she moves vertically by her vertical speed, then it grows downward,
  `vy + 0.1C00` (rising, the pull takes 0.1C00 off her upward speed) [R7, R53, R70, R92, R109,
  R3, C-answer-fall, C-answer-rise]
- Falling, her speed's pixel part exactly 5, `= 5` → it stops growing [C-fallcap-b,
  C-fallcap-past]
- So it settles at 5.1400 (4.F800 + 0.1C00, C-fallcap-a), and a speed of 5.1400 to 5.FFFF keeps
  its value. The test is for 5 alone, not 5 or more: a fall growing from below can't pass 5
  without stopping there, since the pull is under a pixel, but a downward speed of 6 px or more,
  which only a start or a push beyond this spec gives her, grows on (C-fallcap-past: 6.0000 grows
  to 6.1C00).
- Rising, at the start of a frame after her upward speed was spent (the pull took it past zero, so
  that it points downward by even a subpixel), or, in a normal or spin jump, a wall jump or the
  spring ball's hop, at the start of any frame with jump not held → the rise ends: vertical speed
  0, falling, and she doesn't move vertically that frame; the pull then acts as in a fall, so the
  frame ends at +0.1C00 [E1, R91, R108, R6, R-walljump-letgo, C-walljump-letgo-plain]
- So a wall jump with jump held rises on (C-walljump-rise-held), and one let go falls from the
  frame she lets go, as a spin does.
- Rising, the pull leaves her upward speed exactly 0 → it is not spent: she rises by 0 for one
  more frame [E2, E3]
- **Whether she is rising** (§1, an output of the step), at the frame's end.
- A rise holds at the frame's end (from its start, a take-off, a jump or spin start, the spring
  ball's hop, a ball's bounce, a wall jump's kick or space jump's jump again, through the frame
  whose pull spends it, a rise at 0 included) → `rising` [J2, E1, E3, R4, WK1, SJ1, C-rise-spent,
  C-rise-at-0, C-bounce-second]
- On the ground with an upward vertical speed, one she keeps there (`FollowingTheGround`), at the
  frame's end → `rising` [C-ground-rise-kept, C-ground-rise]
- So `rising` is false on the frame a rise ends (its speed spent at the frame's start, jump let
  go, a ceiling) and on any frame without a rise: falling, the moonfall, on the ground with no
  upward speed (E2, R91, C-ceiling, R32, MT1).
- On the ground she has an upward speed only from a rise that a change of shape carried into a
  pose on the ground (`FollowingTheGround`): the original holds it so outside any push, and the
  camera, which reads `rising`, aims as for a rise (record only: item-charge-beam 7,
  item-reserve-tank 520).
- So `rising` is not the sign of her vertical speed: at a rise at 0 the speed is 0 (C-rise-at-0,
  C-bounce-second), and on the frame that spends the rise it points down (E1: +0.0C00, rising)
  where the next frame's +0.1C00 is a fall (E2).
- **Whether she is heading down** (§1.4, an output of the step), as her moves leave her: before
  what her moves met acts on her vertical motion (a landing, a ceiling, a walk off a ledge, a
  bounce) and before the pose change's rises (`PoseFitAfterMoves` gives the order).
- Her moves leaving her falling (in the air, a fall whose move a floor stopped included, or on
  the ground falling at 0), or on the ground keeping a downward speed (`FollowingTheGround`) →
  `heading down` [E2, R7, C-dash-landing, W13, BG2, BG3, HV1, MB2]
- A change of shape whose move by its vertical speed meets the floor → not `heading down`: its
  landing stops her vertical motion within her moves (`Landing`) [C-unmorph-land-run,
  C-morph-land-run, R-morph-land]
- Her moves leaving her rising, in the moonfall, or with no vertical motion → not `heading down`
  [E1, R4, MT1, C-moonfall-nolimit, C-ground-rise-kept, R49, C-slope-run-off]
- Her rise's move stopped by a ceiling this frame → not `heading down`: the ceiling ends the rise
  once what her moves met acts, so she heads down from the next frame [C-ceiling]
- Each frame → `vertical speed after her moves` (§1.4) is her vertical speed at the point
  `heading down` is read: her moves' pull included, a rise a ceiling stops included, and before
  what they met acts on it [C-ceiling, W13, E1, J2, MB2, C-slope-run-off, R-walljump-letgo,
  C-walljump-rise-held, R-morph-land, C-unmorph-land-run, C-morph-land-run, C-morph-ceiling,
  C-unmorph-on-bounce, C-screen-kept-speed, C-elevator]
- So a landing's frame reports her pulled fall speed (W13: +1.F800, which the landing then
  zeroes), a ceiling's frame her pulled rise (C-ceiling: −4.E400, which the ceiling then ends),
  a change of shape that lands 0, and a take-off or a spin start the speed she had before the
  pose change's rise (J2: 0; MB2: the +0.E000 she kept on the ground).
- So a landing's frame heads down, the walk off a ledge's frame doesn't, and the moonfall drops
  her without heading down (MT1); a speed kept on the ground heads down only when it points down
  (HV1, C-ground-rise-kept).
- A frame's vertical move of exactly 0 (a fall from rest, a rise at 0) is never stopped by
  blocks, even with her bottom or top edge already inside one (`BlocksStopFlush`): it never lands
  her or ends her rise.
- An upward speed of exactly one pull is never met from a jump: no rise speed in `Jumping` is a
  whole number of pulls. The ball rises at exactly 0 when it bounces the second time, so it
  rises by 0 for one frame before the rise ends.
- checked: oracle (every air vector; E1 for the speed past zero; R-walljump-letgo, a wall jump's
  rise ended by jump let go; R-morph-land, a change of shape's landing, not heading down;
  `vertical speed after her moves`: the recorded vectors that give it; `rising`: J2 a take-off, WK1 a
  wall jump's kick, R4 the rise after it, SJ1 space jump's jump again, E1 the frame that spends
  the rise, R91 the rise ended by jump let go, R32 a fall, MT1 the moonfall; `heading down`: the
  recorded vectors' `after.heading_down`, MT1 the moonfall, HV1 a downward speed kept on the
  ground, BG2 the ball on the ground falling at 0, W13 a landing's frame); constructed (`heading
  down`: E2, C-ceiling a ceiling's frame, C-dash-landing, C-slope-run-off, BG3,
  C-moonfall-nolimit, C-ground-rise-kept; C-fallcap-a,
  C-fallcap-b, C-fallcap-past, E2, E3; `rising`: C-rise-spent and C-rise-at-0, the camera's
  cases, E3 and C-bounce-second at 0, E2 the rise's end, C-ceiling a ceiling, C-ground-rise-kept
  and C-ground-rise an upward speed on the ground; the wall jump's rise, C-walljump-letgo-plain
  let go and C-walljump-rise-held held; a change of shape's landing, C-unmorph-land-run and
  C-morph-land-run; `vertical speed after her moves`, C-ceiling, C-slope-run-off,
  C-walljump-rise-held, C-morph-ceiling, C-unmorph-on-bounce, C-screen-kept-speed, C-elevator and
  the two changes of shape that land).

### DriftInTheAir
- kind: mechanic.
- summary: how she steers, keeps or loses her drift in the air.
- params: none of its own (the speeds are `SpeedBuildsAndBrakes`').
- switch: none.
- In a straight jump, falling and in the ball in the air she builds towards the top speed
  (`SpeedBuildsAndBrakes`).
- In a straight jump or falling upright, following the pad, with neither side held →
  she stops drifting at once: horizontal speed 0, no horizontal move [R53, R91, R92]
- The falling ball, following the pad, with neither side held → it halts (horizontal
  speed 0, dash 0) but still moves by its dash that frame [R52]
- Carrying on in the air → she doesn't brake: she still gains the step, so a running jump keeps
  or gains its drift with the pad let go [original only]
- A skid in the air → it brakes, as on the ground [R80, R82, R141]
- A spin jump while she holds the side she faces, or is skidding, or reached her top speed this
  frame → she carries on (a skid stays a skid) and moves [R9, R10, R100, R101, R102, W14]
- A spin jump otherwise → she stops drifting: horizontal speed 0, following the pad, and she moves
  by her dash alone [R125, R7]
- A spin skidding, the brake taking the skid below zero this frame → the skid ends at horizontal
  speed 0, with no speed-up step that frame, and the frame goes on as for a spin not skidding:
  holding the side she now faces, she carries on along it; otherwise she stops drifting,
  following the pad [SK1, C-spin-skid-end-let-go]
- "Reached her top speed this frame" means the step was cut to the top speed: `WordwiseTopSpeed`
  gave her the top speed instead of the sum (`Exact`: the sum was over it). A step that lands
  exactly on the top speed keeps her speed, so it hasn't reached it, and with neither forward held
  nor a skid she stops drifting (original only).
- Through a wall jump → she always drifts, carrying on along her facing [R4, R30, R38, R73]
- Left and right both held → her drift reads it as the side she faces held, never as back held,
  so a spin carries on [R102]
- checked: oracle (SK1, chain-any-0006-E0B5:10, a spin's skid of zero ended holding the side she
  faces: carrying on at 0 shows only in the replay's compare of her State); constructed
  (C-spin-skid-end-let-go, ended holding no side).

### Moonfall
- kind: quirk.
- summary: a spin entered as a turn ends falls without the limit and can't jump.
- params: none.
- switch: none.
- A spin she enters when a turn ends, with jump not just pressed → it starts with no rise: her
  vertical speed is 0 and she drops under gravity (`RisingAndFalling`) [M1]
- In the moonfall, until she lands → her fall speed keeps growing by 0.1C00 past the falling limit
  [C-moonfall-nolimit]
- In the moonfall, until she lands, pressing jump → it starts no rise, not even with space jump
  [C-moonfall-jump]
- The moonfall is in her vertical motion, not her pose: it lasts through a spin reversed and
  into a straight jump the pad makes of the spin, and it goes on growing there (MT1's lead-in).
- In the moonfall, turning in a jump or a fall → she moves vertically as a turn on the ground
  over a drop does (`TurningRound`): no gravity and no move by her vertical speed, which she
  keeps exactly as it is, and each frame the ground pull, her speed plus dash plus 1 px
  (`FollowingTheGround`; 1 px on a slope), which a floor stops flush; when the turn ends the
  moonfall goes on from that kept speed [MT1]
- So in MT1 she turns with her moonfall at +1.8800: each frame of the turn she sinks by her
  braking speed plus 1 px (1.4000 at the checked frame), and from the turn's end she falls by
  +1.8800 again, the speed growing by 0.1C00 a frame from there.
- A wall jump is not blocked: the spin readies and kicks off a wall near her as any spin carried
  on does (`WallJump`).
- The wall jump's kick, rising at the wall-jump speed → it ends the moonfall [original only]
- checked: oracle (r03: M1; chain-0232-D5A7: MT1, a turn in a jump in the moonfall, frames 38-43
  of the turn and 44-46 after it); constructed (C-moonfall-jump, C-moonfall-nolimit, both from
  r03's start, with its vertical motion).

---

## 6. Wall jumps and landings

### WallJump
- kind: mechanic and output.
- summary: a spin near a wall readies, then kicks off it.
- params: the near-wall test's 8 px.
- switch: parameter.
- Readying is not a part of her pose (§2): the pose stays the spin it was. Only the spin's
  animation shows it, skipping ahead to the point where the spin has turned far enough, so the
  input "spin turned far" (§1.3) holds from the next frame. How far an animation has run is out of
  scope (§10), so the step reports the readying for the animation to show. Each frame reports one
  of three outcomes of the near-wall test: readied, kicked (also `WhatSamusMovesMet`'s wall jump) or
  neither.
- A test move of 8 px towards a wall, from where her x is after this frame's move, would be
  stopped (`BlocksStopFlush`, `SolidEnemies`) → the wall is near her: fewer than 8 px of air
  between her edge and the wall; readying and the kick use this same test [RW1, C-near-wall-item]
- Her pose is chosen anew on a frame, and only on one, where: (1) the pose chosen (`PoseFollows`)
  is another, a take-off and a spin reversed included (her facing is part of her pose); (2) the
  pad chart row is her situation's last row, whatever pose it gives; or (3) what her moves met
  decides her pose (`WhatSamusMovesMet`), a kept pose included, so a ceiling that stops a spin's
  rise chooses the spin again. A frame whose fitting row's next pose is the one she is in (in a
  spin, forward held, with jump or not) and whose moves meet nothing that decides chooses nothing.
  Whether a frame chooses is decided by the pose chosen, but what the choice records is the pose
  she ends in once pose fit (`PoseFitAfterMoves`) has taken or refused it: a landing refused in a
  spin records the spin [C-fit-land-refused-spin]
- A spin whose choice before her latest one was a spin or a wall jump, facing either way → it is
  carried on (§1.2), from the frame after that latest choice [RW1, P8, WS1, C-spin-named-row,
  C-spin-ceiling, C-spin-no-ceiling, C-fit-land-refused-spin]
- So the frame she takes a spin counts: with the next frame choosing the spin again (its last
  row, or a reversal), she is carried on two frames after she took it (WS1); while she holds
  forward the spin isn't chosen again and isn't carried on (C-spin-named-row), until a ceiling
  stops her rise: from the frame after it she is carried on (C-spin-ceiling; without the ceiling
  she isn't, C-spin-no-ceiling; record only: samus-walljump-16 43 to 46). RW1 readies in the frame
  after a reversal. Reversing needs no such memory: any spin can be reversed from its first frame,
  and the reversal always skids (`TurningRound`).
- Spinning in a spin carried on, holding a side, the test looks away from the side held
  (left held: for a wall on her right; otherwise right held: on her left) → the test runs, on
  every frame that has both: on a frame that readies, on every frame after the spin has turned
  far whether or not she presses jump, and on a frame that finds no wall [RW1, C-near-wall-item]
- Without a spin carried on, or holding no side, there is no test: nothing is readied, nothing
  is written and no kick comes.
- The test finds a wall near her, by its block test or its solid enemy test, while the spin hasn't
  turned far → the wall jump is readied: the spin's animation skips ahead, and the frame reports
  `Readied` [RW1]
- Once the spin has turned far, still in a spin carried on and holding away from a wall near her,
  pressing jump → she kicks off: she doesn't move vertically that frame, and starts the wall jump
  rising at the wall-jump speed, x speed 0, following the pad; the frame reports `Kicked` [P8, WK1,
  C-walljump-hijump]
- No test that frame, no wall found, or a wall near her once the spin has turned far without jump
  pressed → the frame reports `Neither` [C-near-wall-item]
- The test finds a block wall, readying frames included → it writes her x subpixel as a stop
  against it would (FFFF looking right, 0 looking left), without moving her [RW1]
- The test meets solid enemies first, and finds a solid enemy → it writes her x nothing [original
  only]
- An enemy she already touches on that side clears her y subpixel to 0, as any test against one
  does (`SolidEnemies`), and one ahead of her writes nothing.
- The test reaches cells as a move of 8 px would (`TouchedCells`), and cells that react when she
  reaches them react to it: in item-morph-ball the test reaches an item's cell 8 px past her edge
  and she picks the item up (W15).
- checked: oracle (samus-walljump-16, -22, -28, samus-grapple-walljump, item-morph-ball's leftward
  spin jumps; samus-walljump-16:46-47: readied in one frame, kicked off in the next; RW1: the
  readying frame writes her x subpixel 0 against the wall on her left, in the frame after the
  spin is reversed, and the frame reports the readying; WS1, chain-any-0002-DF8D:26: readied two
  frames after she took the spin, the frame between choosing it again); harness (W15,
  item-morph-ball:817, the test's cells reached in the room); constructed (C-near-wall-item, the
  test's cells reached over an invented room; C-walljump-hijump, WK1's kick with hi-jump, at
  5.8000; C-spin-named-row, WS1 with the frame between keeping the spin by its row: no test); original
  only (no test without a spin carried on or without a
  side held: no vector checks a spin near a wall lacking either).


### AcceptedFloorResponse
- kind: output.
- summary: publish the floor response actually accepted this frame.
- params: none.
- switch: none.
- A downward move whose floor contact is accepted with the chosen pose → report its actual
  response, with the vertical speed after the pull and before that response changes it:
  `UprightTouchdown`, `BallSettles`, `SpringHop`, or `Rebound` carrying the updated
  bounces count (the existing `Bounces`, 0 to 2) [C-output-soft, C-output-hard, C-output-ball-bounce-one, C-output-ball-bounce-two,
  C-output-ball-settles, C-output-spring-hop]
- A body-changing move whose floor stops its vertical motion within the move → report
  `ChangingBodyStops`, with the speed after the pull before it becomes zero
  [C-output-changing-body]
- A turning downward move stopped by a floor → report `TurningStops`, with the speed it
  retains; grounded-ball contact reports `GroundedBallStops`, also retaining its speed
  [C-output-turning, C-output-grounded-ball]
- Ground following, no downward stop, a wall kick, or a touchdown choice refused or replaced
  by pose fitting → publish no floor response (`None`) and no accepted touchdown sound opportunity. A floor found by a fit or
  lowering look is the look's result, not an additional landing [C-output-ground-follow,
  C-output-no-floor, C-output-refused, C-output-substituted]
- Each report describes this frame's actual response; pose history and the jump-held history
  do not manufacture a response [C-output-ground-follow]
- checked: constructed.

### TouchdownRequests
- kind: output.
- summary: a real touchdown offers its sounds and a separate touchdown graphics opportunity.
- params: none.
- switch: none.
- An accepted upright touchdown, a settling ball, a spring hop, or a bouncing ball, whose frame started in
  a spin or wall jump, with cinematic inactive → offer `SpinEnded` to Samus sounds (library 1) with a
  queue allowance of 6. When that prior action is `Spinning` and its prior selected sprite is
  `ScrewAttack`, offer `ScrewAttackEnded` instead; a wall jump offers `SpinEnded` in every
  sprite. Current switched-on items do not overwrite the prior selected sprite;
  this precedes that touchdown's touchdown cue, even if its speed offers no touchdown cue
  [C-output-spin-end, C-output-screw-end, C-output-spin-soft, C-output-prior-screw-no-item,
  C-output-prior-plain-screw-on, C-output-wall-touchdown-plain, C-output-wall-touchdown-screw,
  C-output-prior-space]
- The same accepted touchdown with a whole downward speed of at least 5 px/frame → offer
  `SamusLandedHard` in library 3 with allowance 6 when cinematic is inactive; offer the
  touchdown graphics opportunity regardless of cinematic [C-output-hard, C-output-hard-cinematic]
- The same accepted touchdown with a smaller whole speed and a nonzero fractional part →
  offer `SamusLandedOrWallJumped` in library 3 with allowance 6 when cinematic is inactive;
  offer the touchdown graphics opportunity regardless of cinematic
  [C-output-soft, C-output-soft-cinematic, C-output-tiny]
- The same accepted touchdown with a smaller whole speed and a zero fractional part → no
  touchdown cue and no touchdown graphics opportunity, even when the total speed is nonzero
  [C-output-whole-only, C-output-zero]
- Cinematic active → no touchdown spin-ending or touchdown cue; this does not cancel a
  graphics opportunity admitted by the speed rules [C-output-soft-cinematic,
  C-output-hard-cinematic, C-output-spin-cinematic]
- A changing-body stop, turning stop, grounded-ball stop, ground following, or refused
  touchdown → no touchdown sound or touchdown graphics opportunity
  [C-output-changing-body, C-output-turning, C-output-grounded-ball,
  C-output-ground-follow, C-output-refused, C-output-substituted]
- An accepted wall kick → its own `SamusLandedOrWallJumped` opportunity in library 3 with
  allowance 6 even when cinematic is active; it offers no touchdown graphics
  [C-output-wall-kick, C-output-wall-kick-cinematic]
- Graphics opportunity is permission to evaluate appearance's own room/liquid/cinematic
  rules, not a claim that dust or a splash is visible. Sound transport evaluates its own
  admission rules. Neither consumer reconstructs an opportunity from the final pose.
- Landing requests remain distinct from appearance's subsequent normal-drawing requests,
  even when both name `SpinEnded`; the landing allowance is 6, independent of normal
  drawing's allowance. The caller preserves their order and any repeated identity.
- checked: constructed.

With sound permitted and six Samus sounds waiting, the touchdown's spin-ending
offer leaves six in the queue. If normal drawing also offers a spin end on that
frame, its request becomes the seventh. With five waiting and both offers, the
queue takes the touchdown request first and the drawing request second.

### Landing
- kind: mechanic.
- summary: what touching down does to her speeds, by what she is doing, and the ball's bounces.
- params: the bounce's 3 px threshold; the bounce speed (`Jumping`).
- switch: parameter.
- The ball's bounce reads her vertical speed after that frame's pull (`RisingAndFalling`), not
  the speed her move used: a fall that met the floor at 2.F000 has 3.0C00 when it lands. Only
  its pixel part counts: 3 px or more.
- Falling onto a floor upright, or the ball landing after bounce 2 at any speed, or with no
  bounce yet at `vy < 3.0000` → she lands: vertical speed 0, bounces 0, horizontal speed 0,
  following the pad; the dash keeps its value, and she goes on dashing until the landing's own
  moves (`Dashing`) [PF2, PF3, W13, C-enemy-down, C-slope-land, C-bounce-third, C-bounce-under]
- Only a move by her vertical speed lands her, in the air or while her body changes shape. On the
  ground the floor under her never lands her, whatever vertical speed she keeps or the ball moves
  by (`FollowingTheGround`).
- Landing while her body changes shape → only her vertical motion stops, within her moves
  (vertical speed 0); both speeds, and whether she carries on, are kept [LB1, LB2,
  C-unmorph-land-run, C-morph-land-run, R-morph-land]
- So a change of shape lands without the halt of `Landing`'s first row: in r04:332 the unmorph
  lands moving by its dash, 0.2000, with its speed 1.0000 kept (C-unmorph-land-run), and in
  samus-mockball:71 the morph lands with 1.4000 and the booster's dash 5.0000 kept
  (C-morph-land-run).
- Landing while turning (any `Turning`: in a jump, in a fall, or on the ground as she sinks over a
  drop), or the ball on the ground meeting the floor by its vertical speed → only her vertical
  motion stops: the floor stops her move flush (`BlocksStopFlush`), her vertical speed is left as
  it is, and nothing else changes [TL1, TL2, TL3, TL4, BG1]
- Unlike the change of shape, in a turn in a jump or a fall the speed goes on growing by the pull
  each frame as in the air (`RisingAndFalling`) while the floor holds her, until the turn ends
  (`AnimationEnds`), and the ball's on the ground does so while it stays on the ground. Her
  horizontal motion goes on as `TurningRound` says.
- The turn's end handed over a fall or a jump → the next downward move that meets the floor lands
  her as above [record only: r02:37-38, r07:263-264]
- The ball landing at `vy ≥ 3.0000` with no bounce yet → it rises at the bounce speed (bounces 1)
  [C-bounce, C-bounce-pulled]
- The ball landing after bounce 1, at any speed (the 3 px gate is only bounce 1's) → it
  rises at the bounce speed less 1 px, `bounce − 1.0000`, `1.0000 − 1 = 0.0000` (bounces 2)
  [C-bounce-second]
- So bounce 1, rising at 1.0000, comes back at about 1 px a frame and still bounces again; bounce
  2 rises at exactly 0, so it rises by 0 for one frame before the rise ends
  (`RisingAndFalling`), and the landing after it brings her to rest at any speed.
- The spring ball landing with jump held → it hops again at the jump speed instead, bounces 0
  [C-spring-land-held, C-booster-spring-land]
- checked: oracle (r06 for the changing body, LB1, LB2; TL1-TL4 for a turn: TL1 a turn in a fall
  meets the floor, TL2 the next frame on it, its vertical speed still growing, TL3 a turn in a
  jump, TL4 the ground turn sinking; r02:37-38 and r07:263-264, where the turn's end hands over a
  fall or a jump and the next frame lands her); constructed (C-bounce, C-bounce-pulled, bounce 1
  read after the pull; C-bounce-under, no bounce at 2 px after the pull; C-bounce-second, bounce
  2 at under 3 px; C-bounce-third, the landing after it; BG1, the ball on the ground held by the
  floor; C-unmorph-land-run and C-morph-land-run, a change of shape landing with a speed and a
  dash; C-spring-land-held and C-booster-spring-land, the spring ball landing with jump held);
  oracle besides (R-morph-land, the morph landing within its moves).

---

## 7. Pose changes: the pose chart

Which pose she shows next, from the pad, the items switched on and what her moves met, and what the change
does to her speeds. Written as data: a few tables keyed by what she is doing and what the player
holds or has just pressed. Vectors: the `[[pose_step]]` entries of the vector file.

### PoseFollows
- kind: mechanic and timing.
- summary: what decides her next pose, and when the change acts.
- params: none.
- switch: none.
- Her pose changes at most once a frame. What decides is the first that applies:
- An animation ending this frame, unless its end gives way (`AnimationEnds`) → it hands over its
  pose [P10, P11, P12, P19, P23]
- No animation ending, her moves met something that chooses a pose → that pose
  (`WhatSamusMovesMet`, which says which wins when several apply) [P4, P5, P6, P7, P8]
- Neither → the pad chart's pose (`PadChart`), from the pose and the pad at the frame's start; its
  last row for her situation covers nothing fitting [P1, P3, P13]
- The frame runs in this order, and this is what the player can tell apart at its end: she moves as
  the pose at the frame's start says (`MovesAsShePosed`); what those moves met is known; the pose
  is chosen as above; then the change's effects act on her speeds and dash.
- A pose change → its effects act on her speeds and dash after that frame's moves, so they never
  alter them, and the frame ends in the pose chosen, with its effects applied [J1, J2, A1]
- One that comes lower in the list loses its pose and its effects to a higher one: a landing
  replaces the pad chart's outcome and its effect.
- An animation's end and a landing in the same frame → the end's pose, and the landing still stops
  her as `Landing` says [P23]
- A change that stops her horizontal speed dead → it takes her dash with it (dash 0) [original
  only]
- A change into `Morphing` (from a crouch or in the air) without `MorphBall` → it is refused: the
  frame ends in the pose she had, aim included, the pad's other rows don't step in, and none of
  the change's effects come: no lowering and no placement (`ShrinkingLowersSamus`) [NM1,
  C-morph-no-ball-air]
- So crouched without the morph ball, down and forward pressed together, she stays crouched that
  frame, though forward alone would stand her up (NM1).
- checked: oracle (the `[[pose_step]]` vectors; NM1, a morph refused crouched); constructed
  (C-morph-no-ball-air, a morph refused in a straight jump).

The [intro release](samus-intro-turns.md#order-that-matters) requests the ordinary
proposal before movement. The resulting `player::movement::Choice` belongs to the
outgoing actor's movement State.

### PadChart
- kind: mechanic.
- summary: the pad's rows, by what she is doing, and how a row is chosen.
- params: none (the rows are data).
- switch: none.
- Each row → fits when every button it names as just pressed was just pressed this frame and
  every button it names as held is held; other buttons don't matter [P1, P13, P21]
- Several rows of her situation fit, one needing a just-pressed button and one not → the one that
  needs it wins [P13, P17]
- Several fit, of the same kind → the one that names more buttons wins [P2, C-chart-a]
- A row whose Pad cell says "beats ..." fits along with the rows it names → it wins, where the
  ranks would leave two rows tied or where her situation goes against them [C-chart-a, C-chart-b,
  C-chart-c, C-chart-d, G7]
- No other row of her situation fits → its last row: its pose and its effect are her let-go
  outcome [P3]
- When scene order asks for the ordinary proposal before movement, read the pose, pad, items
  and horizontal speed at the start of the turn. Use the pad chart alone and return the proposed
  pose with its effects. Later movement contact and animation outcomes belong to the resolver
  [C-ordinary-before-wall].
- Running with the forward row keeping her pose → there is no ordinary proposal
  [C-ordinary-keep-running].
- Running, the let-go row with nonzero horizontal speed → propose the current running pose and
  its running effect. The proposal carries the forward step from `AimingAndShooting`
  [R-discovery-ordinary-pose, C-ordinary-before-wall].
- Running, the let-go row with zero horizontal speed → propose standing in her current facing,
  with the running row's effect and no forward step [C-ordinary-stop-running].
- On the discovery release, carry the ordinary proposal in Samus's movement State. Its
  effects and forward step stay pending. The visible pose, motion and pose history hold
  [R-discovery-ordinary-pose].
- The actor has no further movement opportunity before it retires → keep its pending proposal
  through a held cut and checkpoint restore. The new-file actor starts with no pending
  proposal [R-discovery-ordinary-pose].
- Wall jumping, its last row, with the screw attack or space jump switched on → its effect
  doesn't act: she takes the spin, drawn as `HowSheIsDrawn` says, with her horizontal speed, her
  dash and her carrying on kept, and she goes on dashing [R-walljump-letgo,
  C-walljump-letgo-space]
- So with neither item the row's effect acts, as every other row's does
  (C-walljump-letgo-plain).
- A fitting row whose next pose is "kept" → her pose stays as it is, apart from an aim the cell
  names, the Effect cell says whatever else happens, and the last row is not used [P15, R102]
- The rows' order in the table carries no meaning. "Aim" in a next pose means the aim the `Aiming`
  rule gives.
- Forward and back are by her facing at the frame's start (a turn already faces its new way).
  The chart covers pads with at most one of up and down held (no record holds both).
- A recorded pad can hold left and right together (r04:307-308). Rows naming forward and rows
  naming back then both fit, and the ranks and "beats" decide, with the further ranks below; how
  her motion reads both held is `SpeedBuildsAndBrakes`' and `DriftInTheAir`'s.
- Both held, standing still, landing or against the wall → back held beats forward held, and
  forward with up or down held beats the moonwalk's two-button row (back and shoot held; against
  the wall, back and an aim button held) [original only]
- Both held, running or spinning → forward held beats back held: she runs on, or keeps spinning
  [R102]
- Both held, taking off → jump and back held beats jump and forward held [original only]
- Both held, in a straight jump (aimed `Down` and with the gun drawn too) → back held beats
  forward with an aim button held, unless jump is held too [original only]
- Both held, moonwalking → the way she looks held beats the way she walks held: she runs
  [original only]
- Both held, a ball on the ground, with or without the spring ball → she rolls rightward
  [original only]
- Both held, falling as the spring ball → it turns round [original only]
- Both held, the spring ball on its hop → it turns rightward [original only]
- "Falling" and "on its hop" are its pose (`Falling`, `Jumping`), not the way it moves: a bounce
  keeps the pose it landed in (`WhatSamusMovesMet`), so a spring ball rising from a bounce after a
  fall is still falling and turns round, and one bouncing after its hop is still on its hop.
- Both held, the ball in the air without the spring ball → it keeps its facing: forward held wins
  [original only]
- Both held, everywhere else, the ranks and "beats" decide alone: the outcome is always the one
  of one side held alone.
- A next pose → its gun is `Stowed`, unless its cell says "gun drawn" (she draws it) or "gun as it
  was" (drawn if it was drawn); "kept" keeps it as it was [G1, G2, G3, G4, G5, G6, G7, G9]
- So she draws it by holding shoot while running forward, jumping, falling or wall jumping, or by
  pressing shoot in a spin, where the ranks make that row the winner; any other outcome stows it:
  an aim, a turn, holding forward in a jump, a landing (except one that lands firing,
  `WhatSamusMovesMet`), walking off a ledge, the end of an animation (a take-off ends in a jump with
  the gun stowed, whatever she holds). A Pad cell that starts "gun stowed:" fits only while her
  gun is stowed.
- A next pose → its legs are `Together` unless its cell says "striding"; "kept" keeps them as
  they were [L1, L2, P9]
- So she strides by holding forward in a take-off or a straight jump, and holding jump alone, or
  shoot, brings her legs together again.
- Rows are listed by rank (just pressed first, then by how many buttons they name), and inside a
  rank by next pose (action, then the first aim the cell names, alphabetically; "kept" last);
  where two rows still tie, the one that beats the other comes first. Each situation's last row
  is what happens when no other row fits.

| She is | Pad | Next pose | Effect |
| --- | --- | --- | --- |
| standing still facing the screen | left or right held; right held beats left held | `Turning`, facing that side | `TurningRound` |
| | anything else, or nothing held | kept | she follows the pad again (a skid ends) |
| standing still, or landing | down pressed | crouched `Crouching`, crouch aim | she is lowered 5 px (`ShrinkingLowersSamus`) |
| | jump pressed; beats down pressed | upright `TakingOff`, take-off aim | `Jumping`'s take-off |
| | back, shoot and an aim button held; beats back and both aim buttons held | `Moonwalking` facing back, `DownForward` with aim down, else `UpForward` | none |
| | back and both aim buttons held | `Turning` | `TurningRound` |
| | back and shoot held | `Moonwalking` facing back, `Forward` | none |
| | forward and an aim button held; beats forward with up or down held | `Running`, `UpForward` with aim up, else `DownForward` | none |
| | forward with up or down held | `Running`, `UpForward` with up, else `DownForward` | none |
| | both aim buttons held; beats every other row naming two buttons | `Still`, `Up` | none |
| | forward held | `Running`, `Forward` | none |
| | up held; beats aim up or aim down held | `Still`, `Up` | none |
| | aim up or aim down held | `Still`, `UpForward` with aim up, else `DownForward` | none |
| | back held; beats up held and aim up or aim down held | `Turning` | `TurningRound` |
| | anything else, or nothing held | kept, aim `Forward`; landing, kept as she is | she follows the pad again (a skid ends) |
| running | down pressed; beats jump pressed | crouched `Crouching`, `Forward` | she is lowered 5 px (`ShrinkingLowersSamus`) |
| | jump pressed | `Spinning` | `Jumping`'s spin start |
| | forward and shoot held | `Running`, `Forward`, gun drawn | none |
| | forward and an aim button held; beats forward with up or down held, and forward and shoot held | `Running`, `UpForward` with aim up, else `DownForward` | none |
| | forward with up or down held; beats forward and shoot held | `Running`, `UpForward` with up, else `DownForward` | none |
| | forward held | `Running`, `Forward`, gun as it was | none |
| | up held; beats aim up or aim down held | upright `Still`, `Up` | none |
| | aim up or aim down held | upright `Still`, `UpForward` with aim up, else `DownForward` | none |
| | back held; beats up held and aim up or aim down held | `Turning` | `TurningRound` |
| | anything else, or nothing held | kept while her horizontal speed at the frame's start isn't 0, a choice that brings `AimingAndShooting`'s step; upright `Still`, `Forward` when it is 0 | as running (below) |
| taking off | jump and forward held | `Jumping`, `Forward`, striding | none |
| | jump with up, down or an aim button held; beats jump and forward held | `Jumping`, aim `Up` with up, else `Down` with down, else `UpForward` with aim up, else `DownForward` | none |
| | jump and back held; beats jump with up, down or an aim button held | `Turning` in a jump | `TurningRound` |
| | shoot held | `Jumping`, `Forward`, gun drawn | none |
| | anything else, or nothing held (jump alone too) | kept | as running |
| in a straight jump | aiming `Down`: down pressed | ball `Morphing` | she is lowered 9 px (`ShrinkingLowersSamus`) |
| | aiming `Down`, she faces `Right`: forward, jump and shoot held; forward with up, down or an aim button held beats it | `Jumping`, `Forward`, gun drawn | none |
| | forward with up, down or an aim button held | `Jumping`, air aim | none |
| | forward held; beats shoot held and jump held | `Jumping`, `Forward`, striding | none |
| | shoot held; beats jump held | `Jumping`, `Forward`, gun drawn | none |
| | gun stowed: jump held | `Jumping`, `Forward` | none |
| | up, down or an aim button held; beats forward held, shoot held and jump held | `Jumping`, air aim | none |
| | back held; beats every other row naming one button | `Turning` in a jump | `TurningRound` |
| | aiming `Down`: jump held, and no other button a row names; beats jump held | kept | none |
| | anything else, or nothing held (with the gun drawn, jump alone too) | kept while her horizontal speed at the frame's start isn't 0; when it is 0, aimed `Up`, `UpForward` or `DownForward`: `Jumping`, `Forward`, striding, else kept | as running |
| spinning | shoot pressed | `Jumping`, `Forward`, gun drawn | none |
| | shoot with up, down or an aim button held; beats forward and jump held | `Jumping`, aim `Up` with up, else `Down` with down, else `UpForward` with aim up, else `DownForward` | none |
| | forward and jump held | kept | none |
| | up, down or an aim button held; beats forward held and back held | `Jumping`, aim `Up` with up, else `UpForward` with aim up, else `DownForward` with aim down, else `Down` | none |
| | back held | `Spinning`, facing back: the spin reversed | `TurningRound` |
| | forward held | kept | none |
| | anything else, or nothing held | kept | none |
| falling (upright) | aiming `Down`: down pressed | ball `Morphing` | she is lowered 9 px (`ShrinkingLowersSamus`) |
| | forward with up or down held | `Falling`, `UpForward` with up, else `DownForward` | none |
| | shoot held; beats forward held | `Falling`, `Forward`, gun drawn | none |
| | forward held | `Falling`, `Forward`, gun as it was | none |
| | up, down or an aim button held; beats shoot held and forward held | `Falling`, air aim | none |
| | back held; beats shoot held, forward held, and up, down or an aim button held; aiming `Down` or with the gun drawn, up or down held beats it | `Turning` in a fall | `TurningRound` |
| | anything else, or nothing held | kept if aimed `Down` or `Forward`. Aim `Forward` with the gun stowed if aimed `Up`, `UpForward` or `DownForward` | dash 0 |
| crouched | down pressed; beats jump pressed | ball `Morphing` | she is lowered 9 px (`ShrinkingLowersSamus`) |
| | up pressed; beats every other row naming a pressed button | `StandingUp`, crouch aim | none |
| | jump pressed | upright `TakingOff`, `Forward` | `Jumping`'s take-off |
| | back pressed; beats down pressed and jump pressed | crouched `Turning` | `TurningRound` |
| | forward and an aim button held | upright `Still`, `Forward` | she stands at once; her feet stay where they were, 5 px up on a floor, by pose fit's push (`PoseFitAfterMoves`), not an effect of its own |
| | both aim buttons held; beats forward and an aim button held | crouched `Still`, `Up` | none |
| | forward held | upright `Still`, `Forward` | she stands at once; her feet stay where they were, 5 px up on a floor, by pose fit's push (`PoseFitAfterMoves`), not an effect of its own |
| | aim up or aim down held | crouched `Still`, `UpForward` with aim up, else `DownForward` | none |
| | anything else, or nothing held | kept, aim `Forward` | she follows the pad again (a skid ends) |
| a ball, on the ground or in the air | jump pressed, with the spring ball, on the ground | the ball off the ground, rising | `Jumping`'s spring-ball hop |
| | up pressed, or without the spring ball jump pressed; beats the spring ball's hop | crouched `Unmorphing` | none |
| | left or right held | the same ball facing that side, `Rolling` on the ground | none |
| | anything else, or nothing held: on the ground | ball `Still` | horizontal speed 0, dash 0, following the pad |
| | in the air, without the spring ball | kept | as running |
| | off the ground, with the spring ball | kept | horizontal speed 0, dash 0, following the pad |
| turning on the ground or from the moonwalk's jump (not aimed `UpForward`) | aimed `Up` or `DownForward`: forward held and jump pressed | `Spinning`, the new facing | `Jumping`'s spin start |
| | jump pressed | upright `TakingOff`, the new facing | `Jumping`'s take-off |
| | aimed `Forward`: forward and jump held; beats jump pressed | `Spinning`, the new facing | `Jumping`'s spin start |
| | forward held | kept | none |
| | anything else, or nothing held | kept | she follows the pad again (`TurningRound`) |
| turning in a jump or a fall, crouched turning, or turning on the ground or from the moonwalk's jump aimed `UpForward` | any button held | kept | none: she keeps turning (`TurningRound`) |
| | crouched turning aimed `Up`, `UpForward`, `DownForward` or `Down`: nothing held | crouched `Still`, facing `Left` whichever way she turns, aim `Forward` | she follows the pad again, and dashing ends |
| | nothing held | kept | she follows the pad again (`TurningRound`) |
| changing body: `Crouching`, `StandingUp`, `Morphing`, `Unmorphing` | anything, or nothing held | kept | none: the pad has no say until the animation ends |
| moonwalking | down pressed; beats jump pressed | crouched `Crouching`, facing the way she looks, `Forward` | she is lowered 5 px (`ShrinkingLowersSamus`) |
| | jump pressed | `Turning` from the moonwalk's jump, facing kept (the way she walks), aim kept, then a spin the way she walks (`AnimationEnds`) | `TurningRound` |
| | the way she walks, shoot and an aim button held | `Moonwalking`, `UpForward` with aim up, else `DownForward`; with both aim buttons held, `UpForward` facing left and `DownForward` facing right | none |
| | the way she walks and shoot held | `Moonwalking`, `Forward` | none |
| | the way she looks held | `Running` that way, `Forward` | none |
| | the way she walks held | `Turning`, facing kept (the way she walks) | `TurningRound` |
| | anything else, or nothing held | upright `Still`, facing the way she looks | she follows the pad again |
| wall jumping | down pressed | ball `Morphing` | she is lowered 9 px (`ShrinkingLowersSamus`) |
| | shoot held; beats jump held | `Jumping`, `Forward`, gun drawn | none |
| | aim up or aim down held; beats shoot held and jump held | `Jumping`, `UpForward` with aim up, else `DownForward` | none |
| | back held; beats every other row naming one button | `Spinning`, facing back | `TurningRound` |
| | jump held | kept | none |
| | anything else, or nothing held | `Spinning` | horizontal speed 0, dash 0, following the pad |
| against the wall | down pressed | crouched `Crouching`, `Forward` | she is lowered 5 px (`ShrinkingLowersSamus`) |
| | jump pressed; beats down pressed | upright `TakingOff`, `Forward` | `Jumping`'s take-off |
| | back and an aim button held | `Moonwalking` facing back, `DownForward` with aim down, else `UpForward` | none |
| | forward with up or down held; beats down pressed | `Running`, `UpForward` with up, else `DownForward` | none |
| | forward held | `Running`, `Forward` | none |
| | up held; beats aim up or aim down held, and back held | upright `Still`, `Up` | none |
| | aim up or aim down held; beats forward held and back held | upright `Still`, `UpForward` with aim up, else `DownForward` | none |
| | back held | `Turning` | `TurningRound` |
| | anything else, or nothing held | kept, aim `Forward` | she follows the pad again (a skid ends) |


- Cells: standing still facing the screen; left or right held; right held beats left held;
  facing that side; standing still, or landing; running; taking off; in a straight jump;
  spinning; falling (upright); crouched; a ball, on the ground or in the air; turning on the ground or from the
  moonwalk's jump (not aimed `UpForward`); turning in a jump or a fall, crouched turning, or
  turning on the ground or from the moonwalk's jump aimed `UpForward`; changing body; moonwalking;
  wall jumping; against the wall; pressed; held; beats; anything else, or nothing held; an aim
  button; both aim buttons; up or down; aiming `Down`:; she faces `Right`:; aimed `Up` or
  `DownForward`:; aimed `Forward`:; gun stowed:; and no other button a row names; with the spring
  ball; on the ground; in the air; off the ground; the way she walks; the way she looks; any
  button held; kept; kept while her horizontal speed at the frame's start isn't 0; kept, aim
  `Forward`; landing, kept as she is; gun drawn; gun as it was; striding; facing back; the new
  facing; facing the way she looks; crouch aim; take-off
  aim; air aim; with, else; then a spin the way she walks; aim kept; the same ball facing that
  side; the ball off the ground, rising; she is lowered (`ShrinkingLowersSamus`); `Jumping`'s
  take-off; `Jumping`'s spin start; `Jumping`'s spring-ball hop; `TurningRound`; none; she follows
  the pad again; as running; horizontal speed 0, dash 0, following the pad; dash 0; crouched
  turning aimed `Up`, `UpForward`, `DownForward` or `Down`:; facing `Left` whichever way she
  turns; she follows the pad again, and dashing ends.
- Upright falling, with no other pad row fitting → a straight downward aim or a forward aim
  stays as it is, gun included. An upward or diagonal aim returns to forward with the gun
  stowed. Both outcomes end the dash. A held button with no row, such as run or jump alone,
  gives the same outcome as an empty pad [P-fall-down-release, P-fall-down-kraid,
  P-fall-up-release, P-fall-forward-drawn-release, C-fall-down-jump, C-fall-up-forward-release,
  C-fall-down-forward-release, C-dash-fall-down-letgo].
- An aimed crouched turn let go → crouched `Still` facing `Left`, aim `Forward`, even when she
  was turning to face right; her horizontal speed keeps its size, pointing left. Her
  animation ending that frame comes first: the turn's end hands over its pose (`AnimationEnds`)
  [P-crouch-turn-letgo, P-crouch-turn-letgo-up, P-crouch-turn-end, C-crouch-turn-letgo-left]
- In a straight jump aimed `Down`, while she faces `Left`, forward, jump and shoot held →
  decided as in any straight jump, forward held winning (`Jumping`, `Forward`, striding): the
  row for those three fits only when she faces `Right`, and nothing takes its place the other way
  [C-chart-j, C-chart-i]
- Standing still facing the screen → only a side held turns her, to face that side; nothing
  else she holds or presses moves her out of it, jump and down included, and the other standing
  rows don't apply [CE2, C-screen-turn, C-screen-jump]
- Left and right held together facing the screen → she turns to face right [original only]
- A `Turning` cell gives the turn she is in (§2): `Ground` unless it says "in a jump", "in a
  fall" or "from the moonwalk's jump". Facing is kept unless the row says otherwise; `Turning`
  faces back (the turn shows her new facing, and `TurningRound` turns her), and keeps the aim she
  had (§2, aim in a turn). A moonwalk faces the way she walks, which is backwards: her sprite
  looks the other way. So the moonwalk's two turns, its jump and the one holding the way she
  walks, are the turns that keep her facing: it already points the way she walks, and the turn
  shows her looking that way (MT1's first frame: the moonwalk and its jump's turn face the same
  side; CE3 the same for the other turn).
- Body follows the action: `Running`, `Moonwalking`, `TakingOff`, `Jumping`, `Spinning`, `Falling`,
  `WallJumping`, `AgainstWall`, `Landing` and `StandingUp` are upright; `Crouching` and `Unmorphing`
  are crouched; `Morphing` is a ball (§2).
- A moonwalk's jump, whatever aim button is held → it turns with the moonwalk's own aim [original
  only]
- The let-go effect "as running" (running, taking off, a straight jump) is decided by her
  horizontal speed at the frame's start, like the running and straight jump rows' pose, and acts
  after the frame's move (`PoseFollows`).
- So a straight jump aimed down-forward and let go at a standstill strides forward (LG1), and at
  any other speed keeps its aim (C-jump-letgo-moving); taking off, the let-go row keeps her pose
  at any speed.
- "As running", her horizontal speed at the frame's start not 0, and still not 0 after the
  frame's move → the dash joins her horizontal speed (dash 0) and she carries on, braking
  (`SpeedBuildsAndBrakes`) [AS1, AS2]
- "As running", her horizontal speed 0 at the frame's start, or brought to 0 by the frame's move
  → she follows the pad again, keeping the speed the move left her: running at 0 with nothing
  held, the frame's run gains its step (0.3000) and she stands with it, following the pad, not
  carrying on [AS3, AS4]
- So standing still facing the screen with nothing held ends a skid too, and her speed, kept,
  then points rightward along her facing (§2, C-screen-skid).
- checked: oracle (P1, P3, P13 to P18, P20 to P22, P24, P25, G1 to G9, L1, L2, U1, and R133 and
  R141 of `TurningRound`; R102 for left and right both held in a spin; AS1 to AS4 for the
  let-go effect, AS4 the run at 0 that stands following the pad; LG1, a straight jump's let-go at
  0; R-walljump-letgo, a wall jump's
  let-go into the screw attack's spin, keeping her speed; CE2, a turn from facing the screen;
  CE3, the moonwalk's turn holding the way she walks; CE4, a crouched turn's skid;
  P-crouch-turn-letgo, P-crouch-turn-letgo-up and P-crouch-turn-end, an aimed crouched turn let
  go and ending; P-fall-down-release, P-fall-down-kraid, P-fall-up-release and
  P-fall-forward-drawn-release show the upright fall's last row); constructed
  (C-chart-a to C-chart-j; C-screen-skid, a skid ended facing the screen; C-screen-turn and
  C-screen-jump, a side held and jump pressed facing the screen; C-moonwalk-turn;
  C-crouch-turn-skid; C-crouch-turn-letgo-left; C-walljump-letgo-space and C-walljump-letgo-plain, the wall jump's let-go
  with space jump and with neither item; C-jump-letgo-moving, a straight jump's let-go moving;
  C-fall-down-jump, C-fall-up-forward-release, C-fall-down-forward-release and
  C-dash-fall-down-letgo, the upright fall's last row;
  C-fall-down-forward-held and C-fall-down-press, explicit choices while aiming down);
  original only (the other rows with left and right
  both held).

### Aiming
- kind: mechanic.
- summary: the aim a next pose takes from the held buttons.
- params: none (the table is data).
- switch: none.

| Rule | Both aim buttons | Up | Down | Aim up | Aim down | Forward and up / down | Else |
| --- | --- | --- | --- | --- | --- | --- | --- |
| take-off | (as aim up) | `Up` | `Forward` | `UpForward` | `DownForward` | as up / `Forward` | `Forward` |
| standing | `Up` | `Up` | `Forward` | `UpForward` | `DownForward` | (running rows) | `Forward` |
| crouch | `Up` | (stands) | `Forward` | `UpForward` | `DownForward` | (stands) | `Forward` |
| air | `UpForward` | `Up` | `Down` | `UpForward` | `DownForward` | `UpForward` / `DownForward` | `Forward` |


- Cells: take-off; standing; crouch; air; up; down; aim up; aim down; forward and up / down;
  else; (as aim up); (running rows); (stands).
- Up and an aim button both held → up wins [P24]
- In the air rule, down and an aim button both held → down wins [original only]
- Up or down held with forward → the forward diagonal wins [P9, P20]
- checked: oracle (P2, P9, P24).

### WhatSamusMovesMet
- kind: mechanic.
- summary: the poses that what her moves met chooses over the pad.
- params: none (the table is data).
- switch: none.

| Her moves met | She was | Next pose | Effect |
| --- | --- | --- | --- |
| a wall (a wall stop) | running | `AgainstWall`, facing kept; aim `UpForward` or `DownForward` kept, else `Forward` (`Up` stays `Still`, `Up`) | `WallsAndCeilings` |
| a block or solid enemy in the way of the aim change's step | in any pose, a running pose other than hers chosen (`AimingAndShooting`) | `AgainstWall`, facing kept, with the aim of the running pose chosen | `AimingAndShooting` |
| a wall near her as she presses jump (`WallJump`) | spinning | `WallJumping`, facing kept | `WallJump`'s kick |
| a floor (landing) | upright, in a straight jump or falling | `Landing` from `Jump`, facing kept, aim kept (`Down` becomes `Forward`); aimed `Forward`, not `Down`, with shoot held, gun drawn (she lands firing) | `Landing` |
| | spinning or wall jumping | `Landing` from `Spin`, facing kept, `Forward` | `Landing` |
| | a ball, bouncing (`Landing`) | kept | `Landing`'s bounce |
| | a ball, coming to rest | ball `Still`, facing kept | `Landing` |
| | changing body: `Crouching`, `StandingUp`, `Morphing` or `Unmorphing` | kept: the ball rows above are not for `Morphing`, and the pad has no say (`PadChart`) | `Landing`: only her vertical motion stops |
| | turning: any `Turning`, upright or crouched (in a jump, in a fall, or on the ground as she sinks over a drop) | kept: the upright and spinning rows above are not for a turn, and the landing adds no pad row; the turn's own rows apply as on any frame of it (`PadChart`) | `Landing`: only her vertical motion stops; her vertical speed is kept |
| no floor (walking off a ledge, `FollowingTheGround`) | upright or crouched on the ground | upright `Falling`, facing kept, `Forward` | `FollowingTheGround`'s fall |
| | a ball | ball `Falling`, facing kept | `FollowingTheGround`'s fall |
| a ceiling | rising | kept, a choice of her pose (`WallJump`) | `WallsAndCeilings` |


- Cells: a wall (a wall stop); a block or solid enemy in the way of the aim change's step; a wall
  near her as she presses jump; a floor (landing); no floor (walking off a ledge); a ceiling; in
  any pose, a running pose other than hers chosen; upright, in a straight jump or falling;
  spinning or wall jumping; a ball, bouncing; a ball, coming to rest; turning; upright or crouched
  on the ground; a ball; rising; kept, a choice of her pose; facing kept; with the aim of the running pose chosen; (`Down` becomes
  `Forward`); `WallsAndCeilings`; `AimingAndShooting`; `WallJump`'s kick;
  `Landing`; `Landing`'s bounce; `Landing`: only her vertical motion stops; her vertical speed is
  kept; `FollowingTheGround`'s fall.
- A wall stop while running and walking off a ledge in one frame → the wall stop wins [original
  only]
- The aim change's step comes only when the pose chosen is a running one, so a landing or walking
  off a ledge, which choose a pose of their own, leave no step to block (`AimingAndShooting`). The
  wall-jump kick, a landing, walking off a ledge and a ceiling each come from her one vertical
  move or her kick, so no two of them meet her in the same frame.
- A landing while her body changes shape keeps the change running (the table's "kept"): its
  animation's end hands over the next pose (`AnimationEnds`, on the ground now; LB1, LB2, P23).
  When that end comes in the landing's own frame it decides the pose, as `PoseFollows` says.
- A landing while turning keeps the turn running the same way: its end hands over what
  `AnimationEnds` names for the turn (TP1, TP2, TP3).
- A fall or jump handed over then lands when a downward move next meets the floor (`Landing`).
- checked: oracle (P4, P5, P6, P7, P8; LB1 landing while `Morphing`, LB2 while `Unmorphing`;
  TP1 landing in a turn in a fall, TP2 in the ground turn as it sinks, TP3 in a turn in a jump;
  item-morph-ball:1264 and r06:16, where the landing and the animation's end share a frame);
  original only (`Crouching` and `StandingUp`, and the crouched and moonwalk turns: she never
  lands in them in a record).

### AnimationEnds
- kind: mechanic.
- summary: the poses that last as long as their animation, and what their end hands over.
- params: none (the table is data).
- switch: none.
- Animation timing is out of scope (§10): the end her animation reaches is an input (§1.3), which
  a vector gives.
- An end unless a jump, the pad chart's pose this frame a take-off aimed `Forward` or a spin →
  the end gives way: no animation ends this frame, and her pose follows from what her moves met
  or the pad chart (`PoseFollows`) [R-turn-gives-way, C-landing-gives-way, P-turn-gives-way,
  P-landing-gives-way, C-landing-gives-way-held]
- So jump pressed on a turn's or a landing's last frame takes off or spins, and jump held through
  counts there too (`Jumping`; C-landing-gives-way-held); a take-off aimed otherwise doesn't stop
  the end, which hands over standing, and jump held through takes off from it the next frame
  (C-landing-aimed-jump). In the game every turn's and every landing's animation ends unless a jump, and the others' end
  plainly; an end that is plain hands over whatever the pad (C-turn-end-plain).
- A pose that lasts only as long as its animation, its animation ending and not giving way → its
  end hands over the next pose and effect below, whatever the pad [P10, P11, P12, P19, P23, M1,
  C-morph-end-ball, C-morph-end-spring, C-morph-end-ball-air, C-morph-end-spring-air,
  P-crouch-end-aimed, P-stand-end-aimed]
- Its end handing over its pose → the frame reports `handed over` (§1.4) [W16, C-landing-aimed-jump,
  C-turn-end-plain]
- So with no end, or an end that gives way, it doesn't (R-turn-gives-way, C-landing-gives-way).
- An end handing over its pose → she takes that pose without pose fit: no looks, no push, no
  refusal or crouch instead, and no placement, also where the body the caller gives for it is
  taller. The end's own effects still come. An end that gives way is fitted as any chosen pose
  is. In the game no handed-over pose is taller than the one before it, which doesn't limit the
  rule [C-attempt-taller-animation-handover]
- So an end never ends her dashing at the pose change: of the effects an end hands over only a
  turn's takes her dash, and a turn's own moves have already ended her dashing (`Dashing`,
  C-dash-turn-moves).

| Ending pose | Next pose | Effect |
| --- | --- | --- |
| `TakingOff` | `Jumping`, aim kept | none: her rise speed came with the take-off (`Jumping`) |
| `Turning` on the ground (turn `Ground`) | upright `Still`, the new facing, aim kept | dash 0 (`Dash`) |
| `Turning` in a jump (turn `Jump`) | `Jumping`, the new facing, aim kept; aimed `Forward`, striding | dash 0 |
| `Turning` in a fall (turn `Fall`) | `Falling`, the new facing, aim kept | dash 0 |
| crouched `Turning` | crouched `Still`, the new facing, aim kept | dash 0 |
| `Turning` from the moonwalk's jump (turn `MoonwalkJump`) | `Spinning`, the new facing | `Moonfall` |
| `Crouching` | crouched `Still`, aim kept | none |
| `StandingUp` | upright `Still`, aim kept | none |
| `Morphing` | ball `Still` on the ground, ball `Falling` in the air; with the spring ball, the spring ball's | none |
| `Landing` | upright `Still`, aim kept, gun stowed | none |
| `Unmorphing` | crouched `Still`, on the ground or in the air | none |


- Cells: aim kept; the new facing; aimed `Forward`, striding; on the ground; in the air; on the
  ground or in the air; with the spring ball, the spring ball's; gun stowed; dash 0; `Moonfall`.
- The unmorph ending in the air → she is crouched in the air, a pose on the ground: her next frame
  is the crouch's, the ground's pull with her vertical speed kept, and, with no floor within the
  pull, it walks her off a ledge (`FollowingTheGround`) [C-unmorph-air-end, C-ground-rise,
  C-unmorph-air-end-off, C-unmorph-air-end-floor]
- So with a floor within that pull it holds her flush and she keeps her vertical speed, as on
  the ground, where the floor never lands her (C-unmorph-air-end-floor).
- So an unmorph that ends in a fall has one crouched frame and then falls from rest (record only:
  boss-kraid-defeated 779-782), and one that ends in a rise keeps the rise (item-charge-beam 5-8,
  item-reserve-tank 519-521).
- checked: oracle (P10, P11, P12, P19, P23, M1; R-turn-gives-way, a ground turn's end giving way
  to the pad's spin; W16 a take-off's end handed over; the records' ends: 8 turns' ends gave way
  to the pad's take-off or spin, 165 ends unless a jump and 138 plain ends handed over);
  constructed (C-unmorph-air-end, and through the crouch's frame after it,
  C-unmorph-air-end-off walking off and C-unmorph-air-end-floor held on a floor; the morph's end
  with and without the spring ball, C-morph-end-ball and C-morph-end-spring on a floor,
  C-morph-end-ball-air and C-morph-end-spring-air in the air; C-landing-gives-way,
  C-landing-aimed-jump, C-turn-end-plain, P-turn-gives-way and P-landing-gives-way, the end
  unless a jump; P-crouch-end-aimed and P-stand-end-aimed, an aimed change of body's end keeping
  its aim).

### Out of the chart's scope
- The spring ball's rows, the grapple, x-ray, shinespark, the
  crystal flash, the drain, liquids, and items switched on or off mid-pose.

---

## 8. The world she moves through

There is no physics here: the world is data she meets. The room is a grid of 16 px blocks, each
of a kind: air, solid, a stepped block, a sloped surface, or a kind out of scope (§10). A stepped
block is solid in some of its four 8 px quarters (a half, a quarter, three quarters); a sloped
surface has a floor or a ceiling whose height changes column by column (its shape). Solid enemies are boxes
at positions. Her body is a box of half-width `radius.x` and half-height `radius.y` around her
centre. Each move meets the cells her body's leading edge reaches (`TouchedCells`), and each kind
acts on her motion as below. These rules are Samus's; other actors get their own when their domains are written.

### TravelledDistances
- kind: mechanic and timing.
- summary: shots inherit the latest ordinary travel in each direction, including the fraction.
- params: none.
- switch: none.
- An ordinary horizontal move, or a vertical move by speed, ground pull or elevator descent
  completes → its direction's distance becomes its signed accepted travel after collision,
  replacing the earlier distance in that direction [C-cap, C-enemy-ahead, C-enemy-down,
  C-distance-up-fraction, C-adj-move-limit, W11, D-latest, D-opposing, D-inherited-cut]
- An ordinary move is completely blocked, or accepts zero travel → its direction's distance
  becomes zero [C-enemy-adjacent, C-distance-zero, D-zero-replaces]
- A flat or stepped block stops an ordinary move → the distance is the signed whole pixels
  allowed by `BlocksStopFlush`, with fraction zero; the separate snapping of her position's
  subpixel is excluded [C-enemy-overlap, C-aim-short, C-distance-left-block-stopped, C-distance-up-block]
- A solid enemy stops an ordinary move → the distance is the signed whole pixels allowed by
  `SolidEnemies`, with fraction zero, including when that contact separately clears her y
  subpixel [C-enemy-ahead, C-enemy-adjacent, C-enemy-down, C-distance-up-enemy, W13, W20]
- A new movement interval begins after firing had access to the previous distances → all four
  distances start at zero, including directions in which she makes no ordinary move [D-clear,
  C-screen-skid]
- A caller preserves the movement interval while no ordinary move replaces a distance → that
  distance remains available at its previous value [D-retain, D-other-motion]
- These are four signed travels, not unsigned lengths. x grows rightward and y downward:
  left and up travel is negative. `-0.4000` represents a quarter-pixel left/up, whose whole
  word is FFFF and fractional word C000. Their parts are the two halves of the wrapping
  signed quantity, never the magnitude's parts. Wrapping a position past zero does not change
  the travel's sign or fraction (C-distance-up-wrap).
- An unstopped ordinary move reports its complete travel after the horizontal limit and any
  slope walk factor. Sloped vertical stops report the signed travel `SlopesCarry` allows,
  excluding separate seating or alignment of the body. The completed travel remains available after
  later decisions about speed and pose (R2, R61, R144, W13).
- Aim changes' forward steps (`AimingAndShooting`), near-wall and pose-fit looks, shrinking,
  pose-fit pushes, take-off lifts and slope seating or alignment preserve these distances.
  They can alter her position independently (C-aim-short, C-aim-enemy, C-adj-aim-step,
  D-other-motion).
- The flyby shove also opens an interval and reports travel (§13).
- The four distances are caller-held memory, all serialisable and independently restorable
  as `TravelDistance` values. A normal movement step reports a fresh complete set; when a
  surrounding mode skips the new interval, the caller preserves the set. A caller may restore
  any wrapping signed value; the next replacing travel or new interval applies as above.
  The model must expose the exact accepted fractional travel: net centre displacement, its
  whole-pixel room alone and the final speed do not determine it.
- **Order that matters.** Firing reads the preceding interval's distances before the new
  interval starts. Ordinary movement then supplies the distances read by the next firing
  opportunity. A lag or surrounding mode does not by itself imply a new interval.
- checked: oracle (R2, R61, R144, W11, W13, W20, D-inherited-cut); constructed (C-cap, C-cap-exact,
  C-enemy-ahead, C-enemy-adjacent, C-enemy-down, C-enemy-overlap, C-aim-short, C-aim-enemy,
  C-aim-enemy-stop, C-screen-skid, C-distance-up-fraction, C-distance-up-wrap,
  C-slope-ceiling-edge, C-adj-aim-step, C-adj-move-limit, C-distance-zero, C-distance-left-block, C-distance-left-block-stopped, C-distance-up-block, C-distance-up-enemy, D-clear, D-retain, D-latest, D-zero-replaces, D-opposing, D-other-motion).

### BlocksStopFlush
- kind: mechanic.
- summary: a move into a solid block stops her flush against its face.
- params: the horizontal move's limit, 15 px.
- switch: parameter.
- Her leading edge at the target, on the move's axis (x and `rx`, or y and `ry`): `x + d + rx − 1`
  moving right or down, `x + d − rx` moving left or up, `x + d` being the pixel part of her
  position plus the whole move, subpixels added, so a subpixel part that carries into a pixel
  moves the edge a pixel on.
- A move right or down into a solid block → it stops her with her leading edge against its face,
  that axis's subpixel FFFF [C-wall, C-step-down, PF2, R2]
- A move left or up into a solid block → it stops her with her leading edge against its face,
  that axis's subpixel 0 [C-ceiling, C-step-left, C-step-up]
- A move tests only the row or column of her leading edge at the target (`TouchedCells`), so a
  move of 16 px or more can pass a floor.
- A horizontal move → it is limited to 15 px either way, `min(|d|, 15)`, its subpixel kept
  (unreachable in vanilla motion) [C-limit]
- A move into a stepped block, on either axis → it stops her the same way, with the same
  subpixels (FFFF or 0), but against the face of the 8 px quarter her leading edge reaches, not
  the block's face: the quarters that count are those in the half her leading edge reaches (a
  side's half for a sideways move, an upper or lower half for a vertical one) that her body
  overlaps across it [C-step-far, C-step-left, C-step-down, C-step-up, C-span-step]
- So reaching the far half of a block with both halves solid, she stops at the far half's face,
  her body overlapping the near half.
- A stepped block on a span that crosses the room's top or left edge (`SamusMotionAsksSpans`) → the
  quarters her body overlaps across it are counted on her edges' pixel positions mod 65,536, as
  her span is: at the cell 4,095 she overlaps the quarters from her top or left edge's on, and at
  the cell 0 those up to her bottom or right edge's, so the edge doesn't hide a quarter from her
  [C-step-past-top]
- A stop whose face is behind her edge at the start → it never moves her backwards: she moves 0
  px, and only the subpixel is written (FFFF or 0), which is forward [C-step-noback]
- So a move of any length above 0, even 0.0001, whose leading edge starts inside a solid block or
  quarter is stopped there: a downward one lands her.
- A move of exactly 0.0000, on either axis → blocks never stop it: her position, subpixel
  included, is unchanged, and it doesn't end her seat on a slope (`SlopesCarry`), also with her
  leading edge already inside a solid block, quarter or sloped surface [C-step-far, C-step-noback,
  C-span-step]
- As in the first frame of a fall from rest: she falls on, ending at +0.1C00.
- Blocks across her body would stop a horizontal move at different places → the topmost of them
  decides, which need not be the nearest [C-span-step]
- Blocks across her body would stop a vertical move at different places → the leftmost decides on
  an `Even` frame and the rightmost on an `Odd` one [C-down-even, C-down-odd]
- Air, and a sloped surface whose stop she doesn't reach, never decide.
- checked: oracle (every ground vector's floor); constructed (C-limit, C-step-far, C-step-noback,
  C-step-left, C-step-down, C-step-up, C-span-step, C-down-even, C-down-odd, C-step-past-top).

### WallsAndCeilings
- kind: mechanic.
- summary: a wall halts her; a ceiling ends her rise, except while her body changes shape.
- params: none.
- switch: none.
- A horizontal move stopped by a wall, on the ground or in the air → it halts her: horizontal
  speed 0, dash 0, following the pad [C-wall, C-step-far, C-step-left]
- A wall stop on the ground → the ground pull that frame still uses the speed from before the
  stop [C-wall]
- An upward move into a block → it stops flush and ends the rise: vertical speed 0, falling, with
  no pull that frame [C-ceiling, C-step-up]
- While her body changes shape, an upward move into a block → it stops flush only: she goes on
  rising at her pulled speed, `vy + 0.1C00`, and is `rising` [C-morph-ceiling]
- So a change of shape under a low ceiling stays flush against it, frame after frame, until the
  pull spends her rise (`RisingAndFalling`).
- checked: constructed (C-wall, C-ceiling; C-morph-ceiling, a morph rising into a ceiling).

### SolidEnemies
- kind: quirk.
- summary: how solid enemies stop her, judged by the gap between the boxes.
- params: the reach's 1 px.
- switch: none, the 1 px is the pixel a move's subpixel part reaches into, which the boxes' whole
  pixels then measure, not a distance a game could set apart from them.
- Her box and an enemy's are each centre ± half-size.
- Moving left or up with the move's end subpixel not 0, or moving right or down with her start's
  subpixel or the move's not 0 → her reach is her box at the move's end pushed 1 px further on;
  otherwise it is her box at the move's end [C-enemy-ahead, C-enemy-down, C-enemy-adjacent]
- Her reach overlaps the enemy's box by
  [`WrappedRadiiOverlap`](../enemy/contact.md#wrappedradiioverlap)
  → she reaches the enemy [C-enemy-ahead, C-enemy-down]
- An enemy she reaches is judged from where she starts, by the gap between the boxes on that
  side: the enemy's near side less her near side, the sides being the boxes' edges at centre ±
  half-size, so boxes whose pixels are next to each other have a gap of 0 (downward, her bottom
  side against the enemy's top side, `gap = (ey − ery) − (y + ry)`; the other ways alike).
- A gap of 0 → she is touching: she doesn't move, and her **y** subpixel is set to 0, on either
  axis [C-enemy-adjacent, W13, W20]
- A larger gap → it stops her by that many whole pixels, her subpixel kept [C-enemy-ahead,
  C-enemy-down]
- A negative gap (already overlapping) → it never stops her: the move goes as if that enemy were
  not there, so another solid enemy in its path decides it, or with none, blocks do
  (`BlocksStopFlush`) [C-enemy-overlap]
- So a move of 0 is never shortened by one.
- A move of 0 toward an enemy she already touches on that side → it is a touch like any other: her
  y subpixel becomes 0, and sideways it halts her (`WallsAndCeilings`) [CE1, C-skid-zero-enemy]
- So standing on a solid enemy, with no gap between them, each frame's ground pull reaches it and
  stops at once, so she stays on it (a landing, `Landing`), her y subpixel 0 (W20). A landing on
  one stops her with her subpixel kept, and when the landing pose's taller body is then fitted
  (`PoseFitAfterMoves`), its look down is a test like any move's, so it finds no gap below her,
  and her y subpixel becomes 0 before the push (W13).
- A stop against an enemy → it is a wall, a ceiling or a floor as the move's direction says:
  sideways it halts her (`WallsAndCeilings`), upward it ends the rise, downward she lands
  (`Landing`) [C-enemy-ahead, C-enemy-down]
- A solid enemy in a move's path → it decides that move alone: she stops against it and no block
  stops her, even a nearer one, so the move can end with her edge overlapping a block; blocks stop
  her only on a path free of solid enemies (`BlocksStopFlush`) [original only]
- Several solid enemies → the world gives them in an order, and the first in that order that she
  reaches and doesn't already overlap decides the move as above, even where a later one would
  stop her sooner; the ones after it play no part [C-attempt-running-miss-touch,
  C-attempt-running-gap-touch, C-attempt-running-touch-gap]
- A horizontal move → enemies judge it by its whole length after the horizontal limit
  (`BlocksStopFlush`), before a sloped floor shortens it (`SlopesSlowTheWalk`); an enemy that
  stops it leaves no shortening [C-attempt-slope-enemy-before-factor]
- So with a limit of 1 px, a 0.80 floor and an enemy 1 px ahead, a 2.C000 run is judged as 1.C000
  and stops at the 1 px gap; shortened first, to 0.E000, it would miss the enemy
  (C-attempt-slope-enemy-before-factor).
- checked: oracle (W13, a landing on one 2 px below and the fit's look touching it; W20,
  running on one; CE1, a skid braked to 0 beside one); constructed (C-enemy-ahead,
  C-enemy-adjacent, C-enemy-down, C-enemy-overlap, C-aim-enemy, C-aim-enemy-stop,
  C-skid-zero-enemy, C-touch-enemy-first; the order of several, C-attempt-running-miss-touch,
  C-attempt-running-gap-touch, C-attempt-running-touch-gap; the move before a slope's factor,
  C-attempt-slope-enemy-before-factor).

### SlopesCarry
- kind: mechanic.
- summary: how sloped floors and ceilings seat her, lift her, push her down and stop her.
- params: none (the shapes are world data).
- switch: none.
- On a slope → the ground pull is 1 px instead of her speed plus 1 px (`FollowingTheGround`)
  [C-slope-turn-walk, C-seat-lift]
- Seated, an ordinary vertical move of more than 0 reaches blocks → she is no longer on a slope;
  an enemy stopping it before blocks retains her seat [C-seat-lift, C-seat-none,
  C-attempt-running-touch, C-attempt-running-empty]
- A move of exactly 0 leaves her seated (`BlocksStopFlush`), and so does a look, pose fit's or
  the shrink's, whatever its distance (original only). Three things seat her: the check
  after every horizontal move (below), a downward move stopped by a stepped block, and a look down
  that a stepped block stops. So a frame's pull is 1 px when that frame's horizontal move seated
  her, or the previous frame's pull or look down stopped on a stepped block.
- A downward move, or a look down (`PoseFitAfterMoves`, `ShrinkingLowersSamus`), stopped by a
  stepped block → it seats her [C-step-down, C-down-odd]
- A stepped block, like a solid one, is met in every column her body spans and stops her flush
  with subpixel FFFF (`BlocksStopFlush`).
- After every horizontal move, whether or not it met solid enemies, two checks run, each asking
  just one cell and only on a sloped surface (a stepped block takes no part in them).
- **Floor.** The block at her centre column and her bottom edge's row is a sloped floor, and her
  bottom edge is in its solid part, `bottom ≥ top`, the surface's top row at her centre column →
  she is lifted by whole pixels until her bottom edge is on the last air row above the surface,
  `top − 1`, and that lift seats her [C-seat-lift]
- With her bottom edge already on that last air row, or higher, nothing happens and she is not
  seated, so that frame's pull is her speed plus 1 px (C-seat-lift against C-seat-none).
- **Ceiling.** Then, the block at her centre column and her top edge's row is a sloped ceiling,
  and her top edge is in its solid part or on the first air row under it, `top edge ≤ bottom + 1`
  → she is pushed down by whole pixels until her top edge is on that first air row, and the push
  seats her, also when it moves her 0 px because her top edge was already there, as in
  samus-walljump-16:44, -22:44 and -28:44 [C-slope-ceiling-push]
- A horizontal move meeting a sloped surface → it is never stopped by it (how a sloped floor
  changes the move's length is `SlopesSlowTheWalk`) [C-slope-turn-walk, C-slope-walk-left]
- A vertical move meeting a sloped surface that can't stop it → it passes as through air: a
  sloped floor or ceiling in another column her body spans than her centre's (only the block at
  her centre column counts), a sloped floor on a rise, a sloped ceiling on a downward move, or a
  sloped floor at her centre column whose last air row her bottom edge at the target doesn't
  reach, b < t − 1 (below) [C-slope-edge, C-slope-ceiling-side, C-slope-roll-carry,
  C-slope-run-off]
- **A downward move onto a sloped floor.** Where it ends is found from her position plus the
  whole move, subpixels added (`BlocksStopFlush`); `b` is the row in the block of her bottom edge
  there, `t` the surface's top row at her centre column (t − 1 is the last air row above it), and
  `d` the move's pixel part.
- Her bottom edge at the target on the last air row or lower, `b ≥ t − 1` → the stop is by whole
  pixels: she moves `max(0, d + t − 1 − b)` px, the move's subpixel part lost and her y subpixel
  kept, not set to FFFF, whatever the surface's shape; she lands (`Landing`, or on the ground the
  pull's flush stop), and this stop doesn't seat her [C-slope-land, C-slope-edge,
  C-slope-roll-carry, C-slope-roll-carry-next, C-slope-carry-kept]
- So with her y subpixel and the move's subpixel part adding to less than a pixel she stops with
  her bottom edge on the last air row (C-slope-land), and a move that would end exactly on it
  already stops there.
- So when they carry into a pixel, the target's row is one lower and she stops 1 px higher, her
  bottom edge on the row above the last air row: the carried pixel moved her target's row, not her
  (C-slope-roll-carry, C-slope-roll-carry-next, C-slope-carry-kept, C-slope-walk-left). A run or
  a roll down a slope from y subpixel
  FFFF, with a pull that has a subpixel part, stops so: samus-mockball 91 (the spring ball's pull of 9.4000 from
  04B9.FFFF stops at 04BD.FFFF, its bottom edge on row 3 above a surface whose top row is 5), and
  the same in the runs of samus-mockball and the four samus-shinespark rows with a kept vertical
  speed, and in chain-0220-D017 39-42 with none. Seated, the pull is 1.0000, which never carries.
- So with her bottom edge already below the last air row (inside the surface's solid part) the
  move never takes her up: she moves 0 px and lands. That needs a move with no horizontal move
  before it in the frame (the elevator's 1 px, a look): after a horizontal move the floor check
  above has already lifted her out of the surface.
- A sloped floor at her centre column and a solid or stepped block in another column of that row
  → which of the two decides is the order of `BlocksStopFlush` [C-down-odd, C-down-even]
- Rising so that her top edge at the target reaches a sloped ceiling's solid part at her centre
  column, or the first air row under it → she doesn't move up at all that frame (her subpixel
  kept), and the rise ends as at a flat ceiling (`WallsAndCeilings`) [C-slope-ceiling-edge]
- The surface's height at each column is world data; the vectors give it as `world.slope_floor`
  and `world.slope_ceiling`.
- How a model holds it is a representation, and either side will do. A surface can as well be
  held as its depth from the block's open side: a floor's top row as it is, a ceiling's bottom
  row counted up from the block's bottom row (15 less it), with 16 (an empty column) and 17 (a
  column far past) the same for both. The last air row above a floor is then one less than the
  depth, counted from the top, and the first air row under a ceiling one less than the depth,
  counted from the bottom, so every rule here reads the same, the empty and far columns
  included; nothing changes but where the vectors' numbers are converted.
- **An empty column.** A column of a sloped surface holding none of the surface (the whole column
  is air in that block; the vectors write it as 16, for a floor and a ceiling alike) → it counts
  as a surface just past the block's far edge [C-slope-floor-empty, C-slope-ceiling-empty,
  C-slope-ceiling-empty-on]
  - So, as a floor, the last air row above it is the block's bottom row. A downward move whose
    bottom edge at the target is on that row stops and lands her there, as above; one that ends
    higher passes. The check after a horizontal move never lifts her.
  - As a ceiling, the first air row under it is the block's top row. A rise whose top edge at the
    target is on that row doesn't move her and ends the rise, as above; one whose top edge ends
    on any lower row of the block moves on. The check after a horizontal move, with her top
    edge on that row, pushes her 0 px and seats her.
- **A column far past.** A column whose surface lies more than one row past the block's far edge
  (air in that block, as an empty one is; the vectors write it as 17, for a floor and a ceiling
  alike) → it never meets her, in either direction: as a floor it never stops a downward move,
  whatever row of the block her bottom edge reaches, and the check after a horizontal move never
  lifts her; as a ceiling it never stops a rise, whatever row of the block her top edge reaches,
  and the check after a horizontal move never pushes her; it never seats her [C-slope-floor-far,
  C-slope-ceiling-far]
- So that frame's pull is her speed plus 1 px, unless something else seated her. A sloped shape
  that rooms use has such columns across half its width.
- checked: oracle (samus-walljump-16/22/28 frame 44; samus-walljump-28:62 and
  samus-screw-attack:66 for the sloped ceiling; chain r01:677, samus-walljump-22:93 and
  samus-input-poses:426 for the landing that keeps the subpixel); harness (SL1 and SL2,
  samus-mockball 91 and 92, the stop a pixel above after a carry, and SL1 a rectangle in another
  column passed; SL3, chain-0220-D017 43, a pull that ends above the surface's last air row passes
  and she walks off); constructed (C-slope-roll-carry and C-slope-roll-carry-next, SL1's and
  SL2's rules over an invented room, C-slope-run-off, SL3's, C-slope-land, C-slope-edge,
  C-slope-ceiling-edge, C-slope-ceiling-side, C-slope-ceiling-push, C-slope-carry-kept, C-seat-lift, C-seat-none, C-step-down, C-down-odd,
  C-aim-slope, and for the empty column C-slope-ceiling-empty, C-slope-ceiling-empty-on,
  C-slope-floor-empty, and for the column far past C-slope-floor-far, C-slope-ceiling-far).

### SlopesSlowTheWalk
- kind: mechanic.
- summary: a sloped floor shortens the move she makes along it.
- params: the walk factor from the world, a `SlopeFactor` in 1/256ths for each sloped floor.
  [SlopeCells](../world/world-blocks.md#slopecells) gives movement the resolved factor. Movement
  vectors
  give it as `world.slope_floor.factor`.
- switch: none.
- A horizontal move made while her vertical speed is exactly 0 (standing, running, turning,
  rolling, the first frame of a fall from rest, or after a rise ends at the frame's start), whose
  leading edge's column meets a sloped floor → it is shortened by that floor's walk factor `f`,
  exactly: the move is cut to a multiple of 0.0100 (1/256 px), rounding towards minus infinity,
  only the pixel part's value mod 256 kept, then its length multiplied by the factor (no bits
  lost) and the direction put back, `sign(d) × (|cut(d)| mod 100.0000) × f` [C-slope-turn-walk,
  C-slope-fall-walk, C-slope-walk-left]
- So a leftward move's length rounds up. 1.7000 at 0.C0 is 1.1400, 4.C000 at 0.D8 is 4.0200, and
  0.C000 at 0.C0 is 0.9000; a factor of 1.00 still cuts the move to a multiple of 0.0100.
- A move the horizontal limit cuts (`BlocksStopFlush`) → the factor shortens the limited move:
  with a limit of 1 px and a factor of 0.80, a 2.C000 move is limited to 1.C000 and shortened to
  0.E000 [C-attempt-request-stages]
- Solid enemies judge the move before it is shortened (`SolidEnemies`).
- A sloped ceiling never shortens the move, nor does a sloped floor with any vertical speed but 0
  (C-slope-walk-ceiling, C-slope-walk-air).
- The cells that count are those `TouchedCells` names for the move: the leading edge's column at
  the move's unshortened target, in each row her body spans; each sloped floor among them → it
  shortens the move again, top row first [original only]
- A solid block below it in that column still stops her as `BlocksStopFlush` says.
- Her speeds stay as they are: only that frame's move is shorter (C-slope-turn-walk,
  C-slope-fall-walk).
- The aim change's step (`AimingAndShooting`) is a horizontal move too: on a 0.C0 floor it moves
  her 0.C000.
- checked: oracle (harness: S1 samus-input-poses:512, S2 r01:717; the moves of r01:625-630 at
  0.C0 and of r06:123-126 at 0.D8, aim steps included); constructed (C-slope-turn-walk and
  C-slope-fall-walk, S1's and S2's rules over an invented room, C-slope-walk-left, C-slope-walk-air,
  C-slope-walk-ceiling; the limit before the factor, C-attempt-request-stages).

### TouchedCells
- kind: output.
- summary: which cells her moves and looks reach, and which she is inside, in order.
- params: none.
- switch: none.
- Some cells react when she reaches them (one that changes the scrolling, an item, a door, a floor
  that crumbles); what they then do belongs to their own domains. Motion reports which cells she
  reaches, in order, so the world can raise those reactions. Two reports come out of a frame.
- **The cells her moves and looks reach.** They are the cells of the spans she asks
  (`SamusMotionAsksSpans`), each span in its order, up to the cell that stops her.
- Each move of the frame (the horizontal move, the near-wall test of `WallJump`, the ground pull or
  her vertical move, the aim change's step, the elevator's 1 px), then each look of the pose change
  (pose fit's block looks, `PoseFitAfterMoves`, in the order given there, or the look of
  `ShrinkingLowersSamus`) → in the order they happen, the cells of her leading edge's line at the
  move's target, the line `BlocksStopFlush` names [C-touch-run, C-touch-wall, C-near-wall-item,
  C-touch-aim-step, C-touch-near-wall-look, C-touch-fit-looks, C-touch-lowering-look]
- A horizontal move → the column of her leading edge at the target, in each row her body spans
  where she stands before the move, top row first [C-touch-run, C-touch-wall]
- A vertical move → the row of her leading edge at the target, in each column her body spans
  where she stands before the move, left to right on an `Even` frame and right to left on an
  `Odd` one [C-touch-fall-odd, C-touch-run]
- Each cell → it comes with its way: one of four directions for a move (down, left, right or up),
  or `Look` for a look, because some reactions depend on it [C-touch-run, C-fit-ceiling,
  C-shrink-floor, C-near-wall-item]
- The ways are listed alphabetically; the order means nothing. The near-wall test, pose fit's
  looks and the shrink's look are looks, not moves: they don't move her.
- The near-wall test → its cells are those of a horizontal move of 8 px towards the wall from
  where her horizontal move left her [C-near-wall-item]
- A vertical look → its cells are those of a vertical move of its distance, an 8 px look's cells
  before its own look's where the 8 px rule applies (`PoseFitAfterMoves`) [C-fit-ceiling,
  C-fit-step-ceiling, C-shrink-floor]
- A reaction that depends on the way she moves (a floor that crumbles, a station she enters from
  one side, a save point's access) → it doesn't answer a look; the others (an item, a
  cell that changes the scrolling, a door to a room, spikes) do, as for a move [C-near-wall-item]
- The world answers a reacting cell's solid-or-air for a look as for a move (`OtherBlockKinds`).
- The first cell that stops her → the report ends there: the cells after it on the line are not
  reached [C-touch-wall, C-kind-spikes, C-kind-reacting-solid, C-touch-stop-first]
- A move of exactly 0, or a move or a look that a solid enemy decides (`SolidEnemies`) → it
  reaches no cells: pose fit's enemy looks reach none [C-touch-inside-twice, C-touch-enemy-first]
- A cell that stands for another (`OtherBlockKinds`) → it is reported as the cell it stands for
  [C-kind-stand-in].
- The room accepts a cell in a move, look or inside sample → give world-blocks the actual
  room cell that answered that span element, after any stand-in. That room cell stays with
  the report's existing coordinate, in the same order and with the original way or point.
  [PastTheEdges](../world/world-blocks.md#pasttheedges) determines the room cell even when the
  geometric
  coordinate differs [C-scroll-centre-across-edge, C-scroll-touch-across-wrap].
- **The cells she is inside.** Each inside receipt names its room cell and the contact point
  sampled before her moves. The sample starts in her centre column
  [C-touch-run, C-touch-inside-stand-in].
- Each frame → report her bottom edge's row as `Bottom` [C-touch-run, C-touch-inside-twice,
  C-touch-bottom-shared].
- Her centre's row `≠` her bottom edge's row → report her centre's row as `Centre`
  [C-touch-inside-twice, C-touch-wall, C-touch-top-skipped].
- Her top edge's row `≠` her bottom edge's row, and the three rows' numbers combined
  `top xor centre xor bottom ≠ 0` → report her top edge's row as `Top`
  [C-touch-inside-twice, C-touch-wall, C-touch-bottom-shared, C-touch-top-skipped].
- The order is bottom, centre, then top, omitting any point whose condition fails. When
  centre and top share a cell and both are reported, each keeps its own point
  [C-touch-inside-twice, C-touch-bottom-shared].
- An inside point in a cell that stands for another → resolve the cell as for a move and
  keep the point [C-touch-inside-stand-in].
- checked: oracle (harness, W15: the near-wall test reaches item-morph-ball's item cell, and the
  game picks the item up); original only (area-brinstar's scrolling cells; W15's pose-fit looks);
  constructed (C-near-wall-item, W15's cells over an invented room, C-touch-run, C-touch-wall,
  C-touch-fall-odd, C-touch-inside-twice, C-touch-bottom-shared, C-touch-top-skipped,
  C-touch-inside-stand-in, C-touch-stop-first, C-touch-enemy-first,
  C-touch-aim-step, the C-kind vectors, and the looks' cells in C-fit-ceiling,
  C-fit-step-ceiling, C-shrink-floor, C-touch-fit-looks, C-touch-lowering-look and
  C-touch-near-wall-look).

### OtherBlockKinds
- kind: mechanic.
- summary: how the remaining kinds of cell meet her motion.
- params: none (the table is data).
- switch: none.
- A cell of one of the kinds below → it is solid (it stops her as a solid block does,
  `BlocksStopFlush`), air (it never stops her), or decided by the cell's own reaction this frame,
  as the table says, and is reported as `TouchedCells` says, whatever it does [C-kind-spikes,
  C-kind-door, C-kind-reacting-air, C-kind-reacting-solid]

| Kind | To her motion | Its own domain |
| --- | --- | --- |
| a door that leads to a room | air: the move goes on, and her passage to that room starts | doors |
| a door that leads nowhere (an elevator's) | solid | the elevator |
| spikes | solid | damage and knockback, which start no sooner than the next frame |
| air with spikes in it | air | damage, from the cells she is inside |
| a block her shots break, a block her grapple holds | solid | shots, grapple |
| air her shots act on | air | shots |
| a block her bombs break | solid, unless its reaction lets her through this frame | bombs |
| air her bombs act on | air | bombs |
| a reacting block (one that crumbles, one only speed breaks, an item's) | solid or air, as its reaction answers this frame | those blocks, items |
| reacting air (a cell that changes the scrolling, a moving floor, an item) | air | scrolling, room pushes, items |
| a cell that stands for another | like the cell it names, in its own place; one that names nothing is air | the room's data |


- Cells: air; solid; air: the move goes on, and her passage to that room starts; solid, unless
  its reaction lets her through this frame; solid or air, as its reaction answers this frame;
  like the cell it names, in its own place; one that names nothing is air.
- A cell that stands for another → it names a cell some number of cells away along its row or its
  column, and meets her exactly as that cell's kind and shape would if it were here: the stop and
  the slope's shape are at this cell's position; a chain of such cells is followed to its end
  [C-kind-stand-in]
- A reacting cell → the world answers its solid-or-air for each touch, and the answer may change
  from one touch to the next (a floor that crumbles holds her, then falls away)
  [C-kind-reacting-air, C-kind-reacting-solid]
- checked: constructed (C-kind-spikes, C-kind-door, C-kind-reacting-air, C-kind-reacting-solid,
  C-kind-stand-in, C-refuse-touch, C-refuse-after-stop, C-refuse-stand-in); also on the original.


### SamusMotionAsksSpans
- kind: mechanic.
- summary: her motion asks the room about spans of her body, one for each line a move or a look
  tests, and reads each cell's answer in the span's order.
- params: none.
- switch: none.
- A span, as [world-blocks](../world/world-blocks.md) names her motion's questions: a first cell
  `(x, y)`,
  each 0 to 4,095; the way it steps, `Down` (down a column), `Left` (leftward along a row) or
  `Right` (rightward along a row); and its length, 1 or more cells. The room answers each of its
  cells, in its order, with what her motion meets there: air; solid; answered per touch; a
  stepped cell, its four quarters each solid or open; a sloped floor or ceiling, its 16 depths and
  its walk factor; or a stand-in, with the cell it stands for or none (world-blocks §1.4). It may
  refuse a cell instead (`TheRoomRefuses`).
- Her body's edges are pixel positions, each mod 65,536, from her position's pixel parts `x` and
  `y` and her body (§1.3): left `x − rx`, right `x + rx − 1`, top `y − ry`, bottom `y + ry − 1`. An
  edge's cell along its axis is the edge divided by 16, 0 to 4,095.
- The length of a span across her body, from its near edge `a` to its far edge `b` (top to bottom,
  or left to right) → `((b − 16 × (a div 16)) mod 65,536) div 16 + 1` cells, so a body whose top
  edge is above the room or whose left edge is left of it spans the cells the count reaches
  across that edge (world-blocks' `PastTheEdges`) [C-refuse-move, C-refuse-look,
  C-refuse-past-top, C-refuse-fall-past-left]
- A horizontal move or look (her horizontal move, the near-wall test of `WallJump`, the aim
  change's step) → one span: its first cell in the column of her leading edge at the target (the
  edge `BlocksStopFlush` names) and in the row of her top edge where she stands before the move;
  way `Down`; its length from her top edge to her bottom edge [C-refuse-move, C-refuse-look,
  C-refuse-touch, C-refuse-after-stop, C-refuse-past-top]
- A vertical move or look (the ground pull or her vertical move, the elevator's 1 px, pose fit's
  block looks, the shrink's look) on an `Even` frame → one span: its first cell in the row of her
  leading edge at the target and in the column of her left edge where she stands before the
  move; way `Right`; its length from her left edge to her right edge [C-touch-run,
  C-touch-lowering-look, C-refuse-fall-past-left]
- The same on an `Odd` frame → its first cell in the column of her right edge; way `Left`; the
  same length [C-touch-fall-odd, C-refuse-fall-odd]
- A move of exactly 0, or a move or a look that a solid enemy decides, asks no span
  (`TouchedCells`). Pose fit's 8 px look and the look of its own distance after it each ask their
  own span (`PoseFitAfterMoves`) [C-fit-ceiling, C-fit-step-ceiling].
- The span's answers → she reads them in the span's order, one cell after another, as
  `BlocksStopFlush`, `TouchedCells` and `OtherBlockKinds` say: a stand-in is followed to the cell
  it stands for, the cell is reached, a cell answered per touch has its touch asked, and the first
  cell that stops her ends the span. The cells after it, asked with the span, are neither read nor
  reached [C-refuse-after-stop, C-kind-reacting-solid, C-touch-wall]
- A stand-in's answer naming a cell → she asks a span of 1 cell, that cell, way `Right`, and reads
  its answer in the stand-in's place, on along the chain to a cell of another kind; a stand-in
  that names none is air [C-kind-stand-in, C-refuse-stand-in]
- The cells she is inside (`TouchedCells`), before her moves → each a span of 1 cell, way
  `Right`, in the order `TouchedCells` gives; she reads each one's answer, following a stand-in to
  the cell it stands for, as the cell's reaction to her being inside it reads its kind
  [C-touch-inside-twice, C-refuse-inside]
- The checks after a horizontal move of the floor and of the ceiling (`SlopesCarry`) → each a span
  of 1 cell, at her centre column and that edge's row, way `Right` [C-seat-lift]
- checked: constructed (the refused spans name their question: C-refuse-move, C-refuse-look,
  C-refuse-past-top, C-refuse-fall-past-left, C-refuse-fall-odd, C-refuse-inside; the order of the
  answers: C-refuse-after-stop and the `TouchedCells` vectors).

### TheRoomRefuses
- kind: mechanic.
- summary: when the room refuses a question her frame asks, the frame is refused and nothing of
  her State changes.
- params: none.
- switch: none.
- The room may refuse a cell of a span (world-blocks reports one outside the room,
  `PastTheEdges`, whose answer is not the room's) and a touch of a cell answered per touch (one
  whose answer no part of the room gives yet, world-blocks' `AnswersToSamusMotion`). It never
  refuses the solid enemies (`SolidEnemies`).
- A refused cell she reads (`SamusMotionAsksSpans`) → the frame is refused: the caller is told the
  question, the span (its first cell, its way and its length) and the refused cell, and the room's
  reason; nothing of her State changes, and the frame reports none of its outputs (§1, §1.4,
  `TouchedCells`) [C-refuse-move, C-refuse-look, C-refuse-stand-in]
- A refused cell in the frame's second step (§12: the aim change's step, pose fit's looks, the
  shrink's look) → the frame is refused the same way: what her first step changed is not kept
  either [C-refuse-aim-step]
- A refused touch → the frame is refused the same way, the question being the touch: its cell and
  its way (`TouchedCells`) [C-refuse-touch]
- A refused cell she is inside → the frame is refused the same way, before her moves, the
  question being that cell's span of 1 cell [C-refuse-inside]
- A refused cell after the cell that stops her → she doesn't read it, so it refuses nothing: the
  frame goes on as if the room had answered it [C-refuse-after-stop]
- The first refusal ends the frame: she asks nothing after it.
- So a refused frame is refused whole, both of the frame's steps (§12) included: her State after
  it is the one she started it in, the words world-blocks' `DrawsByPlace` uses for a refused
  frame.
- checked: constructed (C-refuse-move, C-refuse-look, C-refuse-touch, C-refuse-inside,
  C-refuse-stand-in, C-refuse-aim-step, C-refuse-past-top, C-refuse-fall-past-left,
  C-refuse-fall-odd, C-refuse-after-stop).

---

## 9. Numbers

- `below`, on 16-bit parts, is defined in `WordwiseTopSpeed`.
- Adding `P.S` carries the subpixel into the pixel part, mod 2^16 on the pixel part.
- A vertical move uses the vertical speed from before that frame's gravity (`RisingAndFalling`);
  a halt's speeds are those after that frame's moves.

### WordwiseTopSpeed
- kind: quirk.
- summary: the top speed is tested part by part.
- params: none.
- switch: **Toggle**, `Wordwise` (vanilla) or `Exact`.
- `below(a, b)` on 16-bit parts: bit 15 of `(a − b) mod 2^16` is set. 1000 is not below C000;
  C000 is below 4000 and below 0. `Dash` uses it too.
- The test is on the speed's size: `p.s` hers, tp.ts the top's.
- `Wordwise`, `below(p, tp) or (p = tp and (s = ts or below(s, ts)))` → she keeps her speed
  [R2, R61, C-cap-exact, R94]
- `Wordwise`, any other speed → she takes the top speed [C-cap, R100, R134]
- So 2.1000 and 2.0000 snap up to 2.C000, 3.C000 is kept over 3.4000, 0.C000 is kept over 0, and
  2.2000 snaps down to 1.4000.
- `Exact` → the smaller of the two, `min(speed, top)` [C-cap-exact]
- checked: oracle (`Wordwise`, the running vectors); constructed (C-cap, C-cap-exact,
  C-aim-enemy-stop).

## 10. Out of scope, and what remains

- **Slopes:** the corners of steep blocks.
- **Liquids:** other speeds and gravity in water and lava, and lava or acid ending a dash built with
  the speed booster.
- **The speed booster beyond her motion.** Its dash cap and higher jump are in (`Dash`, `Jumping`).
  The rest begins with the shinespark, whose own spec it is: after a while running at full speed she
  starts to glow, which her run's animation decides, and the glow is what a crouch stores as the
  shinespark's charge, what enemies and the blocks only speed breaks react to, and what the echoes
  follow. How she looks while she builds speed and glows (her run's animation pace, the glow's
  palette) is how Samus looks. Neither changes her speeds or position. The booster switched on or
  off mid-run (by the pause screen) is an item switched mid-pose, out of scope here.
- **Pushes:** conveyors, quicksand, bomb jumps, grapple, shinespark. A hit's knockback is §12.
  Ridley's flyby shove is §13.
- **Her outputs under a push.** Where a push moves her in a frame, pose fit and the shrink still
  place her as `PoseFitAfterMoves` and `ShrinkingLowersSamus` say, and the placement is
  still theirs, but from where the push left her, and the push decides what they meet: in
  terrain-quicksand the sand carries her 1.C000 down, and the look down meets the sand at once, so a
  body 7 px taller is pushed up 7 px (62, 75), and it holds her up so that the crouch she starts
  lowers her 5 px (151, 389). Without the push she meets open air there: the body grows about its
  centre, or she walks off. So her y and the placement are the push's on those
  frames, with the push.
- **A knockback's end** is §12 (`PushEnds`). Out of scope there: a push taken as the ball, a
  push longer than 45 frames, an `Up` push a ceiling stops
  (the Ceres run never meets a ceiling in a push), a push whose pose fit would refuse
  `Recoiling`, and her animation's end on a push's last frame. A hit in a liquid starts a slower rise; liquids
  are out of scope. A push ending in `Recoiling` while a shot is fully powered up brings back that
  shot's hum; the charge beam is out of scope here.
- **A newly created Samus in another pose.** `NewlyCreated` (§1.5) covers a creation standing
  still facing left, right or the screen. A creation in the air, in a spin, in `Recoiling` or in
  any other pose is out of scope; no creator makes one.
- **Animation timing:** how far an animation has run and the end it reaches, samus-appearance's
  (`ClipEnds`, an input here, §1.3); its frames are drawn by the sprite, and readying a wall jump
  shows only there (`WallJump`). What this domain reports for it is §1.4.
- **The demos:** while the game plays its own recorded input, a turn's or a landing's end
  hands over whatever the pad; this spec covers play.

## 11. Open questions

- With more than one solid enemy in a move's reach, the first in the world's order that she
  reaches decides (`SolidEnemies`): constructed vectors check it (C-attempt-running-miss-touch,
  C-attempt-running-gap-touch, C-attempt-running-touch-gap); no recorded vector does yet.

- Answered: an animation's end neither brings nor cancels the extra pixel of
  `AimingAndShooting`; the step follows the pose the pad chart and her moves chose.
- The elevator's descent: in area-brinstar she moves down 1 px and 2 px on alternate frames while
  she faces the screen, so the elevator carries her on top of `RidingTheElevator`'s 1 px. That
  carry belongs to the elevator's own lane; C-elevator checks her own 1 px alone.

1. Answered: a spin carried on (`WallJump`) counts choices of her pose, not frames: the frame she
   takes the spin is one, a frame whose row keeps the spin by name is none (WS1,
   C-spin-named-row), and a ceiling that stops her rise is one (C-spin-ceiling). A choice records
   the pose she ends in, a refused landing's the spin (C-fit-land-refused-spin).
2. Answered: the pose chart's steps are §7's `pose_step` vectors. In the motion vectors her pose
   changes by a jump, a fall, a turn from the ground or a spin reversed; for pose fit, by a
   landing, a take-off, standing up and unmorphing (PF1-PF3, U1, the C-fit vectors); and for
   `ShrinkingLowersSamus`, by starting to crouch or morph (SH1-SH3, C-shrink-floor).
3. `RidingTheElevator` and stepped blocks have constructed vectors only: no recorded frame is
   clean for them (`SolidEnemies` now has W13 and W20). `SlopesCarry`'s ground pull onto and
   past a sloped floor has harness cases (SL1-SL3) and constructed vectors over invented rooms
   (C-slope-roll-carry, C-slope-roll-carry-next, C-slope-run-off); its other rules are
   constructed. The slope
   landings in r01 and samus-walljump-22 need lead-ins through a spin's drift and a sloped floor's
   effect on a move's length (`SlopesSlowTheWalk`).
4. The water rows and terrain-quicksand supply no vectors. Their liquid and quicksand rules
   are out of scope. The flyby in samus-ceres-push supplies §13 witnesses.
5. Answered again: landing on a solid enemy's top (item-morph-ball frame 797) clears the y
   subpixel because the landing pose's fit looks down and finds her touching the enemy
   (`SolidEnemies`, W13). The earlier reading (the gap less 1, so she touches a pixel early) was
   wrong: a gap of 0 is boxes whose pixels are next to each other.
6. Answered: the crouch take-off's push and lift come in one frame (PF1, `PoseFitAfterMoves`).
   Which comes first shows only with a block within 10 px above her, which no record has.
7. Answered: holding no button during a turn ends the skid; holding only buttons that change
   nothing ends it on the ground and keeps it in the air (`TurningRound`, R11, R12, R141).
8. `Moonfall` has M1 (r03), whose lead-in runs through the turn's end. Whether a turn's end into a
   straight jump's pose (§7) also starts one is not yet traced against a record.
9. 31 of the 149 recorded frames were dropped because no lead-in from a plain start reaches them
   through frames the spec covers (mostly after a wall jump's kick or a body change in the air).
10. Dropped after the first implementation: two frames that rise into a sloped ceiling
   (samus-walljump-28:62, samus-screw-attack:66; `SlopesCarry`), two from a bomb jump
   (samus-bomb-jump-vertical:1009, 1010) and two from a grapple release (samus-grapple-release:322,
   323), both out of scope (§10).
11. Crouched, with down and jump both just pressed in one frame, the morph wins (`PadChart`): original
   only. No record presses both in one frame; open until one does.
12. Answered: a turn in a jump or a fall that meets the floor before its animation ends stays the
   turn, its vertical speed still growing, and lands only after the turn ends (`Landing`,
   `WhatSamusMovesMet`; TL1-TL3, TP1, TP3). The ground turn sinking onto a floor is the same (TL4,
   TP2).
13. A moonwalk's jump turn with the moonwalk aimed (§7, the moonwalk's own aim): no record has one,
   and the chart's rows for that turn (`PadChart`, "turning ... from the moonwalk's jump") are
   checked for the unaimed turn only.
14. The let-go row while `Landing` (kept as she is, an aimed landing included) is original only:
   no vector checks it yet. Landing firing is on record (landings with shoot held) but has no
   vector.
15. The empty column and the column far past (`SlopesCarry`) have constructed vectors only. A floor's empty column stops a
   downward move that ends on the block's bottom row; whether any room's floor meets her that way
   is not measured.
16. No vector yet covers the check after a horizontal move on a column far past: a ceiling column
    just past pushes her 0 px and seats her, one far past does neither. Constructed vectors would
    settle it; until then it rests on the original.
17. The looks' cells (the near-wall test's, pose fit's and the look of `ShrinkingLowersSamus`) are
    reported in `TouchedCells` with the way `Look`. Open is only how the doors' and damage's
    domains answer a `Look` cell: in the original a door to a room starts her passage and spikes
    hurt her from one, as from a move, she takes an item and a scrolling cell acts, while
    reactions that depend on the way she moves do nothing. The motion vectors check the cells
    (C-near-wall-item, C-fit-ceiling, C-fit-step-ceiling, C-shrink-floor), not what the doors and
    damage do.
18. A look up of pose fit whose row holds a sloped floor (a ledge's slope above her head): the
    original tests it as it tests a sloped floor below her, which can give a room no look down
    would. No record or vector meets one; open.
19. Left and right held together (`PadChart`): only a spin is on record (R102, r04:308). The other
    situations' ranks with both held rest on the original; no vector holds both there yet.
20. The morph's end (`AnimationEnds`): the original hands over the ball `Still` when her vertical
    speed is 0 and the ball `Falling` at any other, wherever she is. The table's "on the ground"
    and "in the air" give the same pose except at a vertical speed of 0 in the air (the morph
    ending on a rise at 0 or on a fall's first frame from rest), where the original's ball is
    `Still` and then walks off. No record or vector has one; open.
21. Answered: a change of shape started from a bouncing ball ends her vertical motion and its
    bounces (`ShrinkingLowersSamus`, C-unmorph-on-bounce).
22. A crouched turn aimed up, down or up-forward, on the ground with a vertical speed she keeps
    there (`FollowingTheGround`; crouching from a run keeps +1.3400 in samus-shinespark-left
    176-189, and an upward one is C-ground-rise-kept's): the original moves it as a turn in a jump,
    by that speed under the pull, where the unaimed crouched turn keeps the speed without moving by
    it, as the spec says of every pose on the ground. The records have the aimed crouched turns only
    with no vertical motion, where the two move alike; open until the oracle shows one.
23. The intro's stand while she moves (`TheIntroStandsSamusLeft`): at every recorded stand her
    speeds, dash, bounces, jump held through, push and shove are 0 or idle, so the records can't
    tell a stand that keeps them from one that clears them. The entry keeps them, as game does
    today; open until a record stands her moving. A stand that turns her round with a speed under
    way is open too: the original keeps her speed's size and whether it carries on, skids or follows
    the pad, so carrying on it would then point the way she newly faces; read as a signed speed
    kept, she would skid instead. No vector holds one: C-stand-kept faces left already.
24. A refused cell after the cell that stops her (`TheRoomRefuses`) refuses nothing, because she
    never reads it: the original reads no block after the first that stops her. A room may instead
    refuse the whole span when any of its cells is outside it; the spec holds the cell-by-cell
    reading, which keeps every frame the original plays (C-refuse-after-stop).
25. Her body is 0 px by 0 px after the new game's start through the whole recorded elevator ride
    (§1.3). A span across a body of 0 has the length `SamusMotionAsksSpans` gives, 4,096 cells where
    the edge is on a cell's first pixel; no recorded frame with that body makes a move that asks
    one, and none is in this spec's vectors.
26. The choice before at the intro's room starts (`TheIntroStandsSamusLeft`): the hand-off's shift
    of the choices is in the original, but at the fight's start the record holds the same for the
    choice before as for none, and the room start's own writes of the choices aren't traced. The
    entry shifts at both moments, as game does; no rule can tell the difference.

## 12. Thrown back by a hit

A hit from Ridley's tail or a steam puff pushes her back for a few frames. It throws her up
and clear, or drives her down and along the ground if she holds forward as it lands.
Holding back and jump during the push turns it into the backward leap, a long backward jump.
Damage is [samus-health](samus-health.md)'s. In Ceres,
[boss-ceres-ridley](../boss/boss-ceres-ridley.md)'s
`TailHits` and `PuffTouches` give no hit while her protection lasts. Protection outlasts the
push, so no Ceres hit reaches a push under way. In the flashback a ring can schedule a push
after Samus has finished her turn. How she looks is
[samus-appearance](samus-appearance.md)'s.

**What she reads.** The ordinary frame hit comes from the hitter. It is either absent or has a
**side** (`Side`:
`Left` or `Right`, the way it pushes her) and its **push time** (`PushFrames`, frames, 1 to 45).
In Ceres, Ridley's tail or a steam puff decides the side and push time from her position, body
and protection as the frame starts. Her body size comes from this domain's content (§1.3).
Samus-health takes the ordinary frame hit as `Impact`. Samus reacts to it after her moves
in the same frame.
Up to 45 frames, an `Up` push's rise stays above 0 to its end (`PushMoves`); more, or a ceiling stopping
an `Up` push, is out of scope (§10).

**The frame's two steps.** A frame of hers is two steps, in this order. Ceres hitters judge the
frame's hit as the frame starts, before the first; samus-health takes its damage between them:

1. **Her moves:** everything up to `her position after her moves` (§1, `MovesAsShePosed`): her
   horizontal and vertical moves in the pose she started the frame in, the push's moves
   (`PushMoves`), the leap's (`BackwardLeap`) and the drop the frame after a push
   (`AfterThePush`, whose falling or landing pose is the chosen one); and the choice of the pose the pad, her animation's end and her moves ask for (§7), not yet taken.
   It gives `her position after her moves` to the mini-map and the other outputs in §1.4.
2. **Her reaction, after any hit that frame is known:** the hit's push time and side
   (`PushTime`), the push's start (`PushStarts`) in place of the chosen pose, or else the chosen
   pose; the aim change's step (`AimingAndShooting`), pose fit (`PoseFitAfterMoves`) and the
   lowering (`ShrinkingLowersSamus`) for the pose she takes; the leap's start and the let-go at a
   push frame's end (`PushMoves`, `BackwardLeap`); the push's end (`PushEnds`); and the push
   time's count at the frame's end. It gives the rest: her pose, position and speeds as the
   frame ends, the y a placement put her at, "push started", and the State. With no hit and no
   push, it takes the chosen pose as every frame does.

On the ordinary hit's frame her moves are her own, and she ends it in the push's pose, rising
(PK1: crouched at 00D8.2000, 00C0.FFFF, her moves leave her there, and she ends the frame
`Recoiling` 5 px higher, rising at 5.0000).

**What she remembers.** The knockback: its push time left (`PushFrames`, 0 to 45), its side,
and the push under way (`Push`: none, `Up` or `Down`). It is State a caller gives and reads back,
as jump held through is (§1.2): a vector gives it as `before.knockback` and compares it as
`after.knockback`.

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| push time left | `PushFrames`, frames | how long the push goes on | `PushTime`, `PushStarts`, `PushEnds` |
| push side | `Side` | the way she is thrown | `PushMoves` |
| late ring push (input) | `Hit`: `Side` and `PushFrames`, frames | the way and time the ring sets | `RingPush` |
| push under way | `Push`: none, `Up`, `Down` | thrown up or driven down | `PushMoves`, `PushEnds`, `AfterThePush`; world-camera `LeadingSamus` (output) |
| push started (output) | `bool`: `PushStarts` started a push this frame; not State | her colours pulse | output (samus-appearance `HurtColours`) |

**Her poses in a push** (§2's action): `Recoiling`, upright, her facing kept; `Leaping`, upright,
her facing kept, travelling backward. Their bodies are content, as every pose's is (§1.3, body
size): the game's half-heights are 21 px and 19 px. In the ball the
push keeps her pose. In `Recoiling` her horizontal speed points the knockback's side, in
`Leaping` backward (against her facing), and in every other pose the way §1 says. World-camera
relies on `Leaping` keeping her facing: it reads her as going backwards in the leap once the
push is over (its `LeadingSamus`).

### PushTime
- kind: timing.
- summary: the push time counts down once at each frame's end.
- params: none.
- switch: none.
- A frame whose hit comes → the push time left becomes the hit's push time and the side the
  hit's side, before `PushStarts` looks [PK1, PK5]
- Every frame's end, after everything else → the push time left goes down by 1, to no lower
  than 0, whether a push is under way or not [PK1, PK2, C-push-waits]
- checked: oracle (0006); constructed (C-push-waits).

### RingPush
- kind: mechanic and timing.
- summary: a flashback ring sets the direction and time for a push on a later actor turn.
- params: none.
- switch: none.
- The encounter offers ring knockback → replace the push side and time left with the
  offered side and time. Carry the current push under way and the rest of Movement State
  forward [R-ring-push-contact, C-ring-push-replaces].
- The encounter offers no ring knockback → carry Movement State forward from the actor's
  turn [C-ring-push-absent].
- checked: oracle (R-ring-push-contact); constructed (C-ring-push-replaces, C-ring-push-absent).

Movement exposes `apply_ring_push` on its State and accepts the existing `types::Hit`
as the pair of offered `Side` and checked `PushFrames`. The caller invokes it when a
grant is present. The pair carries the same quantities as an ordinary hit. The late
update gives no movement output.

**Order that matters.** The flashback schedules its ring after the visible actor turn's
moves, reaction and `PushTime` countdown. The contact cut shows the new side and full
time with the pose and push under way from that actor turn [R-ring-push-contact].
`PushStarts` can start a recoil on the next visible actor turn from the saved grant.
The turn then spends one frame through `PushTime` [C-ring-push-next]. A ring can still
schedule a push when Samus is hidden and the actor turn is skipped.

### PushStarts
- kind: mechanic.
- summary: push time left with no push under way starts one after her moves, if her pose admits
  one.
- params: `push_rise` = 5.0000, her rise at the start.
- switch: parameter.
- The test is the frame's second step: after her moves, and after any hit that frame is known,
  on the pose she started the frame in. Push time left above 0,
  no push under way, and that pose upright or crouched, on the ground or in the air, in any
  action but those below → the push starts: her pose becomes `Recoiling` with her facing, in
  place of any pose the pad or her moves chose, and pose fit places her as for any taller pose
  (`PoseFitAfterMoves`: crouched on a floor she rises 5 px) [PK1, PK5]
- The same as the ball, the spring ball included → the push starts and she keeps her pose; the
  ball's push, its moves, rows and end, is out of scope (§10): the Ceres run never takes a hit as
  the ball
- A push whose pose fit would refuse `Recoiling` (too little room to grow) is out of scope (§10):
  no hit in the Ceres run comes where she can't stand
- `Turning`, a change of shape (`Crouching`, `Morphing`, `StandingUp`, `Unmorphing`),
  `Recoiling` or `Leaping` → no push starts; the time runs on, and the push starts on the
  first frame she starts in a pose that admits one while the time is still above 0; if the time
  runs out first, none starts [C-push-waits]
- The push's kind → `Down` when she holds forward (her facing's side) this frame and isn't the
  ball, else `Up` [PK1, PK5]
- At the start → her vertical speed is `push_rise` upward and she is rising; her horizontal
  speed keeps its size, her motion stays carrying on or skidding if it was (§1.2), and her dash
  is kept; the frame reports the push started [PK1, PK5, C-push-rise]
- checked: oracle (0006: PK1, PK5); constructed (C-push-waits, C-push-rise).

### PushMoves
- kind: mechanic.
- summary: in the push she is thrown the push's side, up or down; only back and jump change it.
- params: `push_gain` = 1.8000, `push_brake` = 0.8000, `push_top` = 5.0000.
- switch: parameter.
- A frame she starts in `Recoiling`, or the ball, with a push under way → horizontally her
  speed's size builds by `push_gain` to `push_top` (`WordwiseTopSpeed`), or, where her motion
  is carrying on or skidding (§1.2), brakes by `push_brake`, to no lower than 0; she moves by it
  plus her dash the push's side; her dash is neither built nor lost [PK2, PK3, PK4, PK8, PK9,
  PK10, C-push-gain, C-push-top, C-push-brake]
- At that frame's end, unless the pad starts the backward leap (below) → her motion follows the
  pad and she is no longer dashing (`Dashing`), so a brake lasts one frame and the next builds
  from what it left [PK8, PK9, C-push-brake]
- So a push from standing still moves her 1.8000, 3.0000, 4.8000, 5.0000 and 5.0000 on its five
  frames (the four after the hit and the end's), and one from a run at 2.C000 moves her 4.4000,
  5.C000 (kept, the top tested part by part) and then 5.0000, each plus her dash [PK10].
- A wall stops the move as any horizontal move does (`WallsAndCeilings`): her speed is 0 and
  builds again from 0 [PK3]
- `Up` → she moves up by her vertical speed, which then slows by the pull (`RisingAndFalling`'s
  0.1C00) and stays a rise [PK2, PK3]
- `Down` → she moves down by her horizontal move's speed, her dash included, plus 1 px (the
  ground pull, `FollowingTheGround`), and keeps her vertical speed as it is [PK4]
- A floor stopping that vertical move → her vertical and horizontal speeds are 0,
  she has no vertical motion, her motion follows the pad, and the push goes on: the next frame
  builds from 0, still the push's side [PK6, PK7]
- So a `Down` push on the ground moves her `push_gain` a frame, flush on the floor, and leaves her
  no vertical motion [PK6, PK7].
- The pad: back and jump both held, other buttons too or not → the backward leap starts at this
  frame's end: her pose becomes `Leaping`, her motion this frame still the push's; nothing
  else the pad does changes her pose or motion in the push [PK2, PK3, PK4]
- checked: oracle (0006: PK2-PK4; r05: PK6-PK10); constructed (C-push-gain, C-push-top,
  C-push-brake).

### BackwardLeap
- kind: mechanic.
- summary: the backward leap is a straight jump travelling backward with its own speeds.
- params: `leap_gain` = 0.C000, `leap_top` = 5.0000.
- switch: parameter.
- A frame she starts in `Leaping` → she moves as in a straight jump (`Jumping`,
  `RisingAndFalling`, `Moonfall`, `Dash`, `WallsAndCeilings`), backward taking the place of forward: holding
  either side her speed's size builds by `leap_gain` to `leap_top` (`WordwiseTopSpeed`) and she
  moves by it plus her dash backward; holding neither side her speed is 0 and she makes no
  horizontal move; jump let go while she rises ends the rise [PL1, PL2, C-leap-top,
  C-leap-gain]
- So from the push's 5.0000 the leap moves her 5.C000 and 5.0000 on alternate frames, the top
  being tested part by part.
- A leap, or the straight jump the pad makes of it, started with no vertical motion (a floor
  stopped the push) is the moonfall's (`Moonfall`): the speed grows 0.1C00 a frame from
  0 with no falling limit, moving her by the frame before's, while the push's time runs on; it
  ends when she lands or the push ends [PL4, PE4]
- The push's time runs on while she leaps, and its end (`PushEnds`) comes in the leap [PE1]
- The pad, at the frame's end, the rows taken in this order, left before right: facing right,
  left and jump held → she goes on leaping; facing left, left and jump held → the striding jump
  below; so with left, right and jump all held she goes on leaping facing right and takes the
  striding jump facing left [C-leap-both-right, C-leap-both-left]. Otherwise: back and jump held →
  she goes on leaping; forward and jump held →
  a straight jump with her legs striding (§2, aim `Forward`); jump held with neither side → a
  straight jump, legs together, aim `Forward` [C-leap-jump-held]; jump not held, nothing held
  included → the same straight jump, legs together, aim `Forward` [PL2, PL3]. The jump keeps her
  speed's size, now pointing her facing's way [PL2, PL3, C-leap-stride]
- Each jump starts as any straight jump does (`Jumping`): with a dash she carries on along her
  facing, without one she follows the pad; with jump held, her dashing is kept
  [C-leap-jump-held]
- Jump not held → that row is her let-go: after the jump has started she follows the pad again,
  not carrying on even with a dash, and she is no longer dashing (`Dashing`); her dash stays on
  her, so the next frame she moves it is gone (`Dash`) [PL3, PL5, C-leap-letgo-dash]
- So a leap begun from a dashing run and let go ends her dashing that frame with the run's dash
  still on her, and the next frame, holding forward, she drifts at the straight jump's top
  speed alone (PL5: 1.A000 of dash gone, 5.C000 cut to 1.4000); holding nothing she stops
  drifting there (C-leap-letgo-dash).
- The floor chooses the pose in a backward leap → she takes the landing pose from a straight jump,
  stows her gun and faces the way she was travelling backward. This takes precedence over
  the pad's choice to keep or let go of the leap. Pose fit, the stop on an accepted landing and
  the next frame's jump history are the ordinary landing's [R-escape-leap-lands,
  R-leap-lands-mirrored, C-leap-lands-shoot, C-leap-lands-held].
- checked: oracle (0006: PL1-PL3, PL5, PE1; r05: PL4; R-escape-leap-lands,
  R-leap-lands-mirrored); constructed (C-leap-top, C-leap-gain,
  C-leap-stride, C-leap-both-right, C-leap-both-left, C-leap-jump-held, C-leap-letgo-dash,
  C-leap-lands-shoot, C-leap-lands-held).

### PushEnds
- kind: mechanic.
- summary: the first frame she starts with a push under way and no push time left ends it.
- params: none.
- switch: none.
- That frame → her motion is her pose's (`PushMoves` in `Recoiling` or the ball,
  `BackwardLeap`'s in the leap, and in any other pose her own, §3-§8), and then the push is over:
  she keeps her pose and is handed back falling at 0 (§1.2), with no change of body to fit,
  whatever her motion did. No pose the frame chose is taken, and none of its effects: not the
  pad's row, its let-go (her motion stays as her moves left it) nor a landing a floor her motion
  meets that frame [PE1, PE2, PE3, PE4]
- So in the leap she can rise on that frame and still end it falling at 0 (PE3: up 5 px).
- checked: oracle (0006: PE1-PE3; r05: PE4).

### AfterThePush
- kind: mechanic.
- summary: the frame after a push ends in `Recoiling`, she drops by her speed and falls or
  lands.
- params: none.
- switch: none.
- A frame she starts in `Recoiling` with no push under way → she makes no horizontal move and
  keeps her horizontal speed's size; she moves down by the speed of her last horizontal move,
  her dash included, plus 1 px (the ground pull, `FollowingTheGround`); then she is
  `Falling`, her facing kept and aim `Forward`, her speed pointing her facing's way, or, where
  that move met a floor, she lands as from a straight jump (`Landing`) [PA1, PA2]
- On the first ordinary recoil cut after a getaway shove stops sideways → use the saved
  release speed for that downward move's ground pull. Her cleared horizontal speed and dash
  stay zero. Consume the saved release speed on this cut. A slope seat still gives the usual
  1 px ground pull [Gm-release-drop].
- checked: oracle (0006: PA1, getaway cut 1265; any-intro-2219: PA2; samus-ceres-push cut 1270); constructed (Gm-release-drop).

## 13. Moved aside by Ridley

Ridley's flyby supplies one out-of-the-way request after Samus has finished her ordinary
movement. Movement owns the pending request and travel side. The camera supplies the
left edge of its view, and the room supplies solids through the usual movement queries.
Appearance owns the recoil clip and the escape clock owns its own tick. This movement
uses the existing recoil pose and solid queries. It adds no damage, protection or hit recoil.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Out-of-the-way motion | idle, pending, or travelling with a horizontal side | GetawayArms, GetawayStarts, GetawayTravels |
| View left edge | whole room pixels | GetawayStarts |
| Centre split | 128 whole pixels from view left | GetawayStarts |
| Retained dash | movement state, a nonnegative P.S speed in px/frame | GetawayTravels |
| Horizontal slowdown | caller-supplied count of halvings, 0 through 5, zero in Ceres | GetawayTravels |
| Candidate pose | optional candidate from the existing pose chooser, with its command | GetawayTravels |
| Recorded choice | optional resolved Pose for this turn, including a repeated pose | appearance and pose history |
| Prior and older poses | two carried Poses, including facing and action | pose history and WallJump |
| Release speed | saved nonnegative P.S speed in px/frame, from the last shove attempt | AfterThePush |
| Horizontal carry | room-supplied signed P.S displacement in px this frame, positive right, zero in Ceres | GetawayTravels |
| Recoil body | imported pose half-sizes in whole pixels | GetawayTravels |
| Fit height | 21 whole pixels | GetawayStarts |
| Downward speed | 5 px/frame | GetawayStarts, GetawayTravels |
| Directional travel | four signed P.S distances (§8) | firing on the next cut, GetawayArms, GetawayStarts, GetawayTravels |

### GetawayArms
- kind: mechanic.
- summary: the flyby queues the shove for the following cut.
- params: none.
- switch: none.
- A flyby request after ordinary movement → mark motion pending. Keep that
  cut's pose, coordinates, speeds, published travel, recorded choice and pose history
  [Gm-arm, Gm-movie-arm, Gm-pose-history].
- checked: oracle (Gm-arm, Gm-movie-arm).

### GetawayStarts
- kind: mechanic.
- summary: Samus takes her recoil pose and chooses a side of the view.
- params: the centre split and downward speed above.
- switch: none.
- Pending → select the recoil pose with the same facing and publish its pose change to
  appearance. Subtract the fit height less the current half-height from her whole-pixel Y.
  Keep the Y fraction.
  Report the forced recoil selection as the recorded choice. Move the prior pose into older
  and remember the recoil pose as prior [Gm-pose-history].
  The start cut keeps the old collision height. The new pose's body applies on the next cut
  [Gm-left-start, Gm-right-start].
- A negative result when subtracting the view left and split from whole-pixel X, with signed
  16-bit wrap → travel left [Gm-left-start].
- A zero or positive result → travel right [Gm-right-start, Gm-centre].
- X and horizontal speed stay the same on the start cut.
- Start → set downward speed, clear the pending bomb jump and deferred pose choices and
  commands. Preserve the current upward or downward heading and whether she was falling.
  Ordinary movement from the pad waits [Gm-left-start, Gm-right-start, Gm-centre, Gm-pending-lift].
- On the start cut after firing can read the prior distances → open a fresh interval with
  all four directions zero. The body lift contributes no travel [Gm-left-start, Gm-centre].
- checked: oracle (Gm-left-start, Gm-right-start); constructed (Gm-centre, Gm-pending-lift, Gm-pose-history).

### GetawayTravels
- kind: mechanic.
- summary: sideways contact ends the shove, and a floor lets it continue.
- params: none.
- switch: none.
- On each travelling cut after firing can read the prior distances → open a fresh movement
  interval. Publish the accepted horizontal travel and any accepted downward travel in it,
  using §8 even when the shove ends. A direction with no move stays zero
  [Gm-right-floor, Gm-door, Gm-wall, Gm-open-drop].
- Travelling → ordinary movement waits. Discard a pending backward-leap pose and its command.
  Keep the other candidates the ordinary chooser supplies for this turn. The ordinary resolver
  uses the remaining candidates after the shove move, whose floor result supplies no landing
  candidate. Use the recoil pose's horizontal speed rules (in dry Ceres, gain 1.8000 px/frame per frame
  up to 5.0000 px/frame from rest) [Gm-right-floor, Gm-right-cap, Gm-door,
  Gm-wall, Gm-damage-choice].
- For sideways travel → add the updated recoil speed magnitude and retained dash with P.S
  wrapping, including the fraction's carry into the whole part. Divide the unsigned result
  by 2 to the power of the slowdown count, capped at four halvings. Discard any remainder
  smaller than 1/65,536 px/frame. Convert that magnitude to a one-frame displacement,
  negative for the stored left side. Add the signed room carry with P.S wrapping. Limit the
  signed whole part to −15 through 15 px, keeping the fraction. For example, −16.2500 px
  has whole part −17 and fraction .C000, so the limit leaves −14.2500 px
  [Gm-carry-reverses, Gm-left-carry-limit].
- Use the resulting displacement's sign for the move and its published travel, even if the
  carry reverses it. Keep the stored side. Apply §8 room contact using the stored side for
  solid actors and the resulting move for blocks. Report a block stop to the shove only
  when the move agrees with the stored side [Gm-carry-reverses, Gm-carry-opposite-block].
- Travelling, including a sideways stop → report the resolved pose choice. Repeating the
  current recoil pose is a choice and shifts history once. When no choice resolves, keep both
  remembered poses. Restore both poses before continuing the shove. The first ordinary cut
  uses the same recorded-choice rule [Gm-pose-history].
- Sideways stop → keep the stopped X and skip the shove's downward move. Save the
  reduced horizontal speed magnitude from before the side, carry, displacement limit and
  contact. End the shove. Clear the travel side, horizontal and downward speeds, dash,
  falling and vertical heading. Set horizontal acceleration to accelerating
  [Gm-door, Gm-wall, Gm-release-drop].
- On that stop, resolve retained candidates against the stopped state using the ordinary
  pose-fit and command rules. For an ordinary candidate, apply its command after stop cleanup
  if the candidate remains the selected pose after ordinary fit and pose entry. If fit substitutes
  another pose, record that pose and leave the original command unapplied. Record the resulting
  pose once. If no choice resolves, keep recoil and both remembered poses. After
  release, including after a restore, begin the next cut in the resulting pose with those
  effects and history. The saved release speed is available for this first ordinary cut
  only. Use it for `AfterThePush` if the cut begins in recoil. Otherwise run the resolved
  pose's ordinary move. Clear the saved release speed by the end of this cut in either case
  [Gm-release-choice, Gm-release-falling-no-command, Gm-release-falling-repeat,
  Gm-release-no-choice].
- After a sideways stop, a selected upright Falling pose leaves the cleared vertical heading
  and speed as they are. The accepted command to end dash sets heading down at zero speed
  when she begins the cut outside upright Falling. The command can still end dash
  when Falling repeats, but the cleared heading and speed stay as they are
  [Gm-release-choice, Gm-release-falling-no-command, Gm-release-falling-repeat].
- On the first ordinary cut with a saved release speed, a neutral upright Falling pose
  with cleared heading and zero speed keeps that heading and makes no downward move in
  open space. Without a saved handoff, the same ground-state start uses its existing
  ordinary ground pull [Gm-release-falling-no-command, Gm-release-falling-repeat].
- Sideways move without a stop → move downward at the shove's downward speed. A floor limits
  Y and keeps the shove and its downward speed. Publish no floor response
  [Gm-right-floor, Gm-open-drop].
- checked: oracle (two traces in the source notes); constructed (Gm-right-floor, Gm-right-cap,
  Gm-door, Gm-wall, Gm-damage-choice, Gm-open-drop,
  Gm-carry-reverses, Gm-left-carry-limit, Gm-carry-opposite-block, Gm-release-choice,
  Gm-release-falling-no-command, Gm-release-falling-repeat, Gm-release-no-choice).

The witnessed travel is dry, with no concurrent bomb jump, damage hit or active clock. The
collision body and speed content come from the existing pose and room inputs.

## Source references

- [src/movement/chart.rs](../../../crates/clean/player/src/movement/chart.rs)
  - `PadChart` (`Moment::ordinary_proposal`)

- [src/movement/change.rs](../../../crates/clean/player/src/movement/change.rs)
  - `WallJump` (`Samus::take_pose`)
- [src/movement/collide.rs](../../../crates/clean/player/src/movement/collide.rs)
  - `TravelledDistances` (`Axis::signed_travel`, `Moved::accepted`)
- [src/movement/created.rs](../../../crates/clean/player/src/movement/created.rs)
  - `NewlyCreated` (module, `NewSamus`, `SIDE_BEFORE_ANY_HIT`, `Samus::appears`, `standing_still`)
  - `TheIntroStandsSamusLeft` (module, `Samus::stand_facing_left`)
- [src/movement.rs](../../../crates/clean/player/src/movement.rs)
  - `GetawayArms`
  - `GetawayStarts`
  - `GetawayTravels`
  - `Jumping`
  - `NewlyCreated`
  - `SamusMotionAsksSpans`
  - `TheIntroStandsSamusLeft`
  - `TheRoomRefuses`
  - `TransitionFiringAim`
  - `TravelledDistances`
  - `WallJump`
- [src/movement/pending.rs](../../../crates/clean/player/src/movement/pending.rs)
  - `PadChart` (`PendingProposal`, `PendingProposal::proposal`)
- [src/movement/refused.rs](../../../crates/clean/player/src/movement/refused.rs)
  - `TheRoomRefuses` (module, `Question`, `Refused`)
- [src/movement/rules.rs](../../../crates/clean/player/src/movement/rules.rs)
  - `Landing` (`Bounces`)
- [src/movement/samus.rs](../../../crates/clean/player/src/movement/samus.rs)
  - `AcceptedFloorResponse` (`Outcome::floor_response`)
  - `AimingAndShooting`, `AnimationEnds`, `WallJump` (`Outcome::appearance_moves`)
  - `PadChart` (`Samus::hold_ordinary_proposal`, `Samus::pending_proposal`)
  - `RingPush` (`Samus::apply_ring_push`)
  - `TouchdownRequests` (`Outcome::touchdown_graphics`, `Outcome::touchdown_requests`)
  - `TransitionFiringAim` (`Outcome::pending_aim`)
  - `TravelledDistances` (`Outcome::travelled`)
- [src/movement/situation.rs](../../../crates/clean/player/src/movement/situation.rs)
  - `PadChart` (`FALLING::Situation::Row`, `FALLING_LET_GO`)
- [src/movement/step.rs](../../../crates/clean/player/src/movement/step.rs)
  - `GetawayTravels`, `TransitionFiringAim` (`Samus::react`)
- [src/movement/tick.rs](../../../crates/clean/player/src/movement/tick.rs)
  - `TouchdownRequests` (`MovementFrame::cinematic`,
    `MovementFrame::sprite_before_movement`)
- [src/movement/touchdown.rs](../../../crates/clean/player/src/movement/touchdown.rs)
  - `AcceptedFloorResponse` (`FloorResponse`, `FloorResponseKind`)
  - `TouchdownRequests` (`HARD_SPEED`, `LANDING_ALLOWANCE`, `LIBRARY_3`, module, `opportunities`,
    `request`)
- [src/movement/travel.rs](../../../crates/clean/player/src/movement/travel.rs)
  - `TravelledDistances` (`Direction`, `DirectionalTravels`, module, `TravelDistance`,
    `TravelDistance::ZERO`, `TravelKind`, `TravelledDistances`, `TravelledDistances::default`,
    `TravelledDistances::fresh`, `TravelledDistances::record`, `TravelledDistances::refresh`)
- [src/pose.rs](../../../crates/clean/player/src/pose.rs)
  - `TransitionFiringAim` (`FiringDirection`)
- [tests/samus_movement_ordinary.rs](../../../crates/clean/player/tests/samus_movement_ordinary.rs)
  - `Jumping` (`a_passage_then_an_active_frame_keep_one_history`,
    `an_active_frame_after_a_passage_counts_against_the_last_draw`)
- [tests/samus_movement_spans.rs](../../../crates/clean/player/tests/samus_movement_spans.rs)
  - `SamusMotionAsksSpans`
- [tests/samus_movement_state.rs](../../../crates/clean/player/tests/samus_movement_state.rs)
  - `Dashing` (`complete_state_round_trip_and_retention`)
  - `Jumping` (`complete_state_round_trip_and_retention`)
  - `PushTime` (`knockback_round_trips_within_its_range`)
  - `TravelledDistances` (`complete_state_round_trip_and_retention`, `default_is_exactly_fresh`)
- [tests/samus_movement_vectors.rs](../../../crates/clean/player/tests/samus_movement_vectors.rs)
  - `AfterThePush` (`getaway_release_keeps_the_reduced_speed_through_limit_and_respects_seating`)
  - `AnimationEnds` (`animation_handover_bypasses_fit_at_every_supplied_target_height`)
  - `GetawayTravels` (`getaway_release_drops_the_command_when_fit_substitutes_a_pose`,
    `getaway_release_keeps_the_reduced_speed_through_limit_and_respects_seating`,
    `getaway_retains_non_leap_candidates_and_their_commands`)
  - `Jumping` (`every_jump_history`)
  - `MovesAsShePosed` (`position_after_moves_is_compared_apart_from_the_step`)
  - `NewlyCreated` (`every_creation`)
  - `PadChart` (`lowering_needs_down_pressed_not_merely_held`)
  - `ShrinkingLowersSamus` (`lowering_needs_down_pressed_not_merely_held`)
  - `SlopesCarry` (`the_first_enemy_in_order_decides`)
  - `SolidEnemies` (`the_first_enemy_in_order_decides`)
  - `TheIntroStandsSamusLeft` (`every_stand`)
  - `TransitionFiringAim` (`every_firing_direction_is_published_and_checkpointed_unchanged`)
  - `WallJump` (`recorded_choice_tells_a_same_pose_choice_from_none`)
- [clean/types/src/lib.rs](../../../crates/clean/types/src/lib.rs)
  - `AcceptedFloorResponse` (`VerticalSpeed`)
  - `SamusMotionAsksSpans` (`GridCell`, `GridCell::holding`, `Span`, `Span::one`, `SpanLength`,
    `SpanLength::across`, `SpanWay`, `World::span_cell`)
  - `OtherBlockKinds` (`World::lets_through`)
  - `PushTime` (`PushFrames`, `PushFrames::less_one`)
  - `SlopesSlowTheWalk` (`SlopeFactor`)
  - `SolidEnemies` (`World::solid_enemies`)
  - `TheRoomRefuses` (`World::Reason`)
  - `TouchdownRequests` (`QueueAllowance`, `SoundIdentity`, `SoundRequest`)
