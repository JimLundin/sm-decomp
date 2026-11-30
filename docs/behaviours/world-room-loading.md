# Room loading

## Header

Room loading carries out the room calls in [Doors](world-doors.md#15-the-rooms-calls), starts the
first room, and publishes the new map location when passage ends. Door passage owns the call
schedule. The room version comes from run progress. Room blocks own cell construction and edits.
[Intro rooms](world-intro-rooms.md) supply intro collision to movement through the same
`GridCell` and `World` query contract used in play. [Shaft entry](world-shaft-entry.md) owns shaft
view and closure rules. Station actors own their placement, motion and palette choices. Room
loading selects the content and orders its visible effects.

Mechanisms: types::palette

This spec replaces the rules in game's `production/room_loading.rs` for `contents`, `suit`,
`load`, `placed` and `actors_of`, and `map_room`. In
`production/played/passage.rs` it replaces the decisions in `load`, `place_actors`,
`publish_tileset`, `passed` and `finish_passage`. Video executes the selected tile, palette and
layer operations on its platform.

## Quantities

| Quantity | Units and type | Read by |
| --- | --- | --- |
| Visible and target palettes | Shared palette, 16 rows of 16 colours | output, door fade |
| Actor phase | clearing with a slot, graphics, placement | FinishRoomLoad, RoomContents |
| Pending actor placement | bool | RoomContents, FinishRoomLoad |
| Published map location | HUD room, origin in screen cells and size in blocks | output |
| Vent mount points | station actor slots and room pixel positions | station actors |
| Room and version | typed identities; version chosen by progress | RoomTiles, RoomContents |

A load receives the held doorway, the door report, actor phase, and the selected room version.
It also receives the shaft view and station stage when those affect placement. It returns new
room state and typed effects for the consumers. Pending actor placement is writable and readable
when saving or restoring the model.

### RoomTiles
- summary: The arriving room gets its tile art and its colours are ready for the fade.
- kind: output
- switch: none
- checked: constructed (C-tiles)
- `FetchTiles` with a held doorway → request the selected version's tileset and replace the
  prefix of the target palette supplied by that tileset. Keep the visible palette and the
  rest of the target palette [C-tiles].

### RoomContents
- summary: The new room's shots, actors and suit get their colours.
- kind: output
- switch: none
- checked: constructed (C-clearing, C-graphics, C-place)
- Contents fetched or actors still pending → put the selected beam colours in sprite row 6
  of both palettes, and the flash and common colours in target sprite rows 0 and 5
  [C-clearing, C-graphics, C-place].
- Graphics or placement → put each enemy's colours in its target sprite row
  [C-graphics, C-place].
- Placement → apply the station actors' target colours and put the selected suit in target
  sprite row 4. Select Gravity when enabled, otherwise Varia when enabled, otherwise Power
  [C-place].
- Normal fetch → place actors on that cut. For the escape exit from Ridley's room and a shaft
  entry with a closing anchor, keep placement pending and use the supplied actor phase
  [C-dispatch].

### StationPlacements
- summary: Station doors face their openings and shaft vents turn with the shaft.
- kind: mechanic and output
- switch: none
- checked: original only (station placement)
- Door or getaway wall → use the content facing. Ridley's door → face right. Shaft door →
  face left. The shaft overlay takes a left-facing door's palette choice and supplies its
  position to the shaft actor.
- Shaft-mounted vent with an overlay in an affine escape shaft → mount at the indicated
  actor slot, facing left or right as supplied by content. Plain vents face up, left, down
  or right as supplied by content. Every placed vent takes one draw of the shared random
  sequence in placement order.
- Mounted vent outside these conditions or an unsupported enemy in the station population →
  refuse the placement and retain the incoming random state.

### RoomCalls
- summary: The old room clears away and the next room becomes ready during the passage.
- kind: timing and output
- switch: none
- checked: constructed (C-dispatch)
- No held doorway → keep room and actor placement state, with no load effects [C-dispatch].
- `LeaveRoom` → release line effects on the old room view [C-dispatch].
- `BuildRoom` → take the destination's constructed blocks and scrolls, preserve the displayed
  view through the build and notify shaft entry that the room has been built [C-dispatch].
- `FetchContents` → apply the shaft entry's view and closing answers to the room, and apply
  [RoomContents](#roomcontents) [C-dispatch].
- `DrawTopRow`, `AnimateTiles`, `PlayMusic` and `ReadLiquid` → each remains with its
  consumer as defined by the door calls. These calls add no palette writes or room swaps
  [C-dispatch].

### FinishRoomLoad
- summary: The new room's map location appears when ordinary play resumes.
- kind: timing and output
- switch: none
- checked: constructed (C-finish)
- A new room is ready → install it. A pending population with a clearing phase → clear slots
  before the first live slot. A pending population with a graphics phase → clear all old
  station actors. Completed placement → clear the pending state [C-finish].
- The door report enables blocks → run blocks against the installed room [C-finish].
- Door passage returns to play with a destination → publish the map for that destination.
  The map origin keeps the horizontal cell and adds one to the vertical cell. Each dimension in
  blocks is `screens * 16` [C-finish].

## Order that matters

A first room takes its tileset colours before its contents colours and publishes its map
without a passage. On a room contents cut, beam, flash and common rows precede the enemy
rows in population order. Station actor colours follow the enemies, with Ridley's room
colours before its doors' colours in placement order. The suit row comes last. Door shades
begin at the second colour in their row. A shaft overlay's final door shades take effect
after the ordinary contents colours.

The load selects tile art when the door call fetches tiles. Enemy tile publication follows
the supplied transfer cut and uses the destination version. Shaft background and raster
publication use the shaft view and its work state. Video takes typed effects rather than
door phases. Keep the following effect payloads in their consumers' existing types.

| Effect | Payload | Consumer |
| --- | --- | --- |
| Install tileset | selected tile sheet | room video |
| Install enemy tiles | destination enemy tile patches | room video |
| Publish shaft overlay | shaft overlay placement and art | room video |
| Advance shaft background | shaft background work and destination view | room video |
| Publish shaft raster | shaft raster art | room video |
| Reset or finish Ridley main screen | reset or selected line-effect data | room video |
| Clear station actors | clear before slot or clear whole population | station |
| Run room blocks | installed room | room blocks |
