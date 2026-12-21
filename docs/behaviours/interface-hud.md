# The HUD, and the mini-map: behaviour spec

Mechanisms: types::button, render::palette, render::budget, types::supplies, types::whole_energy

What the player sees in the status bar at the top of the screen while playing: the energy, its
tanks, the ammunition counts, the sign that says the reserve tanks refill on their own, which item
is selected and how Select moves the choice, and the small map of the cells around Samus, the ones
she has explored and her own cell blinking. Written behaviour first, from the oracle's records over
time. Vectors: [`scenarios/vectors/interface-hud.toml`](../../scenarios/vectors/interface-hud.toml).

## Header

Draw list: the countdown's draw is a row of [the sprite draw list](sprite-draw-list.md), in
`Countdown`.

**Exchanges.** The new-file Station handoff shares `player::controls::ControllerSample`
(add in Player) and
`types::save_files::ControlBindings` with Player. The item requests are
`hud::SelectButton` and `hud::CancelButton`. A refused assignment names its
`types::save_files::Control`.

It reads her supplies as `types::supplies::Supplies`: her energy capacity, her
reserve tanks (`types::supplies::Reserve`, with its `types::supplies::ReserveMode`) and each
ammunition's `types::supplies::Stock`. It reads her energy now as `types::WholeEnergy` and which
way she faces as `types::Facing`. The items it selects are `types::supplies::Selectable`, with
`types::supplies::Ammo`. It keeps no copy of these types. Her map and the HUD's pictures are
content, given beside each frame's inputs, so a frame's inputs hold no part of her map (§1.3).

**Old code it replaces.** Game's conversions into the HUD's copies of those types, `status` and
`facing` in `crates/game/src/production/played/hud.rs`. The HUD's items already are the shared
`Selectable` and `Ammo`, so game's matches that map each of them to itself go too: `selected_item`
in `crates/game/src/production/played/save_snapshot.rs`, `selection` in
`crates/game/src/production/played/intro_rooms.rs`, and the `Ammo` match in `status`.

The played HUD takes the frame's inputs through `HudFrame` in
`crates/game/src/production/played/hud.rs`.

**Scope.** The status bar, its mini-map, and the escape countdown displayed over the room (§5.1):
its start, its wait, its running down, its slide into the corner, its picture, where its word
and digits sit, and its running out, in frames of play and in a door's passage. It also puts up
the HUD when a new file starts at Ceres (§2). It covers what each of the HUD's cells shows from
one frame to the next, the selected item and the one-shot item, how Select and item cancel
change them, and the cells of her map she has explored. It reads the
values it shows from the domains that own them (§1.3), and draws pictures the importer supplies
(§1.4): her energy and ammunition, her reserve
tanks, the items she has on, her room's place on her map and where she is, and the frame count;
and, for the countdown, the escape's start, whether the scene runs it, and the count of finished
frames. The item-controls opportunity can also run on the selection carried by a room, including
the opening's demo turns. It uses the same selection rules as a frame of play.

**What it leaves to others.** The scene's turn owner decides when item controls run, including
[samus-intro-turns](samus-intro-turns.md). Section 6 names the other inputs. They include what a
shot does to the selection (the weapons drop it); the energy, ammunition and items themselves
(damage, pickups, the stations that refill her); the pictures of the HUD and of her map (the
importer); when a sound request is heard (the sound
domain's queue); rebuilding the HUD when loading a saved file or in the pause screen (the load flow, the pause
screen); moving the HUD's cells to the screen (the video
encoder); the pause screen's own map, which reads the explored cells this domain keeps; when the
escape's countdown starts and what the escape does when it runs out (the escape's scene), which
frames of a passage draw the countdown (the doors), and drawing the pieces of the countdown's
figures (the sprite encoder).

**Notation.** The HUD is three rows of 32 cells, counted from 0 at the top left. A cell shows a
picture in a colour set, perhaps flipped left to right or top to bottom; vectors write it `PPP:c`
with `h` and `v` for the flips (§1.4). The pictures are numbers the importer gives them; the
vectors' are invented. Her map, the one of the area she is in, is 64 columns by 32 rows of cells,
counted from 0 at the top left; no room lies on row 0. A place is written column first, `(column,
row)`, on the HUD and on her map alike, as the vectors write it. `div` and `mod` are whole-number
division and its remainder.

---

## 1. What the player can tell about the HUD

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| the HUD's cells | 3 × 32 cells, each a picture, a colour set and its flips | the status bar as drawn | `SelectionHighlight`, `OneShotFlash`, `IconsAppear`; output |
| the values last shown | energy, missiles, super missiles, power bombs: counts; an item or none | a value is drawn again only when it differs from the one the HUD shows | `EnergyGauge`, `AmmoCounts`, `SelectionHighlight` |
| the selected item | an item or none (§1.1) | its icon is highlighted; what she fires | `CyclingItems`, `SelectionHighlight`; output (the weapons) |
| the one-shot item | the selected item or none: whether the selection is the one-shot item | its icon flashes; the weapons drop the selection after one shot of it | `OneShotFlash`, `CyclingItems`; output (the weapons) |
| the selection after the controls | the selected item and the one-shot item as this frame's item select and item cancel leave them, before any drop | a shot this frame fires the item Select has just moved to, and her gun opens or closes for it, though a drop later in the frame puts the selection back to none | output (the weapons and her look read it in the same frame; each frame works it out, so it isn't State); `Switching` |
| the item-control outcome | Skipped, or Ran with eligibility and the selected item identity before and after the controls, each an optional shared `Selectable` | her cannon may start or continue a wait before following the selection | output (samus-appearance); `Switching` |
| the explored cells | a set of her map's cells | the mini-map shows them, and so does the pause screen's map | `Exploring`, `MiniMapWindow`, `DiagonalPicture`; output (the pause screen, saves) |
| the mini-map is off | `bool`: from when a boss turns it off until it is turned on | the mini-map stops changing, her cell's blink with it | `MiniMapStill`, `OutOfPlay` |

Every cell keeps what it shows until a rule of this spec draws it. The escape countdown also
keeps its own State (§5.1); it is separate from the status bar, energy and her protection from hits.

### 1.1 Items

The items the HUD can select, in the HUD's order, left to right: missiles, super missiles, power
bombs, the grapple beam, the x-ray scope. "None" is no item selected; it comes before missiles
when Select cycles.

### 1.2 Where things sit

| Thing | Cells |
| --- | --- |
| energy tanks, in the order they fill | row 1 columns 1 to 7, then row 0 columns 1 to 7 |
| the energy's digits | row 2, columns 6 and 7 |
| the missiles' digits | row 2, columns 10 to 12 |
| the super missiles' digits | row 2, columns 14 and 15 |
| the power bombs' digits | row 2, columns 17 and 18 |
| the reserve sign (it reads AUTO) | rows 0 to 2, columns 8 and 9 |
| the missiles' icon | rows 0 and 1, columns 10 to 12 |
| the super missiles' icon | rows 0 and 1, columns 14 and 15 |
| the power bombs' icon | rows 0 and 1, columns 17 and 18 |
| the grapple beam's icon | rows 0 and 1, columns 20 and 21 |
| the x-ray scope's icon | rows 0 and 1, columns 23 and 24 |
| the mini-map's window | rows 0 to 2, columns 26 to 30; her cell is row 1, column 28 |

