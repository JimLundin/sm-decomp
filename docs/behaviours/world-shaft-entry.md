# Entering the Ceres shaft during the escape

[Room loading](../architecture/domains.md#rooms) prepares the destination passage,
the collision cells at the door, and the shaft's first view. It also turns the view back
when she leaves the shaft. It uses the doorway chosen by
[the passage](world-doors.md) and the destination version selected by progress. [World blocks](world-blocks.md)
owns the short-lived placement that closes the door. [Ceres haze](world-haze.md)
owns the haze once the room places it, and chooses its colour. The display (E4) publishes the
screen's modes and transform, and [the Ceres actors](boss-ceres-ridley.md) own the later rumble,
rotation and elevator arrival. The shaft's tiles come from its tileset, which the passage's tile
fetch uploads as it does for every room; both versions of the shaft use the same tileset.

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Room mode request | The background mode the screen uses below the HUD: tiled or affine | The display |
| Affine view | Enabled or disabled | The display |
| Matrix | Signed 8.8 values in A, B, C, D order | The display |
| View split | Lines of the HUD's tiled mode at the top of the screen before the room mode, or none | The display |
| Pivot | Whole pixels from the room transform's origin, x then y | The display |
| Published transform | The matrix and pivot the screen shows | The display, the player |
| First rotation sample | The centred sample, with the next sample toward clockwise rotation | The room's rotation |
| First hold | Whole turns before the first rotation table sample, counted down once rotation starts | The room's rotation |
| Door cells | Four neighbouring cells vertically, starting at the placement's anchor | Movement, world blocks |
| Temporary placement | The pending door placement, which lives until the first block-script turn | World blocks |

Cells: the room grid counts cells of 16 px and starts at its top left. The four door
cells keep their looks, flips and marks. The shaft's escape version is 16 cells wide
and 48 high. Its closing placement is at column 15, row 38, with both counted from 0.

### ShaftViewStarts

- kind: mechanic.
- summary: the way into the shaft prepares the flat view before it tilts.
- params: split 31 lines, pivot (128, 1008) px, initial rotation hold 60 turns.
- switch: Fixed.
- The passage reaches the entry setup for the shaft → enable the affine view and request
  the affine mode for the room. Set the identity matrix and the shaft pivot. Seed the
  centred rotation sample with its first direction and hold. Split the screen into 31 lines
  of the HUD's tiled mode, then the room mode [C-shaft-view].
- The same setup → the published transform takes the identity matrix and the shaft pivot
  on the setup's cut [C-shaft-view, R-entry-setup].
- checked: oracle (R-entry-setup), constructed.

The setup carries the HUD mode and the affine outside and mirror settings as they were.
Scroll comes from the passage as it moves the view. The setup stores the starting hold before
rotation is enabled, and the room's rotation owns counting from that hold.

The published transform follows the room mode request: while the request is the affine mode,
the display publishes the matrix and pivot on every cut. So the published transform can change
on a cut whose screen still shows the HUD's tiled mode, as the setup's cut does.

### ShaftViewEnds

- kind: mechanic.
- summary: leaving the shaft turns the screen back to its tiled view.
- params: none.
- switch: Fixed.
- The passage lets the room's line effects go as it takes the arrival → the split ends, and
  the whole screen uses the HUD's tiled mode. This holds for every doorway
  [C-split-ends, R-exit-split-ends].
- The passage builds the next room → disable the affine view. The room mode request, the
  matrix, the pivot and the rotation seed keep their values [C-view-across-build, R-exit-built].
- The passage reaches the exit setup from the shaft → the room mode request returns to the
  tiled mode and the affine view stays disabled. The matrix, the pivot, the rotation seed and
  the published transform keep their values [C-shaft-exit, R-exit-setup].
- checked: oracle (R-exit-split-ends, R-exit-built, R-exit-setup), constructed.

The room mode request, the matrix, the pivot and the rotation seed carry across the next rooms
until a door setup changes them. The affine view and the split don't carry: every passage ends
the split, and every room it builds starts with the affine view disabled. Once the request is the
tiled mode, the published transform keeps its last values.

### ShaftDoorSeals

- kind: mechanic.
- summary: the shaft's escape setup makes the four door cells solid.
- params: the placement's top cell is supplied by room content.
- switch: Fixed.
- The escape version starts its room setup → make the four door cells solid, whatever
  kind each had, and place a haze. Keep a temporary placement for the four cells
  [C-seal-door].
- The temporary placement takes its first block-script turn → retire it with
  the four cells still solid [C-seal-placement-retires].
- The ordinary version starts its room setup → the cells and the placement are unchanged
  [C-ordinary-keeps-door].
- checked: oracle (R-entry-setup, R-placement-retired), constructed.

The new solid cells keep Samus's position and the slide's schedule. The haze's colour is
the haze's own choice.

## Order that matters

Select and build the destination room before running these effects. The shaft's
view and closed door can already be visible at an interrupted cut while the passage
is fetching the room's contents. Keep both effects through the rest of that work.
The slide continues and the block-script turn can retire the placement before the
passing work finishes. When the setup and the first block-script turn fall on one turn,
the setup comes first and the placement retires on that turn, with the four cells solid
[C-seal-and-retire-same-turn]. The destination actors may initialize between the setup
and the end of the fetch.
