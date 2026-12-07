# The music request: decode notes

The behaviour spec is [audio-music-request.md](audio-music-request.md); this document is
excluded from the implementer export. Bank references are to the bank logs.

## Sources, by entry

| Entry | Source |
| --- | --- |
| `RequestsWaitInOrder` | `$80:8FC1` (8-frame delay; returns in demo, game state 28h and above; returns when the ring's next index plus 2 equals its start index, so seven wait); `$80:8FF7` (delay `max(Y, 8)`; returns in demo; no fullness check, so an eighth overwrites the ring's alias of empty) |
| `TheEighthPlace` | `$80:8FF7` writes the ring's next slot whatever it holds; with eight entries the next index equals the start index, which `$80:8F0C` reads as empty (it starts nothing while the timer is 0) and `$80:8FC1` reads as fewer than seven. A write then lands on the start slot: on a stranded entry (lost), or on the head while it counts (`$063D` keeps the head's copy, which still takes effect; the slot is then cleared, so the new entry is lost and the start index passes the other seven). `$80:8EF4` still sees the stranded entries' timers |
| `OldestCountsDown` | `$80:8F0C`: `DEC $063F`, `BMI` to the load branch (the timer was 0, or above 8000h: past the delay range's top), `BEQ` to the effect |
| `TrackTakesEffect` | `$80:8F18..8F5C`: entry bit 15 clear; `$07F5` = entry & 7Fh, written to APU IO 0; the slot cleared and the start index advanced; falls through to the load of the next head in the same call |
| `SetTakesEffect` | `$80:8F62..8FA2`: entry bit 15 set; `$07F3` = entry & FFh; upload to APU (`$80:8024`) from the pointer at `$8F:E7E1`; the slot cleared, the start index advanced; returns without loading the next head, so the timer stays 0 and the next call's `DEC` goes negative and loads it |
| `TheReply` | `$80:8EF4`: carry set when any of the eight slot timers `$0629..0637` is non-zero; a processed slot's timer is cleared; senders read the current set `$07F3` and track `$07F5` |
| `ChangesHoldTheEffects` | `$80:8F2F`, `$80:8F9B`: `$0686` = 8; `$82:89EF` decrements it and, while it was above 0, skips the three sender states and writes 0 to APU IO 1 to 3 and `$064D..064F` |
| the music bank | entry values: silence 0000h; a track's place 1 to 4 is entry 05h to 08h (`opening_theme` and `captivity`, `galaxy_at_peace`, `pages_theme`, `station_theme` 05h; `title_theme` 06h; `escape` 07h; the time-up track 08h); shared tracks 01h (her fanfare), 03h (elevator), 04h (before the statues); sets FF03h (`title`), FF3Fh (`opening_first`), FF42h (`opening_second`), FF36h (`intro_pages`), FF2Dh (`ceres`) |

### The senders' rows

| Row | Source |
| --- | --- |
| title `TitleLoads` | `$8B:9B6C` FF03h, `$8B:9B7F` 0005h, both `$80:8FC1` |
| title `SkipDims` | `$8B:9A94` 0006h, `$80:8FC1` |
| intro `IntroBegins` | `$8B:A598` 0000h, `$8B:A59F` FF3Fh, both `$80:8FC1`; wait `$8B:A5A7` |
| intro `OpeningUnfolds` (first tune) | `$8B:A60B` 0005h, `$80:8FC1` |
| intro `OpeningUnfolds` (second tune) | `$8B:A61A` 0000h, `$8B:A621` FF42h (`$80:8FC1`), `$8B:A628` 0005h Y=14 (`$80:8FF7`); wait `$8B:A639` |
| intro `PageOneIsMadeReady` | `$8B:A70C` 0000h, `$8B:A713` FF36h, `$8B:A71A` 0005h Y=14; wait `$8B:A82B` |
| intro `PressTurnsThePage` | `$8B:B220` 0000h |
| flight `FlightIsMadeReady` | `$8B:BDD2` FF2Dh (`$80:8FC1`), `$8B:BDD9` 0005h Y=14 (`$80:8FF7`); wait `$8B:BDE4` |
| explosion `StationPictureArrives` | `$8B:C2B8` 0000h, `$8B:C2BF` FF2Dh, then 0007h Y=14 (`$8B:C2D9`), or 0008h Y=14 (`$8B:C2CE`) in game state 25h (time up); wait `$8B:C2E4` |
| blackout `DepartureHandoff` | `$82:83F3` 0000h, in game state 21h |
| Ridley `RidleyPlaced` | `$A6:A280` 0000h |
| Ridley `BodyFadesIn` | `$A6:A44D` 0005h |
| Ridley `WarningArt` | `$A6:C0B3` 0007h |
| the rooms (gap) | `$82:E071` (silence and set, when `$07CB` differs from `$07F3`), `$82:E0D5` (track, Y=6), `$82:E09B` (writes `$07F5` unasked), `$82:E118`, `$82:E664` (door waits on `$80:8EF4`) |

## RAM mapping

| Quantity | RAM |
| --- | --- |
| waiting requests | ring of eight: entries `$7E:0619..0627`, delays `$7E:0629..0637`, start index `$063B`, next index `$0639` (both even, mod 10h); the slots from start up to next, oldest first; all eight when next equals start, every slot is non-zero and the timer `$063F` counts |
| requests left behind | the non-zero slots from next up to start, oldest first; all eight when next equals start and the timer is 0 |
| countdown | `$063F` (0 is `NotStarted` while a request waits); the loaded entry `$063D` copies the ring's head |
| current set | `$07F3` (0: none) |
| current track | `$07F5` (0: silence); `$064C` is written and never read |
| effect hold | `$0686` |
| demo | game state `$0998` at 28h or above |

## Harness note

The pass is one main-loop pass: `$82:8948` runs the HDMA object handler `$88:84B9`, which calls
the music service first, then the game state, then `$82:89EF` (the effect step). At an NMI cut
the waiting requests, countdown, current set and track and the effect hold are compared. A pass
that loads a set lasts many frames (the upload); its cuts are lag, borrowed. The room loader
(`$80:A12B`, 20 calls each followed by a wait for NMI) and the message boxes (bank 85) run the
service with no effect step: a caller-supplied input per cut.

Not compared: `$063D` (a copy of the ring's head while a request counts) and `$064C`. The ring's
indices are compared through the waiting list, not as positions.

No record cache was read for this spec. Each vector is constructed and worked by hand from the
sources above; the observer's reference model, kept outside the repository, agrees with all
28, and a do-nothing model with 2.
