# The music request: mechanism spec

Mechanisms: types::bounded

How every part of the game asks for a change of music, when the change is heard, and what the
asker can read back while it waits. Each scene and boss that changes the music does it with rows
of this one request; their rows are the [senders' table](#the-senders-rows). The vectors are
[`scenarios/vectors/audio-music-request.toml`](../../scenarios/vectors/audio-music-request.toml)
for the request itself; each sender's row cites the vectors of its own spec that pin it, as
`[<vector file> <vector id>]`.

## Header

**The mechanism.** The music request, owned by the area crate `sound`, which receives every
request. The round that first needs it adds these types to `sound` before any sender uses them;
none exists yet:

- the request, `sound::MusicRequest`: a change (`sound::MusicChange`) and its delay
  (`sound::MusicDelay`);
- the reply, `sound::MusicReply`, defined with the request: whether a request still waits, and
  the set and track now current;
- the values they carry: `sound::MusicChange` (silence, a track, or a set to load),
  `sound::MusicTrack` and `sound::MusicSet` (the music bank's registry names), and
  `sound::MusicPasses` (a checked count of passes);
- whether a demo plays, the existing `sound::DemoPlayback`;
- the pass's input from its caller, `sound::MusicPass`: whether this pass runs the music service
  and whether it runs the effect step, a `bool` each;
- the pass's report, `sound::MusicPassReport`: `selection`, the change that took effect this pass
  or none, and `effects_held`, a `bool`, whether the effect sender is held this pass.

Every sender names these types and restates none of them.

A change that takes effect is the music-selection request on audio-transport's music line: the
`selection` the pass reports is what that line carries to the audio side, which
[audio-transport](audio-transport.md) states as absent within its own boundary today. Two replies
are distinct: `sound::MusicReply` is what a sender in the game reads (whether a request waits,
the current set and track), and the music line's existing reply in `sound`
(audio-transport's `PublishedReplies`, the resident reply) is what the audio side publishes back
on that line.

**Scope.** From the pass a sender asks for a change to the pass the change reaches the audio
side, the order in which requests that meet are served, the reply a sender reads while it waits,
and the short hold a change puts on the sound effects. It replaces each sender's own request and
reply shape, in its clean crate, and game's conversions between them:

- `scenes`: the explosion's `StationMusic` and `MusicDelay` (src/explosion.rs,
  src/explosion/events.rs, src/explosion/frame.rs, src/explosion/opening.rs); the flight's
  `FlightMusic` and `TuneDelay` (src/flight.rs, src/flight/state.rs, src/flight/stages.rs,
  src/flight/frame.rs); the intro's `IntroMusic`, `Tune`, `REQUEST_DELAY` and its helpers
  (src/intro.rs, src/intro/music.rs, src/intro/frame.rs, src/intro/opening.rs,
  src/intro/page_one.rs, src/intro/pages.rs, src/intro/report.rs); the title's `TuneRequest`
  (src/title.rs); the blackout's `Request::StopMusic` with `MUSIC_STOP_DELAY` (src/blackout.rs,
  src/blackout/scene.rs); `TrackReply` (src/music.rs); and the harnesses that read them
  (tests/screens_blackout_journey.rs, tests/screens_blackout_vectors.rs,
  tests/screens_explosion_vectors.rs, tests/screens_flight_vectors.rs,
  tests/screens_intro_two_part_frame.rs, tests/screens_intro_vectors.rs,
  tests/screens_title_vectors.rs);
- `actors`: `FightMusic` (src/ceres/ridley_phase.rs), `MusicStop` (src/ceres/ridley.rs) and
  `EscapeTrack` (src/ceres/warning.rs), their exports (src/ceres.rs) and tests/support/warning.rs;
- `game`: the front end's `Sound::IntroMusic` and its title and intro music (src/production/
  played/front_end.rs, front_end/cartridge.rs, front_end/intro.rs, front_end/tests.rs); the
  wiring that turns each request above into the audio side's input and supplies `TrackReply`
  (src/production/played/intro.rs, intro/tests.rs, flight.rs, flight/tests.rs, explosion.rs,
  warning.rs; src/production/blackout.rs); and the checkpoint test of `TrackReply`
  (src/exact/checkpoint/tests.rs);
