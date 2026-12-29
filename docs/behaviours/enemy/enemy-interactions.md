# Ceres actor and effect pictures

Mechanisms: render::budget, types::program

Mechanism spec: [actor slots](actor-slots.md) (`actors::slots`)

C1, enemy-interactions. Covers the shaft's mounted vent and burst pictures and the return
shaft's combined sprite picture.
Vectors: [enemy-interactions.toml](../../../scenarios/vectors/enemy-interactions.toml).

## Shaft actor and effect pictures

C1 owns the shaft overlay's and mounted vents' shake clocks and the stationary effects the
overlay spawns. B8 supplies each actor's actual participation, location and shown figure.
It also supplies the vent's projected offset and the overlay's burst choice and centre.
The room quake supplies the actor shake request and the effect picture's displacement.
AF3 supplies the effects' figures and holds and the actors' art. Exact rendering places and clips
sprite pieces and publishes the prepared picture. C1 reads the countdown from
[interface-hud](../interface/interface-hud.md).
It reads dust and both ordinary and held body draws from
[samus-appearance](../samus/samus-appearance.md).
It reads standing draws from [screens-blackout](../screens/screens-blackout.md). The room schedule
supplies
the route and work opportunity and retains publication timing. Art resolution and sprite
placement retain their owners. The effect program supplies the clip countdown.
The shaft adapter supplies the
programs and art.

| Quantity | Domain type and meaning | Read by |
| --- | --- | --- |
| actor clock | `ActorClock`, per stable shaft actor, counts participating actor turns modulo 65536 and drawn turns of shake remaining (unsigned 16-bit) | ActorShake |
| ran this turn | bool from the actual B8 participation result, including turns with no shown figure | ShaftActorDraw, ActorShake |
| shown figure | optional figure identity supplied by B8 for this turn | ShaftActorDraw, PictureWindow |
| centre, horizontal radius and projected offset | `RoomPoint`, whole-pixel unsigned centre, overlay extent in whole pixels, and the vent's signed displacement from B8 | ShaftActorDraw, PictureWindow |
| draw visit | bool, whether to spend drawing shake before resolving the picture origin | ActorShake, PictureWindow |
| refresh | bool from the post-draw room quake, for this turn's participating actors | ActorShake |
| effect slots | `EffectSlots`, the shaft row of actor slots, 18 stable places numbered 0 through 17 | EffectSlots, EffectClip, ShaftPictureOrder |
| burst | kind (Smoke or SmallExplosion), with whole-pixel room centre from B8 | EffectSlots |
| effect clip | a `types::program` program of one or more figure shows with `program::Frames` holds of 1 to 65,535 turns, followed by End | EffectClip |
| effect cursor | a `program::Cursor` with its show position and positive hold in turns | EffectClip, ShaftPictureOrder |
| pre-scroll view | `RoomPoint`, whole-pixel top left of the view before scrolling | ShaftActorDraw, EffectClip |
| draw view and effect shake | whole-pixel top left at draw and the room quake's signed whole-pixel displacement at draw | PictureWindow |
| figure request | visible figure identity and screen origin | ShaftPictureOrder |
| shaft picture opportunity | ordinary play or passage, with or without new room work and an overlay turn | ShaftPictureOpportunity |
| dust visit | offered or withheld on this cut | output to Appearance |
| body choice | elevator locked or unlocked as the room turn begins | ShaftPictureOrder |
| ordered picture | hold or prepare, with an ordered sequence of present contributions, each retaining its owner's draws | exact sprite writer |

An actor clock and the occupied slots are retained State. A continuation can restore the
two actor counts for each stable actor and the exact kind, centre and cursor of each occupied
slot. An empty slot has no retained effect. New rooms replace these clocks and slots at
placement. Unmodelled actor families and effect kinds require their own capabilities.

