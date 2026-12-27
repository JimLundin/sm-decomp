# Blocks that break and come back, and the scroll cells: decode notes

For the observer, the adversary, the asset importer and the domain harness's decoder only.
Implementers never see this file (MODEL §5). It holds every source the spec draws on: the
original's routines, its RAM and its codes. Addresses are the bank logs' (`$TEMP/banklogs/bank_*.txt`,
https://patrickjohnston.org/bank/).

## How the spec was made

Behaviour first: the 44 rows cached in $TEMP/collab/scenes/cache (the 32 rows of
$TEMP/collab/more-caches/cache and 12 more) were dumped per frame by
$TEMP/collab/blocks-spec/dump (a cdylib over `oracle_record`, run by dumprun.py; output in
$TEMP/collab/blocks-spec/out: per record Samus's position and pose, every PLM slot that changed,
the 2x2 cells at every occupied slot's block, the scroll table, and every level cell that changed)
and read over time. The bank logs were then read to name the cases and pin the edge cases. Each
row was then recorded again on lsnes with the instructions that start this part's reactions
watched (`watch.txt`, rec_hits.sh: the setups `$84:CE37`, `$84:CDEA`, `$84:CE83`, `$84:CEDA`
with its branches `$84:CF0C` (bomb) and `$84:CEF4` (power bomb), `$84:CE6B`, `$84:B3C1`, `$84:CF67`,
`$84:CF2E`, `$84:CFA0`; the scroll touch `$84:B393` and its trigger `$84:B3AD`; the centre's
inside spawn `$94:995E`; the refused spawn `$84:84F9`). Each re-recording's `records.bin` equals
the cache's byte for byte (all 44), so the hits (`hitcache/<row>/hits.txt`) belong to the cached
frames. The observer's tools, all in $TEMP/collab/blocks-spec:

- importer.py: the asset importer's mapping, run on the ROM (rom/sm.smc): it writes the
  game's reactions in the spec's format (§2) at test time, for the harness and the per-frame run,
  types each cell's mark and what she meets inside it, refuses what the original would misread,
  and gives the decoder its maps (below). Its output is never committed.
- scan_rooms.py: the importer's scan of every room (§The importer's scan).
- invented.py: the vectors' reactions, invented in the same format (§The harness cases).
- model.py: the reference model, in the spec's terms (cells, marks, places, steps).
- harness.py: the per-frame decoder and comparison over the dumps: decode frame N's State, run
  the model one frame, compare with frame N+1; its own inputs are read from N+1 (below).
  harness_hits.py runs it with the inputs the hits decide. `dbg.py ROW FRAME` prints one frame.
- gen.py picked the recorded frames (the first version's 20, then at most two per new outcome,
  from different rows, from frames the model matches with the hits' inputs; rec.toml), all of
  them harness cases now; cons.py writes the vectors, all constructed, over invented.py (their
  after from the model), assemble.py writes `scenarios/vectors/world-blocks.toml` with the invented
  reactions they use, and vec.py runs every vector through the model: 100 of 100 agree. It also
  refuses a reaction name no table holds, a flipped whole look, a wait outside 1 to 32,767, and a
  `remembers` given for a script with no `Regrow`.

**Results** (harness_hits.py). Of the 20,615 frames that ran one frame of gameplay in one room
(§The harness; 125 of them with the run paused), 786 are frames where a reaction of this part ran,
the screens changed, or the hits show a start or a scroll touch; the model matches the decoded
State on all 786, and on the 19,829 others, with what a reaction grows back as compared for
every running reaction whose script has a `Regrow` (after the step too: r04:159 and 160), and
every decoded wait between 1 and 7FFFh. A null model (nothing changes) matches 183 of the 786
(the scroll touches whose changes are already in force), and 431 on the cells and screens alone.
Every start is decided by a hit: 111 starts on 116 frames (98 crumble, 3 shot, 4 power bomb, 1
super missile and 5 bomb block starts, each bomb block's weapon from its branch: 3 power bombs, 2
bombs) and 197 scroll touches (and 79 repeat touches of a reaction already touched that frame).
What the hits don't carry is the cell: a start's cell is the one record N+1 shows it on, and a
scroll touch's is the scroll reaction nearest her not yet touched that frame; on the frames where
the screens change (8), that choice is checked by the screens.

Without the hits (harness.py, every start read from N+1): 603 of 603 on the frames where a
reaction ran or the screens changed, 116 of them with a start or a touch copied from N+1, and the
weapon of the 2 bomb block starts of item-reserve-tank read wrongly as a power bomb (the State
after the frame is the same; only the sound differs). The hits also show what N+1 can't: the
setups that ran and started nothing (r03's bomb blocks: a shot at 185, her touches at 458, 460 and
461; r11's crumble blocks under a power bomb's blast at 140 to 158, ten times), the same setup
shared by other parts' PLMs (`$84:B3C1` under `$B781` and `$B7BF`, boss-phantoon and
boss-kraid-defeated), and 36 refused spawns, all in terrain-quicksand's paused frames 423 to 455,
where part 4's quicksand fills every place.

**Row names.** As in the other decode notes, the chain rows go by opaque ids:

| Id | Row |
| --- | --- |
| r01 | chain-0012-91F8 |
| r02 | chain-0013-92FD |
| r03 | chain-0014-96BA (bomb blocks met and left whole) |
| r04 | chain-0057-9FBA (the crumble bridge, PLM `$D044`) |
| r05 | chain-0059-A293 |
| r06 | chain-0097-ACF0 (the crumble bridge, PLM `$D054`) |
| r07 | chain-0100-B07A |
| r08 | chain-0106-AD5E |
| r09 | chain-0220-D017 |
| r10 | chain-0224-D0B9 |
| r11 | chain-0232-D5A7 (two power bomb blocks, PLM `$D088`) |

The other rows go by their names: item-charge-beam holds the super missile block (`$D08C`, frame
53) and the bomb blocks a power bomb breaks (122, 126, 774), item-reserve-tank the bomb blocks a
bomb breaks (572, 638), area-brinstar, item-morph-ball and r02 the scroll touches.

## The harness cases

The vectors hold invented content only ($TEMP/collab/blocks-spec/invented.py): no reaction,
cell, look or scroll change of the game is committed (MODEL §1 decision 4). So every recorded frame
is a **harness case**: the integrator's harness, run on the records with the importer's reactions
and the room's own cells, must match it, and a constructed vector over the invented content carries
the same rule for the implementer. The scroll touches are cases too: their cells, looks, screens and
change lists are the room's, and their touches are the harness's inference (the scroll cell nearest
her, the way `Down`), not recorded inputs. The first version's ids are kept here so its history
reads.

| Id | Frame | What it shows | The rule's vector |
| --- | --- | --- | --- |
| R1 | r04:110 | a crumble block landed on starts in the highest free place (39 held), takes the crumble's whole look, waits its first wait | C-place-highest |
| R2 | r06:39 | the same on the other bridge, two places held | C-place-highest |
| R3 | area-norfair:25 | a 1x2 and a 1x1 shot block hit in one frame take 38 and 37; their first shows run in the frame | C-shot-regrows, C-shot-blast, C-place-two |
| R4 | item-morph-ball:1236 | a shot block's start below five held places | C-shot-regrows |
| R5 | r11:120 | one power bomb's blast starts two power bomb blocks | C-pb-first-wait, C-place-two |
| R6 | r04:113 | a sound and a show in one step's run while another crumble counts down | C-run-sound-then-show, C-run-wait |
| R7 | r06:42 | a sound and a show in one run | C-run-sound-then-show |
| R8 | area-norfair:29 | two shows of a 1x2 and a 1x1 pattern | C-pattern-1x2-air, C-pattern-2x1-regrow |
| R9 | r04:115 | three crumbles at three steps in one run | C-run-order |
| R10 | area-norfair:33 | two more shows | C-pattern-2x1-regrow |
| R11 | area-norfair:26 | two waits counting down | C-run-wait |
| R12 | r04:111 | a crumble's first wait counting down | C-run-wait |
| R13 | r04:159 | a crumble growing back among 18 running | C-regrow-air, C-regrow-hold |
| R14 | area-norfair:38 | two reactions ending | C-run-end |
| R15 | r06:55 | a start takes a lower place while 39 ends in the run | C-regrow-touch-again |
| R16 | r04:160 | a reaction ends after growing back while a start takes place 20 | C-regrow-hold, C-regrow-touch-again |
| R17 | area-brinstar:92 | the Morph Ball Room's shaft: a scroll cell touched twice in the frame opens a screen once | C-scroll-move, C-scroll-twice |
| R18 | item-morph-ball:92 | the same frame on the other route (equal to R17 line for line) | C-scroll-move |
| R19 | area-brinstar:391 | another of the shaft's scroll cells, touched twice, closing that screen | C-scroll-move, C-scroll-twice |
| R20 | item-morph-ball:391 | the same (equal to R19) | C-scroll-move |
| R21 | item-charge-beam:53 | a super missile block's start, the highest free place past held ones | C-super-by-super, C-place-highest |
| R22 | item-reserve-tank:572 | a bomb's blast starts a 2x2 bomb block past its sound | C-bomb-by-bomb |
| R23 | item-charge-beam:122 | a power bomb's blast starts a bomb block before her move touches a scroll cell | C-bomb-by-power-bomb, C-order-hit-then-touch, C-scroll-holds-place |
| R24 | area-brinstar:93 | a scroll cell touched on every frame she stays in it: its changes are already in force (a null model matches it) | C-scroll-move |
| R25 | r02:47 | the same in r02 | C-scroll-move |
| R26 | item-charge-beam:139 | inside a scroll cell at her centre and a move reaching it, two bomb blocks counting down | C-scroll-centre, C-scroll-twice |

All 26 are among the 786 frames the reference model matches with the importer's reactions
(harness_hits.py). None was re-derived as a vector: each rule already had a constructed vector,
and a re-derived after would be the model's, not the record's.

## The shared programs (round #1178)

The scripts became programs of the shared kind (`types::program`). Its step rules are
`TheScriptsRun`'s arms, written from two sources:
- **screens-intro's `ScriptSteps`** ([screens-intro.decode.md](../screens/screens-intro.decode.md),
  Sources): the go-on, the repeat with its count, and the signal, with the intro's recorded cases
  E1-E3, B1, P5 and W1-W3 and its constructed `C-script-*` vectors. The intro's own vectors stay
  its own; this spec restates the rules in its words.
- **this spec's cases** (`PR-*`, "The shared steps' cases"): constructed, for the steps no blocks
  content reaches. The vector file can't hold them (its step forms are sound, show, regrow and
  end, and it stays byte-identical), so the implementer writes them as tests of the shared module.
  Each was run on the root's prototype of the core, `~/scratch/proposal-1178-check`, in a copy
  with one test that states every case's program, cursor, owner and result
  ($TEMP/collab/program-1178-obs-model/src/cases.rs); all agree.

The prototype's own tests compare the core with screens_intro's `run` and world_blocks'
`Running::advance` on 20,000 random scripts each, which is the evidence that the restated rules
change no blocks or intro behaviour.

For the integrator: a running reaction's saved form changes from `{ next, wait }` to the cursor.
Production never holds one: `room_loading::content` builds the places empty and nothing in play
steps the blocks (blocks/missing-requests stays the Unsupported boundary), and the replay
baseline stores no State schema, so no receipt moves. The 1 to 32,767 bound leaves the model:
the vector file's reader keeps it on a show's frames, a first wait and a wait. The importer
checks both a show's frames and the first wait (`crates/import/src/blocks.rs`). The native wait
comes from the word at `$84:CE5B`, or one frame for a setup without an override. The instruction
timer observations R1, R6 and R12 distinguish the native wait and its first show.

