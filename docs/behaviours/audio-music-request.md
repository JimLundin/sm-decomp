# The music request

## Header

Area crate: `sound`. This is the mechanism spec for the music offered by the scenes,
rooms and actors. The [senders' rows](#the-senders-rows) give their selections and delays.
The [vectors](../../scenarios/vectors/audio-music-request.toml) exercise the mechanism with
invented sets and tracks. The opening journey supplies the recorded cuts.

Mechanisms: types::bounded

**Reads.** Each sender gives ordered `sound::MusicRequest` offers and its
`sound::DemoPlayback` status. Demo playback is the game mode. Scripted input as
part of intro work is a separate input. The frame owner admits the opportunities in
[Order that matters](#order-that-matters). The platform supplies the admitted timing of a set
load's completion.

**Reports.** The offer's sender receives `sound::MusicOfferResult`. The reply a scene or room
reads is `sound::MusicReply`. The sound side receives the `sound::MusicSelection` selected at
service. The effect sender receives `sound::MusicEffects` on each admitted effect step.
Add `sound::MusicSelection`, `sound::MusicTrackSelection`, `sound::MusicAdmission`,
`sound::MusicOfferResult` and `sound::MusicQueueSize` to the receiving crate before their
callers use them. The music importer supplies the resolved track selection in
`rooms::doors::RoomMusic`.

**Scope.** The request owner starts at power-on and carries its state through the title,
file select, options, intro and flight to Ceres. It supplies the reply throughout this run.
A seed for a scoped run admits one checked `sound::MusicRequestState` before resuming work.
Restoring a cut carries the same state and each already sampled reply. The retained
differences list names the separate start and passage boundaries.

This round replaces the broad closure on `sound::MusicRequestState::pass` and the public
waiting lists in `crates/clean/sound/src/music_request.rs`. It replaces the repeated request
constructors and the differing report labels for the senders below in `scenes`, `actors` and
`rooms`. It replaces the platform-supplied music reply in game's front end and flight
continuations (`production/played/front_end`, `production/played/intro.rs`,
`production/played/flight.rs` and the matching files under `frame`) and the replay's reply
loan in `played/screens.rs` and `played/flight.rs`. The bank encoding belongs to the shared
music catalogue and replay adapter. Its scope includes the per-sender station selection
projection and delay encoding.

**Leaves to others.** The senders own what they ask for and when they read the reply.
[Modes](modes.md) owns scene admission and handoffs. The room's ordering belongs to
[play](running-frame.md). The frame owner, through that schedule, receives timing
admitted by the platform. The music mechanism reports progress for the schedule
to carry and apply.
CPU timing and the length of the sound driver's load are T1. The sequencer and arrangement
are audio's. [Audio transport](audio-transport.md) owns the effect senders and the separate
reply from the resident arrangement.

**Notation.** A pass is one turn of frame work. It can span several video cuts. Delays count
music services. The effect hold counts effect steps. Waiting requests can still take effect.
Requests left behind still count in the reply and cannot take effect. An offer joins when
it takes a place even if filling that place leaves it behind.

## Request and bank

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| change offered | `MusicChange`, one offer of `Silence`, a track by bank name or resolved track selection, or a `MusicSet` | bank lookup and admission |
| admitted selection | `MusicSelection`, silence, a set or a `MusicTrackSelection` | `OldestCountsDown`, `TrackTakesEffect`, `SetTakesEffect`, audio output |
| delay offered | `MusicPasses`, 8 to 32,768 services inclusive | `OldestCountsDown` |
| admission | the offer's `MusicAdmission`, `DropAtSeven` or `KeepAtSeven` | `RequestsWaitInOrder`, `TheEighthPlace` |
| result of one offer | `MusicOfferResult`, `Joined`, `Dropped`, `Lost` or `IgnoredInDemo` | offering sender |
| a place in a set | `MusicPlace`, 1 to 65,535 pieces inclusive | the music bank, `TrackTakesEffect` |
| a waiting or left-behind count | `MusicQueueSize`, 0 to 8 requests inclusive | `RequestsWaitInOrder`, `TheEighthPlace`, `TheReply` |

The counts use the [shared checked range](cleanroom/MECHANISMS.md#checked-ranges).
A sender that names fewer than 8 services uses the minimum of 8, `MusicPasses::MINIMUM`. With a
longer delay than
32,768 the original never advances the countdown. The checked range also bounds the
countdown used here. A set's pieces start at place 1. The range lets a content pack supply
up to 65,535 ordered pieces. An individual set supplies its own available places.

The usual constructor gives a selection a delay of 8 and the `DropAtSeven` admission.
The stop constructor gives the usual request for silence. The set-then-track constructor
makes a usual set request and a track request. The caller supplies the delay and admission
of the track request. These constructors belong to `sound` and each scene lists its offers
in its report's `music` output.

An imported bank declares its set names and track rows. A `sound::MusicBankRow` gives
either a shared track or a local place in one of the bank's sets. A local row can supply
a display name. A set can have no named local pieces. A set and place identify a unique row.
An offered name identifies one shared track or one local place. Import validates these
relationships before the bank is used.

A scene reports its original offer, including a named track when it supplied one. The
bank resolves the offer before it enters the request mechanism. A
`MusicTrackSelection` holds a shared track identity or the local `MusicPlace`.
A direct offer of a resolved track or local place already supplies that choice. The same
`MusicSelection` goes in the queue, survives a checkpoint, and reaches the sound side
when selected. The reply holds that same track identity. A caller can ask the bank for
the label of a local selection in the reply's current set.

### BankSelection
- summary: a set supplies the pieces at its places and every set can play the shared pieces.
- kind: mechanic and output.
- switch: none.
- Named track offered from the admitted bank → admit its shared identity or local place
  [C-bank-named-offer, C-bank-shared-offer].
- The selected change names a track → the sound side receives its shared identity or
  local place and the reply carries that selection [C-bank-local-choice, C-bank-shared-offer].
- A set changes while a choice is current → keep silence, the shared identity or the local
  place. For a local choice, the current set supplies its label if the place has a named row
  [C-bank-track-name-follows-set, C-bank-unnamed-place, C-bank-shared-stays].
- The current set is absent or provides no named row at the current place → the reply
  still gives the selected place. Its label is absent [C-bank-unnamed-place, C-bank-missing-place].
- Bank rows repeat a set's place, assign a name to different choices or give a place
  outside its range → refuse the content at import [C-bank-refuse-duplicate-place,
  C-bank-refuse-conflicting-name, C-bank-refuse-invalid-place].
- An offered set or track name has no bank entry → fail offer preparation before admission
  [C-bank-refuse-unknown-offer, C-bank-refuse-unknown-set].
- checked: constructed (C-bank-named-offer, C-bank-shared-offer, C-bank-local-choice,
  C-bank-track-name-follows-set, C-bank-unnamed-place, C-bank-missing-place,
  C-bank-shared-stays, C-bank-refuse-duplicate-place, C-bank-refuse-conflicting-name,
  C-bank-refuse-invalid-place, C-bank-refuse-unknown-offer, C-bank-refuse-unknown-set).

| Set | Track | Place in the set | Asked by |
| --- | --- | --- | --- |
| `title` | `opening_theme` | 1 | title `TitleLoads` |
| `title` | `title_theme` | 2 | title `SkipDims` |
| `opening_first` | `captivity` | 1 | intro `OpeningUnfolds` |
| `opening_second` | `galaxy_at_peace` | 1 | intro `OpeningUnfolds` |
| `intro_pages` | `pages_theme` | 1 | intro `PageOneIsMadeReady` |
| `ceres` | `station_theme` | 1 | flight `FlightIsMadeReady`, Ridley `BodyFadesIn` |
| `ceres` | `arrival` | 2 | the Ceres arrival |
| `ceres` | `escape` | 3 | explosion `StationPictureArrives`, Ridley `WarningArt` |
| `ceres` | `time_up` | 4 | the station's explosion after time runs out |

The shared pieces are `fanfare`, `item_fanfare`, `elevator` and `before_the_statues`.
The [retained differences](audio-music-request.gaps.md) name senders that still need their
own rows.

## Memory and checkpoints

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| waiting changes whose countdown has yet to start | ordered `MusicSelection` values with their `MusicPasses` delays, oldest first | `RequestsWaitInOrder`, `TheEighthPlace`, `OldestCountsDown`, `TheReply` |
| changes left behind | one `MusicQueueSize` count of requests that cannot take effect | `TheEighthPlace`, `TheReply` |
| active change and progress | one `MusicSelection` with `MusicPassesLeft` of 1 to 32,768 services inclusive, or a set still loading. It is first among the waiting changes. Absent until a countdown starts | `OldestCountsDown`, `SetTakesEffect`, `TheEighthPlace`, `TheReply` |
| current set | `MusicSet`, or none before the first set load | `BankSelection`, `TheReply` |
| current track selection | `MusicHeard`, silence or a `MusicTrackSelection` | `BankSelection`, `TheReply` |
| effect hold | `MusicEffectHold`, 0 to 8 effect steps inclusive | `ChangesHoldTheEffects` |

The countdown and hold use `types::bounded`. A change reaches its effect when its last
service is spent. A hold runs down to zero.
An active change keeps its remaining services or pending load. The original offer delay has
already served its purpose.

### MusicStateAtACut
- summary: the queue keeps its place as the picture changes or a pass spans several cuts.
- kind: timing.
- switch: none.
- Power-on → empty waiting and left-behind requests, no countdown or set load, no current
  set, silence and a hold of zero [C-power-on].
- Accept an offer → retain its change and its delay until it starts. Admission applies only to
  the offer. While counting down, retain the change and the services remaining
  [C-same-delay-offers, C-longer-limited-at-seven, C-longer-limited-joins, C-ninth-lost].
- Admit or restore state → the active change, waiting changes and those left behind
  together occupy at most eight places. A countdown belongs to an active change. Eight
  waiting changes require the oldest to be counting or loading its set. A pending set load
  requires a current set. That selection identifies the set being loaded
  [C-refuse-nine, C-refuse-combined-nine, C-refuse-left-behind-nine, C-refuse-empty-countdown,
  C-refuse-eight-before-service,
  C-refuse-load-without-set, C-load-spans-cuts, C-restore-full-load].
- At a hold or a scene handoff → carry the whole state to the next admitted opportunity.
  A restore in the middle of a load carries the pending load and the same queue. Held work
  keeps the reply it sampled, as in the intro's `IntroWorkBegins`
  [C-load-spans-cuts, C-service-work-effects, C-carry-across-scenes].
- Apply each admitted opportunity in caller order. During the opening,
  [OpeningMusicPass](modes.md#openingmusicpass) owns that order [C-two-work-cut].
- checked: oracle (power-on through flight cuts), constructed
  (C-power-on, C-refuse-nine, C-refuse-combined-nine, C-refuse-left-behind-nine,
  C-refuse-empty-countdown,
  C-refuse-eight-before-service, C-refuse-load-without-set, C-load-spans-cuts,
  C-service-work-effects, C-carry-across-scenes, C-two-work-cut).

Read back and restore every state the model admits. The seventh-place limit counts
the changes that can still take effect. Total capacity includes every occupied place.
Construction and deserialisation both enforce that capacity.

## Rules

### RequestsWaitInOrder
- summary: accepted requests take effect from oldest to newest.
- kind: mechanic.
- switch: none.
- An offer during demo playback → `IgnoredInDemo`, leave the queue as it is
  [C-demo-ignored, C-full-demo-ignored].
- Fewer than seven wait and none is left behind → `Joined` at the end of waiting
  [C-join-order, C-six-join, C-explosion-run].
- Seven wait and the offer says `DropAtSeven` → `Dropped`, leave the queue as it is
  [C-seven-drop, C-same-delay-offers, C-seven-left-behind-drop, C-seven-left-behind-before-service,
  C-longer-limited-at-seven].
- Seven wait and the offer says `KeepAtSeven`, eight wait, or one or more are left behind
  and the offer has passed the seventh-place rule → apply `TheEighthPlace`
  [C-eighth-joins-counting, C-ninth-lost, C-left-behind-replaced].
- Each accepted change gets its own delay. The seventh-place choice does not change that
  delay [C-same-delay-offers, C-longer-limited-at-seven, C-longer-limited-joins].
- checked: constructed (C-demo-ignored, C-full-demo-ignored, C-join-order, C-six-join,
  C-seven-drop, C-same-delay-offers, C-seven-left-behind-drop, C-seven-left-behind-before-service,
  C-longer-limited-at-seven, C-longer-limited-joins, C-explosion-run).

### TheEighthPlace
- summary: the eighth place can leave changes behind, and a ninth offer can leave only
  the already-counting one able to take effect.
- kind: quirk.
- switch: none.
- Seven wait, none is left behind and the offer says `KeepAtSeven` → `Joined` as the
  eighth. With a countdown running, the oldest continues. Before a countdown starts, all
  eight are left behind at once [C-eighth-joins-counting, C-eighth-strands].
- One or more are left behind and the offer has passed the seventh-place rule →
  reduce the count left behind by one and return `Joined` for the new offer, now
  last among those waiting. With seven already waiting and an active countdown, keep
  that countdown running. With seven already waiting and no active countdown, the
  new offer leaves all eight behind [C-left-behind-replaced, C-seven-left-behind-named,
  C-seven-left-behind-before-service,
  C-loss-then-join].
- Eight wait with the oldest counting and another offer arrives outside demo → `Lost`.
  The oldest stays waiting and continues to count. The other seven are left behind
  [C-ninth-lost, C-loss-then-join].
- A positive count left behind keeps the reply pending even with no playable change.
  A joined offer displaces one. A joined offer that strands all eight sets the count
  back to eight [C-eighth-strands, C-left-behind-replaced, C-loss-then-join].
- checked: constructed (C-eighth-joins-counting, C-eighth-strands, C-left-behind-replaced,
  C-seven-left-behind-named, C-seven-left-behind-before-service, C-ninth-lost, C-loss-then-join).

### OldestCountsDown
- summary: a music service advances the oldest waiting change so it can take effect.
- kind: timing.
- switch: none.
- Music service with none waiting → no change [C-idle].
- A newly serviced oldest waiting change → start its countdown at its delay
  [C-start, C-start-named, C-start-longest, C-longer-limited-joins, C-two-work-cut].
- Construction or restore names a delay outside the typed range → reject that value
  [C-refuse-short-delay, C-refuse-long-delay].
- More than one service left → spend one [C-count, C-count-longest].
- One service left → select the change this pass under `TrackTakesEffect` or
  `SetTakesEffect` [C-track-effect, C-set-effect].
- No new music service → no countdown progress. Work can still offer changes when admitted
  [C-no-service, C-load-spans-cuts, C-service-work-effects].
- A change offered with none waiting starts counting on the next service and is selected
  on the service `1 + delay` after the offer [C-explosion-run, C-flight-run, C-title-run].
- checked: oracle (recorded opening journey cuts), constructed (C-idle, C-start,
  C-start-named, C-start-longest, C-count, C-count-longest, C-track-effect, C-set-effect,
  C-no-service, C-explosion-run, C-flight-run, C-title-run, C-service-work-effects,
  C-two-work-cut, C-longer-limited-joins, C-refuse-short-delay, C-refuse-long-delay).

### TrackTakesEffect
- summary: a track or silence takes effect on the service that selects it.
- kind: mechanic and output.
- switch: none.
- A track or silence is selected → deliver the selection and update the current track choice
  as in `BankSelection`. Keep the current set. Retire the waiting change and start the next
  waiting change's countdown on this same service. With none waiting, no countdown
  [C-track-effect, C-silence-then-next, C-explosion-run, C-service-work-effects].
- checked: oracle (recorded opening journey cuts), constructed (C-track-effect,
  C-silence-then-next, C-explosion-run, C-service-work-effects).

### SetTakesEffect
- summary: the current set changes when its load begins. Its request waits while the set
  loads and its successor starts counting at the next service.
- kind: timing and output.
- switch: none.
- A set is selected → deliver the selection once and report the new current set. Keep the
  current track choice. The set change remains pending while it loads
  [C-load-spans-cuts, C-bank-track-name-follows-set, C-bank-shared-stays].
- The set is still loading at a cut → carry the outstanding change and effect hold.
  The frame owner withholds new music service and the blocked pass's work and effects,
  including offers from that work. The owner admits steps in order. When the
  cut includes completion, the preceding blocked steps stay withheld and work and
  effects can resume after the completion. The live reply can be read at every cut
  [C-load-spans-cuts, C-restore-full-load].
- The load completes → retire the set change, begin the effect hold, and leave the next
  countdown to the next music service. Work in the original pass reads the resulting reply
  [C-set-effect, C-set-then-start, C-explosion-run, C-flight-run, C-load-spans-cuts,
  C-last-set-ready].
- With none waiting, a usual set and a track delayed by 14, both offered in one pass →
  the set is selected on the ninth service after the offer and the track on the
  twenty-fourth [C-flight-run].
- checked: oracle (recorded opening journey cuts), constructed (C-set-effect,
  C-set-then-start, C-flight-run, C-explosion-run, C-load-spans-cuts, C-restore-full-load,
  C-last-set-ready).

### TheReply
- summary: the reply tells a sender whether it is waiting, the current set and the current
  track selection.
- kind: output.
- switch: none.
- Work reads the reply → `Pending` while any change waits or is left behind, including a
  set still loading or a change offered earlier in that work. Once the last change has
  retired and none is left behind, it reads `Ready`
  [C-join-order, C-track-effect, C-flight-run, C-title-run, C-explosion-run, C-last-set-ready,
  C-left-behind-replaced, C-service-work-effects, C-two-work-cut].
- Work begins after service → it sees the current set and track as the service left them.
  A continuation uses the sample that belongs to its work
  [C-load-spans-cuts, C-service-work-effects, C-carry-across-scenes].
- At each observed cut → compare the live reply with the record, including the set already
  current during a pending load. A scoped run admits the complete checked state once and
  restores any work sample already captured in its continuation. Later cuts read the
  carried state and supply the expected observations
  [C-load-spans-cuts, C-carry-across-scenes].
- checked: oracle (recorded opening journey cuts), constructed (C-join-order,
  C-track-effect, C-explosion-run, C-flight-run, C-title-run, C-left-behind-replaced,
  C-service-work-effects, C-load-spans-cuts, C-last-set-ready, C-carry-across-scenes,
  C-two-work-cut).

### ChangesHoldTheEffects
- summary: retiring a music change holds eight effect steps, beginning with the same pass's
  effect step when admitted.
- kind: quirk.
- switch: none.
- A track or silence takes effect, or a set finishes loading → set the hold to 8
  [C-track-effect, C-hold-restarts, C-load-spans-cuts].
- An effect step with a positive hold → spend one held step. The effect service is held
  and the three effect lines carry absence [C-hold-counts, C-track-effect, C-service-work-effects].
- An effect step with zero hold → the effect service is unheld [C-hold-free].
- No effect step → the hold stays as it is [C-no-effect-step, C-load-spans-cuts].
- checked: oracle (recorded opening journey cuts), constructed (C-track-effect,
  C-hold-restarts, C-hold-counts, C-hold-free, C-no-effect-step, C-explosion-run,
  C-load-spans-cuts, C-service-work-effects).

## Order that matters

The frame owner admits service, load completion, work and effects individually.
During the opening, [Flow](modes.md#music-around-opening-work) owns the timing and order of
these opportunities. Within work, an offer can affect the next read. A service with a
pending set load preserves its progress until the admitted load completion. The frame
owner carries the live music state across screen changes and checkpoints.

Service can occur without an effect step when a caller admits only music during room loading
or a message. An admitted effect step spends the hold independently of a new service.
Audio transport owns the effect protocol following the hold.

## The senders' rows

`Usual` means 8 services and `DropAtSeven`. A pair `(delay, KeepAtSeven)` names a delay
and independent admission. The senders keep their own scene rules and refer here for the offers.

| Sender's entry | Opportunity | Offers in order | Reply read | Pinned by |
| --- | --- | --- | --- | --- |
| title `TitleLoads` | the load's work finishes | `Set(title)` Usual, `Track(opening_theme)` Usual | none | [screens-title.toml R-two-frames] |
| title `SkipDims` | the skipped opening reaches dark | `Track(title_theme)` Usual | none | [screens-title.toml R-skip-dark] |
| intro `IntroBegins` | [opening setup completes](screens-intro.md#introopeningsetupcompletes) | `Silence` Usual, `Set(opening_first)` Usual | `OpeningUnfolds` while `OpeningLoads` | [screens-intro.toml R-begins, R-opening-loads, C-opening-setup-split] |
| intro `OpeningUnfolds` | the opening's pause ends | `Track(captivity)` Usual | none | [screens-intro.toml R-first-tune, C-wait-zero] |
| intro `OpeningUnfolds` | the first tune's hold ends | `Silence` Usual, `Set(opening_second)` Usual, `Track(galaxy_at_peace)` (14, KeepAtSeven) | while `SecondTuneLoads` | [screens-intro.toml R-second-tune, C-first-tune-zero] |
| intro `PageOneIsMadeReady` | page 1 is made ready | `Silence` Usual, `Set(intro_pages)` Usual, `Track(pages_theme)` (14, KeepAtSeven) | `PageOneBegins` while `PageOneLoads` | [screens-intro.toml R-page1-ready, R-page1-loads] |
| intro `PressTurnsThePage` | page 6 begins | `Silence` Usual | none | [screens-intro.toml R-page6-begins] |
| flight `FlightIsMadeReady` | flight setup finishes | `Set(ceres)` Usual, `Track(station_theme)` (14, KeepAtSeven) | `PictureAppears` while `WaitingForMusic` | [screens-flight.toml R-setup, R-wait, R-appear] |
| explosion `StationPictureArrives` | the station's setup completes | `Silence` Usual, `Set(ceres)` Usual, `Track(escape)` (14, KeepAtSeven) | `StationAwaitsMusic` while `WaitingForMusic` | [screens-explosion.toml R-setup, R-music-waits, R-music-ready] |
| blackout `DepartureHandoff` | the save completes | `Silence` Usual | none | [screens-blackout.toml B-save-finish] |
| Ridley `RidleyPlaced` | he is placed | `Silence` Usual | none | [boss-ceres-ridley.toml K-placed] |
| passage `ArrivingMusic` | `RoomSet` and `Population` arrive | the room's usual silence and set when it names a different set, and its ordered population offers at their own opportunity | its current set at the room-set opportunity | [world-doors.toml placement-music-before-ready, placement-music-together, music-set-same, music-set-none] |
| passage `ArrivingMusic` | the first `Music` work that finds none waiting | the room’s `Track(t)` if the track and set comparison differs, or its `Silence`, (8, KeepAtSeven) | `Landing` reads whether pending, the set and track | [world-doors.toml music-ready, music-track-same, music-track-no-set, music-silence, music-track-none] |
| Ridley `BodyFadesIn` | he turns tangible | `Track(station_theme)` Usual | none | [boss-ceres-ridley.toml F-body-last] |
| Ridley `WarningArt` | the warning's final art run | `Track(escape)` Usual | none | [boss-ceres-ridley.toml WX-heading] |

For room-track matching, the room's named or positional track supplies its resolved
choice. The passage compares its room set and that choice with the reply as in
`world-doors`' `ArrivingMusic`. A room set that is unspecified matches a current set that
is also unspecified. A room that asks for silence offers it on its own row.

Each sender waiting for ready advances on the first work that reads `Ready`. With an empty
starting queue the flight's wait ends after 24 services. The explosion, the intro's second
tune and its page 1 wait end after 32. The opening's first wait ends after 17
[C-flight-run, C-explosion-run].
