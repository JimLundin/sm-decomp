# Which scene plays, decode and replay evidence

Companion to the [mode contract](modes.md). Observer and integrator only.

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

[boot]: screens-boot.decode.md
[title]: screens-title.decode.md
[file]: screens-file-select.decode.md
[opts]: screens-options.decode.md
[intro]: screens-intro.decode.md
[flight]: screens-flight.decode.md
[arrival]: screens-arrival.decode.md
[blackout]: screens-blackout.decode.md
[departure]: screens-departure.decode.md
[zebes]: screens-zebes.decode.md

[Bank 82](https://patrickjohnston.org/bank/82/) dispatches the phase at `0998`. The cinematic
scenes under 1Eh and 22h share that phase word. [Bank 8B](https://patrickjohnston.org/bank/8B/)
owns their cinematic functions. The hand-off timing and producer links above distinguish the
published owner from the first work of the next scene. The station is the notable join where the
phase word changes at shaft cut 240, the cinematic function is installed at 241, and the station
first takes work on 242. Its raw phase word alone cannot identify that hand-on.

## Integration comparison

Compare the current owner and hand-on only. Use the above observations of the outgoing cuts and
existing scene witnesses for the carried values. Leave each scene's individual field masks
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

## Connected running order
The running vectors name the lock row `chain-any-0003-DFD7` as Ceres running.

Observer, integrator and gate material. Keep this section outside the export.

- Bank [82](https://patrickjohnston.org/bank/82), page SHA-256
  `a925e5aca5ee4596616fad8ff0c3f628bc86451ab583bb704a26f5ac412417f6`.
  Samus current-state handler at $82:8B58, before contact/enemy work and the new-state
  handler at $82:8B69. Scrolling is at $82:8B8A, drawing at $82:8B98. In bank 90,
  $90:A404..A419 checks the contact qualifiers and $90:E73B advances the live clip.
  See the Appearance decode for the carried clip cues and Movement decode for the early
  map read. The native turn never calls a pure Appearance look-ahead as a separate turn.
- The authenticated packets `connected-ordinary-v1` and `connected-run-slope-v1` supply
  current snapshots and their hashes. evidence.py checks all 227 member hashes and
  compares position ($0AF6..0AFC) and playhead ($0A94/96) over the 25 consecutive cuts.
  Previous position at Movement, previous playhead at Contact and Animation, and completed
  position at Camera each agree 25/25. Previous position substituted at Camera agrees 0/25.
  This establishes what each consumer reads. It cannot establish Appearance before Camera
  as a data dependency when joined through a completed Movement result.
- The existing 9-cut witness compares 153 fields and 36 outputs and restores 9 times.
  Its extra publication test reports five holds, four advances, wrap at 14 and a single
  Contact at 10 with graphics and Footstep offer. Audio delivery is outside this case.
  The 16-cut witness compares 272 fields and 64 outputs and restores 16 times. The
  indexed case retains its authentic conditions and the stale-Run fault at 141.
- The early-map fixture compares both axes, complete exploration and 15 cells at 79 and
  80. Early versus completed position differs only at 79. This is the existing
  wrong-sample fault witness, not evidence that a whole HUD turn has to run before
  Appearance. At 79 the case compares all selected carried owners, at 80 only the map.
  Preserve each cut's admitted producers and present output mask.
- The schedule is the model's typed output. Keep the scope admission, unauthorised-input
  refusal and candidate commit in game. A pure lookup against carried Appearance can
  run before Movement; the live appearance state advances only once. Begin with the
  existing scopes and receipts, include checkpoint restoration, and run the existing
  map-position mutant after imports. Plant a stale camera-input fault and require a
  first-camera-field difference in the running window. A pure permutation of independent
  consumers would be a poor fault control.

## Flow migration and saved routes

The options and save-file authorities are [OptionsBegins and OptionsLeave][opts] and
[StartRoute](save-files.md#startroute). For Intro the last options fade is 567 and the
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
