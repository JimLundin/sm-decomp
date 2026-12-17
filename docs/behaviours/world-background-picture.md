# Backgrounds during play and a passage

A passage can keep the old front picture while its view begins to travel, including when it
leads to the shaft's turning picture.
Vectors: [world-background-picture.toml](../../scenarios/vectors/world-background-picture.toml).

## Header

Mechanism spec: [room lines entering view](world-level-exposure.md).

**Area crate.** `render`. The room lines mechanism gives
`render::level_lines::LevelLine` (**to add**). The [room's load](world-room-loader.md) supplies
the front picture's form as `render::level_lines::FrontPicture` (**to add**), tiled or turning,
and leaves room cell look resolution with the encoder. The passage gives its picture opportunity as
`render::level_lines::PassagePicture` (**to add**), and its shaft departure as
`render::level_lines::ShaftDeparture` (**to add**).
[world-quake](world-quake.md) supplies the back offset as `effects::quake::Offset`; the receiving
picture already works with a `types::Pair<i16>`. The view is supplied in `camera::ViewPosition`'s
`types::Position`. Outputs are addressed block lines and back scroll for the encoder.

Mechanisms: none

**Replaces.** Game's `production/played/room_bg1.rs`:
`shows_the_old_mode`, the mode branch of `expose_bg1`, the background portions of
`start_horizontal_bg1`, `block_at` and `edge`. In `production/played/room_video.rs`,
`start_shaft_bg2_scroll`, `prepare_shaft_bg2_scroll` and their retained offsets. The
formation of tile words, lookup and orientation of block art, destination wrapping and tile
transfer pacing use the encoder.

## Quantities

| Quantity | Units and type | Read by |
| --- | --- | --- |
| front-picture alignment | `render::level_lines::FrontAlignment`, a pair of whole-pixel offsets modulo 65,536 | `SlideKeepsTheFrontAligned`, `LinesGoToTheFrontPicture` |
| back-picture anchor | optional `render::level_lines::ShaftAnchor`, a pair of whole-pixel positions modulo 65,536 | `ShaftBackgroundTravels` |
| scroll for the back picture | `types::Pair<types::Px>`, whole pixels modulo 65,536 | output |
| first destination block in the front picture | `render::level_lines::PlacedLine`, whole blocks in the front picture's scroll space | output |

The front alignment and the optional back anchor are carried between cuts, both readable and
restorable. Fresh picture state has zero front alignment and no back anchor. The front offsets
can also be supplied when starting from an existing picture. A qualifying departure
replaces the back anchor. On a publishing cut with an anchor, the encoder publishes the prepared
back scroll, even if this cut supplied no replacement. Publication follows the passage
and the normal frame publisher.

### SlideKeepsTheFrontAligned
- summary: the front picture keeps its alignment when the horizontal slide puts the view behind
  its arrival point.
- kind: mechanic and output.
- switch: none.
- checked: oracle (P-left-record, P-right-record); constructed (P-alignment-wrap).
- params: none.
- Horizontal [SettingOff](world-doors.md#settingoff) → on each axis the aligned start is the
  slide's first view less its step, before taking whole-pixel parts. Add the old view's
  whole-pixel position less that aligned start's whole-pixel position to front alignment,
  modulo 65,536.
- Later steps use that alignment. Without a new horizontal departure this rule leaves it as it
  was.

### LinesGoToTheFrontPicture
- summary: a line appears in the tiled front picture when the view exposes it.
- kind: output.
- switch: none.
- checked: oracle (P-left-record, P-right-record, P-shaft-old-front, P-shaft-turning-front,
  P-ordinary-turning); constructed (P-front-both, P-turning,
  P-old-before, P-old-first-arrival, P-turning-after-arrival).
- params: see [the room lines mechanism](world-level-exposure.md#linesastheviewmoves).
- A tiled front → place each line using the current view's whole-pixel coordinates plus the
  front alignment, on each axis modulo 65,536. Use the alignment before temporary front shake.
  Divide the resulting nonnegative pixel parts
  by 16, dropping any remainder, then add the line's edge distance on its moving axis. Keep
  the column and row order the room lines mechanism gives. The encoder wraps these coordinates
  to the front picture's actual dimensions.
- During [BeforeTheSlide](world-doors.md#building) and the cut starting in
  [Arriving](world-doors.md#arriving) with no work starts yet → take the tiled arm for a line
  offered on that cut.
- Other cuts with a turning front → no tiled front lines.

### ShaftBackgroundTravels
- summary: the back picture follows the view after the escape slide toward the elevator.
- kind: mechanic and output.
- switch: none.
- checked: oracle (P-left-record, P-shaft-next-record); constructed (P-shaft-quake,
  P-shaft-unset, P-shaft-no-pass, P-other-left).
- params: none.
- The leftward departure in the station's escape from the falling-tile room to the elevator
  → the passage gives a shaft departure with the aligned start. Take its whole-pixel pair as
  the back anchor. The event belongs to the passage, which has the held doorway and the
  station's escape context. Other leftward departures give no such event.
- A turning picture's scroll preparation with the back anchor present and a back shake
  supplied → give the view's whole-pixel pair less the anchor plus the back shake, modulo
  65,536 on each axis.
- With no anchor, no turning-picture preparation or no shake supplied → no back scroll
  change offered. A supplied shake of zero still prepares the scroll.