### ShaftActorDraw
- kind: mechanic.
- summary: an active visible overlay can leave the picture while it keeps rumbling, while a drawing visit for a mounted puff follows its turn.
- params: none.
- switch: Fixed.
- actor did not participate, or B8 supplies no shown figure → no draw visit [C-vent-clock-skip, C-vent-hidden-refresh].
- participating vent with a shown figure → visit its drawing. The projected origin can still miss the picture window [C-vent-clipped-spends, R-vent-first-left].
- participating overlay with a shown figure → visit its drawing only when the unprojected centre is within `−radius through 256 + radius` horizontally and `−8 through 248` vertically, relative to the pre-scroll view, endpoints included. Use wrapped signed 16-bit differences. It can continue participating, with no drawing visit, outside that window [C-overlay-left-edge, C-overlay-beyond, C-overlay-right-edge, C-overlay-right-beyond, C-overlay-top-edge, C-overlay-top-beyond, C-overlay-lower-edge, C-overlay-lower-beyond, R-overlay-leaves].
- checked: oracle and constructed.

### ActorShake
- kind: mechanic.
- summary: the overlay and its vents move left and right while the room refreshes their shake.
- params: none.
- switch: Fixed.
- place an actor → both counts start at zero [C-vent-clock-placement].
- each participating turn → add one to the actor count, wrapping after 65535. A turn without participation holds the count [C-vent-clock-wrap, C-vent-clock-skip, R-vent-first-left].
- a draw visit with shake remaining positive → use the updated count. Move the projected origin 1 px right when count modulo 4 is 0 or 1, or 1 px left when it is 2 or 3. Spend one shake turn even when this moved origin misses the picture window [C-vent-clock-wrap, C-vent-clipped-spends, R-vent-first-left, R-overlay-first-right].
- no draw visit or zero shake remaining → no shake is spent. A drawn actor with zero shake remaining has no horizontal shift [C-vent-clock-skip, C-vent-hidden-refresh, C-vent-unshaken].
- after drawing, a refresh on a participating turn → replace shake remaining with two, including when there was no draw visit. A turn without refresh keeps the remainder from drawing [C-vent-hidden-refresh, C-vent-clock-skip, R-vent-first-left].
- checked: oracle and constructed.

### EffectSlots
- kind: mechanic.
- summary: the shaft supplies stationary bursts to its room's slot pool.
- params: capacity 18, highest-free placement, descending turns.
- switch: Fixed.
- place the room's effect pool → create the shaft row of [PlaceInASlot](actor-slots.md#placeinaslot)
  [C-effects-empty].
- burst arrives → offer the requested kind and centre to PlaceInASlot, in arrival order
  before the burst pass. An admitted burst starts with its cursor before the first figure
  and a hold of one [C-effects-reuse, C-effects-full, R-effect-first].
