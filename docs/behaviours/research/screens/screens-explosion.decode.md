# The station explosion, decode and replay evidence

Companion to the [behaviour spec](../../screens/screens-explosion.md). Observer and integrator only.
See [the shared plane decode](../game/plane.decode.md) for the matrix and scroll comparison.

## Sources

The row is `chain-any-0011-DF45` in the pinned lean cache. Add 13,072 to a row cut to
get its movie frame. The escape route is game state 22h. This round ends with the
handoff to the flight to Zebes and leaves the timer-expiry route
(game state 25h) outside this boundary.

| Behaviour | Original sources and interpretation |
| --- | --- |
| SceneStartsDark | Bank 8B `$8B:C11B..C123` waits nine frames in a loop (X from 8 down to 0) before any setup work, so the nine waits are cuts 242 to 250, each a finished cut with `05B6` advancing and the stage word at `C11B`. Cut 241 carries the request and sets the stage word. Setup then runs with interrupts off through cuts 251 to 282 and completes at 283, the first finished cut after the waits. |
| StationPictureArrives | Bank 82 `$82:83A7..840F` owns the elevator blackout, save, destination and initial stop and silences. The blacked-out cut at 240 precedes its final writes. Cut 241 has the request and completed elevator exit. In bank 8B, `$8B:C11B..C263` waits through nine blank intervals, clears the cinematic storage and installs the drawing. `$8B:819B` establishes transparent affine overflow and the sprite sizes. `$8B:C267..C2AF` clears prior effects, builds the sky and starts the lights. `$8B:C2B8..C2E3` sends the scene's own stop, data and song, separate from the elevator's stop. Bank 80 `$80:8FC1..901F` sets the delays. Enabling NMI in the setup services a waiting interval. The first settled cut at 283 publishes two cinematic ticks and increments the finished-frame count twice. |
| StationAwaitsMusic | Bank 8B `$8B:C2E4..C2F0` uses the music queue status from bank 80 `$80:8EF4..8F0B`. Audio service `$80:8F0C..8F9F` runs before the cinematic sample. The last timer is 1 at cut 347 and zero at 348, when the scene enters reveal. The data transfer interrupts the wait between cuts 305 and 333. |
| StationBrightens | Bank 8B `$8B:C2F1..C344` updates the plane before the fade from bank 80 `$80:894D`. Bank 8B `$8B:8532..85CF` computes the shared matrix and integer scroll after scene updates. |
| SpaceDrifts | Bank 8B `$8B:BF22..BF4B`, `$8B:BF76..BFD9`, `$8B:CC3F`, `$8B:CC4F` and `$8B:CC57`. The vortex uses the stationary branch at `$8B:BFA5`. Its pictures alternate every frame. The large and small asteroid fields are placed at 15 and 1, the vortex at 0. |
| NavigationLightStarts | Bank 8B `$8B:C29E..C2A1` spawns palette effect `$8D:E1B8` during setup, after the palette load at `$8B:C142..C152` and the effect clear at `$8B:C267`, which the scene asks for as a stop of every running effect before the start. The record never reaches a running effect there (`1E8B` is 0 through 282). The scene's content names the light as world-palette-effects' `ColourEffectRef` for `$8D:E1B8`, so the start request needs no mapping in the adapter. The effect runs in the shared colour effect places, so world-palette-effects owns its samples and its timing. The scene only starts it: `1E8B` is 0 through cut 282 and `E1B8` from 283 through 1,004, and nothing in this scene stops it. The flight replaces it at 1,014. Its colours at palette byte offset `$DA..$DD` follow `(age − 1) mod 56` on all 722 settled cuts, so its first frame is the placement frame (age 1): the setup cut's two frames are its first two. |
| StationBursts | Bank 8B `$8B:CE35..CE4A` defines the opening, interval and end of the placement schedule. `$8B:C404..C588` places the groups and chooses their offsets and start delays. `$8B:CCDB..CD38` and `$8B:CE1B..CE34` give the four finite drawing sequences. `$8B:C582..C5A8` drifts all bursts, including those hidden by a delay or blank sample. `$8B:938A..93D8` assigns the first free place, clears fractional position and sets the first timer. `$8B:93EF..943F` runs in descending slot order. Spawner slot 14 is used for the final burst after the last group has been released. |
| StationBreaks | Bank 8B `$8B:C345..C403` tests the old zoom and uses the post-drift scroll for the effect's center. It selects the gunship front and blank lower half and queues the two map transfers. Bank 88 `$88:8AA4..8B7F` creates and runs the window flash, with its imported shape and additive colours. Use a presentation request for this shared effect. Cleanup's gameplay sound path in bank 90 `$90:F4A2..F4CF` exits immediately in the cinematic. No sound request is sent when the large flash starts or ends. |
| ShipDeparts | Bank 8B `$8B:C5CA..C60F` turns and shifts even on the cut that enters the hold. The plane has zero zoom for one cut before the hold starts. |
| SpaceHolds | Bank 8B `$8B:C610..C626` arms the fade after 192 finished frames. |
| SceneBlacksOut | Bank 8B `$8B:C627..C64D` calls bank 80 `$80:8924` and publishes the Zebes setup at blank. The common runner `$8B:A35B..A38E` still updates and draws the sky and advances palette effects on that cut. Flight setup starts on the next scheduled frame. |
| SceneDrawOrder | Whether a cut publishes a picture: the scene's sprite pass runs only on a finished cut from the setup cut at 283 through the handoff at 1,004. The dark wait at `C11B` and the interrupt-off setup run no sprite pass, nor does a borrowed audio-transfer lag cut. Bank 8B `$8B:9746..9798` draws the cinematic sprite slots from 15 down to 0, skipping empty pictures: slot 15 large asteroids, bursts in slots 14 through 2, slot 1 small asteroids, slot 0 the purple background. Bank 81 `$81:879F` adds a drawing whose origin row is 0 through 255. It parks a piece whose row falls outside −32 through 223 at X `180h`, Y `E0h`. The parked piece keeps its OAM entry. The routine stops at entry if the OAM stack is full, and stops after the entry that fills it: `Capped`. `$81:8853` handles an origin row outside 0 through 255 by its low byte, and `$8B:9771..978C` skips a drawing whose origin row is outside −128 through 382. The shipped scene reaches neither. The spec refuses a step whose picture draws an origin row outside 0 through 255 (C-origin-refused), so neither path runs. The parking coordinates are encoding; hidden and still counted is the behaviour. |

