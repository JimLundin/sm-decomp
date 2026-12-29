# From the elevator to the Landing Site, decode and replay evidence

Companion to the [departure contract](../../screens/screens-departure.md). Observer and integrator
only.

## Coordinates

Row `chain-any-0011-DF45`, movie coordinate equal to cut plus 13,072, as in the
[blackout notes](screens-blackout.decode.md#coordinates). The record ends at cut 2123.

| Row cut | What the cut proves |
| --- | --- |
| 242 | The blackout dispatches and the station takes the cut: one random draw. |
| 243 to 250 | The station's dark opening, eight finished cuts with no draw. |
| 251 | Setup begins, unfinished: `$078D` (entry door) cleared, no draw. |
| 252 to 282 | Setup continues unfinished, no draw. |
| 283 | Setup finishes with two counted frames: one draw. |
| 306 to 332, 333 | A stall in the running station: no draws, then one on the finishing cut. |
| 1004 | The station blanks and hands off. |
| 1005 | The flight's first cut, unfinished: one draw. |
| 1006 to 1013, 1014 | Setup lag cuts, then the finishing cut with no draw. |
| 1015 onward | Each finished flight cut after a finished cut draws once. |
| 2123 | The flight asks for the load and restores energy (`$09C2` 24 to 99). |

## What it replaces

Game's scheduling of the two scenes and the loader in
`crates/game/src/production/played/departure.rs` (`Run::advance`, `from_station`), and its two
rules there that screens-explosion's G3 names: `draws_random` becomes `CinematicRandomDraws`,
and `preparing` (the entry door cleared as the station is prepared) becomes
`EntryDoorForgotten`. The fault `departure-station-cuts-skip-their-draws` guards the draws: game
advances the random sequence on each station cut the model says draws.

## Sources

| Entry | Original sources |
| --- | --- |
| SceneTakesTheCut | [Bank 82](https://patrickjohnston.org/bank/82/) main loop dispatches game state $22, whose handler [Bank 8B](https://patrickjohnston.org/bank/8B/) $8B:A35B runs the cinematic function at `$1F51`: `$8B:C11B` from cut 241 (the station's initial function, installed by the blackout), `$C2E4` from 283, and later the flight's functions (`$C699` on 1004, `$C79C` on 1014) through `$CADF` (the flight's load of game data) on 2123, which sets game state 6. The flight inherits `$05B6`, Health, the palette and OAM the station leaves; game's `zebes::State::start` takes them from the station. |
| CinematicRandomDraws | $82:894F draws one random number per main-loop frame before the game-state dispatch. The record fixes on which cuts those frames land: the station's dark opening draws only on its first cut, the station's later frames land their draw on the finishing cut, and the flight's on the cut that begins the frame. The counts above are from `$05E5` with the sequence of [shared-random](../../game/shared-random.md). |
| EntryDoorForgotten | The forgetting: `$8B:C139`, in the station's setup after the nine-frame wait (`$8B:C11B`), zeroes the door pointer `$078D`, which goes from `$AB58` to 0 on cut 251 and stays 0 through 2123. The Landing Site load: `$82:8032..803B` selects load station 12h (the gunship's landing), and `$82:805B` calls `$80:C437`, which writes `$078D` from that station's entry (`$80:C4C5` + 12h × Eh: door `$88FE`) before `$80:A07B` starts gameplay and the room's door header is read (`$82:DE17`). So the load replaces the door rather than reading it: `any-zebes-arrival` holds 0 on its cut 0 and `$88FE` from cut 1. The door this domain hands the load is the forgotten one, and no original routine reads it there. |

## Harness note

Compare per cut from 242 to 2123: `$05E5` (the random number) and `$078D`. Inputs are the
cut kind from `lean.txt`, the station's stage (dark 242 to 250, setup 251 to 283, running to 1004,
handed off from 1005) from [screens-explosion](../../screens/screens-explosion.md)'s state, and the
flight's load request on 2123 from [screens-zebes](../../screens/screens-zebes.md). The observer's
reference model ($TEMP/collab/screens-departure-1018-ref/) agrees with all 19 vectors and
with 3,764 of 3,764 comparisons (1,882 cuts each for the random number and the door), against
1,957 for a model that changes nothing. No loader cut is in the record; the loader arms are
constructed.