## The split of W2

The four parts are cut by verifiability and by the PLM families they hold:

| Part | PLMs (bank `$84`) | Collision tables (bank `$94`) |
| --- | --- | --- |
| 1, this spec | `$CFFC`..`$D024` (bombed special), `$D030`..`$D0D4` less `$D094` (crumble, speed, shot, power bomb, super missile, bomb), `$B703` (scroll PLM), `$B6FF` (scroll block touch), `$B63B`..`$B647` (extensions), `$B62F` (nothing) | special `$9139` and area tables `$91D9`..; shootable `$9EA6`; bombable `$936B`, `$A012`; bombed `$9DA4` |
| 2, doors and gates | `$C842`..`$C8CA` (doors), `$C7E2`/`$C83E` (generic shot trigger), `$C806`..`$C836` (gate triggers, gates), `$BAF4` and the other boss doors, `$B974` (gate block) | shootable BTS `40h`..`4Eh` |
| 3, grapple, spikes, hazards | `$D0D8`..`$D0E8` (grapple), `$D094` (enemy breakable), spike reactions `$94:8E83`.., `$B6CB`/`$B6CF` (plants) | grapple and spike reaction tables |
| 4, room-scripted cells | `$B713`..`$B73F` (quicksand, sand falls), `$B64B`/`$B64F` (treadmills), `$B70F` (ice physics), stations `$B6D7`.., `$B76B` (save), the boss and escape PLMs | special air area tables `$9A06`.. |

Items (`$EED3`, `$EED7`..`$EFxx`) are W3's.

## State

| Quantity | RAM | Decode |
| --- | --- | --- |
| a cell's kind | level data `$7F:0002 + 2i`, bits 12-15 (block type) | every type is a kind of §9.1 (§The room's cells to her motion, RAM mapping); 3, 4, 7 (`TouchAir`, `ShotAir`, `BombAir`) are `ReactingAir`, Bh, Ch, Fh (`TouchBlock`, `ShotBlock`, `BombBlock`) `Block` |
| a cell's mark | BTS `$7F:6402 + i` | through the class's table with the area `$079F` (§The importer's mapping, cells), and for special air with BTS 80h and up the inside table; a stand-in's reach is the BTS signed. An `Air` or `Solid` cell doesn't read its BTS; the decoder types it as the mark of the reaction running on it (its first cell by the family's class, the others as reaches) |
| a cell's look | level data bits 0-9 (tile), 10 (x flip), 11 (y flip) | as is |
| a place | PLM slot `x = 2 × place`, `$1C37,x` ≠ 0 | slot index ÷ 2 |
| its reaction and script | `$1C37,x` (PLM ID) | `importer.BY_ID`: the ID's reaction and which script (`$D098`..`$D0B4` the bomb block's `touched`, `$D0B8`..`$D0D4` its `broken`, `$CFFC`..`$D024` and the lists `$C91C`/`$C922` `revealed`, the rest `broken`); the bombed special IDs name only the shape, so the reaction is the cell's mark |
| its cell | `$1C87,x` (block index × 2) | ÷ 2, then `(i mod w, i div w)`, `w` = `$07A5` |
| where its script stands | `$1D27,x` (instruction list pointer) | the index of the step whose instruction is at that address (`importer.script`, `at`); after a draw the pointer is past it, so it names the next step, `next`. The cursor is on step `next − 1` when that step holds (a show or a `Regrow`), before step `next` otherwise (spec §1.2, the vectors' places) |
| its count | none: the importer writes no repeat (its steps are a sound, a show, a regrow and an end, and it follows each go to; §The importer's mapping) | none, always |
| its hold (wait) | `$7E:DE1C,x` (instruction timer) | as is: 1 to 7FFFh at every commit (a block spawn sets 1, `$84:8514`, and a setup its first wait; a show sets its frames, which the importer holds to 1..7FFFh; `$84:85E0` decrements before it tests, so a 0 would wait 65,536 frames). A 0 is a harness defect |
| what it grows back as | `$1E17,x` (PLM respawn block) | bits 12-15 as one of the six reacting kinds (§9.1); the low bits are the whole look, which is the reaction's. Decoded for every running reaction whose script has a `Regrow`: the setup writes it at the start and only the draw block instruction reads it, so it holds for the reaction's whole life. Junk (the last occupant's) for the `$B3C1` shot blocks and the `revealed` scripts (`$84:CFA0`, `$CF60`, `$CF99` don't write it), which have no `Regrow` and never read it |
| a scroll reaction | `$1C37,x` = `$B703`, `$1DC7,x` (room argument: its scroll change list in bank `$8F`) | the list: byte pairs (screen index, value) up to a byte with bit 7 set; screen `(n mod w, n div w)` with `w` = `$07A9`; value 0 `Closed`, 1 `Short`, 2 `Open` |
| its touched | `$1E17,x` bit 15 (the trigger, set by `$84:B393`, which also moves `$1D27,x` past the sleep and sets the timer to 1) | set: touched. The scroll update (`$84:8B55`) clears it in the next pass, so only a paused frame leaves it set at a commit |
| other parts' reactions | any other `$1C37,x` | held |
| a hold until the run | `$1C37,x` = `$B62F` or `$B633` (nothing) or `$B6FF` (the scroll touch), whose list is a delete (`$84:AAE3`) | the place is held; only a paused frame leaves one at a commit, and the next pass deletes it |
| the room's screens | `$7E:CD20` | as the camera decodes them |

Not State: a sleeping scroll PLM's timer (its
sleep leaves the timer at 0, so it counts down from FFFFh and re-runs the sleep after 65,536
frames, which changes nothing); `$1CD7,x` (the pre-instruction: an RTS for every reaction here);
`$7E:DE6C,x` (the draw instruction pointer, read only while drawing); `$1D77,x`, `$1DC7,x` and
`$7E:DF0C,x` for the block reactions (zeroed at spawn, never read); the BTS of `Air` and `Solid`
cells (kept, and read only once a step makes the cell a reacting kind or a stand-in again).

**RAM shape** (fields decoded as one word copied as-is): the wait, a frame count, which is what the
player sees as "how long until the next picture"; the look, the tile word's low 12 bits, which is
the picture the cell shows. Nothing narrower holds either.

The spec's enum orders are alphabetical, or spatial where stated, never the RAM codes': the kinds
against the block types (0, 3/4/7, 5, 8, Bh/Ch/Fh, Dh); the families `Bomb`, `Crumble`,
`PowerBomb`, `Shot`, `Speed`, `SuperMissile`; the ways `Down`, `Left`, `Look`, `Right`, `Up`
against `$0B02`'s 3, 0, Fh, 1, 2; the families a `Nothing` is met as, `Bomb`, `Crumble`, `Shot`,
against the block types Fh, Bh, Ch; the points top to bottom, `Top`, `Centre`, `Bottom`, against
`$1E73`'s 2, 1, 0; the hits `Beam`, `Bomb`, `Grapple`, `Missile`, `PowerBomb`, `SuperMissile`
against `$0C18`'s bits 8-11 (0, 5, none, 1, 3, 2).

## Inputs

| Input | RAM or source | Decode |
| --- | --- | --- |
| the frame's requests | one list, in the game's order: Samus's current state handler (`$90:E695`) runs the inside handling (`$94:9B60`), then the grapple's block collision (`$90:DCF8` → `$90:DD6F` → `$9B:C490` → `$94:A85B`), then the projectiles (`$90:DD00` → `$90:AECE`); the enemies run next (`$82:8B58`..`$82:8B69`); her movement and pose updates in the new state handler (`$90:E731`, the pose-change looks `$91:EB88` from `$90:E745` after her moves); the enemy projectiles; then the PLM handler (`$82:8B71`). Other parts' spawns in each phase take their places there (plants `$9A26`, quicksand `$9A86` inside; quicksand and stations among the touches). After the PLM handler come the enemy projectile / Samus and enemy projectile / projectile collisions (`$82:8B7E`, `$8B82` → `$A0:9894`, `$A0:996C`), the enemy power bomb interaction (`$8B86` → `$A0:A306`) and the room's main ASM (`$82:8BA8` → `$8F:E8BD`): their spawns are seen at the commit, and come at the head of the next frame's list, in their order; no slot is freed between the PLM handler and the next frame's inside handling | built by the bridge from each domain's report, in that order |
| inside | samus-movement's model: its inside report, which the original makes in Samus block inside handling (`$94:9B60`), the point in `$1E73` (`$94:9B72` bottom, `$94:9BA4` centre, `$94:9BD9` top); stand-ins followed (`$94:9B40` → `$9411`, `$9447`) | the point is carried by samus-movement's `TouchedCells` receipt |
| touch | samus-movement's model: `TouchedCells`, with the collision direction `$0B02` low nybble (0 left, 1 right, 2 up, 3 down) set by the move (`$94:8355`..`$94:8470`) and Fh by the wall-jump test (`$94:9683`) and the pose-change looks (`$94:96E9`) | `Look` is Fh |
| how she moves | dashing: speed boosting, `$0B3E & 0F00h = 0400h`; shinesparking: pose `$0A1C` in C9h..CEh; screw attacking: pose 81h or 82h | the three `bool`s, from the record until their domains exist |
| hit | W1's model, when it exists (the projectiles are handled in Samus's current state handler `$90:E6C0`, after the inside handling `$90:E6BC` and before her movement, which runs in the new state handler `$90:E731`, so hits come before her touches): the block shot reactions (`$94:A1B5`, `$94:A1D6`, through `$A175`/`$A195`), the bomb's five cells (`$94:9CF4`: the cell, above, right, left, below) and the power bomb's box edges (`$94:A06A`), each through Block bombed reaction `$94:A052`; S6's for the grapple (Block grapple reaction pointers `$94:A83B`: shootable `$9E55`/`$9E73`, bombable `$9FD6`/`$9FF4`, special air and block none) | the weapon from the projectile type `$0C18,x` bits 8-11 at `$0DDE`; `Grapple` from the grapple beam's collision (`$94:A85B`), which doesn't set `$0DDE` |
| another part's start | the other parts' models (until they exist, the harness copies their slots from N+1) | a place |
| the run paused | `$1C23` bit 15 clear at commit N+1: the PLM handler returns at once (`$84:85BA`); set and cleared by the room's loading and the door transition | `true` when clear |
| the room's placements | the room state's PLM population (bank `$8F`), spawned in order by Spawn room PLM (`$84:846A`) | `$B703` scroll (its list), `$B63B`/`$B63F` stand-in across with reach −1 (BTS FFh) and +1, `$B643`/`$B647` stand-in down with −1 and +1; any other ID another part's |

## The importer's mapping

The importer reads the ROM once and writes the reactions; it is the only code that knows these
layouts. importer.py is its observer-side version, for the integrator: at test time the
harness runs it on the player's ROM and gets the game's reactions in the spec's format (§2),
keyed by mark, as the model takes them. Nothing it writes is committed; the vectors' reactions
are invented (§The harness cases).

**Reactions, by PLM ID.** The family and the scripts' start come from the PLM's setup, which the
importer knows by address (these are code, so their content is the spec's arms; the importer only
names which family a setup is):

| Setup | Family | Whole look | First wait | PLMs |
| --- | --- | --- | --- | --- |
| `$CE37` | `Crumble` | `0BC` | 4 (`$84:CE5A`) | `$D044`..`$D060` |
| `$CDEA` | `Speed` | `0B6` | 1 | `$D030`..`$D040` |
| `$CE83` (touch), `$CEDA` (hit) | `Bomb` | `058` | 1 | `$D098`..`$D0B4`, `$D0B8`..`$D0D4` (same BTS, +20h) |
| `$CE6B` | `Shot` | `052` | 1 | `$D064`..`$D070` (they grow back) |
| `$B3C1` | `Shot` | none (keeps its look) | 1 | `$D074`..`$D080` |
| `$CF67` | `SuperMissile` | `09F` | 1 | `$D08C`, `$D090` |
| `$CF2E` | `PowerBomb` | `057` | 1 | `$D084`, `$D088` |

