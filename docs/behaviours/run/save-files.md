# Save files

Mechanisms: types::play_time

The cartridge remembers three files, the last file chosen and whether the game has
been completed. Choosing a file starts a run or resumes one. The game records a
restart point at the Ceres arrival and again at the escape.
[Vectors](../../../scenarios/vectors/save-files.toml).

## Header

**Scope.** The `save_files` area crate owns the cartridge check and startup file
reads, file selection, starting a fresh file, both automatic saves through the
flight to Zebes, and the frame of
work in which each of these happens on the way from file select to Ceres. The cartridge
needs a live owner. The existing battery image codec already represents the three
records, both checksum copies and the remaining bytes.

**Reads.** Boot requests the cartridge check and startup read. For each frame
of work of file select: its stage and load step as the frame begins, and the
file it reports chosen in that frame, if any. For each frame of work of the
options menu: the settings after it. From the flight to Ceres: its last frame
of work, the one that hands on to the arrival. Options supplies changes to
settings and controls. At an automatic save, the scene gives the restart point
and the live owners supply equipment and persistent progress, current energy and
ammunition, the selected weapon, settings and controls, explored maps, and play time.

**Reports.** The complete battery image, the startup demo count, the menu's
initial cursor and file summaries, and the active slot and start data. Fresh and
resumed data go to the live owners that supply the next save. Each file summary
reports whether the slot held a file and, on success, its energy capacity, energy
and play time. How the chosen file begins, which the options menu reads as it
begins.

**Leaves to others.** This owner decides the frame of work in which file
select's inspection, the choice and its load, and the arrival save happen, from
the screens' reports above. The blackout requests the escape save itself. The
live owners run gameplay after receiving start data. Cartridge bus timing, CPU
work within a frame, the timing of an interrupted transfer, and so which frame
end shows the first half of a milestone pair, belong to the platform. File
copying, clearing by player choice, save stations and actual gameplay after the
Landing Site handoff are outside this scope.

## Memory and boundary

Cells: quantities and readers at the save boundary.

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| cartridge | `Cartridge` with three `SlotRecord` values, `RememberedSelection`, `CompletionMark` and `RetainedCartridgeData` | BootFiles, MenuFiles, ChooseFile, WriteFile, output |
| slot record | `EncodedRun`, 814 unsigned 16-bit words, and two independent `CheckPair` values, each two unsigned 16-bit words | ReadSlot, WriteFile, output |
| remembered selection | two unsigned 16-bit words, including unrecognized values | MenuFiles, ChooseFile, output |
| completion mark | `save_files::CompletionMark`, 12 opaque bytes | BootFiles, output |
| retained cartridge data | 3,260 opaque bytes and four spare unsigned 16-bit words | output |
| active slot | optional `FileSlot`, one of the three labelled slots | ChooseFile, WriteFile, scene handoffs |
| run data | `RunSnapshot` with `PlayerProfile`, `Progress`, `EnumMap<Area, ExploredCells>`, `RestartPoint` and `RetainedRunData` | ReadSlot, ChooseFile, WriteFile, options and gameplay owners |
| working profile | `PlayerProfile` with retained profile values, carried from the last successful read or current run | BootFiles, MenuFiles, ChooseFile |
| file read result | `ReadResult`, copied `EncodedRun` plus either a decoded run or empty with the default location | BootFiles, MenuFiles, ChooseFile, output at the exact boundary |
| inspected menu | a completed `MenuFiles` result for this cartridge session | ChooseFile |
| restart point | `RestartPoint` with a destination (`Intro`, `CeresArrival`, `ZebesFlight`, `InPlay`, or an unrecognized value), an area and an unsigned 16-bit station number | ChooseFile, WriteFile, options and the next scene |
| demo count | `DemoCount`, three or four sets | the title screen |
| pending choice | optional selected slot and prior working profile, with the selection words published | ChooseFile |
| pending write | optional selected slot and the new pair, with the captured payload published | WriteFile, output |
| how the file begins | optional `FileBegins`, the same shared type the options menu reads in `OptionsBegins` and `OptionsLeave`: `Intro`, `Escape`, `CeresArrival` or `InPlay`; none when the destination is unrecognized | output (the options menu) |

State can be carried, inspected and restored, including the pending actions.
No write updates a different slot, the spare check words or the retained
battery bytes. Start with the cartridge supplied at power-on and advance it
with requests and live owner values.

### The exact format boundary

Bindings use `types::save_files::Binding`. A refused encoding carries the
button as a typed value for the save writer and both frame routes to report.

The model depends on a supplied `SaveFormat`. It has three responsibilities.