The four stages map onto the explosion's spec on main (`SceneStartsDark`, its Stage and Dark
wait): Dark is `Pending` with dark frames left above 0, Setup is `Pending` with no dark frames
left, Running is `WaitingForMusic` through `Dimming`, and HandedOff is `Complete`, after
`BeginZebesFlight`. The stage is read as the cut begins. The dispatch cut begins `Pending` with
9 dark frames left; the departure's own first cut State marks it, where game's `draws_random`
reads `DarkFrames::OPENING` with `work_ready`. The two agree on every reachable cut, as the
dispatch cut begins new work and a stalled dark cut leaves the wait at 9 but clears new work.
The explosion's #1091 output (whether a cut draws, and its light as the colour effect) leaves
the stage as it is, so the departure keeps reading the stage.

The hand-on values on the HandedOff cut are game's `explosion::State` at that cut: `$05B6`
(12,738 on 1004, not the dispatch's 12,034, because setup counts two frames on 283, the count
screens-explosion G1 leaves to T1), Health, the subtitle choice, the palette and OAM it last
published, the colour effects' places (`effects`, with `E1B8` running, as screens-explosion's
gaps hand them to the flight), and its destination (`StationStart` for the Ceres start). The
explosion's spec says the scheduler carries the destination through both scenes: game keeps it
beside the station's State from the blackout's route, and this domain reads it on the hand-off
cut.

Loader cuts. Game's `Input::Loader` clears `work_ready` after every accepted loader cut, and
accepts `Work::Hold` before the open, after which it refuses the Open. The spec refuses any
continuing work before the open. The two differ only for a Hold before the open, which is
unreachable: the loader's first cut after the flight's last finished cut is its Open. The
integrator refuses it. A scene cut while Loading is refused in game by the flight
(`zebes` returns `LandingSiteLoader`); the spec refuses it here.

## Left in game

- **The rest of the room and run, as wiring.** Game's `Carry` and `Room` carry these to their
  readers without a rule from this domain. The room id, the doorway, the camera and Samus's
  position and the station index go to the Landing Site load. The active and saved area maps
  and the shadow tilemaps go to the Landing Site load and the HUD's map. The run's progress
  goes to run progress and save files, and the cartridge to save files. The random value goes
  to the random sequence and the loader; this domain says only when it advances. Video memory
  and the last committed registers go to the display. The entry door alone is State here.

- **Display selection.** `display::opening` sets the tile configuration for the flight view on
  the setup cut and at the flight's start, under forced blank. It is encoding of a view the
  scenes choose, while the screen stays blank until the scene lights it.
- **Each scene's publication.** `display::station` and `display::flight` turn the scenes'
  picture values into registers, palette and OAM on finished cuts. They are encoding.
