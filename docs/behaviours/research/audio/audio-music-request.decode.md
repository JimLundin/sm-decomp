# The music request evidence

Companion to the [mechanism spec](../../audio/audio-music-request.md). This file is excluded from
confined exports. The bank logs below describe the original. The observer checked the
relevant instruction encodings against the local ROM. The reference implementation and
record reader stay private.

## Sources by entry

| Entry | Source |
| --- | --- |
| `MusicStateAtACut` | Bank 80 `$80:841C..8455` clears initial RAM, `$80:8482..856E` clears it again at settling and enters the main loop. The explicit writes to the delay area at `$80:853A..8552` and hold at `$80:856B` leave it empty. `$82:8948..897D` calls the same service across the front end, intro and flight. |
| `RequestsWaitInOrder` | Bank 80 `$80:8FC1` checks demo first and returns when next plus two modulo sixteen equals start. Its delay is eight. `$80:8FF7` also checks demo first, uses `max(Y, 8)` and accepts when seven already wait. Test the same effective delay at both entry points with `Y = 8` or the passage's `Y = 6`. The independent choice also gives a defined result for a constructed longer delay using the first entry's admission. `$80:8FA3` has no observed sender and is outside this offer interface. |
| `TheEighthPlace` | The next and start indices coincide after filling the eighth place. `$80:8F47` then starts nothing if the timer is zero. When the oldest already counts, `$063D` retains its change. A ninth offer overwrites the oldest's slot and advances next. When the oldest retires, it clears the ninth and start catches up with next, leaving seven slot timers set. A later offer into an occupied slot outside the waiting span displaces its prior entry. Starting with eight stranded slots, seven writes expose seven waiting and one left behind. At that point the ordinary entry drops the next offer. The named-delay entry accepts it, moves next back to start, and strands the eight again if the countdown has never started. |
| `OldestCountsDown` | `$80:8F0C..8F17` decrements `$063F`. Negative after the decrement enters the next-request check, zero selects the saved command. Starting at `$8000` first reaches `$7FFF`. Starting above that reloads the delay instead of spending a pass. |
| `TrackTakesEffect` | `$80:8F18..8F5C` publishes the low seven bits to the track reply and the audio side, starts the hold, clears the request and starts the next delay immediately if one waits. The room's explicit silence command reaches the same track zero as the ordinary stop. |
| `SetTakesEffect` | `$80:8F62..8FA2` publishes the current set before starting the upload at `$80:8024`. The set request retains its slot through the upload. On return the request retires, the hold starts, and the countdown stays zero until the next service. Track reply `$07F5` stays as it was. |
| `TheReply` | `$80:8EF4` scans all eight delays. Any occupied slot means pending. Scenes that inspect readiness read after service. The record preserves the current set even during upload, with the outstanding request still pending. The adapter decodes current set and track for the comparison and passes no next reply to the model. |
| `ChangesHoldTheEffects` | `$80:8F2F` and `$80:8F9B` set `$0686` to eight. `$82:89EF` spends one and writes absence to the three effect ports and `$064D..064F` while the hold was positive. The effect senders' subsequent state and reply belong to audio transport. |
| `BankSelection` | Bank 8F `$8F:E7E1` names set rows. Bank D9's transcription of the initial SPC upload at `$CF:C2EE` identifies the four resident pieces, including item fanfare. Its Ceres upload at `$D9:EFAB` supplies four set-local pieces. The Ceres entrance selects the second piece, seen in its room-defined track and in the reply at `any-ceres-arrival` cut 154. |

