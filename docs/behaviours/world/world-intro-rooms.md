# The intro's playable rooms

[Example vectors](../../../scenarios/vectors/world-intro-rooms.toml)

Mechanisms: types::room_cell

Room loader: [the room loader](world-room-loader.md)'s `FlashbackLoad` row.

Room loading supplies the collision geometry for the Zebes fight and the baby's discovery, and
places Samus in the room it opens. The intro selects the room. The [block owner](world-blocks.md)
supplies cell reactions, and [Samus's movement](../samus/samus-movement.md) decides what happens
when she
reaches a cell. [The intro](../screens/screens-intro.md) owns the background picture and gives the
order to
open the room. [Samus at the start of the intro](../samus/samus-intro-entry.md) supplies the actor
this
room places. [RememberIntroPose](../samus/samus-intro-turns.md#rememberintropose) records her
standing-left
placement in her pose history; whether her clip starts or keeps is samus-appearance's
[PlacedStandingLeft](../samus/samus-appearance.md#placedstandingleft). This covers the collision
grid handoff
and her placement within [room loading](world-room-loader.md).

The grid uses the shared `types::room_cell::RoomCell`. The room content supplies the loaded
cells' kinds and looks. The opening rule determines the marks.

Positions are signed 16.16 pixels. The two halves of a position are its whole pixel and its
fraction.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Room start | Which flashback opens: the Zebes fight or the discovery | ShowIntroRoom, PlaceSamusInIntroRoom |
| Room size | Grid width and height in 16 px cells | ShowIntroRoom, movement |
| Collision cells | Row-major sequence of `RoomCell` values over every backed cell | ShowIntroRoom, movement |
| Cell marks | `room_cell::Mark` per backed cell, which says how a cell meets Samus or a shot | ShowIntroRoom, movement |
| Intro room content | Grid size and a sequence of collision cells from the room's top left | ShowIntroRoom |
| Her centre and previous centre | Two positions in pixels | movement, output |
| Her selected item | Selection in the item owner's type | samus-appearance, weapons, output |
| Demo pad | Held and new presses of the recorded controls | demo controls, output |

Cells: width and height count columns and rows. Each block represents one cell. The room keeps a
fixed number of backed cells, at least as many as any grid it opens. A neutral mark has the room's
default collision detail and no response to a touch or shot. The neutral mark in this grid is
`Mark::Number(0)`.

The room start names the flashback, and each flashback has its own rule for the marks and its
own placement. The intro room content holds what the flashback's geometry is. Its loaded cells
are whole rows of the grid's width, no more rows than the grid's height, and no more cells than
the backed cells. Content outside that shape is refused where it is imported, not by these rules.

### ShowIntroRoom

- kind: mechanic.
- summary: each flashback opens its own room for the demo to play in.
- params: the room size and its collision cells are content.
- switch: Fixed.
- The Zebes fight starts → set the grid to the content's size and place its collision cells
  row by row from the top left, row `r` starting at cell `r × width` of the new width. Copy
  the loaded kinds and looks. Clear every backed cell's mark to neutral. Keep the kinds and
  looks beyond the loaded area [C-fight-room, C-fight-resizes, C-fight-keeps-tail-kinds].
- The discovery starts → set the grid to the content's size and place its collision cells
  row by row from the top left, row `r` starting at cell `r × width` of the new width.
  Copy the loaded kinds and looks. Keep every backed cell's mark as it was at that position,
  including marks inside the loaded area. Keep the kinds and looks beyond the loaded area
  [C-discovery-room, C-discovery-rows, C-discovery-keeps-typed-marks].
- A room turn or a cut between turns without a start keeps the room loading state
  [C-room-kept].
- checked: oracle (the room starts at `any-intro-2219:0` and `any-intro-2219:1298`), constructed.
  C-room-kept only shows that a call without a start changes nothing. The replay's interrupted
  cuts witness the keep across a pending cut (movie frames 2,219 and 3,517).

The fight's loaded area is 16 columns by 14 rows within a grid of 16 by 16 cells. The
discovery's loaded area is 32 columns by 12 rows within a grid of 32 by 16 cells. This domain
holds the first 512 cells and their marks. Both first room turns meet the square floor
supplied by those rooms.

### PlaceSamusInIntroRoom

- kind: mechanic.
- summary: Samus appears at her own spot in each flashback, with the item that scene shows.
- params: fight centre (155, 115) px with missiles selected; discovery centre (376, 147) px with
  nothing selected.
- switch: Fixed.
- The Zebes fight starts → set the whole pixels of her centre and of her previous centre to
  (155, 115) px. Each of the four fractions keeps its value. Select missiles. Leave the demo
  pad with no held or new press. Her pose is the same standing-left placement as the handoff:
  her pose and her pose choices are samus-movement's `TheIntroStandsHerLeft`, and the pose
  history is samus-intro-turns' RememberIntroPose; this entry holds no pose
  [C-fight-place, C-fight-place-fractions].
- The discovery starts → set the whole pixels of her centre and of her previous centre to
  (376, 147) px. Each of the four fractions keeps its value. Select nothing. Leave the demo
  pad with no held or new press. Her pose is the same standing-left placement as the handoff:
  her pose and her pose choices are samus-movement's `TheIntroStandsHerLeft`, and the pose
  history is samus-intro-turns' RememberIntroPose; this entry holds no pose
  [C-discovery-place].
- checked: oracle (the actor at the room starts `any-intro-2219:0` and `any-intro-2219:1298`),
  constructed.

## Order that matters

The selected room is available for the demo's first turn. If the cut interrupts the start
before that turn, the room is already visible to the collision reader, Samus is already at her
placement and the first turn has yet to run. Keep the same room across that cut.

## Source references

- [clean/rooms/src/intro_rooms/state.rs](../../../crates/clean/rooms/src/intro_rooms/state.rs)
  - `ShowIntroRoom` (`BackedCell::block`, `BackedCell::mark`, `CellMark`, `CollisionGrid::size`,
    `GridSize`, `RoomStart`)
- [src/placement.rs](../../../crates/clean/rooms/src/intro_rooms/placement.rs)
  - `PlaceSamusInIntroRoom` (`DISCOVERY_SPOT`, `FIGHT_SPOT`, module, `place_samus_in_intro_room`)
- [src/room.rs](../../../crates/clean/rooms/src/intro_rooms/room.rs)
  - `ShowIntroRoom` (module, `marks_on_opening`, `show_intro_room`)