- **The BG2 shadow fill** (`0x002f`, on the station's page install) fills the pending Landing
  Site shadow with a blank word. It is content for the Landing Site load, not a rule here,
  unless the load shows it before replacing it.
- **Energy into progress.** Game keeps the run's held energy apart from Health and copies one
  into the other at the dispatch and at the flight's hand-off. The original has one word
  (`$09C2`), so the copy is wiring between game's two holders (#1088), and the flight's
  `RestoreFullEnergy`, which Health plays as `EnergyRefilled`, is the behaviour. Her start of
  play as the load begins is Health's `PlayStarts` at the load's moment. Until the load states
  that moment, game refuses every loader cut after the open (`Fault::LandingSiteStart`), so
  replay reaches D-loader-opens' Continue arms only through the vectors.

## Refill source and checkpoint witness

Run Progress stays with the run through the station and flight. Read its capacity at the
cut that asks to refill Health. The scoped replay compares the resulting energy with the
record. A constructed production case uses carried capacity 299, an old station maximum
of 99, an old flight maximum of 199 and current energy 61. Start flight on the station's
handoff cut and drive it to the refill. Restore the old completed-station checkpoint and
repeat. Also restore the old flight checkpoint before refill and run its next cuts to the
request. All paths must give Health the same fill to 299, with the same remaining Health
fields as a normal refill. Include the first flight cut and the loader request in the
comparison. Preserve the old maximum slots on admission and serialization, or review an
explicit versioned migration that accepts those checkpoints. An old maximum cannot set
the refill target.

## Verifier source reference

The scoped verifier checks `CinematicRandomDraws`, `EntryDoorForgotten` and
`SceneTakesTheCut`.
[Scoped replay](../../../../crates/verify/src/replay/departure/scoped.rs)

## Station display selection (leak 23)

The cut-start state distinguishes setup from running. The first nine station cuts,
242 through 250, retain the carried view under blank. Setup begins on 251 and its first
finished publication is 283. Running includes
unfinished and finished work at 306 and 333. Flight begins with setup lag on 1005,
following the station end at 1004. The first flight frame finishes on 1014.

Game currently selects `ShipWithSprites` in `station_opening` on setup, including stalled
setup. `display::opening` selects the affine plane with objects and no secondary screen
in staged and committed registers, under forced blank. The stage becomes running when
setup completes, so later cuts go through the station's own picture publication.
`Carry::start_flight` selects `MosaicPage` in the same display receiver before advancing
flight. A rejected destination never calls it. The [Bank
8B](https://patrickjohnston.org/bank/8B/) sources are
`$8B:C11B..C125`, which finishes the opening wait and calls `$8B:819B` to select the
station view, and `$8B:C699` calling `$8B:8230` for the flat flight view. The lean
record checks their display shadows `$0051,$0055,$0058,$005D,$005F,$0069,$006B`:
Cuts 242 through 250 carry the prior view and forced blank. Cuts 251 through 283
select the affine plane and sprites with forced blank, including lag at 251. Cuts
1005 through 1014 select the mosaic page with forced blank. The final station cut at 1004
still has the outgoing layer
configuration. The record checks display shadows. The direct register write paths for
the two setup cuts come from the source and the current adapter. The 52 sampled
cuts check 364 fields. The reference holds 364 of 364. Carrying each prior
cut's fields forward holds 354 of 364. Comparing the carried palette and sprite
picture with every unfinished running cut from 306 through 332 holds 27 of 27.
Both are checked together, against the publication at 305. The completed cut
at 333 changes the combined picture.

Keep the station and flight display encoders. The scheduling output names the opening
view; the encoder owns register, background and sprite encoding. A lowered sprite
payload must preserve the published picture. The current adapter carries game OAM;
the clean boundary must define the clean representation or carry the picture opaquely
through the scheduling fixture. A missing lossless representation is a gate finding,
and production entry migration stays on #1193(c). The known invalid paths are covered
by refused destination, load before its first new-work opportunity, load continuation
before open, duplicate open, loader work before Loading and scene work during Loading.
The positive continuation path has vectors only; the played boundary stops after open.
The producer never asks to load on an unfinished flight cut. No recorded route exercises
that invalid combination. The round preserves the existing acceptance boundary.

## Station end report and cut-start observation

The last station work is shaft cut 1004. It publishes the outgoing station picture
and reports `BeginZebesFlight`. The first flight work is the unfinished cut 1005.
At its beginning, the station's already reported completion and carried entry are
available. That observation selects flight, its mosaic opening and its first random
draw together. During setup, the same opening-stage observation selects station
work and the station's opening view. A refused destination selects neither flight
work nor a new view.

The legacy broad `SceneReport` API also accepts a station observation or a repeated
station hand-on while DepartureScene is already Flight. It discards the payload and
takes an ordinary flight cut with no load request, including the ordinary draw and
next-work update. No production caller can emit this input: `Run::scene_cut` obtains
the report from its actual scene, starts flight and installs both copies of the active
owner on the same successful path, and supplies a flight report on later cuts. Restore
validates the owner pairing and reconstitutes a pending station hand-on only for a
completed station that is still carried as Station. Preserve the old result where the
legacy API remains callable. An owner-specific boundary can exclude the combination.
This fallback is independent of refusing a wrong-owner mode end.

## Integration references

- [game/src/production/played/departure.rs](../../../../crates/game/src/production/played/departure.rs)
  - `CinematicRandomDraws` (`Run::scene_cut`)
  - `SceneTakesTheCut` (`Fault::Timing`, `Run::load`, `Run::scene_cut`, `hands_on`)
