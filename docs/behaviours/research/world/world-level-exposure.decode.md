# Room lines entering view: decode notes

For the observer, adversary and replay decoder. Sources are the original [bank 80 log](
https://patrickjohnston.org/bank/80) and installed lean record caches. The corresponding clean
spec is [world-level-exposure](../../world/world-level-exposure.md).

| Entry | Original source |
| --- | --- |
| LinesAsTheViewMoves | `$80:A3A0` and `$80:A3AB` calculate the scrolls and call `$80:A3DF` for moving backgrounds. `$80:A4BB` through `A527` converts pixels to blocks. At `$80:A3E1` through `A416` and `$80:A44E` through `A480` the new layer-1 axis is compared to the last serviced axis, stored, and the lead block source is selected. The signed pixel-block coordinates are sign-extended after division. The two updates are separate when both axes change. |
| FirstSlideLine | `$80:AD2F` through `AD9D` aligns and sets off to the right and left. `$80:AE0C` through `AE28` snapshots the aligned layer blocks, then the horizontal arm makes the previous x block one short of the edge in the direction of travel. `$80:AE7E` and `AEC2` take the first slide step. The preparation, down and up arms are at `$80:AD17` through `AD2E` and `$80:AD9E` through `AE07`. `$80:AE4E` through `AE75` installs the final destination after a slide step on its finishing call. |

## Base code retiring

In game, [room_bg1.rs](../../../../crates/game/src/production/played/room_bg1.rs) currently combines
passage admission
(`prepare_passage_bg1`), horizontal departure (`start_horizontal_bg1`), ordinary requests
(`prepare_bg1`), and level-space coordinate selection (parts of `block_at` and `edge`).
The corresponding front placement and encoding boundaries are in the picture decoder.

## RAM and cuts

- View before the next step: whole pixels `$0911` and `$0915` and fractions `$090F` and `$0913`.
  Current layer block coordinates `$08F7` and `$08F9` and retained last serviced coordinates
  `$08FF` and `$0901`, all little-endian two's complement. The native look-back belongs to the
  exposure pass. Door setup and initial room filling can install or bias it, without that being
  an ordinary follow.
- `$0990` and `$0992` are shared source coordinates, `$0994` and `$0996` shared picture
  coordinates. Those
  have the last writer's coordinates, so when a row and column are both offered expect the row
  in the shared words. Custom BG2 column and row writers `$80:A419` through `A44B` and
  `$80:A483` through `A4B5` can overwrite the same words. Mask the last source pair where either
  corresponding custom layer updater can run, or capture each candidate at the updater call.
  The ordinary reference comparison selects both custom axes off. The rate bytes at `$091B`
  and `$091C` are both odd. Layer-specific descriptors are independent of these words.
- `$0998` is the game state, `$05B6` gameplay turn, `$079B` room, `$0791` passage direction,
  and `$0925` slide count. `$0931` indicates the slide ending but can retain the previous
  ending on the first departure cut. Use the canonical door timing admission and the
  independently observed slide count. When checking the final view, account for the original's
  post-update replacement at `$80:AE61` through `AE6A`.

## Reference proof and replay handoff

The private observer model uses its cache reader to decode lean records. It matches
all 17 line vectors over 18 cuts. On 23,603
consecutive same-room ordinary pairs with one gameplay turn between cuts, the after pair
matches 23,603 times. A do-nothing model that leaves the serviced pair at its prior values
matches 21,189. Of 1,720 changing cuts selected with both custom axes off, the last source pair
matches 1,720 times, against 3 if the shared source is kept from the prior cut. The vector
file additionally checks both lines at `chain-0012-91F8` cut 629. Its last source pair is the
row's; its independent column destination changes on the same cut. The picture decode note
has the destination comparison.

The preceding camera as previous exposure yields the wrong request on 11 of those same cut
pairs. On `chain-0232-D5A7` cut 115, an overrun already has view x = 32 and last serviced x = 1.
Cut 116 services x = 2 without further camera movement and changes the column destination.
The equivalent cases are `chain-0232-D5A7` cuts 158, 179, 205, 211, 219;
`chain-0314-DAE1` cut 241; and `item-charge-beam` cuts 124, 130, 770, 778.
This is a difference between the inputs to the two rules at a native cut, and a production
runner could move the offer to an earlier cut if it combines the turns. Replay must locate
the first differing production cut and check publication, before gating the integration.

Replay should carry the serviced pair from seed and compare it on ordinary and passage turns,
including cuts where no new line is offered, and compare the ordered line report separately
from publication. A seed may read the initial pair. Successor observations must supply
expectations only. Constructed `L-restore-pending` round-trips the retained pair across
a placement-only cut. `L-slide-final-placement` exercises two distinct positions on the same
cut. The original services the movement before the carried view's snap, even though the
current base's proxy would suppress that service. For native diagonal order, use per-axis
descriptor changes or writer hits for the column, then the last source pair for the row.
The vectors compare blocks. An encoded-line witness can compare the touched portions and
the named publication cut, with art sourced from the existing importer rather than a vector.

At `chain-any-0010-DF8D` cut 170 and `area-norfair` cut 177 the left and right departure
report one column. The first sample in each is the departure cut itself, with the preceding
cut for alignment context. Repeat later horizontal changes, plus the intervening no-op,
using the shaft window 170 through 179. The unproved vertical, ending and state-seeding cases are in
[the gap notes](world-level-exposure.gaps.md).
