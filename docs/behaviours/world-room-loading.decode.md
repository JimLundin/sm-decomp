# Room loading records

These notes identify the cuts for [Room loading](world-room-loading.md). The vectors use
invented content. Test their ordering separately from palette and transfer data in replay.

## Sources

- RoomTiles. Bank 82 `$E3C0`. The shaft exit's hall fetch is on
  `chain-any-0001-DF45:303..324`. The escape shaft's tile art is present on
  `chain-any-0010-DF8D:221`. See the
  [tile evidence](world-shaft-entry.decode.md#the-shafts-tile-sheet-no-entry).
- RoomContents. Bank 82 `$E4A9`, with door and room setup at `$EB6C`. Compare
  `chain-any-0001-DF45:324..325` and `chain-any-0010-DF8D:221..222`. The return window in
  `chain-any-0006-E0B5:1690..1698` starts with cleared actors and ends in the slide wait.
- StationPlacements. The return and escape shaft windows are starting points for slot and mount
  comparison. Game-side synthetic placement tests give distinct door kinds and palettes.
- RoomCalls. Bank 82 `$E2F7` releases line effects and `$E36E` builds the room. The shaft exit
  cuts are 293 and 296. The escape shaft entry cuts are 157 and 160.
- FinishRoomLoad. `chain-any-0006-E0B5:1698..1781` covers the rest of passage. Cut 1782 is the
  following ordinary work cut.

[Bank 82](https://patrickjohnston.org/bank/82)

## Replay comparisons

Compare the visible and target palettes at `$7E:C000` and `$7E:C200`. Compare physical
CGRAM separately on publication, following [the door record](world-doors.decode.md).
Use the existing played room-video witness to check requested tile and palette effects
through their publication. Observe the selected tileset's staging and VRAM as described
in the shaft entry notes. Compare room identity and the grid at the room build and
closures. The [shaft entry mappings](world-shaft-entry.decode.md#record-comparison)
identify the room dimensions, cells, marks and view in those windows.

Cut classification and completion of room work are borrowed timing facts. A lag cut
can interrupt a write. Use a complete work cut for comparison of the selected palette
or tile effect and check NMI publication independently. The constructed vectors supply
actor phases explicitly. The station slot and map mappings still need independent
record confirmation before the first spec gate.
