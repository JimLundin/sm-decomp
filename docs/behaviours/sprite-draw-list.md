# The sprite draw list

Every sprite a frame shows starts as a request from the domain that wants it drawn: these
pieces, at this place, in this layer, with these colours. The draw list puts the frame's
requests in the frame's order, places each piece on the sprite plane, and hands each request to
the sprite budget, which decides which pieces fit.
[Vectors](../../scenarios/vectors/sprite-draw-list.toml).

## Header

Mechanisms: render::budget, render::piece

**The mechanism.** This is the draw list of MODEL §1 decision 43: one request type that every
drawing domain gives, one rule that orders a frame's requests across domains, and one rule that
counts them against the frame's sprite budget. Its area crate is `render`, in the module
`render::sprite` that the engine's design plans for sprite pieces and the counted draw
([shared mechanisms](cleanroom/MECHANISMS.md), #1161 and #1176). A drawing domain's
spec states its rows of this mechanism (its figures, its requests and their layer) and never a
second sequence of its own.

**Round 2 first seam (#1440).** Render shares one look between kept and placed pieces.
Figure pieces keep their compatible flat representation and project the look from those
fields. The encoder takes placed pieces with decoded place, drawing mode and ordered
budget destinations, then applies the hide range. Render reports requests whose layer
is missing. `SpriteSpan::new` accepts inclusive ordered bounds and refuses inverted
bounds, including for windows and row clips. Equal bounds form a one-point span.

**What it receives.** Each drawing domain gives `render::sprite::SpriteDrawRequest`, one per
figure it wants drawn this frame. The frame's owner gives `render::sprite::SpriteFrameOrder`,
the frame's layers in drawing order. Each request names the following:

- its layer, `render::sprite::SpriteLayer`, and its rank in the layer,
  `render::sprite::SpriteRank`;
- its figure, `render::sprite::SpriteFigure`: its ordered `render::sprite::SpritePiece` values
  with `render::piece::PieceOffset`, size `render::sprite::SpriteSize`, picture
  `render::sprite::SpritePicture`, colour row `render::sprite::SpriteColourRow`, priority over
  the background `render::sprite::SpritePriority` and flips `types::Flip`;
- its place, `types::Pair<i16>`;
- its colours, `render::sprite::SpriteColours`, and its art base, currently a `SpritePicture`;
- its placing, `render::budget::Placing`;
- its clip, `render::sprite::SpriteClip`, and its optional window,
  `render::sprite::SpriteWindow`.

**Deferred interface work.** Figure pieces will store `SpriteLook` alongside the offset.
Span fields and deserialization will enforce the same ordered bounds as the constructor.
A request constructor will default to own colours, zero art base and no window. Its
shape remains open pending an interface with at most four arguments. A distinct
`render::sprite::SpriteArtBase` and separate `Sinks` and `SinksWithColumnCarry` public variants
remain planned. The current sink variant takes a column-carry option.

It reads the sprite budget's rules `render::budget::Rules` (landed) and steps its slots used,
`render::budget::SlotsUsed` (landed). Whether a request holds its figure by value or by
reference is the implementer's.

**What it gives.** `render::sprite::SpriteFrame` gives ordered placed writes, reported
requests and the budget's end-of-frame hide range. Each `render::sprite::SpritePlacedPiece`
carries its request identity, budget destination, place, drawing mode and resolved
`SpriteLook`. The look holds size,
picture, colour row, priority and flips. The encoder receives the placed piece directly.

**Decision 44.** Scenes own their figures and the conditions and order in which they offer
them. The 128-entry table, encoded parking and sinking coordinates, and shrink cleanup
belong at the render edge. Parking and sinking can change which later pieces fit. A wrap
or shrink changes which pieces remain after cleanup. The render edge preserves those
effects with ordered writes and a hide range. Cleanup hides the tail in the table already
held by the encoder. The column within its half-plane and appearance still reflect its last
ordinary write.
An empty publication hides the whole table, and a cut without a publication retains it.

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
slots used, which the budget's spec lists as State.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| a piece's offset | `PieceOffset`: x −256 to 255 px, y −128 to 127 px, from the figure's place | `SpritePiecesWrap`, `SpritePiecesLeftOut`, `SpritePiecesPark`, `SpritePiecesSink` |
| a piece's size | `SpriteSize`: `Small` or `Large`, passed through | `SpritePiecesSink`, output |
| a piece's picture | `SpritePicture`: 0 to 511, the picture in the frame's sprite art | `SpriteColoursOfAPiece`, output |
| a piece's colour row | `SpriteColourRow`: 0 to 7, one of the screen's eight sprite colour rows | `SpriteColoursOfAPiece`, output |
| a piece's priority | `SpritePriority`: 0 to 3, how far forward of the background layers it shows | `SpriteColoursOfAPiece`, output |
| a piece's flips | `types::Flip`: none, across, down or both | `SpriteColoursOfAPiece`, output |
| a figure | `SpriteFigure`: 0 to 65,535 pieces in order, content | every entry |
| a request's place | `Pair<i16>`: x and y, −32,768 to 32,767 px on the sprite plane | every placing entry |
| a request's layer | `SpriteLayer`: one member of the list below | `SpriteLayersInFrameOrder` |
| a request's rank | `SpriteRank`: 0 to 255 | `SpriteLayersInFrameOrder` |
| a request's colours | `SpriteColours`: `Own`, `Replaced(r)` or `Joined(r)`, `r` a colour row | `SpriteColoursOfAPiece` |
| a request's art base | `SpritePicture`, 0 to 511, added to each piece's picture; 0 for none | `SpriteArtBaseCarries` |
| a request's placing | the budget's `Placing`: `Wrapping`, `Capped` or `Lone` | `SpriteRequestsCountAgainstTheBudget` |
| a request's clip | `SpriteClip`: `Wraps`, `LeavesOut(rows a to b)`, `Parks`, `Sinks` with its column-carry option | the clip entries |
| a request's window | `SpriteWindow`: rows `a` to `b`, and columns `c` to `d` or any column, each bound −32,768 to 32,767 with the first at most the second; or none | `SpriteWindowKeepsTheRequest` |
| the frame's order | `SpriteFrameOrder`: an explicit list of layers, each at most once (a list naming one twice cannot be built), front first | `SpriteLayersInFrameOrder` |
| a placed piece's column | 0 to 511, the sprite plane's column; columns 256 to 511 sit left of the screen | output |
| a placed piece's row | 0 to 255, the sprite plane's row; rows 224 to 255 sit above the screen | output |
| the frame | `SpriteFrame`: placed writes, missing-layer requests, window-dropped requests, unshown counts, refused draws, hide range | output |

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
clip. A piece is shown at a column and a row, parked or sunk (shown nowhere on the screen but
taking its slot), or left out (taking no slot).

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
- checked: constructed (C-window-none, C-window-inside, C-window-at-the-edges,
  C-window-rows-outside, C-window-takes-no-slot, C-window-columns-outside,
  C-discovery-cinematic-window-and-parking).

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
- `LeavesOut(a to b)`, a piece with `r = py + dy` as a signed 16-bit number from `a` to `b` →
  shown at column `(px + dx) mod 512`, row `r mod 256` [C-leaves-out, C-leaves-out-wraps-the-row].
- The same, `r` below `a` or above `b` → left out [C-leaves-out, C-leaves-out-wraps-the-row].
- Every piece left out → no piece of the request is placed, it takes no slot, and the next
  request takes the slot it would have taken [C-leaves-out-all].
- checked: constructed (C-leaves-out, C-leaves-out-wraps-the-row, C-leaves-out-all).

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
- The carry `k`: with the column's carry, `k = 1` for a large piece when
  `(px mod 65,536) + (dx mod 512) ≥ 32,768`, and for a small one when it is at least 65,536;
  else `k = 0`. Without it, `k = 0` [C-sinks-carry, C-sinks-carry-sinks,
  C-sinks-without-the-carry].
- `Sinks`, `py` from 0 to 255, `s = py + dy + k` from 0 to 255 → shown at column
  `(px + dx) mod 512`, row `s` [C-sinks-on-screen, C-sinks-carry, C-sinks-at-the-switch].
- The same, `s` below 0 or above 255 → sunk: column `(px + dx) mod 512`, row 240
  [C-sinks-on-screen, C-sinks-carry-sinks, C-sinks-at-the-switch].
- `Sinks`, `py` below 0 or above 255, `s = o + dy + k`: `dy` at least 0 and `s` at least 256,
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
- `Replaced(r)` → row `r` [C-colours-replaced].
- `Joined(r)` → row `q | r`, `q` the piece's row after `SpriteArtBaseCarries`; where `q` and `r`
  share a bit it counts once, so row 3 joined with 2 is 3 [C-colours-joined,
  C-colours-joined-overlaps, C-art-base-carries].
- Its size, priority and flips are the piece's own (after `SpriteArtBaseCarries`) whatever the
  colours [C-piece-passes-through].
- checked: constructed (C-colours-own, C-colours-replaced, C-colours-joined,
  C-colours-joined-overlaps, C-piece-passes-through, C-art-base-carries).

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
  [C-art-base-carries, C-art-base-carries-on].
- checked: constructed (C-art-base, C-art-base-carries, C-art-base-carries-on).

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
- checked: constructed (C-order-layers, C-order-swapped, C-order-rank, C-order-as-given,
  C-order-layer-not-listed, C-order-gameplay, C-overflow-capped-loses-the-last-layer).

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
  C-count-lone-past-the-end]. Unwitnessed: what a lone piece past the table's end does with a
  column from 256 to 511 or a large size; no vector gives one.
- A draw the budget refuses (`PastTheReachRefused`) → that draw places nothing, the request is
  listed as refused once for that draw, so a `Lone` request is listed once per refused piece,
  and the frame goes on with the next draw [C-count-refused, C-count-refused-each-draw].
- The frame's drawing ends → the budget's `LeftoverSlotsShowNothing` [C-frame-begins-empty,
  C-overflow-wrapping-covers-the-first, C-count-lone-past-the-end].
- checked: constructed (C-frame-begins-empty, C-count-parked-takes-a-slot,
  C-count-lone-each-piece, C-count-lone-past-the-end, C-count-refused,
  C-count-refused-each-draw, C-overflow-capped-loses-the-last-layer,
  C-overflow-wrapping-covers-the-first, C-leaves-out-all).

### SpriteFrameShowsEachPiece

- kind: output.
- summary: the frame gives each placed write with its destination, place and resolved look,
  followed by cleanup.
- params: none.
- switch: none.
- A piece the budget places → one write carrying its request, budget destination, place
  and resolved look [C-piece-passes-through, C-count-lone-past-the-end].
- An ordinary place at plane column `c` and row `r` → decoded at `(c, r)` through row 223, or
  `(c, r − 256)` from row 224. The decoded `Point` column stays in 0 through 511, including
  when a negative x wraps to the left half of the plane [C-wraps-around]. Parking and
  sinking describe how clipping placed the piece, even when their encoded position equals
  an ordinary place. Actual visibility also depends on encoding and frame cleanup
  [C-placed-decoding-distinguishes-parking, C-placed-decoding-distinguishes-sinking].
- A piece the budget leaves unshown → no write; its request's unshown count says how many
  [C-overflow-capped-loses-the-last-layer].
- Multiple writes to one destination → the last ordinary write supplies the column within
  its half-plane, row, picture, colour, priority and flips. The exact encoder also preserves
  the combined size and horizontal extension settings of its writes in their exact
  order, including effects of beyond-table writes. A lone draw contributes neither
  setting. Preserve its mode separately from its look, so the encoder can apply the
  lone rule without converting the paint information. Apply the hide range after
  all writes, even when it covers a destination written this frame. The ordered write list
  can include pieces that the final frame does not show
  [C-overflow-wrapping-covers-the-first, C-overflow-wrapping-fills-exactly]. The vectors
  project the provenance of ordinary low writes outside the hide range from that stream.
- Missing-layer and window-dropped lists use input order. Unshown and refused draws use
  frame order. Refused lone draws are reported once per refused piece.
- checked: constructed (C-piece-passes-through, C-count-lone-past-the-end, C-wraps-around,
  C-placed-decoding-distinguishes-parking, C-placed-decoding-distinguishes-sinking,
  C-overflow-capped-loses-the-last-layer,
  C-overflow-wrapping-covers-the-first, C-overflow-wrapping-fills-exactly,
  C-discovery-cinematic-window-and-parking).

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
| any other screen | `SceneObjects` |

Unwitnessed: the elevator and blackout row. No recorded frame shows its countdown, and the
countdown may be drawn there twice in one frame, which a list naming each layer once cannot
express. The row is confirmed or changed before the countdown or the blackout moves.

## The piece table

A figure is content: an ordered list of pieces, imported from the player's game and replaceable
by a look pack (engine §3). Each piece is one row:

| Field | Values |
| --- | --- |
| offset | x −256 to 255, y −128 to 127 |
| size | small or large |
| picture | 0 to 511 |
| colour row | 0 to 7 |
| priority | 0 to 3 |
| flips | none, across, down or both |

The vectors write a piece as `{ x, y, picture }`, with `size = "small"`, `row = 0`,
`priority = 0` and `flip = "none"` unless given, and `count = n` for `n` equal pieces in a row.

## First domains and rows to come

**First: screens-flight and screens-explosion.** The implementer round that builds this
mechanism moves [the flight to the station](screens-flight.md) and
[the station's explosion](screens-explosion.md) onto it. Each already holds its own copy of this
list's parts: the parking clip, a rows test, capped draws and a fixed order of its sprites, all
in one crate. Neither needs another
domain's requests, because each frame is `SceneObjects` alone. The flight's overflow is recorded
(sprite-budget R-flight-full and R-flight-full-second). Their rows:

| Row | The flight | The explosion |
| --- | --- | --- |
| frame's order | any other screen: `SceneObjects` | any other screen: `SceneObjects` |
| requests | one per sprite drawn: each kind placed, the vortex with the figure its program shows | once pictures are placed, one per drawing: the large asteroids, each live burst showing a picture, the small asteroids, the background's current drawing |
| figure | the kind's look | the drawing's pieces |
| layer | `SceneObjects` | `SceneObjects` |
| rank | its place in the flight's order: rushing stars 0, large asteroids 1, station 2, small asteroids 3, vortex 4, distant stars 5 | large asteroids 0; every burst 1, given in the bursts' front-to-back order; small asteroids 2; background 3 |
| place | the sprite's place in whole px: the whole part of each of x and y, read as a signed 16-bit number | the drawing's place in whole px: an asteroid field's whole-px x and imported row, a burst's whole-px x and y, the background's imported place; each already a signed 16-bit number |
| window | rows −128 to 382, any column | none |
| clip | `Parks` | `Parks`; its rows stay 0 to 255, because the explosion refuses a step that would place a drawing outside them, so only the near arms apply |
| placing | `Capped` | `Capped` |
| colours and art base | `Replaced(r)`, `r` the kind's colour row from the flight's content (a per-kind colour row, to add); art base 0 | `Replaced(r)`, `r` the drawing's colour row from content: the asteroids', the burst track's or the background's picture colours; art base 0 |

Both domains' vectors stay unchanged. The flight's sprites drawn are its requests less those the
frame lists as dropped, so a sprite left out by its rows is told apart from one whose look has no
pieces. A domain reads its own pieces through the decoded place of `SpriteFrameShowsEachPiece`.
The budget draws each reports are one `Capped` draw per request with at least one piece, in the
frame's order. A request with no pieces places nothing and takes no slot, as each domain's
vectors have it. Under these rows the list's `Parks` and window arms give each domain's stated
pieces: the flight's `PiecesArePlaced` and `OutOfRangeSpritesAreLeftOut`, and the explosion's
`SceneDrawOrder`. Both scenes replace each piece's colour row with the drawing's own; no vector
of either domain checks a piece's colour row.

The flight's look and the explosion's drawing hold only piece offsets today. Each becomes a
`SpriteFigure`. Both domains' vectors give only offsets, so their tests fill each vector piece's
other fields with the defaults: picture 0, small, row 0, priority 0, no flips. The explosion
keeps its drawing's name beside the figure, since its vectors name drawings. Filling the real
pieces from the player's game is the importer's, outside the round.

**Deferred scene interface follow-through.** Flight uses its display order to derive rank. Finished
flight and explosion picture reports own their ordered draw descriptions and sprite frame.
An unfinished cut supplies no new frame. Verification reads the model's descriptions from
the same report; it does not build them again. Both scenes receive sprite budget rules at the
same boundary. The single-layer order is named for the scene objects it contains. The
flight's horizontal motion names describe its plane behavior. The existing explosion
validation and the flight window remain in force pending a separate decision about
out-of-band origins.

**Rows to come**, each its domain's round or repair lane, and each a pointer in its spec:

| Domain | Its rows |
| --- | --- |
| [screens-discovery](screens-discovery.md) | `SceneObjects`, the frame's order chosen each frame from the three played intro scene rows; its figures and rows stated when it moves; Samus's requests come from her domain or, until it moves, from game. Its recorded order vectors witness the selected order. `C-discovery-scene-first-shares-budget` is a constructed shared-list check. Live publication and its order-fault witness belong to the consumer round |
| [screens-zebes](screens-zebes.md), [screens-flashback](screens-flashback.md), [screens-intro](screens-intro.md) | `SceneObjects`; the flashback's ranks are its draw ranks, the intro's caret ranks ahead of the discovery |
| [interface-hud](interface-hud.md) | `Countdown`, `Wraps`, `Capped`, `Replaced(5)` |
| [samus-appearance](samus-appearance.md) | `Samus` and `HeldSamus`, `Wraps`, own colours: the upper and lower halves `Wrapping`, the chest piece `Lone` |
| [weapons-projectiles](weapons-projectiles.md) | `SamusShots` and `Bursts`, `Wraps`, own colours |
| [boss-ceres-ridley](boss-ceres-ridley.md) | `ActorsDuringTurns` (the early draws, `LeavesOut` rows 0 to 223), his actor depth (the body, `Sinks` with the column's carry, parts windowed −128 to 383; unwitnessed: whether his body's carry counts a large piece as this spec's carry does), `ActorsLast` (the late draws; the door `Parks` and `Capped`, to confirm before it moves that its places' rows stay 0 to 255, or `Parks` gets a variant); witnessed by its RP-order vectors |
| [enemy-interactions](enemy-interactions.md) | the shaft's picture: the stationary effects in `ActorShotsInFront`, the overlay and the vents at their actor depths, joined colours and art base; witnessed by its R-shaft and R-effect order vectors |
| [screens-blackout](screens-blackout.md) | the countdown and her held picture in the passage's order |

## Appending to a picture already being prepared (#1440 proposal)

### SpriteOwnersShareTheNextSlot

- kind: mechanic.
- summary: each owner's contribution starts at the place the previous contribution left in the
  same sprite picture. The owner of the picture chooses when it starts, the order in which
  contributions arrive and when the picture is ready to publish.
- params: the sprite budget's rules.
- switch: none.
- A contribution arrives while a picture is being prepared → count its kept pieces with
  `SpriteRequestsCountAgainstTheBudget` from the current `render::budget::SlotsUsed`. Return its
  ordered writes and the next cursor. Its writes may reach a destination already written in this
  picture. Its order is relative to the contributions already placed. A contribution that offers
  several ranked requests may use `SpriteLayersInFrameOrder` within that group
  [C-append-shared-wrap, C-append-capped-prefix].
- A contribution is empty, wholly dropped or wholly capped out → no writes. The prior cursor and
  display settings remain [C-append-capped-prefix, C-append-empty].
- An owner contribution requires an encodable group and any draw or destination in that group is
  refused → report the refusal without committing any writes or cursor advance for that group.
  Keep the preceding successful contributions. The whole-frame list's reporting of individual
  refused draws remains as in `SpriteRequestsCountAgainstTheBudget`
  [C-append-budget-refusal, C-append-destination-refusal].
- At the render edge, apply the contribution's writes in order to the current table. An ordinary
  write replaces the slot's low entry and joins its existing column and size settings with the
  new settings. A write beyond the slots replaces its destination settings group. A picture
  preparation that uses fresh settings clears them at the start. A preparation that reuses
  settings can replace the settings for its own written slots while retaining every other
  slot's settings [C-append-shared-wrap, C-append-beyond-settings, C-append-carried-settings].
- A picture is ready to publish → apply `LeftoverSlotsShowNothing` once at the final cursor.
  Cleanup changes only the hidden slots' rows. A cut without a publication keeps the displayed
  table [C-append-shared-wrap, C-append-empty].
- checked: constructed (C-append-shared-wrap, C-append-capped-prefix, C-append-empty,
  C-append-budget-refusal, C-append-destination-refusal, C-append-beyond-settings,
  C-append-carried-settings).