## Content and effects

The player ROM supplies bank 95 `$A82F` for the shared affine graphics, bank 96 `$FE69` for
the gunship and station maps, bank 96 `$D10A` for space sprite tiles, and bank 9A `$D200` for
the common sprite tiles installed over them. Bank 8B `$C154..C21E` defines the graphics
destinations. After decompression the input map is split at `$7F:4000` for the gunship
front, `$4300` for its back, `$4600` for the station and `$4C00` for blank. The working
map has the station in the first 1,536 entries, empty space outside it and transparent
overflow. The flash replaces two 768-entry regions. The shared graphics, back map and
current colours carry across to the next scene. Sprite picture references are in bank 8B
`$CC3F..CC5F`, `$CCDB..CD38` and `$CE1B..CE34`, with their drawing data in bank 8C as selected
by bank 8B `$9746..9798`. Use typed picture lists with positive
sample holds. Draws have palettes 4 for the sky and 5 for bursts.

The initial palette is at `$8C:E5E9..E7E8`. Decode the repeating navigation effect from bank
8D `$E1B8` via `$C906` to `$C892`, starting at palette byte offset `$DA`, as world-palette-effects'
imported effect. The scene's content holds only a reference to it. Sprite drawings in bank 8C
give each piece's signed 9-bit column offset in the entry's first word and its signed row
offset in the third byte. Bank 81 adds the origin column and the column offset in 16 bits
and keeps 9 bits, so a column wraps at 512.
Bank 88 `$8B14..8B4D` shows the flash's four presentation phases. It uses the flash's
pre-scaled boundaries at `$9F06` and `$9246`, with the growing window and colour stages
driven by the respective bank 88 pre-instructions. The owner starts at the recorded
station center. At 733 the two effect slots are active and colour math mirrors are set.
At 735 the main screen also has BG2 enabled. Both effect slots are gone by 828. The
layer configuration remains through the handoff at 1,004, with the display blanked.
Derive the window lines, palette and compositing through the shared effect implementation.

