# The sprite draw list

Every sprite a frame shows starts as a request from the domain that wants it drawn: these
pieces, at this place, in this layer, with these colours. The draw list puts the frame's
requests in the frame's order, places each piece on the sprite plane, and hands each request to
the sprite budget, which decides which pieces fit.
[Vectors](../../scenarios/vectors/sprite-draw-list.toml).

## Header

Mechanisms: render::budget, render::piece, types::bounded

**The mechanism.** This is the draw list of MODEL §1 decision 43: one request type that every
drawing domain gives, one rule that orders a frame's requests across domains, and one rule that
counts them against the frame's sprite budget. Its area crate is `render`, in the module
`render::sprite` that the engine's design plans for sprite pieces and the counted draw
([shared mechanisms](cleanroom/MECHANISMS.md), #1161 and #1176). A drawing domain's
spec states its rows of this mechanism (its figures, its requests and their layer) and never a
second sequence of its own.

**What it receives.** Each producer gives `render::sprite::SpriteDrawRequest` for
one figure at one origin. The picture owner gives `render::sprite::SpriteFrameOrder`.
Each request carries the figure's placement and drawing choices.

- a `render::sprite::SpriteLayer` and its rank in that layer, `render::sprite::SpriteRank`;
- a `render::sprite::SpriteFigure`, with ordered `render::sprite::SpritePiece` values.
  Each piece has a `render::piece::PieceOffset` and one `render::sprite::SpriteLook`.
  The figure can also hold ordered `types::ContactBoxOffsets` (to add) as content;
- its origin `types::Pair<i16>`, `render::sprite::SpriteColours` and
  `render::sprite::SpriteArtBase` (to add);
- `render::budget::Placing`, `render::sprite::SpriteClip`, and an optional
  `render::sprite::SpriteWindow` at the origin.

A simple request takes layer, figure, origin and placing, and defaults to rank zero,
own colours, zero art base, plane-wrapping coordinates and no origin window.
Callers may supply the stated alternatives explicitly [C-request-defaults]. The owning
engine supplies `render::budget::Rules` for the picture. The cursor from
`render::budget::SlotsUsed` belongs to this budget and may go back to zero on a wrap.

**What it gives.** The whole-frame builder returns `render::sprite::SpriteFrame` with
ordered writes, outcomes in original input order and the budget's cleanup directive,
`Option<render::budget::HiddenSlots>`. The publisher can read whether any draw was refused
from the frame's outcomes before applying its writes. A successful append
(`render::sprite::SpriteContribution`) supplies ordered writes, outcomes and the next
`render::budget::SlotsUsed`. A failed append (`render::sprite::SpriteContributionRefused`)
reports its reason and the trial outcomes when the input cursor was valid. A write
(`render::sprite::SpritePlacedPiece`) contains its `render::sprite::SpriteRequestIndex`
and `render::sprite::SpritePieceIndex`, its `render::budget::Placement`, its
`render::sprite::SpriteDecodedPlace`, its drawing mode and its resolved
`render::sprite::SpriteLook`. The decoded place supplies the position for encoding.
`Sunk` retains its plane column. The ordinary placement view keeps the last
ordinary-slot write at each surviving point in ascending slot order. An empty
frame still supplies its cleanup if published.

**Decision 44.** Which pieces take room, lose room, or survive cleanup can change
the picture a player sees. Render owns those effects, including how an out-of-view
parked or sunk piece still uses its slot. The exact publisher owns settings and the
carried table. A publication can hide the entire table after a wrap even though that
picture spent every slot. A cut with no publication keeps the displayed table.
Use `SpriteDecodedPlace` for the projected piece and the published table for exact
final column and size, including carried settings.

**Leaves to others.** Which figures a domain draws, where, in which layer, with which colours,
placing, clip and window, and the order of its own requests within a layer, are the drawing
domain's: its spec states them as rows here. Which order list a frame uses is the frame owner's.
Which slot each piece takes, and what a full table does, are the
[sprite budget](sprite-budget.md)'s; this spec cites its entries and never restates them. The
colours a colour row holds are [render::palette](cleanroom/MECHANISMS.md#shared-mechanisms)'s.
Writing the placed pieces into the console's sprite memory is encoding, and how the screen
layers a sprite over the backgrounds by its priority is the renderer's.

**Replaces.** `game::intent::SpriteDraw`, `game::intent::SpritePiece` and
`game::intent::Placing`; the order in which game hands each domain's draws to
`NmiBatch::draw_sprites`; game's per-domain conversions of placed pieces; and, once its callers
move, `render::budget::picture_draws`, which splits a figure's lone pieces out (it stays while
game still calls it). Each drawing domain's
own piece, figure, request, order and clip types go when its round moves it onto this list
(Rows to come).

**Notation.** `p = (px, py)` is a request's place, `(dx, dy)` a piece's offset, `o = py mod 256`
the place's row within a block of 256 rows. `mod` is the nonnegative remainder, `|` the
bitwise or of two numbers, and a signed 16-bit result is the number from −32,768 to 32,767
equal to it mod 65,536.

## Memory and boundary

The draw list keeps no State of its own between frames. Within a frame it steps the budget's
slots used, which the budget's spec lists as State. Vectors spell the two sinking clips
`sinks` and `sinks_with_column_carry` and record admission and publication checks as
`Yes` or `No`.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| a piece's offset | `PieceOffset`: x −256 to 255 px, y −128 to 127 px, from the figure's place | `SpritePiecesWrap`, `SpritePiecesLeftOut`, `SpritePiecesPark`, `SpritePiecesSink` |
| a piece's size | `SpriteSize`: `Small` or `Large`, passed through | `SpritePiecesSink`, output |
| a piece's picture | `SpritePicture`: 0 to 511, the picture in the frame's sprite art | `SpriteColoursOfAPiece`, output |
| a piece's colour row | `SpriteColourRow`: 0 to 7, one of the screen's eight sprite colour rows | `SpriteColoursOfAPiece`, output |
| a piece's priority | `SpritePriority`: 0 to 3, how far forward of the background layers it shows | `SpriteColoursOfAPiece`, output |
| a piece's flips | `types::Flip`: none, across, down or both | `SpriteColoursOfAPiece`, output |
| a figure | `SpriteFigure`: 0 to 65,535 pieces in order and ordered local contact boxes, content | drawing reads the pieces; `SpriteFigureContent` |
| a figure's local contact box | `types::ContactBoxOffsets`: signed 16-bit left, top, right and bottom in whole px from its room origin, with ordered edges | contact readers, `SpriteFigureContent` |
| the original source | `SpriteRequestIndex` in the caller's slice and `SpritePieceIndex` in the figure, zero-based | outcome and write provenance |
| an offered request's result | `render::sprite::SpriteRequestOutcome`: `MissingLayer`, `OutsideWindow`, or admitted piece counts | output, publication |
| a request's place | `Pair<i16>`: x and y, −32,768 to 32,767 px on the sprite plane | every placing entry |
| a request's layer | `SpriteLayer`: one member of the list below | `SpriteLayersInFrameOrder` |
| a request's rank | `SpriteRank`: 0 to 255 | `SpriteLayersInFrameOrder` |
| a request's colours | `SpriteColours`: `Own`, `Replaced(r)` or `Joined(r)`, `r` a colour row | `SpriteColoursOfAPiece` |
| a request's art base | `SpriteArtBase`, 0 to 511, the picture adjustment; 0 leaves the look unchanged | `SpriteArtBaseCarries` |
| a request's placing | the budget's `Placing`: `Wrapping`, `Capped` or `Lone` | `SpriteRequestsCountAgainstTheBudget` |
| a span | `render::sprite::SpriteSpan`: two inclusive signed `i16` endpoints, first at most last | `SpriteWindow`, `SpriteClip::LeavesOut` |
| a request's clip | `SpriteClip`: `Wraps`, `LeavesOut(SpriteSpan)`, `Parks`, `Sinks` or `SinksWithColumnCarry` | the clip entries |
| a request's window | `SpriteWindow`: a row `SpriteSpan` and an optional column `SpriteSpan`; the request can omit the window entirely | `SpriteWindowKeepsTheRequest` |
| the frame's order | `SpriteFrameOrder`: an explicit list of layers, each at most once (a list naming one twice cannot be built), front first | `SpriteLayersInFrameOrder` |
| a placed piece's column | 0 to 511, the sprite plane's column; columns 256 to 511 sit left of the screen | output |
| a placed piece's row | 0 to 255, the sprite plane's row; rows 224 to 255 sit above the screen | output |
| the frame | `SpriteFrame`: ordered writes, outcomes in original input order, hide range | output |

`SpriteLayer` has these members, named by what they draw; their order in a frame is only ever
the frame's `SpriteFrameOrder`:

- `Countdown`: the escape's countdown;
- `ActorsDuringTurns`: what an actor draws during its own turn, before the frame's drawing;
- `Effects`: short-lived effect pictures, such as dust and smoke;
- `Bursts`: her bombs and her shots' bursts;
- `ActorShotsInFront` and `ActorShotsBehind`: actors' shots, in front of Samus or behind her;
- `Actors(n)`: the actors at depth `n`, 0 to 7, as each actor's content gives it;
- `Samus` and `SamusShots`: her picture, and her shots';
- `ActorsLast`: what an actor draws after every other actor;
- `HeldSamus`: her picture as a passage holds it;
- `SceneObjects`: a screen's own pictures outside play.

## Where a request's pieces go

A request is kept or dropped whole by its window, then each piece is placed by the request's
clip. A piece has an ordinary plane point, is parked or sunk while still spending a
slot, or is left out and spends no slot. The picture's surviving ordinary points
are read after cleanup.

### SpriteWindowKeepsTheRequest

- kind: mechanic.
- summary: a figure whose place is outside its window is not drawn at all.
- params: the request's window.
- switch: none.
- No window, any place → the request is kept [C-window-none].
- A window, `py` from `a` to `b` and, where it bounds columns, `px` from `c` to `d` → kept
  [C-window-inside, C-window-at-the-edges].
- A window, `py` below `a` or above `b` → the request is listed as dropped, draws nothing and
  takes no slot; the next request draws as if it were absent [C-window-rows-outside,
  C-window-takes-no-slot].
- A window that bounds columns, `py` inside and `px` below `c` or above `d` → as above
  [C-window-columns-outside].
- `SpriteSpan` construction and Serde deserialization accept ordered inclusive
  `i16` endpoints, including equal bounds. A missing, inverted or out-of-range
  endpoint pair refuses deserialization. An absent column span leaves columns open.
  Invalid supplied row or column endpoints refuse the window [C-span-admission].
- An admitted origin with a translated piece outside the window → the piece
  still follows the piece clip. An excluded origin with a piece that would reach
  inside → the request is dropped [C-outcomes-keep-source].
- checked: constructed (C-window-none, C-window-inside, C-window-at-the-edges,
  C-window-rows-outside, C-window-takes-no-slot, C-window-columns-outside,
  C-discovery-cinematic-window-and-parking, C-span-admission, C-outcomes-keep-source).

### SpritePiecesWrap

- kind: mechanic.
- summary: a wrapping figure's pieces go where their offsets put them, around the sprite plane's
  edges.
- params: none.
- switch: none.
- `Wraps`, a piece → shown at column `(px + dx) mod 512`, row `(py + dy) mod 256`
  [C-wraps, C-wraps-around, C-order-layers, C-window-at-the-edges].
- checked: constructed (C-wraps, C-wraps-around, C-order-layers, C-window-at-the-edges).

### SpritePiecesLeftOut

- kind: mechanic.
- summary: a figure cut at a band of rows loses the pieces outside it, and they take no slot.
- params: the clip's rows `a` to `b`.
- switch: none.
- `LeavesOut` takes a checked `SpriteSpan`. Serde refuses the clip when its supplied
  span is malformed [C-span-admission].
- `LeavesOut(a to b)`, a piece with `r = py + dy` as a signed 16-bit number from `a` to `b` →
  shown at column `(px + dx) mod 512`, row `r mod 256` [C-leaves-out, C-leaves-out-wraps-the-row].
- The same, `r` below `a` or above `b` → left out [C-leaves-out, C-leaves-out-wraps-the-row].
- Every piece left out → no piece of the request is placed, it takes no slot, and the next
  request takes the slot it would have taken [C-leaves-out-all].
- checked: constructed (C-leaves-out, C-leaves-out-wraps-the-row, C-leaves-out-all,
  C-span-admission).

### SpritePiecesPark

- kind: mechanic and quirk.
- summary: a piece that would show off the screen's rows is parked out of sight and keeps its
  slot; a figure placed below the screen can show a piece across its top edge.
- params: the screen's rows shown, 32 rows above it and its 224; the parking place, column 384
  and row 224.
- switch: none.
- `Parks`, `py` from 0 to 255, `py + dy` from −32 to 223 → shown at column `(px + dx) mod 512`,
  row `(py + dy) mod 256` [C-parks-on-screen, C-parks-at-the-switch, C-window-inside].
- `Parks`, `py` from 0 to 255, `py + dy` below −32 or above 223 → parked: column 384, row 224
  [C-parks-on-screen, C-parks-at-the-switch].
- `Parks`, `py` below 0 or above 255, `o + dy` at least 224 or below −32 → shown at column
  `(px + dx) mod 512`, row `(o + dy) mod 256` [C-parks-from-below, C-parks-from-above,
  C-parks-from-far-below, C-parks-at-the-switch].
- The same, `o + dy` from −32 to 223 → parked [C-parks-from-below, C-parks-from-above,
  C-parks-at-the-switch].
- So a figure placed from 256 to 382 rows down shows a piece that reaches row 480 or more at
  that row less 512, across the screen's top edge [C-parks-from-below]; one placed farther down
  shows its pieces by `o` alone [C-parks-from-far-below].
- checked: constructed (C-parks-on-screen, C-parks-from-below, C-parks-from-above,
  C-parks-from-far-below, C-parks-at-the-switch, C-window-inside,
  C-discovery-cinematic-window-and-parking).

### SpritePiecesSink

- kind: mechanic and quirk.
- summary: a piece that would show off the plane's rows sinks to a row below the screen and
  keeps its column and its slot; with the column's carry, a piece whose column runs past the
  plane's left end shows one row lower.
- params: the sinking row, 240.
- switch: none.
- The carry `k`: for `SinksWithColumnCarry`, `k = 1` for a large piece when
  `(px mod 65,536) + (dx mod 512) ≥ 32,768`, and for a small one when it is at least 65,536;
  else `k = 0`. For `Sinks`, `k = 0` [C-sinks-carry, C-sinks-carry-sinks,
  C-sinks-without-the-carry].
- Either sinking clip, `py` from 0 to 255, `s = py + dy + k` from 0 to 255 → shown at column
  `(px + dx) mod 512`, row `s` [C-sinks-on-screen, C-sinks-carry, C-sinks-at-the-switch].
- The same, `s` below 0 or above 255 → sunk: column `(px + dx) mod 512`, row 240
  [C-sinks-on-screen, C-sinks-carry-sinks, C-sinks-at-the-switch].
- Either sinking clip, `py` below 0 or above 255, `s = o + dy + k`: `dy` at least 0 and `s` at
  least 256,
  or `dy` below 0 and `s` below 0 → shown at column `(px + dx) mod 512`, row `s mod 256`
  [C-sinks-from-below, C-sinks-from-above, C-sinks-at-the-switch].
- The same, otherwise → sunk [C-sinks-from-below, C-sinks-from-above, C-sinks-at-the-switch].
- checked: constructed (C-sinks-on-screen, C-sinks-from-below, C-sinks-from-above,
  C-sinks-carry, C-sinks-carry-sinks, C-sinks-without-the-carry, C-sinks-at-the-switch).

## What a piece looks like

### SpriteColoursOfAPiece

- kind: mechanic.
- summary: a piece takes its own colour row, the request's row in its place, or the two joined.
- params: the request's colours.
- switch: none.
- `Own` → the piece's row (after `SpriteArtBaseCarries`) [C-colours-own].
- `Replaced(r)` → row `r` after the art-base carry [C-colours-replaced,
  C-art-base-before-replaced-colour].
- `Joined(r)` → row `q | r`, `q` the piece's row after `SpriteArtBaseCarries`; where `q` and `r`
  share a bit it counts once, so row 3 joined with 2 is 3 [C-colours-joined,
  C-colours-joined-overlaps, C-art-base-carries].
- Its size, priority and flips are the piece's own (after `SpriteArtBaseCarries`) whatever the
  colours [C-piece-passes-through].
- checked: constructed (C-colours-own, C-colours-replaced, C-colours-joined,
  C-colours-joined-overlaps, C-piece-passes-through, C-art-base-carries,
  C-art-base-before-replaced-colour).

### SpriteArtBaseCarries

- kind: mechanic and quirk.
- summary: a request's art base moves each piece's picture along the art; one moved past the last
  picture comes round to the first and changes the piece's own colour row.
- params: the request's art base `b`.
- switch: none.
- A piece's picture `t`, `t + b` at most 511 → picture `t + b`, the rest unchanged
  [C-art-base].
- `t + b` at least 512 → picture `t + b − 512`, and the piece's own row goes up by one; from 7 it
  goes to 0 and the priority goes up by one; from priority 3 it goes to 0 and the flips go up by
  one in the order none, across, down, both; from both they go to none
  [C-art-base-carries, C-art-base-carries-on, C-art-base-before-replaced-colour].
- checked: constructed (C-art-base, C-art-base-carries, C-art-base-carries-on,
  C-art-base-before-replaced-colour).

## The frame's list

### SpriteLayersInFrameOrder

- kind: mechanic.
- summary: a frame draws its requests layer by layer in the frame's order, and within a layer by
  rank.
- params: the frame's order.
- switch: none.
- Two requests in different layers, both on the frame's order → the one whose layer comes first
  in the order is drawn first, whatever order they were given in [C-order-layers,
  C-order-swapped, C-order-gameplay, C-overflow-capped-loses-the-last-layer].
- Two requests in one layer, different ranks → the lower rank is drawn first [C-order-rank].
- Two requests in one layer and one rank → in the order they were given [C-order-as-given].
- A request whose layer is absent from the frame order → report the request in input
  order and skip its window and placements. It takes no slot
  [C-order-layer-not-listed].
- The order list admits each layer at most once. A single-layer owner names that
  layer directly. Bringing in another owner means supplying the intended shared
  order [C-append-call-order].
- checked: constructed (C-order-layers, C-order-swapped, C-order-rank, C-order-as-given,
  C-order-layer-not-listed, C-order-gameplay, C-overflow-capped-loses-the-last-layer,
  C-append-call-order).

### SpriteRequestsCountAgainstTheBudget

- kind: mechanic.
- summary: each drawn request is one draw for the sprite budget, counting the pieces it keeps.
- params: the budget's rules.
- switch: none.
- The frame begins → the budget's `FrameBeginsEmpty` [C-frame-begins-empty].
- A kept request, `Wrapping` or `Capped`, `n` pieces after the clip (parked and sunk pieces
  count, pieces left out don't) → one draw of `n` pieces with that placing, its pieces given
  the budget's placements in their order: `WrappingDrawTakesTheNextSlots`, `WrappingDrawWraps`,
  `CappedDrawStopsWhenFull`, `PastTheEndLandsBeyond` [C-count-parked-takes-a-slot,
  C-overflow-capped-loses-the-last-layer, C-overflow-wrapping-covers-the-first,
  C-leaves-out-all].
- A kept request, `Lone`, `n` pieces after the clip → `n` lone draws, one per piece in order
  (`LoneSpriteTakesTheNextSlot`, `PastTheEndLandsBeyond`) [C-count-lone-each-piece,
  C-count-lone-past-the-end]. Its final settings are the encoder's rule.
- A draw the budget refuses (`PastTheReachRefused`) → that draw places nothing, its
  request records all refused pieces, and the frame tries the next draw. A partly
  admitted lone run still writes its admitted prefix
  [C-count-refused, C-count-refused-each-draw, C-append-outcome].
- The frame's drawing ends → the budget's `LeftoverSlotsShowNothing`
  [C-frame-begins-empty, C-overflow-wrapping-covers-the-first, C-count-lone-past-the-end].
- checked: constructed (C-frame-begins-empty, C-count-parked-takes-a-slot,
  C-count-lone-each-piece, C-count-lone-past-the-end, C-count-refused,
  C-count-refused-each-draw, C-overflow-capped-loses-the-last-layer,
  C-overflow-wrapping-covers-the-first, C-leaves-out-all, C-append-outcome).

### SpriteRequestOutcomes

- kind: output.
- summary: the picture reports how far each offer got, including offers with no writes.
- params: none.
- switch: none.
- A missing layer → `MissingLayer`; its origin and pieces are unexamined. A present
  layer with an excluded origin → `OutsideWindow`; its pieces are unexamined. Each
  takes no slot [C-order-layer-not-listed, C-outcomes-keep-source].
- An admitted origin → counts for pieces left out by the clip, pieces written
  (ordinary and beyond, including parked and sunk), pieces capped out and pieces
  refused by the budget. These mutually exclusive counts sum to the authored piece
  count. An empty figure has four zero counts. A fully clipped nonempty figure has
  a positive clip count and no writes. A fully capped nonempty figure has a positive
  capped count and no writes [C-outcomes-keep-source, C-overflow-capped-loses-the-last-layer,
  C-count-refused-each-draw].
- Written pieces retain both their input request ordinal and their original piece
  ordinal before clip omissions. Outcomes are in input order; writes remain in
  draw order. A scene's compact report of admitted figures keeps the original ordinal
  on each listed figure. An admitted figure may have no writes or surviving points
  [C-outcomes-keep-source, C-visible-overwrite-and-cleanup].
- checked: constructed (C-order-layer-not-listed, C-outcomes-keep-source,
  C-overflow-capped-loses-the-last-layer, C-count-refused-each-draw,
  C-visible-overwrite-and-cleanup).

### SpriteFrameShowsEachPiece

- kind: output.
- summary: a finished plan gives every accepted write and one view of its surviving ordinary
  points.
- params: none.
- switch: none.
- A piece the budget places → one write carrying original source, budget destination,
  place, mode and resolved look [C-piece-passes-through, C-count-lone-past-the-end].
- An ordinary place at column `c` and row `r` → decoded at `(c, r)` through row 223, or
  `(c, r - 256)` from row 224. Decoded `Point` columns are plane columns 0 through 511.
  `Parked` and `Sunk` retain their meaning even when an ordinary point has the same
  position for encoding [C-wraps-around, C-placed-decoding-distinguishes-parking,
  C-placed-decoding-distinguishes-sinking].
- For the finished plan's ordinary placement view → find the last write to each
  ordinary slot, remove slots in the final hide range, and give the remaining `Point`
  writes in ascending slot order. A parked or sunk write can replace an earlier
  point, and a hidden slot can have been written this frame. Beyond settings writes
  contribute no points. This view identifies the places the plan left standing before
  settings and raster clipping. Its look is the last write's look
  [C-visible-overwrite-and-cleanup, C-visible-parking-overwrites-point,
  C-overflow-wrapping-covers-the-first,
  C-overflow-wrapping-fills-exactly].
- A whole-frame budget refusal → keep its accepted writes, request outcomes and
  final cleanup directive available for inspection, with the budget refusal exposed
  to publication. See [SpritePicturePublication](#spritepicturepublication) for the
  publisher's result [C-frame-with-refusal].
- The directive uses the selected budget's slots. An empty frame under a 256-slot
  budget gives a directive to hide slots 0 through 255. The reference budget
  gives a directive to hide slots 0 through 127
  [C-frame-expanded-cleanup, C-frame-empty-plan].
- checked: constructed (C-piece-passes-through, C-count-lone-past-the-end, C-wraps-around,
  C-placed-decoding-distinguishes-parking, C-placed-decoding-distinguishes-sinking,
  C-visible-overwrite-and-cleanup, C-visible-parking-overwrites-point,
  C-overflow-wrapping-covers-the-first, C-overflow-wrapping-fills-exactly,
  C-discovery-cinematic-window-and-parking, C-frame-with-refusal,
  C-frame-expanded-cleanup, C-frame-empty-plan).

## Order that matters

The order decides two things a player sees. Where two sprites overlap, the one placed in the
lower slot shows in front, so a layer earlier in the order is in front of a later one. And when
a frame wants more sprites than the table holds, the budget's placings decide who loses: a
`Capped` request loses its last pieces, so the requests latest in the order lose theirs first
[C-overflow-capped-loses-the-last-layer]; a `Wrapping` request runs on over the first slots, so
the requests earliest in the order are covered and, once the frame ends, hidden
[C-overflow-wrapping-covers-the-first]; a `Lone` piece past the table's end changes sixteen
sprites' size and place instead ([PastTheEndLandsBeyond](sprite-budget.md#pasttheendlandsbeyond))
[C-count-lone-past-the-end]. A request's figure, place and colours are fixed when the domain
gives it, so what it read then (a view before or after the scroll) is the domain's rule.

Each frame's owner gives its frame's order as one of these rows, front first; the frame owners'
specs cite them. The recorded witnesses are named in First domains and rows to come.

| Frame | Its order |
| --- | --- |
| play in a room | `ActorsDuringTurns`, `Countdown`, `Effects`, `Bursts`, `ActorShotsInFront`, `Actors(0)`, `Actors(1)`, `Actors(2)`, `Samus`, `SamusShots`, `Actors(3)`, `Actors(4)`, `Actors(5)`, `ActorShotsBehind`, `Actors(6)`, `Actors(7)`, `ActorsLast` |
| play as the station's elevator takes her, and its blackout (unwitnessed, below) | `Countdown`, `ActorsDuringTurns`, `Effects`, `Bursts`, `ActorShotsInFront`, `Actors(0)`, `Actors(1)`, `Actors(2)`, `Samus`, `SamusShots`, `Actors(3)`, `Actors(4)`, `Actors(5)`, `ActorShotsBehind`, `Actors(6)`, `Actors(7)`, `ActorsLast` |
| a passage between rooms | `ActorsDuringTurns`, `Effects`, `Bursts`, `ActorShotsInFront`, `Actors(0)`, `Actors(1)`, `Actors(2)`, `Samus`, `SamusShots`, `Actors(3)`, `Actors(4)`, `Actors(5)`, `ActorShotsBehind`, `Actors(6)`, `Actors(7)`, `ActorsLast`, `HeldSamus`, `Countdown` |
| a played intro scene, the scene first | `SceneObjects`, `Samus`, `SamusShots` |
| a played intro scene, Samus first | `Samus`, `SamusShots`, `SceneObjects` |
| a played intro scene, Samus hidden | `SceneObjects` |
| a scene-only picture | `SceneObjects` |

Unwitnessed: the elevator and blackout row. No recorded frame shows its countdown, and the
countdown may be drawn there twice in one frame, which a list naming each layer once cannot
express. The row is confirmed or changed before the countdown or the blackout moves.

## Figure content

### SpriteFigureContent

- kind: mechanic.
- summary: an imported figure carries its drawing pieces and any touch geometry at
  their shared origin.
- params: ordered pieces and contact boxes from content.
- switch: none.
- A simple figure → ordered pieces and zero or more ordered contact boxes. Each
  piece has an offset and `SpriteLook`. Each box has signed left, top, right and
  bottom in whole pixels from that figure's origin. Accept equal bounds and refuse
  either inverted axis. A box can exist with no pieces, and pieces can exist with
  no box [C-figure-content].
- A multipart producer's look → an ordered list of parts. Each part has a signed whole-pixel
  `Pair<i16>` offset from the look's origin and one simple `SpriteFigure`. Its
  pieces and contact boxes are local to that part. Preserve part order and the
  order of its pieces and boxes. The producer offers the parts at their own origins,
  using the draw and contact rules of its domain [C-figure-content,
  C-multipart-part-order].
- A look replacement for a figure key → replace that figure's ordered pieces.
  Base content owns the key, part anchors and contact boxes. A change to the
  sprite art or a drawing exclusion leaves the gameplay geometry available
  [C-figure-content].
- checked: constructed (C-figure-content, C-multipart-part-order).

The compact vector table writes a piece as `{ x, y, picture }`, with `size = "small"`,
`row = 0`, `priority = 0` and `flip = "none"` unless specified. `count = n` expands one
row into `n` equal pieces. Imported content carries a checked offset and a complete
look. The compact notation belongs to the vectors.

## First domains and rows to come

**Scenes on the list.** The first round moved [the flight to the station](screens-flight.md) and
[the station's explosion](screens-explosion.md) onto it. Each already holds its own copy of this
list's parts: the parking clip, a rows test, capped draws and a fixed order of its sprites, all
in one crate. Each frame uses `SceneObjects` alone. The flight's overflow is recorded
(sprite-budget R-flight-full and R-flight-full-second). Their rows:

| Row | The flight | The explosion |
| --- | --- | --- |
| frame's order | `SceneObjects` alone | `SceneObjects` alone |
| requests | one per placed kind, with the vortex's currently selected figure | once pictures are placed, one per drawing: the large asteroids, each live burst showing a picture, the small asteroids, the background's current drawing |
| figure | the kind's look | the drawing's pieces |
| layer | `SceneObjects` | `SceneObjects` |
| rank | its place in the flight's order: rushing stars 0, large asteroids 1, station 2, small asteroids 3, vortex 4, distant stars 5 | large asteroids 0; every burst 1, given in the bursts' front-to-back order; small asteroids 2; background 3 |
| place | the sprite's place in whole px: the whole part of each of x and y, read as a signed 16-bit number | the drawing's place in whole px: an asteroid field's whole-px x and imported row, a burst's whole-px x and y, the background's imported place; each already a signed 16-bit number |
| window | rows −128 to 382, any column | none |
| clip | `Parks` | `Parks`; its rows stay 0 to 255, because the explosion refuses a step that would place a drawing outside them, so only the near arms apply |
| placing | `Capped` | `Capped` |
| colours and art base | `Replaced(r)`, `r` the kind's colour row from the flight's `SpriteColourRows`; art base 0 | `Replaced(r)`, `r` the drawing's colour row from content: the asteroids', the burst track's or the background's picture colours; art base 0 |

Flight's admitted figure list follows the listed origin rule, keeping each
request's original ordinal for the join to its outcome and writes. Each domain
reads piece placement from `SpriteDecodedPlace`. A budget that loses a whole
admitted figure still reports its admitted reference and its capped count.

Flight derives ranks from its one order list. Explosion gives equal rank to all
bursts and retains their order as offered. The two scene models accept the
owning picture's `render::budget::Rules` as scene configuration at the same
model boundary. Unfinished cuts leave the published table and the scene State as
they stood. The scene-owned explosion report carries its ordered drawing
descriptions and optional `SpriteFrame`; a held cut carries the evaluated
descriptions for observation and offers no new frame. See
[SceneDrawOrder](screens-explosion.md#scenedraworder) for its origin refusals.

**Consumer rows.** Their owner rounds keep the producer's timing and placement.

| Domain | Its rows |
| --- | --- |
| [screens-discovery](screens-discovery.md) | `SceneObjects`, the frame's order chosen each frame from the three played intro scene rows; its real art and one invented room contribution already reach the scoped production compositor. The consumer round makes the scene the owner of its ordered publication and checks the live room contribution |
| [screens-zebes](screens-zebes.md), [screens-flashback](screens-flashback.md), [screens-intro](screens-intro.md) | `SceneObjects`; the flashback's ranks are its draw ranks, the intro's caret ranks ahead of the discovery |
| [interface-hud](interface-hud.md) | `Countdown`, `Wraps`, `Capped`, `Replaced(5)` |
| [samus-appearance](samus-appearance.md) | `Samus` and `HeldSamus`, `Wraps`, own colours: the upper and lower halves `Wrapping` at their projected art origin, the chest piece `Lone` at its unrotated origin. Use the authored figures at those origins when this consumer moves. |
| [weapons-projectiles](weapons-projectiles.md) | `SamusShots` and `Bursts`, `Wraps`, own colours |
| [boss-ceres-ridley](boss-ceres-ridley.md) | `ActorsDuringTurns` (the early draws, `LeavesOut` rows 0 to 223), his actor depth (the body, `SinksWithColumnCarry`, as each part origin is admitted by [BodyParts](boss-ceres-ridley.md#bodyparts)), `ActorsLast` (the late draws; the door `Parks` and `Capped` at a row 0 through 255); witnessed by its RP-order vectors |
| [enemy-interactions](enemy-interactions.md) | the shaft's picture: the stationary effects in `ActorShotsInFront`, the overlay and the vents at their actor depths, joined colours and art base; the [vent's same keyed figure](boss-ceres-ridley.md#puffreach) supplies pieces and local boxes; witnessed by the shaft's indexed actor picture |
| [screens-blackout](screens-blackout.md) | the countdown and her held picture in the passage's order |

## Appending to a picture already being prepared

### SpriteOwnersShareTheNextSlot

- kind: mechanic.
- summary: each owner's contribution starts at the place the previous contribution left in the
  same sprite picture. The owner of the picture chooses when it starts, the order in which
  contributions arrive and when the picture is ready to publish.
- params: the sprite budget's rules.
- switch: none.
- A contribution arrives while a picture is being prepared → count its pieces
  with `SpriteRequestsCountAgainstTheBudget` from the current cursor. A successful
  contribution reports its ordered writes, request outcomes and next cursor.
  The earlier contribution's cursor establishes its starting place
  [C-append-shared-wrap, C-append-capped-prefix, C-append-call-order].
- Layers and ranks order the requests within a single call. For global layer
  and rank priority, give one combined slice. For ordered preparation steps,
  give consecutive contributions, each with its own local identities. Caller
  order wins across calls. Each owner keeps its own report when joining results
  [C-append-call-order].
- A contribution with no written pieces → return an empty write list and the
  incoming cursor [C-append-capped-prefix, C-append-empty].
- A draw in an owner contribution is refused → the contribution fails atomically:
  report its trial outcomes, offer no writes or cursor advance, and keep prior
  successful contributions. The budget refusal is `render::budget::PastTheReach`
  [C-append-budget-refusal, C-append-outcome].
- A valid wrapping draw at cursor 128 in a 128-slot table can plan a `Beyond(0)`
  write for the publisher to assess. In the contribution starting at 127, return
  the ordinary write at `Slot(127)` followed by `Beyond(0)` and a next cursor of 1
  [C-append-destination-refusal].
- Restore a cursor from zero through the selected budget's reach, inclusive.
  A restore or append past that reach is invalid, including an empty append.
  A cursor equal to reach is valid and the budget handles exhaustion there.
  Apply the same check on finishing. Keep that picture's budget through every
  append and its finish. These checked boundaries leave the raw budget operations'
  existing behavior intact
  [C-append-cursor-admission].
- A ready plan supplies `LeftoverSlotsShowNothing` once at the final cursor
  [C-append-shared-wrap, C-append-empty].
- checked: constructed (C-append-shared-wrap, C-append-capped-prefix, C-append-empty,
  C-append-budget-refusal, C-append-destination-refusal, C-append-beyond-settings,
  C-append-carried-settings, C-append-outcome, C-append-cursor-admission,
  C-append-call-order, C-append-lone-keeps-settings, C-append-lone-beyond-uses-low-fields).

### SpritePicturePublication

- kind: output.
- summary: the exact publisher applies the ordered writes and final cleanup to sprite memory.
- params: the plan, destination table and carried slot settings.
- switch: none.
- `game::exact` validates the whole plan before applying any writes or preclear.
  A refused frame, an unencodable destination or a cleanup directive beyond the
  exact table's slots refuses publication and preserves
  the prepared table, cursor and displayed table. In the rejected append the
  cursor remains 127 [C-publish-frame-refusal, C-publish-destination-refusal,
  C-publish-expanded-cleanup-refusal].
- The exact publisher prepares fresh settings or carries existing
  settings as the picture's producer requires. Ordinary writes join the
  slot's settings and replace its position within the half-plane, row and
  look. An explicitly reset group of owned slots starts its own settings at
  zero and retains settings for other slots. Beyond writes replace the
  affected settings group. Lone writes contribute no size or half-plane
  settings. These rules apply at publication, with the same budget results
  [C-publish-shared-wrap, C-publish-beyond-settings, C-publish-carried-settings,
  C-publish-lone-keeps-settings, C-publish-lone-beyond-uses-low-fields].
- Apply cleanup after the ordered writes, changing only the hidden slots' rows.
  The final encoded column and size take their values from the packed settings.
  A fresh empty plan clears the settings and hides every slot when published.
  A cut without publication keeps the displayed table
  [C-publish-shared-wrap, C-publish-empty, C-publish-overwrite-and-cleanup,
  C-hold-empty-plan].
- checked: constructed (C-publish-frame-refusal, C-publish-destination-refusal,
  C-publish-expanded-cleanup-refusal,
  C-publish-shared-wrap, C-publish-beyond-settings, C-publish-carried-settings,
  C-publish-lone-keeps-settings, C-publish-lone-beyond-uses-low-fields,
  C-publish-empty, C-publish-overwrite-and-cleanup, C-hold-empty-plan).
