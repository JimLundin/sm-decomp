# How Samus looks: behaviour spec

Mechanisms: render::palette, render::budget, types::supplies,
  types::whole_energy, types::suit, types::program

What the player sees of Samus's animation from one frame to the next: which step of her pose's
clip shows and for how long, how a clip loops, branches and ends, where the clip of the pose she
takes starts, what her moves do to it (a shot from standing, readying a wall jump, a fast fall, a
straight jump's rise), and her run: its pace while she dashes and the speed booster's stages up
to boosting. Written behaviour first, from the oracle's records over time. Vectors:
[`scenarios/vectors/samus-appearance.toml`](../../scenarios/vectors/samus-appearance.toml).

## Header

**Scope.** Area crate `player`, module `player::appearance`.
Her animation's timing, its sound opportunities (§9), when her cannon may follow
the selected item (§10), the ordinary dry palette opportunity (§11), her hurt colours and the
push's poses (§12), her standing picture during the elevator hold and fade (§13), and her
body's protection flicker during ordinary play in Ceres (§14), her wall-jump dust in
the return shaft (§15), her ordinary body picture (§16), the push time her drawing reads and her
body drawn twice in a passage (§17), her clip at a forced recoil and at the elevator's reach
(§18), the dash her clip reads (§19), what a touchdown and a new pose bring the dust (§20), and
her clip when the intro stands her facing left (§21).
Her sprite and colours belong to the same domain because the player sees one figure.
The animation contract covers the step her clip shows, the time left on it, the end of
a clip (which [samus-movement](samus-movement.md) reads as `AnimationEnds`), whether her spin has
turned far enough to kick off a wall (samus-movement's input "spin turned far"), and the boost: her
run's stages up to boosting, which the shinespark, the echoes, her glow, the blocks that only a
boost breaks, and the enemies she touches read. Cannon readiness is a separate visible delay;
it does not choose a weapon, fire a shot or animate how her gun changes shape.

**What it reads** (§1.3, each from the domain that owns it, each once a frame): her pose at the
frame's start and at its end, and what her moves did this frame (samus-movement); her clips and
the run's paces (the importer, §1.4); her current energy ([health](samus-health.md)) and the
items switched on (progress); the pad's run and shoot buttons; the two slowdowns and whether she is
submerged (the liquids); how many sounds are waiting (the sound domain); whether a cinematic or
a boss is active; her charge (weapons).

**Clip playback and exchanges.** The clip family follows
[TheScriptsRun](world-blocks.md#thescriptsrun). Appearance takes
`player::appearance::Figure` and `player::appearance::MoveEvent` from Movement. The read-ahead
gives Movement `player::pose::ClipEnd` when an end is due and `player::appearance::SpinTurn` for
the turn. `player::PlayerReport` carries the ordered `player::appearance::SoundOffer`
values from §9. Sound transport owns queue admission. Body drawing and tile selection read the same
`player::appearance::MountedFrame` for a `player::appearance::BodyLook` (§16, §22).
Video takes `game::state::video::SamusTileUploads` for the chosen frame.

**Palette neighbours.** Movement supplies her pose as the frame ends (§1.3). Equipment,
room effects, Environment, Grapple and the charge and effect owners supply current facts
(§11). Appearance owns the ordinary visor and charge-glow reset. Room palette objects
supply their own palette changes, and video owns delivery of the current palette.

**Equipment.** [EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin)
supplies `player::equipment::Spin` for the wall-jump
branch, spin start and hurt spin restart. This round replaces Appearance's local `Suit` and
`Spin` types and adds `player::appearance::PaletteObservations::completed_suit`. That field
and `player::appearance::PulseObservations::suit` each take a separate
`player::appearance::Reading<types::suit::Suit>` (§11.2 and §12).

**What it leaves to others**: which pose follows a clip's end (samus-movement, `AnimationEnds`);
delivery of her picture and tiles (video); which slots her pieces take in the frame's sprite
table and which are lost when it is full (the sprite budget); where her body falls among the
room's other sprites (each scene's picture order); her gun's own picture, her echoes, splashes and
other dust (remaining part 2, §7); the poses other domains drive (§7); whether a
sound it asks for is heard (the sound domain).

**Replaces.** For clips (§22), the separate clip list and its countdown and walk in
`player::appearance` (`clip.rs`, `state.rs`, `play.rs`). The appearance importer supplies the
program content. Game carries the saved progress with the rest of Appearance State and delivers
the body picture and tile material.

For the energy her drawing keeps (§1.6, §12): game's supply of her energy before the
frame as the frame's current energy (`previous_energy: inputs.energy` in
`crates/game/src/production/played/samus.rs`), and her fixed initial State for a newly created
Samus (`Appearance::initialized` in `fresh`, `crates/game/src/production/played/start.rs`,
called from `created` in played/intro_rooms.rs), which becomes her State made from her energy as
she is initialized. For her standing placement in the intro (§21): the clip progress in game's
`Actor::stand_left` in played/intro_rooms.rs, which restarts her standing clip when the placed
pose differs from the carry's prior pose; its pose history stays samus-intro-turns'.

**Notation.** A clip's steps are numbered from 0. "The clip moves on" means it goes to the step
after the one it is on. A hold is a number of frames.

---

## 1. What the player can tell about her animation

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| her step | her clip position, 0 to 255 (§1.5) | the picture she shows (§16) | `ClipPlays`, `StartingClip`, `ClipEnds`, `SpinTurnedFar`, `FastFall`, `RisingHold`, `FootContact`; output (her sprite) |
| the time left | 0 to 255 frames at that position (§1.5) | when the picture changes | `ClipPlays`, `ClipEnds`, `RisingHold`, `StartingClip`, `FootContact` |
| the boost stage | 0 to 4; 4 is boosting | her run's pace, and once boosting her glow and echoes | `RunPace`, `BoostStages`; output (the shinespark, the echoes, her glow, the blocks a boost breaks, her contact with enemies) |
| the laps left | 0 to the most laps a stage lasts (2 in the game): the laps of her run the stage still lasts, the lap she is running included, so at 1 that lap is the stage's last | when the pace next quickens | `BoostStages` |

Her step and time left are the observations of the saved shared clip progress (§22).
Appearance carries that progress with the boost stage and laps left, the cannon delay (§10),
the three colour-sequence quantities (§11.1), her kept action (§9.1), the hurt count and energy
her drawing keeps (§12), and her wall-jump puff (§15). A caller can set and read each quantity at
any value the spec allows. The caller carries and restores Appearance State as the frame left
it. The end, whether her spin has turned far, the start of a newly taken pose, the slowdowns and
what her moves did are each worked out within the frame. §1.6 gives her starting values.
Vectors describe the observed values as `before` and `after`.

### 1.1 Outputs

| Output | Type | Read by |
| --- | --- | --- |
| end | the end her clip reaches this frame (`ClipEnds`): none, an end, or an end unless a jump; known from the frame's start, before samus-movement picks her pose (§6) | samus-movement (`AnimationEnds`, where an end unless a jump gives way when its pad chart's pose that frame is a take-off aimed forward or a spin) |
| turned far | `bool`: whether her spin has turned far enough to kick off a wall (`SpinTurnedFar`); known from the frame's start, before samus-movement's step (§6) | samus-movement (`WallJump`), that frame |
| her step and the boost stage | as §1 | part 2 (her sprite, her glow), the shinespark, the echoes, the blocks, the enemies |
| the frame's sounds | one list of the sounds of §9.1 in the order of §9.2, including the palette opportunity's offers | the sound domain |
| graphical contact | the stride's contact opportunity (`FootContact`) | part 2 (splashes and dust), that frame |
| cannon may follow | readiness as the frame's item controls leave it (§10) | the picture of her gun, that frame |
| her colour sequences | the visor delay, visor position and charge-glow position as the frame's palette opportunity leaves them (§11) | drawing and palette upload, that frame |

The end and turned far are the **read-ahead**: one query of her State before the frame, not a
part of the frame. It reads the State as the frame starts and the clip of her pose then, and
nothing else; it changes nothing, and a frame with her movement gives the same answer. A caller
asks it before the frame, as samus-movement does before its step, because the frame needs her
pose at its end, which that step picks. The frame itself then tells only what it alone can: the
State it leaves and the other outputs above, each as the whole frame leaves it.

### 1.2 Her pose