## Mapping and replay

The engine's scene adapter (`production::played::explosion`) loses its own choice of which
cuts publish a picture: it encodes the draws, and hands over the affine plane, only on a cut
whose Picture is its draws. A `none` cut holds the sprite table and the plane. The adapter also
loses its mapping from the scene's light to the colour effect: the start request carries the
content's `ColourEffectRef` as it stands.

| Evidence | Fields and comparison |
| --- | --- |
| Flow and setup | The dark wait has no RAM word. It is counted from cut 241: 9 at the start of 242, 0 after 250. `0998` is game flow. `1F51` progresses through `C11B` pending, `C2E4` music wait, `C2F1` reveal, `C345` station, `C5CA` departure, `C610` hold, `C627` fade and `C699` Zebes pending. `7E:D914` carries the landing destination. |
| Cadence | `05B6` identifies advanced finished frames after setup. `1A51` gives scene age, with value 2 at cut 283. Cuts 241–250 are blank setup waits with advancing `05B6`. Cuts 251–282 are partial setup, with the first settled snapshot at 283. Cuts 306–332 are borrowed audio-transfer lag, with the scene age fixed. |
| Light and pose | `0051` bit 7 is forced blank and its low nibble is brightness. `0725` gives a live fade wait. `198D`, `198F`, `1993.1991`, `1997.1995` are angle, zoom and scroll in whole and fractional parts. `0078..007E` are the four matrix entries, 00B1/00B3 integer scroll, 0080/0082 pivot. `1A49` is hold only in Holding. During station bursts the same location belongs to the middle-group clock. |
| Sprites | `1A5D` plus twice the index gives the picture, zero for hidden. Position uses `1A7D.1ADD` and `1A9D.1AFD` with the same offset. `1B1D` and `1B5D` identify the current sequence and its sample time. Read 14 through 2 in descending draw order and retain abstract group and launch occurrence. Before age 273, slot 14 schedules bursts. Omit it from the draws. Slots 15, 1 and 0 are large asteroids, small asteroids and vortex. |
| Lights and draws | Palette bytes `$DA..$DD` of the record's CGRAM give the two light colours. The record's OAM image (low table `0370..056F`, high `0570..058F`) gives the encoded draws. Draws in order are the slots with a nonzero `1A5D`, from 15 down to 0, at whole-pixel `1A7D`, `1A9D`. |
| Picture | The OAM low table (`0370..056F`) is unchanged on all 68 cuts the spec publishes no picture (9 dark waits 242 to 250, 32 setup stalls 251 to 282, 27 audio stalls 306 to 332) and changes on all 695 cuts it publishes its draws (283 through 1,004 finished). At 242 the high table's bytes `0574..0575` clear, outside the scene's sprite pass (the low table keeps the elevator's last entries): under forced blank, mask the high table on the dark cuts. Its writer is T1's frame start: the main loop clears the high table at `$82:8953` (`$80:8B1A`) before the game state runs, `$8B:C11B..C123` waits the nine dark frames inside that one pass, and finalise (`$82:8972`, `$80:896E`) runs only after the pass returns at 283. |
| Music | `0619..0628` and `0629..0638` contain queued requests and delay timers. 0639/063B give queue write/read positions. Busy is any live queue timer at the post-service sample. At cut 283 the three appended requests are music stop (0), Ceres music data (FF2D), and the Zebes flight track (7), with delays 8, 8 and 14. The remaining stop is the elevator's. 07F3/07F5 give the delivered data and track identities. |
| Flash and drawing | 0CE2/0CE4 are the flash center. `18B4..` show its active effect channels. `0069` gives the main layers, and 006F/0072 give the two colour math mirrors. `1E7D..1E8B` identifies the current world-palette-effects effect. Check the station and gunship map and flash setup through E2 and the window effect service respectively. |

Compare the stage and dark wait on cuts 242 to 282, the light request at 283 against
`1E8B`, the cut's published picture (draws or none) on every cut 242 to 1,004 against the
OAM low table's change, and the draw list's order and whole-pixel places on every settled cut
283 to 1,004.
The light's colours are world-palette-effects' to compare, and the light half of
check_records.py moves to its witness. These vectors lost their `lights` field with the
light's move: R-setup, C-setup, R-first-picture, R-backdrop-turn (once R-lights-turn),
C-complete-holds, C-draws, R-dark-first, R-dark-last, C-dark-waits, C-dark-stall and
C-setup-waits. R-lights-wrap, C-lights-short and C-lights-wrap went with it. R-setup and
C-setup now expect the start request. The setup cut at 283 takes two
frames, and `05B6` gains 2. That
count is T1's (#1049): until T1 models it, the integrator takes it from the record as an
observed input of the scoped case, with its timing unproved. At 283 the engine encodes two
sprite passes under forced blank. The first pass's leftover entries are hidden by Y, so
only the second pass shows. That difference is encoding: compare the visible entries only.

Start the indexed `cache-cut` case at cut 241 with already-completed blackout, save,
initial stop and silences. Use cut 240 for the incoming transition witness in integration.
Mask partial setup writes at cuts 251–282, including page transfers, stage internals and
PPU mirrors, whose writers are T1, E2, E4 and world-palette-effects.
Compare carry and blanking throughout.
At 283 compare the complete stage, installed drawing references, palette replacement,
and ordered music intents. During audio stall cuts 306–332 hold F4 state and compare its
plane and sprite draws normally. The transfer and the receiver's progress belong to U1
and T1. Sample the music busy reply as seen by F4 separately from the produced requests.

Through 1,004 compare stage, brightness, active fade/hold, plane origin, pose, matrix,
integer scroll, sky position and pictures, and every live burst's place, position and
current picture. At 733 compare source and destination of the map swaps, the flash request, style and screen center. Confirm complete event presence at every cut,
including the absence of repeated requests while E3 still has active channels. At 1,004 compare the published Zebes setup event and the retained
music, palette, health and destination. At 1,005 the incoming flight starts replacing
the drawing and clearing explosion pictures. Scope full encoded OAM to E1, raw
VRAM transfers and their lag to E2 and T1, palette and scanline-window bytes to their
presentation services. The observer reference checks the scene side of those outputs
and the E4 mirrors. The reference burst model steps drawings by group and
occurrence and matches their position, signed age, sample and presented order. The production witness compares the complete palette, the visible OAM entries and
settled transfer bytes. The flash window and composed pixels require the line-window owner.

| Cut | Vector |
| --- | --- |
| 242 / 250 / 283 | R-dark-first / R-dark-last / R-setup |
| 286 / 306 | R-backdrop-turn / R-audio-stall |
| 284 / 348 | R-music-waits / R-music-ready |
| 349 / 350 / 378 | R-reveal-wait / R-first-light / R-full-light |
| 285 | R-sky |
| 437 / 452 / 518 / 530 / 581 / 582 / 763 | R-first-group / R-first-picture / R-middle-start / R-middle-next / R-last-group / R-drift / R-burst-end |
| 379 / 732 / 733 | R-station-drifts / R-zoom-limit / R-flash |
| 734 / 781 / 782 | R-turn-wrap / R-zero-zoom / R-hold-start |
| 783 / 974 / 975 / 976 / 1,004 | R-hold-ticks / R-fade-start / R-fade-wait / R-fade-step / R-handoff |

The local reference in $TEMP/collab/explosion-evidence matches 24 recorded and
10 constructed vectors, including an adjusted two-frame hold. Using the reference hold
instead makes that vector fail. The reference matches 722 of 722 settled cuts
(695 advancing, 27 borrowed) on the scene fields, pose, shared matrix and scroll, sky,
burst draws and the flash center and outgoing flow edges. Holding the first settled
picture matches 1 of 722 using the same projection. The preceding 42 cuts hold forced
blank and explosion flow. Independent witnesses compare the navigation light and flash activity
on all 722 settled cuts and the retained palette at Zebes setup. Both map regions change
at 733. The setup changes the affine map, affine graphics and sprite graphics. The queued
requests and their delays match at 283.

The #1091 reference in $TEMP/collab/screens-explosion-1091-obs-model (check_vectors.py,
check_records.py) adds the published picture and the light's `ColourEffectRef`. It matches
29 recorded and 23 constructed vectors, and 763 of 763 cuts with the picture checked against
the OAM low table (68 none, 695 draws). A model that publishes the draws on every cut fails
C-setup-waits. The #1015 reference in $TEMP/collab/screens-explosion-1015 (check_vectors.py,
check_records.py) matches 29 recorded and 23 constructed vectors. Over cuts 242 to 1,004
(704 finished, 59 stalled) it matches 763 of 763 on the stage and dark wait, the light
request, and the ordered draws on every settled cut. A light started at age 1 and keyed to
the picture age gives the recorded colours on all of them. Holding the first settled light
and draws matches 1 of 722. No settled cut parks a piece. The most entries any
settled cut shows is 90 of 128, so the cap is never reached.

