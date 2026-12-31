# Backgrounds during play and a passage

A passage can keep the old front picture while its view begins to travel, including when it
leads to the shaft's turning picture.
Vectors: [world-background-picture.toml](../../../scenarios/vectors/world-background-picture.toml).

**Evidence limit.** The passage examples establish horizontal alignment.
Vertical realignment and custom back-layer lines outside the shaft remain unproved.

## Header

**Area crate.** `render`. [Room lines entering view](world-level-exposure.md) supplies
`render::level_lines::LevelLine`. The batch of lines carries the service view as
`types::Position`. This can differ from the passage's carried view.

**Destination form.** A load gives `render::level_lines::FrontPicture`, tiled or
turning, projected from the destination room view's affine enablement after
[RoomLoadResetsView](world-room-loader.md#roomloadresetsview) and
[RoomLoadSetsUp](world-room-loader.md#roomloadsetsup). A later room-view change that replaces
that form gives the new value. The passage can keep the old tiled front for an offer even
while that destination form is turning.

**Passage inputs.** The passage gives `render::level_lines::PassagePicture`, which
says whether this line offer keeps the old tiled front. During horizontal departure it also
supplies the aligned start in `types::Position`. The station's escape-active fact enters the
passage as `rooms::doors::EscapeContext`. A doorway's passage content marks whether
its leftward escape departure leads from the falling-tile room to the elevator. When both
facts hold, the passage gives `render::level_lines::ShaftDeparture`, carrying that
same aligned start.

**Front preparation.** `render::level_lines::FrontPreparation` carries the view in
`types::Position` and the front displacement in `types::Pair<i16>`. Ordinary play supplies
[world-quake](world-quake.md)'s front displacement. A passage supplies zero displacement.
The picture keeps the prepared front scroll even when the display skips the picture.

**Back preparation.** The receiving `render::level_lines::BackPreparation` takes
one of two offers. The passage offers the service view of a movement on the qualifying shaft
slide. The ordinary play runner offers its carried room view when the turn supplies
[world-quake](world-quake.md)'s effect output, including an output with zero displacement.
Both views are `types::Position`. Ordinary preparation supplies the effect's back displacement
in `types::Pair<i16>`, each axis from -3 to 3 px, in the quake's directions. An ordinary turn
with no quake output, a passage cut with no shaft movement and a room preparation cut without
either producer give no offer. The shaft-slide offer has zero shake.

**Back output.** `render::level_lines::BackScroll` gives the encoder an optional newly
prepared scroll and the optional carried value available to publish. Both use
`types::Pair<types::Px>`. The platform owns the scroll publication opportunity. On the shaft
slide, it can publish scroll on a cut where the game's frame completion is still pending.

Mechanisms: none

## Quantities

| Quantity | Units and type | Read by |
| --- | --- | --- |
| front-picture alignment | `render::level_lines::FrontAlignment`, a pair of whole-pixel offsets modulo 65,536 | `SlideKeepsTheFrontAligned`, `LinesGoToTheFrontPicture` |
| prepared front scroll | `types::Pair<types::Px>`, whole pixels modulo 65,536 | `SlideKeepsTheFrontAligned`, output |
| back-picture anchor | optional `render::level_lines::ShaftAnchor`, a pair of whole-pixel positions modulo 65,536 | `ShaftBackgroundTravels` |
| prepared back scroll | `types::Pair<types::Px>`, whole pixels modulo 65,536 | `ShaftBackgroundTravels`, output |
| first destination block in the front picture | `render::level_lines::PlacedLine`, whole blocks. x is 0 to 4111, y is 0 to 4110 | output |

Carry and restore front alignment, the optional anchor and both prepared scrolls. A fresh
picture starts with zero front alignment, no anchor and the two supplied scrolls.
Loading destination contents during the slide leaves these carried values intact.

### SlideKeepsTheFrontAligned
- summary: the front picture keeps its alignment when the horizontal slide puts the view behind
  its arrival point.
- source: [FrontDeparture::alignment](../../../crates/clean/render/src/level_lines/front.rs)
- kind: mechanic and output.
- switch: none.
- checked: oracle (P-left-record, P-right-record); constructed (P-alignment-wrap,
  P-prior-shaken-scroll).
- params: none.
- Horizontal [SettingOff](world-doors.md#settingoff) → on each axis the aligned start is the
  position from which the first step is about to move. Set front alignment to the prior prepared
  front scroll less the aligned start's whole-pixel position, modulo 65,536.
- Later steps use that alignment. Without a new horizontal departure this rule leaves it as it
  was.
- On a front preparation, first apply any departure on this cut. Add alignment and front
  displacement to the view's whole pixels on each axis, modulo 65,536. Keep the result as
  the prepared front scroll. A cut without a front preparation keeps the previous scroll.

### LinesGoToTheFrontPicture
- summary: a line appears in the tiled front picture when the view exposes it.
- source: [BackgroundPicture::front](../../../crates/clean/render/src/level_lines/picture.rs)
- kind: output.
- switch: none.
- checked: oracle (P-left-record, P-right-record, P-shaft-old-front, P-shaft-turning-front,
  P-ordinary-turning); constructed (P-front-both, P-turning,
  P-old-before, P-old-first-arrival, P-turning-after-arrival, P-restore-live, P-picture-limit).
- params: see [the room lines mechanism](world-level-exposure.md#linesastheviewmoves).
- During [BeforeTheSlide](world-doors.md#building) and
  [Arriving](world-doors.md#arriving) before its first work start completes → the passage
  keeps the old tiled front for the offer. It takes precedence over the destination form.
- An old tiled front kept by the passage, or a tiled destination without that override →
  place each line using the service view's whole-pixel coordinates plus the
  front alignment, on each axis modulo 65,536. Use the alignment before temporary front shake.
  Divide the resulting nonnegative pixel parts
  by 16, dropping any remainder, then add the line's edge distance on its moving axis. Keep
  the column and row order the room lines mechanism gives. The encoder wraps these coordinates
  to the front picture's actual dimensions.
- Turning destination without the old-front opportunity → no tiled front lines.

### ShaftBackgroundTravels
- summary: the back picture follows the view after the escape slide toward the elevator.
- source: [BackgroundPicture::back](../../../crates/clean/render/src/level_lines/picture.rs)
- kind: mechanic and output.
- switch: none.
- checked: oracle (P-left-record, P-shaft-next-record, P-shaft-old-front, P-shaft-passage-hold);
  constructed (P-shaft-quake, P-shaft-unset, P-shaft-no-pass, P-other-left, P-restore-live,
  P-back-tiled-destination, P-ordinary-quiet).
- params: none.
- The leftward departure in the station's escape from the falling-tile room to the elevator
  → the passage gives a shaft departure with the aligned start. Take its whole-pixel pair as
  the back anchor. The event belongs to the passage, which has the held doorway and the
  station's escape context. Other leftward departures give no such event.
- Each movement offer from that shaft slide with the anchor set → prepare its service view with
  zero shake, including the departure cut after taking its anchor. This also runs while
  the old tiled front is in effect. A held slide cut supplies no movement offer.
- Ordinary back preparation for a turning destination with an anchor → prepare its carried view
  with the quake displacement. A zero displacement still prepares scroll.
- To prepare, replace the prepared back scroll with that view's whole-pixel pair less the
  anchor plus the back shake, modulo 65,536 on each axis, and offer that new value.
- Other cuts leave the prepared scroll as it was and offer no replacement. When an anchor
  exists, the publisher can use the prepared scroll on any publishing cut, including a cut
  with no replacement. Without an anchor this rule supplies no back scroll to publish.
