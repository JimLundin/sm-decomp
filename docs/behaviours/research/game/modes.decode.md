# Which scene plays, decode and replay evidence

Companion to the [mode contract](../../game/modes.md). Observer and integrator only.

## Evidence at the joins

The row coordinate plus its movie seed is the movie coordinate. A new row's cut 0 is an
observation of the continuous run, with no new seed fed to the engine.

| Vector | Movie cut | Record evidence and reporting authority |
| --- | ---: | --- |
| R-title | 271 | `any-power-on:271`: `0998` changes from 0 to 1 as [boot settles][boot]. The title takes the first finished frame on that cut. |
| R-file-select | 392 | `any-power-on:392`: `0998` changes from 1 to 4. File select's first work is 393. See the [title][title] and [file-select][file] notes. |
| R-options | 464 | `any-power-on:464`: `0998` changes from 4 to 2. The first options frame is 465. See the [options notes][opts]. |
| R-intro | 568 | `any-intro-0568:0`: `0998` is 1Eh and `1F51` is A395h, the intro's initial function. See the [opening join][intro]. |
| R-flight-to-ceres | 7512 | `any-fly-to-ceres:0`: `1F51` is BCA0h, installed by `$8B:B73B..B772` on the last intro frame. See the [last pages][intro]. |
| R-arrival | 8315 | `any-fly-to-ceres:802` has `1F51` C100h and brightness blanked at zero. `any-ceres-arrival:0` enters state 1Fh as the next frame begins. See [FlightEnds][flight] and [ANewGameBegins][arrival]. |
| R-rooms | 8537 | `any-ceres-arrival:222`: after the last fade step, `0998` is 8 and `0051` is shown at level 15. See [PlayBegins][arrival]. |
| R-blackout | 13236 | `chain-any-0011-DF45:164`: `0998` becomes 20h and `0AA0` is 60 as the [elevator reach][blackout] locks her in place. |
| R-continues | 13313 | Shaft cut 241: final room publication and save completion. The new station function is already installed, while the station has yet to take a cut. |
| R-station | 13314 | Shaft cut 242: the station takes the first dark cut after final room publication. The random number at `05E5` advances on dispatch. See [blackout][blackout] and [departure][departure]. |
| R-flight-to-zebes | 14076 | Shaft cut 1004: `1F51` becomes C699h as the station hands off. The flight's first work is cut 1005. See [departure][departure]. |
| R-landing-load | 15195 | Shaft cut 2123: `0998` becomes 6 with forced blank and full energy. The loader takes movie cut 15196. See [Zebes][zebes]. |

[boot]: ../screens/screens-boot.decode.md
[title]: ../screens/screens-title.decode.md
[file]: ../screens/screens-file-select.decode.md
[opts]: ../screens/screens-options.decode.md
[intro]: ../screens/screens-intro.decode.md
[flight]: ../screens/screens-flight.decode.md
[arrival]: ../screens/screens-arrival.decode.md
[blackout]: ../screens/screens-blackout.decode.md
[departure]: ../screens/screens-departure.decode.md
[zebes]: ../screens/screens-zebes.decode.md

