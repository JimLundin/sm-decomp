# The intro's playable rooms

## Sources and mapping

For room loading, the importer and the replay decoder. The spec is
[The intro's playable rooms](../../world/world-intro-rooms.md).

| Entry | Original source | Record mapping |
| --- | --- | --- |
| ShowIntroRoom | The fight inherits the 16 × 16 shape set by `$8B:A395`. `$8B:AF21..AF2E` copies 224 words from `$8C:BEC3`. `$8B:AF30..AF3F` clears 512 marks. | Grid width and height at `$7E:07A5` and `$7E:07A7`. The first cell word is at `$7F:0002` and the first mark at `$7F:6402`. |
| ShowIntroRoom | `$8B:AF83..AF8C` sets the discovery shape to 32 × 16. `$8B:AFDF..AFEF` copies 384 words from `$8C:C083`. It leaves marks as they were after the fight. | Same grid and base addresses. The first 512 cell words and their marks suffice to check the retained tail and both loads. |
| PlaceSamusInIntroRoom | `$8B:AEF5..AF04` writes 9Bh and 73h to the whole words of current and previous centre. `$8B:AF41` selects missiles. `$8B:AF53` calls the demo clear `$91:8370`, which zeroes held and new presses. | Centres at `$7E:0AF6`/`$7E:0AFA` and `$7E:0B10`/`$7E:0B14`, fractions at `$7E:0AF8`/`$7E:0AFC` and `$7E:0B12`/`$7E:0B16` untouched. Selection `$7E:09D2`. Demo pad `$7E:0A84`/`$7E:0A86`. |
| PlaceSamusInIntroRoom | `$8B:AFB5..AFC4` writes 178h and 93h the same way. The bank log's comment at `$8B:AFB8` says 17Bh; the immediate is 0178h, and the record shows 376. `$8B:AFF1` selects nothing. `$8B:B000` calls the same demo clear. | Same addresses. |
| PlaceSamusInIntroRoom, pose | Both starts set the left-facing standing pose, shift the pose history and take the clip (`$8B:AECF..AEF2`, `$8B:AF8F..AFB2`). The spec cites RememberIntroPose for this. | Pose history as in the projection table below. |

[Bank 8B](https://patrickjohnston.org/bank/8B) · [Bank 8C](https://patrickjohnston.org/bank/8C)

The mark rule is keyed to the room start, not carried in the content: in the original the
fight's mark clear is code that runs on that start (`$8B:AF30..AF3F`), not a property of the
cell data, and the placement and selection are keyed to the same start. So the vectors' input
names the start, and the content is only the size and the loaded cells. The loads are fixed in
the original: 224 and 384 words, whole rows of 16 and 32, within 512 backed cells. The
importer checks that shape for the content it supplies.

Both source ranges give cell words without a length header or a mark table. Import them
through the existing block-word decoder with neutral marks. Production calls the room loader's
`FlashbackLoad` for the room opening and converts its populated grid to
`production::world::MovementWorld`. The populated rectangles have no stand-ins, reacting cells or
doorways. There are no solid actor boxes supplied by room loading.
The fight and discovery encounter owners supply their own contacts.

The marks and the cells beyond each load belong to the platform's memory image. Borrow
the completed text cut `any-intro-0568:1650` only as the initial memory image for an
independent scoped room test. Compare the inherited tail against the same carried image.
The test must account for the borrow and must exclude the inherited tail from a claim
about imported content. The movie body bounds while visible are x 143–209, y 46–136 px
in the fight, and x 35–381, y 126–168 px in discovery. The fight's active missiles stay
above the bottom of its populated rectangle. A scoped typed collision provider can use
the populated rectangles and expose a query leaving them as a boundary. The raw tail
contains cells left from before the intro and needs the opening's memory image producer
if the integrated replay declares it. Borrow no record State in integrated play.

## First room turns

`any-intro-0568:1650` is movie cut 2,218, the finished text turn that latched the movie
press. `any-intro-2219:0` is movie cut 2,219, an interrupt after the fight load and before
Samus's room turn. Cut 1 is movie cut 2,220, its completion. The discovery's equivalent
sequence is row cuts 1297, 1298 and 1299, movie cuts 3,516, 3,517 and 3,518. Use the change
in `$7E:05B6` to distinguish completed turns. Continue a pending turn through a second NMI
as one turn. The intro emits the room start before the demo and movement, then the encounter
reads the result. A cut with pending setup can already show new geometry.

| Quantity | Fight setup cut 0 | Discovery setup cut 1298 | At the next finished cut |
| --- | --- | --- | --- |
| Centre x and y | (155.0000, 115.0000) px | (376.2000, 147.FFFF) px | Fight y becomes 115.FFFF. Discovery keeps both components. |
| Previous centre x and y | (155.0000, 115.0000) px | (376.0000, 147.0000) px | Unchanged. |
| Pose and prior pose | Standing left, older pose still the text pose | Standing left, older pose also standing left | Older pose becomes standing left in fight. |
| Body radius | (0, 0) at setup | (5, 21) px | (5, 21) px in both. |
| Standing clip | Step 0, hold 10 | Step 0, carry hold 3 | Hold 9 in fight and 2 in discovery. |
| Selected item and supplies | Missiles, carry 900 and energy 99 | None selected, carry 896 missiles and energy 99 | Unchanged. |
| Demo pad | Neutral held and new | Neutral held and new | Neutral held and new. |

The position fractions in the table are hexadecimal fractions of a pixel. Both starts
set only the whole coordinates for current and previous centre. The fight starts with
empty shot slots, zero shot cooldown, no invulnerability and no knockback. Both first
turns have no shot or hit. The setup loads pose and clip through `$91:F433` and `$91:FB08`.
Discovery enters the standing pose it already had and carries its clip. Do not recreate
the movement, appearance or weapons state for discovery. Keep each owner's carried state
and write the room's centre and selection. At `$8B:A373`, the occupied room takes its demo
and movement turn. The original keeps the whole previous centre written at setup. The
typed movement State does not read that mirror.

The positive downward probe from standing reaches cell (9, 8) in the fight and cell
(23, 10) in discovery, measured in cells from the top left. Both cells are square slope
shape 0. [FollowingTheGround](../../samus/samus-movement.md#followingtheground) already supplies
the probe and flush stop. Use the ordinary 1 px ground pull, including when the room is
on the cinematic path. The blocking half starts at y = 136 px in the fight and y = 168 px in discovery.
The scene's background offset (0, 8) is a draw transform. It
does not move Samus or the collision grid. Keep the intro palette, picture and sprite
ordering comparisons in their respective owners.

| Projection | Addresses |
| --- | --- |
| Current and previous centre | `$7E:0AF6..0AFC`, `$7E:0B10..0B16` |
| Pose history and radius | `$7E:0A1C..0A26`, `$7E:0AFE..0B00` |
| Appearance hold and step | `$7E:0A94`, `$7E:0A96` |
| Energy, missiles, selection and shot activity | `$7E:09C2`, `$7E:09C6`, `$7E:09D2`, `$7E:0CCC`, `$7E:0CCE` |
| Demo held and new presses | `$7E:0A84`, `$7E:0A86` |

## Replay evidence

The reference loads collision content from the ROM and carries the geometry from the
finished text cut. It compares both dimensions, 512 cell words and 512 marks, with no
mask, at every cut of `any-intro-2219:0..2103` and `any-intro-4323:0..128`. It matches
1,298 of 1,298 fight and page 2 cuts, including five interrupted cuts, and 935 of 935
discovery cuts, including three interrupted cuts. Holding the finished text cut's
geometry matches zero cuts. Five constructed cases exercise both loads and the carry.
`C-discovery-rows` and `C-fight-resizes` load two rows across a width change, so a model that
lays rows at the old width, or a fight that keeps the incoming size, differs. `C-room-kept`
only shows that a call without a start changes nothing; the interrupted cuts below witness the
keep across a pending cut. Three constructed placement cases change the selection, clear a
pressed demo pad and keep nonzero fractions in all four centre halves; `C-discovery-place` uses
the recorded discovery fractions 2000h and FFFFh. The movie reaches discovery with neutral
marks after the fight cleared them. `C-discovery-room` adds a nonneutral mark inside the
overwritten cells. A discovery fault that clears only the overwritten cells' marks differs at
that mark.

Delaying the fight start until its first completed turn differs at `any-intro-2219:0`
in the loaded cells. Omitting its last loaded cell and clearing the inherited tail also
differ there, in distinct cells. Preserving the fight's incoming marks differs there
in the marks. Keeping the fight's width on discovery differs at `any-intro-2219:1298`
in the width.

The first-turn reference takes the prior completed cut's actor State at each join. It
compares 15 actor fields at each of the four setup and completed cuts. The setup and
first-turn model matches all four. A frozen prior actor matches zero. Moving early fails
on the fight's centre at cut 0 and discovery's clip hold at cut 1298. Skipping the first
turn fails on the same fields at cuts 1 and 1299, respectively. Zeroing discovery's
fractions or restarting its standing clip fails at cut 1298. The actor check witnesses
the join only. It takes the completed cut before discovery as input and does not
reconstruct the intervening room play.

The indexed fight and discovery cases each compare the interrupted installation and the
first completed turn through the production room adapter. Delaying installation first
changes the fight's cell 0 at movie frame 2,219 and discovery's width at 3,517. Each case
also restores the pending installation and completes the first turn from that checkpoint.

The shared cell projection keeps kind, look and mark separately. Import the loaded cell words
for their kind and look. On the fight start the encoded mark is zero over all backed cells.
On discovery the encoded mark at each position is the carried mark. The mark can survive
even when the new kind would give that mark a different meaning. The populated movie rooms
reach that case with neutral marks. The constructed cases use named kinds, flipped looks
and nonneutral typed marks to check the full carry and clear rules.

Keep the indexed fight and discovery checkpoint witnesses. For the live room's edited-cell
checkpoint witness, admit the same room content again and overlay the saved live cells.
Compare the full cell at the edited position and the following cuts through the live room
adapter. The [block owner](../../world/world-blocks.md) supplies the live geometry rule.
