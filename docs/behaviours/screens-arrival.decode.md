# Her arrival at Ceres: decode and harness

Companion to the [arrival's behaviour spec](screens-arrival.md). Keep this note outside
confined exports.

## How it was made

Behaviour first, from CI's lean record cache ($TEMP/collab/ci-cache/rows): `any-ceres-arrival`
cuts 0-222 and `chain-any-0001-DF45` to `chain-any-0005-E06B`, read per frame by a scratch
reader of the lean tier ($TEMP/collab/ceres-739/lean.py, local only): the game state, the
room, the brightness mirror, the screen fade's delay and counter, her handlers, pose and
position, the enemy and projectile slots, the palette buffers, the music queue, the random
number and the count of finished frames. The bank logs (82, 80, 90, 91) were then read to pin
the fade's arithmetic and the arrival's writes.

The reference model, $TEMP/collab/intro-756/scratch/model.py (local only), steps the spec's
rules from record N−1 to N, with the setup done when game state turns from `1Fh` to 7 between
them and her x the start's, and compares the stage (game state `1Fh` Preparing, 7 FadingIn, 8 to
`0Bh` Playing), the brightness (`0051`: bit 7 Blanked, the low nibble the level) and the fade's
count (`0725`, not compared in Preparing, below):
- `model.py vectors`: 16 of 16 agree.
- `any-ceres-arrival` cuts 1-222: 222 of 222 agree; a do-nothing model (keep the last record)
  agrees on 191 (the setup's unchanging frames).
- The fade in alone, cuts 193-222: 30 of 30; do-nothing 0 of 30.
- On through `chain-any-0001-DF45` to `chain-any-0005-E06B` (1,846 cuts, door passages
  included): 1,846 of 1,846; do-nothing 1,815.
- The arrival's colours, cut 191 to 192: the goal buffer unchanged; the 239 colours outside
  192-207 and 223 take their goal (239 of 239); colour 223 is 0; a do-nothing model (screen kept)
  agrees on 77 of 256.

The #1006 amendment (`ANewGameBegins`, `TheStatusBarGoesUp`) was made the same way, from
`any-fly-to-ceres` cut 802 and `any-ceres-arrival` cuts 0-222. The scratch reader and the
reference model are $TEMP/collab/screens-arrival-1006/lean.py and model.py (local only).
The reader adds the HUD buffer `7EC608` (0C0h bytes), the working Samus palette `7EC180`, the
stack page `1E00..1FFF` and Samus's previous position `0B10`/`0B14`. The model results:
- `model.py vectors`: 30 of 30 agree.
- The handoff, `any-fly-to-ceres`:802 → `any-ceres-arrival`:0: the stage, the brightness (80h)
  and the count (0) agree, the goal is carried (all 0 at 802 and at 0) and the HUD buffer is blank.
- `any-ceres-arrival` cuts 1-222, comparing the stage, the brightness, the status bar up or not
  (the HUD buffer non-zero), and the count from the status bar's frame on (184): 222 of 222
  agree; a do-nothing model agrees on 190.
- The status bar's frame, cut 183 → 184: the goal outside 192-207 kept (240 of 240), and 192-207
  equal to the working Samus palette (the start's own, harness case H3).
- Mutant: a pause of 19 frames puts the status bar up at cut 183, and the model then agrees on
  221 of 222 cuts and 29 of 30 vectors.

The #1091 amendment (her facing in `ANewGameBegins`) extends that model to
$TEMP/collab/screens-arrival-1091-obs-model/model.py (local only), which reads her pose
`0A1C` and pose direction `0A1E` as well:
- `model.py vectors`: 30 of 30 agree.
- Her facing as she is made, at cut 3 (the first cut with the start's place): the model's
  `Screen` matches the record's; a do-nothing model (cut 2, the intro's last pose) says `Left`.
- `any-ceres-arrival` cuts 1-222: 222 of 222 agree, as before; a do-nothing model agrees on 190.
- Mutant: a new game handing on `Left` agrees on 26 of 30 vectors and disagrees at cut 3.
- C-bar-up-and-ready now carries colours (the status bar going up on the frame she arrives, which
  no record shows: the start is ready 8 frames after the bar). Mutant: a status bar report on
  that frame without her block's goal agrees on 29 of 30 vectors, failing C-bar-up-and-ready.

## Sources

| Entry | Sources |
| --- | --- |
| ANewGameBegins | game state `1Eh` → `1Fh` between `any-fly-to-ceres`:802 and `any-ceres-arrival`:0; `$82:8000` BRANCH_CERES `$82:8041`..`$82:804A` (area 6, load station `078B` = 0); `$82:8057` `$91:E00D` (initialise Samus, the same routine the intro's creation calls); `$82:805B` `$80:C437` (load from load station: her place `0AF6`/`0AFA` = 80h/48h and previous place `0B10`/`0B14` the same, the layer 1 position `0911`/`0915`, written at cut 3 under forced blank); the goal buffer `7EC200` is all 0 from the flight's end to cut 85 |
| TheStatusBarGoesUp | `$80:A07B` (start gameplay): `$80:A117` `JSR $A12B`, the last "handle music queue for 20 frames", its return `A119` on the stack at cuts 164-183; returning to `$82:8063` `$80:9A79` (initialise HUD, cut 184), then `$82:806B`..`$82:8082` (target Samus palette `7EC380` = working Samus palette `7EC180`, 20h bytes) and `$82:8083`..`$82:8089` (fade delay `0723` = 1, counter `0725` = 1), all at cut 184 |
| StartsInTheDark | game state `1Fh`, `$82:8000` (set up new game): one call from the main loop that spans cuts 1-192, with its own waits for NMI (`$80:8338`) and NMI off 2-85 and 154-163; forced blank throughout (`0051` = 80h) |
| ArrivesAtTheTop | `$82:8106`..`$82:813B`: game state = 7; palettes = target palettes (`7EC200` → `7EC000`, 200h bytes); `7EC1BE` (sprite palette 5 colour Fh, index 223) = 0; Samus command 8 (`$90:F084` → `$90:F1E9`): handlers `$E8CD`/`$E8DC` (locked), pose 0 (facing forward, power suit), `$91:DEBA` (load suit palette by equipped suit, 20h bytes to `7EC180`), `0AFA` = 0, spawn `$86:A387` and `$86:A395`, `05F7` = 0 (mini-map on), `$82:E118` with A = 20h (the room's music: §5's, U1) |
| the count `d` at the arrival | `$82:8083`..`$82:8089`: screen fade delay `0723` = 1 and counter `0725` = 1, written inside the setup (cut 184), before the arrival |
| PictureBrightens | `$82:8B20` (game state 7: main gameplay `$82:8B44`, then `$80:894D`); `$80:894D`: counter − 1 unless negative; else counter = delay and `(0051 + 1) & 0Fh`, stored unless 0 (so level 15 stays, blank included; a store clears bit 7) |
| PlayBegins | `$82:8B2A`..`$82:8B3A`: `0051` = 0Fh (byte compare: blank clear and level 15) → delay 0, counter 0, game state 8 |

The fade tests the sign of the 16-bit result after subtracting one. Raw count 0 starts a
brightness step. Raw count 32,768 yields 32,767 and holds the picture. Raw counts 32,769
through 65,535 give negative results and take the immediate-step path. The model's count
and adjustable rhythm use the inclusive range stated in `PictureBrightens`. The music
queue's twenty waits give the pause its upper endpoint. Cuts 164, 183 and 184 show the
start, last pause and status bar report respectively.

## RAM mapping

| Spec | RAM | Notes |
| --- | --- | --- |
| the stage | `0998`: `1Fh` Preparing, 7 FadingIn, 8 and the door passage's 9 to `0Bh` Playing | the arrival's own; play's states are other domains' |
| the brightness | `0051` (INIDISP mirror): bit 7 Blanked, bits 0-3 the level | 80h through the setup and 192-193, then 01h at 194 rising by one every 2 cuts to 0Fh at 222 |
| the fade's count | `0725` | 0 from the flight's end, 1 from 184 (the status bar's frame), alternating 0 and 1 from 193, 0 from 222 |
| the status bar's wait | no RAM of its own: `NotBegun` while the stack holds no `A119`, `Pausing(n)` on the `n`th cut that holds it, `Up` once the HUD buffer `7EC608` is written | `NotBegun` cuts 0-163, `Pausing` 164-183, `Up` from 184; the loop counter of `$80:A12B` is a register, not RAM |
| the start's place, view and station | `0AF6`/`0AFA`, `0B10`/`0B14`, `0911`/`0915`, `078B` | (80h, 48h), (80h, 48h), (0, 0) and 0, written at cut 3 |
| the start's own goal colours for her block | the working Samus palette `7EC180..7EC19F` at cut 184 | 5 of the 16 differ from her suit's (H3) |
| the rhythm `d` | `0723` | 1 from cut 184 to 221, 0 from 222; a rule in the spec, not State |
| her place at the arrival | `0AF6`, `0AFA` | x 80h from the load station (written at cut 3 with y 48h); y 0 at 192 |
| the screen's colours | `7EC000..7EC1FF`; goal `7EC200..7EC3FF` | world-doors' palette, as the played runner compares them |
| the room's music (spec §5, U1's) | music queue `0619`/`0629`: at 192, entries 1 and 2 hold a music stop (track 0) with timer 20h, then the room's track 6 with timer 8; the music timer is 32 at 193 | `$82:E118` queues the stop with A's delay (`$80:8FF7`), then the track (`$80:8FC1`, the queue's own wait). A = 20h is a leftover register value (the index of the second projectile spawned), not a chosen wait. The played runner compares no music request (it borrows the queue only as the music's reply, `MusicReply`), so the request stays U1's and outside this spec |

## Harness (for the integrator)

**The #1006 amendment.**
- **The new game begins** where game's flight hands on (the flight's `Done` to the arrival, a
  screens-flight rule). The arrival's `ANewGameBegins` report replaces game's own start State. Her
  place, her prior centre (`0B10`/`0B14`, equal to her place at cut 3), the view, her remembered
  place and the station come from the report. The flight hands on the brightness alone; the goal is
  world-doors' palette as it stands, carried unchanged (gap G2; all 0 in every record: the evidence
  for N1, with C-begins-goal pinning that a non-black goal is carried). The report carries her
  place, her prior centre and her facing: the integrator hands them to samus-movement's
  `NewlyCreated` (#1060), which makes her movement State, and the arrival crate takes no dependency
  on it. Her look is samus-appearance's initialization (`AppearanceState::INITIAL`, its §1.6). Her
  figure stays game's (`fresh` wraps the pose `NewlyCreated` makes in `Sprite::Plain`, gap G1)
  until samus-appearance takes it (#1064, or its next round).
- **Her facing** (#1091). The original's initialisation (`$91:E00D`) writes pose 0 (facing
  forward, power suit) and pose direction 0: `0A1C`/`0A1E`/`0A20` read 000Ah/0104h/000Ah at
  `any-ceres-arrival` cut 2 (the intro's last pose) and 0/0/0 at cut 3, with her place 80h/48h.
  That is `Facing::Screen` in the report, the creation samus-movement's N-ceres records at cut 3.
  Game chose it until now (`fresh_at` passing `Facing::Screen`). Her energy,
  ammunition and items belong to the new file (P2); carrying them from the intro is a stand-in
  until P2 lands. Under the forced blank the original writes her place and the view at cut
  3, not at cut 0; no field of that span is compared (item 2 below), so the report's frame doesn't
  show.
- **Other domains' State at the new game.** Game's own start also sets the doors in play with no
  doorway and no actors awaited (world-doors), and the station with nothing cleared, no pad or
  cover, the shaft not yet closing her escape, no Ridley and no warning
  (boss-ceres-ridley). Each is that domain's; neither spec has a new-game entry yet (findings for
  their next rounds).
- **The preparation's random draw** stays with shared-random (#1025).
- **Encoding under the forced blank** (root ruling, 2026-11-28). The screen's colours before
  the arrival, the HUD's cells before the status bar goes up, and the per-stage uploads of the
  preparation (the standard BG3 and sprite tiles, the beam tiles, the enemy tiles, the shaft's
  overlay) are never seen. The screen is blanked (`0051` = 80h) from the flight's end to cut
  193, so they are game's encoding. When the blank ends is `PictureBrightens`'s first step.
- **The HUD's video mode.** Every gameplay frame uses one mode, the HUD in small tiles above the
  room (BG mode 1 with BG3's priority bit). The spec has no entry for it, and game's encoder
  holds the register value.
- **The pause begins** is a borrowed input like the start ready. Game's harness reads it as the
  first finished cut whose stack holds the caller `A119` of the music pause before the HUD goes up.
  Step the status bar's wait on finished frames only (the spec's Notation).
- **The status bar goes up**: feed interface-hud's `NewFileStatusBar` and `NewFileMiniMap` on
  that frame, with the frame count as it stands (`05B8` = 1FD5h at 184). Put the start's own
  sixteen colours into the goal's 192-207 on the same frame, not as the room's loading builds
  the goal.
- **The mini-map.** `05F7` is 0 (on) in every cut of the row. The status bar goes up with it on,
  so the arrival's mini-map write changes nothing.

The row is `any-ceres-arrival` (seed `any-opening:6`, movie frame 8,315, 223 cuts). The played
runner refuses it at cut 0 today. What it needs, as one admission of this row:

1. **Admission from the start, not from ordinary play.** The seed is the intro's last record
   (game state `1Fh`, room 0000, her place and handlers the intro's, an unset actor roster, which
   `seed_doors`/`movement::roster_slots` read as a DataFailure). Build State from the start
   instead: the arrival's stage Preparing with the seed's brightness (blanked, level 0) and count;
   the start's room (`DF45`, the shaft) loaded by `room_loading` as a passage loads a room, with
   its two Ceres doors (slots 0 and 1, parameters 2 and 1, `RoomStart`) and the shaft's overlay;
   a fresh Samus (standing at rest, pose facing forward, no speed: every field `$91:E00D`
   clears); a fresh HUD; the new file's progress (energy 99, no items or ammunition, play time 0,
   stage Calm), which the seed already holds.
2. **Cuts 1-191 (the setup): a borrowed span that counts as played.** "The start ready" is a
   declared borrowed input, owned by R2/C1's loading with T1's lag; the setup's fixed waits
   (the seven passes of enemy setup with a wait for NMI each, cuts 185-191) are part of that
   length. The input is read from the record's game state (`0998` turning `1Fh` to 7 between
   N−1 and N, so cut 192), the same field the stage maps to: the stage's change earns no
   evidence there; the evidence at 192 is her place, the pad and cover, the colours and the HUD.
   Compare at every cut of the span: the stage, the brightness, and the random number from
   cut 2 (one draw at cut 1 → 2, the main loop's draw for the frame of work that runs the
   setup, 588Eh from AB19h; then none until 193). The other owners' fields are the setup's own
   working values, with nothing in the loop that produces them yet: her place (`0AF6`/`0AFA`
   written at 3), the colours (the setup's working palette), the HUD (its buffer written at 184),
   the enemy and projectile slots (doors placed at 191), the fade's count (written at 184). The
   finished-frames count rises on the setup's own NMI waits (cuts 1, 86-105, 107-122, 150-153,
   164-189, 191): borrowed, as the lag is.
3. **Cut 192 (the arrival).** Compare from here every field the runner compares in play: her
   place `(0080, 0000)` and pose; the doors; the pad and cover as `PadPlaced` leaves them; the
   colours (screen = goal but 192-207 her suit's and 223 black; the goal 0-191 and 208-255 as
   the room's loading leaves them, 192-207 the start's goal colours for her block, harness case
   H3); the HUD; the random number as cut 2 left it (no draw on the arrival's frame); the fade's
   count, compared from this cut on (1 at 192, alternately 0 and 1 from 193, 0 from 222; the
   rhythm `0723` is a rule and stays uncompared).
4. **Cuts 193-222 (the fade in).** Each a frame of play (her frame held, the doors, the pad and
   cover, the beacon and platform, the HUD, one random draw, play time), then `PictureBrightens` and
   `PlayBegins`. Admit game state 7 beside 8. Add two observations, the screen's brightness
   (blanked or shown, and the level), compared at every cut of the row, and the fade's count,
   compared from 192; it stays 0Fh through
   rooms 1 to 5 (the model above). No cut in 193-222 is a lag cut.
5. **The join.** From cut 222 the run goes on into `chain-any-0001-DF45` cut 0 (finished frames
   7,840 then 7,841; movie frames 8,537 then 8,538). `Chain::following` follows seeds of one
   capture only (`any-opening:6` has `:7` next, after the flight to Zebes), so the link to
   `any-boundary:1` must be made by the seeds' movie frames: 8,315 + 223 = 8,538.

**Harness cases** with the game's content (importer): H1, her suit's colours at cut 192 are the
power suit's 15 seen colours (samus-appearance's content), at CGRAM 193-207. `$91:DEBA` copies 16
words to `7EC180`; its first, CGRAM 192, sprite palette 4's transparent colour, equals the start's
own block place 0 (H3 differs only at places 1, 2, 10, 11 and 12), so the screen at 192 is its
goal and the spec lays only the 15; H2, the start's x and room (cut 192: `0080`,
`DF45`); H3, the goal's 192-207 at cut 192: the start's goal colours for her block. The
setup copies them into the goal at cut 184 from its working palette (`$82:806B`..`$82:8082`,
"target Samus palette = Samus palette"), not from her suit: 5 of the 16 (block places 1, 2, 10,
11, 12) differ from the screen's suit colours at 192, 222 and `chain-any-0001-DF45` 0-1. The
room's loading doesn't write them, so a harness that builds the goal as a passage does must take
them from the start's content.

