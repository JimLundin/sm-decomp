# The sprite draw list: decode and harness

Companion to the [sprite draw list](../../game/sprite-draw-list.md). Keep this note outside confined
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
| SpriteWindowKeepsTheRequest | Cinematic sprite objects, [$8B:9746](https://patrickjohnston.org/bank/8B#f9746): origin Y + $80 compared below $1FF, so rows −128 to 382, X unchecked. Actors, $A0:944A..9494 and the mounted vents' $A0:9538..956C: X and Y + $80 below $200, rows and columns −128 to 383 (enemy-interactions decode, `PictureWindow`). Ceres Ridley's body tests the same endpoints using its part-origin addition carry (boss decode, `BodyParts`). |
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

## Round 2 interface receipts

This amendment is based on `64dc9caff83ab37a70bd55540ed2403eb3001b62`.
The independent blind read was checked against the base code and vector
contracts. The table uses the original #1440 numbering.

| Finding | Disposition and check |
| --- | --- |
| 1. Missing layer | Already reported by #1590. Keep it as the first outcome, before any window, with no slot spent. Check `C-order-layer-not-listed` and `C-outcomes-keep-source`. |
| 2. Decoded position | The landed place discriminator is the source for both scene adapters. Their test helpers still read raw row values and conflate an ordinary point with parking. Hold both collisions of positions with the existing decoding vectors and the new wrap/parking vectors. |
| 3. Hidden slots after wrapping | Preserve write order and every settings consequence. One view in render resolves the last low write, cleanup and `Point` selection. Check an exact fill, a wrap that keeps a later point and a parked overwrite. Exact location and size come from the published table. |
| 4. Explosion origins | Preserve the four constructed failures and no mutation, including the stalled cut. Flight's origin window still drops a request. Native explosion origins do not exercise either decision on these invalid constructed cases. Converging their policies would change a reviewed outcome and needs a separate ruling. |
| 5. Defaults | Retain the landed four-argument request constructor. Spell out the layer, figure, origin and budget mode, and the defaults for rank, colours, art base, coordinate wrap and no window. Default coordinate wrapping is independent of the caller's budget mode. Share this constructor in the scene, HUD and simple actor rows. |
| 6. Named sinking modes | Use `Sinks` and `SinksWithColumnCarry`. Both retain sunk pieces. The actor extended writer uses the latter. Add the native Ridley part-origin distinction in his own spec, since it precedes the piece clip. |
| 7. Shared look | Placed pieces and the encoder already share `SpriteLook`. Store it once beside the authored offset. The importer reads deliberate encoding fields and converts once from original source. Preserve authored content compatibility or update and rebuild a derived cache when its schema changes. The vector files document their own compact syntax. |
| 8. Flight ranks | Derive them from the six semantic kinds' single order. Keep each request's original ordinal in the admitted report after the window removes a row. The bounded table case checks that even an entirely capped-out offer retains its identity. |
| 9. Explosion output | Replace the borrowed `PublishedPicture` variants with an owned description list and optional publication. The report's drawing identities contain the selected burst sample; verification reads the returned descriptors on both advancing and held cuts. Prepared-only and no-publication cuts retain their existing semantics. |
| 10. Rules entrance | Flight holds the owning picture's budget in its model configuration. Pass explosion's budget at the equivalent boundary, independently of a cut's finished count. A valid held cut can still report descriptions without starting a draw list. |
| 11. Look arithmetic | A bounded `SpriteArtBase` has identity zero and is distinct from content picture zero. Resolve the carry through colour, priority and flips before applying the colour rule. Joining palette selectors means bitwise OR. Once a range establishes a result, use the bounded result without an unreachable fallback or an unbounded search for the next flip. |
| 12. Diagnostics, bounds and names | Replace repeated draw refusals and the mixed-order diagnostic lists with input-order request outcomes and source ordinals on writes. Validate ordered spans on all admission paths and reject a half cleanup interval in the fixture. Use `SceneObjects` for the one-layer order and name flight wrapping after horizontal drift. Check source gaps, phase effects and rejected cursors explicitly. |
| 13. Shared vector runner | Tooling slice outside this interface round. |

### Appends and publishing

- Combined calls sort by the supplied layer/rank, with input order the tie
  break. Independent appends spend the shared cursor in call order and their
  identities are batch-local. Each appended result exposes one outcome per
  input, even when refused. On refusal counts describe the trial; the returned
  failure never advances the cursor or applies any writes.
- The cursor is the next destination under the selected table. Values from
  zero through reach are valid, even when the cursor is exhausted. Check restore,
  append and finish against these bounds and hold the rule for the picture's lifetime.
  Keep `sprite-budget.md` as the single owner of destination and wrap arithmetic.
  Native sources that carry the cursor in bytes divide by four at their adapter.
- In the game publisher, ordinary low writes replace their entry and OR their
  two settings with the already-carried settings. A lone write contributes
  zero to that pair. Beyond destinations overwrite one settings group. For
  `C-publish-carried-settings`, an explicit preclear on the standing or retained
  countdown path clears the owned slots and preserves other settings. This is
  a preparation operation in `game::exact`, so the draw request needs no
  separate settings mode. The encoder harness owns that operation's assertions. Compare cleanup
  rows and
  retain the displayed buffer on an unpublished cut.
- `C-append-destination-refusal` plans `Slot(127)` followed by `Beyond(0)`
  and returns cursor 1. `C-publish-destination-refusal` checks the distinct
  encoder operation, which refuses the destination and retains cursor 127,
  both tables and settings, including any settings selected for preclear.
  The encoder also validates the cleanup directive against its physical table.
- `C-frame-with-refusal` checks each accepted write, request outcome and
  cleanup directive after a budget refusal. `C-publish-frame-refusal` and
  `C-publish-expanded-cleanup-refusal` check that validation happens before
  publication mutates state. `C-publish-empty` and `C-hold-empty-plan`
  exercise the same valid empty plan on publishing and held cuts.
- The open per-domain leftovers keep their writers and cursor in their named
  round. A consumer requiring a view of accepted ordinary points should use
  render's shared projection. Check the settings at publication and the visible pixels in the
  renderer. A raw row value is never a substitute for a piece's supplied
  place discriminator.

### Consumer proof after wiring

Keep the existing indexed comparison outcomes, observation digests and counts.
Use a production-side control on which group gets the first slots or which
piece placement reaches the publisher. The reference-model controls distinguish
these changes; they are observer evidence only.

| Consumer | Existing production receipt | Smallest red control for the migration |
| --- | --- | --- |
| Flight and explosion | Ceres flight sprite-budget record witnesses `any-fly-to-ceres` 116 to 117; *explosion/dark-light-and-draws* and the carried station-to-flight check | Alter the offered order or a forwarded placement, compare placed slots separately from exact encoding. The explosion held vector also checks the owned descriptions from its own report. |
| Discovery | *discovery/egg-to-page-three* uses the production compositor through the scoped verifier, with one invented room piece and real scene art | Reverse whether the encounter goes before or after the room on its visible cuts. Move the live path and check real relative publication as that round's own proof. |
| HUD | Countdown append vectors, played shaft locked prefix and retained picture, and Ridley's warning | Move it behind a competing owner on a known prefix or change its first placed digit. Compare its slots plus the neighbouring actor's slot; retain absent versus held. |
| Samus | Ordinary append vector, *appearance/elevator-standing-picture*, *appearance/elevator-standing-suspended* and *ridley/ordinary-picture* | Reorder upper/chest/lower or change the chest's budget mode, checking low and high settings. Ordinary body producers already have relative upper and lower content. Read that at the shared mechanism in their subsequent round. Standing art keeps its special projection and clear. |
| Vent and Ridley | *enemy-interactions/shaft-actor-picture*, both escape corridor hits, *ridley/ordinary-picture* and selected played fight body spans | Use the paired controls in [the Ceres decode note](../boss/boss-ceres-ridley.decode.md#figure-import-and-independent-cuts-1176). |

The #1440 part of decision 44 is the draw-list boundary above. The table's
placement and shrink affect later pictures. Render holds those results and the
publisher takes the necessary encoder inputs. Tracked engine architecture prose
cited in the old issue body is absent at this base. The checked owners are the
[domain plan](../../../architecture/domains.toml), [model contract](../../cleanroom/MODEL.md)
and [mechanisms](../../cleanroom/MECHANISMS.md).

### Draft reference results

The independent scratch reference agrees on 74 Render rows and 11 publisher
rows, including 57 frame plans, nine append traces, three contribution traces,
two runtime admission rows, two figure rows and the fixture reader's cleanup row.
A model that always sends an empty plan with cleanup matches the selected
observations in three of 57 frame plans. Reversing layer order fails nine cases.
Dropping cleanup fails seven.
Keeping the first write per slot fails four. Dropping the column carry fails two,
and omitting the art carry fails three.
Restoring an invalid cursor, collapsing the original piece order after clipping,
treating an overwritten point as still placed, accepting invalid bounds, dropping the settings
reset,
committing an atomic refusal, publishing a rejected frame and applying a look
replacement to geometry each fail their named targeted cases. The scratch
reference also checks the new or amended flight, explosion and Ceres contact
cases, including a stale burst drawing reference and a lost pending repeat
counter. Baseline replay and production evidence concern the pinned base, and the
proposal's Rust implementation and integration remain to be tested.

### Flight and explosion slot counts

The independent reference reads the native cinematic figure pointer, palette and
whole-pixel origin, subtracts the recorded view, then applies the shared window,
parking clip and capped budget. It compares the expected occupied prefix,
per-slot settings and the cleanup rows in the prepared and physical tables.
Composed pixels and the retained non-row fields in hidden slots are outside this comparison.

- Flight `any-fly-to-ceres`, cuts 32 to 802: 771 comparisons pass, including 686
  capped cuts. At cut 100, one figure supplies 25 writes. At cuts 116 and 117,
  five figures supply 128 writes with 9 and 6 pieces capped out respectively.
  Reversing ranked offer order matches 85 of 771, with the first difference at 116.
  Holding the preceding picture matches 54 of 770 transitions. The existing
  production flight witness carries all 802 cuts.
- Explosion `chain-any-0011-DF45`, cuts 283 to 1004: 722 comparisons pass.
  On the 695 advancing cuts the tables change, and all 27 held cuts retain the
  previous tables. No cut caps out or presents a draw origin beyond 0 to 255.
  Reversing order first fails at 283 and matches none of the selected cuts.
  Bank $8B:9746 applies the same native origin window as flight. The production
  model's earlier refusal remains part of its admitted-input contract until
  a separate ruling changes it.
