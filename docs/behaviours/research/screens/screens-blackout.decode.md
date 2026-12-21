# Ceres elevator blackout, decode and replay evidence

Companion to the [blackout contract](../../screens/screens-blackout.md). Observer and integrator
only.

## Coordinates

Use `chain-any-0011-DF45` with movie coordinate equal to cut plus 13,072. The cached
emulator video counter is one ahead. The numbers in the older escape survey's movie column
use that video convention for this interval.

| Row cut | Movie | What the cut proves |
| --- | --- | --- |
| 163 | 13,235 | Prior ordinary gameplay. Use this as the scoped start, with the existing shaft state, save, Health and display. |
| 164 | 13,236 | Reaches the elevator with 60 full waiting passes left. |
| 223 | 13,295 | Wait has one pass left. |
| 224 | 13,296 | Wait ends, fade state begins, full brightness is still published. |
| 225–238 | 13,297–13,310 | Fourteen published steps, brightness 14 through 1. |
| 239 | 13,311 | First overrun. Work has run once and the brightness mirror is forced blank. Actual display holds level 1. Waiting on vblank. |
| 240 | 13,312 | Second overrun. Sprite-only setup and destination selected, five changed battery payload bytes and old checks. Still inside save. |
| 241 | 13,313 | The requested commit finishes. Save checks now match the payload, timer and shaft flags clear, sound output and pending explosion are present. The display publishes forced blank. |
| 242 | 13,314 | First following scheduled explosion opportunity. |

## Owners and source

