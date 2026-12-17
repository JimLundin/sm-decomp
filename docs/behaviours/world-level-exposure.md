# Room lines entering view

When the view reaches a new row or column of the room, the room picture needs a line of blocks.
Vectors: [world-level-exposure.toml](../../scenarios/vectors/world-level-exposure.toml).

## Header

**Area crate.** `camera` owns recognition of a level line. This is the mechanism for ordinary
following and a door slide. [world-camera](world-camera.md) supplies `camera::ViewPosition`.
[world-doors](world-doors.md#settingoff) supplies the slide's start, direction and movement
opportunity. Read those through `camera::ExposureTurn` (**to add**), with view and movement in the
existing `camera::ViewPosition` and `types::Position`. The directions are the doors' own.

Mechanisms: none

**Exchange.** The front background receives `render::level_lines::LevelLine` (**to add**).
The line has a row or column and its first room block, a signed pair. Blocks outside the room can
be named while a slide crosses the room boundary. `LevelLine` carries the edge distance on the
line's moving axis so presentation can apply it to its scroll. The picture's mode, scroll,
room art and display layout belong to [world-background-picture](world-background-picture.md).

**Replaces.** The line selection and source coordinates in game's
`production/played/room_bg1.rs`: `prepare_passage_bg1`, `start_horizontal_bg1`,
`prepare_bg1`, and the room-coordinate parts of `block_at` and `edge`.
The preceding camera at an ordinary frame's start can differ from the last view the exposure
pass has serviced. See the decode and gap notes for the cut evidence and change from the base.

## Quantities

| Quantity | Units and type | Read by |
| --- | --- | --- |
| view the camera gives | `camera::ViewPosition`, px and subpixels | `LinesAsTheViewMoves`, `FirstSlideLine` |
| last serviced view block | `camera::ExposureState`, signed pair in 16 px blocks | `LinesAsTheViewMoves`, output for save and restore |
| edge distance | `render::level_lines::LevelLine`, whole blocks | output |
| line's first block | `render::level_lines::LevelLine`, signed room-block coordinates | output |

For the camera's block pair, interpret each coordinate's whole-pixel part as signed 16-bit
and floor-divide by 16. On each serviced cut, the caller can carry and restore the last serviced
pair independently of where the view currently stands. Installing a complete room picture
can align it to the view supplied with that picture. A cut without a line service keeps it.

### LinesAsTheViewMoves
- summary: the room picture fills the far or near edge when the view enters a different block.
- kind: mechanic and output.
- switch: none.
- checked: oracle (L-right-record, L-left-record, L-down-record, L-up-record,
  L-diagonal-record, L-view-already-there); constructed (L-same-block, L-many-blocks).
- params: blocks are 16 px; the edge distances right, left, down and up are 16, 0, 15 and 1 blocks.
- A line-service cut with the same block on an axis as last serviced → no line on that axis.
- A line-service cut with a different block on x → one column beginning at the new view's
  block row, at the new block column plus the right or left edge distance in the direction of
  travel. It is 16 blocks tall.
- A line-service cut with a different block on y → one row beginning at the new view's block
  column, at the new block row plus the down or up edge distance in the direction of travel.
  It is 17 blocks across.
- Both axes change → use the new block pair for each line. A move spanning several blocks on an
  axis still produces one edge line. When both are offered, give the column before the row.
- Each axis that changes takes its new block into the last serviced pair, including when
  presentation has no tiled front. Travel direction is the sign of the new block minus the
  last serviced block, taking the difference as signed 16-bit.

### FirstSlideLine
- summary: setting off through a horizontal doorway shows the leading column immediately.
- kind: mechanic and output.
- switch: none.
- checked: oracle (L-slide-left-record, L-slide-right-record); constructed (L-slide-hold,
  L-slide-place, L-slide-follows, L-slide-right-same-block).
- params: the column's edge distances and height are those of `LinesAsTheViewMoves`.
- [SettingOff](world-doors.md#settingoff) through a horizontal door → give one leading column
  even if the aligned start and its first step are in the same block. Use the new view on both
  axes and the door's direction. Take the new view's block pair as last serviced, so the
  realignment alone produces no row.
- Subsequent [Sliding](world-doors.md#sliding) movement whose view is exactly the previous view
  plus the movement, using the view's wrapping arithmetic → service that view as in
  `LinesAsTheViewMoves`.
- A cut with no slide movement, or with a view placed somewhere other than that movement
  reaches → no new line on this path. The picture placed by a vertical door before, at the
  start of, or at the end of the slide has its own evidence boundary in the gap notes.

## Order that matters

The play runner offers the view it uses for the frame's room picture after the chosen camera
turn. During a passage, the slide's offer uses the next room's view and the passage picture
sees its line before the loader's next picture work. A passage cut that has no slide offer can
place the carried view without implying a line.