1. Supply the fixed completed and incomplete marks as exact byte values. The
   model compares the current mark byte for byte and can assign the incomplete
   mark. The supplied marks are distinct. The model carries all other mark values through a read.
2. Encode a complete `RunSnapshot` into all 814 words of an `EncodedRun`, or
   return the typed refusal in `EncodeRun`.
   Decode those words back into a typed snapshot. An unrecognized field remains
   representable as an opaque encoded value, with its exact width and contents.
   The format supplies any pass-through values needed to preserve it when other
   fields change. Decode also exposes the stored area, station and destination
   independently. For unsupported destinations the caller receives the
   unrecognized route and decides which scenes it can start. The checksum
   validates words even when a field has no recognized meaning.
3. Map between the 8,192-byte image and the complete `Cartridge`, including
   the spare words and untouched bytes. The exact adapter uses this conversion
   at its input and output edges. The model operates on the typed values and
   requests encoding at capture. Round trips of an arbitrary battery image
   preserve each byte. For edited snapshots, all words covered by the checksum
   come from the format's output, including route, location and opaque values.

The actual format is supplied at integration. Its explored-map projection
comes from the exact edge. The clean model tests use the invented format
in the vectors. That format assigns its own byte positions and codes. The
adapter must prove the real mark, the full typed payload encoding, the
six-area projection, and lossless battery bytes with independent observations.

The player profile includes equipment owned and in use, control bindings,
settings, energy and capacity, reserves, ammunition and capacities, the
selected weapon, the four components of play time, a placement-disabled value,
a spare startup word, and other retained words. Progress includes events,
defeated bosses, acquired items and their count, opened doors, map and save
stations and elevator progress. A typed snapshot also holds pass-through
progress data and the retained tail. Only the reads and initialization that
write those values replace them. The map value has 256 bytes per area, each
byte covering eight cells. At a save, use the current area's live map in place
of its remembered map. The supplied format packs its named cells for the six
areas on Zebes. On read, expand onto blank maps and apply the packed cells in
format order. The explored cells of Ceres stay empty on expansion.

### Publication and continuation

The caller identifies an admitted request and tells the model how far it
finished. For a choice, the two milestones are `SelectionWritten` and
`ChoiceLoaded`. Start by storing the selection words and slot, with the
working profile retained for the load. On `ChoiceLoaded`, read the selected
slot as it was left by the menu scan, apply its result and clear the pending
choice. A finished request may reach both milestones in the same frame. The
active run becomes available only on `ChoiceLoaded`.

For a save the milestones are `PayloadWritten` and `ChecksWritten`. Capture
once and request encoding once. On success, publish the selected payload and
retain its checksum with the pending slot. On `ChecksWritten`, publish both
pairs and clear the pending
write. A finished request may reach both milestones in the same frame. Resume
a pending action with its completion input. No new choice, read or save runs
between these milestones. Restoring a checkpoint after the first milestone
carries the complete image, the pending action and the prior data needed at its
completion. Caller values supplied for a later capture have no effect on a
pending save. The platform owns finer staging progress within each milestone.

## Rules

### ReadSlot

- kind: mechanic
- summary: accept either complete matching checksum pair, or clear the damaged file.
- params: none
- switch: fixed
- Either complete pair matches → return the copied payload and its decoded
  run. Keep both original pairs in the cartridge. Compute
  `sum = sum(words) mod 65536` and `complement = 65535 - sum`. A pair passes
  only if both values match [C-primary, C-mirror, C-opaque-encoding].
- Neither pair matches → report empty, with Crateria and station zero.
  Return the original payload in the read receipt and clear the cartridge's
  payload. Preserve both pairs and the existing working profile and maps.
  The original copied payload remains available in the receipt after the clear
  [R-boot, R-menu, C-split-check, C-stale-check, C-failed-copy].
- checked: oracle (R-boot, R-menu). Matching and stale checks are constructed.

### BootFiles

- kind: mechanic
- summary: check the cartridge and find out how many demos are available.
- params: none
- switch: fixed
- Valid cartridge layout → restore the original cartridge bytes when the check
  finishes. The diagnostic can temporarily clear the image and write its test
  pattern. Its interrupted progress is a platform input [R-boot, C-boot-stops].
- The startup reads find a valid file → stop at the first valid slot in menu
  order. Report four demos if the completion mark says completed and three
  otherwise [C-boot-stops, C-boot-unmarked].
- All three startup reads fail → mark the game incomplete and report three
  demos [R-boot, C-boot-empty].
- checked: oracle (R-boot). The startup reads with a valid record are constructed.