### 1.3 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| frame count | 0 to 255: the count of frames the game has finished, mod 256, as this frame begins (a frame the game didn't finish in time, a lag frame, isn't one) | `OneShotFlash`, `HerBlink` |
| energy | now, `types::WholeEnergy`, and capacity, `Supplies`' energy capacity, as the frame ends: after this frame's damage | `EnergyGauge` |
| reserve | `Supplies`' reserve: the energy in the reserve tanks, and their mode: they refill on their own (`Automatic`), by hand (`Manual`), or she has none (`NoTank`) | `AutoReserveSign` |
| missiles, super missiles, power bombs | `Supplies`' ammunition: each a count and a capacity, 0 to 65,535 (`types::supplies::Stock`), as the frame ends: after this frame's shots and pickups | `AmmoCounts` |
| her stock as the frame begins | the counts of missiles, super missiles and power bombs, and whether she has the grapple beam on, and the x-ray scope, as they were before this frame's shots and pickups: as the last frame ended | `CyclingItems` |
| item select, item cancel | each: pressed this frame (it went down), or (cancel) held from before | `CyclingItems`, `CancellingTheItem`, `OneShotItem` |
| who moves her | the player; a demo that plays by itself; someone else holds her (a scene, a station, a hit's push); or the station's elevator holds her, from the frame after she reaches it (she is locked, the screen blacks out). As the frame begins. The opening's scenes aren't frames of play (below) | `CyclingItems`, `CancellingTheItem`, `CountdownShown` |
| which way she faces | `types::Facing`, left, right or the screen: her pose as the frame begins (as the last frame left it) | `CyclingItems`, `CancellingTheItem` |
| the selection dropped | none, or what another domain drops this step, and when: the selection (and with it the one-shot item) or the one-shot item alone; in a frame of play, before the status bar is drawn or after it. §6 names who: the weapons drop the selection before the status bar after a shot. When two drops arrive in one frame, the selection's wins | `CancellingTheItem`, `OutOfPlay` |
| why no click | none, or she spin jumps, she wall jumps, the grapple beam is out, time is stopped | `SwitchClick` |
| collected | an item whose pickup this frame draws its icon, or none | `IconsAppear` |
| the mini-map runs | `bool`: false while she is held at a station (save, refill, map), drained, entering or leaving the gunship, dying, or while the game's opening shows her (the title screen's demos still run it) | `MiniMapStill` |
| the mini-map turned on | `bool`, an event, not a state: true on the step in which something turned the mini-map on, false on every other. A turn-on outside play (a door's passage to the next room, a load, a new game or the demos' load) is a step outside play (`OutOfPlay`); one during a frame of play comes before the mini-map's turn (Crocomire's fall into the acid). Whether the mini-map is on is the State `the mini-map is off` (§1) | `MiniMapStill`, `OutOfPlay` |
| a new area | the explored cells Progress keeps for the area she enters, on a step outside play that leads into another area; or none | `OutOfPlay` |
| a boss encountered | the boss she encounters: Kraid, Draygon, Crocomire, Phantoon, or Ridley in Norfair or in Ceres, on entering its room while it lives; a step of its own, outside a frame of play (supplied by the door and the load flow) | `BossBlanksTheMap` |
| Mother Brain falls | `bool`: her first form falls this frame, her brain in the tank destroyed (supplied by her fight) | `BossBlanksTheMap` |
| her position | x, y: whole pixels in her room: samus-movement's `her position after her moves` ([`MovesAsShePosed`](samus-movement.md#movesassheposed)), before the aim change's step and the pose change move her | `Exploring`, `MiniMapStill` |
| her room | its top-left cell on her map, and its size in 16 px blocks across and down | `Exploring`, `MiniMapStill` |
| her map | content, given beside the frame's inputs as the pictures are: each cell's picture with its flips; the cells it charts; whether she has collected it; its beyond pictures (`LastColumnsShift`) | `MiniMapWindow`, `DiagonalPicture` |
| the HUD's pictures | content, by name (§1.4), from the importer | every entry that draws a cell |
| room setup puts up the new-file HUD | an event for the prepared Ceres room, before arrival | `NewFileStatusBar`, `NewFileMiniMap` |
| the opening frame of the status bar | one row of 32 cells above the three HUD rows, then three rows of 32 cells (§1.4), from the importer | `NewFileStatusBar` |
| the opening map preview | 3 rows of 5 cells, each empty or a map picture with flips, from the prepared room's content | `NewFileMiniMap` |
| fresh energy | now and capacity, in energy units, from the new file's progress | `NewFileStatusBar` |
| frame count at setup | 0 to 255, the game clock as setup puts up the HUD | `NewFileMiniMap` through `HerBlink` |

**She can switch** when the player or a demo moves her and she doesn't face the screen, both
as the turn begins. An item-controls opportunity outside a HUD frame reads the same entry
values and the turn's supplied controls and stock. While someone else or the elevator holds
her, or she faces the screen, item select and item cancel do nothing
(`CyclingItems`, `CancellingTheItem`).

**Frames of play.** The HUD takes one frame of play for each frame the game plays her and the
enemies: in a room, and also while the picture fades in after a load, while it fades out on
the way to the pause menu and in again after it, while the reserve tanks refill, in her death's
first frames, while the time runs out, on Ceres's last frames after she reaches its elevator, as
she escapes Zebes, and in the demos that play by themselves. The frame on which she enters a
door is one: the door's passage starts after it. For a fresh file at Ceres, room setup puts up
the HUD while the screen is still black (§2). Her arrival later sends the mini-map turn-on
as a step outside play. The first ordinary HUD update is the first frame of the fade.

Saved-file loads, the Zebes landing and demo startup have their own HUD replacements,
owned by the load flow. The pause screen draws the status bar on its own frames (§6).
The remaining frames with a HUD are steps outside play (`OutOfPlay`), including the rest of
room setup, door passages and cinematics. The opening's demo can run the isolated item controls
on one of these turns. Its countdown, map and status bar stay outside that opportunity.

### BoundItemControls
- summary: a press on the assigned select or cancel button follows the player's map.
- kind: mechanic.
- switch: none.
- params: none.
- New-file Station turn → use the same sample and bindings as
  [BoundActions](samus-movement.md#boundactions). The held and pressed sets are independent
  subsets of the twelve `types::ControllerButton` values. A shared button requests both
  actions. [C-bound-items-shared, C-bound-shared]
- Select pressed → report `hud::SelectButton::Pressed`. Otherwise, including a held
  button without a press → report `NotPressed`. [C-bound-items-swap, C-bound-items]
- Cancel pressed, including while held → report `hud::CancelButton::Pressed`.
  [C-bound-items]
- Cancel held without a press → report `Held`. [C-bound-items-swap]
- Neither → report `NotPressed`. [C-bound-items-shared]
- Unrecognised item binding → refuse with the affected `types::save_files::Control`.
  The Station caller runs no part of a refused turn. [C-bound-items-refuse]
- **Order that matters.** Both item bindings unrecognised → report ItemSelect before
  ItemCancel. A movement refusal takes precedence at the caller. [C-bound-items-both,
  C-bound-mixed]
- checked: constructed (the bound item cases).

### 1.4 The HUD's pictures

The HUD's pictures are content: the importer supplies them by name, in this format, and the
vectors use an invented set in the same format. A picture is a number with its flips, left to
right and top to bottom; her map's pictures are numbered the same way. A colour set is one of the
HUD's eight palettes. Every cell the HUD draws is drawn in front of the room.

Cells: picture, flips, colours

| Name | Pictures | Colours |
| --- | --- | --- |
| blank | one | the blank's |
| digit 0 to 9 | one per digit | the digits' |
| full tank, empty tank | one each | full, empty |
| reserve sign | three rows of two, each with its flips | lit, dim |
| the missiles' icon | two rows of three, each with its flips | plain or highlighted |
| each other item's icon | two rows of two, each with its flips | plain or highlighted |
| the map's blank | one | charted |
| the diagonal | one: a map cell drawn as a diagonal (`DiagonalPicture`) | |

Colour sets by role: the blank's and the digits' 3; full 2, empty 5; the sign lit 7, dim 3; the
icons plain 5, highlighted 4; on the mini-map explored 2, charted 3, her blink 7.

Every picture is drawn with its flips. The blank's flips and the diagonal's are read by no rule:
the blank cell a highlight tests is the blank's picture unflipped (`SelectionHighlight`), a
pickup tests the blank's picture alone (`IconsAppear`), and the diagonal's test compares numbers
(`DiagonalPicture`).

The opening frame's four rows are imported with their colour sets and flips. The upper row is
a fixed part of the status bar. The video encoder receives it when the HUD goes up. The three
lower rows form the initial grid before the HUD draws the gauge and opening map preview.

The pictures are always supplied: the spec defines the HUD only with a set the importer gives it,
as the game always has its own. A stand-in for pictures not yet imported is outside the spec: no
rule says what it shows, and no vector or record checks it.

### 1.5 The inputs' domain

The spec defines the HUD on these inputs; outside them the original reads past its tables, and
this spec chooses instead (stated simplifications, docs/behaviours/interface-hud.gaps.md):

- a count of missiles past 999, or of super missiles or power bombs past 99, shows its last
  three or two digits (`AmmoCounts`). No vanilla capacity comes near (230, 50 and 50).
- A cell outside the map's 64 columns and 32 rows (a row before 0 or past 31; a column past 63,
  except the beyond pictures `LastColumnsShift` reads) is unexplored and uncharted, and its picture
  is the map's blank; exploring it changes nothing. The window reaches such a cell with her cell
  in the map's last row or below it, in its row 1 at columns 0 and 1 (`FirstColumnsShift`), or in
  its rows 30 and 31 at columns 62 and 63 (`LastColumnsShift`); a boss's screens can too. No
  vanilla room lies there.

---

## 2. The status bar

### NewFileStatusBar
- kind: mechanic.
- summary: a new file at Ceres puts up the status bar with her starting energy.
- params: none.
- switch: none.
- The room is prepared for a new file at Ceres and setup puts up the HUD → publish the fixed
  upper row to the video encoder and take the three lower rows as the HUD's cells. The countdown
  is Dormant. The selection, one-shot item and item last shown are none. The ammunition last
  shown is zero and the ammunition and reserve cells keep their opening pictures. Start the
  energy last shown at zero and apply `EnergyGauge` to the fresh energy. Hand the resulting
  HUD State to the fade and play [R-new-file-hud, C-new-file-energy, C-new-file-zero].
- So the fade starts with the energy already shown and ordinary play reads the same grid and
  last shown values. Setup publishes the upper row and the HUD State.
- checked: oracle (R-new-file-hud); constructed (C-new-file-energy, C-new-file-zero).

### NewFileMiniMap
- kind: mechanic.
- summary: the mini-map has a preview before her first frame in the room.
- params: the window and its colour sets (§1.2, §1.4).
- switch: none.
- Setup puts up the HUD → draw each of the preview's pictures with its flips in the explored
  colours, and each empty cell with the map's blank in the charted colours. Give the center
  cell `HerBlink`'s colours when the setup frame count is in the lit half of its cycle
  [R-new-file-hud, C-new-file-energy, C-new-file-zero].
- The new file uses the preview → leave the explored cells empty and start with the mini-map
  on. Each frame of play thereafter uses the ordinary mini-map rules
  [R-new-file-first-play, C-new-file-energy].
- checked: oracle (R-new-file-hud, R-new-file-first-play); constructed (C-new-file-energy,
  C-new-file-zero).

