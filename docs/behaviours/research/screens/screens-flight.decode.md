# The flight to Ceres: decode and harness

Companion to the [flight's behaviour spec](../../screens/screens-flight.md). Keep this note outside
confined
exports.
See [the shared plane decode](../game/plane.decode.md) for the matrix and scroll comparison.

## How it was made

Behaviour first, from CI's lean record cache ($TEMP/collab/ci-cache/rows): `any-fly-to-ceres`
cuts 0-802, read per cut by a scratch reader of the lean tier ($TEMP/collab/ceres-739/lean.py,
local only): game state, the cinematic function, BG mode, brightness, the mode 7 angle, zoom and
cinematic BG1 position (with fractions), the matrix and BG1 scroll mirrors, the colour math
subscreen backdrop, the screen fade's delay and counter, the cinematic sprite objects (slot,
instruction pointer, position with fractions, velocity), the palette FX objects, CGRAM, the
cinematic BG object's timer and the BG1 tilemap in VRAM, the music queue timers and the count of
finished frames. The bank logs (8B, 8C, 8D, 80, A0) were then read to pin the arithmetic.

The reference model, $TEMP/collab/flight-756/scratch/model.py (local only), steps the spec's
rules once per finished frame (a cut whose finished-frame count `05B6` rose), with the borrowed
input "a track waits" read as any music queue timer (`0629..0637`) non-zero in the cut's own
record, and compares at every cut from 32 (the setup frame's end) to 802 these fields: the
stage (`1F51`), the angle, the zoom, the position with its fractions, the transformation, the
scroll, the brightness, the flash, the fade's count, the sprites by kind with both places'
fractions, the rushing stars' speed (while placed) and the label's step and hold. It does not
compare CGRAM, OAM, VRAM or the PPU layer, blend and mode mirrors (the harness's masks below).
The scene's content in the model is the game's, read from the bank logs (§ Sources), as the
importer will give it.
- vectors.py: 27 of 27 vectors agree.
- `any-fly-to-ceres` cuts 32-802: 771 of 771 agree on those fields: 743 finished frames and 28
  lag cuts (41-68) where nothing of the flight changes. A do-nothing model (the seed's record
  held) agrees on 0 of 771 (null.py).
- The letters (typed.py): the model types at 468 and every 16 cuts to 628 (11 letters); the BG1
  tilemap in VRAM changes in one word at each of 484 to 628, and at 468 in 960 words (the layer
  emptied, the first letter with it).

The music-only reference model in the observer's local evidence directory checks the ordered
requests on all 27 vectors and every interval of the cached row. It matches 802 of 802 cuts
(743 finished and 59 lag). An empty request list on every cut matches 801 of 802 and first
differs at cut 32. Reversing the requests or swapping their delays also first differs at 32.

### The #1014 amendment

The amendment (`FlightBegins`, `VortexAlternates`, `OutOfRangeSpritesAreLeftOut`,
`SpritesDrawFrontToBack`, `PiecesArePlaced`, `EachFrameDrawsOnce` and `FlightEnds`'s hand-on)
was made from the same row, now with the OAM mirror (`0370..058F`), the cinematic sprite
objects' spritemap pointers (`1A5D`+slot) and palette indices (`1ABD`+slot), and the random
number (`05E5`), then pinned on the bank logs (8B, 81, 82, 80). The reference model is
$TEMP/collab/screens-flight-1014/ (local only): model.py steps the whole spec, vectors.py
runs it on the vector file and rowcheck.py steps it over the row with the game's scene and
looks (spritemaps read from the ROM, as the importer will give them).
- vectors.py: 37 of 37 vectors agree.
- rowcheck.py, cuts 32-802: 771 of 771 cuts agree on the stage, angle, zoom, plane with
  fractions, transformation, flash, brightness, fade count, sprites by kind with fractions, the
  vortex's look and the order of the sprites drawn. A do-nothing model (the seed held, nothing
  drawn) agrees on 0 of 771.
- The sprite table: the drawn list's pieces, placed and hidden by `PiecesArePlaced` and capped
  at 128 in the list's order, equal the OAM mirror's entries and high bits on 742 of 742
  finished cuts with sprites (32-801). Two planted faults fail it: the station drawn before the
  large asteroids (56 of 742 agree, the cuts before the turn) and the vortex placed in its second
  look (85 of 771 cuts agree on every field, first difference at 116).
- The random number after the reported draws equals `05E5` on 743 of 743 finished cuts.
- `FlightBegins` equals the seed (cut 0) on every field.
- The turn's sprites have 137 pieces with the vortex's first look (36) and 134 with its second
  (33), so the cap of 128 drops 9 or 6 of the distant stars' 25 pieces on every frame from 116
  to 801.

### The #1091 amendment

`FlightEnds`' hand-on is now an output of the flight: once `Done`, the brightness the new game
begins with, and none while it plays. The arrival's State is the new game's to build
(screens-arrival's `ANewGameBegins`). The reference model is
$TEMP/collab/screens-flight-1091-model/ (local only), the #1014 model with the hand-on added:
- vectors.py: 38 of 38 vectors agree (C-done-lit is new: a flight built `Done` and lit hands
  on its own brightness). Two planted faults fail one vector each: a hand-on fixed at
  `Blanked` 0 (C-done-lit) and a hand-on while the flight plays (C-fade-at-zero).
- rowcheck.py, cuts 32-802: the hand-on agrees on 771 of 771 cuts: none on 770 (`1F51` not
  `$C100`) and, at 802, level 0 blanked, `0051` = 80h. A model that never hands on agrees on
  770. The arrival seed (`any-ceres-arrival` cut 0) has `0051` = 80h, the hand-on at 802.
  Every other field and count is the #1014 amendment's, unchanged.

### FlightLights requests

The request model takes the entering stage and zoom and whether the frame finished.
Its independent checks use the settled CGRAM palette and newly occupied
[effect places](../world/world-palette-effects.decode.md#ram-mapping) in advancing order.
The setup loads the palette and transfers sprite art under blanking. Sprite memory
already changes by cut 31 while CGRAM still holds the old colours. Cut 32 is the first
finished frame. The request describes the settled picture, leaving partial transfers
to the platform. At 32 all 256 colours match the imported palette and 200 differ from 31.
Setup clears and enables effects at `$8B:BDAA` and `$8B:BDAE`. The places are already
empty here, so this recording cannot distinguish a missing stop. Check the request
itself in R-setup and C-setup-lit.

The last rush starts at zoom 32 and ends at 16 on cut 115. The turn on 116 requests
the engine and then the station sprite at `$8B:BE68` and `$8B:BE6F`. Read their references
from the operands at `$8B:BE66` and `$8B:BE6D`. The first two places show both first
samples on the turn. The station holds through 119 and changes on 120. Its program
shares samples with the later navigation effect `$8D:E1B8`. Check the destination too.
The station sprite starts at colour 237 and the later effect at 109.

- All 42 original light vectors match the effect request model, including no
  frame at entry. C-last-rush
  and C-turn-vortex differ only in entering zoom with the same invented turn. Swapping
  references, requiring the station to be drawn and omitting the setup stop each fail.
- All 802 intervals agree on the observable requests, running IDs, sample pointers,
  timers, destinations and published palette. Empty effect lists agree on 800. Empty
  places agree on 115. The 743 finished frames and 59 holds include no hold during
  either light's run. Inserting a hold and restoring the observer state before 32,
  116, 117, 120 and 802 leaves the next result unchanged.
- Installing early fails at 31. Turning on equality fails at 115. Reversing or
  delaying starts, using the later destination or skipping the first advance fails
  at 116. Repeating starts fails at 117 and stopping at the end fails at 802.
- For integration compare the fresh report before applying the requests, then compare
  the running places and published colours separately. Repeat from restored setup,
  turn and active holds. This projection checks neither transferred sprite art nor
  composed pixels. The platform and renderer still own those comparisons.

### The rear drawing and the flash

On `any-fly-to-ceres`, distinguish the drawing from the view. Setup and the turn
both use the plane. The setup clears colour addition at `$8B:8201` and sets the three
flash levels to zero. Its incoming blend is already ordinary. Use a constructed
additive predecessor to check that the receiver resets it. The first complete
front drawing and sprite sheet are in memory on 31, during blanking. Compare the
settled setup request on 32, when the new palette and sprites are also published.
Interrupted transfers belong to the platform.

At the turn, `$8B:BE0D` selects full addition on the plane, eligible sprites and
backdrop. The next stores set all three channels to white. The transfer descriptor
`$8B:BE74` is selected at `$8B:BE22` before both light starts. This establishes
request order. Final picture samples alone cannot establish that order.

- Decode the tiles from `$95:A82F`, the first two 768-cell drawings from
  `$96:FE69`, the unused-cell fill from `$8B:BD20` and the sprites from `$96:D10A`.
  Compare these with the recorded pages and compare the blend and fixed colour
  separately. Drive requests with the entering stage, zoom and completion.
- All 771 settled samples from 32 through 802 agree. Only the turn at 116
  replaces the drawing. It changes 68 cells, with the same tile pixels and sprite
  sheet. White hides an incorrect drawing at 116. Check the drawing separately,
  then compare visible ink on 117. Addition stays selected through black on 147
  and the last blank. A black flash alone cannot identify the blend.
- All 43 vector request lists or entry absences and all 42 stepped flash values
  agree. C-turn-no-sprites removes only the turn placements from C-turn-vortex.
  Both still request the rear drawing before the two starts. A rush entering at
  32 and the first flight away issue none. Check the reported colour against
  each expected final flash, including frames with no output table.
- These are observer checks. Test the picture owner's actual publications,
  refusal, held frames and restoration separately. The station's tiled picture
  and the earlier interrupted transfers need their own comparisons.

### Clearing the station label

In `any-fly-to-ceres`, compare the label map across 467 → 468. The first
960 words at VRAM word `$5C00` change together, with one letter and 959
empty cells. The remaining 64 words carry through. The next ten writes
change one cell each through 628. No further change occurs through 802.
Read the drawing cell including its styling, not just the recognized character.
The glyph tiles are already on the sprite page. Check the clear on a constructed
nonempty layer too. The two Game starts have empty cells before entry.

- The entry rule predicts the observed bulk change on one of 802 intervals.
  An absent request misses 468. Repeating it throughout the label would
  erase previous letters. Check a first pause and immediate end separately
  in the constructed rows. The first letter is present on the entry picture.
- The full picture comparison on both starts first differs at 468 by 58 pixels
  beginning at `(81, 191)` with the gunship repair. On copies, replacing just
  those 30 rows removes every difference in 668 lit pictures from 468 through
  801. Production must write its own letters, preserve untouched rows and pass
  refusal, hold and restore checks independently.

### The colours at the hand-on

- The setup writes all 256 current colours (`$7E:C000..C1FF`) from Flight art
  (`$8B:BCAA..BCBA`, `$8C:E5E9..E7E8`). Cut 32 first publishes them and the rushing picture
  becomes visible on 84. At the turn, 116, the engine effect `$8D:E1A8` and the station-sprite
  navigation effect `$8D:E1AC` start and advance once. The engine has two samples of one
  finished frame and the lights have fourteen samples of four frames. Both repeat. The
  observer model using those sources agrees on all 802 Flight working cuts after the seed.
- At cut 802 the screen is blank and the last Flight colours are still present. The same
  colours are present at `any-ceres-arrival:0`. A final engine step on 1 is under blanking.
  Preparation replaces all current colours on 3 before the room makes a complete new palette
  on 192. A first-room goal at `$7E:C200..C3FF` is independent of those shades. The fresh
  opening leaves it clear, and the scoped route admits its own at the declared origin.
  [First-room sources and checks](screens-arrival.decode.md#first-room-colours)
- The Flight's existing hand-on carries brightness. Removing the Arrival loan does not need
  the Flight art or effect publication. The independent picture gap remains with AF5/R4/T1.
  The art probe found hand-checked candidate samples for missing Flight setup at cut 84 at
  `(1, 37)`, missing navigation at 117 at `(166, 160)`, and navigation delayed by a turn at
  120 at that same station-sprite point. The full flash masks the point on the turn itself.
  These points need independent rendering validation for a Flight picture witness.
- `C-done-lit` tests a supplied final shown light at Flight's clean hand-on. It supplies no
  outgoing colour palette. The native last Flight and pending Arrival are blank. The clean
  Arrival vectors cover the ready report, while `ArrivalColoursPublishAtReady` belongs to the
  integration of the held and ready renderer publications. The first-lit native colour
  witness is a selected room sprite on Arrival 194. [Arrival
  controls](screens-arrival.decode.md#production-controls)

### Flight program observations

The observer's local probe compares the proposed label and vortex programs to the cached
`any-fly-to-ceres` records, cuts 1 to 802. It admits the label and vortex at their observed
stage transitions. It takes the label row sequence and hold lengths from the content import
and counts down on finished frames. It decodes the expected label row and remaining hold from
the instruction pointer and timer. The expected letter writes are the recognized glyph
changes in the label layer between adjacent cuts.

- The label cursor agrees on 304 of 304 active cuts. A cursor fixed at its first show and
  initial hold agrees on 1. The first show begins at 468, the pause at 644 and the fade at
  772. No letter is written on the pause or fade cut.
- The fresh letter intents agree on 305 of 305 cuts during the label and its exit. Always
  emitting no letter agrees on 294.
- The vortex is placed at 116 and removed at 802. Its current show agrees on all 686 cuts
  while placed. Always showing its first picture agrees on 343 of those cuts.
- The played comparison projects the label cursor as `flight.label.step` and
  `flight.label.hold`. It projects the vortex's current look as
  `flight.sprite.Vortex.look`. Keep those fields and `flight.typed` unchanged when the
  producers carry program cursors. The typed output compares an intent to the oracle's
  label-layer changes.

## Sources

| Entry | Sources |
| --- | --- |
| FlightIsMadeReady | `$8B:BCA0` (cinematic function, fly to Ceres, initial): first `$8B:819B` (set up the PPU for the Ceres cutscene): `0051` = 80h (blanked, level 0), `0074..0076` = 20h/40h/80h (flash 0, 0, 0), `1991`..`1997` zeroed (so the fractions are 0); then palettes, decompression and VRAM uploads under NMI off (the long frame, cuts 1-31); matrix identity, origin (38h, 18h); `1993` = −48h, `1997` = −68h (the integer words, the fractions already zeroed); angle `198D` = E0h; zoom `198F` = 200h; palette FX cleared and enabled; cinematic BG objects cleared; spawn cinematic sprite object `$CF0F` (Ceres stars) parameter 0 (`$8B:BE7E`: velocity `1B7D` = −400h, X 70h, Y 57h); next function `$BDE4`; at `$8B:BDD2`..`$8B:BDE3`, music data `$FF2D` queued via `$80:8FC1` with its default 8-frame delay, then track 5 via `$80:8FF7` with a 14-frame delay |
| PictureAppears | `$8B:BDE4`: `$80:8EF4` (carry set if any of the eight music queue timers is non-zero) → return; else `0051` = 0Fh, next function `$BDF9` |
| GunshipRushesIn | `$8B:BDF9`: zoom ≥ 20h → zoom − 10h, return; else the turn (below) |
| StarsRushPast | `$8B:BEB5` (pre-instruction of `$CF0F`): only while the cinematic function is `$BDF9`; velocity += 80h; delta = velocity as signed 8.8 (`$12` sign-extended high byte, `$14` low byte × 100h) added to the object's X and Y and to cinematic BG1 X and Y (16.16) |
| ViewTurnsAway | `$8B:BE09`..`$8B:BE73`: subscreen layers off, colour math on BG1/sprites/backdrop, backdrop `0074..0076` = 3Fh, 5Fh, 9Fh (31, 31, 31); clear cinematic sprite objects; mode 7 transfer `$BE74` (the back of the gunship tilemap); `1993` = −20h, `1997` = −80h (integers only); angle 20h; spawn `$CF39` (`$BF22`: 50h, 9Fh), `$CE85` (`$BF4C`: 74h, A0h), `$CE8B` (`$BF76`: 80h, 60h), `$CE91` parameter 1 (`$BFA0`: E0h, 57h), `$CF0F` parameter 1 (`$BE7E`: −20h, 57h, pre-instruction `$BFC6`); next function `$BFDA`; palette FX `$E1A8` (engine flicker), `$E1AC` (Ceres navigation lights, sprite Ceres): R4's |
| SpritesDrift (the turn's drifts) | pre-instructions `$BF35` (+0.4000h, X %= 200h), `$BF5F` (+0.1000h, %= 200h), `$BF89` (+0.0800h, %= 200h), `$BFC6` (−0.2000h, no wrap; used by the vortex and the far stars) |
| GunshipFliesAway | `$8B:BFDA`: backdrop channels −1 each to floors 20h/40h/80h (level 0); BG1 X −= 0.2000h; zoom < C00h → +10h; < 2000h → +20h; else `$C03E` |
| FlashFades | `$8B:BFDA`'s first three blocks |
| SpritesDrift | the pre-instructions above, run by the cinematic sprite object handler every frame after the cinematic function, including the frame of their spawn |
| StationComesIntoView | `$8B:C03E`: main screen BG1/sprites, BG mode 1, BG1 tilemap 5C00h, tiles 6000h; zoom 100h, angle 0, BG1 X/Y (with fractions) 0; enable cinematic BG objects and their tilemap updates; spawn BG object `$CF69` (`$8C:D629`: the label "SPACE COLONY", eleven letters with hold 10h each, a Japanese line skipped for English text (`$8B:C096`), a hold 80h with no letter (`$8C:D683`), then `$8B:C0A2`); next function RTS (`$A38F`) |
| LabelIsTyped | the cinematic BG object handler (`$8B:95F0`..`$9742`): the object's timer `19E3` counts down; the next instruction draws its tiles and sets the timer; `$8B:C0A2` (finish fly to Ceres): next function `$C0C5`, screen fade delay `0723` = 1 and counter `0725` = 1 |
| PictureDarkens | `$8B:C0C5` → `$80:8924`: counter − 1 if it stays ≥ 0; else counter = delay and the brightness: level 0 → kept; level 1 → 80h (forced blank, level 0); else level − 1 |
| FlightEnds | `$8B:C0C9`..`$8B:C0FF`: `0051` = 80h → enable NMI, delay and counter 0, BG2/3 scrolls 0, clear 198Dh..1C1Fh (angle, zoom, BG1 position, every cinematic sprite and BG object), next function `$C100`. `$8B:C100` runs on the next frame: game state 1Fh, loading game state 1Fh, area Ceres, load station 0, save slot to SRAM (P2) |
| FlightBegins | the seed (cut 0, `$8B:BCA0` pending): `0051` = 80h; `198D`, `198F`, `1991..1997`, the cinematic sprite objects and `0723`/`0725` zero; the backdrop `0074..0076` at 20h/40h/80h (flash 0). The setup's first act (`$8B:819B`) writes the same blanked 0 as its work begins (cut 1) |
| VortexAlternates | `$8B:CC57` (the vortex's instruction list): spritemap `$8C:8FE7` for 1 frame, then `$8C:93D1` for 1 frame, then back. A spawn (`$8B:93AC`) sets the instruction timer to 1 and the spritemap to none, so the handler (`$8B:93EF`, run every frame after the cinematic function) shows the first on the spawn frame. The other sprites' lists (`$CE4B`, `$CC47`, `$CC4F`, `$CDA3`) hold one spritemap each, so their looks never change |
| OutOfRangeSpritesAreLeftOut | `$8B:9746`: the Y origin (object Y − layer 1 Y, `0915` = 0 here) with a zero high byte goes to `$81:879F`; else `Y + 80h < 1FFh` (unsigned) goes to `$81:8853`; else not drawn. The X origin is not tested |
| SpritesDrawFrontToBack | `$8B:9746` draws slots 1Eh down to 0 with a spritemap; `$8B:938A` spawns into the highest free slot, so the turn's spawn order (`$8B:BE3B..BE5C`: large asteroids, station, small asteroids, vortex, far stars) gives slots 15 to 11 and that drawing order; the rushing stars are alone in slot 15 before the turn. A lower OAM index is in front. The OAM stack pointer `0590` is reset each frame (`$82:8957`) and `$81:879F`/`$81:8853` stop at 200h: the flight's draws are Capped |
| PiecesArePlaced | `$81:879F` (origin row 0..255): `Y + dy` with the 8-bit carry; shown when it lands in −20h..DFh, else `$81:8907` (x 180h, y E0h: hidden, the slot still used). `$81:8853` (origin row −128..−1 or 256..382): the same test on the origin's low byte, which for an origin of 256 or more also shows rows 480 and up at row − 512 (worked in § Findings). X: the 9-bit offset added to the 16-bit X origin, the low byte and bit 8 kept |
| EachFrameDrawsOnce | `$82:894F` (the main loop: the HDMA and music queue handler `$88:84B9`, then `$80:8111`, then the game state's work, then wait for NMI); one pass per frame of work in every game state. The music queue's uploads lag inside `$88:84B9` (cuts 41-68) before the draw, and the setup's long work (cuts 1-31) after it, so the record shows the draw at cut 69 and at cut 1 respectively |
| FlightEnds (the hand-on) | `$8B:C0FF` sets the next function `$C100`; `$8B:C100` runs on the next frame of work as game state 1Fh's start (the arrival row's first frame). The hand-on is the brightness `0051` as `$8B:C0C5` left it (80h at 802, the arrival seed's 80h); nothing else of the flight reaches the new game |
| PlaneTransforms | `$8B:8532`: cos = `$A0:B443`[(angle + 40h) & FFh], sin = `$A0:B443`[angle & FFh]; `$8B:858F` signed 16×16 multiply / 10000h, the middle 16 bits taken (so the floor of product / 256, two's complement); A = D = cos × zoom, B = sin × zoom, C = −B; BG1 scroll `00B1`/`00B3` = BG1 X/Y integers. The table at `$A0:B443` equals `trunc(256 × sin(2πk/256))` for all 256 entries (checked by sine.py against the bank log). Origin `0080`/`0082` stays (38h, 18h) |

## RAM mapping

| Spec | RAM | Notes |
| --- | --- | --- |
| the stage | `1F51` (cinematic function): `$BCA0` Starting, `$BDE4` WaitingForMusic, `$BDF9` RushingIn, `$BFDA` FlyingAway, `$A38F` Label, `$C0C5` FadingOut, `$C100` Done | game state `0998` = 1Eh throughout; 1Fh from the next frame |
| the plane's angle | `198D` | |
| the plane's zoom | `198F` | |
| the plane's position | x `1993`.`1991`, y `1997`.`1995` (integer.fraction) | |
| the stars' speed | `1B7D` + the stars' slot (velocity) | slot 15 (`1B9B`) in this row |
| the sprites | cinematic sprite objects: instruction pointer `1B1D`+slot (non-zero = placed), X `1A7D`, X fraction `1ADD`, Y `1A9D`, Y fraction `1AFD` | the row's slots: 15 the rushing stars (32-115); 11 far stars, 12 vortex, 13 small asteroids, 14 Ceres, 15 large asteroids (116-801); kinds, not slots, are compared |
| the flash | `0074`, `0075`, `0076` low 5 bits (COLDATA mirrors) | 0 before the turn (the intro left 20h/40h/80h) |
| the label's step and hold | cinematic BG object 0: instruction pointer `19D3`, timer `19E3` | hold 0 outside the label |
| the brightness | `0051` | bit 7 blanked, low nibble the level |
| the fade's count | `0725`; rhythm `0723` | |
| transformation (output) | `0078`, `007A`, `007C`, `007E` (M7A-D mirrors) | |
| scroll (output) | `00B1`, `00B3` | |
| music requests (output) | queue entries `0619..0628`, corresponding initial delays `0629..0638`, next index `0639` | read the slots appended between adjacent cuts by walking the previous next index to the current one in order, advancing two bytes modulo 16. At cut 32 the slots contain `$FF2D` (load, 8 frames), then `$0005` (play, 14 frames). The next index is unchanged at every other cut. |
| sampled music reply | queue timers `0629..0638`, current set `07F3`, current track `07F5` | Within the reached wait arm, independently observe Pending at 69 and Ready at 84. |
| the vortex's look | slot 12's instruction pointer `1B1D`+24: `$CC5B` First, `$CC5F` Second | from cut 116 |
| the sprites drawn (output) | the slots with a spritemap `1A5D`+slot, 15 down to 0, culled by row | kinds by slot as above |
| the sprite table (output) | OAM mirror `0370..056F` (low) and `0570..058F` (high), equal to the PPU's OAM at every cut | written by E1's encoder at the budget's slots |
| the random draws (output) | the random number `05E5` | one AdvanceRandom per frame of work |

## Harness (for the integrator)

The row is `any-fly-to-ceres` (seed at movie frame 7,512, 803 cuts). What it needs:

1. **Admission from the flight's start.** The seed is the intro's last record (game state 1Eh,
   cinematic function `$BCA0`). Build the flight's State `Starting` with everything zero and the
   brightness blanked at 0; decode nothing else from the seed.
2. **The owner in the loop:** the flight, stepped once per finished frame. Lag cuts (1-31, 41-68,
   59 in all) are T1's, read from the record (`BORROWED`'s lag line).
3. **The readiness read for the joined opening:** Flow gives the scene the post-service
   reply. Read `FlightReport::music_sample` at actual wait work and compare the observed
   set, track and pending values at local 69 and 84. On 69 the set load has returned
   and the queued track keeps the scene waiting. On 84 the track retires before the
   readiness call at `$8B:BDE4` and the scene starts its rush. Both samples precede
   any further offer. The scoped legacy input may remain until its own owner-backed
   replay is ready. The flight's music requests are a separate output.
4. **Music output at every cut after the seed.** Give the ordered requests in the flight's
   `FrameReport` to U1 through `production::played::flight`. In the played comparison
   use the index, entries and initial delays in the RAM mapping. Compare the fresh report
   from this step, with an empty list on lag cuts. Keep the order and delays in the observation.
   The front-end's sorted queue-entry comparison omits both. An empty list is also expected
   during the wait and on the frame the picture appears. The audio queue starts each delay
   when its request reaches the head (`$80:8F0C`).
5. **Compare at each cut from 32 to 802:** the RAM mapping's State fields and outputs. Cuts 1-31
   are the setup frame's working values: compare only the brightness (blanked, 0). The streams
   no owner here produces, each masked with its writer:
   - CGRAM: the setup's content load at cut 32 (256 colours from AF5 through T1),
     and from 116 colours 95, 237 and 238 (R4's palette cycles, `$E1A8` and `$E1AC`) until R4
     joins the loop.
   - The PPU mirrors the stages write: `006F` and `0072` at the turn (`$BE09`: subscreen off,
     colour math on BG1/sprites/backdrop); `0069`, `0055`, `005F`, `0058` and `005D` at the
     station's view (`$C03E`: layers, mode 1, the mode 7 map wrap, BG1 tilemap and tile bases).
     The platform's (E4); not compared.
   - VRAM's mode 7 tilemap and tiles, including the picture swap at the turn (`$BE22`, the back
     of the gunship, queued as a mode 7 transfer): AF5 content drawn by E4; not compared, so no
     check here says the swap falls on the turn's frame.
   - The BG1 tilemap: its emptying at 468 (E2) and the label's letter words (E2 from the `typed`
     output).
   - OAM: compared once the budget (#1012) and the encoder join the loop (harness case H2
     below); until then masked, its writer the flight's `drawn` output through the budget.
6. **The new comparisons.**
   - **H2, the sprite table:** from cut 32 to 801, the flight's `drawn` list, through the
     budget's Capped draws and the encoder, against the OAM mirror's low and high tables. The
     looks are the importer's (spritemaps `$8C:9478`, `94F7`, `9150`, `90FE`, `8FE7`, `93D1`, the
     colour rows from each object's palette index). At cut 802 the flight draws nothing; the
     table's unused entries are the encoder's.
   - **H3, the random number:** at every finished cut, `05E5` after the frame's reported draws.
     At lag cuts the record shows a draw where the frame's work began (cut 1 for the setup);
     compare at finished cuts only, or advance at the cut the work begins, which the frame owner
     (T1) knows.
   - **B1, the start:** the seed against `FlightBegins`.
7. **The join:** the flight's cut 802 is movie 8,314; the arrival's seed (`any-ceres-arrival`
   cut 0) is movie 8,315. The flight ends `Done`, blanked at 0, which is the arrival's
   `Preparing` brightness; the frame between them (`$8B:C100`, the save) is the arrival row's
   first. The runner needs the same capture-crossing link the arrival needs into room 1.

**Recorded cases** (row `any-fly-to-ceres`, from cut to cut; the vectors keep their State):

| Case | Cuts | Vector |
| --- | --- | --- |
| S1 | 0 → 32 (the setup frame, lag 1-31) | R-setup |
| D1 | 116 → 117 (two sprites' places, with invented drifts) | R-drift |
| S2 | 39 → 40 | R-wait |
| S3 | 83 → 84 | R-appear |
| R1, R2, R3 | 84 → 85, 100 → 101, 115 → 116 | R-rush-first, R-rush-mid, R-turn |
| A1, A2, A3 | 116 → 117, 330 → 331, 467 → 468 | R-away-first, R-away-fast, R-station |
| L1, L2, L3 | 470 → 471, 483 → 484, 771 → 772 | R-label-hold, R-label-letter, R-label-end |
| O1, O2, O3 | 772 → 773, 773 → 774, 801 → 802 | R-fade-count, R-fade-step, R-fade-last |
| B1 | 0 (the seed) | R-begin |
| V1 | 116 → 117 (all five sprites, with invented drifts and looks) | R-draw-order |
| J1 | 802, then the arrival row's cut 0 | the join (harness item 7) |

The label's recorded vectors give invented letters and places with the recorded holds (16, then
128 with no letter); the harness case for the game's label is the row itself, cuts 468-772, with
the label imported from the scene's content.

## Findings behind the spec's choices

- The setup zeroes the plane's fractions, blanks the screen and blacks the flash (`$819B`)
  before it writes the whole pixels (C-setup-lit). The turn writes only the integer words, so its
  fractions are kept (C-turn-fraction). The row's fractions are 0 at both moments, so the
  recorded witnesses can't tell either.
- The scene's placements are content (the setup's angle, zoom and places, the rushing stars'
  speed, the turn's angle, place and sprites with their drifts and wraps), as the label is.
  The game's, for the importer: made ready at angle E0h, zoom 200h, plane (−48h, −68h), the
  stars at (70h, 57h) with speed −400h; the turn at angle 20h, plane (−20h, −80h), the sprites
  (by kind) station (74h, A0h) +0.1000h wrapping, small asteroids (80h, 60h) +0.0800h wrapping,
  large asteroids (50h, 9Fh) +0.4000h wrapping, vortex (E0h, 57h) −0.2000h, distant stars
  (−20h, 57h) −0.2000h.
- The zoom is held to 0 to 32,767: the game compares it signed and multiplies it signed, so a
  larger zoom would turn or step differently; the row's zoom stays 16 to 8,224.
- The transformation is the cinematic handler's (`$A35B` → `$8B:8532`), shared by the intro, both
  flights and the explosion: specified here first, to be lifted to E4.
- The stars' rush runs on the frame the picture appears (the pre-instruction tests the new
  function); the zoom first falls on the next frame (cut 85).
- On the turn's frame the new sprites drift once (the far stars show −33 at 116 from −32).
- The matrix is recomputed every frame in every stage, so it reads zero after the clear at 802.
- The label's letters and holds are content (bank 8C); the spec takes them as an input and
  states only the stepping, as the intro's text pages will. Which label is shown for a language
  (`$8B:C096` skips the Japanese line unless `09E2` is set) is the caller's choice of content.
- **The park edge (a game bug, unreachable in this row).** `$81:8853` tests only the low byte of
  the origin row. For an origin row from 256 to 382 a piece offset down to row 480 or more
  (offset 98 to 127) lands at a low byte of E0h to FDh and is shown there, which the screen
  draws at row − 512, at the top edge. Game's flight drawing parks every piece outside
  −32..223, so it hides those pieces. C-pieces-low states the original's way. Every other case
  of both routines equals the plain rule −32 ≤ row ≤ 223 (worked branch by branch).
- **The cull and the park in game are behaviour; the hidden piece's place is encoding.** The
  original writes a hidden piece at x 180h, y E0h with its tile and colour row; nothing of it
  shows. The spec says `Hidden`; the encoder writes where.
- **Colour rows.** Each object's palette index (`1ABD`: 800h, the station C00h) comes with its
  look from the object's definition, so it is the look's content, as the place is the scene's.
- **The random draw is the main loop's, not the flight's.** `$82:894F` draws once per frame in
  every game state. The flight states it for its frames; a frame schedule (#1025) may own it for
  every screen.

## Flight display publication

`any-fly-to-ceres` settled setup cut 32 selects Mode 7 behind forced blank. Cut 84
shows the same plane at full light. Cut 116 changes the gunship picture, leaving mode,
overflow and origin alone. Mode 7 continues through cut 467. Cut 468 selects Mode 1
and clears the plane selection, and that selection holds through final blank at 802.
The main layer selection remains BG1 and sprites. The plane origin remains (56, 24)
throughout. These comparisons read `0055` (mode), `005F` (plane screen selection),
`0069` (main layers), 0080/0082 (signed origin), and `0051` (light).
The shared encoder's matrix and scroll are compared independently of those selections.
Mask partial setup cuts 1 through 31 and hold the last settled display on audio lag.
