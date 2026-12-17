# Backgrounds during play and a passage

A passage can keep the old front picture while its view begins to travel, including when it
leads to the shaft's turning picture.
Vectors: [world-background-picture.toml](../../scenarios/vectors/world-background-picture.toml).

## Header

**Area crate.** `render`. [Room lines entering view](world-level-exposure.md) supplies
`render::level_lines::LevelLine` (to add). The batch of lines carries the service view as
`types::Position`. This can differ from the passage's carried view.

**Destination form.** A load gives `render::level_lines::FrontPicture` (to add), tiled or
turning. It is the destination room view's form after
[RoomLoadResetsView](world-room-loader.md#roomloadresetsview) and
[RoomLoadSetsUp](world-room-loader.md#roomloadsetsup). A later room-view change that replaces
that form gives the new value. The passage can keep the old tiled front for an offer even
while that destination form is turning.

**Passage inputs.** The passage gives `render::level_lines::PassagePicture` (to add), which
says whether this line offer keeps the old tiled front. During horizontal departure it also
supplies the aligned start in `types::Position`. At that departure the picture supplies its
prior front scroll as `types::Pair<types::Px>`. The station's escape-active fact enters the
passage as `rooms::doors::EscapeContext` (to add). A doorway's passage content marks whether
its leftward escape departure leads from the falling-tile room to the elevator. When both
facts hold, the passage gives `render::level_lines::ShaftDeparture` (to add), carrying that
same aligned start.

**Back preparation.** The current destination picture's scroll preparation gives
`render::level_lines::BackPreparation` (to add), an optional view in `types::Position` with
its back shake in `types::Pair<i16>` from [world-quake](world-quake.md). The view is the
carried room view used for that preparation. A front line offer and back preparation can
occur together, either can occur alone, and neither gives a publication opportunity. The
picture hands the encoder its optional new prepared scroll and the back scroll available
to publish from the carried state. The frame publisher owns whether a cut publishes.

Mechanisms: none

## Quantities

| Quantity | Units and type | Read by |
| --- | --- | --- |
| front-picture alignment | `render::level_lines::FrontAlignment`, a pair of whole-pixel offsets modulo 65,536 | `SlideKeepsTheFrontAligned`, `LinesGoToTheFrontPicture` |
| back-picture anchor | optional `render::level_lines::ShaftAnchor`, a pair of whole-pixel positions modulo 65,536 | `ShaftBackgroundTravels` |
| prepared back scroll | `types::Pair<types::Px>`, whole pixels modulo 65,536 | `ShaftBackgroundTravels`, output |
| first destination block in the front picture | `render::level_lines::PlacedLine`, whole blocks. x is 0 to 4111, y is 0 to 4110 | output |

Carry and restore front alignment, the optional anchor and the prepared back scroll. A fresh
picture starts with zero front alignment and no anchor. Its initial prepared back scroll is
the scroll supplied with the initial picture. Loading destination contents during the slide
does not itself replace these carried values. A resume of an existing picture restores all
three, with the prepared back scroll as it stood at the saved cut.

### SlideKeepsTheFrontAligned
- summary: the front picture keeps its alignment when the horizontal slide puts the view behind
  its arrival point.
- kind: mechanic and output.
- switch: none.
- checked: oracle (P-left-record, P-right-record); constructed (P-alignment-wrap,
  P-prior-shaken-scroll).
- params: none.
- Horizontal [SettingOff](world-doors.md#settingoff) → on each axis the aligned start is the
  position from which the first step is about to move. Set front alignment to the prior front
  scroll less the aligned start's whole-pixel position, modulo 65,536.
- Later steps use that alignment. Without a new horizontal departure this rule leaves it as it
  was.

### LinesGoToTheFrontPicture
- summary: a line appears in the tiled front picture when the view exposes it.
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
- kind: mechanic and output.
- switch: none.
- checked: oracle (P-left-record, P-shaft-next-record, P-shaft-old-front);
  constructed (P-shaft-quake, P-shaft-unset, P-shaft-no-pass, P-other-left, P-restore-live,
  P-back-tiled-destination).
- params: none.
- The leftward departure in the station's escape from the falling-tile room to the elevator
  → the passage gives a shaft departure with the aligned start. Take its whole-pixel pair as
  the back anchor. The event belongs to the passage, which has the held doorway and the
  station's escape context. Other leftward departures give no such event.
- Back preparation for a turning destination, with an anchor → replace prepared back scroll
  with the preparation view's whole-pixel pair less the anchor plus the back shake, modulo
  65,536 on each axis, and offer that new value. A shake of zero still prepares scroll.
  Use the destination form, including on a cut whose front offer keeps the old tiled picture.
- Other cuts leave the prepared scroll as it was and offer no replacement. When an anchor
  exists, the publisher can use the prepared scroll on any publishing cut, including a cut
  with no replacement. Without an anchor this rule supplies no back scroll to publish.