- a held turn with no new work → hold the burst pass under
  [SlotsTakeTurns](actor-slots.md#slotstaketurns) [C-effects-hold, R-effect-hold].
- checked: oracle and constructed.

### EffectClip
- kind: mechanic.
- summary: a stationary burst plays once and disappears when it finishes or leaves the view.
- params: none. Clip figures and durations are content.
- switch: Fixed.
- a burst takes a turn under [SlotsTakeTurns](actor-slots.md#slotstaketurns) → compute its centre
  relative to the lifetime view in whole pixels with 16-bit wrapping. Either axis outside 0
  through 255 inclusive → the burst leaves, even if it has just arrived and could otherwise
  have a visible picture [C-effect-life-window, C-effects-reuse, R-effect-cut-off].
- inside that window on an advancing turn → take one turn of
  [TheScriptsRun](../world/world-blocks.md#thescriptsrun). Each show selects its figure for its
  content
  hold. The burst stays with the returned cursor, or leaves when the program ends
  [C-effect-first, C-effect-clip, R-effect-first, R-effect-change, R-effect-finishes].
- the effect runner disabled → hold the burst pass under SlotsTakeTurns
  [C-effects-hold, R-effect-hold].
- drawing → read the current show without spending its hold. A cursor before the first
  show supplies no figure [C-effect-waiting, R-effect-first].
- restore a saved pool against its mounted clips → keep empty slots empty. For each occupied
  slot, keep its kind and centre and admit either a cursor before the first show with hold
  one, or a cursor on a show with hold one through that show's content hold. Every admitted
  cursor has no repeat count. Refuse the pool if an occupied slot is before another row, on
  End or past the clip, waiting with a different hold, on a show with an excessive hold, or carrying
  a repeat count [mixed-slot admission witness]. A missing or zero hold cannot decode as a cursor,
  because its hold is a required `program::Frames`.
- checked: oracle and constructed. The mixed-slot admission witness restores a pool with
  waiting, showing and empty slots and checks its continuation against uninterrupted play.
  It also substitutes one malformed cursor at a time into an occupied slot and checks refusal.
  R-effect-hold projects an observed slot across a held cut without supplying clip content.
  C-effect-waiting and C-effect-clip exercise drawing and advancing, respectively.

### PictureWindow
- kind: mechanic.
- summary: a puff or burst near the edge can still show some sprite pieces.
- params: none.
- switch: Fixed.
- a shown vent → subtract the draw view from the mount and add B8's projected offset and its own horizontal shift. A showing effect → subtract the draw view from its centre and add the quake's effect displacement [C-vent-unshaken, R-vent-first-left, C-effect-picture-window, R-effect-first].
- compute these screen origins with 16-bit wrapping and read both axes as signed. Both axes in the range −128 through 383 inclusive → supply the figure and origin to exact drawing. Either axis outside → emit no figure. The draw window leaves lifetime and the spent vent shake as they stood [C-vent-clipped-spends, C-effect-picture-window, C-effect-picture-y-window, R-effect-cut-off].
- a visited overlay → subtract the draw view from its centre and add its horizontal shift. Supply its figure and origin to exact drawing using the overlay's ordinary sprite placement [C-overlay-left-edge, R-overlay-first-right].
- checked: oracle and constructed.

### ShaftPictureOpportunity
- kind: timing.
- summary: a fresh shaft turn prepares sprites. A suspended turn keeps the prepared picture.
- params: none.
- switch: Fixed.
- Ordinary play with new room work and an overlay turn, or passage with an overlay turn →
  prepare a new shaft picture even if the overlay supplies no visible figure
  [C-shaft-all-ordinary, C-shaft-passage, R-shaft-prepare].
- A new ordinary picture → offer the dust owner one ordinary drawing visit, including
  when the body flickers out. Passage gives no dust visit [C-shaft-empty, C-shaft-passage].
- Ordinary play without new room work, or either route without an overlay turn → hold the
  prepared picture. Request no composition, dust visit or draw-time shake spend or refresh
  [C-shaft-no-work, C-shaft-no-overlay-turn, R-shaft-publish].
- A held cut with publication due → the frame scheduler publishes the pending picture
  with no new drawing opportunity. Without a publication due, the displayed picture holds
  [R-shaft-prepare, R-shaft-publish, C-shaft-no-overlay-turn].
- checked: oracle and constructed.

### ShaftPictureOrder
- kind: output.
- summary: the shaft hands all its sprite contributions to one picture in a fixed order.
- params: none.
- switch: Fixed.
- Prepare an ordinary shaft picture → use the ordinary rows below. Take the standing body
  when the elevator was locked at the start of the turn. Use the ordinary body on the turn
  that reaches and locks it [C-shaft-all-ordinary, C-shaft-locked, R-shaft-ordinary,
  R-shaft-reach, R-shaft-locked].
- Prepare a passage shaft picture → use the passage rows below with the same body choice.
  The held body from `PassageBody` follows the vents even when flicker hides the ordinary body
  [C-shaft-passage, C-shaft-passage-flicker, R-shaft-passage-order].
- Omit absent contributions. An empty new picture is still a preparation. A held cut emits
  no new rows [C-shaft-empty, C-shaft-no-work, C-effect-waiting, C-effects-empty].
- checked: oracle and constructed.

#### Order that matters for the sprite budget

Draw list: these contributions are rows of [the sprite draw list](../game/sprite-draw-list.md), each
in its
layer of the play row (the stationary effects in `ActorShotsInFront`); the order between them is
that spec's.

These rows use [the sprite budget](../game/sprite-budget.md). Each contribution retains the
owner's placing, piece counts and within-row order. Stationary effects offer available figures
in decreasing stable slot order before composition [C-effects-order, R-effect-order]. The mounted
vents keep the population's order.

| Contribution, earliest first | Ordinary play | Passage | Within the row |
| --- | --- | --- | --- |
| countdown | when shown | absent | countdown owner's order |
| stationary effects | present figures | present figures | decreasing stable effect slot |
| shaft overlay | when drawn | when drawn | overlay figure |
| wall-jump dust | any placement from the dust visit | absent | dust owner's placement |
| Samus at the body opportunity | standing or ordinary | standing or ordinary | body owner's order |
| mounted vents | present figures | present figures | the population's order: the order the vents take their turns among the station's actors (boss-ceres-ridley's `ActorsTakeTurns`, §22.5's `PopulationPlaced`) |
| Samus's held body | absent | when supplied | held body owner's order |

The vents' order is seen: where two puffs overlap, the earlier vent's shows in front, and the
sprite budget's limits fall on the later one's pieces first. It is the order the vents take their
turns, so the picture reads it from the station's actors and needs no slot of its own
[C-effects-order, C-shaft-all-ordinary].
The body row omits the ordinary body when Appearance withholds it. The dust row carries
the horizontal-only placement from Appearance as well as a full sprite.
A horizontal-only placement takes no sprite slot [C-shaft-dust-horizontal]. The effect and
overlay rows cover [C-effects-order, R-effect-order]. The ordinary body and vent rows cover
[C-effects-order, R-vent-first-left]. The overlay turn can also supply platform lights on
preparation. Its tile updates retain their separate path.

### Order that matters

A running shaft turn uses the pre-scroll view for participation and effect lifetime. The
actors' turns can produce a burst. Accept it before advancing the effect pool. At drawing,
use the scrolled view, the newly advanced actor counts and effect figures, and the quake
offset for that draw. The room quake can refresh actors after drawing. A held turn
that only publishes a pending picture takes no actor, effect, drawing or refresh turns.

## Source references

- [src/clock.rs](../../../crates/clean/actors/src/clock.rs)
  - `ActorShake` (`ActorClock`, `ActorClock::advance`, `ActorClock::refresh`,
    `ActorClock::spend_shake`)
- [src/shaft.rs](../../../crates/clean/actors/src/shaft.rs)
  - `ActorShake` (`ActorDrawVisit::draw`)
  - `PictureWindow` (`ActorDrawVisit::draw`)
  - `ShaftActorDraw` (`ActorDrawVisit`, `ActorDrawVisit::schedule`)
- [src/effect.rs](../../../crates/clean/actors/src/effect.rs)
  - `EffectClip` (`ActiveEffect::advance`, `EffectClip`, `EffectFigures`,
    `EffectSlots::advance`, `EffectSlots::is_admitted_by`)
  - `EffectSlots` (`Burst`, `BurstKind`, `EffectSlots`, `EffectSlots::accept`)
  - `PictureWindow` (`EffectSlots::pictures`)
  - `ShaftPictureOrder` (`EffectSlots::pictures`)
- [src/shaft/picture.rs](../../../crates/clean/actors/src/shaft/picture.rs)
  - `EffectSlots` (`EffectSlot`)
  - `PictureWindow` (`FigureRequest`, `ScreenPoint::in_picture_window`)
  - `ShaftPictureOrder` (`FigureRequest`, `PlacementSlot`, `ShaftPictureOrder`)