The `revealed` scripts: `$C91C` (power bomb blocks, set by `$84:CF60`), `$C922` (super missile
blocks, `$84:CF99`), and for the crumble and speed blocks the list of the bombed special PLM their
BTS names in `$94:9DA4` (`$CFFC`..`$D008` by shape, `$D024` for speed).

**Scripts, by instruction.** A list is read from the header's second word to its delete; a
`go to` is followed and its target inlined (the bomb blocks' `touched` lists jump into the shared
body), so a script never loops:

| Instruction | Step |
| --- | --- |
| `$8C7C`, `$8C10`, `$8C46` (queue sound, library 2, at most 1, 6, 3 queued), and the other libraries' | `Sound`: the sound by its library and number (`BlockCrumbles` 2:0Ah, "block crumbled"; `BlockBreaksOnContact` 2:06h, "block destroyed by contact damage"), the queue limit |
| a word below 8000h, then a draw instruction pointer | `Show`: the word is the frames; the draw instruction is the pattern |
| `$8B17`, `$8B05` (draw PLM block: the respawn block written back and drawn) | `Regrow` |
| `$86BC` (delete) | `End` |
| `$8724` (go to) | none: followed |

**Patterns, by draw instruction.** A header word (bit 15 a column, else a row; low byte the count),
that many level words, then either 0000h (the end) or a signed X and Y byte offset from the PLM's
block for the next header. Each level word gives a cell: its offset, its look (bits 0-11), and what
it becomes by its type: 0 `Air`; Bh `TouchBlock`, Ch `ShotBlock`, Fh `BombBlock`; 5
`StandInAcross`; Dh `StandInDown`. No list of this spec draws another type.

**Cells.** The importer types each cell's mark at the room's load, by its block type, after
refusing a cell some asker of which reads past its table's end (§The importer's scan):

| Type | Mark from |
| --- | --- |
| Bh, 3 (special) | BTS < 50h: `$94:9139`; 80h..8Fh the area's table through `$94:92E9` (Brinstar 82h..85h speed blocks). `$B6FF` → `Scroll`; `$B62F`, `$B633`, `$B653`..`$B65B` → `Nothing` met as `Crumble`; a reaction's PLM → that reaction; any other PLM → `Other`, met as `Crumble` for a special block whose blast reads `$B62F` (the bombed table `$94:9DA4`, past its 16 entries for BTS 10h..4Fh, or the area's through `$94:9E44`: the stations' accesses 47h..4Ch, the save station's 4Dh, Norfair's chozo hand 83h). Special air with BTS 80h..8Fh also has an inside reaction, from the area's inside table (`$94:9B06`): `$B62F` or `$B653`..`$B65B` → she holds a place when inside it; any other PLM is another part's (plants `$B6CB`/`$B6CF`, quicksand `$B713`.., ice `$B70F`), which reaches this part as that part's request. Special air below 50h has no inside spawn but the scroll cell's (46h, centre only, `$94:9956`) and part 4's treadmills (8..Bh) |
| Ch, 4 (shootable) | `$94:9EA6` for BTS < 50h (0..Bh the shot, power bomb and super missile blocks; 40h..4Fh doors and gates, part 2; 45h items); Ch 80h..87h the area's table (`$94:9FC6`, all `$B62F`); `$B62F` → `Nothing` met as `Shot`; 4 with BTS ≥ 80h → `Inert` (`$94:9E5C`: no spawn, carry clear) |
| Fh, 7 (bombable) | BTS < 10h: `$94:936B` (touch) and `$94:A012` (hit), the same block's two PLMs, `$B62F` for 8..Fh → `Nothing` met as `Bomb`; BTS ≥ 80h → `Inert` (`$94:9348`, `$94:9FF4`: solid to her and her weapons, or air for type 7, with no spawn) |
| 5, Dh | the reach, BTS signed |

**Admission.** The first wait and every show hold are in 1..7FFFh. Zero first wait would
take 65,536 decrements, and a show word at 8000h or above decodes as an instruction. Test first
waits of 0, 1, 7FFFh and 8000h with invented source words. Preserve the leading sound check
for a bomb block's broken list. A `Regrow` requires a whole look. Keep the source address
map outside the program, including aliases for followed jumps.

**Native import witness.** Call the Rust importer on the pinned player ROM and run the shared
block model with the returned program for a regrowing crumble block. Use a constructed room
and a marked cell. A downward touch allocates its place, then the starting frame spends
the first wait's first frame. Carry that state across cuts until the sound and first show,
then until regrow and free. The independent source walk sees ten events over 51 turns,
counting the start as turn 1. The sound and first show land on turn 4. Regrow lands on turn
50 and retirement on turn 51. Compare the complete written cell, ordered writes and draw
looks, holds, sound and slot retirement against the source and the corresponding recorded
edges R1, R6, R13 and R16. Use the model's normal frame entry point for the whole sequence.
An empty or stationary program must differ. The witness requires the pinned ROM fixture.
It owns the importer-to-model seam. The indexed blocks/missing-requests case continues
to name the missing production request stream.

**Look witness.** A source pattern header starts a line, with the direction and offset above.
Emit one ordered write and look slot per level word. An invented pattern with an Across line
and a Down line distinguishes retained grouping from one-cell lines. Compare baseline and
replacement runs for equal written positions, line origins, directions, holds, signals, kinds
and carried marks, with the two replacement looks changed. Reject a look for an absent slot.
The constructed C-pattern-replaced-looks checks cell writes and the wait independently of
the native ROM. No pack loader is needed for these checks.

## The importer's scan

scan_rooms.py walks every room the doors reach from the landing site and from Ceres (261 rooms,
322 states), decompresses each state's level data, adds the scroll PLMs' cells and the cells the
other parts' placements write when the room starts, and for each reacting cell (types 3, 4, 7,
Bh, Ch, Fh) reads the reaction each asker gives it from the tables: her touch
(`$94:9139`/`$92E9`, `$936B`), her inside points (`$9966`, `$9B06`), a shot (`$A175`), a blast
(`$A032`) and the grapple (`$A83B`). 5,807 cells in 166 combinations of type, BTS and area.

- **Placements' writes** (through `$84:82B4`, by PLM ID): the map station `$B6D3` (`$84:B1AD`,
  `$B1BA`: B047 one cell right, B048 two left, while its area's map isn't taken), the energy
  station `$B6DF` (`$84:B233`, `$B23E`: B049 right, B04A left), the missile station `$B6EB`
  (`$84:B25B`, `$B266`: B04B, B04C), the save station `$B76F` (`$84:B5F1`: B04D on its cell) and the
  chozo hand in Bomb Torizo's room `$D6EA` (`$84:D619`: B080 on its cell, once the boss is dead).
  49 cells in 33 rooms are the stations' and save stations' (`Other` met as `Crumble`); the 2 in
  Bomb Torizo's room read `$B62F` to every asker (`Nothing` met as `Crumble`). Norfair's chozo
  hand `$D6D6`, which the chozo statue enemy spawns (`$AA:E79B`), writes B083 while the room runs
  (its wait, `$84:D15C`, once that cell is plain air): asked apart, `Other` met as `Crumble`
  (touch `$D6DA`, blast `$B62F`). The other immediate writes of a reacting class through
  `$84:82B4` are the scroll PLMs' (`$84:B374`, `$B385`), shootable 40h..4Fh (doors, gates and
  items, whose askers all read one PLM: `Other`), and C000 at `$84:D11A` (PLM `$D127`, which no
  room places).
- **Rooms no door reaches:** the unused room `$8F:B3E1` (Norfair) and the debug room `$8F:E82C`
  (area 7) are outside the 261. `scan_rooms.py unreached` asks their cells apart: no askers
  disagree and none is refused; the debug room holds every family, the shootable 08h block (a
  power bomb block that grows back) that no other room has among them.