### EnergyGauge
- kind: mechanic.
- summary: her energy's last two digits, and one tank per 100 of her capacity, full while whole
  hundreds remain; drawn again only when her energy changes.
- params: at most 14 tanks (§1.2).
- switch: none.
- Her energy is not the energy last shown → the energy last shown becomes it, and the tanks and
  digits are drawn [C-R1, C-R3, C-R4, C-tanks-empty-row]
- Drawing, tank `i` (from 0, in fill order) for `i < min(capacity div 100, 14)`, with
  `i < energy div 100` → full [C-R3, C-R4, C-tanks-fourteen]
- Drawing, tank `i` for `i < min(capacity div 100, 14)`, with `i ≥ energy div 100` → empty [C-R3,
  C-R4, C-tanks-empty-row, C-flips-drawn]
- Drawing, the digits → `(energy mod 100) div 10` and `energy mod 10` [C-R1, C-R4, C-tanks-fourteen,
  C-flips-drawn]
- So a tank past her capacity, and every cell while her energy is the one last shown, keeps what
  it shows (C-R5, C-R6, C-energy-unchanged-stale).
- checked: oracle (every harness case); constructed (their twins, C-tanks-fourteen,
  C-tanks-empty-row, C-energy-unchanged-stale, C-flips-drawn).

### AmmoCounts
- kind: mechanic.
- summary: the missiles' count in three digits, the super missiles' and the power bombs' in two,
  each drawn again only when it changes, and only once she can carry some.
- params: the digits' cells (§1.2).
- switch: none.
- A count whose capacity isn't 0 and isn't the count last shown → the count last shown becomes
  it, and its digits are drawn [C-R2, C-R7, C-R8, C-icon-drawn, C-ammo-unchanged-stale]
- Missiles' digits → `(n div 100) mod 10`, `(n div 10) mod 10`, `n mod 10` [C-R2, C-R7,
  C-ammo-past-cells]
- Super missiles' and power bombs' digits → `(n div 10) mod 10`, `n mod 10` [C-R2, C-R8,
  C-ammo-past-cells]
- So with a capacity of 0 nothing is drawn and the count last shown stays (C-ammo-no-capacity),
  and a count that is the one last shown leaves its cells as they are (C-ammo-unchanged-stale).
- checked: oracle (the harness cases R2, R7, R8); constructed (C-R2, C-R7, C-R8,
  C-ammo-no-capacity, C-ammo-unchanged-stale, C-ammo-past-cells).

### AutoReserveSign
- kind: mechanic.
- summary: while the reserve tanks refill on their own, the reserve sign shows, lit with energy in
  them and dim when they are empty.
- params: the sign's pictures (§1.4).
- switch: none.
- Reserve tanks `Automatic`, with energy in them → the sign, lit [C-R2, C-R6, C-sign-lights]
- Reserve tanks `Automatic`, empty → the sign, dim [C-R1, C-R3, C-sign-dims]
- So with no reserve tank (`NoTank`) the sign's cells keep what they show (C-R5, C-sign-no-tank),
  and so they do set to refill by hand (`Manual`, C-sign-manual).
- checked: oracle (the harness cases R1, R2, R3, R5, R6); constructed (C-R1, C-R2, C-R3, C-R5,
  C-R6, C-sign-manual, C-sign-no-tank, C-sign-lights, C-sign-dims). No record has the tanks set
  to refill by hand.

### SelectionHighlight
- kind: mechanic.
- summary: the selected item's icon shows in the highlighted colours, every other in the plain
  ones; when the selection changes the new icon lights and the old one goes plain.
- params: the icons' cells (§1.2), the colour sets (§1.4).
- switch: none.
- The selected item is not the one last shown → its icon takes the highlighted colours, the
  last shown's icon takes the plain ones, and the item last shown becomes it [C-R9, C-R11,
  C-R12, C-R13, C-R14, C-select-skip]