| Entry | Original sources and producing owners |
| --- | --- |
| ElevatorStopsSamus | [Bank 89](https://patrickjohnston.org/bank/89/) $89:ACC3..AD17 is late room work under $82:8BA8. A rotating shaft and normal play are prerequisites. With signed whole px in the room, x is strictly above 112 and at most 144, y is at least 75 and strictly below 128, and both y velocity words are zero. Cut 163 has x147 and cut 164 has x144. B8 alone emits the reach from the after-motion position. $90:F125..F14F chooses a standing pose respecting facing, initializes its animation and starts the wait. $90:F109..F116 sets the locked pre and post handlers and cancels pending pose changes. Ordinary timer work already ran on the reach cut. |
| PlatformWait | [Bank 82](https://patrickjohnston.org/bank/82/) $82:8367..8387 runs the wait and $8388..83A6 the fade. Both draw the timer first using $80:9F6C..9FD3, without its normal countdown update, then run $82:8B44..8BB8. The room pass includes locked Samus/shot handling, actors, effects, HUD, shaft work, room shake and elapsed play time. $80:8924..894C supplies the shared fade, zero delay and one brightness step here. $89:AD1A..AD5E rotates the plane and $A6:F850..F91F continues beacon and platform during the wait and fade. |
| DepartureHandoff | $82:83A7..8410, $88:829E..82BF and $80:82C5..82D5 wait for an active vertical interval to end, clear DMA/HDMA work and end the shaft's counter interrupts. Set gameplay mode with only objects on the main display and select the Zebes route both for flow and for capture. P2's $81:8000..8084 writes the payload and its checks. After that call returns, install the pending explosion, clear timer status and shaft-stage flags and issue the four requests. The final requested NMI runs $80:959E..95F4. |
| CutsMakeWork | Three parts decide what a cut does. The frame driver: [bank 82](https://patrickjohnston.org/bank/82/)'s main game loop `$82:893D..897F` begins one frame of work at `$82:8948` and dispatches it on the game state through the table at `$82:8981` (`$82:8963..896B`): the wait, fade and handoff handlers above, or, once the state names it, the explosion's. It ends the frame in [bank 80](https://patrickjohnston.org/bank/80/)'s wait for NMI `$80:8338..834A`, which sets the request `$05B4` to 1 and spins until the NMI clears it, so a cut begins new work only when the previous frame's work finished and its NMI published (record kind R before it). The publication: the NMI `$80:9583` tests the request (`$80:9599..959C`). With it set it publishes the frame, clears the request and counts `$05B5` and `$05B6` (`$80:95E5..95F4`); with it clear the cut is a lag cut that publishes nothing and counts only `$05BA` (`$80:9602..9614`). The handoff's spin: `$82:83A7..8410` spins on the vertical interval, so cuts 239 to 240 continue one frame without new work, and P2's write returns inside cut 241's frame. The game-side `Work::Fresh` with an unpublished pass is a scheduler state the original never reaches; it maps to no work. |
| LockedRoomPass | $82:894F draws one random number per main-loop frame before the game-state dispatch, so each room pass draws once and the spinning cuts 240 and 241 draw none. $82:8BAC (`$82:DB69`) counts game time inside the room pass. $80:9F6C..9FD3 draws the timer before the room pass; $A0:884D at $82:8B98 then draws Samus, so the timer's 17 sprites take the first OAM slots. $80:9B44 at $82:8BA0 draws the HUD on every room pass; in the blackout scope the locked passes are the ones that draw it, as ordinary shaft passes belong to ordinary play. The timer counts only through $80:9F6C's normal countdown on the shaft pass. |
| DepartureHandoff, carried run | The station starts with $05B6, retained Health and capacity ($09C2/$09C4), the Japanese text flag $09E2, and the CGRAM and OAM last published. The model request carries the pass count, subtitle choice and picture. The integration compares energy from Health and capacity from Run Progress or the scoped supplies. The Zebes flight route's destination is the Landing Site. The draw on cut 242 is the main loop's draw for the explosion's first frame; screens-departure owns it. |

The B8 producer owns the geometric edges, including the asymmetric horizontal bounds.
Constructed F4 cases consume its typed event and do not infer a reach from position or
replace the shaft's state machine. The S2/S5 lock holds her centre and starts a matching
standing animation, while the locked room continues to run. This witness stays at (144,75)
and retains 24 energy of 99. The timer finishes the ordinary countdown at 49.14 seconds on
164 and holds that value and its position. Inactivation on 241 clears status only. The 17 timer
sprites at the start of OAM match the imported glyphs and the modeled timer on 79/79 cuts.
The timer is still present in 241's prepared room picture even though its activity has
cleared before the commit. The next scene owns its later removal.

The rotation index and wait at $07E1/$07E3 run once per room pass through 239.
The affine matrix and centre at $78..83 stay carried when the rotating flag clears.
$A6:F851/$F8F1 selects a four-byte tilemap low-lane patch using bit 1 of the incoming
finished count. Its Mode 7 queue at $02D0 has length 9 in $0334 on both overruns.
$A6:F854..F86F selects the six beacon colours from the incoming count and writes
them to the palette shadow. The last room pass on 239 prepares both the platform and
the regular room upload queue. The live VRAM, palette and OAM hold through both
overruns. The queued platform patch publishes four changed low bytes at VRAM words
$060E..0611 on 241. The Mode 7 queue still drains because the interrupt mode mirror
$56 remains 7 even though the main mode mirror is 9. Hold the high bytes and the
unwritten graphics. Keep the normal room batches for the input to the commit.

Use $05B6 for finished work, $09DA..09E1 for elapsed play time, $05E5 for RNG and
$09C2/$09C4 for current and maximum energy. Time and RNG advance through room work
on 239. They hold on continuation at 240 and 241. The two overrun instruction sites
are $80:82CE (waiting) and $81:8066 (inside save). The display mirror at $51 requests
forced blank on 239, but the live INIDISP remains 1 until the requested NMI at 241.
On the plateau the mirror's unused brightness high bits differ from live INIDISP.
Compare forced blank and the low brightness nibble, not those unused mirror bits.
The saved setup mirrors and live per-line IRQ configuration can differ during the
two interrupts. Leave exact raster-phase reconstruction to T1/E3. The settled
publication has Mode 1 and sprites, with forced blank on. Pending OAM and regular
uploads, the full raster history and queued room effects are independent E1/E2/E3 inputs.

## Save and audio joins

The [Bank 81](https://patrickjohnston.org/bank/81/) capture follows destination
selection, before timer retirement or cinematic initialization. Runtime Ceres area
and its current station are the captured location. The stored restart becomes the
Zebes flight. The player still has 24 current energy, capacity 99 and play time
0:00:51.55. Do not substitute the later fully healed or Crateria location. The active
cartridge image and slot carry from the previous save. At revision `e086aa1c7`,
`production::save_files::Input::Write` accepts the live capture and a write stage,
and `FinishWrite` completes the two checks without another capture. The earlier
P2 proof holds the payload before the check copies. Reuse those entries once that
branch is available. Use the independently observed P2 write progress on lag cuts
until T1 can produce it.

$80:8FC1 queues music stop with an 8-interval delay, then $809021/$8090A3/$809125
queue the library 1, 2 and 3 silences, with allowed queue depth 15. Verify the
ordered request intents, and the queue additions at 241 using the previous write
positions. Music's slot value is zero, so the changed delay and write position
establish the request. Prior music and sound state belong to U1. Raw sound port
timing is outside the check. The explosion's own later stop, data and song at
cut 283 belong to the next scene.

At `d45f84b0d`, `played::explosion::State::start` already accepts the completed
blackout with finished count, Health, destination, subtitles, palette and OAM. Its
first blank state is ready at 241, after the interrupted save and the pending room
publication. Hold the palette, OAM, VRAM, affine state and carried battery outside
that scene constructor when the joined scheduler needs them. The existing
`play_time::Clock`, RNG, world-quake and video commit APIs own their parts.
The missing clean scene rule is the one-shot lock, hold/fade and ordered
blank/save/ready report sequence. R2/T1 production owns work dispatch and resumes
it across interrupts. The P2 and timing inputs never determine shaft geometry.

## Reference and witnesses

The independent reference starts at 163. It reconstructs the reach threshold
using the after-motion receipt, countdown decrement using the existing timer
table, room clock and RNG, carried rotation, beacon and platform art using
imported assets, and the complete battery using carried seed profile and maps
with generated play time. It matches 79/79 State cuts versus a held 1/79,
including 79 complete palette and battery comparisons and 79 platform byte
comparisons. The separate full-VRAM step check carries the preceding published
image from 238, projects the final four writes and holds the rest. It covers
239–241 without claiming a full independent E2 room replay. The power-on
integrator still supplies the full preceding room state from production.

The save restore runs from the suspended 240 state with the pending battery
payload and final room write carried. It completes the same cartridge image and
scene reports as continuous advance. Borrowing the overrun and save-completion
boundary is scoped T1 input. The whole-screen display itself, OAM assembly,
ordinary room play, and the rest of the E2 upload sequence remain their
owners' obligations. No cut copies the final blackout record as an input.

Faults dimming at the wait boundary, publishing blank on the first overrun,
dispatching explosion at the payload cut, and rerunning room work on an
interrupt first diverge at cuts 224, 239, 240 and 239 respectively. Ticking the frozen timer first changes the digits and timer picture at 165. Constructed
cases restore all 17 queued timer sprites, retire the timer and publish those same
sprites. Cut 241 completes publication and leaves an explosion pending. Cut 242 is
the first new work opportunity eligible to dispatch it. Faults that clear queued
timer sprites, dispatch before or during publication, or dispatch twice fail the
corresponding constructed witnesses.

## Joined departure

The played run admits the interrupted picture at cut 239, movie 13,311. It
carries room placement, Health, progress, physical video, the queued room
transfers and the cartridge before the payload write. The scroll mirrors
at $B1 through $BF supply the four queued scroll pairs. At the end of the
vertical interval the active indirect HDMA channels reload their first
ROM table entries before the shaft disables them. The reload sets the
table address, indirect address and line counter. The replay compares
every DMA channel on cut 240.

Cut 241 publishes the final room picture and the completed save. The
blackout dispatch on cut 242 opens the station's first work opportunity
with the carried destination, Health, count and picture. The same run
advances the flight and the Landing Site loader. It compares the cartridge
on every cut, including cut 2124, movie 15,196. Cut 2125 requires the live
sprite source beyond the ROM bank.

The preceding room pass on cut 239 prepares the regular upload queue and the
platform patch. A run starting before that pass still needs the locked-room
drawing producer. The after-motion elevator reach on cut 164 remains B8's
input to the separate blackout scope.

## Cuts, room passes and order (#1018)

RAM mapping for the cut-level vectors: wait passes left at $0AA0 (byte; 60 on 164, 24 on 200,
1 on 223), finished passes $05B6, random number $05E5, play time $09DA..09E1 (frames, seconds,
minutes, hours), the escape timer's centiseconds and seconds in BCD at $0945/$0946, the
brightness mirror $51 (bit 7 forced blank, low nibble level), current and maximum energy
$09C2/$09C4, the Japanese text flag $09E2. Cut kinds come from the row's `lean.txt`.

The recorded vectors take their values from chain-any-0011-DF45: R-reach-164 (163 to 164),
R-wait-200 (199 to 200, the OAM slots 0..16 timer and 17..23 body), R-blank-239, R-save-240,
R-finish-241 and R-dispatch-242. R-dispatch-242 leaves `random_draws` and `finished` out: the
record's one draw on 242 and its count of 12,034 are the explosion's first frame, which publishes
on the same cut. `carried.finished` is 12,033, the blackout's count at the dispatch.

The status bar frame count is `$05B5`, apart from the finished passes at `$05B6`: 216 and
11,993 on cut 199, 255 and 12,032 on 238, 0 and 12,033 on 241, where it wraps. Both go up by
one on each published pass. R-wait-200 and R-finish-241 pin it.

`LockedStatusBar` against game's blackout/hud.rs and `blackout.rs`: game passes
`SelectButton::NotPressed`, `CancelButton::NotPressed`, her carried facing, `MovedBy::Elevator`
from the hold on (`moved_by`; the interface-hud spec's `who moves her`), the mini-map running at
her locked centre and not turned on, the stock, reserve, ammunition, capacity and map from the
last ordinary `HudFrame`, and nothing collected, muted or dropped. Its frame count is
`LockedHud::finished`, which game carries from the ordinary HUD. Game passes
`CountdownRuns::MaintainCountdown` and lets the elevator's hold make the pass only show it; the
spec's "only shows" gives the same countdown under `CountdownShown`. The interface-hud spec is
main's, as #1010 landed it (`adad082e6`); the spec's "the room she is in" and "the map she
carries" are its inputs `her room` and `her map`.

Harness note. The vector test adds the fields `random_draws`, `play_frames`,
`save_completions`, `clock`, `sprite_order`, `hud_drawn`, `hud_held`, `hud_energy`,
`hud_frame`, `hud_finished`, `hud_count`, `hud_carried`, `hud_events` and `carried`, the
`before` fields `energy`, `supplies`, `language`, `hud_count`, `ordinary` and `colours`, and
the take `Begin`, which replaces `Room` and
`NewWork`. The landed model's vector test refuses them until the implementer round adds them. Replay
compares, per cut from 164 to 241, $05B6, $05E5, the play time, $0AA0 during the wait, the
mirror's forced blank and low nibble, and the timer digits; it masks the mirror's unused
high bits as above. OAM order is compared on the wait and dimming cuts by slot. The HUD's
tilemap is interface-hud's comparison.

The observer's reference model ($TEMP/collab/screens-blackout-1018-ref/) agrees with all
31 vectors. Over cuts 164 to 241 of the row it agrees on 450 of 450 comparisons (finished
count, random number, play time, wait, light, timer digits), against 146 for a model that
changes nothing. The draw order holds on 74 of 74 wait and dimming cuts; drawing her first
holds on 0.

Encoding left in game (root, 2026-11-28). The order of the uploads inside one publication
(sprites and colours, registers, her standing tiles, the regular room transfers, then the
platform patch) is encoding while every upload lands before the picture it feeds is shown.
The platform patch writes low bytes after the regular transfers, so the two must not write
the same words; if they ever do, the order decides the picture and becomes an arm. The indirect
HDMA restart at the end of the vertical interval ($80:82C5..82D5, cut 240) is encoding while
the lines' picture is the same either way: the shaft disables those channels before they
transfer a scanline. A restart that ever shows, as a line off for a frame, becomes an arm.

For the integrator. A reach reported again during the wait makes game skip the locked status
bar and her standing picture for that pass (`fresh_locked` needs `reached: false`, and `room`
needs `!reached` for the HUD). The original never reports a reach outside ordinary shaft work,
and the spec draws both (B-duplicate). The integration deletes game's variant.

## Saved shape witness

Use the constructed B-save-restore state immediately after save starts and before publication
of the prepared blank picture. Set different pending and published timer sprites and colours.
Include nonzero finished and HUD counts and the Zebes flight route. Encode the scene against
the pre-move owner and retain those bytes as the compatibility fixture. Decode them using the
new owner. Compare the pending and published pictures, both counts, route and phase, then
compare the re-encoded bytes with the fixture and continue to dispatch once. A same-version
round trip still checks restore on every existing vector. The old-shape fixture guards the
relocation against a matching mistake in both the new reader and writer.

## Receiver admission and pass exchange, #1352(a)

`AdmitElevatorWork` takes the B8 report and HUD result from the existing ordinary
reach work. The source for the hold, facing, pose and fade values is the B8 owner
listed in [ElevatorReached](../../boss/boss-ceres-ridley.md#elevatorreached). Cut 163 has
finished count 11,957 and HUD count 180. Cut 164 has 11,958, 181 and the full 60
waiting passes, with the HUD's newly drawn 49.14 seconds at light 15. Cut 165 has
11,959, 182 and 59 waiting passes. Decode the finished count at `$05B6`, HUD count
at `$05B5`, hold at `$0AA0`, shown time at `$0945..0946` and light at `$51`
using the light mask above. The timer's work and the B8 lock are upstream of
admission. There is no additional timer tick, play time, random draw, standing
draw, or locked HUD call on live admission. The recorded reach publishes on the
same cut. The retained earlier publication, pending timer picture and wrapping
counts at an unpublished reach are constructed cases using invented sprites and
palettes. The real room's palette, OAM, transfers, platform, room state and
cartridge follow their existing owners.

`RoomPassExchange` keeps the current `RoomPass` rows of `LockedRoomPass` and
`LockedStatusBar`. In scoped production the real room work is supplied once on a
grant and its actual result completes the pass. The saved state is still the
prepared picture until publication. The prior clone with a no-reach/dummy-picture
advance served solely to discover the request (`blackout.rs::State::begin`).
For the live reach `LiveRoom::reached` in `crates/game/src/production/blackout/live_room.rs` previously created
shaft state and advanced it past the same ordinary work. The receiver adopts the
completed pass and retains the supplied visible state while the publication is
held. The live lock pose work happens in the ordinary path. The scoped reach
continues to expose the existing `StandAndLock` request in its observations.

Harness note. The strict vector fixture adds `Admit`, `Offer` and `Complete`
takes and the associated result and counters. The ordinary offer can be built
before the room returns a timer picture or reach, and duplicate opportunities
while a pass awaits publication produce no second work. The retained dispatch
vectors check the terminal case with no room work. This is a receiving exchange
change, with no new field masks or migrated replay observations.

- Live path: `Run::blackout_turn` in `crates/verify/src/replay/played.rs` calls the
  production `LiveRoom::reached`; repeat `played chain-any-0010-DF8D 0 518` and
  compare the live scene and room video at `chain-any-0011-DF45` cut 164 (whole
  movie cut 13,236) and the first locked pass at cut 165.
- Scoped path: blackout/elevator-through-dispatch borrows the reach at cut 164
  and proves ordinary then locked work, frozen timer, save and terminal receipt.
  blackout/pending-room-publication starts in the suspended final dim pass at
  239 and checks publication and restoration through 242. The adjacent
  explosion/dark-light-and-draws proves the station's own first work. Retain the
  indexed claims, counts and digests from the reviewed baseline.
- For integration proof, plant a dropped/duplicated live admission carry or wrong
  wait initialization and require the played reach witness to detect it at 164 or
  165. Exercise delayed/duplicated publication through receiver vectors and the
  indexed pending-work witness. A first differing comparison and restoration to
  the passing tip are required for each used production mutation.

Live light validation at the base is `LiveRoom::room_light`'s nonzero lit room
brightness check. The earlier live display supplied the same level on the lone
recorded reach. The distinct levels in `B-entry-held` discriminate the two
receiver carries without assigning distinct levels to that original cut. The
base also rejects a live actor hold other than the full 60. Scoped replay's
borrowed reach supplies exactly that same value; it does not need another actor
turn to produce it. The remaining wait's 1..60 range does not turn the initial
hold into a switch.

The played witness uses `LiveRoom::needs_final_room_work` with the borrowed T1
overrun at 239. Its final dim eligibility is the existing `PlatformWait` row
for brightness 1. Keep that eligibility scene-owned if the pass exchange
exposes it. The timing of the overrun remains a replay input.

The recorded live reach is published at 164. A held reach must also be able to
publish on a continuation without obtaining another room grant. Keep that
publication entry distinct from the next locked work. The existing played reach
record does not provide a held-reach cut; the new held and publish vectors
exercise that branch with an invented picture.

Production mutation plan for integration:

| Route | Fault to plant | Expected first distinguishing cut or boundary |
| --- | --- | --- |
| Played live reach | Drop the incoming finished count or replace the completed timer with a default | `chain-any-0011-DF45` 164 (13,236); compare the affected live scene field. |
| blackout/elevator-through-dispatch | Lose or reverse the ordinary `RoomPass` and `StandAndLock` ordering | `chain-any-0011-DF45` 164; compare the ordered requests or work counts. |
| blackout/pending-room-publication | Publish before the final completed cut, or rerun the seeded work after restore | Cuts 240 through 242; compare the first changed pending or published observation. The case seeds after cut 239's work. |

Record observed first row, cut and field, then revert and rerun the passing
cases. Add a comparison before relying on a mutation for an unobserved carry.

## Integration references

- [game/src/production/blackout.rs](../../../../crates/game/src/production/blackout.rs)
  - `CutsMakeWork` (`State::begin`, `State::publish`)
  - `LockedRoomPass` (`State::room`)
- [game/src/production/blackout/hud.rs](../../../../crates/game/src/production/blackout/hud.rs)
  - `LockedStatusBar` (`LockedHud::prepare`)
- [game/src/production/played/hud.rs](../../../../crates/game/src/production/played/hud.rs)
  - `LockedStatusBar` (`super::State::ordinary_hud`)