Her pose comes from samus-movement (§2 there: body, action, facing, aim, gun, legs) with the sprite
`HowSheIsDrawn` chooses for it (plain, the screw attack's, the space jump's, the other suit's):
each pose and sprite has its own clip. She takes another pose when either part differs.

### 1.3 What a frame brings (Inputs)

Each fact of the frame is one input, read by every rule that needs it. Her pose is two inputs,
as the frame starts and as it ends, because samus-movement picks the pose she takes part-way
through the frame: her stride and the preparation of her work come before the pick, the clip of
the first pose plays out before the clip of the second starts (§6), and the spin start compares
the two (§9.2). On a frame she doesn't move, her pose after is her pose.

| Input | Type | Read by |
| --- | --- | --- |
| her pose | §1.2, as the frame starts: the pose whose clip the State is on | every entry of §2 to §5; `FootContact` (her action and her clip's contact steps), `SpinStarts` (the pose she is selected from), `SpinEnds` (the action her preparation keeps) |
| her pose after | §1.2: the pose she ends the frame in (samus-movement's choice) | `StartingClip`; `SpinStarts` (the pose selected); `SpinEnds` and `AtTheDoor` (her action); `OrdinaryDryColours` (her body and action) |
| her clips | content, by pose (§1.4) | every entry of §2 to §5, `FootContact` |
| the run's paces | content (§1.4) | `RunPace`, `BoostStages` |
| energy | `types::WholeEnergy` in whole energy units, with both reads in [Health's frame order](samus-health.md#order-that-matters) | `Breathing` at animation, after a hit and before periodic loss. `HurtColours` at normal drawing, after periodic loss (§12) |
| items switched on | `types::Set<types::Item>` from `session::progress::Inventory::items_switched_on`. `SpeedBooster` and `ScrewAttack` are read where the rules name those items. | `RunPace`, `BoostStages`, `OrdinaryDryColours`, `EquippedSuitAndSpin` |
| her equipped spin | `player::equipment::Spin` from [EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin) | `WallJumpBranch`, `SpinStarts`, `HurtColours` restart |
| submerged | `Submersion`: she is under a liquid's surface, the liquid slows her, and she lacks the gravity suit (the liquids) | `WallJumpBranch`, `SpinStarts` |
| the step slowdown | frames, 0 to 3: added to the hold of each step her clip moves on to: 3 in water, whatever her suit; 2 in acid, whatever her suit; 2 in lava without the gravity suit, 0 with it; 0 out of a liquid (the liquids) | `ClipPlays`, `ClipControls`, `Breathing`, `WallJumpBranch`, `HandOverSlowdown`, `RunPace`, `BoostStages` |
| the start slowdown | frames, 0 to 3: added to the hold of the step the clip of the pose she takes starts on: 3 with the feet of that pose under water, 2 under lava or acid; 0 with the gravity suit, out of a liquid, or where the liquid doesn't slow her (the liquids) | `StartingClip`, `HandOverSlowdown`, `RecoilRestart`, `ElevatorReachStance` |
| run held | `ButtonHold`, the pad's run button this frame | `RunPace`, `BoostStages` |
| handed over | `bool`: samus-movement took the pose her clip's end handed over this frame (samus-movement's `handed over`, its §1.4) | `HandOverSlowdown` |
| the dash | one of the six below: her dash this frame, as samus-movement's `dashing after her moves`, `dash began` and `dash lost` (its §1.4) together give it | `RunPace`, `BoostStages` |
| standing restarts | `bool`: samus-movement's "the standing animation restarts" (`AimingAndShooting`) | `StandingRestart` |
| wall jump readied | `bool`: samus-movement's near-wall test readied a wall jump (`WallJump`) | `WallJumpReady` |
| her vertical speed | signed `P.S`, pixels a frame, downward positive: samus-movement's `vertical speed after her moves` (its §1.4), as her moves leave her, before what they met acts and before the pose change. An input of its own, apart from heading down: she can rise fast in a fall's pose, and the moonfall and a rise a ceiling stops are not heading down whatever the speed | `FastFall` |
| heading down | `DrawVerticalHeading`: samus-movement's `heading down` (its §1.4), as her moves leave her, before what they met acts and before the pose change: she falls, a fall at 0 included, and not in the moonfall (samus-movement's `Moonfall`: the spin she enters as a turn ends, which drops with no rise); a rise a ceiling stops this frame is not heading down | `RisingHold` |
| sounds waiting | `sound::SoundsWaiting`, 0 to 15 cues. [RoomSoundWork](shot-audio-order.md#roomsoundwork) gives the waiting count at the booster cue's offer. A scoped reader can supply that same count. | `BoostingLap` |
| cinematic active | `bool` (the cinematic owner) | `FootContact`, `SpinStarts` |
| boss active | `bool` (the boss owner) | `FootContact` |
| special colours active | `bool`: special colour time remains (appearance's colour owner, part 2); not §11.2's special colouring | `FootContact` |
| shoot held | `ButtonHold`, the pad's shoot button this frame | `AtTheDoor` |
| charge | frames, 0 to 32767: how long her shot has charged (weapons) | `AtTheDoor` |

**The slowdowns and submerged** are three facts of the liquids, none following from another.
The step slowdown applies to each step's time as the clip moves on (§2, §5); the start slowdown
to the step the clip of a pose she takes starts on (`StartingClip`). The gravity suit zeroes the
start slowdown in every liquid, and the step slowdown only in lava. Submerged reads neither.

**The dash.** Its beginning and its loss are one lifecycle, and a frame carries one of these
values. The clip moves on at §6's step 3, and a dash is lost at its step 5.

| The dash | Dashing as the clip moves on | Then |
| --- | --- | --- |
| off | no | nothing |
| on | yes | nothing |
| began | yes: it began this frame, before the clip moves on (§6, 1) | nothing |
| lost | yes | lost by the frame's end |
| began and lost | yes: it began this frame, before the clip moves on | lost by the frame's end |
| stopped | no: her moves stopped it before the clip moves on (a wall halts her, say) | lost by the frame's end |

Began and lost can fall in one frame: running with no dash, run held and her direction let go,
her moves begin a dash and she loses it as she slows down in the same pose, so the clip moves on
at the pace [C-dash-began-and-lost]. A dash that begins and stops before the clip moves on is
stopped.

Which parts the frame has is an input too. A frame may have any of them, each at most once:

| Part | When | Read by |
| --- | --- | --- |
| her initialization | first in its frame: it sets her whole appearance State to §1.6's, whatever State the frame starts with. The game's frame of her initialization has none of her other parts | every quantity of the State (§1.6), `CannonReadinessReset`, `HurtColours` (the energy her drawing keeps) |
| her movement | samus-movement's step, with the animation update on its results; her stride is part of it. A frozen frame, at a passage's door or while paused, has none | every entry of §2 to §5, `FootContact`, `SpinStarts`, `HurtColours` (a push's start) |
| the preparation of her work | before her movement (§9.2). A frame whose work is locked is still prepared; a paused frame, or a passage's frame that bypasses her work, is not | `SpinEnds` |
| her item controls | §10 | `CannonItemDelay` |
| the palette opportunity, with its observations (§11.2) | after her movement and the suit's selection. The game gives it only on a frame with her normal drawing, but a passage's frame, or one of the elevator's ride, has normal drawing alone | `OrdinaryDryColours`, `HurtColours` (the pulse) |
| her first entry into a passage | before the passage holds its sounds | `AtTheDoor` |
| normal drawing | the frame's last, after Health | `SpinEnds`, `HurtColours` (a fall's judgement and the energy her drawing keeps) |

### 1.4 Her clips and the run's paces

Clips and paces are content: the importer supplies them in this format, and the vectors use
invented ones in the same format. A clip is a shared program (§22). A shown step has a hold of
1 frame or more. Every other step is a control, which the clip passes through in the frame it
reaches it, unless it says it rests there.

Cells: show, rest, again, breathe, end, end unless a jump, branch

| Step | Written | What it does when the clip reaches it |
| --- | --- | --- |
| show | `n` | shows its picture for its hold, `n` frames (`ClipPlays`) |
| rest | `rest` | she rests on it for one frame with no time left (`ClipControls`) |
| again | `again s` | the clip goes on from step `s`, a shown step (`ClipControls`) |
| breathe | `breathe` | back to step 0 while her energy is high, else on to the next step (`Breathing`) |
| end | `end` | the clip ends (`ClipEnds`) |
| end unless a jump | `end-unless-jump` | the clip ends, unless the pad asks for a jump (`ClipEnds`) |
| branch | `branch x y z` | goes on from step `x` (the spin), `y` (the space jump) or `z` (the screw attack) (`WallJumpBranch`) |

A clip may also mark one step each as its **kick step** (`kick`, a spin's: `WallJumpReady`,
`SpinTurnedFar`), its **fast fall step** (`fast_fall`: `FastFall`) and its **rising step**
(`rising`: `RisingHold`).

The run's paces: the **plain pace**, a hold for every shown step of her running clips, and five
**boosted paces**, one per boost stage 0 to 4, each a hold for the same steps. A pace's holds go
by step number: its hold `n` is for step `n`, which her running clips number alike.

### 1.5 The inputs' domain

The spec defines her animation on these inputs; outside them the game's behaviour is outside
this spec (stated simplifications, docs/behaviours/samus-appearance.gaps.md):

- A clip has 2 to 256 steps numbered from 0 in order. Her selected position is 0 to 255,
  the range of her existing saved appearance position. At 255 there is no next position.
  She can keep a position from a longer clip when she takes a new figure (§3, §22)
  [C-program-position-limit, C-program-look-missing-kept].
- A clip supplies a shown step with its hold at position 0. A figure that can start on step 1
  under `StartingClip` supplies a shown step and its hold there too
  [C-start, C-spin-from-spin, C-stand-up-from-up].
- An `again` or a `branch` goes to a shown step. A `rest` or `breathe` has a following shown
  step, and a `breathe` can also go to step 0. A clip's last step is a control
  [C-again, C-branch-screw, C-after-rest, C-breathe-on, C-breathe-loop].
- A kick mark names a shown step or an `again` at an existing position with a predecessor.
  The fast fall, rising and stride contact marks name shown steps
  [C-ready, C-ready-walljump, C-fast-fall, C-rising, C-contact].
- **Whether her clip ends depends only on the frame's start.** No clip with an `end` or an
  `end-unless-jump` has a kick, fast fall or rising step, or belongs to her run, to her standing
  unaimed (the standing restart's), or to a "kept" row of `StartingClip`. So
  the end follows from her step, the time left and her clip alone, and no move of the
  frame changes it (§6).
- When her clip ends (`ClipEnds`) she takes another pose that frame, and when a turn's or a
  landing's end gives way, she takes the jump the pad asked for.
- A content hold is 1 to 127 frames (the game's are at most 80). A handed-over start can put
  133 frames in the carried time left after adding both slowdowns. The time left admits 0 to
  255 frames. The restart's, the fast fall's and the rising frames (§4) are 1 to 126
  [C-program-long-start].
- Five sounds waiting when she starts boosting (`BoostingLap`) uses a retained first
  hold and lap count. The [gap notes](samus-appearance.gaps.md) describe the stock difference.
- The laps left are 1 to the stage's laps with the speed booster, 0 without it or before her
  first dash since initialization (§1.6), when no rule reads them; each stage lasts 1 lap or
  more.
- Within the poses this domain plays (§7, which leaves the x-ray scope to another domain),
  nothing changes her pose between the frame's start and the preparation of her work: her
  preparation keeps the action of her pose as the frame starts (`SpinEnds`).
- She is handed over a pose only on a frame whose end (`ClipEnds`) is an end, or an end unless
  a jump that doesn't give way.

### 1.6 Her appearance at initialization

When Samus is initialized (her creation in the intro, her arrival at Ceres or Zebes, or a demo's
loading), her appearance State is the same whatever came before, but for the energy her drawing
keeps, which is her energy as she is initialized. Her initialization is a part of a frame of its
own (§1.3), not a part of her item controls: it sets every quantity of her appearance State to the
table below, whatever State the frame starts with [C-initialize, C-cannon-initialize]. The game
runs it while it loads, on a frame with none of her other parts; a frame given other parts too
plays them on from this State. So a caller either starts from this State or plays a frame with
her initialization from any State, alike:

| Quantity | At initialization |
| --- | --- |
| her step and the time left | 0 and 0 |
| the boost stage and the laps left | 0 and 0, whatever her items: a dash's beginning sets the laps (`BoostStages`) |
| the cannon delay | 2 (`CannonReadinessReset`) |
| the visor delay and visor sequence position | 1 eligible palette tick and the fourth entry (zero-based 3), the values the ordinary reset sets (`OrdinaryDryColours`) |
| the charge-glow position | the reset position |
| her kept action | `Still`: no spin, so drawing asks for no spin's end until a preparation keeps one (`SpinEnds`) |
| the hurt count | 0: no pulse under way (`HurtColours`) |
| her wall-jump puff | none: no puff carried (`WallJumpDust`) |
| the energy her drawing keeps | her energy as the frame leaves Health, so the frame after sees no fall (`HurtColours`) [R-drawn-intro, R-drawn-ceres, R-drawn-landing, C-drawn-initialize-and-draw] |

Her creation in the intro ([samus-intro-entry](samus-intro-entry.md)) is an initialization like
the others: every quantity takes the table's value, and the energy her drawing keeps takes the
creation's energy [R-drawn-intro]. A caller that makes her State without playing a frame makes
it from her energy as she is initialized.

The pose she takes at the start, and a demo's own setup of her, are other domains' (§7), and
play on from this State. The vector file's `[initialization]` table holds it.

---

## 2. Her clip plays

### ClipPlays
- kind: mechanic.
- summary: each frame the step's time runs down by 1; when it runs out the clip moves on, and
  a shown step shows for its hold.
- params: none.
- switch: none.
- The time left, less 1, above 0 → that is the time left, on the same step [C-count, R-count]
- The time left, less 1, at 0 or below → the clip moves on to `step + 1` [C-next, C-after-rest]
- The clip moving on to a shown step → its hold plus the step slowdown is the time left
  [C-next, C-after-rest, C-slow-show]
- So a hold of `n` shows its step for `n` frames, and a step with no time left (after a rest)
  moves on the next frame: 1 frame left and none move on alike.
- checked: oracle (every recorded frame of play); constructed (C-count, C-next, C-after-rest,
  C-slow-show); recorded (R-count).

### ClipControls
- kind: mechanic.
- summary: an `again` loops the clip back to a step, and a `rest` holds it one frame.
- params: none.
- switch: none.
- The clip moving on to `again s` → it goes on from step `s`, with that step's hold plus the
  step slowdown as the time left [C-again, C-slow-again]
- The clip moving on to a `rest` → she rests on it with no time left, 0 [C-rest]
- So a rest shows its picture for exactly one frame, however slow the liquid, and the clip moves
  on from it the next frame [C-after-rest].
- checked: oracle (500 loops and 6 rests on record); constructed (C-again, C-slow-again, C-rest,
  C-after-rest).

### Breathing
- kind: mechanic.
- summary: standing or crouched still, she breathes in a loop while her energy is high, and goes
  on to breathe hard once it is low.
- params: the threshold, 30 energy.
- switch: parameter, the threshold.
- The clip moving on to `breathe`, her energy at the threshold or more → back to step 0, with
  its hold plus the step slowdown [C-breathe-loop]
- The clip moving on to `breathe`, her energy below the threshold → on to the next step, with its
  hold plus the step slowdown [C-breathe-on, C-breathe-adjusted]
- checked: oracle (31 loops and 2 on to breathe hard, on record); constructed (C-breathe-loop,
  C-breathe-on); adjusted, the threshold at 50 (C-breathe-adjusted).

For a `breathe` step with step 0 held for 7 frames, the following step held for 9
and a slowdown of 2, whole energy 29 advances to that following step for 11 frames.
Whole energy 30 or 31 loops to step 0 for 9 frames.

### ClipEnds
- kind: output.
- summary: a clip that reaches its end reports which end it is, and samus-movement hands over her
  next pose; at a turn's or a landing's end it gives way to a jump its pad chart asks for.
- params: none.
- switch: none.
- The clip moving on to `end` → the end is an end [C-end, C-slow-handover]
- The clip moving on to `end-unless-jump` → the end is an end unless a jump [C-end-unless-jump,
  C-end-gives-way, C-jump-up-from-turn]
- So with time left on the step before an end, the frame reports no end [C-end-later]; the
  frame an end is reported is the frame her next pose shows (`StartingClip`), and whether an end
  unless a jump hands over is samus-movement's, by the jump its pad asks for [C-end-gives-way].
- checked: oracle (350 ends on record: 151 ends, 199 ends unless a jump, of which 9 gave way;
  each is reported from the frame's start); constructed (C-end, C-end-unless-jump,
  C-end-gives-way, C-end-later).

### WallJumpBranch
- kind: mechanic.
- summary: a submerged wall jump spins plainly. Otherwise use `EquippedSuitAndSpin`.
  The branch asks for its spin's sound.
- params: none.
- switch: none.
- The clip moving on to `branch x y z`, submerged → step `x`, asking for `PlainSpin`
  [C-branch-submerged]
- The same branch, not submerged, `Spin::ScrewAttack` → step `z`, asking for `ScrewAttack`
  [C-branch-screw, C-branch-screw-and-space]
- The same branch, not submerged, `Spin::SpaceJump` → step `y`, asking for `SpaceJump`
  [C-branch-space]
- The same branch, not submerged, `Spin::Plain` → step `x`, asking for `PlainSpin` [C-branch-spin]
- The step it goes to → its hold plus the step slowdown is the time left [C-branch-spin,
  C-branch-space]
- checked: oracle (13 wall jumps on record: 9 plain, 4 with the screw attack); constructed
  (C-branch-spin, C-branch-space, C-branch-screw, C-branch-screw-and-space,
  C-branch-submerged).

### HandOverSlowdown
- kind: quirk.
- summary: in a liquid, the first step of a pose a clip's end handed over is slowed by the start
  slowdown and by the step slowdown both.
- params: none.
- switch: none.
- Handed over: she takes the pose her clip's end handed over → the first step's time left is
  longer by the step slowdown too: its hold plus both slowdowns [C-slow-handover,
  C-slow-gravity-handover, C-slow-acid-gravity]
- So another pose that no clip's end brought takes the start slowdown alone, as does the pad's
  jump after an end unless a jump, and out of a liquid both are 0 [C-slow-start,
  C-slow-gravity-start, C-end-gives-way].
- checked: constructed (C-slow-handover, C-slow-gravity-handover, C-slow-acid-gravity,
  C-slow-start, C-slow-gravity-start, C-end-gives-way); no recorded frame of play is in a liquid
  that slows her.

---

## 3. Taking another pose

### StartingClip
- kind: mechanic.
- summary: the clip of the pose she takes starts at its first step, at its second when she
  was already doing what the first step shows, and keeps going when her run or her ball goes on
  in another pose.
- params: the table.
- switch: none.
- She takes another pose, the pair in a row of "kept" below → her step and the time left stay as
  they are [C-kept-run, C-kept-run-advance, C-kept-ball, C-kept-spring]
- She takes another pose, the pair in a row of "step 1" below → its clip from step 1, with its
  hold plus the start slowdown [C-spin-from-spin, C-spin-from-walljump,
  C-stand-up-from-up, C-landing-up-from-up, C-jump-up-from-takeoff, C-crouch-up-from-crouching,
  C-spin-sprite-only]
- She takes another pose, any other pair → its clip from step 0, with its hold plus the start's
  slowdown [C-start, C-not-kept-morph, C-stand-up-from-turn, C-stand-up-from-forward,
  C-jump-up-from-turn, C-crouch-up-from-turn, C-suit-sprite-only,
  C-start-after-count, C-slow-start, C-slow-gravity-start, C-slow-surface]

Cells: kept, step 1

| She takes | From | Starts |
| --- | --- | --- |
| `Running` | `Running` | kept |
| the ball `Still`, `Rolling` or `Falling` | the ball `Still`, `Rolling` or `Falling` | kept |
| the spring ball, any action | the spring ball, any action | kept |
| `Spinning` | `Spinning` or `WallJumping` | step 1: the spin goes on past its first step, the jump from the floor |
| upright `Still` or `Landing`, aimed `Up` | aimed `Up`, any action but `Turning` | step 1: her arm is already up |
| `Jumping` aimed `Up` | `TakingOff` aimed `Up` | step 1 |
| crouched `Still` aimed `Up` | `Crouching` aimed `Up` | step 1 |

- So the ball `Morphing` is not one of the ball's rows, and a turn aimed up doesn't shoot, so it
  doesn't count as aimed up [C-not-kept-morph, C-stand-up-from-turn].
- So, as the time runs down in the clip of her pose at the frame's start (§6), a kept row keeps
  the hold that clip gave as it moved on [C-kept-ball, C-kept-run-advance].
- checked: oracle (1,964 kept, 102 from step 1 and 2,139 from step 0 on record); constructed
  (the vectors above).

---

## 4. What her moves do to it

### StandingRestart
- kind: mechanic.
- summary: holding shoot while she stands unaimed starts her standing clip over.
- params: the restart's frames, 15: the frames step 0 shows after a restart, the restart's own
  frame the first of them; no liquid slows it.
- switch: parameter, the restart's frames.
- Standing restarts → step 0, and the frame ends with the restart's frames left, whatever time
  was left: the time left is the restart's frames plus 1 before the time runs down this frame
  [C-restart, R-restart-a, R-restart-b, C-restart-adjusted]
- checked: oracle (29 restarts on record); constructed (C-restart); recorded (R-restart-a,
  R-restart-b); adjusted, the restart's frames at 24 (C-restart-adjusted).

### WallJumpReady
- kind: mechanic.
- summary: readying a wall jump turns her spin straight to its kick step.
- params: none.
- switch: none.
- A wall jump readied, her clip with a kick step → the step before the kick step, with 1 frame
  left, before the time runs down this frame [C-ready, C-ready-walljump]
- So the clip moves on the same frame and shows the kick step for its hold, or, in a clip
  whose kick step is an `again`, goes where that leads [C-ready, C-ready-walljump].
- checked: oracle (39 readied on record); constructed (C-ready, C-ready-walljump).

### SpinTurnedFar
- kind: output.
- summary: her spin has turned far enough to kick off a wall once it is on its kick step or past
  it, known as the frame starts.
- params: none.
- switch: none.
- The clip of her pose at the frame's start with a kick step, her step at it or past it →
  turned far [C-far, C-far-at-kick, C-far-leaving, C-far-later-branch]
- Her clip with a kick step, her step before it → not turned far [C-not-far, C-ready]
- Her clip with no kick step → not turned far [C-far-no-kick, C-far-taken-clip]
- So it reads only the State and her pose's clip as the frame starts, as the end does (§6): the
  frame's moves and the pose she takes change it from the next frame on. A readied wall jump
  shows as turned far the frame after, as does a clip she takes on its kick step, and the pose
  she takes doesn't undo it that frame [C-ready, C-far-at-kick, C-far-taken-clip, C-far-leaving].
- So "past it" goes by step number: in a clip that branches, the steps of a branch numbered after
  the kick step are past it [C-far-later-branch].
- checked: oracle (every frame of a spin on record, through samus-movement, which reads it when she wall jumps);
  constructed (C-far, C-far-at-kick, C-not-far, C-far-no-kick, C-ready, C-far-taken-clip,
  C-far-leaving, C-far-later-branch).

### FastFall
- kind: mechanic.
- summary: moving fast in a fall's pose, her fall jumps to its fast fall picture, whichever way
  she moves.
- params: the speed, 5 pixels a frame; the fast fall's frames, 7: the frames the fast fall step
  shows, the frame she reaches it the first of them; no liquid slows it.
- switch: parameter, the speed and the fast fall's frames.
- Her clip with a fast fall step, her step on any step before it, whatever the time left, her
  vertical speed at the speed or more either way (its size, rising or falling) → the fast fall
  step, and the frame ends with the fast fall's frames left: the time left is those frames plus 1
  before the time runs down this frame [C-fast-fall, C-fast-fall-early, C-fast-fall-liquid,
  C-fast-fall-rising, C-fast-fall-adjusted]
- So short of the speed either way, or on the fast fall step or past it, the clip plays as it
  would [C-fast-fall-slow, C-fast-fall-rising-slow, C-fast-fall-on, C-fast-fall-past].
- So a fall's pose rising at the speed or more (an unmorph's end that carries such a rise into
  the crouch, then a walk off a ledge) shows the fast fall picture too [C-fast-fall-rising]; no
  record rises so fast in a fall's pose (the fastest is 2.4000).
- checked: oracle (4 on record); constructed (C-fast-fall, C-fast-fall-early, C-fast-fall-liquid,
  C-fast-fall-slow, C-fast-fall-rising, C-fast-fall-rising-slow, C-fast-fall-on,
  C-fast-fall-past); adjusted, the speed at 3 pixels a frame and the fast fall's frames at 11
  (C-fast-fall-adjusted).

### RisingHold
- kind: mechanic.
- summary: a straight jump holds its rising picture for as long as she rises.
- params: the rising frames, 3: the frames the rising step shows again each time she still
  rises on its last frame, that frame the first of them; no liquid slows it.
- switch: parameter, the rising frames.
- Her clip with a rising step, on it with 1 frame left, not heading down → the frame ends on it
  with the rising frames left: the time left is those frames plus 1 before the time runs down
  this frame [C-rising, C-rising-adjusted]
- So with more time left on it, it counts down as usual [C-rising-early].
- So she stays on the rising step the rising frames at a time until she heads down, then the
  clip goes on [C-rising-down].
- checked: oracle (20 on record); constructed (C-rising, C-rising-early, C-rising-down);
  adjusted, the rising frames at 6 (C-rising-adjusted).

---

## 5. Her run

### RunPace
- kind: mechanic.
- summary: running while dashing, her stride takes the run's pace, plain without the speed
  booster and quickening with its stages; with run held each lap of her run starts over on the
  pace.
- params: none (the paces are content, §1.4).
- switch: none.
- "Dashing" here is the dash as the clip moves on (§1.3): on, began, lost, or began and lost.
- Running and dashing, the clip moving on to a shown step → its hold is the pace's for that
  step, plus the step slowdown: the plain pace without the speed booster, the boosted pace of
  her stage with it [C-pace-plain, C-pace-boost, C-dash-lost-moving-on, C-dash-began-and-lost]
- So dashing in any other action, a jump or a fall, her clip's own holds show, as they do when
  her dash is off or stopped [C-dash-jump, C-not-dashing, C-dash-stopped].
- A lap is her running clip from step 0 to the first control the clip moves on to. Any control
  ends it: a rest, an `again` to any step, a `breathe`, an end or a branch [C-lap-at-rest,
  C-lap-again-mid, C-lap-count-rest].
- Running and dashing, run held, without the speed booster, at a lap's end → the lap starts
  over: step 0, with the plain pace's first hold plus the step slowdown [C-lap-plain,
  C-lap-again-mid, C-lap-at-rest]
- So dashing with run let go, a lap ends as the clip says, on the clip's own hold
  [C-lap-not-held].
- checked: oracle (760 plain and 715 boosted holds, 58 laps on record); constructed (C-pace-plain,
  C-pace-boost, C-lap-plain, C-lap-not-held, C-not-dashing, C-dash-jump, C-dash-stopped,
  C-dash-began-and-lost).

### BoostStages
- kind: mechanic.
- summary: with the speed booster, every lap run with run held counts towards the next stage;
  four stages on she is boosting, and laps go on at the boosting pace.
- params: the laps each stage lasts, 1 at stages 0 to 3 and 2 at stage 4; an adjusted game may
  give each stage 1 lap or more.
- switch: parameter, the laps per stage.
- A dash began (began, or began and lost) → stage 0, with stage 0's laps left with the speed
  booster, 0 without it, before the clip moves on [C-began-booster, C-began-plain, R-began,
  C-laps-adjusted-began, C-dash-began-and-lost]
- Running and dashing, run held, with the speed booster, at a lap's end (`RunPace`), the laps
  left less 1 above 0 → that is the laps left, and the control does as the clip says
  (`CountedLapHold`) [C-lap-count, C-lap-count-rest]
- So with run let go the laps left stay as they are, no stage goes up, and the control does as
  the clip says [C-lap-not-held-booster, C-stage-not-held].
- The same, the laps left less 1 at 0, the stage below 4 → the stage goes up by 1, the laps left
  are the new stage's, and the lap starts over: step 0, with the new stage's pace's first hold
  plus the step slowdown [C-stage-up, C-laps-adjusted-up]
- The same at stage 4 → the laps left are stage 4's, and the lap starts over: step 0, with the
  boosting pace's first hold plus the step slowdown [C-boosting-lap, C-laps-adjusted-boosting]
- The stage going up to 4 → asks for `Boosting` [C-boost-quirk-0]
- A dash lost (lost, began and lost, or stopped) → stage 0, with 0 laps left, as the frame ends
  [C-lost, C-dash-lost-moving-on, C-dash-began-and-lost, C-dash-stopped, R-lost-a, R-lost-b]
- checked: oracle (96 began, 50 stages up, 16 laps counted, 109 lost on record); constructed
  (C-began-booster, C-began-plain, C-lap-count, C-lap-count-rest, C-lap-not-held-booster,
  C-stage-not-held, C-stage-up, C-boosting-lap, C-lost, C-dash-began-and-lost, C-dash-stopped);
  adjusted, the laps per stage at 3, 2, 4, 1 and 3 (C-laps-adjusted-began, C-laps-adjusted-up,
  C-laps-adjusted-boosting); recorded (R-began, R-lost-a, R-lost-b).

### CountedLapHold
- kind: quirk.
- summary: a boosted lap that only counts down her laps goes on at the clip's own hold, not the
  pace's, until the next shown step.
- params: none.
- switch: none.
- A lap's end that only counts (`BoostStages`: laps left less 1 above 0) → the control does as
  the clip says, and the step it leads to takes the clip's own hold plus the step slowdown, not
  the boosted pace's [C-lap-count]; a rest leaves no time left, as it does anywhere
  [C-lap-count-rest]
- So the pace's hold returns with the next shown step the clip moves on to (`RunPace`), and a
  lap's end that raises the stage, or that restarts a lap at stage 4 or without the speed
  booster, starts over on the pace instead.
- checked: oracle (16 laps counted on record, each on the clip's own hold); constructed
  (C-lap-count, C-lap-count-rest).

### BoostingLap
- kind: quirk.
- summary: the lap on which she starts boosting starts on the first hold of the stage numbered by
  the sounds waiting, usually the slowest, and lasts that stage's laps; the rest of the lap runs
  at the boosting pace.
- params: none.
- switch: none.
- The stage going up to 4, `w` sounds waiting, `w` at most 4 → the lap's first hold is stage
  `w`'s pace's, and the laps left are stage `w`'s [C-boost-quirk-0, C-boost-quirk-2,
  C-boost-quirk-4]
- The same, 6 or more waiting → stage 3's [C-boost-quirk-6]
- With 5 waiting → use the retained stage 3 pace and lap count. Queue admission
  still gives the cue its usual allowance [C-boost-quirk-5,
  C-boost-five in Sound's vectors].
  The stock difference is in the [gap notes](samus-appearance.gaps.md).
- So with no sound waiting, as on record, the first boosting lap starts on stage 0's first hold
  with stage 0's 1 lap; its other steps show the boosting pace, since her stage is 4
  (`RunPace`), and its lap end starts the next at the boosting pace [C-boosting-first-lap].
- checked: oracle (5 on record, each with 0 waiting); constructed (C-boost-quirk-0,
  C-boost-quirk-2, C-boost-quirk-4, C-boost-quirk-5, C-boost-quirk-6, C-boosting-first-lap).

---

## 6. Order that matters

A frame has two halves, because samus-movement reads the end before it picks her pose, and this
domain reads the pose it picks:

- **First, before samus-movement's step:** the read-ahead (§1.1): the end (`ClipEnds`), from her
  step, the time left and her clip at the frame's start, and whether her spin has turned far
  (`SpinTurnedFar`), from her step and that clip. §1.5 makes the end exact: no move of the frame can change whether her
  clip ends; turned far reads nothing the frame changes.
- **Then, with samus-movement's results and the pose she takes**, in this order, as the State at
  the frame's end shows:

1. Her moves' changes: a dash's beginning (began, or began and lost), a standing restart, a
   readied wall jump, a fast fall.
2. The rising hold.
3. The time runs down and the clip moves on (§2, §5), from her pose at the frame's start.
4. The start of the clip of the pose she takes (`StartingClip`, `HandOverSlowdown`).
5. A dash's loss (lost, began and lost, or stopped, §1.3).

So the restart's, the fast fall's and the rising frames count the frame that sets them (step 3
runs that frame's time down), a readied spin shows its kick step the same frame, and a clip that
ends hands over in the frame it ends [R-restart-a, C-ready, C-end].

## 7. Out of scope, and who supplies it

- **Part 2 of this domain:** her sprite (the picture each step shows, where its halves sit, what
  it uploads), her suits and active palette effects (visor, charge, booster glow, screw attack,
  the colour effects that own her colours outright), splashes and dust, and the echoes'
  pictures. They read her step and the boost stage.
- **Poses other domains drive**, whose clips those domains step or set: the x-ray scope, the
  grapple beam, the shinespark (its windup sets the stage to 4 and its end clears it; the crouch's
  shine keeps it), a metroid draining her, the crystal flash, her
  appearance at the start, the death, and an item switched on or off mid-pose by the pause screen.
- **The liquids:** the two slowdowns and whether she is submerged.

## 8. Open questions

1. The laps left at 0 with the speed booster (a dash begun without it, then the booster switched
   on mid-run) is outside the inputs' domain (§1.5); the pause screen's equipment change is out of
   scope.


## 9. Sounds at her stride, pose selection and drawing

These opportunities belong to how Samus looks: a foot contacting the ground is timed by the
picture still showing, a spin starts with the figure she takes, and a spin ends while that
figure is drawn. Each is a rule of the frame that reads the frame's inputs (§1.3); the
implementer chooses the interface form. None advances the animation, changes its four
quantities, or consumes a sound acknowledgement. Each applies at most once a frame. Several may
ask for a sound in the same frame; the animation update's at-most-one sound does not limit them
(§9.2).

### 9.1 Content, State and sounds

| Quantity | Type and owner | Read by |
| --- | --- | --- |
| contact steps | a set of shown step indices in each clip, content supplied by the importer; any number of contacts, independent of holds and the kick mark | `FootContact` |
| her step, the time left and the boost stage, as the frame starts | the State (§1): her running movement doesn't change them, and the frame's animation update comes after the stride; at stage 4 she is boosting | `FootContact` |
| her kept action | State: the action her last prepared frame kept (§9.2), an action of §1.2; independent of pose-change history and of her pose as the frame starts | `SpinEnds` |

A contact opportunity returns a graphical contact opportunity separately from its optional sound.
Part 2 reads the graphical opportunity with the room and liquid context to decide the splash
or dust. Cinematic, boss and special colours suppress its sound only. This amendment does not
replace the existing atmospheric drawing or add liquid graphics. Its bounded dry Ceres
admission has no boosting, so the graphical opportunity leaves atmospheric slots and sprite output unchanged;
it must still remain available to part 2.

The domain's sounds are semantic requests, one set whichever rule asks for them:

| Sound | Offered to, with its allowance | Asked for by |
| --- | --- | --- |
| `Footstep` | the footstep sounds, 6 | `FootContact` |
| `Boosting` | the footstep sounds, 6 | `BoostStages` |
| `PlainSpin`, `SpaceJump`, `ScrewAttack` | Samus sounds, 6 | `WallJumpBranch`, `SpinStarts`, and the equipped spin restart in `HurtColours` [C-hurt-restart-equipped] |
| `SpinEnded` | Samus sounds, 15 | `SpinEnds`, `AtTheDoor` |
| `SamusSilence` | Samus sounds, 15 | `AtTheDoor` |
| `Hurt` | Samus sounds, 6 | `HurtColours` (§12) |

Appearance only reports each request, with its queue and allowance as the table gives them. Whether
a request is admitted is the sound domain's rule ([audio-transport](audio-transport.md)
`OfferAcceptance`: a queue takes an offer while it holds fewer sounds than the allowance), as are
sending, retries and driver replies; no rule here reads whether a request was admitted. An
outstanding retry is not another appearance sound. Callers keep the frame's requests in the order
of §9.2.

**Bounded engine admission for the other drawing effects.** Charge is zero, a charge sound is not retained
for resumption, the echoes are quiet, debug is inactive, and the countdown has not expired.
The owning domains must establish these predicates from the native starting State and preserve
them; a caller may not manufacture them as false or read them from a later oracle cut. A
violation requires the missing charge, echo or countdown owner before the engine can claim complete drawing work. These are engine capability limits, not guards on `SpinEnds`: the appearance model
returns its spin-end decision for every supplied pair of movements. It does not model
charge resumption, echo cancellation or countdown expiry.
Foot contact itself accepts every combination of its sound suppressors. The broader sprite,
colour and liquid effects remain part 2.

### FootContact
- kind: output.
- summary: the last frame of a running contact picture asks for the stride's graphics, and
  for its footstep sound unless an active sound suppressor prevents it.
- params: none; contacts are content.
- switch: none.
- Running, exactly 1 frame left, her shown step marked as a contact → graphical contact
  opportunity [C-contact, C-contact-cinematic, C-contact-boss, C-contact-colours, C-contact-boost]
- That contact, cinematic inactive, boss inactive, special colours inactive, not boosting →
  ask for `Footstep` [C-contact, C-contact-stage3, R-contact]
- That contact with any of those four active → no sound, graphical contact still present
  [C-contact-cinematic, C-contact-boss, C-contact-colours, C-contact-boost]
- Any other movement, a different time left (0 included), or an unmarked step → neither
  contact nor sound [C-contact-other, C-contact-early, C-contact-zero, C-contact-unmarked]
- checked: constructed (the cases above); recorded (R-contact, the native prefix contacts).

### SpinStarts
- kind: output.
- summary: the pose she takes starts its spin's sound, while a plain continuing spin stays
  quiet; this does not add a second animation update.
- params: none.
- switch: none.

A qualifying selection means her pose after differs from her pose (§1.2, the sprite included),
its action is `Spinning`, and she is not submerged. "Already spinning" means her pose's action
is `Spinning` or `WallJumping`. A qualifying selection uses the spin from
[EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin).

- Qualifying selection, `Spin::SpaceJump` → ask for `SpaceJump`
  [C-start-space, C-start-space-continued, C-start-space-cinematic]
- Qualifying selection, `Spin::ScrewAttack`, not already spinning → ask for `ScrewAttack`
  [C-start-screw, C-start-both, C-start-screw-cinematic]
- Qualifying selection, `Spin::ScrewAttack`, already spinning → no sound
  [C-start-screw-continued]
- Qualifying selection, `Spin::Plain`, not already spinning, cinematic inactive →
  ask for `PlainSpin` [C-start-plain, R-start]
- Qualifying selection, `Spin::Plain`, already spinning or cinematic active → no sound
  [C-start-continued, C-start-wall, C-start-cinematic, C-start-continued-cinematic]
- Her pose after the same as her pose, no spinning selection, or submerged → no sound
  [C-start-same, C-start-other, C-start-submerged, C-start-submerged-both]
- checked: constructed (the cases above); recorded (R-start). `WallJumpBranch` asks for the
  same spin sounds at a different moment of a frame, a wall jump's branch in the clip of her
  pose as the frame starts.

### SpinEnds
- kind: output.
- summary: her prepared frames keep her action, and when she has left a kept spin or wall
  jump, normal drawing ends its sound, even while her animation is frozen.
- params: none.
- switch: none.
- The frame's work prepared → her kept action becomes her pose's action, before normal drawing
  reads it [C-end-prepared, C-end-prepared-replaces, R-unspin]
- So a frame without preparation leaves her kept action as it is, as a paused frame does
  [C-end-frozen, C-end-spin, C-end-wall].
- Normal drawing, her kept action `Spinning` or `WallJumping`, her pose after's action
  neither → ask for `SpinEnded` [C-end-spin, C-end-wall, C-end-frozen, C-end-prepared, R-unspin]
- Her kept action neither, or her pose after's action `Spinning` or `WallJumping` → no sound
  [C-end-neither, C-end-spin-spin, C-end-spin-wall, C-end-wall-spin, C-end-wall-wall,
  C-end-prepared-replaces]
- checked: constructed (the cases above); recorded (R-unspin).

An airborne end's request joins six waiting Samus sounds as the seventh when sound
is permitted. It joins fourteen as the fifteenth. At fifteen waiting, sound transport
keeps the queue as it was.

### AtTheDoor
- kind: output.
- summary: on first entering a passage, Samus stops her spin sound or her quiet uncharged
  sound before sounds are held.
- params: none.
- switch: none.
- First passage opportunity, her pose after's action `Spinning` or `WallJumping` → ask for
  `SpinEnded`, whatever shoot and charge [C-door-spin, C-door-wall]
- Her action neither, shoot released, charge below 16 frames → ask for `SamusSilence`
  [C-door-quiet, C-door-below, R-door]
- Her action neither, shoot held or charge 16 frames or more → no request
  [C-door-held, C-door-threshold, C-door-above]
- checked: constructed (the cases above); recorded (R-door).

### 9.2 The frame's sounds, in order

A frame of play gives this domain's sounds as one list, in the order they are asked for, with
the graphical contact beside it:

1. The stride's offer (`FootContact`) comes after her running movement and before the
   animation update.
2. The animation update can give one offer (`WallJumpBranch` or `BoostStages`).
3. The spin start (`SpinStarts`) comes after the starting pose's clip plays (§6, 3) and before
   the selected pose's clip starts (§6, 4).
4. The palette opportunity offers the hurt sound or a spin restart (`HurtColours`).
5. Normal drawing gives the spin end (`SpinEnds`) from her kept action and current action.

A frame in which she first enters a passage asks for `AtTheDoor`'s request once, before the
passage holds its sounds, and then normal drawing's. Animation and motion may stay frozen in
such a frame: it has no animation update, and normal drawing still compares her actions. Sound
retries are the sound domain's. None of these needs another motion step or another animation
update [C-end-frozen, C-contact, C-door-quiet].

An invented frame combines the wall-jump branch sound with drawing's spin end; another
combines a contact and a spin start. Each is one frame with one set of inputs (§1.3), keeps both
requests in this order and the graphical contact, and compares the State it leaves, with one
animation update [C-branch-and-end, C-contact-and-start].

Her kept action is her appearance State. The frame's preparation of her work keeps her action
as the frame starts, before her moves and the pose she takes; normal drawing reads it later in
the frame without refreshing or consuming it. It is independent of pose-change history. Her
pose as the frame starts is not a substitute for it: a frame without preparation keeps the
earlier action, so drawing compares her action as the frame ends with the action of the last
prepared frame.

Frozen animation alone does not decide whether the kept action changes. A frame whose work is
locked but still prepared keeps her action; a paused frame without that preparation keeps the
earlier one. The extra inanimate body draw keeps no action and asks for no second sound. If
preparation is skipped and normal drawing repeats on later frames, each normal drawing reads
the same kept action, without another motion or animation update.

## 10. When the cannon may follow her selected item

The HUD owns the selected item. Her look owns the delay before her cannon may follow that
item: a selection change can leave the cannon showing its previous open or closed state for
one more frame of item controls. This is independent of the animation playhead, boost and sounds.
Opening or closing the cannon, its pictures, and which selected items need it open remain
downstream appearance rules; readiness does not assert that the cannon has finished moving.

| Quantity | Units and domain type | Why the player can tell | Read by |
| --- | --- | --- | --- |
| cannon selection delay | `CannonDelay`, 0 to 2 frames of eligible item controls remaining | her cannon can keep its previous open or closed state while the newly selected item is already highlighted | `CannonItemDelay`, `CannonReadinessReset`; output (the picture of her gun) |
| cannon may follow the selection | readiness: the delay, as the frame's item controls leave it, is zero | the cannon may begin responding to the currently selected item | output, that frame (the picture of her gun) |

The delay is separate persistent appearance memory. A caller can construct it at every value
in its range, read it, and save and restore it with the rest of the look; a caller carrying the
whole look also carries cannon readiness. It is not reconstructed from the selected item,
whether her gun is open, a frame number, or an event retained by the HUD.

**Inputs and neighbours.** Appearance reads `types::item_controls::ItemControlOutcome`
from the [HUD](interface-hud.md#switching). When the controls run, the outcome includes eligibility
(the HUD's `can switch`) and the shared `Selectable` identities immediately before and after
the controls. A skipped opportunity carries no answer. An identity is none, missiles, super
missiles, power bombs, the x-ray scope or the grapple beam. The HUD's one-shot mode is
independent. `Item(item)` and `OneShot(item)` have the same identity. Cancel on none and
cycling back to the same available identity still report a `Switched` event.

These identities belong to the item controls' own answer and the selection they start from.
They are not the displayed highlight, an animation figure, or a selection read after a later
weapon drop. Controls that cannot switch do not advance this clock. Its unit is a frame whose
eligible item controls run, not a video interrupt, a lag frame, an animation update or a
drawing. Frozen time alone does not stop eligible controls. A skipped or ineligible opportunity
leaves the delay alone.

### CannonItemDelay
- kind: mechanic.
- summary: after her selected item changes, the cannon waits for one more frame of eligible item controls before it may follow that item.
- params: none.
- switch: none.
- Eligible controls run with different selected item identities before and after them → the delay becomes 1, including a change to none and another change during a delay [C-cannon-change, C-cannon-deselect, C-cannon-rechange, C-cannon-drop-after-change, R-cannon-select, R-cannon-deselect].
- Eligible controls run with the same selected item identity → the delay becomes `max(0, delay - 1)`, irrespective of a same-item switch event or a change in one-shot mode [C-cannon-change, C-cannon-same-event, C-cannon-mode-only, C-cannon-ready, R-cannon-follow, R-cannon-same-item].
- Controls are ineligible or are skipped, or the selection changes outside item controls → the delay stays as it is [C-cannon-disabled, C-cannon-skipped, C-cannon-frozen, C-cannon-external-drop, C-cannon-drop-after-change, R-cannon-lag].
- The item controls run while the later appearance turn is absent → apply the same cannon
  delay rule to the HUD's outcome. Keep the clip, palette and the rest of her appearance
  State [C-cannon-item-controls-without-animation]. The constructed case starts with a
  nondefault clip, palette and retained action, and compares the rest of her State before
  and after each early opportunity.
- checked: oracle (the R cases); constructed (the C cases).

### CannonReadinessReset
- kind: mechanic.
- summary: a newly initialized Samus needs two frames of eligible unchanged item controls before her cannon may follow the selection.
- params: none.
- switch: none.
- Her initialization (§1.3's part of its own, §1.6, which sets her whole State) → the delay becomes 2 [C-cannon-initialize, C-cannon-reset-during-wait, C-initialize].
- A pose or clip changes, drawing repeats, the game lags or a passage only moves her to another room without reinitializing Samus → keep this delay; only `CannonItemDelay` and actual initialization change it [C-cannon-unrelated, C-cannon-skipped, R-cannon-lag].
- checked: constructed (C-initialize, C-cannon-skipped, C-cannon-initialize,
  C-cannon-reset-during-wait, C-cannon-unrelated); original only for initialization. No recorded
  initialization-delay history is claimed.

**Order that matters.** A frame's eligible item controls change the delay before her gun's
picture reads it that frame. A changed selection has delay 1 in the frame of those controls. At
the next frame of eligible unchanged controls it reaches zero, so that frame's picture may follow
the item. A selection drop outside item controls, before or after them in the frame, does not
itself age or restart this clock; drawing reads the current selected item with the delay as it
stands [C-cannon-external-drop, C-cannon-drop-after-change]. All cannon animation, weapon
selection, weapon-charge effects and suit colour changes and rendering outputs remain their
neighbouring contracts.

The `cannon_readiness` vectors in the appearance vector file hold histories of these frames.
They supply item identities and one-shot mode separately and compare the delay after every
operation. The implementation chooses the interface and shape; no source counter, callback,
method list or original state encoding is specified.

## 11. Samus's colours during ordinary dry movement

Appearance owns the visor sequence and charge-glow position, alongside animation and
cannon readiness. The frame's palette state includes both ordered palettes.
Keep a single current palette and a single palette for target colours shared by their producers and
consumers. Appearance's ordinary reset needs no reads or writes of either palette. Room
palette objects and other producers make their own changes to those same palettes, in the
reset's frame as in any other. Video reads the current colours for presentation, and colour
transitions can read the target colours. The reset keeps whatever colours the frame's other
producers leave, at their exact slots, and asks for no colour replacement, graphics, sound or
hardware request.

### 11.1 Persistent quantities

| Quantity | Type and units | Read by |
| --- | --- | --- |
| visor delay | `VisorDelay`, 0 to 255 eligible palette ticks remaining | `OrdinaryDryColours`; output, that frame (the visor sequence) |
| visor sequence position | `VisorStep`, entry in the visor's colour sequence, numbered from zero | `OrdinaryDryColours`; output, that frame (the visor sequence) |
| charge-glow position | `ChargeGlowPosition`, a picture in the charge glow's sequence, numbered from zero, with zero the reset position | `OrdinaryDryColours`; output, that frame (the charge-glow sequence) |
| current colours | `Palette`, 256 ordered RGB colours with 0 to 31 levels per component | output (video and colour transitions) |
| target colours | `Palette`, 256 ordered RGB colours with 0 to 31 levels per component | output (colour transitions) |

A caller can supply and read back the entire palette state, including when the palettes
are stored in a shared owner. A save and restore keeps both palettes at their current values
along with Appearance's three sequence quantities. A reset charge-glow position describes the
sequence's first picture. The current beam and effect facts govern whether a glow is active.
A frame applies the reset at most once; whether it applied is an output of the frame, and
applying it can leave the three quantities as they were.

### 11.2 Current observations

The rule reads her pose after movement and whether Screw Attack is switched on (§1.3).
Each other observation is its owner's value for the palette opportunity. The water and lava
levels describe whether a liquid is present in the room.

| Observation | Type and owner | Read by |
| --- | --- | --- |
| completed suit selection | `player::appearance::PaletteObservations::completed_suit`, a `Reading<types::suit::Suit>` | `OrdinaryDryColours` |
| room colour treatment | `RoomColours` (standard, red background or orange background), from room effects | `OrdinaryDryColours` |
| water and lava levels | independently present or absent, from room effects and the current Environment; the lava level is the surface of lava or acid | `OrdinaryDryColours` |
| grapple activity | dormant or busy, the current observation from Grapple | `OrdinaryDryColours`, `HurtColours` |
| lingering glow after firing and weapon charging | independently inactive or active, from the shot/charge owners | `OrdinaryDryColours` |
| appearance override and special colouring | independently inactive or active, from the current colour-effect owners | `OrdinaryDryColours` |
| speed glow and hit colour pulse | independently inactive or active, from current boost activity and the hurt count (§12, active above 0) | `OrdinaryDryColours` |

The reset reads the completed suit selection after the selection has run. Its equipment
precedence is [EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin).
The pulse takes its own suit observation
at the opportunity in §12. A readable Power selection can admit the reset on count 0
even if the pulse's suit is unreadable [C-ordinary-pulse-suit-unreadable].

### OrdinaryDryColours

- kind: mechanic.
- summary: during ordinary dry movement the visor and charge-glow sequences are readied while the present and target colours stay as they were.
- params: none.
- switch: none.
- The frame's palette opportunity sees her pose after upright and running, standing still, moonwalking, in a straight jump, turning in a take-off or a straight jump (`Turning(Jump)`), landing upright from a straight jump or a fall (`Landing(Jump)`), or spinning while the screw attack is switched off; in the Power suit, standard room colours, neither water nor lava present, dormant grapple, and all six current activity observations inactive → set visor delay to one eligible palette tick, visor position to the fourth entry (zero-based entry 3), and charge-glow position to reset. The input sequence positions and delay may differ from these values. Leave all 256 current and 256 target colours at their positions as the frame's other producers leave them, even with different valid poses of those actions or initial palettes. Every admitted action except the spin is admitted with the screw attack on or off. A spin without the screw attack readies the sequences exactly as a run does: neither the spin nor its direction changes the three quantities or either palette [R-ordinary-run-colours, R-ordinary-spin-colours, R-ordinary-jump-colours, R-ordinary-jump-turn-colours, R-ordinary-landing-colours, R-ordinary-still-colours, R-ordinary-moonwalk-colours, C-ordinary-stale, C-ordinary-other-stride, C-ordinary-already-ready, C-ordinary-spin-stale, C-ordinary-spin-other-way, C-ordinary-jump-stale, C-ordinary-jump-turn-stale, C-ordinary-landing-stale, C-ordinary-still-stale, C-ordinary-moonwalk-stale, C-ordinary-screw-jump, C-ordinary-shared-colours].
- Every fact read, a premise of that arm not holding → refused, an ordinary result: nothing
  applied [C-ordinary-boundary, C-ordinary-spin-boundary]
- A fact the rule can't read → unrecognized: nothing applied, and the frame is outside what this
  rule decides [C-ordinary-unreadable]
- checked: oracle (recorded application and preservation for each admitted action, R-ordinary-run-colours to R-ordinary-moonwalk-colours); original and constructed (stale reset, varied inputs, refusals and unreadable facts).

**Two ways a frame applies nothing.** A frame's palette opportunity ends one of three ways:
applied (the arm above), refused, or unrecognized.

- **Refused**, an ordinary result of the frame: every fact is read and the arm's premises don't
  all hold. Among them: other actions (falling, crouching, the morph and spring balls, taking
  off, standing up, wall jumps, turning on the ground or in a fall, landing from a spin or a
  wall jump, and any action of a crouched or ball figure), a spin while the screw attack is
  switched on, other suits, red or orange room backgrounds (which can advance the visor
  sequence's clock themselves), water or lava present, busy grapple, active stored glow, weapon
  charging, special colouring, appearance override, speed glow or hit colour pulse
  [C-ordinary-boundary, C-ordinary-spin-boundary].
- **Unrecognized**: a current fact the rule can't read, an unavailable or unrecognized
  observation, or colours it can't represent. The frame is outside what this rule decides
  [C-ordinary-unreadable].

Either leaves the three quantities and both palettes as they were and applies nothing. A frame
without a palette opportunity, or drawing alone, does not apply this rule.

**Order that matters.** The frame's palette opportunity comes after movement has selected her
pose and the suit has been selected, and before health maintenance and the
frame's later drawing and palette upload, which read the three quantities as the reset leaves
them. It does not advance animation, cannon readiness, movement, room palette objects or
health. The model chooses its API and representation. The palette histories in the vector file
specify the visible outcomes.

## 12. Her hurt colours and the push's poses

When her energy falls (Ridley's tail, [samus-health](samus-health.md) `TailHit`) or a push
starts ([samus-movement](samus-movement.md) §12, `PushStarts`), her colours pulse: three frames
in her hurt colours, each followed by a frame in her suit's, then her suit's colours hold while a
count runs out. The second frame asks for the hurt sound. The push's two poses, `Recoiling` and
`Leaping`, are ordinary poses here: their clips are content, and they start and play as every
clip does (§2, §3).

**What it reads.** Movement supplies whether a push started this frame
([PushStarts](samus-movement.md#pushstarts)). At normal drawing after periodic loss, compare
the frame's `types::WholeEnergy` with the energy her drawing keeps. Both energy reads follow
[Health's frame order](samus-health.md#order-that-matters).
Content supplies her hurt colours, each suit's colours and the cinematic's grey colours as
`render::RowColours`. Each has 16 colours for `render::palette::ColourOwner::Suit`.

**The pulse's own facts.** At the palette opportunity the pulse reads whether a cinematic
is active and her pose after (§1.3). Its supplied suit and grapple activity can each be
readable or unreadable. A count of 2, 4 or 6 outside a cinematic reads the supplied suit.
Reaching 40 reads grapple activity. The reset and pulse can share the current grapple
observation. The original chooses the suit by
[EquippedSuitAndSpin](samus-equipment.md#equippedsuitandspin) from the
items switched on at the pulse's opportunity. The model receives that choice as a separate
reading from the reset's completed suit selection.

**What it keeps.** The hurt count (`HurtCount`, 0 to 59 frames) and the energy her drawing keeps
(`WholeEnergy`, 0 to 32767): State, given and read back by a caller with the rest of appearance's
State. The count is the "hit colour pulse" §11.2 reads: active while the count is above 0. The
energy her drawing keeps is her energy as the last frame with her normal drawing (§1.3), or her
initialization (§1.6), left it. Her hurt colours take three parts of the frame (§1.3): her movement
starts the count at a push; the palette opportunity pulses her colours by the count and moves it on;
her normal drawing, at the frame's end after Health, judges a fall and then keeps her energy. Her
energy fell this frame when her energy as the frame leaves Health is below the kept energy as her
normal drawing finds it (after her initialization, on a frame that has one). A frame without the
palette opportunity holds the count and her colours; a frame without her normal drawing (the
flight's refill, say) judges no fall and keeps the energy as it was, so a fall is judged against the
last frame she was drawn on, not against the frame before. Health doesn't own it
([samus-health](samus-health.md)).

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| hurt count | `HurtCount`, frames | which frames show her hurt colours, and when the pulse is over | `HurtColours`, §11.2's hit colour pulse and output |
| the energy her drawing keeps | `types::WholeEnergy`, whole energy units | whether a fall starts her hurt colours | `HurtColours` |
| suit for her pulse | `player::appearance::PulseObservations::suit`, a `Reading<types::suit::Suit>` | which suit's colours return on counts 2, 4 and 6 | `HurtColours` |
| her sprite's colours | `render::RowColours`, 16 current colours for `render::palette::ColourOwner::Suit` | what she is drawn in | output (video) |

### HurtColours
- kind: timing and output.
- summary: a fall in energy or a push's start pulses her colours three times and asks for the
  hurt sound.
- params: none. Content supplies the colours.
- switch: none.
- A push starts during movement → the count is 1 [RH1, C-hurt-pushed-again, R-drawn-hit].
- Palette opportunity on count 1, 3 or 5 → lay her hurt colours in the current suit row
  [RH1, RH3, RH6].
- Palette opportunity on count 2, 4 or 6 → lay the supplied pulse suit's colours, or the cinematic's
  grey colours during a cinematic [RH2, RH7, RH8, C-hurt-cinematic, C-hurt-pulse-varia,
  C-hurt-pulse-gravity].
- Palette opportunity on count 7 or more → keep her current colours. The target colours stay as
  they were throughout the pulse [RH4, RH5, RH8].
- Count 2 outside a cinematic → offer `Hurt` [RH2, C-hurt-cinematic].
- A recognized palette opportunity advances the active count by one. A count reaching 60
  goes to 0 [RH1, RH2, C-hurt-fall-mid-pulse, RH5].
- Count reaches 40, grapple dormant, pose after in a spin or wall jump → the retained rule uses
  the equipped spin from `EquippedSuitAndSpin` and gives
  the corresponding `PlainSpin`, `SpaceJump` or
  `ScrewAttack` offer with allowance 6 [C-hurt-spin-again, C-hurt-restart-equipped].
- Count reaches 40 with a readable grapple observation and a pose after outside the spin and
  wall jump → no spin restart [RH4].
- The count 0 → the palette opportunity changes nothing [C-hurt-idle, C-hurt-fall-only]
- A pulse whose own facts are readable where needed proceeds even if a reset fact or an unused
  pulse fact is unreadable [C-hurt-pulse-reset-unreadable, C-hurt-pulse-suit-unread-cinematic].
- Pulse suit unreadable on count 2, 4 or 6 outside a cinematic, or grapple activity unreadable
  as the count reaches 40 → unrecognized. The grapple reading comes before the pose check,
  even when she stands still. Keep the count and current row as they were
  [C-hurt-pulse-suit-unreadable, C-hurt-pulse-grapple-unreadable,
  C-hurt-still-grapple-unreadable].
- Her normal drawing, at the frame's end: her energy fell this frame and the count is 0 → the
  count is 1, so her colours change from the next frame's palette opportunity; her energy
  falling with the count above 0 changes nothing [C-hurt-fall-only, C-drawn-fall,
  C-hurt-fall-mid-pulse, RH1]. Her energy fell when it is below the energy her drawing keeps as
  her normal drawing finds it, after her initialization on a frame that has one (above), not
  the frame before's [C-drawn-rise, C-drawn-initialize-and-draw]
- Then the energy her drawing keeps becomes her energy as the frame leaves Health, a fall or
  not, a rise or not [R-drawn-hit, C-drawn-rise, C-drawn-passage-mid-pulse]
- A frame without the palette opportunity holds the count and her colours, though her normal
  drawing judges a fall and keeps her energy [C-drawn-passage-mid-pulse]; a frame without her
  normal drawing judges no fall and keeps the energy as it was [R-drawn-undrawn,
  C-drawn-undrawn-fall, C-drawn-undrawn-mid-pulse]
- Out of scope (§7), none of them in Ceres: a frame whose colours another of her effects owns
  outright (the shinespark's, the crystal flash's, the final weapon's), which leaves the count as
  it is; at 2, the `Hurt` request skipped while the final boss drains her; at 40, a powered shot's
  hum coming back, and the tether's sound while the grapple is busy.
- checked: oracle (0006's five hits, all alike: RH1-RH8; the energy her drawing keeps:
  R-drawn-hit, R-drawn-undrawn and §1.6's R-drawn-intro, R-drawn-ceres, R-drawn-landing);
  constructed (C-hurt-fall-only, C-hurt-cinematic, C-hurt-spin-again, C-hurt-restart-equipped,
  C-hurt-pushed-again, C-hurt-idle, C-hurt-fall-mid-pulse, C-drawn-rise, C-drawn-fall,
  C-drawn-initialize-and-draw, C-drawn-undrawn-fall, C-drawn-undrawn-mid-pulse,
  C-drawn-passage-mid-pulse, C-hurt-pulse-varia, C-hurt-pulse-gravity,
  C-hurt-pulse-reset-unreadable, C-hurt-pulse-suit-unreadable, C-hurt-pulse-suit-unread-cinematic,
  C-hurt-pulse-grapple-unreadable).


## 13. Her standing picture on the elevator

The elevator scene supplies each locked room drawing opportunity. Movement supplies her
standing pose and whole room centre. Her clip supplies its current displayed step.
The shaft supplies the view carried into the room turn. The camera supplies the layer origin
at drawing. Imported content provides a picture and tiles for each supported standing look.
This section covers the ordinary Power suit with no active damage flicker. The timer and room
actors supply their own sprites. Video owns the pending and published pictures, their tile transfers and the
object buffer. The station's drawing replaces the room picture as its own setup finishes.

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| Standing pose | `Pose` from [samus-movement §2](samus-movement.md) | ElevatorStandingPicture |
| Standing look | Side (`Left` or `Right`) and displayed clip step counted from zero | ElevatorStandingPicture |
| Room centre, pivot and camera origin | Pairs of whole pixels in the room | ElevatorStandingPicture |
| Carried shaft view | Signed 8.8 diagonal and cross terms for the rotating floor | ElevatorStandingPicture |
| Vertical art displacement | Signed whole pixels from pose content, positive when the art origin is below her centre | ElevatorStandingPicture |
| Body pieces | Two ordered lists of sprite offsets in whole pixels, with tile, palette, size, priority and flips | ElevatorStandingPicture |
| Body tiles | Imported tile strips for the upper and lower body rows. Each half has a first strip and an optional second strip. | ElevatorStandingPicture |
| Body placements and graphics | Ordered object placements in screen pixels and graphics for the object's reserved tiles | output (video) |

### ElevatorStandingPicture

- kind: mechanic.
- summary: Samus keeps the standing picture for her current pose and clip step as the shaft tilts behind her.
- params: none.
- switch: Fixed.
- A locked drawing opportunity with an upright `Still` pose facing left or right, aim
  `Forward`, legs `Together` and cannon `Stowed` → use that facing and displayed step to
  select the art displacement, upper and lower pieces and body tiles from content. Write the
  upper pieces first and then the lower pieces, each at its own offset from the same projected
  origin. Carry each piece's tile, palette, size, priority and flips into its placement. Request
  the tile strips for their respective reserved object tiles [C-elevator-body-left,
  C-elevator-body-right, R-elevator-body].
- Any other pose at a new locked drawing opportunity → report an unsupported pose at the
  drawing boundary [C-elevator-body-outside-pose].
- An admitted look with no art at its exact facing and step → report missing art at the drawing
  boundary [C-elevator-body-missing-step].
- A cut that resumes suspended work without a new room drawing opportunity → submit no new
  body placements or tile strips [C-elevator-body-suspended, R-elevator-body-suspended].
- checked: oracle (shaft cut 165 and subsequent locked turns through final publication at cut 241), constructed.

With room centre `(x, y)`, shaft pivot `(p, q)`, diagonal `d` and cross term `s`, let
`u = x - p`, `v = q - y`. The projected room point is
`(p + floor(d*u/256) + floor(s*v/256), q - floor(-s*u/256) - floor(d*v/256))`.
Subtract the camera origin, then add the signed vertical art displacement to the vertical position.
The projection changes the drawing alone. The room centre still governs movement and the mini-map.

**Order that matters.** The body follows the frozen countdown and precedes room actors
in the drawn picture. It reads the view before the shaft takes its late tilt step.
An elevator reach during ordinary play supplies the pose for the next drawing opportunity.
Drawing reads that pose and the displayed clip step without advancing its hold.

Video keeps the live picture and tiles while room work is pending. Its next requested
publication installs the prepared pieces and present tile strips. A strip's destination is
reserved for its own row of its own half. An absent strip leaves that row unchanged, and
the other strips still write to their reserved rows. The constructed suspended case follows
the prepared and live values across those video opportunities.


## 14. Her body flickers during protection

An ordinary room drawing opportunity in Ceres can omit Samus's body for one frame.
This decision applies to her whole body, including both halves when her pose has them.
The room still uses her current pose and displayed clip step to request her body tiles.
The room's other sprites have their own drawing rules.

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| Protected while drawn | `bool`, whether [Health](samus-health.md) has any protection frames left at the draw | `ProtectionFlicker` |
| Push time left | `bool`, whether [Movement](samus-movement.md) has any push frames left at the draw | `ProtectionFlicker` |
| Special suit colour effect is timed | `bool`, whether a special suit colour effect has time left at the draw | `ProtectionFlicker` |
| Parity of finished frames | `Parity`, even or odd at the start of ordinary gameplay work | `ProtectionFlicker` |
| Body drawn | `bool`, whether to submit the body placements for this opportunity | output (room picture) |

### ProtectionFlicker

- kind: timing and output.
- summary: after a hit's push time runs out, protection hides the body on alternate draws.
- params: none.
- switch: Fixed.
- Protection above zero, zero push time, no timed special suit colour effect, and odd
  finished-frame parity → omit the body placements [C-protection-odd, R-protection-first-hidden,
  R-protection-hidden].
- Otherwise → submit the usual body placements [C-protection-even, C-protection-spent,
  C-protection-push, C-protection-colour-effect, R-protection-new-push, R-protection-last-push,
  R-protection-first-visible, R-protection-visible].
- checked: oracle (ordinary Ridley fight cuts with a body drawing opportunity), constructed.

**Order that matters.** Drawing reads protection and push time after any hit this frame and
before the frame spends one of each. One frame left can still affect the current picture.
Parity comes from the count as the frame's gameplay work starts. Push time is separate from
her pose. The hurt colour pulse has its own timing (§12). The decision adds no State.

## 15. Dust from a wall jump in the return shaft

When Samus takes a new wall-jumping pose in the dry Ceres shaft, she raises a small
puff against the wall. The puff rises in room space while its look changes.
Movement supplies her accepted pose, pose dimensions and room centre at the change.
It also supplies the dry touchdown graphics opportunity (§6 of [Movement](samus-movement.md)).
The room supplies each fresh drawing opportunity and its scrolled view. Video
encodes and publishes the placements.

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| Dust arrival | `DustArrival`, none, dry touchdown, or a new accepted wall-jumping pose with its facing, centre and pose's vertical half-size in room pixels | `WallJumpDust` |
| Dust | `Option<Dust>`, dust room centre in pixels, current look and positive number of drawing visits left | `WallJumpDust`, `WallJumpDustPicture` |
| Dust clip | `DustClip`, four ordered looks with positive visit counts | `WallJumpDust`, `WallJumpDustPicture` |
| Drawing opportunity | `bool`, whether there is new ordinary room drawing work | `WallJumpDust`, `WallJumpDustPicture` |
| View origin | `RoomPoint`, left and top in room pixels after scrolling | `WallJumpDustPicture` |
| Dust placement | `DustPlacement`, none, left edge only, or one small sprite's top-left in pixels and look | output (room picture) |

Dust starts absent. The caller can carry, save and restore the whole optional dust.
A restored puff keeps its room centre, current look and visits left.

### WallJumpDust

- kind: timing.
- summary: A new wall-jumping pose raises a puff that rises for four looks or
  disappears at a dry touchdown.
- params: none. The clip supplies its four look lengths.
- switch: Fixed.
- New ordinary drawing with a newly accepted wall-jumping pose → start the first
  look for its full length at the new pose centre's X plus 6 pixels if facing left
  or minus 6 if facing right. Its initial Y is the new pose centre's Y plus the
  new pose's vertical half-size minus 1 pixel. Raise the puff by 1 pixel on this
  visit. A new puff replaces any carried puff [C-dust-right, C-dust-left, C-dust-spawn-wrap, R-dust-first-right, R-dust-first-left].
- New ordinary drawing with a dry touchdown graphics opportunity or with no new wall-jumping pose and
  only one visit left on the last look → discard the puff before putting it into the
  picture [C-dust-clear, C-dust-end, R-dust-dry-clear, R-dust-expiry].
- New ordinary drawing without an arrival or expiration, with dust present →
  spend one visit. If that exhausts the current look, change to the next look
  with its full length. Raise the puff by 1 pixel even when clipped
  [C-dust-aging, C-dust-adjusted, C-dust-left-only, C-dust-wrap, R-dust-second,
  R-dust-third, R-dust-fourth].
- A cut without new ordinary drawing, including one that only publishes prepared
  work, or an ordinary drawing of a dust-free scene with no new wall-jumping pose →
  keep the dust as it was [C-dust-held, C-dust-idle, R-dust-held, R-dust-publish].
- checked: oracle (ordinary return shaft at cuts 10–155 and suspended cuts
  239–241), constructed.

The four looks in the reference game last 2, 3, 4 and 5 drawing visits respectively.
The visit that starts or changes a look counts as its first visible visit. Pose fit can
leave a different collision half-size after the pose change. Use the newly accepted
pose's supplied dimensions for the puff. Read a new pose change rather than the
continuing pose on each frame.

### WallJumpDustPicture

- kind: output.
- summary: The puff draws ahead of Samus in screen space.
- params: none.
- switch: Fixed.
- No new ordinary drawing, no dust after the visit, or projected left outside
  `0..=255` → submit no placement [C-dust-clear, C-dust-held, C-dust-idle,
  C-dust-x-outside, C-dust-x-right-outside, R-dust-dry-clear, R-dust-expiry, R-dust-held, R-dust-publish].
- New ordinary drawing, dust present, projected left inside `0..=255`, and
  projected top outside `0..=255` → submit the left edge only at the next
  empty position in the prepared picture. Its vertical byte is zero until another
  placement uses that position or the picture hides its empty entries.
  This does not consume a sprite or set its size or look
  [C-dust-left-only, C-dust-bottom-outside].
- New ordinary drawing, dust present, and both projected coordinates inside
  `0..=255` → append one small sprite with the current dust look
  [C-dust-edges, C-dust-bottom-edge, C-dust-wrap, C-dust-right, C-dust-left, C-dust-aging, C-dust-adjusted,
  R-dust-first-right, R-dust-first-left, R-dust-second, R-dust-third, R-dust-fourth].
- checked: oracle (ordinary return shaft dust draws at cuts 10–154), constructed.

**Order that matters.** Apply the pose change or touchdown, then advance the dust
and draw using the raised centre. Subtract the scrolled view and 4 pixels on
each axis for the sprite's top-left. Room pixel additions and subtractions wrap at
65,536. The shaft's tilt does not transform dust.
The dust follows the timer, room effects and overlay, and precedes Samus and the
mounted vents. The sprite budget (§16) takes its small sprite as one `Lone` draw; a left edge alone
hands on no draw. The dust drawing opportunity still runs on a turn where protection
hides Samus's body. An intervening publication has no fresh placement or aging.


## 16. Her ordinary body picture

Outside the elevator's locked drawing (§13), each ordinary room drawing that has her body
shows her figure (§1.2) at her clip's displayed step. Movement supplies her room centre, the
camera supplies the layer origin at drawing, and in the rotating elevator room the shaft
supplies the view carried into the turn (§13). Imported content gives each figure and step its
picture. Whether a drawing has her body at all is the scene's (§17 and the scene's picture
order); whether it is drawn on this frame is `ProtectionFlicker` (§14).

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| Her look | her figure (§1.2) and the displayed step of its clip, counted from 0 | `OrdinaryBodyPicture` |
| Room centre and layer origin | pairs of whole pixels in the room, 0 to 65,535 | `OrdinaryBodyPicture` |
| Rotating view | absent, or §13's pivot and carried view | `OrdinaryBodyPicture` |
| Step picture | content: a signed vertical art displacement in whole pixels (positive below her centre), an optional upper map, an optional chest piece and an optional lower map. A map is an ordered list of pieces, each an offset in whole pixels with tile, palette, size, priority and flips. The chest piece is an offset left of and above her centre in whole pixels, with tile, palette, priority and flips, and is always small | `OrdinaryBodyPicture` |
| Her body pieces | up to three draws in order, each with its placing for the sprite budget: the upper map's pieces (`Wrapping`), the chest piece (`Lone`) and the lower map's pieces (`Wrapping`). Each piece has a screen position in signed whole pixels and its style; a map's piece also has its size, and the chest piece is small | output (the sprite budget, then video) |

The body pieces are no State.

### OrdinaryBodyPicture
- kind: output.
- summary: her body shows the picture of her figure's displayed step, its upper half, her chest
  and its lower half in that order.
- params: none.
- switch: Fixed.
- A drawing of her body, no rotating view → her centre is the room centre less the layer
  origin on each axis, and the art origin is that centre with the art displacement added to
  its vertical position [C-body-flat, C-body-halves, C-body-wrap, R-body-fight, R-body-chest]
- A drawing of her body with a rotating view → her centre is §13's projected room point less
  the layer origin, and the art origin is that centre with the art displacement added to its
  vertical position [C-body-rotating, R-body-rotating]
- Then → the upper map's pieces, each at the art origin plus its offset, as a `Wrapping` draw;
  then, when the step has a chest piece, that piece at the room centre less the layer origin less
  the chest offset (left and up), as a `Lone` draw; then the lower map's pieces, each at the art
  origin plus its offset, as a `Wrapping` draw. A map the step doesn't have adds nothing
  [C-body-flat, C-body-halves,
  C-body-chest, R-body-fight, R-body-chest]
- With a rotating view the chest piece still sits at the unprojected room centre less the layer
  origin less its offset, while the halves follow the projected centre [C-body-chest-rotating]
- A look with no picture for its figure or its step → report the missing look at the drawing,
  with no pieces [C-body-missing-figure, C-body-missing-step]
- checked: oracle (R-body-fight, R-body-chest, R-body-rotating); constructed (C-body-flat,
  C-body-halves, C-body-chest, C-body-chest-rotating, C-body-rotating, C-body-wrap,
  C-body-missing-figure, C-body-missing-step).

Positions are worked in room pixels with subtraction wrapping at 65,536, and a screen position
is the signed result, -32,768 to 32,767. Each piece keeps its tile, palette, size, priority and
flips. Drawing reads her step without advancing its hold. With the same mounted look (§22),
each drawing of that figure and step uses the same picture.

Draw list: her body's draws are rows of [the sprite draw list](sprite-draw-list.md), in `Samus` and
`HeldSamus`.

**Handing the pieces on.** Her body is up to three draws, handed on in the order above as the
scene's picture order places her: the upper map as one `Wrapping` draw of its piece count, the
chest as one `Lone` draw, and the lower map as one `Wrapping` draw of its piece count. A map the
step doesn't have hands on no draw. The sprite budget gives each piece its slot, or none; this
domain neither clips nor parks a body piece, so a piece past the screen's edge keeps its
position and takes its slot like any other. Video writes each piece at its slot: a map's piece
with the ninth bit of its horizontal position and its size, the chest with only the low 8 bits
of each axis and the small size.

**Order that matters.** Her look is her figure and step as her frame leaves them (§6), after any
elevator reach (§18). The rotating view is the one carried into the turn, before the shaft's
late tilt step (§13).


### OrdinaryBodyAppends

The ordinary Ridley fight, shaft, passage and held pictures share one body encoder.
Each retains its own drawing opportunities and order. Locked standing pictures and
tile uploads keep their separate routes. The constructed rotating case checks the
conversion from appearance coordinates to the sprite plane.
[Vectors](../../scenarios/vectors/samus-appearance.toml).

- kind: output.
- summary: her picture joins the picture being prepared at its current sprite cursor.
- params: none.
- switch: none.
- A drawing opportunity with body art and a visible look → resolve the whole selected
  step picture before opening the sprite preparation. A missing selected figure or step
  refuses with `SamusBody` before either the sprite table or its cursor changes
  [C-ordinary-append-missing-step].
- An ordinary body picture offered → upper map as one wrapping group, chest as
  one lone group, lower map as one wrapping group, each in its original order.
  An absent map offers no group. An empty map takes no slot. Keep the
  groups distinct and carry the next cursor between them
  [C-ordinary-append-projected, C-ordinary-append-wrap, C-ordinary-append-empty].
- Each map piece → wrap its absolute screen position onto the plane with column
  modulo 512 and row modulo 256, using its picture, own colour row, priority,
  size and flips. An ordinary map piece introduces the resulting column's
  ninth bit and its size into the current slot settings. The chest writes the
  low eight bits of each axis and contributes zero settings. Existing ordinary
  slot settings stay joined. Her chest follows its unprojected anchor even at
  a rotating view. Her signed screen positions remain the appearance output
  that determines this projection [C-ordinary-append-projected].
- Content look values take their picture modulo 512, colour row modulo 8 and
  priority modulo 4. For each group, check the piece count before counting destinations,
  then check budget reach and each encoder destination before committing any of the
  group's writes or its cursor advance. An oversized group reports `Pieces`, a budget
  refusal reports `PastTheReach`, and an unencodable destination reports its encoder
  refusal. Earlier successful groups keep their writes and cursor advance
  [C-ordinary-append-malformed, C-ordinary-append-late-refusal, C-ordinary-append-stray,
  C-ordinary-append-reach].
- A body contribution reports the cursor interval before and after its groups
  to the ordinary fight caller. No opportunity or available body art yields
  an absent result. Flicker yields a present empty interval at the current
  cursor and reads no step picture [C-ordinary-append-empty,
  C-ordinary-append-wrap].
- checked: constructed (C-ordinary-append-projected, C-ordinary-append-wrap,
  C-ordinary-append-empty, C-ordinary-append-malformed,
  C-ordinary-append-late-refusal, C-ordinary-append-stray, C-ordinary-append-missing-step,
  C-ordinary-append-reach).

## 17. The push time her drawing reads, and her body in a passage

`ProtectionFlicker` (§14) reads the push time left at the drawing. A frame's hit can give her a
new push before her drawing, and the frame spends a push frame only after it.

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| The hit's push | frames, 1 to 255, or none: the push this frame's hit gives her (samus-movement §12's push, samus-health's hit) | `PushAtTheDraw` |
| Push time before her moves | frames, 0 to 255 (samus-movement §12) | `PushAtTheDraw` |
| Push time at the draw | frames, 0 to 255 | `ProtectionFlicker` |
| Her held look | her figure and displayed step as a passage holds them | `PassageBody` |

### PushAtTheDraw
- kind: timing.
- summary: her drawing reads the push a hit gave her this frame, else the push time she had before
  her moves.
- params: none.
- switch: Fixed.
- A frame with a hit that pushes her → push time at the draw is the hit's push [R-push-hit,
  C-push-hit-over-carried]
- A frame with no hit → push time at the draw is her push time before her moves
  [R-push-carried, R-push-none]
- checked: oracle (R-push-hit, R-push-carried, R-push-none); constructed (C-push-hit-over-carried).

### PassageBody
- kind: output.
- summary: a passage's drawing of the return shaft shows her held body twice, once through the
  flicker and once always.
- params: none.
- switch: Fixed.
- A passage frame's shaft drawing → her held look gives one set of body pieces
  (`OrdinaryBodyPicture`); the drawing has them twice: as her ordinary body, when
  `ProtectionFlicker` draws it with protection as Health holds it and push time as movement holds
  it (a passage frame has no hit), and again as her held body, whatever the flicker decides
  [R-passage-shown, C-passage-shown, C-passage-hidden]
- checked: oracle (R-passage-shown); constructed (C-passage-shown, C-passage-hidden); where each
  set falls among the shaft's sprites is the shaft's picture order.

**Order that matters.** Push time at the draw is read after the frame's hit and before the frame
spends a push frame. In a passage both sets come from the same held look.


## 18. Her clip at a forced recoil and at the elevator's reach

Two events outside her own pose choice set her clip: the flyby forcing her recoil pose
(samus-movement §13, `GetawayStarts`), and the elevator's reach standing her still
(boss-ceres-ridley's reach, §13 here).

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| Forced recoil | `bool`: samus-movement reports that the flyby's shove starts this frame and selects her recoil pose | `RecoilRestart` |
| The reach | none, or the side she is to face and whether the reach starts her standing clip or keeps it | `ElevatorReachStance` |
| The start slowdown | §1.3's, worked out for the pose she takes: the recoil pose, or the standing pose at the reach | `RecoilRestart`, `ElevatorReachStance` |

### RecoilRestart
- kind: mechanic.
- summary: when the flyby forces her recoil pose, its clip starts at once from its first step.
- params: none.
- switch: Fixed.
- A frame with a forced recoil → the frame plays from her pose after: the clip of that pose is
  on step 0 with its step-0 hold plus the start slowdown as the time left, then the frame's time
  runs down as §2 states [R-recoil-start, C-recoil-slowed, C-recoil-kept]
- The frame's preparation of her work comes before the forced recoil, on the pose she started
  the frame in, so her kept action becomes that pose's action (§9.2); normal drawing then reads
  it against the recoil pose, so a kept spin or wall jump ends its sound (`SpinEnds`)
  [R-recoil-start, C-recoil-kept]
- checked: oracle (R-recoil-start); constructed (C-recoil-slowed, C-recoil-kept).

### ElevatorReachStance
- kind: mechanic.
- summary: the elevator's reach stands her still facing its side, with her standing clip from its
  start or as it was.
- params: none.
- switch: Fixed.
- A reach → her figure is the upright still pose facing the reach's side, aim `Forward`, gun
  stowed, legs together, in the plain sprite [R-reach-stand, C-reach-right, C-reach-kept]
- A reach that starts her standing clip → her clip is on step 0 with its step-0 hold plus the
  start slowdown (§1.3, for the standing pose) as the time left, not run down this frame
  [R-reach-stand, C-reach-right, C-reach-slowed]
- A reach that keeps her standing clip → her step and time left stay as they are [C-reach-kept]
- No reach → nothing changes [C-reach-none]
- checked: oracle (R-reach-stand); constructed (C-reach-right, C-reach-slowed, C-reach-kept,
  C-reach-none).

**Order that matters.** The reach comes after her own frame (§6) and before her drawing, so the
drawing that frame shows the standing figure (§13, §16). Samus-movement takes that same upright
still pose for her.


## 19. The dash her clip reads

§1.3's dash is one value a frame. Samus-movement reports three facts of her moves: whether she
is dashing after them, whether a dash began and whether one was lost.

### DashFromMoves
- kind: mechanic.
- summary: the dash her clip reads follows first from whether she is dashing after her moves.
- params: none.
- switch: Fixed.
- Not dashing after her moves, a dash lost → stopped, whether or not one began [C-dash-stopped,
  C-dash-began-stopped]
- Not dashing after her moves, no dash lost → off [C-dash-off, C-dash-began-off]
- Dashing after her moves → began and lost, began, lost or on, as a dash began and a dash was
  lost [C-dash-began-and-lost, C-dash-began, C-dash-lost, C-dash-on]
- checked: constructed (C-dash-stopped, C-dash-began-stopped, C-dash-off, C-dash-began-off,
  C-dash-began-and-lost, C-dash-began, C-dash-lost, C-dash-on).

A run into a wall that begins her dash leaves her not dashing after her moves, so it is stopped
and the clip holds its own pace.


## 20. What a touchdown and a new pose bring the dust

The dust of §15 reads one arrival a frame. Samus-movement reports the pose change her frame
accepts, her centre as the frame leaves her and its touchdown graphics opportunity (its §6); the
room says whether its air is dry.

| Quantity | Domain type and units | Read by |
| --- | --- | --- |
| Her moves | none while the pad or a passage holds her; else the frame's accepted pose change (optional), her centre in whole room pixels, and whether the frame has a touchdown graphics opportunity | `DustArrives`, `TouchdownAtmosphere` |
| The room's air | dry, or another atmosphere | `TouchdownAtmosphere` |
| Landing atmosphere cleared | the figure she takes, reported when a dry touchdown clears her landing atmosphere | output (the room's atmosphere) |

### DustArrives
- kind: mechanic.
- summary: a new wall-jumping pose raises the dust ahead of a touchdown that frame.
- params: none.
- switch: Fixed.
- Her moves with a pose change to a wall-jumping pose → the arrival is a wall jump with that
  pose's facing, her centre as the frame leaves her and that pose's vertical half-size from her
  body content, whatever the touchdown [R-dust-arrival-wall, C-dust-arrival-both]
- Else her moves with a touchdown graphics opportunity → the arrival is a dry touchdown
  [R-dust-arrival-touchdown]
- Else her moves → no arrival [C-dust-arrival-none]
- No moves (the pad holds her) → the dust is kept as it was, with no placement, as on a cut with
  no new ordinary drawing (§15) [C-dust-arrival-held]
- checked: oracle (R-dust-arrival-wall, R-dust-arrival-touchdown); constructed
  (C-dust-arrival-both, C-dust-arrival-none, C-dust-arrival-held).

### TouchdownAtmosphere
- kind: output.
- summary: a touchdown in a dry room clears her landing atmosphere.
- params: none.
- switch: Fixed.
- A touchdown graphics opportunity in a dry room → report the landing atmosphere cleared, with
  the figure she takes [R-touchdown-dry, C-touchdown-dry]
- A touchdown graphics opportunity in any other air → report it unsupported at the touchdown
  [C-touchdown-other-air]
- No touchdown graphics opportunity → report nothing [C-touchdown-none]
- checked: oracle (R-touchdown-dry); constructed (C-touchdown-dry, C-touchdown-other-air,
  C-touchdown-none).

Clearing the landing atmosphere discards the wall-jump dust (§15) with the rest of it.

**Order that matters.** The arrival is worked out from her frame's report before the dust
advances (§15). The touchdown's report goes out on the frame of the touchdown, with the figure
she takes that frame.


## 21. Her clip when the intro stands her facing left

In the intro, each intro room's start and the battle's handoff to the scene stand her still
facing left. Her standing clip starts again only when that pose is not the pose she last took;
when it is, her clip carries on where it was.

**What it reads.** The placement and the pose it places her in, the placer's: a room start or
the handoff, standing still facing left, aim `Forward`, gun stowed, legs together, in the plain
sprite ([samus-intro-turns](samus-intro-turns.md) `RememberIntroPose` and
[world-intro-rooms](world-intro-rooms.md) state when each comes and the pose); her last
remembered pose, the newer of samus-intro-turns' pose history as the placement finds it, before
the placement records itself there (samus-intro-turns' output "Pose history"); the step-0 hold
of the placed pose's clip (content, §1.4); and the start slowdown for the placed pose (the
liquids, §1.3; 0 in the intro's rooms). The placed figure is the placer's output, which this
domain reads as her figure from then on; it decides only whether her clip starts or carries on.
The comparison is with her last remembered pose, not with the figure she is drawn in: where the
two differ, the remembered pose decides. The pose history stays samus-intro-turns'.

### PlacedStandingLeft
- kind: mechanic.
- summary: a placement standing her still facing left in the intro starts that pose's clip,
  unless it is the pose she last took.
- params: none.
- switch: Fixed.
- A placement whose pose differs from her last remembered pose → her clip is on step 0, with
  the placed pose's step-0 hold plus the start slowdown as the time left, not run down by the
  placement [R-place-room-start, C-place-from-recoil, C-place-slowed]
- A placement whose pose is her last remembered pose → her step and the time left stay as they
  are, whatever figure she is drawn in [R-place-handoff, R-place-discovery-start,
  C-place-remembered-only]
- Either way nothing else of her State changes [R-place-room-start, R-place-handoff,
  R-place-discovery-start, C-place-from-recoil, C-place-remembered-only, C-place-slowed]
- No placement → nothing changes [C-place-none]
- Out of scope (§7): her suit's colours reloaded at a placement when the pose she last took is a
  spin or a wall jump and she has the screw attack. She has no items in the intro (the gaps list).
- checked: oracle (R-place-room-start, R-place-handoff, R-place-discovery-start); constructed
  (C-place-from-recoil, C-place-remembered-only, C-place-slowed, C-place-none).

**Order that matters.** A room start's placement comes on a cut with no turn of hers, so the
time left it gives is the cut's [R-place-room-start, R-place-discovery-start]. The handoff's
comes inside her turn, before her animation: her clip then moves on as §2 says, so the turn
leaves the time left one lower [R-place-handoff]. samus-intro-turns records the placement in her
pose history after this comparison.

## 22. Her clip in the shared program

`player::appearance` owns her clip family. Clips are rows of `types::program::Program`.
Appearance State saves their progress in the shared `types::program::Cursor`. It gives her
selected step and exact time left. Each step of the clip (§1.4) has one program position,
including controls. Playback uses the countdown and same-frame redirects of
[TheScriptsRun](world-blocks.md#thescriptsrun).
The boost lap is Appearance State under §5.

### AppearanceProgram

- kind: mechanic.
- summary: her current figure's clip plays through the shared program and resumes from its
  saved position with its exact time left.
- params: none.
- switch: none.
- A saved clip position → the shared progress gives both the selected step and its exact time
  left. A shown step can have 0 or 1 left. Both are due to advance during ordinary playback,
  and only 1 can renew a rising hold or give a stride contact
  [C-program-zero-count, C-rising, C-contact-zero, C-contact].
- A movement update → the program plays from the position her movement has prepared under
  §4, §6 and §18. An ordinary show uses the clip hold or running pace for its position, with
  the step slowdown (§2, §5). Redirects reach their destination that frame. The family supplies
  the energy and spin branch decisions of §2 and the running control decisions of §5.
  A counted lap or a lap ending after she lets go of run takes the destination's clip hold.
  Restarted laps take the applicable pace. Sound offers follow §9.2
  [C-count, C-next, C-again, C-breathe-loop, C-breathe-on, C-branch-screw,
  C-lap-not-held, C-lap-count, C-boost-quirk-0, C-branch-and-end].
- A rest reached → select it with 0 left. It can show its picture on that frame and resumes
  at the following show [C-rest, C-after-rest, C-program-look].
- A terminator reached during play → Movement's chosen pose shows in the same frame under
  `ClipEnds` and `StartingClip`
  [C-end, C-end-unless-jump, C-end-gives-way, C-program-look-end].
- Read-ahead with 0 or 1 left → inspect just the immediate successor in the starting figure's
  clip, if there is one. An `end` or `end-unless-jump` there gives its own kind. With no such
  successor, or with more than 1 frame left, the answer is no end. The turned-far answer reads
  the current step and kick mark independently of time left. Read-ahead issues no offers and
  leaves the same saved progress for playback
  [C-again, C-end-later, C-far-leaving, C-program-terminator, C-program-position-limit,
  C-program-look-branch, C-program-look-end].
- A frame without a movement update → keep the clip position and time left, subject to
  initialization and the placement and reach rules (§1.6, §18, §21). When a pose change keeps
  her clip under `StartingClip`, keep the position and time after playing the old figure's
  clip and take the picture from the figure she actually shows. The countdown keeps its
  exact time even when the new figure uses that position for a rest
  [C-kept-run-advance, C-kept-ball, C-place-slowed, C-program-look, C-program-look-kept,
  C-program-terminator].
- A carried position with no successor in the starting figure's clip → the ordinary countdown
  still reduces a time above 1. At 0 or 1, keep the selected position and its exact time.
  This holds at a final terminator and when a kept pose leaves the position beyond its
  clip's last row. A start for a new pose still follows §3
  [C-program-terminator, C-program-position-limit, C-program-look-missing-kept].
- Restore a saved cut → use its selected position and exact time left for the same read-ahead,
  drawing and tile selection results, sound offers and subsequent updates as uninterrupted
  play
  [C-program-look, C-program-look-branch, C-program-look-end, C-program-terminator,
  C-program-look-missing-kept].
- checked: constructed (C-program-zero-count, C-program-look, C-program-look-branch,
  C-program-look-end, C-program-look-kept, C-program-terminator, C-program-position-limit,
  C-program-long-start, C-program-look-missing-kept) and oracle
  (appearance/standing-clip for carried playback).

Each show names the family's runtime frame. `player::appearance::BodyLook` gives the figure
and step used to select that frame's picture and matching tile material. When a carried
rest, terminator or other control has mounted art, use that art for the same lookup. Its
control rule stays with the program. Drawing and ordinary tile delivery select the frame at
their existing opportunities from the figure and step the turn leaves. The same selection
works during a hold and after restore. The locked elevator's drawing follows §13.

Start a new pose at its selected step using the start rule of §3. The importer checks the
content relationships in §1.5 and that the paces cover every shown position in a running clip.
Holds keep the bounds in §1.5.

### AppearanceClipLook

- kind: mechanic.
- summary: a look pack replaces the runtime art at a named figure and step.
- params: none.
- switch: none.
- A replacement at the selected figure and step → body drawing and tile delivery resolve the
  same replacement payload. A look pack replaces an existing mounted frame. It supplies that
  frame's picture and matching tile material. A rest or
  terminator uses the same rule when it has mounted art. All program rows, including family
  controls, keep their timing, read-ahead, ordered sound offers and saved progress
  [C-program-look, C-program-look-branch, C-program-look-end, C-program-look-kept,
  C-program-terminator].
- The mounted look changes while Appearance keeps a position → the same held State selects
  its picture and matching tiles from the current look. The saved progress carries the
  selected position and time left. The frame's art and the mounted look live in content.
  The two lookups keep the same read-ahead and animation progress
  [C-program-look, C-program-terminator].
- No replacement for that figure and step → the consumers use its mounted base frame.
  Each run resumes from a save with the selected frame under its mounted look
  [C-program-look, C-program-look-branch, C-program-look-end, C-program-look-kept,
  C-program-terminator].
- A selected figure and position without its mounted art → use the existing drawing and
  upload results for missing content. With no clip row at a kept position, body drawing
  reports `player::appearance::MissingLook` for that figure and step, and ordinary tile
  delivery reports the existing `SamusTiles` fault when it requests the material
  [C-body-missing-step, C-program-look-missing-kept].
- checked: constructed (C-program-look, C-program-look-branch, C-program-look-end,
  C-program-look-kept, C-program-terminator, C-program-look-missing-kept).

## Source references

- [src/appearance/admission.rs](../../crates/clean/player/src/appearance/admission.rs)
  - `AppearanceProgram` (`Clip::admits`, `pace_covers`)
- [src/appearance/ahead.rs](../../crates/clean/player/src/appearance/ahead.rs)
  - `ClipEnds` (`Ahead::of`)
  - `SpinTurnedFar` (`Ahead::of`)
- [src/appearance/art.rs](../../crates/clean/player/src/appearance/art.rs)
  - `AppearanceClipLook` (`MountedFrame`, `FrameTiles`, `TilesId`)
  - `OrdinaryBodyPicture` (`BodyPiece`, `ChestPiece`, `StepPicture`)
- [src/appearance/body.rs](../../crates/clean/player/src/appearance/body.rs)
  - `AppearanceClipLook` (`BodyLook::frame`, `BodyContent::mounted_frame`)
  - `OrdinaryBodyPicture` (`BodyDraw`, `BodyDrawing::picture`, `BodyLook`, `MissingLook`,
    `RotatingView`)
- [src/appearance/cannon.rs](../../crates/clean/player/src/appearance/cannon.rs)
  - `CannonItemDelay` (`CannonDelay`, `CannonDelay::after`; `types::item_controls`'s
    `ItemControlAnswer` and `ItemControlOutcome`)
  - `CannonReadinessReset` (`CannonDelay`, `CannonDelay::INITIAL`, `INITIAL_FRAMES`)
- [src/appearance/clip.rs](../../crates/clean/player/src/appearance/clip.rs)
  - `BoostStages` (`BoostStage`, `BoostStage::ALL`)
  - `AppearanceProgram` (`AppearanceProgram`, `Clip`, `ClipMarks`, `Control`)
  - `AppearanceClipLook` (`Clip::mount_frame`, `Clip::frame`, `Clip::replace_frame`)
  - `FootContact` (`ClipMarks::contacts`)
- [src/appearance/colours.rs](../../crates/clean/player/src/appearance/colours.rs)
  - `HurtColours` (`HurtCount`, `HurtCount::next`, `PulseObservations`)
  - `OrdinaryDryColours` (`ADMITTED_BODY`, `ColourSequences`, `DryColourReset`, `ORDINARY_READY`,
    `PaletteObservations`, `Unrecognized`, `ordinary_dry_colours`)
- [src/appearance/dust.rs](../../crates/clean/player/src/appearance/dust.rs)
  - `WallJumpDust` (`Dust`, `Dust::visit`, `DustArrival`, `DustClip`, `DustDrawing`, `DustLook`)
  - `WallJumpDustPicture` (`Dust::placement`, `DustDrawing`, `DustPlacement`)
- [src/appearance/elevator.rs](../../crates/clean/player/src/appearance/elevator.rs)
  - `ElevatorStandingPicture` (`ElevatorProjection::origin`, `ShaftView::project`,
    `StandingLook::from_pose`, `elevator_standing_picture`)
  - `OrdinaryBodyPicture` (`ShaftView::project`)
- [src/appearance/flicker.rs](../../crates/clean/player/src/appearance/flicker.rs)
  - `ProtectionFlicker` (`OrdinaryBodyDraw::body_drawn`)
  - `PushAtTheDraw` (`push_at_the_draw`)
- [src/appearance/hurt.rs](../../crates/clean/player/src/appearance/hurt.rs)
  - `HurtColours` (`HURT_SOUND_COUNT`, module, `PULSE`, `Pulsed`, `SPIN_AGAIN_COUNT`, `drawn`,
    `pulse`, `pushed`, `spin_again`)
- [src/appearance/inputs.rs](../../crates/clean/player/src/appearance/inputs.rs)
  - `AtTheDoor` (`Charge::QUIET_BELOW`)
  - `BoostStages` (`Dash`)
  - `DashFromMoves` (`DashReport`, `DashReport::dash`)
  - `HurtColours` (`PulseColours`)
  - `RunPace` (`Dash`)
- [src/appearance/moves.rs](../../crates/clean/player/src/appearance/moves.rs)
  - `FastFall` (`fast_fall`)
  - `RecoilRestart` (`recoil_restart`)
  - `RisingHold` (`rising_hold`)
  - `StandingRestart` (`standing_restart`)
  - `WallJumpReady` (`wall_jump_ready`)
- [src/appearance/passage.rs](../../crates/clean/player/src/appearance/passage.rs)
  - `PassageBody` (`PassageBodies`, `PassageDrawing`, `PassageDrawing::bodies`)
- [src/appearance/placement.rs](../../crates/clean/player/src/appearance/placement.rs)
  - `PlacedStandingLeft` (`Appearance::place_standing`, module, `StandingPlacement`,
    `StandingPlacement::standing_clip`)
- [src/appearance/play.rs](../../crates/clean/player/src/appearance/play.rs)
  - `AppearanceProgram` (`ClipPlay::play`, `ClipTurn::carry_out`)
  - `Breathing` (`ClipTurn::breathe`)
  - `ClipControls` and `ClipEnds` (`ClipTurn::follow`)
  - `ClipPlays` (`ClipPlay::play`, `ClipTurn::slowed_show`)
  - `RunPace` (`ClipTurn::restart_lap`)
  - `WallJumpBranch` (`ClipTurn::wall_jump`)
- [src/appearance/progress.rs](../../crates/clean/player/src/appearance/progress.rs)
  - `AppearanceProgram` (`ClipProgress::new`, `ClipProgress::for_playback`, `InvalidClipProgress`)
  - `ClipEnds` (`ClipProgress::due_successor`)
- [src/appearance/reach.rs](../../crates/clean/player/src/appearance/reach.rs)
  - `ElevatorReachStance` (`Appearance::reach_elevator`, `Appearance::stand`,
    `ElevatorReach`, `ElevatorReach::figure`, `StandingClip`)
  - `PlacedStandingLeft` (`Appearance::stand`, `StandingClip`)
- [src/appearance/run.rs](../../crates/clean/player/src/appearance/run.rs)
  - `BoostStages` (`dash_began`, `dash_lost`, `next_stage`)
  - `BoostingLap` (`BOOSTING_LAP_STAGE_MANY_WAITING`, `boosting_lap_stage`)
  - `CountedLapHold` (`lap_end`)
  - `RunPace` (`lap_end`, `stride`)
- [src/appearance/sounds.rs](../../crates/clean/player/src/appearance/sounds.rs)
  - `AtTheDoor` (module, `at_the_door`)
  - `FootContact` (`GraphicalContact`, module, `foot_contact`)
  - `SpinEnds` (module, `spin_end`)
  - `SpinStarts` (module, `spin_start`)
- [src/appearance/starting.rs](../../crates/clean/player/src/appearance/starting.rs)
  - `HandOverSlowdown` (`hand_over_slowdown`)
  - `StartingClip` (`TABLE`, `start`)
- [src/appearance/state.rs](../../crates/clean/player/src/appearance/state.rs)
  - `BoostStages` (`Animation`, `Laps::ONE`, `Laps::TWO`, `LapsLeft::after_lap`)
  - `CannonItemDelay` (`Appearance`, `Appearance::after_item_controls`)
  - `ClipPlays` (`Animation`, `Animation::with_progress`)
  - `HurtColours` (`Appearance`)
  - `OrdinaryDryColours` (`Appearance`)
  - `SpinEnds` (`Appearance`)
  - `WallJumpDust` (`Appearance`, `Appearance::draw_wall_jump_dust`)
  - `WallJumpDustPicture` (`Appearance::draw_wall_jump_dust`)
- [src/appearance/touchdown.rs](../../crates/clean/player/src/appearance/touchdown.rs)
  - `DustArrives` (`AppearanceMoves`, `AppearanceMoves::dust_drawing`, `MissingHalfHeight`)
  - `TouchdownAtmosphere` (`Air`, `AppearanceMoves`, `AppearanceMoves::landing_atmosphere`,
    `LandingAtmosphereCleared`, `UnsupportedAir`)
- [src/frame.rs](../../crates/clean/player/src/frame.rs)
  - `AppearanceClipLook` (`PlayerReport::body_look`, `PlayerReport::body_drawing`)
- [src/appearance/update.rs](../../crates/clean/player/src/appearance/update.rs)
  - `AtTheDoor` (`update`)
  - `CannonItemDelay` (`update`)
  - `CannonReadinessReset` (`update`)
  - `FootContact` (`update`)
  - `HurtColours` (`palette_pulse`, `update`)
  - `OrdinaryDryColours` (`update`)
  - `SpinEnds` (`update`)
  - `SpinStarts` (`update`)
