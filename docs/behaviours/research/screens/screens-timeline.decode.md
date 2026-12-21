# Screen timeline decode and harness

Companion to [screen timelines](../../screens/screens-timeline.md). Keep this note outside
confined exports.

## Sources

| Entry | Boot or title evidence |
| --- | --- |
| TimelineWork, TimelineWaits | Boot reaches its upload exit during an overrun at 253, with CPU at the common boot clear by the cut. [Power-on decode](screens-boot.decode.md#harness-contract). At title cut 308, the total and requested NMI counters each increase by two. The reviewed extra opportunity is supplied by the replay index. [Title decode](screens-title.decode.md#harness-contract). |
| TimelineFade, TimelineHold | [Bank 8B](https://patrickjohnston.org/bank/8B#92E2) `$8B:9308` waits on the full-light frame, then `$8B:930C to 930F` sets the hold. `$8B:931C` decrements it before each requested wait. The terminal hold waits again at `$8B:932F` before `$8B:9333` starts dimming. The dark frame waits at `$8B:9359` before forced blank at level 15. In the title `$8B:9A83 to 9A9B` queues a track on the fade-to-dark pass and `$8B:9A9C` prepares the picture on the following pass. |
| TimelinePhase, TimelineMusic | The title's picture-loading work begins at `$8B:9B87`, and preparation spans native cuts 272 to 307. Its first lights and two ordered offers during completion are `$8B:9B68 to 9B86` and `$8B:9CCF`. A skip press runs the fast fade in that same work through `$8B:9A48 to 9A82`. A separate next work passes through the fast fade again before cut 308 ends. The dark preparation entry is watched separately in 315. See the [title decode](screens-title.decode.md#sources). |
| TimelineHandOn | Boot hand-on is `any-power-on:271`, at the entry to game state 1 and its first requested return. Title reports file select at 392. The receiving work uses 393. [Modes decode](../game/modes.decode.md). |

## Cut and field comparisons

| Vector | `any-power-on` cut | Compare |
| --- | --- | --- |
| R-boot-hold-progress | 33→34 | Light at full. Hold word 119 → 118. |
| R-boot-last-hold | 152 | Light at full. Hold word 0. |
| R-boot-dark | 167 | `Blank(0)`. Sound-loading light at 168. |
| R-boot-title | 271 | Game state 1, count 1, `Blank(15)`. |
| R-title-load-holds | 272 | No additional finished work, `Blank(0)`, game state 1. |
| R-title-two-works | 308 | Two finished work opportunities, `Lit(11)`, skip work ongoing, the title set then opening track offered. |
| C-title-load-finish-first, C-title-second-work | 308, constructed split | The first opportunity gives `Lit(13)` and offers the title set then the opening track. The second gives `Lit(11)` with no offer. The joined result is independently observable at 308. |
| R-title-dark-and-music | 314 | `Blank(0)`, title theme offered, preparation starts next. |
| R-title-prepared | 314→315 | The separate preparation pass is entered. The light stays `Blank(0)`, with no fresh music offer, and brightening is ready. |
| R-title-count-and-press | 361→362 | Demo countdown 900 → 899. The fresh A starts leaving at `Lit(15)` with fade count 2. |
| R-title-leaving-keeps-countdown | 362→363 | Demo countdown remains 899 while the fade count drops to 1. |
| R-title-file-select | 392 to 393 | At 392 `Blank(0)` and game state 4. First file-select work on 393. |

At 308 the two increments in each native NMI count establish two completed work
opportunities, and the replay index declares the additional opportunity. The
runner supplies the previous finished cut's A latch to both title opportunities
because the intermediate latch is unavailable in the record. The second skip
fade has no press choice. The split fixture checks fresh offers and light after
each opportunity. The power-on cache checks their joined result. Flow's
[OpeningMusicPass](../../game/modes.md#openingmusicpass) consumes the first offer before it
opens the second pass.

### Title's declared alternative

Two fresh native controls replace the first 350 movie pad samples with either
neutral input or alternating neutral and X. At the previous requested return,
271, the press latch in `$7E:008F` is respectively zero or X. The title load
remains dark through cut 307 in both captures. Each has two requested work ends
by 308. The screen reads `Lit(15)`, the active cinematic function is
`$8B:9A47`, the skip index in `$7E:1A53` is zero, and the ordered entries in
`$7E:0619..0628` first contain the title set and opening track. Watches record
the skip check at `$8B:9A48` but no visit to the skip fade at `$8B:9A83`
in intervals 307 to 308. The movie's A press gives skip index one and `Lit(11)`
at 308.

The single-opportunity fixtures `C-title-load-no-press` and
`C-title-load-other-button` project the declared immediate `OpeningPlays`
route and its offers. They are constructed because the first of the two
finished work opportunities has no separate frame record. The native controls
compare the joined light, selection and offer order independently.
The existing title fixtures `C-load-done-no-press` and
`C-load-done-other-button` exercise the same single opportunity.

The counted title choice reaches the demo exit immediately when its count
expires, even with A held for the choice. A positive remaining count and a skip
press prepare the leaving fade for later work. The title's separate
`TitleWaits` owns that priority. The timeline only follows the resulting route.

### Shared program continuation

The direct constructed pair `PR-own-next-opportunity` and
`PR-own-next-opportunity-resumes` is in
[TheScriptsRun's shared cases](../../world/world-blocks.md#the-shared-steps-cases).
The first run ends before the following row with the repeat count retained.
Restore that actual cursor and use it for the next run. Only the second run
publishes the following show, and it makes no further visit to the completed
family step. Immediate next, a stay, and a one-frame hold at the completed row
give distinct first results. These constructed cases exercise the shared
program's existing cursor boundary alongside the native scene joins.

### Recorded field projection

Compare boot light, finished-frame count and hold under the existing boot masks.
The boot notes map those fields to `inidisp`, `$7E:05B6` and `$7E:0DE2`.
Compare title light, ordered offers through `$7E:0619..0628`, the countdown in
`$7E:1F53` and mode through `$7E:0998`. The title's named activity can be traced
from its next work's observable effects. Row positions are carried model state.
Keep the compared cut windows independent of the played cursor. The verifier
selects the same fields from the recorded boot window and compares the played
values against them. A missing played hold in a required window is a difference.

### Boot joins

A separate watched capture matched the installed cache on the selected fields.

| Vector or control | `any-power-on` cuts | Observation |
| --- | --- | --- |
| C-full and R-hold-first | 31 to 33 | Cut 32 reaches full. The native hold word still reads 0. The model projects the whole hold, then both sides have 119 left at 33. |
| R-hold-last and R-dimming-starts | 151 to 153 | The last full hold leaves zero at 152, and the first dim is 153. |
| R-dark and R-loading-blank | 166 to 168 | The fade completes at 167 with `Blank(0)` and 150 finished frames. The next cut, an overrun, shows `Blank(15)`. |
| C-ended-unfinished | 252 to 256 | The upload's closing transaction and return are in overrun 253. The interrupted PC is in the following clear. The count becomes 0 at 256 after its partial-work exclusion. |
| R-settling and R-settling-later | 256 to 270 | No finished work after the upload. The blank screen, zero count and boot mode persist. |
| R-boot-title | 270→271 | The first requested return holds title mode, count 1 and `Blank(15)`. Boot's carried zero goes to the opening frame owner once on release. |

The existing boot masks omit the native hold at fade completion and the count during
253 to 255. The final upload packet supplies one timing event. The cleared count at 256
is read solely for comparison. [Boot gap and masks](screens-boot.gaps.md).

The before-first-light and active-brightening restores can both carry `Blank(15)`.
A before-first-light restore with `Lit(7)` also normalizes to `Blank(15)` on
unfinished work. The first-light entry uses `Blank(0)` on its finished opportunity,
and an active brightening restore uses the carried level. The zero and maximum hold
vectors `A-hold-0` and `A-hold-max` each contain the end of the fade and its next
finished opportunity. The second opportunity restores the actual first result and uses
the same adjusted rules, so the observations cover the join and its restoration. The maximum test
uses the full positive hold duration. `C-ended-finished` uses a nonzero count on a finished
upload cut to make the reset's precedence observable.

## Proof

The first model round can adopt boot independently of the picture program work.
Run the entire boot sequence on the ordinary production entry, then hand on
to the actual title at 271. Restore on the fade boundary, a positive hold, its
last frame, dark before upload, upload completion and settling before the
hand-on. For restoration before a cut, compare the resumed next result with
both continuous production and the independent record. The existing power-on
persistence witness remains in force.

Exercise the same runner with title's load, immediate music and press, skip
fade, dark preparation and file-select hand-on. These are rows of the existing
title rules. A proof using those rows can compare to native values and the
landed title owner before moving title's production entry. Its separate
production migration can wait for the compatible picture program work.
Use a constructed screen for pending then ready music replies and permitted
unfinished phase work.

Planted controls should fail when the last fade immediately performs the next
ordinary row, when the hold consumes its first frame on the full-light cut,
when zero wraps into a long hold, when the maximum is shortened, when upload
completion requires finished work, when the reset precedes the count, when the
hand-on runs one work opportunity late, or when a same-opportunity title music
offer moves one opportunity later. A post-restore repetition of an already
made offer is also caught with the pending-to-ready continuation.

Keep the reviewed indexed and played results. If cursor serialization changes,
record the affected checkpoint or observation encoding and retain the outcome
and observation counts. Count and report the scene dispatch and verifier
projection removed.
