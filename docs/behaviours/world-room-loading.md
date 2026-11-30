# Room loading

## Header

Room loading carries out the room calls in [Doors](world-doors.md#15-the-rooms-calls), starts the
first room, and publishes the new map location when passage ends. Door passage owns the call
schedule. The room version comes from run progress. Room blocks own cell construction and edits.
[Intro rooms](world-intro-rooms.md) supply intro collision to movement through the same
`GridCell` and `World` query contract used in play. [Shaft entry](world-shaft-entry.md) owns shaft
view and closure rules. Station actors own their initial state, motion and palette
choices. Room loading
selects their kind, facing, mount and position, then orders the visible effects.

Mechanisms: types::palette, types::random

## Quantities

| Quantity | Units and type | Read by |
| --- | --- | --- |
| Visible and target palettes | Shared palette, 16 rows of 16 colours | output, door fade |
| Actor phase | clearing with a slot, graphics, placement | FinishRoomLoad, RoomContents |
| Pending actor placement | bool | RoomContents, FinishRoomLoad |
| Current suit | Appearance's `Suit` | RoomContents |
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
  sprite row 4. Read [Appearance's current suit](samus-appearance.md#112-current-observations)
  [C-place].
- Normal fetch → use the placement phase on that cut [C-dispatch-immediate].
- Fetch on the escape exit from Ridley's room or on a shaft entry with a closing anchor →
  keep placement pending and use the supplied actor phase [C-dispatch].
- Held doorway with pending placement → keep composing on every cut, including a tile fetch
  and a cut without a room call. A pending placement cut clears pending after placement
  [C-dispatch, C-finish].
- Palette writes overlap → beam, flash and common rows come before enemy rows in population
  order. Station colours come after enemy rows, with Ridley's room colours before doors in
  placement order. Door shades start at the second colour. The suit row comes last
  [C-graphics, C-place].

### StationPlacements
- summary: Station doors face their openings and shaft vents turn with the shaft.
- kind: mechanic and output
- switch: none
- checked: constructed (C-station, C-station-refused)
- Door or getaway wall → use the content facing. Ridley's door → face right. Shaft door →
  face left. The shaft overlay takes a left-facing door's palette choice and supplies its
  position to the shaft actor. It occupies no door slot [C-station].
- Deferred placement at a shaft-entry doorway with affine view, a shaft track and Escape stage →
  ask the shaft actor to place the overlay and use its final door shades after the ordinary
  contents colours [C-station].
- Shaft-mounted vent with an overlay in the admitted shaft → mount at the indicated
  actor slot, facing left or right as supplied by content. Plain vents face up, left, down
  or right as supplied by content. Every placed vent takes one draw of the shared random
  sequence in placement order [C-station].
- Mounted vent outside these conditions or an unsupported enemy in the station population →
  refuse the placement and retain the incoming random state [C-station-refused].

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
  consumer as defined by the door calls. When placement is pending, continue applying
  [RoomContents](#roomcontents) on these cuts and on a cut without a call [C-dispatch].

### FinishRoomLoad
- summary: The new room's map location appears when ordinary play resumes.
- kind: timing and output
- switch: none
- checked: constructed (C-finish)
- A new room is ready → install it. A pending population with a clearing phase → clear slots
  before the first live slot. A pending population with a graphics phase → clear all old
  station actors. Completed placement → clear the pending state [C-finish, C-finish-staged].
- The door report enables blocks → run blocks against the installed room [C-finish].
- Door passage returns to play with a destination → publish the map for that destination.
  The map origin keeps the horizontal cell and adds one to the vertical cell. Each dimension in
  blocks is `screens * 16` [C-finish].
- Passage still active → keep the previous map [C-finish-staged].

### FirstRoomLoad
- summary: A game starts with its room, station population, colours and map ready.
- kind: timing and output
- switch: none
- checked: constructed (C-first)
- Start without a doorway → use the starting room's progress-selected version, apply its tileset
  then its contents to the initial target palette, and return the constructed room, actor
  placements, target palette, initial enemy tiles and map. Place actors immediately [C-first].

### RoomVideoEffects
- summary: During passage, the next room's tiles and line effects become ready to display.
- kind: output
- switch: none
- checked: constructed (C-video)
- Shaft overlay placement returned → publish the overlay [C-video].
- Room line effects reset → reset Ridley's main screen. Finished with Ridley's room as the
  destination → finish its main screen [C-video].
- Fetch tiles with a held doorway → request the destination tile sheet. Fetch tiles without a
  held doorway → no tile request. On other calls, a changed shaft background stage in an affine
  view → request that background stage [C-video].
- Enemy transfer ready with a held doorway → request the destination enemy tile patches
  [C-video].
- Shaft raster finished, destination haze red, and destination view split → publish that
  raster [C-video].

## Order that matters

The destination view is the loaded room's view when one arrives on this cut and the current
room's view otherwise. Publish the overlay first, then the main screen effect, the tile sheet
or background stage, the enemy tile patches, and the shaft raster. Video receives effect
payloads in their consumers' existing types.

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