### MenuFiles

- kind: mechanic
- summary: inspect all three slots and recover the last cursor choice.
- params: none
- switch: fixed
- File menu loads → read all three slots and return their summaries. Carry
  each successful decoded working profile into the next read. A failed
  read keeps that profile. Use the
  remembered slot for the initial cursor if `0 <= slot <= 2` and
  `(slot & selection_check) == 0`. Otherwise begin at A
  [R-menu, C-cursor-weak, C-cursor-overlap, C-cursor-range, C-fresh-keeps-profile].
- checked: oracle (R-menu). A remembered choice is constructed.

### ChooseFile

- kind: mechanic
- summary: record the player's choice and provide the run to start or resume.
- params: none
- switch: fixed
- Player confirms a slot after a completed menu scan → at
  `SelectionWritten` set the active slot and record the slot number
  (A is 0, B is 1, C is 2) and its 16-bit bitwise complement. Retain the
  prior working profile and publish the run at `ChoiceLoaded`
  [R-choice, C-select-mirror, C-select-resumes].
- The chosen slot loads → restore the saved profile, progress, location and
  maps. The current area uses its restored map. The explored map of Ceres is
  empty. Options receives the start route from the saved destination
  [C-select-mirror].
- The chosen slot still fails when the load finishes → start with 99
  current and maximum energy, zero ammunition and reserves, no equipment
  and no weapon selected. Clear acquired items, changed locations, door and
  station progress, elevator progress, map collection, remembered maps and
  play time. Leave the unassigned working profile values from the menu
  session. Set placement disabled and the spare startup word to unsigned
  one. The inspected slot's copied progress, route and retained tail are
  zero because the scan already cleared it. Start at the intro with no
  events, boss results or acquired item count. Move with directions, jump
  with A, run with B, shoot with X, cancel items with Y, select items with
  Select, aim up with R and aim down with L. The four directions are bound
  to the pad's Up, Down, Left and Right. The reserve tanks' mode is unset and
  the spare supply word is zero. The equipment owned and in use is cleared
  whole, including any part that names no item or beam, and each of the four
  play-time components is zero. Japanese text, moonwalk and weapon reset start
  off. These values replace the working profile's, whatever it held. The choice
  words are the only persistent write for an already-cleared slot [R-choice,
  R-choice-timing, C-select-fresh, C-fresh-profile, C-fresh-keeps-profile,
  C-select-resumes].
- checked: oracle (R-choice). Resuming a populated slot is constructed.

### EncodeRun

- kind: encoding
- summary: report whether the full run can be stored.
- params: none
- switch: fixed
- A direction or action is bound to typed Start → report that Start cannot
  be encoded, with a typed error and no payload [C-encode-start].
- All bindings can be stored → return the complete payload with the existing
  layout. A binding carried as an unrecognized word keeps that exact word,
  including a raw word for Start [C-encode-bindings]. `ReadSlot` covers reading
  a payload with unrecognized data [C-opaque-encoding].
- checked: constructed (C-encode-start, C-encode-bindings).

### WriteFile

- kind: mechanic
- summary: save the active run at the two cutscene transitions or report why it cannot be saved.
- params: none
- switch: fixed
- The trip to Ceres ends → capture live state with the Ceres Arrival destination,
  Ceres area and station zero. Publish the active slot's payload and
  then its checks [R-arrival, C-save-B, C-save-resumes, C-fresh-keeps-profile].
- The Ceres escape fade ends → capture live state with the Zebes Flight
  destination and the current area and station. Publish the active slot's
  payload and then its checks [R-escape, C-save-C].
- A direct write request → check for a pending action, then for an active
  slot, then request encoding. Use the supplied live run. A direct write
  needs no separate run in the owner. Report the first refusal in that order,
  including a typed encoding failure from `EncodeRun`
  [C-write-refuses-start, C-write-refusal-order].
- Game receives a direct write request → its existing typed binding refusal
  takes precedence over a pending action or missing active slot
  [C-game-write-order].
- A new capture is refused → keep the complete prior state and battery
  image, including the payload, both check pairs and any pending action.
  Correcting the input and retrying the same admitted request gives the same
  result, state and image as a fresh request with the corrected input
  [C-write-refuses-start, C-frame-refuses-start, C-game-write-order].
- A write already reached `PayloadWritten` → completion publishes the saved
  pair into both copies, including after restoration. The present profile
  can contain a binding that would fail a new capture. With the same live
  profile after completion, the result state and image match a one-shot
  write of the captured run [C-write-resumes-unencodable, C-save-resumes].
