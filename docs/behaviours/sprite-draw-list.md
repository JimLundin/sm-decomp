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
([engine §2](../architecture/engine.md#2-the-mechanisms), #1161 and #1176). A drawing domain's
spec states its rows of this mechanism (its figures, its requests and their layer) and never a
second sequence of its own.

**What it receives.** Each drawing domain gives `render::sprite::SpriteDrawRequest` (to add), one
per figure it wants drawn this frame. The frame's owner gives `render::sprite::SpriteFrameOrder`
(to add), the frame's layers in drawing order. Each request names the following, every type in
`render` and every one to add unless it says landed:

- its layer, `render::sprite::SpriteLayer` (to add), and its rank in the layer,
  `render::sprite::SpriteRank` (to add);
- its figure, `render::sprite::SpriteFigure` (to add): its pieces in order, each a
  `render::sprite::SpritePiece` (to add) with its offset `render::piece::PieceOffset` (landed),
  its size `render::sprite::SpriteSize` (to add), its picture `render::sprite::SpritePicture`
  (to add), its colour row `render::sprite::SpriteColourRow` (to add), its priority over the
  background `render::sprite::SpritePriority` (to add) and its flips `types::Flip` (landed);
- its place, `types::Pair<i16>` (landed);
- its colours, `render::sprite::SpriteColours` (to add), and its art base, a `SpritePicture`;
- its placing, `render::budget::Placing` (landed);
- its clip, `render::sprite::SpriteClip` (to add), and its window,
  `render::sprite::SpriteWindow` (to add), or none.

It reads the sprite budget's rules `render::budget::Rules` (landed) and steps its slots used,
`render::budget::SlotsUsed` (landed).

**What it gives.** `render::sprite::SpriteFrame` (to add): each placed piece in the order the
frame places it, with its placement `render::budget::Placement` (landed), its column, row, size,
picture, colour row, priority and flips; each request's unshown count; the requests refused; and
the slots that show nothing once the frame's drawing ends. The engine's sprite encoder writes it.

**Leaves to others.** Which figures a domain draws, where, in which layer, with which colours,
placing, clip and window, and the order of its own requests within a layer, are the drawing
domain's: its spec states them as rows here. Which order list a frame uses is the frame owner's.
Which slot each piece takes, and what a full table does, are the
[sprite budget](sprite-budget.md)'s; this spec cites its entries and never restates them. The
colours a colour row holds are [render::palette](../cleanroom/MECHANISMS.md#shared-mechanisms)'s.
Writing the placed pieces into the console's sprite memory is encoding, and how the screen
layers a sprite over the backgrounds by its priority is the renderer's.

**Replaces.** `game::intent::SpriteDraw`, `game::intent::SpritePiece` and
`game::intent::Placing`; the order in which game hands each domain's draws to
`NmiBatch::draw_sprites`; game's per-domain conversions of placed pieces; and
`render::budget::picture_draws`, which splits a figure's lone pieces out. Each drawing domain's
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
| a request's clip | `SpriteClip`: `Wraps`, `LeavesOut(rows a to b)`, `Parks`, `Sinks` with or without the column's carry | the clip entries |
| a request's window | `SpriteWindow`: rows `a` to `b`, and columns `c` to `d` or any column, each bound −32,768 to 32,767 with the first at most the second; or none | `SpriteWindowKeepsTheRequest` |
| the frame's order | `SpriteFrameOrder`: an explicit list of layers, each at most once, front first | `SpriteLayersInFrameOrder` |
| a placed piece's column | 0 to 511, the sprite plane's column; columns 256 to 511 sit left of the screen | output |
| a placed piece's row | 0 to 255, the sprite plane's row; rows 224 to 255 sit above the screen | output |
| the frame | `SpriteFrame`: placed pieces, unshown counts, refused requests, hidden slots | output |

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
- A window, `py` below `a` or above `b` → the request draws nothing and takes no slot; the
  next request draws as if it were absent [C-window-rows-outside, C-window-takes-no-slot].
- A window that bounds columns, `py` inside and `px` below `c` or above `d` → as above
  [C-window-columns-outside].
- checked: constructed (C-window-none, C-window-inside, C-window-at-the-edges,
  C-window-rows-outside, C-window-takes-no-slot, C-window-columns-outside).

### SpritePiecesWrap

- kind: mechanic.
- summary: a wrapping figure's pieces go where their offsets put them, around the sprite plane's
  edges.
- params: none.
- switch: none.
- `Wraps`, a piece → shown at column `(px + dx) mod 512`, row `(py + dy) mod 256`
  [C-wraps, C-wraps-around, C-order-layers].
- checked: constructed (C-wraps, C-wraps-around, C-order-layers).

### SpritePiecesLeftOut

- kind: mechanic.
- summary: a figure cut at a band of rows loses the pieces outside it, and they take no slot.
- params: the clip's rows `a` to `b`.
- switch: none.
- `LeavesOut(a to b)`, a piece with `r = py + dy` as a signed 16-bit number from `a` to `b` →
  shown at column `(px + dx) mod 512`, row `r mod 256` [C-leaves-out, C-leaves-out-wraps-the-row].
- The same, `r` below `a` or above `b` → left out [C-leaves-out, C-leaves-out-wraps-the-row].
- Every piece left out → the request stays in the frame with no pieces and takes no slot
  [C-leaves-out-all].
- checked: constructed (C-leaves-out, C-leaves-out-wraps-the-row, C-leaves-out-all).

### SpritePiecesPark

- kind: mechanic and quirk.
- summary: a piece that would show off the screen's rows is parked out of sight and keeps its
  slot; a figure placed below the screen can show a piece across its top edge.
- params: the screen's rows shown, 32 rows above it and its 224; the parking place, column 384
  and row 224.
- switch: none.
- `Parks`, `py` from 0 to 255, `py + dy` from −32 to 223 → shown at column `(px + dx) mod 512`,
  row `(py + dy) mod 256` [C-parks-on-screen].
- `Parks`, `py` from 0 to 255, `py + dy` below −32 or above 223 → parked: column 384, row 224
  [C-parks-on-screen].
- `Parks`, `py` below 0 or above 255, `o + dy` at least 224 or below −32 → shown at column
  `(px + dx) mod 512`, row `(o + dy) mod 256` [C-parks-from-below, C-parks-from-above,
  C-parks-from-far-below].
- The same, `o + dy` from −32 to 223 → parked [C-parks-from-below, C-parks-from-above].
- So a figure placed from 256 to 382 rows down shows a piece that reaches row 480 or more at
  that row less 512, across the screen's top edge [C-parks-from-below]; one placed farther down
  shows its pieces by `o` alone [C-parks-from-far-below].
- checked: constructed (C-parks-on-screen, C-parks-from-below, C-parks-from-above,
  C-parks-from-far-below).

### SpritePiecesSink

- kind: mechanic and quirk.
- summary: a piece that would show off the plane's rows sinks to a row below the screen and
  keeps its column and its slot; with the column's carry, a piece whose column runs past the
  plane's left end shows one row lower.
- params: the sinking row, 240.
- switch: none.
- The carry `k`: with the column's carry, `k = 1` when `(px mod 65,536) + w ≥ 65,536`, where `w`
  is `dx mod 512` for a small piece and `dx mod 512 + 32,768` for a large one; else `k = 0`.
  Without it, `k = 0` [C-sinks-carry, C-sinks-carry-sinks, C-sinks-without-the-carry].
- `Sinks`, `py` from 0 to 255, `s = py + dy + k` from 0 to 255 → shown at column
  `(px + dx) mod 512`, row `s` [C-sinks-on-screen, C-sinks-carry].
- The same, `s` below 0 or above 255 → sunk: column `(px + dx) mod 512`, row 240
  [C-sinks-on-screen, C-sinks-carry-sinks].
- `Sinks`, `py` below 0 or above 255, `s = o + dy + k`: `dy` at least 0 and `s` at least 256,
  or `dy` below 0 and `s` below 0 → shown at column `(px + dx) mod 512`, row `s mod 256`
  [C-sinks-from-below, C-sinks-from-above].
- The same, otherwise → sunk [C-sinks-from-below, C-sinks-from-above].
- checked: constructed (C-sinks-on-screen, C-sinks-from-below, C-sinks-from-above,
  C-sinks-carry, C-sinks-carry-sinks, C-sinks-without-the-carry).

## What a piece looks like

### SpriteColoursOfAPiece

- kind: mechanic.
- summary: a piece takes its own colour row, the request's row in its place, or the two joined.
- params: the request's colours.
- switch: none.
- `Own` → the piece's row (after `SpriteArtBaseCarries`) [C-colours-own].
- `Replaced(r)` → row `r` [C-colours-replaced].
- `Joined(r)` → row `q | r`, `q` the piece's row after `SpriteArtBaseCarries` [C-colours-joined,
  C-art-base-carries].
- Its size, priority and flips are the piece's own (after `SpriteArtBaseCarries`) whatever the
  colours [C-piece-passes-through].
- checked: constructed (C-colours-own, C-colours-replaced, C-colours-joined,
  C-piece-passes-through, C-art-base-carries).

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
- A request whose layer is not on the frame's order → not drawn; it takes no slot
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
  C-count-lone-past-the-end].
- A draw the budget refuses (`PastTheReachRefused`) → that draw places nothing, the request is
  listed as refused, and the frame goes on with the next draw [C-count-refused].
- The frame's drawing ends → the budget's `LeftoverSlotsShowNothing` [C-frame-begins-empty,
  C-overflow-wrapping-covers-the-first, C-count-lone-past-the-end].
- checked: constructed (C-frame-begins-empty, C-count-parked-takes-a-slot,
  C-count-lone-each-piece, C-count-lone-past-the-end, C-count-refused,
  C-overflow-capped-loses-the-last-layer, C-overflow-wrapping-covers-the-first).

### SpriteFrameShowsEachPiece

- kind: output.
- summary: the frame gives each placed piece with its slot, place and look, in the order placed.
- params: none.
- switch: none.
- A piece the budget places → listed with its placement (a slot, or a place past the table's
  end), its column and row from its clip entry, its size, its picture and row from
  `SpriteColoursOfAPiece`, its priority and its flips [C-piece-passes-through,
  C-count-lone-past-the-end].
- A piece the budget leaves unshown → not listed; its request's unshown count says how many
  [C-overflow-capped-loses-the-last-layer].
- checked: constructed (C-piece-passes-through, C-count-lone-past-the-end,
  C-overflow-capped-loses-the-last-layer).

## The frames' orders

Each frame's owner states its frame's order as one of these rows, front first. They are rows of
this mechanism; the frame owners' specs cite them. The recorded witnesses are named in Rows to
come.

| Frame | Its order |
| --- | --- |
| play in a room | `ActorsDuringTurns`, `Countdown`, `Effects`, `Bursts`, `ActorShotsInFront`, `Actors(0)`, `Actors(1)`, `Actors(2)`, `Samus`, `SamusShots`, `Actors(3)`, `Actors(4)`, `Actors(5)`, `ActorShotsBehind`, `Actors(6)`, `Actors(7)`, `ActorsLast` |
| play as the station's elevator takes her, and its blackout | `Countdown`, `ActorsDuringTurns`, `Effects`, `Bursts`, `ActorShotsInFront`, `Actors(0)`, `Actors(1)`, `Actors(2)`, `Samus`, `SamusShots`, `Actors(3)`, `Actors(4)`, `Actors(5)`, `ActorShotsBehind`, `Actors(6)`, `Actors(7)`, `ActorsLast` |
| a passage between rooms | `ActorsDuringTurns`, `Effects`, `Bursts`, `ActorShotsInFront`, `Actors(0)`, `Actors(1)`, `Actors(2)`, `Samus`, `SamusShots`, `Actors(3)`, `Actors(4)`, `Actors(5)`, `ActorShotsBehind`, `Actors(6)`, `Actors(7)`, `ActorsLast`, `HeldSamus`, `Countdown` |
| a played intro scene, the scene first | `SceneObjects`, `Samus`, `SamusShots` |
| a played intro scene, Samus first | `Samus`, `SamusShots`, `SceneObjects` |
| a played intro scene, Samus hidden | `SceneObjects` |
| any other screen | `SceneObjects` |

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

The vectors write a piece as `{ x, y, picture }` with `size = "small"`, `row = 0`,
`priority = 0` and `flip = "none"` unless given, and `count = n` for `n` equal pieces in a row.

## First domain and rows to come

**First: screens-discovery.** The implementer round that builds this mechanism moves
[the baby's discovery](screens-discovery.md) onto it. Its drawing is the smallest of any domain
whose frame has more than one layer, and it states every row kind: its figures (the shell, the
baby, the fragments and the droplets) as piece tables; its requests in `SceneObjects` with the
`Parks` clip, a rows window, `Capped` placing and replaced colours, ranked within the layer; and
the frame's order chosen each frame from the three played intro scene rows, so a request in
another domain's layer (Samus's) moves in front or behind it. Its recorded order vectors
(screens-discovery R-order-zero, R-hide, R-after-hide) then witness this list. The clips `Wraps`,
`LeavesOut` and `Sinks`, the `Lone` placing, own and joined colours and the art base are held by
this spec's constructed vectors until their domains move.

**Rows to come**, each its domain's round or repair lane, and each a pointer in its spec:

| Domain | Its rows |
| --- | --- |
| [screens-flight](screens-flight.md) | `SceneObjects`, `Parks`, rows window −128 to 382, `Capped`, ranked by the flight's order; witnessed by sprite-budget R-flight-full |
| [screens-explosion](screens-explosion.md) | `SceneObjects`, `Parks`, `Capped` |
| [screens-zebes](screens-zebes.md), [screens-flashback](screens-flashback.md), [screens-intro](screens-intro.md) | `SceneObjects`; the flashback's ranks are its draw ranks, the intro's caret ranks ahead of the discovery |
| [interface-hud](interface-hud.md) | `Countdown`, `Parks`, `Capped`, `Replaced(5)` |
| [samus-appearance](samus-appearance.md) | `Samus` and `HeldSamus`, `Wraps`, own colours: the upper and lower halves `Wrapping`, the chest piece `Lone` |
| [weapons-projectiles](weapons-projectiles.md) | `SamusShots` and `Bursts`, `Wraps`, own colours |
| [boss-ceres-ridley](boss-ceres-ridley.md) | `ActorsDuringTurns` (the early draws, `LeavesOut` rows 0 to 223), his actor depth (the body, `Sinks` with the column's carry, parts windowed −128 to 383), `ActorsLast` (the late draws; the door `Parks` and `Capped`); witnessed by its RP-order vectors |
| [enemy-interactions](enemy-interactions.md) | the shaft's picture: the stationary effects in `ActorShotsInFront`, the overlay and the vents at their actor depths, joined colours and art base; witnessed by its R-shaft and R-effect order vectors |
| [screens-blackout](screens-blackout.md) | the countdown and her held picture in the passage's order |