- **Past a table's end:** the importer refuses them
  (`docs/behaviours/research/world/world-blocks.gaps.md`,
  "Reacting cells whose
  tables end before their mark"), and no cell of the game is refused: special BTS 50h..7Fh (the
  touch table and the inside jump table have 80 entries; past them the touch reads the area
  tables and the inside jumps into the PLM table as code) and 90h and up (16 per area); a special
  block's BTS 1Ah..1Dh (past the bombed table's 16 entries, Brinstar's `D024`, a speed block's
  reveal) and 50h..7Fh (pointers and code), and 88h and up (8 per area: Crateria 8Ah..8Dh read
  Brinstar's `D024`); shootable 50h..7Fh, and the shootable block's 88h and up; bombable 10h..7Fh
  (into `$938B`'s code and `$A032`). A special block's BTS 10h..19h and 1Eh..4Fh also read past
  the bombed table, but read `$B62F` there, and the importer types them: the blast meets them as
  crumble blocks. The stations' and save stations' cells are such cells.
- **Askers that disagree** in the game's rooms: 10 combinations, 2,964 cells, all special air whose
  touch and inside reactions differ, and none of them this part's to answer twice:
  - Wrecked Ship BTS 08h, 09h (370 cells, 5 rooms): touch `$B62F` (`Nothing` met as `Crumble`),
    inside the treadmills (part 4; no place);
  - Brinstar 80h, 81h (14 cells, 3 rooms): touch `$B633` (`Nothing`), inside the plants `$B6CB`,
    `$B6CF` (part 3; its start takes a place, as another part's request);
  - Maridia 80h..85h (2,580 cells): touch and inside both part 4's quicksand.
- **Inside a cell that holds a place:** no cell of the game (no special air at BTS 80h and up
  whose inside table gives `$B62F` or `$B653`..`$B65B`); the arm stands for a custom room. The
  tables would give one to a Brinstar speed block placed as special air (BTS 82h..85h: the touch
  table `$94:91F9` a speed block, the inside table `$94:9A26` `$B62F`), which no room has
  (C-inside-any-mark).
  `Inert`: no cell of the game either.
- **Content:** no `Show` outside 1..7FFFh, every bomb block's broken list begins with a sound, and
  no reacting cell's patterns reach past its room's edge (1,866 reacting cells of this part's
  reactions over the states, and 237 in the two rooms no door reaches: `scan_rooms.py content
  unreached`).
- **Scroll cells:** 265, each with its scroll PLM.

Reveal lists draw `Block` on a cell whose type is already the family's, so a cell's class never
changes between its family's class and air or solid: the mark typed at load stays right.

**What asks a cell's PLM** (why `Nothing` carries a family): her touch spawns through the Samus
block collision reactions (`$94:94D5`/`$94:94F5`) for special and bombable cells, block and air,
never for shootable ones (solid by body, `$94:8F49`); a beam or missile through the shot reaction
pointers (`$94:A175`/`$94:A195`) for shootable and bombable cells, block and air, never for special
ones (`$94:9D5B`/`$94:9D59`); a bomb's or a power bomb's blast through the bombed reaction pointers
(`$94:A032`) for shootable and bombable cells and special blocks, never special air (`$94:9D59`);
the grapple through the grapple reaction pointers (`$94:A83B`) for shootable and bombable cells,
never special ones (`$94:A7C9`, `$94:A7CD`); her inside points through the inside reaction pointers
(`$94:9B40`) for special air only.
`$B62F` (setup `$84:B3CF`, an RTS) and `$B633` (`$84:B3D0`, CLC) both leave the carry clear and
delete themselves at the next pass (`$84:AAE3`), so they hold a place until it and answer air.
`$B637` (SEC) is unused.

## Sources per entry

| Entry | Source |
| --- | --- |
| Places | Spawn PLM (to current block index) `$84:84E7` (free slot from 4Eh down, `$84:84ED`..`$84:84F7`; none: return, carry unchanged); the setups that delete themselves (`STA $1C37,y` = 0 in `$CE37`, `$CDEA`, `$CE83`, `$CEDA`, `$CF2E`, `$CF67`, `$CFA0`) |
| TheScriptsRun | the shared steps: §The shared programs; PLM handler `$84:85B4` (slots 4Eh down to 0; paused while `$1C23` bit 15 is clear, `$84:85BA`), Process PLM `$84:85DA` (timer decrement `$84:85E0`, instruction loop `$84:85EE`, draw `$84:85FD`..`$84:861A`), sleep and delete `$84:86B4`, `$84:86BC`; Game state 8 `$82:8B44` (the PLM handler after Samus's handlers and the projectiles, `$82:8B71`) |
| PatternCells* | Process PLM draw instruction `$84:861E` (row and column loops, `$84:8664` offsets); the BTS is never written by a draw |
| Regrowing | draw PLM block `$84:8B17`/`$84:8B05` (`$1E17` written back, timer 1, `$84:8B34`); the respawn block `[block] & F000h | tile` in each setup (`$84:CE49`, `$84:CE25`, `$84:CE72`, `$84:CEC8`, `$84:CF4F`, `$84:CF88`) |
| RoomStart | Spawn room PLM `$84:846A`; extension setups `$84:B33A`..`$84:B35B` (write block and BTS `$84:82B4`, delete `$84:B333`); scroll PLM setup `$84:B371` (`3046h`: special air, BTS 46h, the tile kept by `$84:82B4`; skip the debug draw `$84:B366`) |
| ScrollCells | special air collision `$94:906F`/`$94:909D` and special block collision `$94:90CB`/`$94:9102` (BTS 46h → `$B6FF`); inside reaction `$94:9956` (centre only); the list's pairs written in order, `$84:8B68`..`$8B77`; scroll block touch setup `$84:B393` (search by block index `$84:B39D`, triggered flag `$84:B3A8`, `$1D27` += 2, timer 1; the hang `$84:B3A6`); scroll PLM list `$84:AF86`, process air scroll update `$84:8B55` |
| CrumbleBlocks | special block collision `$94:90CB`/`$94:9102` → `$94:9139` BTS 0..7; setup `$84:CE37` (`$0B02` = 3) |
| SpeedBlocks | `$94:9139` BTS Eh/Fh, Brinstar 82h..85h (`$94:91F9`); setup `$84:CDEA` |
| BombBlocks | bombable collision `$94:932D`/`$94:934C`, `$94:92F9`/`$94:9313` → `$94:936B`, setup `$84:CE83`; bombable shot/bombed/grappled reaction `$94:9FF4`/`$94:9FD6` → `$94:A012`, setup `$84:CEDA` (bomb: `$1D27` += 3 past the list's sound, `$84:CF0C`; the grapple reads a stale `$0DDE`, the domain gap notes) |
| ShotBlocks | shootable shot/bombed/grappled reaction `$94:9E73`/`$94:9E55` → `$94:9EA6` BTS 0..7; setups `$84:B3C1`, `$84:CE6B` (no weapon test, so the grapple breaks them too, `$94:A83B`) |
| SuperMissileBlocks | `$94:9EA6` BTS Ah/Bh; setup `$84:CF67` |
| PowerBombBlocks | `$94:9EA6` BTS 8/9; setup `$84:CF2E` |
| BombsReveal | Block bombed reaction pointers `$94:A032` (special block → `$94:9D71`, `$94:9DA4`); setup `$84:CFA0`; the lists `$84:C8EC`..`$84:C8FE`, `$84:C928` |
| BlocksMarkedNothing | `$B62F`, `$B633`, `$B653`..`$B65B`, `$84:B3CF`, `$84:B3D0`, `$84:AAE3`; the reaction pointers above (§The importer's mapping, what asks a cell's PLM); the PLM tables' `$B62F` entries (`$94:9139`, `$94:9DA4`, `$94:9EA6`, `$94:936B`, `$94:A012`); inside, special air `$94:9B16` (BTS 80h and up, the area's inside table `$94:9A06`..`$9AE6`) at each point (`$94:9B72`, `$9BA4`, `$9BD9`); `Inert`, `$94:9E5C`, `$94:9348`, `$94:9FF4`; `Other` met as `Crumble`, the bombed reaction `$94:9D71` reading `$9DA4 + 2 × BTS` past its 16 entries (`$9E32`..`$9E3E` for 47h..4Dh, all `$B62F`) or the area's table, on the cells the stations' setups write (§The importer's scan); her touch of an `Other` cell spawns its part's PLM, whose setup gives her answer |
| AnswersToHerMotion | the carries of the setups above and of the collision routines (`$94:90E1`, `$94:9343`, `$94:906F`'s `CLC`, `$94:92F9`'s `CLC`), Samus block collision reaction pointers `$94:94D5`/`$94:94F5`; `$B62F`'s setup `$84:B3CF` (an RTS: carry from `$84:8500`'s `ASL`, clear) |
| FullPlacesLetHerThrough | `$84:84F9` returns without touching the carry, which the `ASL` before the spawn cleared (`$94:90D8`, `$94:9339`), so `$94:90E1`'s `BCC` lets her through |
| WhatTheScreenRedraws | Draw PLM `$84:8DAA` from `$84:861A` and `$84:8B50` only; the setups write level data without drawing |
| Sounds | the queue sound instructions `$84:8C10`, `$84:8C46`, `$84:8C7C` (`$80:90CB`, `$80:90B7`, `$80:90C1`) |

**Boost sampled at a movement query.** Both setups test the live word
`$0B3E & 0F00h = 0400h`. They never read the ordinary momentum flag `$0B3C`
or the extra run speed. The shinespark poses are independently accepted by both.
The two active screw attack poses are independently accepted by the bomb setup.
The initial reaction also depends on a free place, as `FullPlacesLetHerThrough`
describes. A bomb or power bomb hit uses the separate hit setup.

Ordinary travel and its wall-jump look run under `$90:E731`, before animation at
`$90:E73B` can advance the boost stage. The later aim look (`$91:EB48`), pose-fit
looks (`$91:FDAE`) and shrink look (`$91:ECDA`) run under the pose update at
`$90:E745`. Each reaches the same block reaction tables. A pose fit can already
have the proposed pose when its look touches. A wall stop at `$90:E5E9` or an
earlier action can cancel boost before a subsequent question. A later pose
command can cancel it after a look. The shinespark windup independently sets
the stage to 4 at `$90:D00F`.

In `chain-any-0001-DF45` local cut 231 (movie cut 8769), the unequipped run
sets the momentum flag. The original's horizontal movement span and
after-animation aim span both see boost stage 0. The flag is cleared again
before the cut returns. In `samus-shinespark-left` local cut 51, ordinary travel
sees stage 3 and animation reaches stage 4. In a private variation of that
row, Samus releases the direction while holding Run. On the same cut the aim
look queries at stage 4 and the later let-go clears it, leaving stage 0 at the
end. These traces verify the sites' timing. They do not claim a breakable
block was touched at any of those queried cells.

`cleanroom mirror` finds 1 of 18 entries (5 %) single-routine, `PatternCells`, marked *: its
content is the draw routine's, which the format names by what each cell becomes.

## Findings behind the spec's choices

- **The places' numbers** (for the adversary). The spec numbers the places 0 to 39 and starts a
  reaction in the highest free one because that is what can be seen: 40 at once and no more
  (`FullPlacesLetHerThrough`), and the run's order, which orders the written cells (the tile
  encoder's queue) and decides between two scroll cells naming one screen (C-scroll-order). The
  number is the slot index halved, not the slot's byte offset, and nothing in the spec indexes by
  it.
- **Lag cuts.** In chain-0232's power bomb blast the game lags every other frame: the PLM pass of
  a frame runs in the interval of a record whose NMI is a lag NMI (`$05B6` unchanged), and the
  frame commits at the next record. The harness pairs commits (records where `$05B6` moved), with
  the lag records' cell changes folded in. Pairing records by `$05B6` + 1 alone compares a
  mid-frame State and fails 14 frames.
- **Full places.** With no free slot `$84:84E7` returns with the carry as the caller left it. Every
  special and bombable block caller has just done `ASL` on the BTS (high byte 0), so the carry is
  clear and the block is air to her. Constructed only; no record fills the places.
- **The bomb's silent break.** `$CEDA` skips the list's first three bytes for a bomb and not for a
  power bomb; every bomb block's list begins with a three-byte queue sound, so the spec says it by
  behaviour, "without its leading `Sound` step, if it has one", and the importer refuses a list
  that doesn't begin with one. A separate `bombed` script would add a script name the importer
  writes; the rule adds none.
- **The grapple.** The grapple beam's block collision asks shootable and bombable cells by the same
  routines as a shot (`$94:A83B`), so a shot block breaks under it (`$CE6B`, `$B3C1` test no
  weapon) and a cell marked `Nothing` met as `Shot` or `Bomb` holds a place. The bomb, super
  missile and power bomb setups read `$0DDE`, the last projectile handled, which a grapple hit
  doesn't set (`docs/behaviours/research/world/world-blocks.gaps.md`). Special cells don't answer
  it.
- **A scroll touch on a paused frame.** `$84:B393` sets the trigger and moves the list past its
  sleep at the touch; the update runs only in the next pass, which a paused frame skips, so the
  touch is State there (`C-scroll-paused`, `C-scroll-after-pause`). Each further touch still
  spawns `$B6FF`, a hold until the run. No paused frame of the 44 rows touches one.
- **Inside cells.** `$94:9B16` spawns from the area's inside table for special air with BTS 80h and
  up at each point she is inside, before her weapons and her touches, so a hold there pushes a
  crumble touched in the same frame one place down. The game's rooms have none that holds a place
  (§The importer's scan); the plants and the quicksand there are parts 3's and 4's.
- **The regrown look.** Every setup stores the respawn block as the block's type with a fixed tile
  and no flips (`ORA #$0058` and the like over `AND #$F000`, so bits 10 and 11 are clear). r04's
  bridge (tile 16Ah) grows back as 0BCh (r04:110, 159): hidden crumble blocks show themselves after
  one cycle. So the spec gives a reaction's whole look as a picture, with no flip, and its
  `Regrow` restores it as one.
- **The remembered kind.** `$1E17,x` is written once, by the setup, and read by the draw block
  instruction (`$84:8B17`/`$8B05`) without being cleared, so a second `Regrow` in a script would
  grow back the same kind. The spec states it as kept while the reaction runs, and the vectors and
  the harness give it for every running reaction whose script has a `Regrow`, before and after the
  step; no list of the game has two.
- **A bomb on a super missile or power bomb block that is air to her.** The bombed reaction
  pointers ask shootable air as they ask a shootable block (`$94:A032` type 4 → `$9E55`, `$9EA6`),
  and the bomb branches (`$84:CF60`, `$CF99`) set the revealed list with no test of the block's
  type. The lists draw `C057` and `C09F` (`$84:A4E7`, `$A4ED`), a shootable block, so the air
  becomes a block at the show (C-super-air-by-bomb, C-pb-air-by-bomb). A speed block that is air
  to her is special air, which the blast never asks (`$9D59`, C-reveal-speed-air).
- **The shootable blocks and her touch.** Her touch never asks a shootable cell's PLM (solid by
  body, `$94:8F49`), so the way, her motion and the full places change nothing
  (C-shot-touch-look, C-shot-touch-full).
- **Inside, whatever the mark.** `$94:9B16` reads only the cell's BTS: below 80h its jump table
  (`$9966`: 46h the scroll cell's centre, 8..Bh the treadmills), from 80h the area's inside table
  (`$9B06`). Her touch, a shot, a blast and the grapple read their own tables, so whether she holds
  a place inside a cell doesn't depend on the mark they give it: a cell marked `Other`, `Inert` or
  with a reaction whose inside table gives `$B62F` holds one (C-other, C-inside-any-mark). No cell of the game holds one (§The importer's scan).
- **A scroll cell's inside.** The scroll PLM's setup writes `3046h` through `$84:82B4`, which keeps
  the tile and replaces the BTS, so a placed scroll cell's inside is the scroll's centre (46h)
  whatever its BTS was, and never a hold: the two can't meet on one cell. The spec says it by the
  room's start (C-room-scroll-over-hold).
- **A scroll list's order.** The update writes each pair of the list in turn (`$84:8B68`..`$8B77`),
  so a screen a list names twice takes its later value (C-scroll-list-order).
- **Inside a cell that holds a place, as a block.** The inside reaction pointers (`$94:9B40`) ask
  special air only; a `Show` of `Block` can make such a cell a special block keeping its BTS, and
  then she holds no place there (C-nothing-block-holds-none).
- **A mark that names no reaction.** The importer types every reacting cell's PLM as a reaction,
  `Nothing`, `Scroll`, `Inert` or `Other` (§The importer's mapping, cells), so the game's content
  has none; the spec leaves one to the room's loading, which refuses it (R2), and the vector file's
  reader refuses a reaction name with no table.
- **Requests past the room's edge.** The spec says every request names a cell of the room, and
  leaves what an asker meets past the edge to her motion and her weapons, whose domains own it; the
  model's answer for a cell outside the room is then never asked.
- **Another part's place.** The other parts' PLMs end by their own instructions; this part only
  sees their slots held (the harness copies them from N+1). Reporting the place a start took and
  freeing it is part 2's (the doors' caps), with the PLMs that need it.
- **The crumble's first wait.** `$CE37` sets the timer to 4 at the spawn, before the frame's pass,
  so the first step runs on the third frame after the touch (r04:110 → 113).
- **The look's touches.** The wall-jump test and the pose-change looks set the direction Fh, so the
  crumble (and the stations, quicksand: other parts) refuse them, while the speed block, the bomb
  block and the scroll trigger don't test the direction.
- **Two touches of one scroll cell in a frame.** The flag test at `$84:B3A8` is what stops a second
  `$1D27` += 2, which would skip the update; so the spec states "touched" as a state, changed once.
- **The scroll cell's re-write.** `$8B55` rewrites the block's type as special air, which changes
  nothing in vanilla (the cell never stops being special air); not an arm.
- **Reactions paused.** While `$1C23` is clear the pass doesn't run, but touches still spawn: in
  terrain-quicksand 420-422 the quicksand's touch PLMs (part 4) pile up in 39 of the 40 slots, at
  423-455 the hits show three spawns a frame refused (`$84:84F9`), and the first pass after deletes
  them all. The spec states it as an input, the run paused (`TheScriptsRun`); who pauses it, and
  when, is the room's start's and the doors' (R1, R2). No paused frame of the 44 rows has a
  reaction of this part running, so the arm is checked by C-run-paused alone.
- **Weapons before her moves.** The hits put a frame's weapon starts before her touches: in
  item-charge-beam 121 the power bomb's blast starts the bomb block (`$84:CEDA`, line 70) before her
  move touches a scroll cell (`$84:B393`, line 142), so the bomb block takes the higher place
  (item-charge-beam:122). The game handles projectiles in Samus's current state handler (`$90:E6C0`) and moves her
  in the new state handler (`$90:E731`), after the enemies (`$82:8B58`..`$82:8B69`). The first
  version of the spec had her touches first.
- **A scroll touch every frame.** The trigger `$84:B3AD` fires on every frame she touches a scroll
  cell (area-brinstar 92 to 123, one or two a frame), not only when the screens change: the update
  rewrites screens that already have their kinds. A second touch of a touched reaction in the frame
  runs `$84:B393` and skips the trigger (79 times).
- **Movement-derived scroll receipts.** Locked `area-brinstar` cuts 92 and 391
  each hit the scroll setup twice with no centre-dispatch hit. Each cut writes
  one change at screen-run position 13 (zero based), Closed to Open and Open to
  Closed respectively. The locked `item-charge-beam` cuts 141 and 816 each hit
  the centre dispatch and scroll setup once, with the affected kinds already in
  force. The ordinary game's block pass follows the movement handler and
  precedes the camera (`$82:8B69`, `$82:8B71`, `$82:8B8A`). The disabled
  pass returns independently of that camera call (`$84:85BA`).
- **Paused controls.** Neither of those Brinstar rows reaches a paused
  same-room ordinary work cut. Native X-Ray disables and enables the block
  pass separately (`$91:E235`, `$91:E347`); its entry and exit remain their
  own scope. Supply the constructed room's block opportunity explicitly. A
  selected turn with the block pass held still accepts the player receipts,
  and `RL-scroll-cell-held` supplies a separate camera sample. A Flow mode
  that withholds play sends no such turn.

- **A scroll cell with no scroll PLM.** The touch's search for the scroll PLM on its block finds
  none and loops for ever (`$84:B3A6`). No room of the game has one (§The importer's scan), so the
  spec leaves it to the room's loading, which refuses such a room
  (`docs/behaviours/research/world/world-blocks.gaps.md`, "A scroll
  cell with no scroll reaction").
- **Patterns past the room's edge** carry onto the next or the previous row (the draw adds 2 per
  cell to the block index), or write outside the room past its top or bottom; no block of the game
  sits there (§The importer's scan). The spec states patterns in cells, and the room's loading
  refuses such a room (`docs/behaviours/research/world/world-blocks.gaps.md`, "Patterns past the
  room's edge").
- **The names.** A pattern cell of type Bh, Ch or Fh becomes the family's block whatever the
  cell was, special air or shootable air included (`$84:861E` writes the level word as it is), so
  the format calls it `Block`, the kind it becomes. The cells a step reports are every cell
  `$84:861E` or `$84:8B17`/`$8B05` writes, each queued for the screen through Draw PLM
  (`$84:8DAA`) whether or not its word changed, so the output and the vector key are `written`;
  the tile encoder (E2) draws the ones in view.
- **The switches.** The rules' rows (spec §2) are what the model's `Rules` holds: per family,
  which touches start it and what each hit does (the collision and shot, bombed and grappled
  reaction pointers, `$94:94D5`/`$94F5`, `$94:A175`/`$A195`, `$94:A032`, `$94:A83B`, through the
  family's setup), and per family a cell marked `Nothing` is met as, the same for `$B62F`. Each of
  the 8 entries that states one of those rows (`CrumbleBlocks`, `SpeedBlocks`, `BombBlocks`,
  `ShotBlocks`, `SuperMissileBlocks`, `PowerBombBlocks`, `BombsReveal`, `BlocksMarkedNothing`)
  is `switch: parameter` (MODEL §3: a value in `Rules`, the reference profile the vanilla one).
  The others are code with no row: the places, the run, the patterns, growing back, the room's
  start, the scroll cells, the answers (which follow from the rows and the places), the full
  places and the outputs.
  A vector's `rules` table gives the rows it changes, by the vector file's names for them; the
  harness builds `Rules` from the reference rows with those replaced, field by field, and runs
  that vector at them. `tools/cleanroom/adjusted_rule_owners/world-blocks.toml` names the entry
  that owns each row.
- **A `Show` of 0 frames** waits 65,536 frames (`$84:85E0` decrements first); the spec allows 1 to
  32,767 and the importer refuses the rest. So no commit holds a wait of 0, and the spec's wait is
  1 to 32,767.

## The other parts' cell writers

During play only PLMs write the room's cells. Outside bank `$84` the level is written by the
room's load (`$82:E7D3`, `$82:EA73`: a room change, which the harness skips) and the intro's
cinematics (`$8B:AEB8`, `$8B:AF6C`: not game state 8); the enemies and bosses read it and spawn
PLMs to change it. The writers' table is every PLM of bank `$84` outside this part that writes
a cell other than its own, with the cells it writes as `(dx, dy)` from its own cell (`$1C87,x`)
at that frame, x rightward and y downward. Every other PLM, the items' included, writes only its
own cell, or none.

It comes from the draw instructions (`$84:924D`..`$AADE`), each noted in the bank log with the
instruction lists and the PLMs that use it, read from the ROM (a PLM whose header names a list
another PLM's draws are noted under takes those draws too: the blue doors' closing caps
`$C8BA`..`$C8C6`); and from the setups and instructions that write through `$84:82B4`,
`$84:82D6` or `STA $7F0002,x`, read by hand. $TEMP/collab/blocks-spec/masks.py prints the draws'
cells by PLM; `mask_reach.py ROW...` reads the dumps.

The table's single source is
[writers.toml](../../../../crates/verify/src/replay/observation/world_blocks_writers.toml), which
records independent writer facts: each writer's PLMs, its cells as points and boxes from its own
cell (a box's ends both
included), what the 44 cached rows do with it (`writes`, `live` or `no`, from mask_reach.py)
and, for a writer left out, why. Its comments give each writer's account from the bank log.

Unused, placed by no room, and so not in the file (`x a..b, y c..d` is the box, both ends
included): `$B65F`, `$B663` (x 0, y −2..1), `$B667` (x 0, y 0..3), `$B6AB`,
`$B6AF`, `$B75B`, `$B75F` (x 0..12, y 0), `$B6F7` (x 0, y 0..1), `$B6FB` (x −1..0, y 0..1),
`$D6E2`, `$D6E6` (x −3..0, y 0..3), `$D700` (x −2..0, y 0..3), `$D708` (x 0..1, y 0..1).

**What the harness needs for them.** No cached row reaches any of the cases below, so today
each would fail loudly, as a false mismatch, never hide one. For a row that reaches them:

- **Mask forms beyond across × down from its own cell.** A writer's mask is a set of `(dx, dy)`
  from its own cell, negative offsets included, and for some a list of cells rather than a
  rectangle (`$B70B`, `$B6C3`, `$B6C7`, `$B6D7`, `$B6DB`, `$B6DF`, `$B6EB`, `$D6F8`, `$D6FC`).
- **Room-absolute cells.** `$D6D6` writes the room's cell (4, 8), and `$D6F8`/`$D6FC` the room's
  blocks B04h and B05h (block indices: the cell is `(i mod w, i div w)` with `w` = `$07A5`, the
  room's width in blocks), wherever the PLM sits. Mask them by room position while the PLM is live.
- **PLMs that move.** `$DB48`/`$DB56` (one row up, `$84:D7C3`/`$D7DA`) and `$BB30` (4 cells right,
  `$84:BB25`) change their own cell: mask their reach from their cell at N and from their cell at
  N+1.
- **Writers never in a slot at a commit.** A setup that writes and frees its own slot in the same
  call (PLM ID = 0) is never seen in the slots at N or N+1, so a mask keyed on the slots misses it.
  `$D6F2` is one: it makes its cell air, sets the screens (below) and spawns `$D6F8` at (17h, 1Dh),
  all in its setup; the other parts' collision setups may be others. Mask its cells on a frame
  whose watched hits show its setup (`$84:D620`, added to `watch.txt`'s list), or skip that frame
  by name
  ("another part's setup that frees its slot"). The cells `$D6F8` then writes are masked as a
  live PLM's.
- **The screens' other writers.** The harness compares the screens, and these set them too: the
  room's door ASM (`$8F`, at a room change, already skipped), the Wrecked Ship chozo (`$84:D646`
  in `$D6F2`'s setup, `$AA:E6F0`), Shaktool's room (`$84:B8B0`, `$B8DC`, PLM `$B8EB`), Botwoon's
  wall crumbling (`$B79B`, its instruction `$84:AB51`), Tourian's entrance statue (FX `$88:DB8A`)
  and the bosses' AI (Crocomire `$A4`, Kraid `$A7`, Mother Brain and the baby metroid `$A9`,
  Botwoon `$B3`). Mask the screens such a writer may set on a frame it runs, naming it (the PLM
  by `$1C37,x`, the boss by its enemy ID, the FX by its type), or skip the frame by name. No
  cached row's dumps hold `$B8EB` or `$B79B` (nor could they hold `$D6F2`), and the screens match
  on every compared frame of the 44 rows, boss-kraid-defeated's and boss-phantoon's included, so
  no row needs it today.

## The harness (for the integrator)

- **Frames:** every pair of consecutive commits (records where `$05B6` moved since the record
  before) of every row, with the cell changes of the lag records between them. Skipped, by name and
  never by outcome: game state other than 8 at either (`$0998`); `$05B6` not advanced by exactly
  one; a room change (`$079B`, or the level reloaded). A frame with the PLMs disabled at either
  commit (`$1C23` bit 15 clear) is run with the run paused when it is clear at N+1.
  Counted as a harness defect: a pair that doesn't decode, a scroll touch that finds no scroll PLM.
- **Decoded from commit N:** the State (§State): every occupied slot, the 2x2 cells at each slot's
  block, the screens.
- **Inputs:** one list of requests in the game's order (§Inputs): the cells she is inside, then
  her weapons' hits, then her touches, from samus-movement's model on the same frame (as the camera's
  harness takes `camera_from`) and W1's; her three `bool`s from N+1 (screw attacking: pose 81h or
  82h only); the run paused from `$1C23` at N+1. The other parts' starts aren't requests until
  their models exist: their slots are copied from N+1 (the masks below). Her weapons' hits from W1's model when it exists. Until then, and in this note's
  numbers, the observer's harness decides them from the watched instructions (harness_hits.py):
  each setup hit between the commits is matched, by family, to the slot that holds a new reaction
  of this part at N+1, which gives the start's cell (a crumble's touch, `Down`; a shot block's hit,
  a beam; a power bomb block's, a power bomb; a super missile block's, a super missile; a bomb
  block's, the weapon its branch names); a setup with no new slot is a refused start; each
  `$84:B393` is a scroll touch, the trigger after it says it is the reaction's first that frame,
  and its cell is the scroll reaction nearest her not yet touched; `$94:995E` before it makes it a
  centre's. A start no hit decides would be reported apart as unverified; over the 44 rows there
  is none. The cache's `hits.txt` carry the watch list of the scenes lane; the integrator needs
  `watch.txt`'s added to the cache recording (`--watch-pcs`) to decide the starts as here.
- **Reactions:** the game's, from the importer at test time (§The importer's mapping), never the
  vectors' invented ones. The harness cases (§The harness cases) are frames it must match.
- **Compared at N+1:** each place (empty, another part's, or its reaction, script, cell, next step
  and wait; what it grows back as, for every running reaction whose script has a `Regrow`, before
  and after it), the screens, and every cell of the room: its kind and look, and the mark of a
  reacting cell or a stand-in, given as the cells that differ from N's, so a stray write anywhere
  is a mismatch on every frame it happens.
- **Masks (fields, not frames):** the other parts' slots are held: their contents aren't compared,
  and a slot another part's reaction takes or frees between N and N+1 is copied from N+1
  (unverified), so the free slot a start takes is chosen as the original chose it. The cells
  another part's PLM sits on or writes at N or N+1 are masked by position, each naming the PLM
  (`$1C37,x`) that writes it, with the cells writers.toml gives it (§The other parts' cell
  writers; every other PLM, an item's included, masks its own cell). The cached rows reach the
  doors' caps, Bomb Torizo's door, the elevator platform and Phantoon's doors (its `writes`
  writers); the other writers are for a row that reaches them. The order of a frame's starts
  among the other parts' spawns isn't known from the record; one frame of the 786 (r06:538) has
  another part's slot change beside this spec's reactions, and matches.
- **Null model:** nothing changes: 183 of the 786 (the scroll touches already in force); 431 on
  cells and screens.
- **Per-behaviour attribution:** model.py's tags name what each frame did; gen.py's `ENTRIES`
  maps them to the spec's entries. Oracle-checked by these 44 rows: `Places`, `TheScriptsRun`
  (but its paused arm), `PatternCells`, `Regrowing`, `ScrollCells`, `CrumbleBlocks` (its start),
  `ShotBlocks`, `SuperMissileBlocks` (the super missile's start), `PowerBombBlocks` (the power
  bomb's start), `BombBlocks` (the blasts' starts, and with no vector the refusals); new since the
  32 rows: `SuperMissileBlocks` and `BombBlocks`. Vectors only: `SpeedBlocks`, `BombsReveal` (its
  start; its refusal is on record with no vector), `BlocksMarkedNothing`,
  `FullPlacesLetHerThrough`, `RoomStart`, `AnswersToHerMotion`, the grapple's arms, the paused
  scroll touch, the outputs.
- **Rows to cache** for the vectors-only entries: chain rows of the 100% route through the speed
  blocks of Crateria's and Brinstar's dash rooms, the bomb blocks of the Morph Ball's way out
  (screw attacked or dashed), hidden crumble blocks a bomb shows; the scenario lock's
  `special-beam-*`, `power-bomb-*` rows.
- **Free run:** from a seed commit, carry the cells and places forward, take only the inputs from
  the records (or the other domains' models); report the first differing frame per place and per
  cell. Re-seed at a room change.

## Drawing: what reaches the screen (§6, round #1011)

The spec's drawing entries (`LinesInView`, `OutOfViewEndsTheDraw`, `QueueLimits`, `DrawBuffer`,
`ShownAtTheFramesEnd`) come from Draw PLM (`$84:8DAA`), which every
`Show` (`$84:861A`) and `Regrow` (`$84:8B50`, a custom draw instruction of one block) calls, and
from the NMI's VRAM write table (`$80:8C83`). Game's old block path (`Clip::of`, `QUEUE_FULL`,
`QUEUE_FULL_FOR_SPLIT`), dead since 90739294b, was deleted in 51499492d; it modelled one
horizontal entry of one block, where the original draws every entry of a draw instruction, rows
and columns. #1021's integration brings these entries their first production caller.

### Sources per entry

| Entry | Source |
| --- | --- |
| LinesInView | Draw PLM: `$84:8DC5`..`$8DD6` (below the screen, both ways: `[$0915] / 10h + Fh < Y` returns); rows `$84:8DE6`..`$8E44` (above: `Y < [$0915] / 10h` returns; `$16 = ([$0911] + Fh) / 10h - 1`; skipped and truncated against `$16 + 11h`); columns `$84:901F`..`$9081` (`[$0911] / 10h <= X <= [$0911] / 10h + 10h`; skipped above, truncated at `[$0915] / 10h + 10h`). The comparisons are signed 16-bit (`BMI`/`BPL`); views and cells are below 8000h, so the spec states them as integers |
| OutOfViewEndsTheDraw | every refusal in Draw PLM is an `RTS` out of the routine (`$84:8DD6`, `$8E2F`, `$8E4F`/`$8E50`, `$8F2C`..`$8F2E`, `$903B`, `$908C`/`$908D`), so the entries after it (`$84:918E` next draw entry) are never reached. The level words were already written by Process PLM draw instruction (`$84:861E`) before the draw |
| QueueLimits | rows: `$0330 >= 1E0h` returns (`$84:8E47`); a row whose destination `& 1Fh` plus `2 × length - 1` passes 1Fh (`$84:8EA7`..`$8EB5`) needs `$0330 < E4h` (`$84:8EBA`) and takes four entries (`$0330 += 1Ch`, `$84:8F22`), otherwise two (`+= Eh`, `$84:8F3B`); columns: `$0330 >= F0h` returns (`$84:9084`), two entries (`$84:90A9`). A table entry is 7 bytes, so `$0330 = 7 × transfers`: 1E0h is reached at 69 (483), E4h at 33 (231), F0h at 35 (245); the spec's limits are the most transfers that still draw, 68, 32 and 34. The destination's low five bits are `2 × (X mod 16)` (both screens' bases, `$5000` and `$53E0`, and the 400h swap have zero low bits), so "crosses" is `X mod 16 + length > 16` in room columns, after the clip |
| DrawBuffer | `(200h - [$1C25]) / 8 < length` returns (`$84:8E51`, `$84:908E`); each block `$1C25 += 8` (`$84:8FB2`, `$84:9176`); PLM handler `STZ $1C25` (`$84:85BF`) after the PLMs-enabled test (`$84:85BA`), so a paused frame keeps it |
| ShownAtTheFramesEnd | the main loop ends every frame in Wait for NMI (`$80:8338`): it sets `$05B4` = 1 and spins until the NMI clears it (`$80:8343`). An NMI that finds `$05B4` set sends the write table (`$80:9599` → `$80:95D0` → `$80:8C83`, every entry in order) and clears `$0330` (`$80:8CC9`). A lag NMI (`$05B4` clear, `$80:9602`) can only come in the middle of a frame's work; that frame then finishes, waits, and the next NMI sends its entries, before the next PLM handler (`$82:8B71` → `$84:85BF STZ $1C25`) refills the buffer. So no run's draws wait past the next run, and the buffer is never overwritten before its entries are sent. The quarter order of `$7E:C6C8` (top halves then bottom halves for a row, `[$00],y`/`[$06],y`; left pairs then right pairs for a column) is the layout the write-table entries need, visible only through a lag that can't happen: the encoder's |

`cleanroom mirror`: the five entries share Draw PLM, but each also cites the NMI, the PLM handler or
Process PLM draw instruction, except `LinesInView` and `OutOfViewEndsTheDraw`, whose content is
Draw PLM's bounds and exits.

### RAM mapping

| Quantity | RAM | Decode |
| --- | --- | --- |
| the lines drawn | `$D0 + 7k` entries (size, source, destination) at the PLM handler's end (a watched hit at `$84:85D7`) | the entries whose source lies in `$7E:C6C8`..`$C8C7`; a line is its top halves' entry (a column's left halves'), and for a crossing row its continuation; its looks are the buffer's words read back through the tile table. Each entry belongs to the slot whose Process PLM wrote it: the slot's `$0330` range (its value before and after that Process PLM, from watched hits at the slot loop, `$84:85C5`..`$85D5`) holds its index `k`. Every line is compared, at its place: a slot of this domain's reaction gives the output, a slot of another part's reaction gives that place's input lines (the row below). Encoding beyond that (the bottom halves' entries, the 32-byte increment bit 15 of a column's destination) is the encoder's |
| the blocks drawn | `$1C25` (PLM draw tilemap bytes used) | ÷ 8, 0 when the PLM handler starts (`$84:85BF`) |
| the view | `$0911`, `$0915` (layer 1 X, Y position) at the commit before | as is |
| the other parts' transfers | `$0330` when the PLM handler starts (`$84:85B4`) | ÷ 7; from a watched hit, or the harness rebuilds it from the other parts' queued transfers. The parts that queue before it are the main enemy routine (`$82:8B65`) and the enemy projectiles (`$82:8B6D`); the HUD (`$80:9CAA`..`$9CC8`, from `$82:8BA0`) and the enemy BG2 tilemap (`$82:8B9C`) queue after it, so they never change a draw |
| the other parts' draws | the PLM handler processes every slot from 4Eh down to 0 in one pass (`$84:85C5`..`$85D5`), and every draw shares `$0330` and `$1C25`: another part's PLM draw (an item's Draw PLM every four frames, `$84:E07F`..`$E094`; the doors') goes through the same Draw PLM and its refusals (`$84:8E47`, `$8E51`, `$8EBA`, `$9084`, `$908E`), so its lines are weighed as this domain's are, at its slot | per slot whose PLM is another part's, from the entries its `$0330` range holds (as for the lines drawn): its lines are the entries with a source in `$7E:C6C8`..`$C8C7`, read back as above; its other transfers are the count of its other entries (an item's graphics, `$84:8764`; Bomb Torizo's crumbling chozo, `$84:87E5` in `$84:D368`, PLM `$D6EA`, 400h bytes to `$6E00`). Both queue the other transfer before the draw that follows in the same Process PLM, as the spec's place order states. A dropped line of another part's is not in the table; its kept lines serve as the input, since weighed again at the same place they are kept and drawn as they were |

The BG1 screen swap (`$091D & 100h`, `$84:8E7C`, `$84:8E94`) and the destinations (`$5000`,
`$53E0`, row `× 40h`) decide only where a line lands in VRAM: encoding, kept in game's tile
encoder (Jim's ruling on #995: where an entry lands in memory is encoding; overflow is behaviour).

**A kept row over three of the room's screens.** A kept row of 18 cells from a column ≡ 15 mod 16
crosses two screen edges (at `vx = 256`, columns 15 to 32). The original writes its continuation
entry as `length × 4 − entry 0 size` = 68 bytes to the other screen's row start
(`$84:8ECF`..`$8EF0`): 34 words into a 32-word row. The bottom halves' continuation does the same
one row down, so its last block's bottom halves land on the next block row's top halves at the
other screen's column 0 (on-screen cell (16, y + 1) at `vx = 256`). The encoder (E2) reproduces
it or lists it in the domain gap notes. No pattern of this domain reaches it: over the draw
instructions
`$84:924D`..`$AADE` (403, read back to back from the ROM by
$TEMP/collab/tile-queue-1011-obs/longest.py) the longest line is 22 cells, Kraid's spike
clear (`$84:93BF`, PLM `$B7BB`, the boss's part), and the next are 15 (Kraid's ceiling clear,
`$84:939D`) and 14 (the Wrecked Ship chozo's slope, `$84:9CC5`, `$84:9D0F`). Every line of 18 or
more is another part's.

### The harness cases

- **The records never reach a limit.** Over the 63 cached rows (40,889 records), `$0330` at a cut is
  at most 1Ch (4 transfers) and `$1C25` at most 68h (13 of 64 blocks). So `QueueLimits` and
  `DrawBuffer` are constructed only, and moving them out of game changes no replay case.
- **Lags.** 759 cuts in the 63 rows have block-draw entries waiting (a source in
  `$7E:C6C8`..`$C8C7`). At the next cut every one still has the draw buffer as it was, and VRAM
  holds the waiting words; in 16 of them `$05B6` advances by one (a lag, then the commit):
  chain-0232-D5A7 (frames 119→120, 125→126, …, its power bomb's blast), boss-kraid-defeated
  863→864 and boss-phantoon 1983→1984. In none did a later draw take a waiting line's place
  ($TEMP/collab/tile-queue-1011-obs/lagcheck.py, the adversary's check).
- **The clip per frame.** $TEMP/collab/tile-queue-1011-obs/recorded.py predicts the blocks a
  frame draws from the level words that changed in it, kept by `LinesInView` against the view at
  the commit before, and compares them with `[$1C25] / 8`. Over 1,779 frames that change at most
  64 level words or draw (room loads skipped by name, and draws of words that didn't change, which
  this proxy can't see): the model agrees on 1,668, a do-nothing model (no blocks drawn) on 1,161,
  and drawing every changed cell on 534. Every one of the 111 misses is a frame where a start
  changed a cell without drawing it (`WhatTheScreenRedraws`: a start's own change is dropped;
  the crumble bridges r04 and r06 account for most) or a draw of an unchanged word. The
  integrator's harness, with the patterns' lines from the importer, compares the drawn lines
  exactly: the top halves' entries in the write table at the PLM handler's end (a watched hit at
  `$84:85D7`), or the buffer's words against the looks, each attributed to its slot by the slot's
  `$0330` range (§RAM mapping). An item's or a door's entries feed that place's input and are
  compared at its place, so a room with a drawing item or door gives no false mismatch. The
  proxy above counts every slot's blocks; an item's redraw is among its draws of an unchanged
  word.
- **Importer.** A pattern's lines are its draw instruction's entries (§The importer's mapping,
  patterns): each header word gives the way (bit 15 a column) and the count, and the X and Y byte
  offsets before the next header give the next line's first cell. The existing patterns keep
  their cells in that order, so splitting them into lines changes no cell.

## The room's cells to her motion (§9, round #1021)

Round #1021 moves game's copy of these rules into the spec: `room_loading::blocks` and `block`
(what her motion meets of each level word), the PLM blocks `built` writes over the level (the
scroll and extension placements, already `RoomStart`'s), and `world.rs`'s `Boundary` past the
grid. Game's refusal of a room that places PLMs no part takes (`LoadFault::Plm`, items and the
PLMs no model runs) stays as the caller's typed Unsupported ([gaps](world-blocks.gaps.md)): it
decides nothing a player sees, it marks a scope with no producer. Game's `lets_through` for special
block BTS 45h is the item's: the touch spawns the item collision PLM (`$84:EEAB`), whose setup
answers carry clear, so she passes; that is W3's, which this domain hands the touch and the cell
(an `Other` answer). The camera lead `built` resets is world-camera's, and its screens and
doorways are #1022's.

### Sources per entry

| Entry | Source |
| --- | --- |
| WhatHerMotionMeets | Samus block collision reaction pointers `$94:94D5` (horizontal) and `$94:94F5` (vertical), by the level word's type: 0, 4, 6 `$8F47` (carry clear: she passes); 2 `$9018`/`$901A` (passes; its BTS routine is part 3's); 3 `$906F`/`$909D` and 7 `$92F9`/`$9313` (spawn their PLM, pass); 8, Ch, Eh `$8F49`/`$8F82` (carry set: solid, no spawn); Ah `$904B`/`$905D` (solid; its hurt is part 3's); Bh `$90CB`/`$9102` and Fh `$932D`/`$934C` (spawn the PLM of `$9139`/`$936B` or the area's, and pass on its carry clear: this domain's answer); 1 `$8FBB`/`$8FDA`; 9 `$938B`/`$93CE`; 5 `$9411`, Dh `$9447`. Just after the grapple lets her go, her motion reads other tables (`$94:82E1`, `$94:8301`): types 0 to 7 air (5 included, with no stand-in followed) except a slope, type 1, which is read by its shape (`$94:82A9`/`$82C5`), and 8 to Fh solid, so a door, Bh, Fh and Dh are solid there. That reading is weapons-projectiles' grapple's, out of this spec's scope (§8) |
| DoorCells | `$94:938B`/`$93CE`: the door's entry at `$8F:[$07B5] + (BTS & 7Fh) × 2`; a destination room header pointer (`$83:0000 + X`) of 8000h or more → carry clear and the passage starts (R1); below 8000h (an elevator's) → solid, and with her pose below 9 it also writes `$0E16` = 1 (`$94:93BD`, `$9400`), the elevator's signal: R1's (§8). A place past the list reads the word after it: `docs/behaviours/research/world/world-blocks.gaps.md`, "A door block whose place is past its room's door list" |
| SlopeCells | `$94:8FBB`/`$8FDA` and the post-grapple `$94:82A9`/`$82C5`: BTS & 1Fh below 5 → the square table `$94:8E54` (four bytes a shape, bit 7 solid, read at the shape's base plus the column bit plus twice the row bit, the bits flipped by BTS bits 6 and 7); 5 and up → the heights `$94:8B2B` (16 bytes a shape, & 1Fh) and the factor, the second word of `$94:8586`'s entry. BTS bit 5 is unread. The cap at 17 is samus-movement's representation of its `Slope` (heights of 17 and up act alike there) |
| StandIns | `$94:9411`: BTS 0 → carry clear (air); otherwise the block index plus the sign-extended BTS, a 16-bit add, so it runs on across a row's end; `$94:9447`: the index plus or minus the room width, BTS times. The cell at the new index then reacts as its own type (a chain) |
| PastTheEdges | `$94:9543` (and `$959E`, `$95F5`): the row, the boundary `>> 4`, low byte, times the room width's low byte (`$4202`/`$4203`, 8 by 8 bits), plus the column (the boundary `>> 4`, 0 to FFFh), then `ASL` into a 16-bit byte offset into `$7F:0002`: so the count wraps at 8000h cells. That is the span's first cell only: each later cell steps the offset in X from the one before, `INX INX` left to right (`$959E`, `$95E4`..`$95EC`), `DEX DEX` right to left (`$95F5`, `$9645`), and `CLC`, `ADC $07A5` twice down a column (`$9543`, `$958D`..`$9595`), so the count never starts again where x or y wraps (the adversary's finding 1 on #1021). The width's low byte (`$4203`) is the width for a room of 1 to 255 cells across, the spec's range. Down a column the second `ADC` takes the first's carry: a step whose first half passes FFFFh leaves an odd byte offset, a word that straddles two cells; the spec's count drops that carry (`docs/behaviours/research/world/world-blocks.gaps.md`, "A span that steps past the level's last word"). The level holds 3200h cells; past the room's `w × h` it holds what earlier rooms left, and past 3200h the BTS table and other memory, none of it the room's content: hence outside. The 48 rooms of the cached rows are at most 192 cells across and 192 down, so the low bytes are the room's whole size |
| DrawsByPlace | the PLM handler's one pass from slot 4Eh down (`$84:85C5`..`$85D5`): a slot is a place, and another part's draw is made by its own slot's Process PLM, so the original never gives two draws for one place or one for a place it doesn't hold. Refusing such a frame is the caller's contract (#1011's round gate, 3b) |
| RoomStart (screens) | [Room loading's screen history](world-room-loader.decode.md#screen-history-and-the-camera) gives the cold start, explicit table and preset sources. The retained run feeds the camera and a later preset. |

The reached contact's room cell follows the actual counted element of a movement span. The
producer must preserve that identity between the room answer and the reaction request. Looking
up the legacy geometric coordinate again can select a different cell after a span crosses its
coordinate wrap. `C-scroll-touch-across-wrap` keeps the two coordinates observable independently.
The original inside sample at `$94:9C1D` computes the room count from coordinates below
4,096 px. `C-scroll-centre-across-edge` stays within that range while crossing the room's
own right edge. The wider outside-coordinate and earlier-room memory limits stay in the gap notes.

### RAM mapping

| Quantity | RAM | Decode |
| --- | --- | --- |
| a cell's kind | the level word's type, `$7F:0002 + 2 × index`, bits 12 to 15 | 0 `Air`, 1 `Slope`, 2 `AirWithSpikes`, 3 `TouchAir`, 4 `ShotAir`, 5 `StandInAcross`, 6 `PlainAir`, 7 `BombAir`, 8 `Solid`, 9 `Door`, Ah `Spikes`, Bh `TouchBlock`, Ch `ShotBlock`, Dh `StandInDown`, Eh `GrappleBlock`, Fh `BombBlock` |
| a cell's look | the level word's bits 0 to 11 | as §1 |
| a cell's mark | the BTS, `$7F:6402 + index` | a door: its place, BTS & 7Fh (bit 7 unread here); a slope: shape BTS & 1Fh, across bit 6, down bit 7; a stand-in: its reach, BTS signed; a reacting kind: §The importer's mapping, cells |
| the room's doors | the door list, `$8F:[$07B5]` | per place, whether its entry's destination room header pointer is 8000h or more |
| the room's size | `$07A5` (width), `$07A7` (height), in cells | as is |
| the screens | `$7E:CD20`, 32h bytes | as world-camera's |

The kinds' names follow what acts on each, never the type's number. `PlainAir` is type 6, which
nothing in bank `$94` tells from type 0 (both go to `$8F47`, `$97D0` and the grapple's `$82A7`).

### The harness cases

The tools are in $TEMP/collab/world-blocks-1021-notes/tools (lean.py reads a cached row):

- **The kinds** (kinds.py). The 63 cached rows enter 48 rooms (by room and state header), of
  131,328 cells: type 0 48,599, 1 2,659, 2 22, 3 479, 5 144, 8 77,601, 9 550, Ah 283, Bh 147,
  Ch 173, Dh 342, Eh 237, Fh 92; none of type 4, 6 or 7. So no record shows her meet `PlainAir`,
  `ShotAir` or `BombAir`.
- **Standing** (standing.py). On the 11,993 frames she stands still on a cell's last pixel row
  with no vertical motion, a cell under her, across her width, stops her by §9 on 11,613 (stand-ins
  followed, a door counted as stopping her); a do-nothing model (every cell air) on none. The 380
  others (miss.py): 312 with air in her row and under it (airborne frames the filter takes: the
  grapple, a shinespark's wind-up, a jump's top), 56 with no columns (a record with her width 0),
  12 in quicksand (`TouchAir`, part 4's: she sinks).
- **Game's table** is the recorded check of `WhatHerMotionMeets`, `DoorCells`, `SlopeCells` and
  `StandIns`: `block` answers her motion on every frame of the replay baseline today, so the
  integration keeps the receipt unchanged, every change declared.
- **The items' cells.** The 48 rooms hold 13 cells of type Bh with BTS 45h, an item's cell, in 10
  rooms (items.py, recorded after each room's start, so the item PLM's own write included). An
  item PLM writes its cell as the room starts, and a room that places one is refused (gaps), so a
  supported room holds such a cell only if its level data does; the caller types any such cell
  Unsupported until W3 (gaps).
- **Past the edges.** Game answers a cell past a room's edge as air (`Boundary::Air`), and in the
  intro's rooms as solid (`Boundary::Solid`): its default, not the original's. The integrator runs
  the baseline with a probe on any question past an edge, and declares any receipt change that
  `PastTheEdges` brings; the intro's rooms' memory past their rows is the platform's
  (`docs/behaviours/research/world/world-blocks.gaps.md`, "Collision cells below the intro rooms'
  populated rows").

**The vectors' migration to the room's kinds.** Round #1021 gave every reacting cell of the main
vectors its specific kind (Jim's ruling on #1038 through the root): a cell named by a reaction
takes its family's (crumble and speed `Touch`, bomb `Bomb`, shot, super missile and power bomb
`Shot`), a cell marked `Nothing` its family's by what it is met as, a scroll cell `TouchAir`, an
`Inert` cell `BombBlock` or `BombAir` (type Fh or 7, BTS 80h and up), another part's `ShotBlock`
(a door's cap, type Ch), `TouchBlock` (met as crumble blocks: a station's access, Bh) or `TouchAir`
(a plant, 3). A remembered kind and an invented pattern's block take their reaction's family. The
migration renamed 251 cell kinds, 55 remembered kinds and 6 pattern cells; mapping each kind back
to `Block` or `ReactingAir` gives the file as it was, vector for vector (migrate_check.py).


### The room answers her motion (#1458)

The amendment states one answer to her motion's span, the room as `types::World`, with outside the
room as its one reason for a span's cell. Before it, tilemap answered the question twice:
`RoomCells::meets` over its own span types (`SpanStart`, `BodySpan`, `CellMet`), which game's
`crates/game/src/production/world.rs` `Terrain` read and converted, and `RoomWorld`, which only the
authored vectors read and which refused a door mark past the list where `meets` gave solid. Game's
`Terrain` added three reasons of its own: `PastTheCells` (the count past `w × h`, the spec's
outside), `PastTheSpan` (a question past the span's last cell, which her motion never asks: player's
`collide.rs` reads exactly the span's length) and `PastTheRow`. `PastTheRow` is game's coordinate
check through `within_rows`, read by the intro (`intro_rooms.rs`, its first turn) and verify's
`native_search.rs`; the intro's `OutsideRoom` comes from the room's outside or from
that check, and verify's `movement.rs` maps all three reasons to `Outside`. The original has no such
check (`PastTheEdges`' sources above: the loops end on the span's count alone, and the width is read
only as the multiplier and the down stride), so it was production's held boundary
(samus-movement's gaps 39), not a rule of this domain's; #1458 removed the check and closed
that gap.

New vectors: `C-door-past-the-list-span` (a door mark past the list inside a span, between air
and outside) and `C-span-past-the-row` (a span that runs past a row's end into the next row,
answered, then past the room's cells). Both are worked from the count rule above.

The reference model is $TEMP/collab/room-world-refusals-model/model.py (local only): the §9 answer
to each span, in the spec's terms. On the vector file it agrees with all 58 asked spans of §9's
vectors; a model that answers air everywhere agrees with 11.

### Movement-world admission (#1755)

The records above witness valid stand-in answers. Their rooms are no taller than 192 cells, so
they do not distinguish a physical row from a wrapped movement start. The admission refusals
are engine policy approved in [#1737](https://github.com/JimLundin/sm-decomp/issues/1737).
The original's stand-in reactions perform a signed index adjustment and redispatch at that index
(`$94:9411-9446`, `$94:9447-9494`). They neither validate the room on opening nor recompute the
span's first count on redispatch. The scan's initial count and subsequent strides follow the
`PastTheEdges` sources above. The retained movement check is from
[Game at the frozen base](https://github.com/JimLundin/sm-decomp/blob/ea1f8787e1538079c1995cdbde15a4404abcb69b/crates/game/src/production/world.rs#L42-L92).
The original RAM mapping above is unchanged. No new RAM field, comparison mask or expected
observation is needed for the constructed admission cases.

| Constructed vector | Movement check | Physical link check |
| --- | --- | --- |
| C-admission-zero | From 0, the answer leads to 1 and reach 0 ends it | 0 → 1 ends |
| C-admission-low-chain | 0 → 1 → 2 ends in air | Same chain |
| C-admission-low-loop | 0 → 1 → 0; report origin 0 | Would loop |
| C-admission-loop-origin | 0 → 2 → 3 → 2; report origin 0 | Would loop at 2 |
| C-admission-row-256 | From 255 the next span starts at 256 and reads air at 0 | 255 → 256 ends in solid |
| C-admission-physical-loop | A fresh span starting at 256 reads air at 0 | 255 → 256 → 255 loops |
| C-admission-wrapped-loop | 0 → 127 → 254 → 256, then the span at 256 reads the link at 0; origin 0 loops | Would end in air at 256 |
| C-admission-row-outside | The origin at 4,095 reads air at 255 | Target 4,096 equals the storage length |
| C-admission-row-backed | The origin at 4,095 reads air at 255 | Target 4,096 is backed solid |
| C-admission-high-loop | 4,095 aliases 255; 4,096 cannot start a span | 4,095 → 4,096 → 4,095 loops |
| C-admission-mixed | Origin 0 has no movement target; origin 1 enters the loop between 2 and 3 | The earlier physical fault would be the link to −1 |
| C-admission-across-tall | The span at (0, 256) reads air at (0, 0) | Count 512 + 1 reaches backed cell 513 |
| C-admission-down-tall | The span at (0, 256) reads air at (0, 0) | Count 512 + width 2 reaches 514, outside |

For both tall-room span controls, the count starts at 1 and advances 4,095 times by the width
of 1. Counts 4,095 and 4,096 give the final two answers. The stand-in at 4,095 has no movement
target in either case. The final count returns outside for 4,096 backed cells and solid for 4,097
backed cells. These are standalone span lookups. Never dispatch invalid layouts to a player turn.

For integration, compare construction and serde restore against the same invented layouts.
Keep the existing movement fault's first origin and saved-world diagnostic, and the intro
adapter's outer layout refusal. Authored Discovery opening and cache reopening share this
boundary. Preserve the reviewed Discovery first-turn case (cuts 1,298 and 1,299 in
the index, both checkpointed) and its comparison counts. The selected scroll continuation's
target-row refusal and fault order stay with that continuation.

### Authored placement and original room marks

The [asset types](../../../../crates/data/src/assets)
defines the new content. The original door mark uses seven bits for the list place and keeps
the remaining flag. Shape marks use five bits for the shape, two for orientation and one
unused by collision. Use the mapping above to test the cartridge reader. Authored content
can use door key 128 and shape key 32 through the ordinary placement path.

For a mark past the list, the original reads a word at the calculated offset and uses it as a
door pointer. It checks the pointed-to word's sign to choose the passage or blocking return.
There is no list-length test in either original collision path. The 26 instructions in each
path, `$94:938B` through `$93CD` and `$94:93CE` through `$9410`, match the local unmodified ROM.
See the [across](https://patrickjohnston.org/bank/94#f938B) and
[vertical](https://patrickjohnston.org/bank/94#f93CE) bank log entries.

The original mark fixture in room loading exercises both contracts. The
`building_the_room_gives_its_blocks_its_doors_by_cell_and_its_screens` test
asserts solid through the scoped geometry and `LoadFault::DoorNotListed` through production door
contact. The `C-door-past-the-list` vector covers the scoped solid answer. Neither check claims
the original's result after the lookup. The [held difference](world-blocks.gaps.md) applies.
The indexed vanilla replay keeps its reviewed outcomes, observation digests and counts.

`C-door-wide` builds one authored version of a room. A footprint from a different version
stays absent. It reaches the active cells individually before and after redirecting the
placement. The same contact direction now selects a different room, arrival position and
travel direction. The blocks vector checks each contact in reach order. The passage
witness runs the same two doorway contacts in both orders through `world_doors`.
An explicit no-passage placement stops motion and starts no passage. The sealed middle cell
stops motion and starts no passage. A fresh load has the middle cell open. After restoring
the saved seal, the same reaches give the same passage cuts as before the save. Unsealing
makes the original cell take the redirected passage again.

`C-terrain-wide` asks for resolved geometry in all four ramp orientations. The asymmetric
step makes the horizontal mirror observable. It replaces one ramp cell directly with new
quarters. The same downward movement on the edited and restored worlds uses the resolved
quarters and stops at the same frame cut. The fresh room has the original ramp before
restore. The movement start and expected outcome are samus-movement's `C-step-down` with the
same geometry placed by the room. `C-terrain-missing` expects typed room admission refusal
before a movement query. Both are constructed. Original shape and mark checks cover vanilla
decoding.

The authored ramp also feeds two movement probes through the live room. The horizontal
move in samus-movement's `C-slope-turn-walk` requests 0.C000 px. At factor 193/256 it moves
0.90C0 px, so x goes from 0145.4000 to 0145.D0C0. The ceiling probe uses
`C-slope-ceiling-push` with the descending column order. At local column 15 the depth
from the open side is zero. The traditional ceiling vector describes that same face as
surface height 15. Both yield the same downward correction.