- An icon taking colours, a cell of it showing the blank cell (the blank's picture in the
  blank's colours, unflipped) → that cell keeps it; every other cell of the icon keeps its picture
  and flips [C-highlight-blank, C-highlight-tinted, C-highlight-blank-flipped, C-R11]
- So a cell showing the blank's picture in the blank's colours, but flipped, isn't the blank
  cell: it takes the colours, its flips kept (C-highlight-blank-flipped).
- So none selected has no icon to light (C-R13, C-R15, C-shot-cancels), and the flash
  (`OneShotFlash`) colours an icon the same way.
- So the highlight tests the whole cell and a pickup (`IconsAppear`) the picture alone, on
  purpose: the blank's picture in other colours takes the colours here (C-highlight-tinted) and
  counts as blank there (C-icon-drawn-tinted).
- checked: oracle (the harness cases R9 to R15); constructed (C-R9, C-R10, C-R11, C-R12,
  C-R13, C-R14, C-R15, C-highlight-blank, C-highlight-tinted,
  C-highlight-blank-flipped).

### SwitchClick
- kind: output.
- summary: a click sounds when the highlight moves, unless she spin jumps, wall jumps, the grapple
  beam is out or time is stopped.
- params: none.
- switch: none.
- The highlight moves (`SelectionHighlight`'s first rule), and she isn't spin jumping or wall
  jumping, the grapple beam isn't out and time isn't stopped → a `Click` sound request [C-R9, C-R11,
  C-R13, C-select-skip, C-R10, C-R15, C-click-wall-jump, C-click-grapple, C-click-spin,
  C-click-time-stopped]
- So the highlight moving while she spin jumps (C-R10), wall jumps (C-click-wall-jump), with the
  grapple beam out (C-click-grapple) or with time stopped (C-R15) makes no click.
- So a click is a request: the sound domain decides when, or whether, it is heard.
- checked: constructed (the events of every vector; a record can't show the request). The harness
  cases reach the spin jump (R2, R10), the grapple beam (R7) and time stopped (R15).

### OneShotFlash
- kind: mechanic.
- summary: the icon of the one-shot item flashes, `n` frames plain, then `n` highlighted.
- params: `n`, the frames each way: 16.
- switch: **Parameter**, the frames each way; the reference rules hold 16.
- Every frame, after the highlight, the selection the one-shot item, `frame mod 2n ≥ n` →
  its icon takes the highlighted colours [C-flash-on, C-one-shot-set]
- Every frame, after the highlight, the selection the one-shot item, `frame mod 2n < n` →
  its icon takes the plain colours, though it is selected [C-flash-off, C-flash-adjusted]
- checked: constructed (no recorded row sets the one-shot item; C-flash-adjusted runs `n` = 4).

### IconsAppear
- kind: mechanic.
- summary: a pickup puts its icon on the HUD in the plain colours, unless the icon already
  shows.
- params: the icons' pictures (§1.4).
- switch: none.
- A pickup this frame, its icon's top-left cell's picture the blank's, whatever its colours
  and flips → its icon is drawn, plain [C-icon-drawn, C-icon-grapple, C-icon-drawn-tinted]
- A pickup, its icon's top-left cell any other picture → its cells keep what they show
  [C-icon-kept]
- checked: constructed (no recorded row has a pickup with an icon).

---

## 3. The selection

### CyclingItems
- kind: mechanic.
- summary: Select moves the selection to the next item she has, in the HUD's order, then back to
  none.
- params: the order (§1.1).
- switch: none.
- Item select pressed this frame, she can switch, item cancel not pressed this frame → the
  selection moves to the next item in the order after it, wrapping after the x-ray scope to none
  [C-R9, C-R11, C-R12, C-R15, C-select-nothing-to-have]
- The next item is missiles, super missiles or power bombs with a count of 0, the grapple beam
  she doesn't have on, or the x-ray scope she doesn't have on, in her stock as the frame begins
  → it moves past it to the one after [C-select-skip, C-select-lacks, C-select-nothing-to-have,
  C-select-stock-at-start, C-select-last-missile]
- She can't switch → the selection and the one-shot item stay as they are [C-cannot-switch,
  C-select-held, C-select-elevator]
- A demo that plays by itself moves her, she doesn't face the screen → she can switch, as the
  player can [C-select-demo]
- She faces left or right → she can switch either way: only facing the screen stops her
  [C-R9, C-R11, C-select-demo]
- So the pose that counts is hers as the frame begins: on the frame she turns to face the
  screen she can still switch, and on the frame she turns away from it she can't yet.
- So none is always there to land on (C-R15, C-select-nothing-to-have).
- So a shot or a pickup in the same frame doesn't change where Select lands, though the status
  bar draws the counts the frame ends with: with 2 missiles as the frame begins and none as it
  ends, Select lands on missiles (C-select-stock-at-start).
- checked: oracle (the harness cases R9 to R12, R15); constructed (C-R9, C-R10, C-R11, C-R12, C-R15,
  C-select-skip, C-select-lacks, C-cannot-switch, C-select-stock-at-start,
  C-select-last-missile, C-select-held, C-select-elevator, C-select-demo). The pose as the
  frame begins is the caller's to give; no vector can tell it from the pose the frame leaves.

### CancellingTheItem
- kind: mechanic.
- summary: item cancel puts the selection back to none; so do other domains when they drop it,
  the weapons after a shot among them.
- params: none.
- switch: none.
- Item cancel pressed this frame, she can switch → the selection becomes none, and with it
  the one-shot item, whatever Select does [C-R13, C-R14, C-cancel-wins]
- Item cancel pressed this frame, she can't switch → the selection and the one-shot item stay
  [C-cancel-held]
- The selection dropped before the status bar, after the cycling → the selection becomes
  none, and with it the one-shot item [C-shot-cancels, C-shot-cancels-cannot-switch,
  C-dropped-before]
- The drop takes the one-shot item alone → the selection stays, and isn't the one-shot item
  [C-one-shot-dropped]
- The selection dropped after the status bar → the selection becomes none, and with it the
  one-shot item, once the status bar is drawn [C-death-drops]
- So a drop, the weapons' after a shot among them, holds whether or not she can switch
  (C-shot-cancels-cannot-switch, C-death-drops).
- So a drop after the status bar leaves the old item lit and last shown until the next frame of
  play draws the bar (C-death-drops).
- checked: oracle (the harness cases R13, R14; chain-0059-A293:585 and chain-0220-D017:145,
  her death's first frame, the selection dropped after the bar); constructed (C-R13, C-R14,
  C-cancel-wins, C-shot-cancels, C-shot-cancels-cannot-switch, C-dropped-before,
  C-one-shot-dropped, C-death-drops, the death's twin, C-cancel-held).

### OneShotItem
- kind: mechanic.
- summary: selecting an item with item cancel held makes it the one-shot item, the one the
  weapons drop after a shot; selecting without it clears that.
- params: none.
- switch: none.
- Select moves the selection with item cancel held → the new selection is the one-shot item
  (none stays none) [C-one-shot-set]
- Select moves the selection without item cancel held → the new selection isn't the one-shot
  item [C-one-shot-cleared, C-R9]
- checked: constructed (no recorded row holds item cancel while selecting).

### Switching
- kind: output.
- summary: each switch tells the weapons and her look which item she switched to, and each frame
  tells them what the controls left selected.
- params: none.
- switch: none.
- Select or item cancel acting (`CyclingItems`' first rule, `CancellingTheItem`'s first) → a
  `Switched` event with the item it lands on, the same item or none included [C-R9, C-R13,
  C-select-nothing-to-have, C-cancel-wins]
- Each frame of play → it reports `the selection after the controls` (§1): the selection and the
  one-shot item as `CyclingItems`, `CancellingTheItem`'s first rule and `OneShotItem` leave them,
  before any drop [C-R9, C-one-shot-set, C-shot-cancels, C-select-last-missile,
  C-select-dropped-after, C-death-drops]
- So it depends only on the State as the frame begins, the buttons, whether she can switch and
  her stock as the frame begins, and a drop this frame leaves it as it was: Select landing on
  her last missile, which she fires, reports missiles though the frame ends with none selected
  (C-select-last-missile).
- The scene skips the item controls → publish Skipped, preserve the full selection and
  issue no switch event [C-item-controls-skipped].
- The item controls run → publish Ran with eligibility and the identities at entry and just
  after the controls, before any drop. When she cannot switch, keep the full selection and
  issue no switch event [C-item-controls-facing-screen, C-item-controls-elevator].
- Eligible controls run with no fresh Select or Cancel → keep the full selection and issue
  no switch event. Both identities equal the selected item on entry. An ordinary selection
  and a one-shot selection of the same item have the same identity
  [C-item-controls-demo-neutral].
- Eligible controls run with fresh Select or Cancel → apply `CyclingItems`,
  `CancellingTheItem` and `OneShotItem` and report the identities they read and leave.
  The result and switch event describe the controls before any later weapon drop
  [C-item-controls-cancel-wins, C-item-controls-before-drop].
- checked: constructed (neither the event nor this output is in a record; their effects are other
  domains').

---

## 4. The mini-map

### Exploring
- kind: mechanic.
- summary: the cell she is in becomes explored.
- params: none.
- switch: none.
- Her cell is column `cx = (rx + x div 256) mod 64` and row `cy = ry + y div 256` of her map:
  `rx`, `ry` her room's top-left cell, `x`, `y` where she is.
- The mini-map updates (`MiniMapStill`), her cell `(cx, cy)` on the map (§1.5) → it joins the
  explored cells [C-R16, C-R17, C-mm-diagonal-512-apart, C-mm-her-cell-outside,
  C-mm-column-wraps]
- So her room's cell in column 63 and she in its second screen across puts her cell in column 0
  (C-mm-column-wraps).
- checked: oracle (the harness cases R16, R17); constructed (C-R16, C-R17,
  C-mm-her-cell-outside, C-mm-column-wraps).

### MiniMapWindow
- kind: mechanic.
- summary: the mini-map shows the 5 × 3 cells around her: the explored ones with their pictures,
  the ones the map charts once she has it, the rest blank.
- params: the window (§1.2), the colour sets (§1.4).
- switch: none.
- The mini-map updates → the window's cell `k` columns and `j` rows from hers, for `k` from −2
  to 2 and `j` from −1 to 1, shows the map's cell `(cx + k, cy + j)`; the map's columns run on
  from 31 to 32 [C-R1, C-R8, C-R13, C-mm-halves]
- The cell it shows explored → its picture, flips kept, in the explored colours [C-R1, C-R16,
  C-mm-charted]
- Not explored, the map charts it and she has collected the map → its picture, flips kept, in
  the charted colours [C-mm-charted, C-mm-first-columns-0]
- Neither, or the cell it reads lies outside the map (§1.5) → the map's blank in the charted
  colours [C-R1, C-R16, C-mm-charted-uncollected, C-mm-last-row, C-mm-last-columns-row-30,
  C-mm-first-columns-row-1]
- checked: oracle (every harness case with a mini-map); constructed (their twins,
  C-mm-charted).

### HerBlink
- kind: mechanic.
- summary: her cell blinks, `n` frames in the blink colours and `n` as drawn.
- params: `n`, the frames each way: 8.
- switch: **Parameter**, the frames each way; the reference rules hold 8.
- After the window is drawn in play or at new-file setup, `frame mod 2n < n` → her window cell takes the blink colours [C-R1,
  C-R2, C-mm-charted, C-blink-adjusted]
- So with `frame mod 2n ≥ n` it shows as `MiniMapWindow` drew it (C-R3, C-R16).
- checked: oracle (every harness case with a mini-map); constructed (their twins;
  C-blink-adjusted runs `n` = 4).

### MiniMapStill
- kind: mechanic.
- summary: some frames the mini-map doesn't update: nothing is explored and its cells keep what
  they show, blink included.
- params: none.
- switch: none.
- The mini-map turned on → it isn't off, before this frame's update [C-mm-turned-on,
  C-mm-turned-on-not-running]
- The mini-map doesn't run, or is off, or `x div 16 ≥ w` or `y div 16 ≥ h` (`w`, `h` her room's
  blocks, `x` and `y` read as 0 to 65,535) → it doesn't update [C-R18, C-mm-off,
  C-mm-not-running, C-mm-boss, C-mm-outside, C-mm-outside-left, C-mm-outside-below]
- So a position left of or above the room (FFF8) reads as past it (C-mm-outside-left).
- So a turn-on holds while the mini-map doesn't run, though it doesn't update
  (C-mm-turned-on-not-running).
- checked: oracle (the harness case R18, a recorded frame with the mini-map off); constructed
  (the others, C-mm-turned-on, C-mm-turned-on-not-running, C-mm-outside-below).

### OutOfPlay
- kind: mechanic.
- summary: between frames of play (a door's passage, a load's frames, the cinematics) the HUD
  stands still: nothing it shows changes, but the mini-map can be turned on, a passage into
  another area brings that area's explored cells, and the selection can be dropped.
- params: none.
- switch: none.
- A step outside play → every cell and the values last shown stay as they are; so do the
  selection, the one-shot item, the explored cells and the mini-map's off, but for the three
  rules that follow [C-out-of-play-still]
- A step outside play, the mini-map turned on → it isn't off [C-out-of-play-turned-on,
  C-out-of-play-kraid]
- A step outside play into a new area → the explored cells become the ones Progress keeps for
  it [C-out-of-play-new-area]
- A step outside play, the selection dropped → the selection becomes none, and with it the
  one-shot item [C-out-of-play-dropped]
- So leaving the room of a boss by a door turns the mini-map on during the passage: the next room's
  first frame finds it on, and its window keeps the blank until that frame draws it
  (C-out-of-play-turned-on, C-out-of-play-kraid).
- So the window shows the old area's cells until the new area's first frame of play draws it
  (C-out-of-play-new-area).
- So entering the room of a boss is a step outside play of its own (`BossBlanksTheMap`).
- checked: oracle (every door's passage and Ceres's last cinematic in the Ceres rows;
  boss-kraid-defeated:1090, the passage out of Kraid's room turning the mini-map on);
  constructed (C-out-of-play-still, C-out-of-play-turned-on, C-out-of-play-kraid, its twin,
  C-out-of-play-new-area, C-out-of-play-dropped).

### BossBlanksTheMap
- kind: mechanic.
- summary: on entering the room of Kraid, Draygon, Crocomire, Phantoon or Ridley (Ceres's or
  Norfair's) while it lives, and when Mother Brain's first form falls (her brain in the tank is
  destroyed), the mini-map goes blank and the cells the boss names count as explored. Entering
  the room is a step of its own, outside a frame of play; her fall comes during a frame.
- params: the cells each boss explores, as screens across and down from her room's top-left
  cell:

  | Boss | Screens |
  | --- | --- |
  | Kraid | (0, 0), (1, 0), (0, 1), (1, 1) |
  | Draygon | (0, 0), (1, 0), (0, 1), (1, 1) |
  | Crocomire | (3, 0), (4, 0), (5, 0) |
  | Phantoon | (0, 0) |
  | Mother Brain | (0, 0), (1, 0), (2, 0), (3, 0) |
  | Ridley, in Norfair | (0, 0), (0, 1) |
  | Ridley, in Ceres | none |

- switch: **Parameter**, each boss's screens; the reference rules hold the table;
  C-mm-boss-adjusted gives Kraid others.
- A boss encountered, or Mother Brain falls → every cell of the window shows the map's blank
  in the charted colours, and the mini-map is off [C-mm-boss, C-mm-boss-across, C-mm-boss-alone,
  C-mm-turned-on-and-fall, C-mm-boss-not-running, C-mm-boss-while-off]
- The same, a screen `(sx, sy)` the boss names → the map's cell `((rx + sx) mod 64, ry + sy)`
  joins the explored cells [C-mm-boss, C-mm-boss-across, C-mm-boss-alone, C-mm-boss-draygon,
  C-mm-boss-phantoon, C-mm-boss-ridley, C-mm-boss-alone-none, C-mm-boss-adjusted]
- A boss encountered → the window, the explored cells and the mini-map's off as above; nothing
  else changes: the mini-map doesn't update or blink, the selection stays, and the status bar
  isn't drawn [C-mm-boss-alone, C-mm-boss-alone-none]
- So Mother Brain's fall comes before the mini-map's turn and leaves it off: that frame's update
  doesn't happen (`MiniMapStill`), and the frame goes on (C-mm-boss).
- So her fall blanks the map and explores her screens whether or not the mini-map runs
  (C-mm-boss-not-running), and when it is already off (C-mm-boss-while-off).
- checked: constructed (no recorded row reaches these bosses).

### DiagonalPicture
- kind: quirk.
- summary: where her cell shows the diagonal picture (cells drawn as a diagonal), the cell
  over hers becomes explored too.
- params: the diagonal (§1.4), a picture the importer names.
- switch: none.
- Her window cell shown explored, its picture's number `p` and the diagonal's `d` with
  `p mod 512 = d mod 512` → the cell over hers, `(cx, cy − 1)`, joins the explored cells, shown
  from the next frame [C-mm-diagonal, C-mm-diagonal-512-apart, C-mm-diagonal-shifted]
- So two numbers 512 apart are the same picture here, whichever is the larger: both are read mod
  512 (C-mm-diagonal, C-mm-diagonal-512-apart).
- So only her own window cell counts: the diagonal in the cell over hers
  (C-mm-diagonal-above-only), or on an explored cell beside hers or below it
  (C-mm-diagonal-beside), explores nothing.
- So where her window cell shows another cell's state (`FirstColumnsShift`, `LastColumnsShift`),
  that state decides: her window cell shown charted leaves the cell over hers unexplored, though
  she has explored her own (C-mm-diagonal-charted); shown explored, it joins
  (C-mm-diagonal-shifted).
- checked: constructed (no recorded row passes such a room).

### FirstColumnsShift
- kind: quirk.
- summary: with her cell in the map's columns 0 and 1, the mini-map shows the cells 32 columns
  along and a row higher.
- params: none.
- switch: none.
- `cx ≤ 1` → each window cell shows the map's cell `(cx + k + 32, cy + j − 1)` in place of
  `(cx + k, cy + j)`: its picture and whether it is explored or charted [C-mm-first-columns-0,
  C-mm-first-columns-1]
- So her own window cell shows that other cell too, and `DiagonalPicture` reads its picture; the
  cells she explores are still her own (C-mm-first-columns-0).
- checked: constructed (no recorded row reaches the map's edges). No cell a vanilla map draws or
  charts lies in its columns 0, 1, 62 or 63, so this is unreachable in vanilla; it is kept for
  randomised maps, which can place rooms there.

### LastColumnsShift
- kind: quirk.
- summary: with her cell in the map's columns 62 and 63, the mini-map's pictures are its own
  cells', but whether each is explored or charted is read 32 columns back and a row lower, and
  past column 63 the pictures are another map's.
- params: none.
- switch: none.
- `cx ≥ 62` → each window cell takes its explored and charted state from the map's cell
  `(cx + k − 32, cy + j + 1)`, its picture still from `(cx + k, cy + j)` [C-mm-last-columns-62,
  C-mm-last-columns-63, C-mm-diagonal-charted]
- `cx ≥ 62`, `cx + k ≥ 64` → the picture is the map's beyond picture `(cx + k − 64, cy + j)`
  [C-mm-last-columns-62, C-mm-last-columns-63]
- So past column 63 the state is that of columns 32 and 33, a row lower (C-mm-last-columns-63).
- checked: constructed (no recorded row reaches the map's edges). No cell a vanilla map draws or
  charts lies in its columns 0, 1, 62 or 63, so this is unreachable in vanilla; it is kept for
  randomised maps, which can place rooms there.

---

## 5. Order that matters

A frame of play is one step: the HUD reads the frame's inputs (§1.3), and its State and outputs
are those at the frame's end, with `the selection after the controls` (§1) and the events in the
order raised.

- The selection responds to the controls first, by her stock as the frame begins; the weapons
  and her look read `the selection after the controls`. The mini-map then reflects her position
  after her moves. The status bar draws the values as the frame ends. A drop before the status
  bar affects the highlight and the flash; a drop after it leaves them drawn for the frame.
- In the status bar: the icon a pickup draws comes before the highlight and the flash, so a
  selected item's new icon is lit; the flash has the last word on the colours of the one-shot
  item.
- In the mini-map: a turn-on comes before Mother Brain's fall, and both before the update. So in
  a frame where the mini-map is turned on and her first form falls, the fall has the last word:
  the mini-map is off after it and doesn't update (C-mm-turned-on-and-fall). No vanilla room
  holds both (the one turn-on during play is Crocomire's fall, in another area), so this order
  is the spec's choice (docs/behaviours/interface-hud.gaps.md). Her cell is explored before the
  window
  reads the
  explored cells; the cell `DiagonalPicture` adds over hers is explored after, so it shows from
  the next frame; the blink comes last.
- Where she is: her position after her moves (§1.3). On a frame whose aim step or pose change
  takes her into another screen, the mini-map shows the cell her moves left her in, not the one
  the step or the pose change takes her to.
- The events: a `Switched` from the controls comes before a `Click` from the status bar.

### 5.1 The escape countdown

The countdown is the time left in an escape, shown over the room rather than in the status bar's
cells: the word TIME and six digits, minutes, seconds and hundredths of a second, `m'ss"cc`. The
escape's scene starts it at a time it names (the station's escape at one minute). It first holds
still in the middle of the screen for 16 frames, then runs down there, and after its 96th frame
slides up and right into the screen's top right corner, where it stays. It runs on the frames
whose scene runs it and stands still on every other, shown as it stands. When its time runs out,
it says so; what the escape does then is the scene's (§6). No rule here changes energy or
protection from hits.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| current countdown | `Dormant` (none has begun), or `Begun`: its time left, its age and its place | `EscapeCountdown`, `CountdownBegins`, `CountdownWaits`, `CountdownTicks`, `CountdownRunsOut`, `CountdownSlides`, `CountdownShown`; output |
| time left | minutes 0 to 99, seconds 0 to 59, hundredths 0 to 99; as one count of hundredths, `t = m × 6000 + s × 100 + c` | `CountdownTicks`, `CountdownRunsOut`, `CountdownShown` |
| age | frames, 0 to 96: the frames it has run since it began, counted up to 96 and no further | `CountdownWaits`, `CountdownTicks`, `CountdownSlides` |
| place | x 128 to 220 and y 48 to 128, screen pixels in 1/256ths of a pixel, from the screen's top left | `CountdownSlides`, `CountdownShown` |
| the countdown runs | an input, each frame of play: the scene runs the countdown this frame (`MaintainCountdown`), or only shows it (`PresentationOnly`) | `EscapeCountdown`, `CountdownBegins`, `CountdownWaits`, `CountdownTicks`, `CountdownRunsOut`, `CountdownSlides`, `CountdownShown` |
| the countdown starts | an input, an event, each frame of play: none, or a start at a time, whole minutes 0 to 99 and seconds 0 to 59 (§6 names who raises it) | `CountdownBegins` |
| the count of finished frames | an input: frames, 16-bit, wrapping: the frames the game has finished (a lag frame isn't one) as the last frame left it; it never starts again, at a door or anywhere, unlike the HUD's frame count (§1.3). Only its remainder mod 128 is read | `CountdownTicks` |
| expiry answer | `NoExpiry`: the escape's time hasn't run out this frame; `Expired`: it has | output (the escape's scene) |
| the countdown runs, while the elevator holds her | `who moves her` (§1.3): the elevator holding her overrides the scene's choice | `CountdownShown` |
| the passage's sprites drawn | an input, each step outside play: `bool`, the doors draw the passage's sprites on this step: her, her shots, the enemies (world-doors' `WhatRuns`, what is drawn) | `CountdownShown` |
| the countdown drawn | an input, each step outside play: `bool`, the doors draw the countdown on this step (world-doors' `WhatRuns`, the escape's timer drawn) | `CountdownShown` |
| countdown picture | `Absent`, or `Shown`: its place in whole screen pixels (each 1/256ths count `div 256`) and the time left it shows; a frame of play's and a step outside play's. A step outside play on which the doors draw nothing gives `Kept`: nothing is drawn anew | `CountdownLayout`; output (the room's presentation) |
| the figures' piece counts | an input, content from the importer: how many pieces the word TIME has, and each digit 0 to 9 | `CountdownLayout` |
| the countdown's figures | for a `Shown` picture, seven figures in order, each a figure (the word TIME, or a digit 0 to 9) at a place in whole screen pixels, all in the sprites' colour set 5 | output (the sprite encoder) |
| the countdown's draw | for a `Shown` picture, one draw, for the budget of sprites: `Capped` (it stops when the sprite table fills) and its count of pieces | output (the sprite budget) |

The current countdown is part of the HUD's State, beside the cells, the values last shown, the
selection, the one-shot item, the explored cells and the mini-map's off; it can be set and read
at every value it takes, its time left, age and place each independently. Neither the HUD's other
inputs nor a zero energy or protection from hits replaces it. A step outside play leaves it as it
stands (§1.3: a door's passage, among them, shows its picture as it stands, §6). The expiry answer
and the picture are outputs of the frame, not State.

The word TIME and the digits' figures are content: the importer supplies each figure's pieces
and where they sit around the figure's own place. Where each figure sits around the countdown's
place, and their colours, are this domain's (`CountdownLayout`); the sprite encoder draws the
figures' pieces (§6). The vectors give the place and the time shown, and the figures laid out.

**The rhythm.** The hundredths a running frame takes, by the count of finished frames mod 128,
in four rows of 32, the first row's first cell for 0. Each row takes 53 hundredths but the last,
which takes 54: 213 over 128 frames, as near as whole hundredths come to 100 every 60 frames.

Cells: hundredths

| Counts | Hundredths taken |
| --- | --- |
| 0 to 31 | 1 2 2 1 2 2 1 2 2 1 2 2 2 1 2 2 1 2 2 1 2 2 1 2 1 2 2 1 2 2 1 2 |
| 32 to 63 | 1 2 2 1 2 2 1 2 2 1 2 2 2 1 2 2 1 2 2 1 2 2 1 2 1 2 2 1 2 2 1 2 |
| 64 to 95 | 1 2 2 1 2 2 1 2 2 1 2 2 2 1 2 2 1 2 2 1 2 2 1 2 1 2 2 1 2 2 1 2 |
| 96 to 127 | 1 2 2 1 2 2 1 2 2 1 2 2 2 1 2 2 1 2 2 1 2 2 1 2 2 1 2 2 2 1 2 2 |

The scene decides, each frame, whether it runs the countdown; the ordinary HUD frame doesn't
imply it. While the station's elevator holds her (`who moves her`, §1.3), a frame of play only
shows the countdown, whatever the scene chooses. A scene whose choice isn't known, a start on a
frame that only shows the countdown and a start while the elevator holds her are outside this
spec: the HUD refuses them before any effect. The `scope = Model` countdown vectors run the
model, the start on a frame that only shows the countdown among them
(C-countdown-start-shown-only); the `IntegrationAdmission` one checks the unknown scene's refusal
only (C-countdown-unknown-scene), and is not model coverage.

**Order that matters.** A start comes before the frame's countdown, and takes its place: the
countdown that begins doesn't run in the frame it begins. In a running frame the age, the time
and the place each change from their values as the frame begins, so the frame the age reaches 96
runs the time but doesn't move the place; the expiry answer is the time's. The picture shows the
countdown as the frame leaves it.

### EscapeCountdown
- kind: mechanic.
- summary: before an escape countdown begins, a frame that runs the countdown cannot expire the
  escape and contributes no countdown picture.
- params: none.
- switch: none.
- A frame whose scene runs the countdown, the current countdown Dormant, no start → it stays
  Dormant, the frame reports NoExpiry and contributes Absent [R-countdown-dormant,
  C-countdown-repeat, C-countdown-independent].
- So each such frame gives one answer and one picture contribution (C-countdown-repeat).
- checked: oracle (R-countdown-dormant); constructed (C-countdown-repeat,
  C-countdown-independent).

### CountdownBegins
- kind: mechanic.
- summary: the escape's scene starts the countdown at a time; it appears at once in the middle
  of the screen.
- params: none.
- switch: none.
- A frame whose scene runs the countdown, with a start at `m` minutes and `s` seconds, whatever
  the current countdown → `Begun`: time left `m'ss"00`, age 0, place (128, 128) whole pixels;
  NoExpiry [R-countdown-start, C-countdown-start-three, C-countdown-restart].
- So a start while a countdown runs begins it again (C-countdown-restart).
- checked: oracle (R-countdown-start); constructed (C-countdown-start-three,
  C-countdown-restart, C-countdown-start-shown-only for the refusal).

### CountdownWaits
- kind: mechanic.
- summary: a countdown just begun stands still, its 16 first frames.
- params: none.
- switch: none.
- A frame whose scene runs the countdown, Begun, age below 16 → age `+ 1`; time left and place
  unchanged; NoExpiry [R-countdown-wait, R-countdown-wait-ends, C-countdown-wait-at-zero,
  C-countdown-shown-in-wait].
- So it never runs out while it waits, even with no time left (C-countdown-wait-at-zero).
- checked: oracle (R-countdown-wait, R-countdown-wait-ends); constructed
  (C-countdown-wait-at-zero, C-countdown-shown-in-wait).

### CountdownTicks
- kind: mechanic.
- summary: once its wait is over, each frame that runs the countdown takes one or two
  hundredths from it, by the rhythm.
- params: none.
- switch: none.
- A frame whose scene runs the countdown, Begun, age 16 or more → time left
  `t − r(n mod 128)`, `r` the rhythm (§5.1) and `n` the count of finished frames, while that
  stays above 0; age `+ 1` while below 96, the place unchanged while the age is below 96
  [R-countdown-wait-ends, R-countdown-first-ticks, R-countdown-second-turns,
  R-countdown-hold-ends, R-countdown-x-corner, R-countdown-in-place, C-countdown-last-second,
  C-countdown-rhythm-wraps, C-countdown-rhythm-last-row, C-countdown-rhythm-all,
  C-countdown-shown-in-hold].
- So the minutes and seconds turn over as the hundredths do: 1'00"00 less 2 is 0'59"98
  (R-countdown-first-ticks), 0'59"00 less 2 is 0'58"98 (R-countdown-second-turns), 0'01"00
  less 1 is 0'00"99 (C-countdown-last-second).
- So 128 running frames take 213 hundredths, every cell of the rhythm once: 2'00"00 becomes
  1'57"87 (C-countdown-rhythm-all).
- checked: oracle (R-countdown-wait-ends to R-countdown-in-place); constructed
  (C-countdown-last-second, C-countdown-rhythm-wraps, C-countdown-rhythm-last-row,
  C-countdown-rhythm-all, C-countdown-shown-in-hold).

### CountdownRunsOut
- kind: mechanic.
- summary: the countdown runs out when a frame takes its last hundredth; it stops at 0'00"00.
- params: none.
- switch: none.
- A frame whose scene runs the countdown, Begun, age 16 or more, `t − r(n mod 128)` 0 or below
  → time left 0'00"00, not below, and the frame reports Expired; its age and place change as on
  any running frame [C-countdown-expire-exact, C-countdown-expire-past, C-countdown-expired-again].
- Any other frame → NoExpiry [R-countdown-first-ticks, C-countdown-last-second,
  C-countdown-wait-at-zero].
- So a countdown already at 0'00"00 that runs again reports Expired again
  (C-countdown-expired-again). What the escape does when it runs out is the scene's (§6).
- checked: constructed (C-countdown-wait-at-zero, C-countdown-expire-exact, C-countdown-expire-past,
  C-countdown-expired-again, C-countdown-last-second); original only for running out (no record runs
  out).

### CountdownSlides
- kind: mechanic.
- summary: after its 96th frame the countdown slides from the middle of the screen into its top
  right corner, a little under a pixel a frame each way, and stops there.
- params: none.
- switch: none.
- A frame whose scene runs the countdown, Begun, age 96 → place `x = min(x + 224, 220 × 256)`,
  `y = max(y − 193, 48 × 256)`, in 1/256ths of a pixel; each stops at its corner on its own
  [R-countdown-hold-ends, R-countdown-x-corner, R-countdown-in-place,
  C-countdown-y-corner-first].
- So it reaches the right (220) a frame before the top (48) from the middle (R-countdown-x-corner),
  and stays in the corner after (R-countdown-in-place).
- checked: oracle (R-countdown-hold-ends, R-countdown-x-corner, R-countdown-in-place);
  constructed (C-countdown-y-corner-first).

### CountdownShown
- kind: output.
- summary: a begun countdown is shown each frame at its place with its time left; a frame that
  only shows it leaves it standing.
- params: none.
- switch: none.
- A frame of play, Begun → picture `Shown`: its place `(x div 256, y div 256)` and its time left,
  as the frame leaves it [R-countdown-start, R-countdown-wait, R-countdown-first-ticks,
  R-countdown-x-corner, R-countdown-elevator, C-countdown-shown-only].
- A frame whose scene only shows the countdown, no start → the frame reports NoExpiry and
  shows the countdown as it stands, `Shown` as above if Begun, Absent if Dormant; its time,
  age and place carry to the next frame [R-countdown-elevator, C-countdown-shown-only,
  C-countdown-shown-dormant, C-countdown-shown-in-wait, C-countdown-shown-in-hold].
- So a frame that only shows it doesn't count toward its wait or its hold: the running frame
  after it goes on from the same age (C-countdown-shown-in-wait, C-countdown-shown-in-hold).
- A frame of play while the station's elevator holds her, whatever the scene chooses, no start
  → as a frame that only shows it [R-countdown-elevator, C-countdown-elevator-holds,
  C-countdown-elevator-in-wait, C-countdown-elevator-dormant]
- A frame of play while the elevator holds her, with a start → refused before any effect
  [C-countdown-elevator-start]
- A step outside play, the countdown Begun, the doors drawing it → picture `Shown` at its place
  with its time left, as it stands; it doesn't change [R-countdown-passage-drawn,
  R-countdown-passage-contents, C-countdown-passage-drawn]
- A step outside play, the doors drawing the passage's sprites but not the countdown, or
  drawing it while it is Dormant → picture `Absent`; the countdown doesn't change
  [R-countdown-passage-hidden, C-countdown-passage-hidden, C-countdown-passage-dormant]
- A step outside play on which the doors draw neither the passage's sprites nor the countdown
  → picture `Kept`: nothing is drawn anew, and the picture shown last stays up; the countdown
  doesn't change [R-countdown-passage-contents, C-countdown-passage-nothing-drawn]
- So on a passage's first frame of work, when the doors keep the items dark, they draw her and
  the enemies but not the countdown, and it isn't shown; it is shown again on the next
  (R-countdown-passage-hidden).
- So while the next room's contents load the doors draw nothing, and the countdown stays up as
  it was (R-countdown-passage-contents).
- checked: oracle (R-countdown-start, R-countdown-wait, R-countdown-first-ticks,
  R-countdown-x-corner, R-countdown-elevator, R-countdown-passage-drawn,
  R-countdown-passage-hidden, R-countdown-passage-contents); constructed
  (C-countdown-shown-only, C-countdown-shown-dormant, C-countdown-shown-in-wait,
  C-countdown-shown-in-hold, C-countdown-elevator-holds, C-countdown-elevator-in-wait,
  C-countdown-elevator-dormant, C-countdown-elevator-start, C-countdown-passage-drawn,
  C-countdown-passage-hidden, C-countdown-passage-dormant, C-countdown-passage-nothing-drawn).

### CountdownLayout
- kind: output.
- summary: a shown countdown is the word TIME at its place and its six digits in a row beside
  it, at fixed distances, all in one colour set.
- params: none.
- switch: none.
- A picture `Shown` at place `(x, y)` with time left `m'ss"cc` → seven figures, in this order:
  the word TIME at `(x, y)`; the digits of the minutes, tens then units, at `(x − 28, y)` and
  `(x − 20, y)`; of the seconds at `(x − 4, y)` and `(x + 4, y)`; of the hundredths at
  `(x + 20, y)` and `(x + 28, y)`. Every piece of every figure is in the sprites' colour
  set 5, whatever colour set the importer gives the piece [R-layout-start, R-layout-corner,
  R-layout-elevator, C-layout-nines, C-layout-zeros, C-layout-mixed]
- A picture `Shown` → one draw, for the budget of sprites: `Capped`, of every piece of the seven
  figures, the figures in the order above and each figure's pieces in the importer's order; its
  count is the sum of the seven figures' piece counts [R-layout-start, R-layout-corner,
  R-layout-elevator, C-layout-nines, C-layout-zeros, C-layout-mixed, C-layout-counts]
- A picture `Absent` → no figures and no draw [C-layout-absent]
- A picture `Kept` → no figures and no draw: the figures shown last stay up [C-layout-kept]
- A picture `Shown` at a place outside the countdown's places (x 128 to 220, y 48 to 128),
  where its pieces could leave the screen → refused before any effect [C-layout-outside,
  C-layout-x127, C-layout-x221, C-layout-y47, C-layout-y129]
- So every piece the countdown shows is on the screen: the countdown's place never leaves that
  range (`CountdownBegins`, `CountdownSlides`).
- So a tens digit of 0 is drawn too: 0'05"07 shows six digits (C-layout-zeros).
- So the minutes' and hundredths' pairs sit 24 pixels either side of the seconds' pair, each
  digit 8 pixels after the one before it within its pair (C-layout-mixed).
- So the order is the one the sprite encoder draws them in: where two figures overlap, the
  earlier is in front of the later.
- So the sprite table fills, if it does, in the figures' order: the pieces it has no slot for
  are the last ones, from the hundredths' units back. The budget only counts; where each piece
  lands on screen is this entry's and the importer's.
- checked: oracle (R-layout-start, R-layout-corner, R-layout-elevator); constructed
  (C-layout-nines, C-layout-zeros, C-layout-mixed, C-layout-counts, C-layout-absent,
  C-layout-kept, C-layout-outside, C-layout-x127, C-layout-x221, C-layout-y47, C-layout-y129).

## 6. Out of scope, and who supplies it

- **The weapons:** firing, and the drop of the selection after a shot (below). They read
  `the selection after the controls` and `Switched` (a switch drops the charge), in the same
  frame.
- **Her look:** her gun opens or closes when the selection changes, and a switch reloads her
  suit's colours; they read `the selection after the controls` and `Switched`, in the same
  frame.
- **Energy, reserves and pickups:** the values this domain shows, and the pickup that calls
  `IconsAppear`.
- **Progress:** the area, the map collected, the explored cells of the other areas: those of the
  area she enters on a step outside play that leads into another area (`a new area`); it keeps
  the explored cells of the area she leaves.
- **Arrival and room setup:** the event that puts up the new file's HUD before the fade, and the
  opening map preview for the prepared room. The new file's progress supplies her fresh energy.
- **The load flow and the pause screen:** rebuilding the HUD on a saved-file load, the Zebes
  landing and demo startup, and drawing it on the pause screen's own frames (§1.3).
- **Doors:** the frame count's reset at a door.
- **Doors and the load flow:** `a boss encountered`, on entering the room of Kraid,
  Draygon, Crocomire, Phantoon or Ridley (Ceres's or Norfair's) while it lives, outside a frame
  of play; and `the mini-map turned on`, in each door's passage ahead of the next room's boss,
  at a load, at a new game and at the demos' load, each a step outside play.
- **The main loop:** which frames are frames of play and which are steps outside play (§1.3).
- **The bosses' domain (Crocomire's fight):** `the mini-map turned on` when Crocomire falls into
  the acid, during a frame of play.
- **Her control (samus-movement, the stations, cinematics and the intro):** `the mini-map runs`,
  false while she is held at a station, drained, entering or leaving the gunship, or shown by the
  game's opening; `who moves her` and `which way she faces`, as the frame begins.
- **Her motion (samus-movement):** `her position` each frame of play, her position after her
  moves (`MovesAsShePosed`).
- **The bosses' domain (the fight with Mother Brain):** `Mother Brain falls`, when her first
  form falls, her brain in the tank destroyed, during a frame of play.
- **The opening's scenes (the cinematics):** the selection they give her: missiles as the
  opening's Mother Brain scene starts, none as its hatching scene starts (§7). The opening
  shows no HUD, and its scenes are steps outside play: her input there is the opening's own and
  never presses item select or item cancel.
- **Who drops the selection** (`the selection dropped`): the weapons, before the status bar,
  the selection: after a shot of the one-shot item or of the last of the selected ammunition,
  after a special beam attack, and as she puts away the x-ray scope or the grapple beam, being the
  one-shot item; Mother Brain's rainbow beam, before the
  status bar, as it empties her ammunition: the one-shot item whenever it empties a kind of
  ammunition, and the selection with it when that kind is selected; an elevator starting, with
  the game's drop-the-selection option on, before the status bar; her death, on its first frame, after
  the status bar; and, on steps outside play, a door's passage with that option on,
  and the station exploding with her aboard when the escape's time runs out.
- **The importer:** the HUD's pictures (§1.4) and her map's; the countdown's figures (§5.1): the
  word TIME and the digits, each figure's pieces, their count and where they sit around the
  figure's place.
- **The escape's scene (the station's boss, Ceres Ridley):** `the countdown starts`, at one
  minute, as his self-destruct sequence ends and the escape begins, on a frame of play that runs
  the countdown; Mother Brain's escape will start one at three minutes. The scene also reads the
  expiry answer: when the time runs out the station's escape ends with the screen whiting out,
  and from then the scene only shows the countdown. That ending is the scene's, not this
  domain's.
- **The scene and her control (`the countdown runs`):** every frame of play in the station runs
  the countdown, from her arrival through the escape to the frame she reaches the elevator (the
  frames Ridley pushes her aside among them). From the next frame on she is locked in the
  elevator and the screen blacks out; her control reports that the elevator holds her (`who
  moves her`), and from it this domain only shows the countdown (`CountdownShown`).
- **The doors:** `the passage's sprites drawn` and `the countdown drawn` on each step of a door's
  passage, from world-doors' `WhatRuns`; this domain gives the picture as it stands on those steps
  while the countdown has begun (`CountdownShown`). The passage is a step outside play, so the
  countdown stands still through it.
- **The coordinator of time (T1):** the count of finished frames.
- **The sprite encoder:** drawing the countdown's figures (`CountdownLayout`), each figure's
  pieces at its place, in the figures' order and in front of the room.
- **The sprite budget (sprite-budget):** which of the countdown's pieces get a slot, from
  its one `Capped` draw (`CountdownLayout`).
- **The video encoder:** moving the HUD's cells to the screen every frame.
- **The sound domain:** when the `Click` request is heard, or dropped.

## 7. Open questions

1. Both of the mini-map's column rules, the diagonal picture, the bosses' blank, the one-shot item
   and a pickup's icon have constructed vectors only; a recording of a pickup, of a one-shot item
   and of Kraid's fight would give the harness cases for most of them.
2. The opening's scenes set the selection (§6): the weapons fire missiles in its Mother Brain
   scene. Whether a scene's selection is an input of this domain (the selection becomes it, not
   the one-shot item) or the cinematics own the selection while the opening shows no HUD is the root's
   to settle before the whole-movie run; no compared frame reaches it, since the opening shows
   no HUD.
3. The station raises the countdown start when the warning ends (`WarningEnds` in
   [Ceres Ridley](boss-ceres-ridley.md)). The harness still supplies which frames run the
   countdown and which only show it (§6). The doors read `Begun` in the current countdown.
4. Nothing clears a begun countdown in this spec. The game clears it as the station explodes,
   in the black-out that follows when the countdown has run out, and as a game starts or
   loads; those are the explosion's beginning, the escape's scene's (after Expired) and the load
   flow's, which would raise a clear the way the scene raises a start.

## Source references

- [src/countdown.rs](../../crates/clean/hud/src/countdown.rs)
  - `CountdownBegins` (`BegunCountdown::begun_at`, `Countdown::play`, `MIDDLE`, `StartTime`)
  - `CountdownLayout` (`PicturePlace`)
  - `CountdownRunsOut` (`CountdownExpiry::Expired`, `TimeLeft::tick`)
  - `CountdownShown` (`Countdown::passage_picture`, `Countdown::picture`, `Countdown::play`,
    `CountdownPicture`, `CountdownPlace::whole_pixels`, `frame_runs`)
  - `CountdownSlides` (`BegunCountdown::run`, `CORNER`, `CountdownPlace::slid`, `SLIDE_AGE`,
    `SLIDE_STEP`, `Stage::Sliding`)
  - `CountdownTicks` (`BEATS`, `Beat`, `BegunCountdown::run`, `FinishedFrames`, `RHYTHM`,
    `Stage::InTheMiddle`, `TimeLeft::tick`, `hundredths_taken`)
  - `CountdownWaits` (`BegunCountdown::run`, `STILL_FRAMES`, `Stage::Waiting`)
  - `EscapeCountdown` (`Countdown::Dormant`, `Countdown::play`)
- [src/events.rs](../../crates/clean/hud/src/events.rs)
  - `SwitchClick` (`HudEvent::Click`)
  - `Switching` (`HudEvent::Switched`)
- [src/figures.rs](../../crates/clean/hud/src/figures.rs)
  - `CountdownLayout` (`COUNTDOWN_COLOURS`, `CountdownFigures`, `CountdownPicture::layout`, module,
    `ROW`, `laid_out`)
- [src/her_control.rs](../../crates/clean/hud/src/her_control.rs)
  - `CancellingTheItem` (`she_can_switch`)
  - `CyclingItems` (`she_can_switch`)
- [src/inputs.rs](../../crates/clean/hud/src/inputs.rs)
  - `CyclingItems` (`StockAtStart::has`)
- [src/item.rs](../../crates/clean/hud/src/item.rs)
  - `CyclingItems` (`SelectableItem`, `SelectableItem::ORDER`)
- [src/mini_map.rs](../../crates/clean/hud/src/mini_map.rs)
  - `BossBlanksTheMap` (`HudState::boss_blanks_the_map`)
  - `DiagonalPicture` (`ABOVE`, `HudState::explore_and_draw_mini_map`, `PICTURE_NUMBER_MODULUS`,
    `is_diagonal`)
  - `Exploring` (`HudState::explore_and_draw_mini_map`, `SCREEN_PX`, `her_screen`)
  - `FirstColumnsShift` (`ALONG_AND_UP`, `FIRST_COLUMNS_SHIFT`, `LAST_OF_FIRST_COLUMNS`)
  - `HerBlink` (`HudState::her_blink`)
  - `LastColumnsShift` (`BACK_AND_DOWN`, `FIRST_OF_LAST_COLUMNS`, `LAST_COLUMNS_SHIFT`)
  - `MiniMapStill` (`BLOCK_PX`, `HudState::mini_map_turned_on`, `HudState::mini_map_updates`)
  - `MiniMapWindow` (`DIRECT`, `HudState::window_cell`)
  - `NewFileMiniMap` (`HudState::draw_opening_preview`)
  - `OutOfPlay` (`HudState::mini_map_turned_on`)
- [src/new_file.rs](../../crates/clean/hud/src/new_file.rs)
  - `NewFileMiniMap` (`HudState::new_file`)
  - `NewFileStatusBar` (`HudState::new_file`)
- [src/pictures.rs](../../crates/clean/hud/src/pictures.rs)
  - `SelectionHighlight` (`HudPictures::blank_cell`)
- [src/rules.rs](../../crates/clean/hud/src/rules.rs)
  - `BossBlanksTheMap` (`Rules::boss_screens`, `reference_screens`)
  - `HerBlink` (`REFERENCE_HER_BLINK_FRAMES`, `Rules::her_blink`)
  - `OneShotFlash` (`REFERENCE_ONE_SHOT_FLASH_FRAMES`, `Rules::one_shot_flash`)
- [src/selection.rs](../../crates/clean/hud/src/selection.rs)
  - `CancellingTheItem` (`Selection::apply_drop`, `Selection::respond_to_controls`)
  - `CyclingItems` (`Selection::cycle`, `Selection::respond_to_controls`)
  - `OneShotItem` (`Selection::cycle`)
  - `Switching` (`Selection::respond_to_controls`)
- [src/state.rs](../../crates/clean/hud/src/state.rs)
  - `AmmoCounts` (`Shown`)
  - `EnergyGauge` (`Shown`)
  - `SelectionHighlight` (`Shown`)
- [src/status_bar.rs](../../crates/clean/hud/src/status_bar.rs)
  - `AmmoCounts` (`HudState::ammo_counts`, `HudState::draw_number`)
  - `AutoReserveSign` (`HudState::reserve_sign`)
  - `EnergyGauge` (`ENERGY_PER_TANK`, `HudState::draw_number`, `HudState::energy_gauge`)
  - `IconsAppear` (`HudState::icon_appears`)
  - `OneShotFlash` (`HudState::one_shot_flash`)
  - `SelectionHighlight` (`HudState::colour_icon`, `HudState::highlight`)
  - `SwitchClick` (`HudState::draw_status_bar`)
- [src/step.rs](../../crates/clean/hud/src/step.rs)
  - `CountdownShown` (`HudState::out_of_play`)
  - `OutOfPlay` (`HudState::out_of_play`)
  - `Switching` (`FrameOutputs::selection_after_controls`)
- [tests/interface_hud_vectors.rs](../../crates/clean/hud/tests/interface_hud_vectors.rs)
  - `NewFileMiniMap` (`the_setup_state_carries_into_play`)
  - `NewFileStatusBar` (`the_setup_state_carries_into_play`)
- [game/src/production/hud.rs](../../crates/game/src/production/hud.rs)
  - `CountdownLayout` (`countdown_art`)
- [game/src/production/played/clock_picture.rs](../../crates/game/src/production/played/clock_picture.rs)
  - `CountdownLayout` (`ClockPicture::prepare`)
  - `CountdownShown` (`ClockPicture::prepare`)

### CountdownInTheSharedPicture

- kind: output.
- summary: the countdown contributes its figures through the
  [sprite draw list](sprite-draw-list.md#appending-to-a-picture-already-being-prepared).
- params: none.
- switch: none.
- A `Shown` countdown offered by the picture's owner → a `Countdown` layer contribution in
  `CountdownLayout` order, using replacement colour row 5, the figures' own art and looks,
  wrapping coordinates and the capped budget. Only the prefix that fits at the current cursor is
  written. The remaining figures and their order are still available to the consumer that reports
  the countdown's intended appearance [C-countdown-append-order, C-countdown-append-full].
- An `Absent` or `Kept` countdown → no request. The prepared countdown-only picture becomes
  empty for `Absent` and retains its current contents for `Kept`. Publication copies the prepared
  projection to the displayed projection [C-countdown-append-hold].
- The countdown-only projection starts with empty settings and cursor zero. In the shaft, the
  countdown shares the cursor and settings with the effects and the other figures named by the
  shaft's picture order. The blackout pass owns the order and which figures to offer. Its countdown
  starts at slot zero with replacement settings for its occupied slots. Where the pass offers the
  standing picture, it follows the countdown and replaces settings for its own occupied slots
  [C-append-carried-settings].
- On `Shown` or `Absent`, each of the eleven content figures must have at most 65,535
  pieces, including unused digits. On `Shown`, the total of the seven selected occurrences
  must also fit that bound before the capped budget runs. A refusal leaves both countdown
  projections, the shared table and its cursor as they were. `Kept` reads no figure content
  [C-countdown-append-aggregate, C-countdown-append-unused, C-countdown-append-unread].
- For a supplied piece, use its signed column offset modulo 512, represented from −256 to 255,
  and its signed row offset. Use the low nine bits of its picture and the low two bits of its
  priority. Keep its size and flips and replace its colour row with 5
  [C-countdown-append-normalise].
- The blackout's zero-piece publication guard and the refusal when the standing picture
  reaches or passes the table end are compatibility rules owned by #1352.
- checked: constructed (C-countdown-append-order, C-countdown-append-full, C-countdown-append-hold,
  C-append-carried-settings, C-countdown-append-aggregate, C-countdown-append-unused,
  C-countdown-append-unread, C-countdown-append-normalise).
