# The sprite draw list: decode and harness

Companion to the [sprite draw list](sprite-draw-list.md). Keep this note outside confined
exports. Bank-log links are to [patrickjohnston.org/bank](https://patrickjohnston.org/bank/).

## Sources and ownership

Every writer of the shadow sprite table loads `X = [$0590]` and writes 4-byte entries at
`$0370,x`; which writer a figure goes through decides its clip, its colours and its art base.
The clip, colour and base rows are those writers' per-entry arithmetic; the placing rows are the
[sprite budget](sprite-budget.decode.md)'s. A spritemap entry is the piece table's row:
`s000000x xxxxxxxx` (size, 9-bit x offset), `yyyyyyyy` (signed y offset) and
`YXppPPPt tttttttt` (flips, priority, palette, tile).

| Entry | Source |
| --- | --- |
| SpriteWindowKeepsTheRequest | Cinematic sprite objects, [$8B:9746](https://patrickjohnston.org/bank/8B#f9746): origin Y + $80 compared below $1FF, so rows −128 to 382, X unchecked. Actors, $A0:944A..9494 and the mounted vents' $A0:9538..956C: X and Y + $80 below $200, rows and columns −128 to 383 (enemy-interactions decode, `PictureWindow`). Ceres Ridley's body parts, his own window −128 to 383 (boss decode, `BodyParts`). |
| SpritePiecesWrap | [$81:8A5F](https://patrickjohnston.org/bank/81#f8A5F) (projectiles through $81:8A4B, flare through $81:8A37), [$81:89AE](https://patrickjohnston.org/bank/81#f89AE) (Samus, bubbles, diving splash), $81:8AB8 (non-extended actors, sprite objects): X `ADC $14`, Y `ADC $12` with `CLC`, stored as bytes, no off-screen test. |
| SpritePiecesLeftOut | Ceres Ridley's own tail, wings and baby writer in bank A6 (boss decode, `TopEdgeClip`): pieces with Y outside 0..223 are skipped before the entry is written. |
| SpritePiecesPark | [$81:879F](https://patrickjohnston.org/bank/81#f879F) (origin Y high byte 0) and [$81:8853](https://patrickjohnston.org/bank/81#f8853) (origin Y high byte set), chosen by $8B:9746 from the origin's high byte. The 8-bit add of `[$12]` and the Y offset with its carry; an off-screen piece goes through $81:8907, X = $180, and Y = $E0. Callers: the timer ($80:9FB3), the options menu, the boot logo, the cinematic objects ($8B:9746, $8B:9799) and Ceres Ridley's door hook ($A6:A2F2). |
| SpritePiecesSink | $81:8B22 and $81:8B96 (actors' extended spritemaps, from $A0:944A): no `CLC` before the Y add, so the carry out of the X add (`[$14]` plus the 16-bit entry word, size bit included) adds one row; off-screen Y = $F0, X kept. $81:8C0A and $81:8C7F (actors' shots, $86:83D6): the same tests with `CLC` before both adds. |
| SpriteColoursOfAPiece | Own: $81:89AE, $81:8A5F store `[[Y] + 3]` as is. Replaced: $81:879F, $81:8853 store `[[Y] + 3] & $F1FF | [$16]`. Joined: $81:8AB8, $81:8B22, $81:8B96 store `[[Y] + 3] + [$00] | [$03]`; $81:8C0A, $81:8C7F `+ [$1A] | [$1C]`. |
| SpriteArtBaseCarries | The joined writers' 16-bit `ADC` of the base to the whole attribute word, after `REP #$21` clears the carry: a tile sum past $1FF carries into the palette bits, then priority, then the X and Y flip bits. |
| SpriteLayersInFrameOrder | Play: $82:8B65 (actors' turns, where Ceres Ridley's early draws are made), $82:8B69 (Samus's new state, whose $90:E738 runs the timer handler that draws the timer, $80:9F6C), then [$A0:884D](https://patrickjohnston.org/bank/A0#f884D): sprite objects, bombs and projectile explosions ($93:834D), high-priority enemy projectiles ($86:8390, slots highest first), enemy layers 0 to 7 from the drawing queues ($A0:9423 appends in processing order), Samus and projectiles ($90:EB35) before layer 3, low-priority enemy projectiles before layer 6, then the enemy graphics drawn hook ($A0:88C4; Ceres Ridley's late draws, $A6:A2F2). Elevator and blackout (game states $20, $21, $82:8367, $82:8388): the timer before main gameplay. Passages (game states $A, $B, $82:E19F, $82:E1B7, $82:E29E): actors, $A0:884D, inanimate Samus ($82:DFC7), then the timer. Intro: [$8B:8E2D](https://patrickjohnston.org/bank/8B#f8E2D) draws cinematic objects before Samus and projectiles, after them (flag bit 15), or alone (flag 0); cinematic objects go from slot $1E down. |
| SpriteRequestsCountAgainstTheBudget | Each writer is one draw of the sprite budget: wrapping ($81:8A5F and the writers above, which mask `X & $1FF`), capped ($81:879F, $81:8853), lone ($90:868D, $90:8AC5). Each writer returns on a count of 0. |
| SpriteFrameShowsEachPiece | The entry written: X low byte, Y, tile and attributes, and the high table's X ninth bit and size bit. |

## RAM mapping

| Quantity | Source | Comparison |
| --- | --- | --- |
| a placed piece | shadow sprite table entry `s` at $7E:0370 + 4s (X low, Y, tile low, attributes) and its 2 high-table bits at $7E:0570 | The encoder's bytes for that piece. |
| column | X low byte and the X ninth bit | as above |
| row | Y byte | as above |
| picture, colour row, priority, flips | attributes word: tile bits 0..8, palette 9..11, priority 12..13, X flip 14, Y flip 15 | as above |
| size | the high table's size bit | as above |
| slots used | $7E:0590 / 4, the budget's | the budget's harness note |

## Recorded witnesses

No recorded vector is this file's own: the draw list's ordering and counting are visible in the
records only through a domain's rows. These recorded vectors of other domains already witness
rows of it, and become this mechanism's witnesses as their domains move:

- **The frame's order in play**: enemy-interactions R-shaft-passage-order, R-effect-order,
  R-vent-first-left (high-priority shots, slots highest first, before the layer 2 overlay,
  Samus, and the layer 5 vents in slot order); boss-ceres-ridley RP-recorded-fight,
  RP-recorded-waiting, RP-recorded-getaway, RP-recorded-released (early, body, late).
- Not a witness: screens-discovery R-order-zero, R-hide and R-after-hide show which order row
  the intro chooses, not how the list orders or counts.
- **Capped overflow in order**: sprite-budget R-flight-full and R-flight-full-second (row
  `any-fly-to-ceres`, frames 116 and 117: the flight's five objects in slot order, the last
  losing its pieces).

The constructed vectors are worked from the writers above with invented figures.

## Reference model

The observer's scratch model (not kept in the repository) agrees with all 45 vectors. A
do-nothing model (no sprite placed, no slot hidden) agrees with 0. Planted faults: the frame's
order reversed fails 6 (C-order-layers, C-order-swapped, C-order-gameplay,
C-overflow-capped-loses-the-last-layer, C-overflow-wrapping-covers-the-first,
C-count-lone-past-the-end); the requests in the order given fails 7; ranks ignored fails
C-order-rank; the column's carry ignored fails C-sinks-carry and C-sinks-carry-sinks; the art
base's carry ignored fails C-art-base-carries and C-art-base-carries-on; joined colours added
(`q + r`) instead of joined fails C-colours-joined-overlaps; the near rows of `Parks` and `Sinks`
taken as 0 to 223 instead of 0 to 255 fails C-parks-at-the-switch and C-sinks-at-the-switch. The
carry is computed in the spec's form (a large piece when `(px mod 65,536) + (dx mod 512)` is at
least 32,768, a small one when at least 65,536). No per-frame run over the cached records: this
lane had no record cache; the rows above that witness the list in the records are other domains'
vectors.

## Harness note

The draw list's outputs are placed pieces, compared through the encoded sprite table as the
sprite budget's harness note says: the shadow table at a cut after the frame's finish, and the
physical table after its upload. Masks: none of its own; the budget's mid-frame mask applies.
A domain moved onto the list keeps its own indexed cases, which then run through the list: the
integrator wires the frame's order and every moved domain's requests to `render::sprite`, and
game hands the encoder the frame the list gives.

## Round 2 encoder boundary

- The encoder validates each placed write, then applies it in order. An ordinary write
  replaces the low entry and joins its high settings with the high settings already
  present. A beyond-table write replaces the affected group of high settings. Cleanup
  comes last and changes the row of hidden low entries. It preserves their other fields.
- The legacy lone draw supplies zero high settings. This applies on an ordinary slot and
  at a beyond-table destination. A placed record keeps the drawing mode alongside its
  look to avoid applying the mapped-piece rule to a lone draw.
- The encoder acceptance test for replacement should reuse an ordinary destination.
  First place a large piece at column 300 and then a small piece at column 20. At the
  end the later piece supplies the low position and look fields, and the encoded
  column is 276 and size large. Both pieces and their artwork numbers may be invented.