- `verify`, the replay's users of those requests and replies: src/replay/blackout/observe.rs,
  src/replay/explosion.rs, src/replay/explosion/drawing.rs, src/replay/played/flight.rs,
  src/replay/played/flight/tests.rs, src/replay/played/intro.rs,
  src/replay/played/intro/delivery.rs, src/replay/played/screens.rs and
  src/replay/played/warning.rs.

**Reads.** From each sender, on a pass: the requests it makes (`sound::MusicRequest`), in its
order, and whether a demo plays (`sound::DemoPlayback`). From the pass's caller: `sound::MusicPass`.

**Reports.** To the audio side, on the pass a change takes effect: `sound::MusicPassReport`'s
`selection` (the track or silence it now plays, or the set it loads). To each sender that reads
it: `sound::MusicReply`. To the effect sender ([audio-transport](audio-transport.md)):
`sound::MusicPassReport`'s `effects_held`, on each pass it is held.

**Leaves to others.** Which requests a sender makes and on which pass, and what it does with the
reply: the sender's own spec, in its rows below. What a set and a track sound like, and what the
audio side plays while a set loads and after it: the sequencer (U2). How long a set's load lasts
in video frames: the pass that loads it runs long, and its extra frames are lag, borrowed until
T1. Whether a pass runs the music service and the effect step at all: the caller, as
audio-transport's `FrameCadence` borrows whether a frame runs a sender service. Which music a
room asks for: the rooms ([world-doors](world-doors.md)' `ArrivingMusic`, a row below;
[screens-arrival](screens-arrival.md), whose rows are not stated on this request yet).

**Notation.** A pass is one pass of the game's work: normally one video frame. Delays and
countdowns count passes. A pass runs, in order: the music service, then the game's work (where
senders ask and read the reply), then the effect step. "Waiting" means asked and not yet taken
effect, including the request whose countdown runs.

## The request

A request is a change and a delay:

- **change**, `MusicChange`: `Silence` (the music stops), `Track(MusicTrack)` (the loaded set's
  track plays) or `Set(MusicSet)` (a set of tracks loads; it plays nothing by itself);
- **delay**, `MusicDelay`: `Usual`, 8 passes, or `After(MusicPasses)`, a delay the sender names.
  A sender that would name fewer than 8 passes names 8. A usual request and a request after 8
  wait the same; they differ only when seven already wait (`RequestsWaitInOrder`,
  `TheEighthPlace`).

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| a named delay | `MusicPasses`, passes, 8 to 32,768 | `OldestCountsDown` |