**Recorded cases** behind the vectors (her x moved to 0140, brightness and counts kept):

| Case | Row:cut | Vectors |
| --- | --- | --- |
| N1 | `any-fly-to-ceres`:802 → `any-ceres-arrival`:0, with the start's values at cut 3 | R-begins |
| P1 | `any-ceres-arrival`:100 → 101 | R-before-pause |
| P2 | `any-ceres-arrival`:163 → 164 | R-pause-begins |
| P3 | `any-ceres-arrival`:170 → 171 | R-pausing |
| P4 | `any-ceres-arrival`:182 → 183 | R-pause-last |
| P5 | `any-ceres-arrival`:183 → 184, the goal buffer | R-bar-up (invented colours in the recorded pattern), harness case H3 |
| S1 | `any-ceres-arrival`:185 → 186 | R-setup |
| S2 | `any-ceres-arrival`:191 → 192 | R-arrival |
| S3 | `any-ceres-arrival`:191 → 192, the palette buffers | C-arrival-colours (invented colours in the recorded pattern), harness case H1 |
| F1 | `any-ceres-arrival`:192 → 193 | R-first-frame |
| F2 | `any-ceres-arrival`:193 → 194 | R-first-step |
| F3 | `any-ceres-arrival`:207 → 208 | R-step-mid |
| F4 | `any-ceres-arrival`:221 → 222 | R-last-step |