- checked: oracle (R-arrival, R-escape). The typed refusal, precedence,
  corrected retries and completion with an unencodable profile are constructed.

### MenuInspectsFiles

- kind: mechanic
- summary: file select's load inspects the three slots in its fourth frame of work.
- params: none
- switch: fixed
- File select `Loading` at step 3 as a frame of work begins → that frame of work
  inspects the three slots as `MenuFiles` states, before file select reads which
  slots hold a file at its end [R-inspect-load, C-inspect-on-fourth].
- A frame of work at any other step → no inspection [C-inspect-on-fourth].
- checked: oracle (R-inspect-load), though the movie's slots are already empty, so
  only the constructed vector tells an inspection from none.

### ChoiceRecorded

- kind: mechanic
- summary: the frame of work in which file select reports a file chosen records the choice, then
  loads the file.
- params: none
- switch: fixed
- File select reports a slot chosen in a frame of work, no file action pending → that frame of
  work records the choice (`SelectionWritten`), then loads the file (`ChoiceLoaded`). Its end has
  the active slot, the selection words and the ready run [R-choice-timing, C-choice-made].
- A frame of work of file select with no file chosen in it → no choice [C-choice-none].
- checked: oracle (R-choice-timing). The other slots are constructed.

### SettingsFollowMenu

- kind: mechanic
- summary: the run keeps the settings the options menu shows, so the next save holds them.
- params: none
- switch: fixed
- A frame of work of the options menu, a run started → the run's settings become the menu's
  settings after it: Japanese text, weapon reset and moonwalk. The next save captures them
  [R-settings-carried, C-settings-follow, C-settings-saved].
- No run started → no change [C-settings-no-run].
- checked: oracle (R-settings-carried). Other settings are constructed.

### ArrivalSaves

- kind: mechanic
- summary: the flight's last frame of work, which hands on to the arrival at Ceres, saves the run.
- params: none
- switch: fixed
- The flight's frame of work that hands on to the arrival → it captures the run as `WriteFile`
  states for the trip to Ceres, publishes the payload (`PayloadWritten`), then the checks
  (`ChecksWritten`) [R-arrival-timing, C-arrival-saves].
- A frame of work of the arrival → no save [C-arrival-saves].
- The arrival begun other than by the flight's hand-on (a file that begins at the arrival at
  Ceres) → no save [C-arrival-from-file].
- For a new hand-on save → require a started run, then no pending action,
  then an active slot, then a successful encoding. Report the first refusal
  through the frame call. Game's cartridge frame preserves this order for
  new saves and keeps its existing refusal representation
  [C-frame-refusal-order, C-frame-refuses-start].
- A frame-end report with pending work → at the first milestone leave
  the work pending. At a finished frame complete the pending work. Both
  reports return no new work regardless of the supplied scene or current
  run. A frame-of-work request for hand-on checks the new save in the
  order above and reports a pending action if the run is present
  [C-frame-refusal-order, C-write-resumes-unencodable, C-frame-pending].
- checked: oracle (R-arrival-timing). The frame refusal, order and pending
  work cases are constructed.

### StartRoute

- kind: mechanic
- summary: the saved restart point decides how the chosen file begins after the options menu.
- params: none
- switch: fixed
- The run started, its destination `Intro` → `FileBegins::Intro`, with the intro
  [R-route-intro, C-route-intro, C-select-fresh].
- Destination `ZebesFlight` → `Escape`, with the escape from the space station [C-route-escape].
- Destination `CeresArrival` → `CeresArrival`, at the arrival at Ceres [C-route-ceres].
- Destination `InPlay`, a file saved in normal play → `InPlay` [C-route-play].
- An unrecognized destination → none. What the options menu does then is its own
  (screens-options `OptionsBegins`) [C-route-unknown].
- checked: oracle (R-route-intro). The other routes are constructed.

## Order that matters

Boot and menu inspection publish the read receipts in menu order. A successful
receipt supplies the working profile and the remembered maps. A failed
receipt carries the read payload and default location, with the previous
working profile and maps still in use. Choosing a slot after inspection uses
the latest working profile and reads the selected slot again.

The boot check restores the battery before the startup reads can clear damaged
files. The file menu reads the three slots in menu order. A failed read preserves
both checks, so the next read may accept the cleared payload if one retained pair
matches zero. The menu scan must finish before a choice. A failed read of an uninspected
slot can copy damaged run data into its receipt. It cannot start a new file on
this path. The slot choice is visible
on the cartridge before the active run is ready. Options can change the active
run before the flight to Ceres captures it.