`MusicPasses` uses the [shared checked range](cleanroom/MECHANISMS.md#checked-ranges). The
game raises any shorter delay to 8, so 8 is its least. Its most is 32,768 because a longer one
never comes due in the game: its countdown starts over each pass and the music never changes.

## The music bank

A set or a track in a request is a key of the music bank: `MusicSet` and `MusicTrack`, `sound`'s
own types, each a stable registry name the game imports and a pack may replace. The bank's row
type and the track and set names are `sound`'s; the rows below, with their places, are content,
imported at integration, and never constants in `sound`. Each track belongs
to one set and has a place among that set's tracks; the place is content, a column of the bank,
not part of the key. The audio side plays a track by its place in the set loaded when the track
takes effect, so a track asked while another set is loaded plays that set's track at the same
place. No sender does this. These are the rows the senders below use:

| Set | Track | Place in the set | Asked by |
| --- | --- | --- | --- |
| `title` | `opening_theme` | 1 | title `TitleLoads` |
| `title` | `title_theme` | 2 | title `SkipDims` |
| `opening_first` | `captivity` | 1 | intro `OpeningUnfolds` |
| `opening_second` | `galaxy_at_peace` | 1 | intro `OpeningUnfolds` |
| `intro_pages` | `pages_theme` | 1 | intro `PageOneIsMadeReady` |
| `ceres` | `station_theme` | 1 | flight `FlightIsMadeReady`, Ridley `BodyFadesIn` |
| `ceres` | `escape` | 3 | explosion `StationPictureArrives`, Ridley `WarningArt` |

## Memory

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| waiting requests | list of `MusicRequest`, oldest first, 0 to 8 | `RequestsWaitInOrder`, `TheEighthPlace`, `OldestCountsDown`, `TheReply` |
| requests left behind | list of `MusicRequest`, oldest first, 0 to 8 | `TheEighthPlace`, `TheReply` |
| countdown | `MusicCountdown`: `NotStarted`, or `Left(n)`, the passes left for the oldest waiting request, `n` 1 to 32,768; a row of the planned wait in frames, `types::wait` ([shared mechanisms](cleanroom/MECHANISMS.md), #1161) | `OldestCountsDown` |
| current set | `MusicSet`, or none before the first set loads | `TheReply`; the passage's `ArrivingMusic` |
| current track | `MusicTrack`, or silence | `TheReply`; the passage's `ArrivingMusic` |
| effect hold | `MusicEffectHold`, passes, 0 to 8; a row of the planned wait in frames, `types::wait` (#1161) | `ChangesHoldTheEffects` |

These are the mechanism's State: a caller can set any combination the table allows, read it
back, carry it forward and restore it. The waiting requests and those left behind together hold
at most 8. With no request waiting, the countdown is `NotStarted`; eight wait only while the
oldest counts down (`Left`). A new game's power-on State is: none waiting, none left behind,
`NotStarted`, no set, silence, no hold. Requests are left behind only as `TheEighthPlace` says,
which no sender reaches.

Until `types::wait` lands, this round holds the countdown's `n` and the hold as checked ranges
(`types::bounded`); once it lands they are its rows. The countdown starts at its
request's delay, at most 32,768, and the request takes effect on the pass it would reach 0, so it
holds 1 to 32,768. The hold's top is 8 because each change sets it to 8; it counts down to 0.

## Rules

### RequestsWaitInOrder
- kind: mechanic.
- summary: requests wait in the order they are asked, and each takes effect in turn; a later
  request never overtakes an earlier one.
- switch: none.
- A request asked while a demo plays → dropped [C-demo-dropped].
- A request, no demo, fewer than seven waiting, none left behind → joins the end of the
  waiting requests [C-join-order, C-six-join, C-explosion-run].
- A `Usual` request, no demo, seven waiting, whether or not one or more are left behind →
  dropped; the seven and those left behind are left [C-seven-drop, C-seven-left-behind-drop].
- A request with a named delay, no demo, seven waiting; any request, no demo, eight waiting; or,
  no demo, one or more left behind and either a named delay or fewer than seven waiting →
  `TheEighthPlace`.
- So several requests asked on one pass take effect in that order, one after another, each
  after its own delay counted from the pass the one before it took effect (`OldestCountsDown`).
- checked: constructed (C-demo-dropped, C-join-order, C-six-join, C-seven-drop,
  C-seven-left-behind-drop, C-explosion-run).

### TheEighthPlace
- kind: quirk.
- summary: the game has eight places for requests; filling the eighth can leave requests behind,
  which the reply still counts but which never play, until later requests take their places.
  No current sender reaches it.
- switch: none.
- A request with a named delay, no demo, seven waiting, none left behind → it joins as the
  eighth; if the oldest's countdown is `NotStarted`, all eight are left behind at once, none
  waiting, and none of them ever starts [C-eighth-joins-counting, C-eighth-strands].
- A request with a named delay, or a request with fewer than seven waiting, no demo, one or more
  left behind → the oldest left behind is lost and the request joins the end of the waiting
  requests; then as above if eight wait with the countdown `NotStarted`; if eight then wait with
  the oldest counting, it keeps counting [C-left-behind-replaced, C-seven-left-behind-named].
- A request, no demo, eight waiting (the oldest counting down), none left behind → the request
  is lost; the oldest stays waiting and counting; the seven after it are left behind
  [C-ninth-lost].
- Requests left behind take no part in `OldestCountsDown`; the reply counts them
  (`TheReply`), so a sender waiting for none to wait waits on until each is lost.
- checked: constructed (C-eighth-joins-counting, C-eighth-strands, C-left-behind-replaced,
  C-seven-left-behind-named, C-ninth-lost).

### OldestCountsDown
- kind: timing.
- summary: at the start of each pass the oldest waiting request starts its countdown, or counts
  one pass down, and takes effect when it reaches zero.
- switch: none.
- The music service, none waiting → no change; the countdown `NotStarted` [C-idle].
- The music service, the countdown `NotStarted`, a request waiting → the countdown starts at the
  oldest request's delay (8 for `Usual`); no change this pass [C-start, C-start-named,
  C-start-longest].
- The music service, the countdown `n` over 1 → `n − 1`; no change [C-count, C-count-longest].
- The music service, the countdown 1 → the oldest request leaves the waiting requests and takes
  effect this pass (`TrackTakesEffect`, `SetTakesEffect`) [C-track-effect, C-set-effect].
- A pass that runs no music service → the countdown and the waiting requests are left; requests
  still join [C-no-service].
- So a request asked on pass `p`, with none waiting, takes effect on pass `p + 1 + d` for its
  delay `d`: 9 passes later for `Usual` [C-explosion-run, C-flight-run, C-title-run].
- checked: constructed (C-idle, C-start, C-start-named, C-start-longest, C-count,
  C-count-longest, C-track-effect, C-set-effect, C-no-service, C-explosion-run, C-flight-run,
  C-title-run).

### TrackTakesEffect
- kind: mechanic and output.
- summary: a track or silence is heard from the pass it takes effect, and the next request
  starts its countdown on that same pass.
- switch: none.
- The oldest request `Track(t)` or `Silence` takes effect → the audio side plays `t` (its place
  in the loaded set), or stops the music, from this pass; the current track `t`, or silence; the
  current set left. If another request waits, its countdown starts at its delay this pass;
  otherwise `NotStarted`
  [C-track-effect, C-silence-then-next, C-explosion-run].
- checked: constructed (C-track-effect, C-silence-then-next, C-explosion-run).

### SetTakesEffect
- kind: quirk and output.
- summary: a set loads on the pass it takes effect, and the next request starts its countdown
  only on the pass after, one pass later than after a track.
- switch: none.
- The oldest request `Set(s)` takes effect → the audio side loads `s` this pass; the current set
  `s`; the current track left; the countdown `NotStarted`, so a request still waiting starts on
  the next pass [C-set-effect, C-set-then-start, C-flight-run, C-explosion-run].
- So a set and then a track after 14, asked on one pass `p` with none waiting, load on `p + 9`
  and play on `p + 24` [C-flight-run].
- checked: constructed (C-set-effect, C-set-then-start, C-flight-run, C-explosion-run).

### TheReply
- kind: output.
- summary: a sender can read whether any request still waits, and the set and track now
  current.
- switch: none.
- A sender reads the reply during the game's work → `waiting` true while one or more requests
  wait or are left behind, those asked earlier in the same pass included; a request whose
  change took effect at this pass's start no longer waits. The current set and track are as this
  pass's music service left them [C-join-order, C-track-effect, C-explosion-run, C-flight-run,
  C-title-run, C-left-behind-replaced].
- So a sender that asks on pass `p` and then waits for none to wait reads `waiting` false first
  on the pass its last request takes effect, unless requests are left behind [C-explosion-run].
- checked: constructed (C-join-order, C-track-effect, C-explosion-run, C-flight-run,
  C-title-run, C-left-behind-replaced).

### ChangesHoldTheEffects
- kind: quirk.
- summary: each change of music holds the sound effects for 8 passes, from the pass it takes
  effect.
- switch: none.
- A change takes effect → the effect hold 8, whatever it was [C-track-effect, C-hold-restarts].
- The effect step, the hold `h` over 0 → `h − 1`; the effect sender runs no service this pass,
  and each of its three request lines carries absence [C-hold-counts, C-track-effect].
- The effect step, the hold 0 → the effect sender runs its service as usual
  [C-hold-free].
- A pass that runs no effect step → the hold is left [C-no-effect-step].
- So the passes on which a change takes effect and the seven after it run no effect service;
  the eighth after it runs one [C-explosion-run].
- checked: constructed (C-track-effect, C-hold-restarts, C-hold-counts, C-hold-free,
  C-no-effect-step, C-explosion-run).

## The senders' rows

Each row is one sender's use of the request: on the pass its entry names, its requests in order,
and where it reads the reply. A delay of 8 is `Usual`; 14 is `After(14)`; `After(8)` is written
out where a sender names 8 itself. The rows replace the
senders' own request types; each sender's spec points here from its header and keeps its
entries' rules.

| Sender's entry | On the pass | Requests, in order | Reads the reply | Pinned by |
| --- | --- | --- | --- | --- |
| title `TitleLoads` | the load's frame finishes | `Set(title)` 8, `Track(opening_theme)` 8 | no | [screens-title.toml R-two-frames] |
| title `SkipDims` | the skipped opening reaches dark | `Track(title_theme)` 8 | no | [screens-title.toml R-skip-dark] |
| intro `IntroBegins` | the intro begins | `Silence` 8, `Set(opening_first)` 8 | `OpeningUnfolds`, while `OpeningLoads` | [screens-intro.toml R-begins, R-opening-loads] |
| intro `OpeningUnfolds` | the opening's pause ends | `Track(captivity)` 8 | no | [screens-intro.toml R-first-tune, C-wait-zero] |
| intro `OpeningUnfolds` | the first tune's hold ends | `Silence` 8, `Set(opening_second)` 8, `Track(galaxy_at_peace)` 14 | while `SecondTuneLoads` | [screens-intro.toml R-second-tune, C-first-tune-zero] |
| intro `PageOneIsMadeReady` | page 1 is made ready | `Silence` 8, `Set(intro_pages)` 8, `Track(pages_theme)` 14 | `PageOneBegins`, while `PageOneLoads` | [screens-intro.toml R-page1-ready, R-page1-loads] |
| intro `PressTurnsThePage` | page 6 begins | `Silence` 8 | no | [screens-intro.toml R-page6-begins] |
| flight `FlightIsMadeReady` | the flight is made ready | `Set(ceres)` 8, `Track(station_theme)` 14 | `PictureAppears`, while `WaitingForMusic` | [screens-flight.toml R-setup, R-wait, R-appear] |
| explosion `StationPictureArrives` | the station's setup completes | `Silence` 8, `Set(ceres)` 8, `Track(escape)` 14 | `StationAwaitsMusic`, while `WaitingForMusic` | [screens-explosion.toml R-setup, R-music-waits, R-music-ready] |
| blackout `DepartureHandoff` | the save completes | `Silence` 8 | no | [screens-blackout.toml B-save-finish] |
| Ridley `RidleyPlaced` | he is placed | `Silence` 8 | no | [boss-ceres-ridley.toml K-placed] |
| passage `ArrivingMusic` | `Arriving`'s second frame of work, the next room naming a set `s` not current | `Silence` 8, `Set(s)` 8 | its current set, on that pass | [world-doors.toml loading-waits, music-set-same, music-set-none] |
| passage `ArrivingMusic` | the frame of work in `Music { started: false }` that finds none waiting, the next room naming a track `t` not playing with its set | `Track(t)` `After(8)`, or `Silence` `After(8)` for the room's silence | `Landing`, while `Music { started: false }`; its current set and track, on that pass | [world-doors.toml music-ready, music-track-same, music-track-no-set, music-silence, music-track-none] |
| Ridley `BodyFadesIn` | he turns tangible | `Track(station_theme)` 8 | no | [boss-ceres-ridley.toml F-body-last] |
| Ridley `WarningArt` | the warning's final art run | `Track(escape)` 8 | no | [boss-ceres-ridley.toml WX-heading] |

Each sender that reads the reply waits while `waiting` is true and moves on on the first pass it
is false. With none waiting before, the flight's wait ends on the 24th pass after it asks, the
explosion's on the 32nd, the opening's first wait on the 17th and its second and page 1's on the
32nd ([C-flight-run], [C-explosion-run]).

## Order that matters

Within a pass: the music service, then the game's work, in which each sender's requests join in
the order it asks them and the reply counts every request asked before it is read, then the
effect step. A change that takes effect at a pass's start is heard from that pass, and the
effect step of that same pass is the first one held.