## Findings behind the spec's choices

- **The arrival's frame plays nothing.** Game state turns to 7 at the end of the setup's call,
  so the first main gameplay (and the pad's first run, the first random draw after cut 2, the
  first play-time frame) is cut 193: play time is 0 at 192 and 1 at 193.
- **Blanked level 15.** The fade's store is skipped at level 15 whatever bit 7 holds, and
  PlayBegins compares the whole byte, so 8Fh would hold the fade in forever (C-full-blanked).
- **The count's range.** `LDA`, `DEC A`, `BMI` on 16 bits tests count − 1: a count of 32,768
  decrements to 32,767 and counts down, while counts of 32,769 to 65,535 step at once. So the
  count and the rhythm run from 0 to 32,768, the bound boss-ceres-ridley's `PadWaits` uses for
  the same pattern.
- **Ownership.** The arrival is not the station's (boss-ceres-ridley part 2 takes the pad's
  placing from it as an input, §5 there, and names F4 and P2 as the arrival's owners), so it has
  its own spec and file; the brightness fade is shared with every scene that fades in (the
  title, the intro's pages, the flights), which F2 and F4's later pieces may read from here.

## Saved Ceres entry

- **ASavedArrivalBegins, dispatch.** [Bank 82](https://patrickjohnston.org/bank/82/)
  Options exit at EEC3 to EECF selects the saved loading state. For Ceres it exits with no
  first station setup work. Options' forced blank and zero fade values come from the
  preceding fade. The first station setup work is the next piece. The menu's saved
  exit has no original movie witness ([Options decode](screens-options.decode.md)).
- **Shared start.** Bank 82 at 8026 to 804A sets Ceres station zero and clears the
  countdown through [Bank 80](https://patrickjohnston.org/bank/80/) at 9E93 to 9EA8. That
  timer is distinct from the profile's play time. Bank 82 at 804E to 8067 sets the
  gameplay display, starts standard graphics and loads the initial palette, creates
  Samus and loads the station's start. 81DD to 82C4 configures the blanked gameplay
  display. 82E2 begins standard graphics with the background transfer.
- **Saved player data.** [Bank 91](https://patrickjohnston.org/bank/91/) at E00D to E12F
  clears transient movement and appearance and reads equipment for the beam look.
  Its cleared span starts after the saved profile. [Bank 80](https://patrickjohnston.org/bank/80/)
  at 9A79 initializes the HUD and reads equipment and supplies. The settings at
  dispatch are the menu's final live values. [Save-file decode](save-files.decode.md)
  documents saved fields and the selection/load milestones.
- **Battery witness.** The original completed Ceres slot at `any-ceres-arrival:1`
  supplies a valid saved battery for a constructed boot, file selection, and Options
  start through production. This row's original play takes the flight path. Vary a
  menu setting in the constructed replay and use an additional invented supported
  profile to distinguish saved supplies and controls from defaults. Do not compare
  the saved replay to the flown path's absolute work cuts. Use imported station and
  standard-graphics content, and preserve the current platform video. Keep native
  addresses and any private payloads out of confined exports.
- **Proof boundary.** Compare the pending checkpoint's selected slot, payload, final
  settings, frame clock and inherited video. After restoring, compare station request
  and installation, the first standard graphics work and blanked picture, and a later
  HUD or owner field that depends on the saved profile. Check that the start work
  appears once and that no arrival save action or cartridge write is produced through
  the hand-on to play. Compare both paths under the same admitted content and inputs.
  A substituted default payload must fail the profile or Options comparison. A skipped
  preparation must fail the first room or video work comparison.
- **Reference projection.** The observer scratch reference agrees on five of five constructed
  saved cases. Leaving the arrival pending agrees on two of five. Substituting the stored
  settings and a fresh profile gives three of five, differing in the first-work and
  restored-entry cases.
  The completion case feeds an Arrival fade's completion opportunities relative to saved
  dispatch. It checks the emitted room handoff and the next room work, as well as save
  requests, receipts, pending work and the cartridge image. Its duplicate-save fault writes
  the same image and still fails. The restore-only fault changes a retained restart field;
  the expected post-restore fields detect it independently of the forward execution.