[Bank 82](https://patrickjohnston.org/bank/82/) dispatches the phase at `0998`. The cinematic
scenes under 1Eh and 22h share that phase word. [Bank 8B](https://patrickjohnston.org/bank/8B/)
owns their cinematic functions. The hand-off timing and producer links above distinguish the
published owner from the first work of the next scene. The station is the notable join where the
phase word changes at shaft cut 240, the cinematic function is installed at 241, and the station
first takes work on 242. Its raw phase word alone cannot identify that hand-on.

## Integration comparison

For the hand-on receipt, compare the current owner and hand-on. Use the above observations
of the outgoing cuts and existing scene witnesses for the carried values. The opening music
receipt below has its own observed fields. Leave each scene's individual field masks
where its writer is compared. T1 supplies cut timing on lag. Partial display, actor and loader
writes during a hand-on stay with their existing producers and masks. For the blackout compare
the owner through the final room publication, and compare station dispatch on the following
new work cut. Keep the existing `any-power-on` receipt and the first Unsupported cut of the
Landing Site loader. A late-flight fault delays admission by one work opportunity and must
first differ at movie cut 7512.

In the continuous run, replace the routing that looks at the record or tests the adapter's
internal state. In `crates/verify/src/replay/played/power_on.rs`, `Run::flight` hands off to
the flight. In `crates/verify/src/replay/played.rs`, `awaits_blank` and `take_departure` switch
to the departure flow. Keep WRAM
decodes used for comparisons and independent scoped seed admission. `flight::starts` is such a
seed classifier in `played::play`. A seeded replay can still name its starting scene in the
adapter. A running scene emits the end report that drives the model.

## Observer comparison

The private reference applies `next_mode` to the recorded report cut identities. It compares
the mode after each cut with the independent phase decoder above. The decoder identifies the
shared cinematics by their row and entry markers, and the first station work by its draw
after final room publication. The comparison uses 19 contiguous cached rows over movie cuts
1 through 15196. The reference holds 15 vectors, 27 takes and 15,196 of 15,196 mode observations.
A model that leaves PowerOn in place holds 270 of 15,196. Delaying the intro report by one cut
differs at 7512. This comparison supplies scene report timing. Production replay still needs
to prove the live scene producers and the complete receipt.

## Flow migration and saved routes

The options and save-file authorities are [OptionsBegins and OptionsLeave][opts] and
[StartRoute](../../run/save-files.md#startroute). For Intro the last options fade is 567 and the
joining pass is 568. The InPlay choice enters the start path immediately without the fade;
the bank note distinguishes entering that path on the press from the subsequent dispatch.
Escape's saved restart enters the station explosion directly, without an elevator dispatch.
Its saved entry and starting values have no witness here. Saved Ceres entry differs from
the witnessed entry after a flight, even though both run Arrival. Saved normal play enters
the saved room, with no passage through Ceres. Unknown destinations are a constructed
Unsupported edge at options admission. The original menu path for unknown destinations
is outside the compared scope. File select again and controller settings are separate
options exits and have no flow vectors in this migration.

The table moves under the existing `modes` registry ID. Once the flow crate exists,
change the `crate` for both `modes` and `screens-departure` to `flow`, keeping their
IDs and transition/departure vector values. The root's mechanical registry change
also moves `RunningFrame` and its six vectors to a dedicated registered session model
so the session check continues to run until #1025 takes it into play. The tools give
each registry model one crate. The observer branch keeps the existing spec, registry
and harness associations until the crates and tests move together. The new
flow-handoffs file is for the confined flow harness.

The mode cut observations are separate from the partly constructed receiving values.
The first Intro setup work is cut 1 of `any-intro-0568`. Its entry at cut 0 is already
admitted. The first flight setup work is cut 1 of `any-fly-to-ceres`, after the end
on its cut 0. The first room work follows the final arrival fade at 8537. The reach
at 13236 still contains ordinary room work; the subsequent locked pass is the first
Blackout-owned work. See [the opening join][intro], [flight setup][flight],
[PlayBegins][arrival], and [LockedRoomPass][blackout]. Receiver tokens in the vectors
are constructed and do not stand in for a comparison of the real constructed State.

Decision 47 allows the runner to compose scenes and play. The mode-selection and work
routing contract can be tested with an opaque carried value. It should not require
constructing a real intro scene or room. The concrete receiving Intro payload attaches
at the scene boundary as `scenes::intro::HandOn`. A typed enum of every scene's payload
inside the selector would bind it to individual scene entry shapes. The gate should
review the entry bridge and the #1193(c) runner together before integration.

## Migration receipt

At naming tip `feee53a776ea3220ba6003461ac183015aecb9d4`, the existing played report
holds 15,196 cuts and reaches expected Unsupported at cut 15,197 with no first
deviation. Detail SHA-256:
`50004880060bf76b3e7904a919e22888e1c0dfa9fa8e7d664de4808b9bf7d4b3`.
This is the migration baseline. Preserve the existing replay keys
`game-mode.active` and `game-time.elapsed`. Compare every receipt change and declare any
rule-label migration. Measure the first differing cut if the receipt moves. Preserve
the existing fault `game-mode-intro-delays-flight` against
`played any-power-on 0 15196`. If its adapter moves, replant it against the receiving
cut, record the actual first difference and restore the control.

The continuous power-on replay restores 15,197 checkpoints in process, including cut 0.
Escape checkpoints keep the admitted shaft context and its HUD inputs in memory. A journey
checkpoint cannot yet be written to disk and restored in a new process.

## Music opportunities from power-on through flight

The [music request evidence](../audio/audio-music-request.decode.md) gives the queue, offer,
reply and effect-hold observations. The mode schedule's evidence comes from the
main loop, hand-on reports and cut boundaries. The source calls already order a
single outer pass. Bank 82 `$82:8948..897F` enters the service through Bank 88
`$88:84BD`, advances the random sequence, calls the selected work and then calls
the effect sender at `$82:896E`. The final wait is `$82:897A`. A screen may use the
same wait interface during its work. The stack return destination and the random
sequence distinguish those waits in the original. They are reference evidence.

| Entry | Original evidence and producer |
| --- | --- |
| `OpeningMusicPass` | The boot alone runs before the main loop. Bank 80 `$80:856E` enters Bank 82's main loop. Its first pass ends at `any-power-on:271`, already reported as Title. The service occurs before Title's work begins. |
| `OpeningMusicPass`, title continuation | Title is `Loading` after the first finished cut at 271. Title work on `any-power-on:272` begins and suspends. With no requested end, the owner applies the hold's blank display at 272, before any effect step. No new pass begins through 307. At 308, two requests appear when the first work of this cut finishes. It reaches effects and the next pass starts service before its own work. The first delay is already counting at this cut. The source offer sites are in [Title][title]. |
| `OpeningMusicPass`, file select continuation | Bank 81 `$81:944E..94A2` and `$81:9ED6..A052` wait inside file select work. The expected wait return is to Bank 80 `$80:837E` or `$80:8391`, through its internal wait helpers. These are `any-power-on:393` and 400, the menu's `FrameOfWork::GoesOn` reports. The enclosing passes close at 395 and 401. Between the two, 396 is an ordinary pass and 397 opens the next one before its cut goes busy. The service at 397 precedes the internal wait on 400. There is no second service or early effect step at either internal wait. |
| `OpeningMusicPass`, completed work with final wait ahead | The Options setup is busy at `any-power-on:466..471`. Cut 471 is inside Bank 80's OAM finalisation at `$80:8A2E`, called by `$82:8972` after the effect sender. The pass reaches its final wait at 472. In Intro, `any-intro-2219` cuts 101 and 106 (movie 2320/2325) also interrupt that finalisation, at `$80:8A37` and `$80:8985`. Its live room work is done and the picture is still held. The publication cuts 102/107 retire those passes. |
| `OpeningMusicLoad`, first selection | At `any-power-on:316` the music service has entered Bank 80 `$80:8024` and published the set. It has yet to draw a random number or enter the scene. Cuts 316 to 353 are inside that service. At 354 the same service returns, the scene finishes and the effect step consumes the first held unit. The next service is at 355. |
| `OpeningMusicSceneWork`, launching Intro | `any-intro-0568:0` (movie 568) finishes Options' launch dispatch. At local 1 (movie 569), the next pass has serviced music and reached the Intro's first work. The equipment loan and random change are visible while the queue and picture hold. Setup finishes before the offer sites in `$8B:A395..A5A7`. The offers, setup completion and publication all occur at local 54 (movie 622). Use the existing requested end there. The constructed split distinguishes how [Intro][intro] reports the reached work independently of publication. |
| `OpeningMusicSceneWork`, held Intro sample | The report `IntroCutEvent::Sampled` identifies work's actual post-service read. The Intro's own [work witness][intro] distinguishes the early work, resumed room turn and picture publication. For example `any-intro-2219:0` samples on entry to the interrupted pass and local 1 resumes the pending frame without another service or sample. A restore after the sample carries it and the already delivered events. |
| `OpeningMusicLoad`, ready for opening work | `any-intro-0568:71..104` remains in the load. At 105 the set request retires, the Intro's own readiness call at `$8B:A5A7` reads ready, and the effect step leaves seven held steps. Local 412 to 435 and 739 to 773 are the other two suspended Intro loads, which return at 436 and 774 respectively. |
| `OpeningMusicSceneWork`, flight join and setup | `any-fly-to-ceres:0` (movie 7512) is the final Intro pass. The current Intro set and silence are still carried. `IntroFinished` admits flight for the following opportunity. Local 1 opens the new pass and reaches the flight's prolonged setup. Bank 8B `$8B:BDD2..BDE3` supplies the flight offers at 32. That cut closes the pass. Local 33 is the next service and starts the set delay. |
| `OpeningMusicLoad`, flight continuation | `any-fly-to-ceres:41` begins the set load before work and exposes the new set with both requests pending. Through 68 the pass remains held. At 69 the same service retires the set request, work sees the track still pending, and one effect step leaves hold seven. At 70 the following pass's service starts the track delay. Local 84 retires the track before the flight's readiness read at `$8B:BDE4`. The scene leaves its wait on that cut. The comparison ends at 802 before Arrival's work. |
| `OpeningMusicSceneWork`, final flight pass | `any-fly-to-ceres:802` (movie 8314) finishes Flight with `$C100` installed. The last Flight pass spends its effects and the music owner carries the current Ceres set and track. `any-ceres-arrival:0` (8315) starts Arrival with both still current. Local 3 is the first separate startup reset. Compare carried state at the boundary without scheduling Arrival's own music. |

### Retained publication and menu exits

All 6,784 requested ends from the first eligible Intro work through movie 7512 admit
publication under the existing witness declaration. Movie 7511 is the last fade record in
`any-intro-6012`. The next record, `any-fly-to-ceres:0` (7512), reaches the outer wait
with the final Intro fade complete and the Flight cinematic function installed. The
random sequence advances for the next pass at 7513. The capture has no final Intro picture
retained past its requested end. The new publication variants are constructed compositions
of the existing scene's separate work and picture opportunities. The scene keeps the one
prepared picture. Flow uses this state before service and spends no fresh service or effects
on the release. Prove the scene's real pending and published states in the Intro harness and
compare a changing countdown and effect hold across release in the Flow harness.
No capture shows the final picture publishing before its requested end either. The
constructed before-end case uses the same separate opportunities. Keep the outgoing
Intro owner through that end, even if its already published final picture has reported
`IntroFinished`. The report can survive a checkpoint. The enclosing effect was spent
when work completed, so this case observes neither another effect nor an early Flight
service.

In Options the fade reaches the dark way out at `any-power-on:567`. The source's next pass
dispatches that outcome and sets the Intro mode in `any-intro-0568:0` (568). Its first work
is local 1 (569). See the dispatch and report boundary in [Options][opts].
The source reaches none of the out-of-scope menu branches on this joined walk. Their scoped
scene vectors already establish the outgoing result. Title and File Select accept the
outgoing work and refuse a further end from those terminal states. Options reaches
`HandedOn` and reports `NextPiece` when the next operation takes the way out. The
constructed schedule vectors keep those boundaries, including the first-of-two atomic
refusal. Known saved starts still use their existing admission contracts.
The existing Options producer returns `NextPiece` before stepping any finished frame.
The established Game caller takes that exit on a zero-end or one-end call and refuses a
two-end call. The capture has only the one-end dispatch at 568. In the new zero-end
variant, the scene's readiness report admits the receiver before the requested end,
while the enclosing dispatch pass still owes its effect and end. Use the real producer
with zero, one and two ends through the public schedule to prove that distinction.

The malformed restore cases are constructed. An internally valid Sound load can be
paired with an invalid Flow pass. A saved `ModeEnd` can also be valid on its own but
belong to another active scene or another pass boundary. Check the combined continuation
before producing a cut event. Compare the stored state on refusal, including the pending
load or end. The cases exercise checked construction or a defensive check before the
first public cut. The stored end is never discarded to manufacture a successful call.

### Admitted timing and validation

Use the run's existing requested and lag cut timing, its ordered completions including the
extra end inside `any-power-on:308`, and its Intro permissions. The live File Select
report identifies internal continuations. Retain each report separately when processing
multiple requested ends on one cut. Power-on keeps its separate driver upload input.
An ordinary service or a later continuation gets no additional start bit. Options needs one
independently measured menu work-end permission at 471, before its requested frame end.
Use its return context in finalisation as attribution. Options reports `LoadWorkEnd::Ended`
after reaching the second load step, then the retirement cut 472 consumes the prior pass and
leaves the menu stage alone. The Intro already has independent
`BeginAndRoom` and `Publish` timing at the two comparable cuts. Its returned
completed scene work report gives the effect opportunity. The publication cuts finish those same
passes.

T1 supplies when a still-pending set load may return. The independently measured return
permissions for this run are `any-power-on:354`, `any-intro-0568` cuts 105, 436 and 774, and
`any-fly-to-ceres:69`. These are the first cuts after the call through `$80:8F7C` to
`$80:8024` has returned. During the hold, interrupted execution remains inside that
upload or its return, with call ancestry back to the music service. The listed cuts
return to the main loop's final wait. This attribution gives a timing observation
independent of queue occupancy, selected set or track, readiness and effect hold. Keep
the permissions as admitted timing facts alongside the existing timing declaration.
The opening proof supplies no extra list of service-start cuts, load-start cuts, scene
owners or effects. A new capture with incomplete timing must provide its timing coverage
before the live production comparison can claim the affected cut.

The expected starts were independently counted by advancement of `$05E5` or entry
into a suspended set load. The expected ends came from the requested wait with a
return to the outer loop, plus the extra end at 308. An interruption after the effect
call moves that pass's effect observation to its earlier cut. There were three such cuts. These
sources belong only to
the reference and the independent review of the timing declaration. In particular,
the observed random number is not fed back to choose whether a service runs.
The record's mode and cinematic position continue to identify expected owners only.
At capture-row joins, keep both the open pass and the live music state.

### Replay separation and proof

- Compare the live reply at every eligible cut, including busy cuts with no scene report.
  Start after the initial RAM clear, at `any-power-on:4`. The power-up fill belongs to
  [Boot][boot]. Pending comes from occupancy in the cut itself, with no service forecast.
  Compare held effect count against its music writer. The effect sender and driver
  retain their own delivery and acknowledgement scopes.
- Compare the actual sample at each selected readiness read using the reported Intro event
  or `FlightReport::music_sample`. Intro local 105 and flight local 69 and 84
  have no subsequent offer before the observation. Compare those samples against the
  post-service live values at their cut, and preserve the old Intro sample at resumed work.
  The first Intro setup's clean interface sample is visible at movie 569. Its first offers
  reach the owner at 622. Native setup has no readiness read at 569. The cut union or sorted
  bag of offers cannot distinguish the loan and offer times.
- Compare per-cut ordered offers including their delays, and selections once at the
  scheduled service. Preserve each sender's typed offer report. Restore during title
  setup, after early Intro work, and during the flight set wait. Continue through the
  joined capture with one carried music owner. An Intro-to-Flight reset changes the set
  at `any-fly-to-ceres:0`. A reset on Flight's end changes the final Flight cut at local
  802. The following boundary at `any-ceres-arrival:0` must retain the same set and track.
- The private reference used source-supported scene report placements. The constructed
  vectors supply fixture reports and controlled music state. The production witness
  must use live producers and the actual Flow entry with declared platform timing.
  Keep existing indexed results, picture masks, and post-flight loans until their
  own reviewed replacements. The selected proof covers the music request schedule
  through flight. CPU timing prediction, waveforms, transport replies and new-game
  Arrival setup are separate claims.

The preceding private schedule receipt holds 18 constructed vectors and 57 cuts. It matches all
8,311 eligible recorded cuts for the carried music state, 7,739 service starts, 7,739
effect steps and five load returns. The preceding-record control matches the fuller
music state at 8,101 cuts. The schedule also checks three selected scene reads.
The capture evidence puts three effect steps before the final requested end, in
addition to ruling out extra effects at the two internal File Select waits.

## Integration references

The platform calls flow for front-end mode handoffs, shaft dispatch and departure cuts.
[Scene bridge](../../../../crates/game/src/production/scene_mode.rs) ·
[Front-end runner](../../../../crates/game/src/production/played/front_end/schedule.rs) ·
[Shaft dispatch](../../../../crates/game/src/production/escape_departure.rs) ·
[Departure runner](../../../../crates/game/src/production/played/departure/frame.rs)
