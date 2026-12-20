# The sprite budget

Mechanisms: render::budget

A frame shows at most a table's worth of sprites. Each picture drawn in the frame takes the
table's next slots, and what happens at the table's end decides which sprites a crowded frame
loses. [Vectors](../../scenarios/vectors/sprite-budget.toml).

## Header

**Scope.** Where each sprite a frame draws goes in the frame's sprite table, in the order the
frame draws them: the next free slot, the table's start again, past the table's end, or nowhere.
It also says which slots show nothing once the frame's drawing ends. It replaces the engine's
own rule for the table's slot count: the wrap at the table's end, the lone sprite lost on a
full table and the picture that stops when the table fills.

**Reads.** The caller supplies the frame's draws in the order the frame makes them. Each draw is
a `Draw`: a picture with its placing and its count of pieces, or one lone sprite. The drawing
domains (Samus's look, her shots, the enemies, the bosses, the HUD, the scenes) own what each
picture shows, where its pieces are, the order of their pieces, the order of the frame's draws
and which placing each picture uses.

**Leaves to others.** Each piece's place on the screen, its picture, palette, priority, flips
and size, and their clipping to the screen, belong to [the sprite draw list](sprite-draw-list.md)
and the rows the picture's domain states there. Turning a placed
piece into the console's sprite memory, the hidden slots included, is encoding and stays with
the engine. The domain shows nothing itself; it gives each piece's slot.

Draw list: [the sprite draw list](sprite-draw-list.md) hands this domain each frame's draws, in the
frame's order.

A producer that rejects a sprite after starting to place it (a splash, or a shot's
trail, found outside the picture) still writes its horizontal place into the next slot
without taking it. That write is the producer's. It finds the slot from the slots used so far,
`u`, which it reads as State: below `S` it is `Slot(u)`, which a later draw or the frame's end
covers. From `S` on, a splash's write lands in the table's size settings at `Beyond(u - S)`,
its horizontal place and then 0; a trail checks for a full table first and writes nothing there.

**Notation.** `n` is a draw's count of pieces, `u` the cursor for the next draw, `S` the
table's slots
(the `slots` rule), `R = S + S div 16` the table's reach. `div` is whole-number division and
`mod` the nonnegative remainder.

## Memory and boundary

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| cursor `u` | next destination for the selected table, `render::budget::SlotsUsed`; checked restore admits 0 to `R` inclusive | every entry |
| a draw | `Draw`: `Wrapping(n)` or `Capped(n)`, a picture of `n` pieces, or `Lone`, one sprite by itself with no count | the draw's entry |
| placing | `Placing`: `Wrapping` (a picture that runs on from the table's start), `Capped` (a picture that stops at the table's end), `Lone` (one sprite by itself) | the draw's entry |
| pieces `n` | a picture's whole count of pieces, 0 to 65,535; a `Lone` draw is one sprite | the draw's entry |
| a piece's placement | `render::budget::Placement`: `Slot(s)`, `s` from 0 to `S - 1`; `Beyond(k)`, `k` from 0 to `S div 16 - 1` | output |
| unshown | count of a draw's last pieces placed nowhere | output |
| hidden slots | `Option<render::budget::HiddenSlots>`: the slots from `u` to `S - 1` that show nothing this frame, or none | output |

`Placing`, `Draw` and the piece count are shared types: the drawing domains name them, since
each chooses its pictures' placing and hands this domain its draws. The State `SlotsUsed` is
shared too, since the producers in Leaves to others read it. `Placement`, the unshown count and
the hidden slots are this domain's own.

`u` is State. A caller carries and restores it with the current table's rule. Its valid
range is 0 to `R`, inclusive. A wrap can lower it, including to 0 after an exact fill.
A value from `S + 1` to `R` arises only after pieces past the table's end. The
[draw list's append boundary](sprite-draw-list.md#spriteownerssharethenextslot)
uses checked restore, append and finish to distinguish invalid cursor input
from reaching a valid exhausted cursor. Raw `draw` and `finish_frame` retain
their existing behavior for callers that supply a cursor directly.

A draw gives its pieces' placements in their order, then its unshown count. `Beyond(k)`: the
piece is not shown as a sprite. It lands in the table's size settings instead, at position `k`,
which holds the size and far-right placement of the sprites in slots `16k` to `16k + 15`, so
those sixteen sprites can change size or move. A refused step gives no placement and leaves `u`
as it was.

## Where a frame's sprites go

### FrameBeginsEmpty

- kind: mechanic
- summary: each frame begins with every slot free.
- params: none
- switch: fixed
- A frame begins, any `u` → `u = 0` [C-begin, C-begin-past-the-end, R-flight-stars,
  R-flight-full, R-flight-full-second].
- checked: oracle (R-flight-stars, R-flight-full, R-flight-full-second).

### WrappingDrawTakesTheNextSlots

- kind: mechanic
- summary: a picture's pieces take the next free slots, one each, in their order.
- params: the table's slots `S` (`slots`, a multiple of 16 from 16 to 1,024, reference 128)
- switch: parameter
- `Wrapping`, `n` of 0, any `u` → no placement, `u` unchanged [C-wrapping-empty,
  C-wrapping-empty-past-the-reach].
- `Wrapping`, `n` at least 1, `u + n` at most `S - 1` → piece `i` (from 0) at `Slot(u + i)`;
  `u = u + n` [C-wrapping, C-wrapping-in-turn, C-wrapping-to-the-last, A-16-wrapping,
  A-256-does-not-wrap].
- checked: constructed (C-wrapping, C-wrapping-in-turn, C-wrapping-empty, C-wrapping-to-the-last,
  C-wrapping-empty-past-the-reach), with the adjusted tables (A-16-wrapping, A-256-does-not-wrap).

### WrappingDrawWraps

- kind: quirk
- summary: a picture that runs past the table's last slot goes on from the first, over the
  frame's first sprites, and the frame then shows only what came after the wrap.
- params: the table's slots `S` of `WrappingDrawTakesTheNextSlots`
- switch: parameter
- `Wrapping`, `n` at least 1, `u` at most `S - 1`, `u + n` at least `S` → piece `i` at
  `Slot((u + i) mod S)`; `u = (u + n) mod S` [C-wrap-exactly, C-wrap-past,
  C-wrap-longer-than-the-table, A-16-wraps].
- A picture that ends exactly on the table's last slot leaves `u = 0`, so the frame's end hides
  every slot and the frame shows no sprites [C-wrap-exactly-shows-none]. One that runs past it
  leaves only the wrapped pieces showing [C-wrap-past-shows-two].
- checked: constructed (C-wrap-exactly, C-wrap-past, C-wrap-longer-than-the-table,
  C-wrap-exactly-shows-none, C-wrap-past-shows-two), with the adjusted table (A-16-wraps); no
  recorded frame wraps.

### CappedDrawStopsWhenFull

- kind: mechanic
- summary: a capped picture fills the table and loses its pieces that don't fit.
- params: the table's slots `S` of `WrappingDrawTakesTheNextSlots`
- switch: parameter
- `Capped`, `n` of 0, any `u` → no placement, `u` unchanged [C-capped-empty].
- `Capped`, `n` at least 1, `u` at most `S - 1` → let `k = min(n, S - u)`; piece `i` below `k`
  at `Slot(u + i)`; unshown `n - k`; `u = u + k` [R-flight-stars, R-flight-full,
  R-flight-full-second, R-door-early, R-door-busy, R-door-shaking, C-capped-fills-exactly,
  C-capped-stops, C-capped-then-wrapping, A-16-capped, A-256-capped].
- `Capped`, `n` at least 1, `u` at least `S` → no placement; unshown `n`; `u` unchanged
  [C-capped-on-a-full-table, C-capped-past-the-end, C-capped-past-the-reach].
- checked: oracle (R-flight-stars, R-flight-full, R-flight-full-second, R-door-early,
  R-door-busy, R-door-shaking); original only for the other cases.

### LoneSpriteTakesTheNextSlot

- kind: mechanic
- summary: a sprite placed by itself takes the next free slot.
- params: the table's slots `S` of `WrappingDrawTakesTheNextSlots`
- switch: parameter
- `Lone`, `u` at most `S - 1` → `Slot(u)`; `u = u + 1` [C-lone, C-lone-in-the-last-slot,
  C-wrapping-in-turn, C-lone-sprites-past-the-end, A-16-lone, A-256-lone-not-refused].
- checked: constructed (C-lone, C-lone-in-the-last-slot, C-lone-sprites-past-the-end,
  C-wrapping-in-turn), with the adjusted tables (A-16-lone, A-256-lone-not-refused).

## Past the table's end

### PastTheEndLandsBeyond

- kind: quirk
- summary: a sprite placed once the table is full is not shown, and changes the size or
  placement of sixteen of the frame's sprites instead.
- params: the table's slots `S` of `WrappingDrawTakesTheNextSlots`
- switch: parameter
- `Lone`, `u` from `S` to `R - 1` → `Beyond(u - S)`; `u = u + 1` [C-lone-past-the-end,
  C-lone-at-the-reach, C-lone-sprites-past-the-end, A-16-lone-past-the-end,
  A-256-lone-at-the-reach].
- `Wrapping`, `n` at least 1, `u` from `S` to `R - 1` → piece 0 at `Beyond(u - S)`; piece `i`
  from 1 at `Slot((u + i) mod S)`; `u = (u + n) mod S` [C-wrapping-on-a-full-table,
  C-wrapping-past-the-end, C-wrapping-at-the-reach, C-capped-then-wrapping,
  A-16-wrapping-past-the-end].
- checked: constructed (C-lone-past-the-end, C-lone-at-the-reach, C-lone-sprites-past-the-end,
  C-wrapping-on-a-full-table, C-wrapping-past-the-end, C-wrapping-at-the-reach,
  C-capped-then-wrapping), with the adjusted tables (A-16-lone-past-the-end,
  A-16-wrapping-past-the-end, A-256-lone-at-the-reach); no recorded frame fills the table before a
  lone sprite or a wrapping picture.

### PastTheReachRefused

- kind: output
- summary: a sprite past the table's reach is refused, since the original's would land outside
  the sprite table.
- params: the table's slots `S` of `WrappingDrawTakesTheNextSlots`
- switch: parameter
- `Lone`, or `Wrapping` with `n` at least 1, `u` of `R` → refused; `u` unchanged
  [C-lone-refused, C-wrapping-refused, A-16-lone-refused].
- `Capped`, or `Wrapping` with `n` of 0, `u` of `R` → as their own entries, never refused
  [C-capped-past-the-reach, C-wrapping-empty-past-the-reach].
- checked: constructed (C-lone-refused, C-wrapping-refused, C-wrapping-empty-past-the-reach,
  C-capped-past-the-reach), with the adjusted table (A-16-lone-refused).

## What a frame shows

### LeftoverSlotsShowNothing

- kind: mechanic
- summary: when a frame's drawing ends, the slots it didn't reach show nothing, and the next
  frame starts from the first slot.
- params: the table's slots `S` of `WrappingDrawTakesTheNextSlots`
- switch: parameter
- The frame's drawing ends, `u` at most `S - 1` → slots `u` to `S - 1` show nothing; `u = 0`
  [R-flight-stars, C-finish-empty, C-finish, C-finish-one-left, C-wrap-exactly-shows-none,
  C-wrap-past-shows-two, A-16-finish, A-256-finish].
- The frame's drawing ends, `u` at least `S` → no slot hidden; `u = 0` [R-flight-full,
  R-flight-full-second, C-finish-full, C-finish-past-the-end, C-lone-sprites-past-the-end,
  A-16-finish-full].
- checked: oracle (R-flight-stars, R-flight-full, R-flight-full-second); original only for the
  other counts.

## Order that matters

A draw's placements depend on every draw before it in the same frame, so the caller makes the
frame's draws in the order the frame draws them, and the frame's end comes after its last draw.
A picture drawn later in a crowded frame loses its pieces first under `Capped`, and overwrites
the frame's first sprites under `Wrapping`.

## Source references

- [clean/render/src/budget/frame.rs](../../crates/clean/render/src/budget/frame.rs)
  - `CappedDrawStopsWhenFull` (`Drawn::unshown`, `capped`)
  - `FrameBeginsEmpty` (`begin_frame`)
  - `LeftoverSlotsShowNothing` (`finish_frame`)
  - `LoneSpriteTakesTheNextSlot` (`lone`)
  - `PastTheEndLandsBeyond` (`lone`, `wrapping`)
  - `PastTheReachRefused` (`PastTheReach`, `draw`)
  - `WrappingDrawTakesTheNextSlots` (`wrapping`)
  - `WrappingDrawWraps` (`wrapping`)
- [clean/render/src/budget/table.rs](../../crates/clean/render/src/budget/table.rs)
  - `PastTheEndLandsBeyond` (`Placement::Beyond`, `SLOTS_PER_SETTING`)
  - `PastTheReachRefused` (`TableSize::reach`)
  - `WrappingDrawTakesTheNextSlots` (`LARGEST_TABLE`, `REFERENCE_SLOTS`, `SMALLEST_TABLE`)
  - `WrappingDrawWraps` (`TableSize::reaches_the_end`, `TableSize::wrapped`)
- [clean/render/src/budget/draws.rs](../../crates/clean/render/src/budget/draws.rs)
  - `CappedDrawStopsWhenFull` (`Placing::Capped`)
  - `FrameBeginsEmpty` (`SlotsUsed::NONE`)
  - `LoneSpriteTakesTheNextSlot` (`Placing::Lone`)
  - `WrappingDrawWraps` (`Placing::Wrapping`)
- [game/src/production/sprite_budget.rs](../../crates/game/src/production/sprite_budget.rs)
  - `FrameBeginsEmpty` (`NmiBatch::restart_sprites`)
  - `LeftoverSlotsShowNothing` (`NmiBatch::finalise_oam`)
  - `WrappingDrawWraps` (`NmiBatch::reaches_the_table_end`)
