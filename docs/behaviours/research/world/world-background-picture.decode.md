# Backgrounds during play and a passage: decode notes

For the observer, adversary and replay decoder. Sources are the original [bank 80 log](
https://patrickjohnston.org/bank/80) and installed
lean record caches. See [world-level-exposure's decoder](world-level-exposure.decode.md)
for camera line selection and cut admission.

| Entry | Original source |
| --- | --- |
| SlideKeepsTheFrontAligned | `$80:AD47` through `AD9D` aligns left and right before taking the first slide step. `$80:AE29` through `AE4D` sets the background offsets from the ongoing background scroll minus the aligned layer-1 position. |
| LinesGoToTheFrontPicture | `$80:A4BB` through `A4C1` and `A4F1` through `A4F7` unsigned background-space block conversion. `$80:A9DE` through `A9E4` and `AB78` through `AB7E` suppress tilemap updates in turning form. Their per-layer descriptor writers are `$80:A9DB` through `AB74` and `$80:AB75` through `ACF8`. The level transfers run in `$80:8CD8` through `8E99`. |
| ShaftBackgroundTravels | Passage offset establishment at `$80:AD74` through `AD9D`, with the back offset calculation at `$80:AE3B` through `AE47`. The shaft's room-form change is covered by [world-shaft-entry's decoder](world-shaft-entry.decode.md). The passage samples here demonstrate the back-scroll anchor independently of the matrix and the BG2 art. |

## Base code retiring

In game's [room_bg1.rs](../../../../crates/game/src/production/played/room_bg1.rs), the presentation
choices are in
`shows_the_old_mode`, the gate of `expose_bg1`, and the background parts of
`start_horizontal_bg1`, `block_at` and `edge`.
In [room_video.rs](../../../../crates/game/src/production/played/room_video.rs),
replace the shaft departure and preparation decisions in `start_shaft_bg2_scroll` and
`prepare_shaft_bg2_scroll`. The existing platform commit remains responsible for its cut.
`line_looks`, `oriented`, the transfer segmenting and `queue_enemy_tiles` are encoder work.

## RAM and writers

- Alignment is at `$091D` and `$091F`. Back offsets `$0921` and `$0923` are the negated anchor
  when the event is armed. The scroll shadows are `$B1` and `$B3` for front and `$B5` and `$B7`
  for back. The front shadow can include quake offsets added after line preparation. Compare its
  unshaken placement using the view and alignment. Horizontal departure, by contrast,
  reads the prior ongoing front shadow. All 17 observed horizontal departures start with
  that shadow equal to old view plus old alignment. No departure with a different shadow was
  observed. `P-prior-shaken-scroll` varies the supplied shadow independently.
  At `chain-0057-9FBA` cut 283 the later front shadow differs by one pixel on each axis.
  Dividing that shaken shadow by 16 gives the wrong destination. `$0907` and `$0909` hold the block
  coordinates at the preparation site.
- For the mode that gates line preparation, use `$0783`, checked directly by the named
  row/column writers. Final `$55` is not the gate. `chain-any-0001-DF45` cut 156 has a
  tiled register shadow but already uses turning room form, so the row descriptor keeps its
  prior value. On the inbound slide `chain-any-0010-DF8D`, the old front is still in effect
  at cut 219 and on cut 221. The room-form transition is exposed at cut 222 and a block
  changes at 223 with no front line transfer. Keep the independently admitted passage
  work-ready boundary. Snapshot the form at the offer if comparing within a mixed cut.
- The front first unwrapped destinations are `$095A` for columns and `$0968` for rows.
  The published transfer clears the live flags `$0962` and `$0970`, so those bits cannot
  establish the offered line on a finished cut. Descriptors remain until their next writer.
  Use the line-service cut and the expected carrying order as independent evidence. Do not
  treat an unchanged descriptor alone as proof of no request; two requests can land at the
  same address. The stored coordinates `$0994` and `$0996` are shared by custom BG2, as described
  in the room lines decoder. At `chain-any-0010-DF8D` cut 170 the shared coordinate 4095 is
  BG2's negative-pixel scroll interpreted unsigned. Use the front column descriptor to see
  the BG1 location. The encoder's two adjacent 16-block sheets and 16-block height make signed
  and unsigned block representations equivalent modulo the sheet dimensions.
- The ordinary destination proof compares the front descriptors independently from any
  enemy uploads or BG2 art transfer. Existing indexed `room_video` and `shaft` witnesses
  already cover later shaft picture and loading contracts. They do not witness arming the
  anchor on cut 170. Add independent checks at 169 through 175 for arming and movement,
  and at 219 and 221 through 223
  for the front change, and an ordinary turning case to guard the receiver suppression.
  Back preparation is compared against the scroll shadow, and the named publication boundary
  against the separately latched scroll if available in the cache tier.
- Transfer queue sizes, splits, source storage, destination layout and priority at publication
  belong to the encoder. The
  [exact enemy-tile encoder](../../../../crates/game/src/exact/enemy_tiles.rs)
  owns arrival preparation and transfer requests, the upload cursor, and doorway VRAM writes.
  The room-loader opportunities stay in [world-room-loader](../../world/world-room-loader.md).

## Reference proof

The observer model matches all 22 picture vectors over 24 cuts. Both alignment axes match on
all 17 recorded horizontal first steps, against zero matches if old alignment is preserved.
Across tiled play requests, it matches all 1,619 column and all 763 row destinations.
Holding the previous descriptor matches 122 and 13 respectively. It suppresses the additional
95 turning-form rows, whose descriptors remain unchanged, even though camera state advances.
In `chain-any-0010-DF8D` cuts 170 through 233 inclusive, the prepared back scroll and the
physical latch each match all 64 cuts: the model uses anchor (256, 512) and zero shake,
and the latch uses the low ten bits of each axis. A null model that holds the departure
scroll matches 2 of 64 for each field.
Constructed `P-restore-live` carries the front alignment,
anchor and prepared scroll across a restore, places a row from the restored front alignment
and supplies the previous preparation to a publishing cut without a new one.
A nonzero back shake is also covered by a constructed vector, with the diagonal displacement
drawn from the quake's legal range. The [gap notes](world-background-picture.gaps.md) retain
vertical passage and the admission limits.

## Shaft scroll witness

Native passage motion updates the back scroll before installing the final carried view.
The left motion at `$80:AEC2` through `AEFC` calls the background scroll service at
`$80:A3A0`, whose `$80:A37B` arm combines the moving layer and the departure offset.
This occurs even though the passage does not produce ordinary-play quake effects.

In the fixed base, `played::pass` builds its output without a quake effect.
`played::State::prepare_affine` calls the only played writer of the prepared back scroll
only when the turn gives quake effects. `start_shaft_bg2_scroll` sets the anchor without
preparing. On a completed cut, `RoomVideo::publish` can latch the retained value from the
previous cut. Overrun cuts do not call that publisher. The base therefore misses the
preparation offer at 170 on the shaft passage. Its exact stale value at that cut is not
established by the existing front-page witness. After providing preparation, using that
same publication gate would still miss the latch progression at 172.

A new focused witness should start independently before the departure, carry a fixed
anchor and the service view through the slide, and compare three fields in
`chain-any-0010-DF8D`. Suggested first field is the departure offer on 170, followed by
`room-video.shaft-bg2-prepared` for the prepared pair and
`room-video.shaft-bg2-scroll` for the physical latch. The first change from the base's
missing preparation is cut 170. The first hold and first overrun progression are 171
and 172. A requested-only publisher must fail at 172 even if it prepares correctly.

| Cut | Cache cut type | Prepared back scroll, signed px | Physical latch, px |
| --- | --- | --- | --- |
| 169 | Requested | (-512, -1) | (512, 1023) |
| 170 | Requested | (-4, 0) | (1020, 0) |
| 171 | Overrun | (-4, 0) | (1020, 0) |
| 172 | Overrun | (-8, 0) | (1016, 0) |
| 175 | Overrun | (-20, 0) | (1004, 0) |
| 221 | Requested | (-204, 0) | (820, 0) |
| 222 | Overrun | (-208, 0) | (816, 0) |
| 223 | Overrun | (-212, 0) | (812, 0) |
| 234 | Requested | (-256, 0) | (768, 0) |

The native cache exposes the prepared WRAM pair separately from `FrameRecord.ppu.bg_scroll[1]`.
The runner must prove the platform's scroll publication opportunity on these cuts while
preserving the existing frame completion, front-page and actor publication behavior.
After the slide, add a scoped producer test with identical carried view and anchor.
A present quiet quake result prepares a new scroll. An absent result holds the preparation.
Excising either branch must fail at that cut before comparing later fields.
