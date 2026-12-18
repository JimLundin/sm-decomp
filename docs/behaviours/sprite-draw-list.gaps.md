# The sprite draw list: gaps

Where [the spec](sprite-draw-list.md) leaves a question open, or where moving a domain onto it
will meet something the spec doesn't say yet (MODEL §5). The observer answers each in the spec,
or in the spec of the domain the gap belongs to, before that domain moves.

## G1. The countdown in the elevator's and the blackout's frames

The play row draws the countdown after the actors' turns; the elevator's and the blackout's
frames draw it before them as well. Whether those frames draw it a second time in its usual
place is not settled from the listings alone. Owner: interface-hud and screens-blackout, from
the records of `chain-any-0011-DF45` around the elevator, before either moves.

## G2. The column's carry for a large piece in Ridley's body

`SpritePiecesSink` counts a large piece's size in the column's carry, as the actors' extended
writers do; boss-ceres-ridley's `BodyParts` adds the piece's x word without it, so a large piece
whose part lies left of the plane's start would show one row higher there than here. Owner:
boss-ceres-ridley, before its body moves: a constructed vector with a large piece and a part at
a negative x, and the record of any frame where his body straddles the left edge.

## G3. An art base past the last picture

`SpriteArtBaseCarries` states the carry into the piece's row, priority and flips, as the
original does. No content the engine imports is known to reach it. Owner: the importer, which
may refuse a figure whose pictures and base pass 511 instead; the rule stays as stated either
way.

## G4. Lone pieces' columns

The lone writers store a piece's X low byte, Y, picture and attributes and leave the high
table's X ninth bit and size bit as they were. The spec gives a lone piece its clip's column
from 0 to 511, which matches whenever the bits were clear. Owner: samus-appearance (the chest
piece) and the atmospheric effects, from the records, before they move; the encoder's rule for a
lone piece's high-table bits is `exact::oam`'s.

## G5. A producer's leftover write at the next slot

The budget's spec leaves to a producer the column it writes into the next slot without taking
it (the wall-jump dust, a shot's trail), which needs the slots used at that point in the frame.
The draw list orders the whole frame at once, so this write becomes a request kind of its own
(a leftover column at the next slot, taking none), added with its vectors when samus-appearance
or weapons-projectiles moves.


## Round 2 interface follow-up

- Origin handling (#1440 item 4). Flight windows draws outside rows −128 through 382.
  Explosion refuses a resulting picture with an origin outside rows 0 through 255, on
  finished and stalled cuts alike. The four existing explosion origin vectors retain
  the refusal and unchanged State. No shipped cut exercises the refusal. Deciding
  whether a missing draw should replace it requires a separate behavior ruling.
- Beyond-table lone draws. The current draw-list vectors use a small piece in the
  first half-plane when writing beyond the end. Exact encoding for legacy lone pieces
  suppresses size and horizontal extension settings. The native consumer and its
  replay must establish that boundary before callers with different looks migrate.
