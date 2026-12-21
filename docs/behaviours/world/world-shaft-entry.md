# Entering the Ceres shaft during the escape

[Example vectors](../../../scenarios/vectors/world-shaft-entry.toml)

Mechanisms: types::room_cell

Room loader: [the room loader](world-room-loader.md)'s `RoomLoadSetsUp` rows (an entrance's rule
and a version's setup), and its `RoomLoadLetsGo` and `RoomLoadResetsView` rows.

[room loading](world-room-loader.md) prepares the destination passage,
the collision cells at the door, and the shaft's first view. It also turns the view back
when she leaves the shaft. It uses the doorway chosen by
[the passage](world-doors.md) and the destination version selected by progress. [World blocks](world-blocks.md)
owns the short-lived placement that closes the door. [Ceres haze](world-haze.md)
owns the haze after the [room setup](world-room-loader.md#roomloadsetsup) gives it a colour.
[Out of scope](#out-of-scope-and-who-supplies-it) names what other domains supply, including
the transform the screen shows. The shaft reads and writes the shared
`types::room_cell::RoomCell` supplied by the live room grid.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Room mode request | The background mode the screen uses below the HUD: tiled or affine | The display |
| Affine view | Enabled or disabled | The display |
| Matrix | Signed 8.8 values in A, B, C, D order | The display |
| View split | Lines of the HUD's tiled mode at the top of the screen before the room mode, or none | The display |
| Pivot | Whole pixels from the room transform's origin, x then y | The display |
| First rotation sample | The centred sample, with the next sample toward clockwise rotation | The room's rotation |
| First hold | Whole turns before the first rotation table sample, counted down once rotation starts | The room's rotation |
| Door cells | Four `RoomCell` values vertically, starting at the placement's anchor | Movement, world blocks |
| Temporary placement | The pending door placement, which lives until the first block-script turn | World blocks |

Cells: the room grid counts cells of 16 px and starts at its top left. The four door
cells keep their looks, flips and marks. The shaft's escape version is 16 cells wide
and 48 high. Its closing placement is at column 15, row 38, with both counted from 0.

### ShaftViewStarts

- kind: mechanic.
- summary: the way into the shaft prepares the flat view before it tilts.
- params: split 31 lines, pivot (128, 1008) px, initial rotation hold 60 turns.
- switch: Fixed.
- Room loading runs the shaft's entry setup, in the passage or as the game starts in the
  shaft → enable the affine view and request the affine mode for the room. Set the identity
  matrix and the shaft pivot. Seed the centred rotation sample with its first direction and
  hold. Split the screen into 31 lines of the HUD's tiled mode, then the room mode
  [C-shaft-view, R-entry-setup].
- checked: oracle (R-entry-setup), constructed.

The setup carries the HUD mode and the affine outside and mirror settings as they were.
Scroll comes from the passage as it moves the view.
[The background picture](world-background-picture.md#shaftbackgroundtravels) anchors the back
scroll on the qualifying departure. The setup stores the starting hold before
rotation is enabled, and the room's rotation owns counting from that hold.

### ShaftViewEnds

- kind: mechanic.
- summary: leaving the shaft turns the screen back to its tiled view.
- params: none.
- switch: Fixed.
- On a passage cut, shaft entry takes the `rooms::doors::Report` and the old
  `rooms::shaft_entry::state::RoomView`. The report's line-effects end → end the
  split, so the whole screen uses the HUD's tiled mode. This holds for every
  doorway [C-split-ends, R-exit-split-ends].
- A passage report without the line-effects end → the room view stays as it is
  [C-split-held].
- A start load lets the old line effects go (`RoomLoadLetsGo`) → apply the same
  end to the old view [C-start-split-ends; world-room-loader's RL-start-whole].
- The passage loads the next room → for every room built, disable the affine view. The
  room mode request, the matrix, the pivot and the rotation seed keep their values
  [C-view-across-build, R-exit-built].
- The passage reaches the exit setup from the shaft → disable the affine view and return the
  room mode request to the tiled mode. The matrix, the pivot and the rotation seed keep their
  values [C-shaft-exit, R-exit-setup].
- checked: oracle (R-exit-split-ends, R-exit-built, R-exit-setup), constructed.

The room mode request, the matrix, the pivot and the rotation seed carry across the next rooms
until a door setup changes them. The affine view and the split don't carry: every passage ends
the split, and every room it builds starts with the affine view disabled.

### ShaftDoorSeals

- kind: mechanic.
- summary: the shaft's escape setup makes the four door cells solid.
- params: the placement's top cell is supplied by room content.
- switch: Fixed.
- The escape version starts its room setup → make the four door cells solid, whatever
  kind each had. Keep each changed cell's complete look and mark. Keep every cell outside
  the four-cell placement as it was. Keep a temporary placement for the four cells
  [C-seal-door, C-seal-keeps-typed-marks]. The shaft's escape version also places a haze
  through the room loader's `RoomLoadSetsUp`.
- The temporary placement takes its first block-script turn → retire it with
  the four cells still solid [C-seal-placement-retires].
- The ordinary version starts its room setup → the cells and the placement are unchanged
  [C-ordinary-keeps-door].
- checked: oracle (R-entry-setup, R-placement-retired), constructed.

Room loading runs a version's setup each time it loads the shaft: in the passage, and as the
game starts for the ordinary version. The new solid cells keep Samus's position and the slide's
schedule. The haze's colour is the haze's own choice.

## Order that matters

Select and build the destination room before running these effects. The shaft's view and
closed door are ready in the passage's one load (world-room-loader's `PassageLoad`), with the
rest of the room and its actors; the frames after it are the slide's, with the room dark, and
show neither. The slide continues, and the placement retires on the first block-script turn,
the blocks' run as the slide ends (world-doors' `Arriving`, `WhatRuns`). So the setup always
comes first and that turn retires the placement, with the four cells solid: two steps, the setup
then the block-script turn [C-seal-and-retire-same-turn].

## Out of scope, and who supplies it

- **The transform on screen (the display, E4):** on every cut where the HUD's or the room's mode
  request is the affine mode, the display shows the matrix and pivot. Otherwise it keeps the
  last ones it showed. So the screen takes the setup's identity matrix and shaft pivot on the
  setup's cut, while the screen still shows the HUD's tiled mode, and keeps them after the exit
  setup. The display also shows the screen's modes.
- **The other hazes ([Ceres haze](world-haze.md)):** the ordinary version of the shaft, the
  hall and the other Ceres rooms that share the shaft's room setup also place a haze. This
  spec places it only for the escape version.
- **The shaft's tiles (room loading's platform side):** they come from the version's tileset,
  which the passage's load names for upload as it does for every room. Both versions of the shaft
  use the same tiles; the escape version's tileset differs only in its colours.
- **The later rumble, rotation and elevator arrival
  ([the Ceres actors](../boss/boss-ceres-ridley.md)).**

## Source references

- [clean/rooms/src/shaft_entry/state.rs](../../../crates/clean/rooms/src/shaft_entry/state.rs)
  - `ShaftDoorSeals` (`DoorPlacement`)
  - `ShaftViewEnds` (`RoomView`, `ScreenMode`, `ViewSplit`)
  - `ShaftViewStarts` (`HoldTurns`, `RoomView`, `RotationDirection`, `RotationSample`,
    `RotationSeed`, `ScreenLines`, `ScreenMode`, `ViewSplit`)
- [src/door.rs](../../../crates/clean/rooms/src/shaft_entry/door.rs)
  - `ShaftDoorSeals` (`CLOSING_PLACEMENT_TOP`, `DOOR_ROWS`, `FirstBlockScriptTurn`, `RoomSetup`,
    `ShaftVersion`, `block_script_turn`, `start_room_setup`)
- [src/view.rs](../../../crates/clean/rooms/src/shaft_entry/view.rs)
  - `ShaftViewEnds` (`after_call`, `after_door_setup`)
  - `ShaftViewStarts` (`FIRST_HOLD`, `HUD_LINES`, `IDENTITY`, `SHAFT_ENTRY_VIEW`, `SHAFT_PIVOT`,
    `after_door_setup`)