## Shared position check

The fixed-position reference checks both asteroid x coordinates with fractions on the
721 settled transitions after placement (cuts 284 through 1,004). It compares their
whole y to the previous cut. On borrowed lag cuts both positions hold. R-sky and
C-sky-wrap pin fractional motion and the 512 px wrap. R-drift pins fractional drift on
both axes of every live burst in that vector, including blank samples. Keep the
vector file byte-identical. The explosion receipt compares fractional burst anchors,
asteroid positions and their drawn whole pixels with the existing baseline.

The [explosion replay comparison](../../../../crates/verify/src/replay/explosion.rs) checks
`SceneStartsDark` with `DARK_FRAMES`.

## Incoming station receiver, #1352(b)

The admission and producer cases are the `entry_vector` records in
[the station vectors](../../../../scenarios/vectors/screens-explosion.toml).

The original's live boundary is `chain-any-0011-DF45` cuts 241 to 242, movie 13,313 to 13,314.
The shaft's blank publication and completed save are already present at 241. Finished count
`$05B6` moves from 12,033 to 12,034. Forced blank on `$51`, Station pending at
`$1F51 = C11B`, Landing Site destination `$D914 = 22`, capacity 99 at `$09C4`,
and English-only choice at `$09E2` hold. The current Health comparator reads
whole energy at `$09C2`, fractional energy at `$0A4C`, pending fractional and
whole loss at `$0A4E` and `$0A50`, warning at `$0A6A`, and protection at `$18A8`.
All eight colour effect IDs at `$1E7D..1E8C` are zero on both cuts. The original's
capacity at this point is eight places. The production receiver takes the configured
capacity, so the constructed vector uses three places.