Sources [Bank 80](https://patrickjohnston.org/bank/80),
[Bank 82](https://patrickjohnston.org/bank/82), [Bank 88](https://patrickjohnston.org/bank/88),
[Bank 8B](https://patrickjohnston.org/bank/8B), [Bank 8F](https://patrickjohnston.org/bank/8F),
[Bank D9](https://patrickjohnston.org/bank/D9).

### Sender evidence

| Row | Source |
| --- | --- |
| title `TitleLoads` | `$8B:9B6C` and `$8B:9B7F`, both `$80:8FC1` |
| title `SkipDims` | `$8B:9A94`, `$80:8FC1` |
| intro `IntroBegins` | `$8B:A598` and `$8B:A59F`, both `$80:8FC1`. Wait at `$8B:A5A7`. |
| intro `OpeningUnfolds`, first tune | `$8B:A60B`, `$80:8FC1` |
| intro `OpeningUnfolds`, second tune | `$8B:A61A` and `$8B:A621` via `$80:8FC1`, then `$8B:A628` via `$80:8FF7` with 14. Wait at `$8B:A639`. |
| intro `PageOneIsMadeReady` | `$8B:A70C`, `$8B:A713`, `$8B:A71A`. Wait at `$8B:A82B`. |
| intro `PressTurnsThePage` | `$8B:B220` |
| flight `FlightIsMadeReady` | `$8B:BDD2`, `$80:8FC1`, and `$8B:BDD9`, `$80:8FF7` with 14. Wait at `$8B:BDE4`. |
| explosion `StationPictureArrives` | `$8B:C2B8`, `$8B:C2BF`, then `$8B:C2D9` or `$8B:C2CE` when time is up. Wait at `$8B:C2E4`. |
| blackout `DepartureHandoff` | `$82:83F3`, ordinary stop in departure |
| Ridley `RidleyPlaced` | `$A6:A280` |
| Ridley `BodyFadesIn` | `$A6:A44D` |
| Ridley `WarningArt` | `$A6:C0B3` |
| passage and start | `$82:E071` for the conditional silence and set. `$82:E0D5` offers the room track with Y = 6 and an effective delay of 8. `$82:E09B` writes the room track outright in the start. `$82:E118` offers a delayed stop then the current track. Door waits call `$80:8EF4` from `$82:E664`. |

## RAM mapping and seeded admission

| Quantity | Mapping |
| --- | --- |
| admitted changes | Eight entries at `$7E:0619..0627`, corresponding delays at `$7E:0629..0637`. A nonzero delay denotes an occupied place, including a silence entry. The observed offers show selection and delay. Admission comes from the sender source and is not an attribute of an admitted change. |
| waiting and left behind | Start `$063B`, next `$0639`, each even and less than sixteen. Occupied places from start to next give waiting changes oldest first. Occupied places outside that span give the count left behind. Those choices have no later reader. At equality, a counting or uploading head retains all eight as waiting. At equality with no active head, count occupied places as left behind. During an active head overwrite, the waiting head remains the saved change and the replacement is lost. Its initial delay is unavailable in that state. Only the remaining time and selected change belong to the active head. |
| countdown or loading | `$063F`, positive while counting. `$063D` preserves the selected change while it counts or loads. Separate admitted service progress identifies a set still loading at a zero countdown. A cut during the upload carries the pending set and the unretired request. |
| current set | `$07F3`. Zero means no set. Import and replay share the named set catalogue from the bank. |
| current track | `$07F5`. Ordinary stopped state is zero. Shared pieces use `01h..04h` and set-local choices begin at `05h`, place one. The six opening rows and the audited in-scope cuts admit no active track with a high bit. Where room data gives `80h` for an explicit stop, it is a distinct encoding of silence at offer ingress and in expected writes. |
| effect hold | `$0686`, effect steps |
| demo | Active when game mode `$0998` reaches `28h` or greater |

Live restore needs the complete checked semantic state and any pending work sample.
Decode a scoped case once, with its admitted timing context. Refuse malformed cursor, width,
range or phase combinations
as a data error. A continuing or restored production run carries its state. An observation
must never replace the next production reply. Observed `$063D` after the head retires
and the stale `$064C` mirror belong to the service's original working memory and are
excluded from semantic comparisons. Compare ring positions through playable order and the count
left behind. The recorded rows in this round never need the overwritten-head seed.

### Bank audit

The local cache contained 63 rows and 40,898 cuts. The existing catalogue did not name
11 set numbers that the original bank names. These are Empty Crateria, Lower Crateria,
Upper Crateria, Green Brinstar, Red Brinstar, Upper Norfair, Maridia, Tourian, Boss Fight 1,
Boss Fight 2 and Death. Reuse the existing names for the five opening sets and make other
observed set keys catalogue entries. The following representative rows distinguish
the observed choices.

| Record | Cut | Identity missing from the old catalogue |
| --- | --- | --- |
| `any-ceres-arrival` | 154 | Ceres, local place 2 |
| `chain-any-0005-E06B` | 229 | Boss Fight 1 |
| `chain-any-0006-E0B5` | 618, 1293 | Boss Fight 1, local places 1 and 3 as current choices |
| `any-zebes-arrival` | 77, 117 | Empty Crateria and its first local choice |
| `item-wave-beam` | 47 | Shared item fanfare |

Some later cuts show a track place the set's names do not identify. Decode shared choices
as shared identities and local choices as places, including in waiting and active changes.
A replay seed cannot recover which named offer first chose a place. Look up a place's
label in the currently selected set when the label is needed. A place remains a selection
during a set change even if the new set lacks that place or a named row. A bank can name
the same choice in several sets. A name that resolves to two choices or duplicate
set-place rows fails content validation. A position accepted by a content pack still
needs to be representable in the native format when an indexed adapter encodes it.
An unmapped name or an unencodable choice is a data failure. For track selection
through the gameplay service, the original's local encodings occupy 05h to 7Fh.
This is an adapter range. Direct writes during room setup belong to the start's
own codec and opportunity. The previous adapter's unknown-number unit test used invented values.
The cache audit found one explicit room
silence offer at `chain-any-0005-E06B` cut 279. Preserve that byte distinction through the
original-format comparison where the indexed scope checks it. Silence remains the
semantic outcome.

## Record spans and frame opportunities

Use the locked lean cache. The joined opening is below. The windows in the right column
use each row's local cut numbers.

| Row | Local cuts | Points that distinguish the rule |
| --- | --- | --- |
| `any-power-on` | 4 to 567 | Cleared state by 4. Normal service begins with the main-loop pass ending at 271. Cut 272 admits the title setup pass's service. Its scene work suspends. Cut 308 resumes that work and admits its offers and effect step, then admits the next pass's service, work and effect step. The first delay therefore begins inside cut 308. Cut 314 offers the second title track. Set selection at 316, still loading through 353, retirement and effect step at 354. Track selections at 363 and 371. |
| `any-intro-0568` | 0 to 1650 | The title set and track carry through at 0. Work begins at 1 and makes the offers at 54. The opening set publishes at 71 and retires at 105, allowing work to see ready then. The other set start and finish pairs are 412/436 and 739/774. Track selections at 204, 451 and 789. |
| `any-intro-2219` | 0 to 2103 | Suspended opening work retains the same ready reply, Intro Pages set and track. |
| `any-intro-4323` | 0 to 1688 | The same reply carries over this capture join and through the row. |
| `any-intro-6012` | 0 to 1499 | The page-6 stop is offered at 1186 and takes effect at 1195. The intro keeps its set and carries silence into flight. |
| `any-fly-to-ceres` | 0 to 802 | Cut 0 has the intro's set and silence. Setup work has begun at 1 and its offers appear at 32. Service starts counting at 33. The Ceres set publishes at 41 and loads through 68 while both requests wait. Cut 69 admits the in-progress service's completion, then the held work and the effect step. The set retires and the effect step spends the first of eight held steps. The next service at 70 starts the track's delay. At 84 the last request retires, the work reads ready and the flight picture appears. |

Bank 82 `$82:8948..897D` calls `$88:84B9` before the random draw and gameplay work, then the
effect sender at `$82:896E` before picture finalisation and the wait. Bank 88 `$88:84BD`
calls music service before its other work. The original can enter the NMI with a set upload
under way. A busy cut by itself does not tell whether service has run. In a long work frame
the random draw can already have taken place before the busy interval. On cut 308 the two
completions serve offers in their true interleaving.

The existing lag boundary gives work and completion timing. Where it groups a service
and work into a single cut, that schedule runs them in order. Where it admits a split load,
provide the start opportunity that can select a change and the subsequent permission to
complete a pending load. Capture phase, existing admitted lag windows and the completion
contract may establish these permissions. The expected reply, offer, countdown and hold
are never used to choose the production opportunity. Source-local reference scheduling
used random advancement for where a main pass began, CPU location for the upload interval,
the finished count for effect steps and the existing two-completion title exception.
Those are independent of the compared music fields. `C-two-work-cut` and the private
reference drive test plans. The production witness must obtain opportunities from the
live frame owner supplied with the declared platform timing. Verify the service between
the title's two work completions through that owner.

### Start boundary after flight

At `any-ceres-arrival` cut 0 the flight's set and track carry into arrival. By cut 3
the start has reset those fields through Bank 80 `$80:A088` and `$80:A08B`. It services
the room setup in music-only windows and writes the room track directly by cut 154
through `$82:E09B`. The final music-only pause spans cuts 164 to 183. At cut 192
`$82:E118` offers silence with the inherited delay 32 through `$80:8FF7`,
then the room track with the 8-service delay through `$80:8FC1`. These are the
startup and arrival boundaries named in [Arrival](../screens/screens-arrival.decode.md).

### Scoped station candidate

The existing explosion and departure cases share `chain-any-0011-DF45` cut 241 as
their prior cut. It already contains the blackout's usual stop. The station's setup
appends its three offers at 283. The blackout stop takes effect at 290 and the
station stop at 298. The Ceres set starts loading at 306 and finishes at 333. The
escape track takes effect and the reply becomes ready at 348. The same current
selection carries through the departure flight. A private check seeded the queue
once at 241 and agreed on every cut from 242 through 2123 (1,882 cuts). The
preceding-record baseline agreed on 1,834. The check used the existing completion
evidence and the station's sourced offers. This supplies a scoped candidate if the
station's music loan moves with this round.

## Harness contract

1. Run the actual production front-end and flight owner on the joined opening. Retain the
   ordered scene offers checks and compare the cut's live `MusicReply` pending, set and track
   against the record. Include ready cuts that carry a set or track, and cuts inside set
   uploads. Exclude the power-on fill before the initial RAM clear, named in
   [Power-on](../screens/screens-boot.decode.md). In the current recording it covers cuts 0 to 3.
2. Check the effect hold on its own admitted steps. Keep the U1 transport reply, effect
   acknowledgements and CPU upload length under their existing owners. The transition at
   `any-fly-to-ceres` cut 69 distinguishes the set finishing from prematurely spending hold
   at cut 41. A selected load emits once, including across checkpoint restore.
3. For a scoped seed, supply the validated state once at admission and check the same
   production entries for service and work. Retain the intro's saved work-start sample
   across its independently admitted room and publication work. Compare that sample at its
   actual read and the later live reply at the observed cut. Do not use a queue pre-step
   forecast to manufacture the reply. Seed and checkpoint validation should reject nine
   occupied places, a countdown with no waiting change and a set loading without its matching
   first request.
4. Plant a handoff reset in the production caller. On an otherwise unmodified joined run it
   must first differ at `any-fly-to-ceres` cut 0 in the set. Plant a premature hold at set
   selection or a service scheduled at the upload's finishing cut as a second fault to
   distinguish the cut order. Restore the production implementation and rerun the witness.
5. Retire the front-end and flight reply loans when these compared outputs exist. Keep borrowed
   entries for calls the declared ownership has not reached, with a named reader and phase.
   The standalone moonfall and departure scopes need their own prior state if migrated in
   this round. Existing outcomes, selected fields and digests stay pinned until reviewed.

The private reference carried one state across the six rows for 8,311 eligible cuts. Each
cut agreed for playable order, count left behind, countdown, set, track and effect hold.
A do-nothing prediction using the preceding record agreed on 8,101 cuts. The reference
takes eight scene offer opportunities from their source-backed sender rows and never
infers an offer from the current queue. Two independent queue representations also
agreed during 800,000 constructed operations. The constructed stranding vector
also reproduces the seven-waiting, one-left-behind state before service, then
compares both admission choices in the original queue and the reference. The reference detected
the flight
handoff reset at the same cut and field required above. These checks are independent
of the production witness still to be run.
