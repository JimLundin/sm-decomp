# Room lines entering view

When the view reaches a new row or column of the room, the room picture needs a line of blocks.
Vectors: [world-level-exposure.toml](../../scenarios/vectors/world-level-exposure.toml).

## Header

**Area crate.** `camera` owns recognition of a level line. Ordinary play supplies its room
view in `camera::ViewPosition`. The passage supplies the camera's `camera::ExposureTurn`
(**to add**) directly. A horizontal departure carries the first step's service view and
`camera::HorizontalTravel` (**to add**), left or right. Other supported slide movement carries
its service view. A placement without movement carries no service view.
The fresh picture's start carries its filled view to the camera.

Mechanisms: none

**Exchange.** The front background receives `render::level_lines::LevelLine` (**to add**).
Each line has its axis, its first room block and the edge distance along the moving axis.
A line can begin outside the room while the view crosses into it. The
[background picture](world-background-picture.md) takes the same service view in
`types::Position`. It uses the edge distance for its own picture-space placement.

## Quantities

| Quantity | Units and type | Read by |
| --- | --- | --- |
| service view | `camera::ViewPosition`, px and subpixels | `LinesAsTheViewMoves`, `FirstSlideLine` |
| last serviced view block | `camera::ExposureState`, a pair of 16 px blocks, each -2048 to 2047 | `LinesAsTheViewMoves`, output for save and restore |
| edge distance | `render::level_lines::LevelLine`, whole blocks, 0 to 16 | output |
| first room block | `render::level_lines::LevelLine`, signed room blocks. x is -2048 to 2063, y is -2048 to 2062 | output |

For the view's block pair, interpret each whole-pixel part as signed and floor-divide by 16.
An admitted start that fills a fresh complete room picture sets the last serviced pair from
the view that picture depicts. A room's contents becoming ready during a passage does not
align the pair. The first horizontal step establishes it as in `FirstSlideLine`. A cut
without a line service preserves it. An admission that resumes an already prepared picture
must restore its serviced pair, even if the current view lies in a different block.

### LinesAsTheViewMoves
- summary: the room picture fills the far or near edge when the view enters a different block.
- source: [ExposureState::play](../../crates/clean/camera/src/exposure.rs)
- kind: mechanic and output.
- switch: none.
- checked: oracle (L-right-record, L-left-record, L-down-record, L-up-record,
  L-diagonal-record, L-view-already-there); constructed (L-same-block, L-many-blocks,
  L-restore-pending, L-start-picture).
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
- source: [ExposureState::passage](../../crates/clean/camera/src/exposure.rs)
- kind: mechanic and output.
- switch: none.
- checked: oracle (L-slide-left-record, L-slide-right-record); constructed (L-slide-hold,
  L-slide-place, L-slide-follows, L-slide-right-same-block, L-slide-final-placement).
- params: the column's edge distances and height are those of `LinesAsTheViewMoves`.
- [SettingOff](world-doors.md#settingoff) through a horizontal door → give one leading column
  even if the aligned start and its first step are in the same block. Use the service view
  on both axes and the door's direction. Take the service view's block pair as last serviced,
  so the realignment alone produces no row.
- Subsequent [Sliding](world-doors.md#sliding) movement with a service view → use that view
  as in `LinesAsTheViewMoves`. A movement can offer a line before the passage places its
  final carried view. The carried view does not replace the service view on that cut.
- A cut with no movement offer → no service on this path, including a cut that only places
  the carried view. Vertical preparation and departure, and a vertical finishing movement
  that has a separate carried placement, are outside the proved passage scope.

## Order that matters

The play runner offers the view it uses for the frame's room picture after the chosen camera
turn. The passage's service view reaches the background picture before the next picture work.
If the passage offers movement and then places the carried view on the same cut, only the
movement's service view supplies the line.