The palette and the entire low sprite table are unchanged across the first completed
dark cut. Two high-table bytes clear under the scheduler's frame-start mask described
under Picture above. The receiver takes the prior full sprite carry; the encoded
frame-start change belongs to the scheduler and is not new Station drawing. No new mask
or comparison policy is proposed. The all-free entry leaves the existing setup stop
and navigation light start in order. The cache has no active effect at 241 to 242 and
cannot alone discriminate that setup stop. Existing constructed and replay witnesses
cover the setup request.

At `ea5c8e7c03` and `f5939d85bc`, the live blackout's `Shaft::dispatch` in
`crates/game/src/production/escape_departure.rs` wraps the real hand-on under the
flow scheduler. The adapter then validates Landing Site, constructs the free
effect places and uses `zebes::SceneSeed` to build `explosion::State`. These are
the decisions at the receiving seam. Use the actual palette, encoded sprites and
opaque Health in production. The current room, landing state, progress, platform
video, RNG, battery and flow continuation are independent platform carries.
No selected-save route or timer-expiry admission is added. The outgoing
`BeginZebesFlight` contract retains its existing timing. The producer
projection that flow reads is specified below.

Production proof. Retain the existing indexed observation digests and counts for
the explosion/dark-light-and-draws case (763 cuts, 1,526 fields, 2,289 outputs and 763 restores)
and the departure/dispatch-to-load case (1,882 cuts, 5,646 fields and 1,882 restores).
Those cases seed the carried owners from the record at 241. Only the joined
`played chain-any-0011-DF45 239 2124` runs the real blackout receipt into Station
at 242. Also repeat `played any-power-on` through the same boundary. Compare the
result against its reviewed scope and Unsupported boundary. Exercise a planted
default Health or dropped incoming finished count in the actual receiving route.
`StationWitness::check_outputs` compares framed Health and the finished count
in the station context on 242. The dark cut's existing station comparison does
not compare CGRAM or full sprites, so such a fault needs a new narrow independent
observation before claiming production detection at entry. Report the first row,
cut and field, revert the fault, and rerun the passing joined witness.