Each automatic save publishes its payload before the check pairs. Both saves in
the movie have an interrupted cut with the new payload and the preceding checks.
The next requested cut has both new check pairs. Reach the Landing Site handoff
with the escape save intact. Starting that room sets the runtime location to
the Landing Site and reads the live map for that area. The cartridge still
holds the restart point for the flight.

Within one frame of work, the inspection comes before file select reads which
slots hold a file. The selection is on the cartridge before the load. The
settings follow the options' step. The arrival's payload is on the cartridge
before its checks.

## Source references

- [src/boot.rs](../../../crates/clean/save_files/src/boot.rs)
  - `BootFiles` (`BootReport`, module, `SaveFiles<F>::boot_files`)
- [src/choice.rs](../../../crates/clean/save_files/src/choice.rs)
  - `ChooseFile` (`ChoiceProgress`, `ChoiceStage`, `FRESH_ENERGY`, `FRESH_SPARE_SUPPLY_WORD`,
    `FRESH_STARTUP_VALUE`, module, `NO_SUPPLY`, `SaveFiles<F>::choose_file`,
    `SaveFiles<F>::continue_choice`, `StartData`, `fresh_direction`, `fresh_profile`,
    `fresh_progress`, `no_gear`)
  - `StartRoute` (`StartData::begins`)
- [src/files.rs](../../../crates/clean/save_files/src/files.rs)
  - `EncodeRun` (`Refusal::UnencodableButton`)
- [src/format.rs](../../../crates/clean/save_files/src/format.rs)
  - `EncodeRun` (`SaveFormat::encode`)
- [src/frames.rs](../../../crates/clean/save_files/src/frames.rs)
  - `ArrivalSaves` (`SaveFiles<F>::arrival_save`, `SaveFiles<F>::end_frame`,
    `SaveFiles<F>::end_pending_frame`, `SaveFiles<F>::frame_of_work`, `SaveWork::Saved`)
  - `ChoiceRecorded` (`SaveFiles<F>::menu_frame`, `SaveWork::Started`)
  - `MenuInspectsFiles` (`INSPECTING_STEP`, `SaveFiles<F>::loading_frame`, `SaveWork::Inspected`)
  - `SettingsFollowMenu` (`SaveFiles<F>::options_frame`, `SaveWork::SettingsFollowed`)
- [src/menu.rs](../../../crates/clean/save_files/src/menu.rs)
  - `MenuFiles` (`MenuReport`, module, `SaveFiles<F>::menu_files`)
- [src/read.rs](../../../crates/clean/save_files/src/read.rs)
  - `MenuFiles` (`FileSummary`)
  - `ReadSlot` (`EMPTY_FILE_AREA`, `EMPTY_FILE_STATION`, module, `ReadReceipt`,
    `SaveFiles<F>::read`, `SaveFiles<F>::read_slot`, `integrity_pair`)
- [src/route.rs](../../../crates/clean/save_files/src/route.rs)
  - `StartRoute` (module, `file_begins`)
- [src/selection.rs](../../../crates/clean/save_files/src/selection.rs)
  - `ChooseFile` (`selection_of`, `slot_number`)
  - `MenuFiles` (`initial_cursor`)
- [src/write.rs](../../../crates/clean/save_files/src/write.rs)
  - `WriteFile` (`ARRIVAL_STATION`, module, `SaveCut`, `SaveFiles<F>::continue_write`,
    `SaveFiles<F>::write_file`, `SaveFiles<F>::write_arrival`, `SaveFiles<F>::write_slot`,
    `SaveFiles<F>::write_encoded`, `WriteStage`)
- [src/state.rs](../../../crates/clean/save_files/src/state.rs)
  - `ArrivalSaves` (`SaveFilesState::run`)
  - `BootFiles` (`DemoCount`)
  - `ChoiceRecorded` (`SaveFilesState::run`)
  - `ChooseFile` (`Destination`, `MenuInspection`, `MoveDirection`, `PendingAction::Choice`,
    `PlayerProfile`, `Progress`, `RememberedSelection`, `ReserveMode`, `RunSnapshot`,
    `UnnamedParts`, `WorkingRun`)
  - `MenuFiles` (`RememberedSelection`, `WorkingRun`)
  - `ReadSlot` (`CheckPair`)
  - `SettingsFollowMenu` (`SaveFilesState::run`)
  - `StartRoute` (`Destination`)
  - `WriteFile` (`Destination`, `PendingAction::Write`, `RestartPoint`, `RunSnapshot`)
- [clean/types/src/save_files.rs](../../../crates/clean/types/src/save_files.rs)
  - `BootFiles` (`CompletionMark`)
  - `ChooseFile` (`Binding`)