## Station producer observation

At `9a11c68944`, the departure adapter used `station_observation`
and `hands_on`. It mapped the concrete Station phase and dark count
to the scheduling report and built the flight entry from the live Station carries.
The station's report replaces that phase projection. The flow scheduler continues
to use its scheduled cut for both work and display. The receiving flight still
takes the next cut and its existing route check.

| Before cut | Next cut | Producer observation and independent trace |
| --- | --- | --- |
| 249 | 250 | `Dark`, one remaining; requested interval increments the count to 12,042. |
| 250 | 251 | `Setup`, zero remaining; the first overrun leaves the count at 12,042. |
| 282 | 283 | `Setup` even though the settled cut finishes two frames and enters music wait at 12,044. |
| 1003 | 1004 | `Running` during dimming; the station publishes its last picture and reports completion. |
| 1004 | 1005 | `HandOnPending` from completed Station, finished 12,738; flight starts in an overrun. |

The cached phase words are `C11B` through 282, `C2E4` on 283, `C627` on 1003
and `C699` on 1004 and 1005. The frame counts, image publication and masks are
the existing [departure](screens-departure.decode.md) and station evidence.
The constructed terminal snapshot distinguishes a carried palette, sprites, and an
active colour effect in its places from defaults. It verifies restore and a repeated
read before flow consumes the report. The station's next-cut projection does
not add work, clock advances, effect starts or a new sprite publication.

For integration, add a narrow comparison of the offered opening selection on the
played route starting at 239. Use the independent
[StationDisplay](../../screens/screens-departure.md#stationdisplay) rule and the cached display
shadow trace: expect `Keep` on 250 during the last dark work and
`Select(ShipWithSprites)` on 251 before stalled setup. Compare the actual opening
selection used by production for the cut. The existing pending Station witness does
not compare opening selection or display registers. Plant the wrong `Dark` observation
when the wait reaches zero. The new comparison should first detect it at 251.

For the joined terminal fault, discard the carried finished count. The flight
projection compares that count on held cut 1005. It skips the palette on that cut.
Record the first differing row, cut and field for each fault, then revert and rerun
the passing route.
