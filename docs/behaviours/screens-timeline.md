# Screen timelines

Mechanisms: types::program, render::light

## Header

**Owner.** `scenes::timeline` walks screen rows with
[TheScriptsRun](world-blocks.md#thescriptsrun) and steps fades with
[LightFades](screen-light.md#lightfades). Its
[vectors](../../scenarios/vectors/screens-timeline.toml) exercise the joins.

**Scope.** A sequence of fades, holds, waits for input or a reply, music requests, phases
and hand-on. The first migration replaces stage dispatch in `scenes::boot::step` and its
stored `PowerOnStage`. [The title](screens-title.md) supplies the second-use fixture below.

**Reads.** Each scene supplies its rows, light and the opportunity admitted by its caller.
Boot receives `scenes::boot::PowerOnFrame` with `scenes::cut::CutEnd` and
`scenes::boot::DriverUpload`. The title's caller supplies `scenes::menu::FrameEnd` with
zero, one or two finished work ends. Each title opportunity takes the associated
`types::Set<types::ControllerButton>`. A wait reads a scene signal or the supplied
`sound::MusicReply`. A phase uses the state and result of work owned by that scene.

**Reports.** The new position and light, plus ordered `sound::MusicRequest` offers for
the opportunity using the existing [sender rows](audio-music-request.md#the-senders-rows).
Boot reports release via `scenes::boot::Outcome::TitleBegins`. The title's existing
`scenes::title::TitleReport` carries `scenes::title::TitleStage::FileSelectBegins` when
file select can be admitted. That report also carries `OpeningPlays` or `DemoBegins`
on those title exits. The established bridge gives Flow
`flow::modes::ModeEnd::BootSettled` or `flow::modes::ModeEnd::FileSelectReady`.

**Leaves to others.** [Flow's opening scheduler](modes.md#openingmusicpass) orders supplied
work opportunities across a cut. It accepts each opportunity's offers before the next
service and handles any whole-cut refusal from a first-work title exit. Flow also assigns
the receiving scene's first opportunity at a hand-on. The audio owner services requests and
supplies replies. Picture programs, the palette and the sprites have their own work and state.
Boot keeps its count through release. The opening frame owner receives it, then counts its
own finished work and advances the shared random sequence.

## Memory

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| position in the screen's program | `types::program::Cursor` for the admitted rows and rules | TimelineWork, TimelineHold, TimelineWaits, TimelinePhase |
| light | `render::light::ScreenLight`, blank or lit with a level of 0 to 15 | TimelineFade, other rows that take the light, output |
| fade count, when the row's pace uses it | `render::light::FadeCount`, admitted frames, 0 to 32,768 | TimelineFade |
| positive walk hold | `types::program::Frames`, 1 through 65,535 opportunities | TimelineHold |
| picture hold left, when shown | finished opportunities, 0 through the scene's supplied hold | TimelineHold |
| outgoing music or hand-on | ordered `sound::MusicRequest` values or the scene's end report | output |

The screen carries and can restore a cursor valid for its admitted program and rules,
its light and any fade count. A stopped walk carries the position it produced, which
can already designate the work after a completed row. The logical hold left comes from
that position and the scene's hold rule. The scene's own counted decisions, such as
`scenes::title::DemoCountdown`, remain in the scene state and can run on every admission.
Only visiting the scene's declared exit produces its end report. A cursor outside the
admitted program does not give an exit.

## Rules

### TimelineWork

- kind: timing
- summary: a screen walks its timeline only on the opportunities its rows admit.
- params: the supplied opportunity and row eligibility
- switch: fixed
- An opportunity is ineligible at the current position → keep the position, light and
  remaining holds, with no requests or hand-on [C-unfinished-holds, C-unfinished-press].
- A screen's designated signal or phase can act on an unfinished cut → run its eligible
  work and honour its own stopping point. Ordinary work, including an ordinary fade,
  hold or hand-on, still waits [C-upload-can-finish, C-phase-while-unfinished].
- Another opportunity is supplied after earlier work on this cut → work from the
  carried position with this opportunity's inputs. Flow orders and admits the calls
  [R-title-two-works, C-title-load-finish-first, C-title-second-work].
- checked: oracle (R-title-two-works) and constructed eligibility controls.

### TimelineFade

- kind: mechanic and timing
- summary: a fade's row chooses when the screen can move on from the end light.
- params: the fade row's step in levels per finished frame.
  The [title's skip](screens-title.md#skipdims) supplies `fast_step`, 1 to 15 with reference 2.
  The row's continuation point stays fixed.
- switch: parameter
- An eligible opportunity reaches an active fade → use `LightFades` once. A fade still
  going keeps its place and carries the new light and count [C-short-fade].
- The fade reaches its end and its row waits for another opportunity → publish the end
  light now; the next row's work awaits the next eligible opportunity [R-boot-dark,
  C-fade-stops, C-after-fade-unfinished].
- The fade reaches its end and its row gives an immediate continuation → publish the
  end light and carry out the designated next work in this opportunity. That work has
  its own stopping point [R-title-dark-and-music, C-fade-then-offer].
- checked: oracle (R-boot-dark, R-title-dark-and-music) and constructed continuation controls.

### TimelineHold

- kind: timing
- summary: a screen holds for the number of eligible opportunities its row gives.
- params: the row's whole finished opportunities. The [boot logo](screens-boot.md#logoheld)
  supplies `hold`, 0 through 65,535 with reference 120.
- switch: parameter
- A picture is reached with positive hold `h` and its preceding row completes this
  opportunity → publish the new picture and the full hold. The first eligible hold
  opportunity leaves `h - 1` [C-fade-stops, R-boot-hold-progress, C-maximum-hold].
- An eligible opportunity enters a hold with `n > 0` left → keep the picture and publish
  `n - 1` left, including zero on the last hold opportunity [R-boot-last-hold].
- The program reaches an eligible hold with zero left → proceed in the same opportunity
  [C-zero-hold, C-after-last-hold].
- An unfinished ordinary hold → keep its picture and exact remaining count
  [C-unfinished-holds].
- checked: oracle (R-boot-hold-progress, R-boot-last-hold) and constructed zero, maximum and
  restoration controls.

### TimelineWaits

- kind: timing
- summary: a wait continues at the opportunity where its condition is met.
- params: the screen's press, music reply or named signal and the wait's continuation point
- switch: fixed
- An eligible press wait has no match and no declared alternative, or a music wait has
  no matching reply → stay before it [C-press-other, C-music-pending].
- An eligible press wait has no match and the row declares an alternative → take that
  route on this opportunity [C-title-load-no-press, C-title-load-other-button].
- The wait sees its matching press, a music reply that satisfies the row, or its signal →
  continue immediately or at the next eligible opportunity as its row specifies
  [C-press-admits, C-music-ready, C-upload-can-finish, C-title-load-finish-first].
- checked: oracle (R-title-two-works) and constructed for the individual waits.

### TimelineMusic

- kind: output
- summary: each reached music row offers its typed request once and continues.
- params: `sound::MusicRequest` from the row
- switch: fixed
- A music row is reached → offer that request and continue in its declared order. A later
  wait keeps the new position and sends only fresh offers [C-title-load-finish-first,
  C-title-second-work, R-title-two-works, R-title-dark-and-music, R-title-prepared,
  C-fade-then-offer, C-music-pending, C-music-keeps-waiting].
- checked: oracle (R-title-two-works, R-title-dark-and-music) and constructed.

### TimelinePhase

- kind: mechanic and timing
- summary: a scene phase continues until its owner reports done.
- params: the scene's own phase, admitted work and continuation point
- switch: fixed
- An eligible phase runs and reports more work → keep the phase and any work it published
  [C-phase-while-unfinished, R-title-load-holds].
- The phase reports done → carry the result and continue at the opportunity its row
  names [C-title-load-finish-first, R-title-prepared, R-title-count-and-press,
  C-phase-done-later, C-phase-after-done].
- The phase reports an explicit route → carry its result and take that route on
  this opportunity [C-title-demo-before-press].
- checked: oracle (R-title-load-holds, R-title-two-works) and constructed.

### TimelineHandOn

- kind: output and timing
- summary: a timeline ending gives one hand-on and leaves incoming work to flow.
- params: the screen's end report and light
- switch: fixed
- The scene's declared exit is reached on an eligible opportunity → publish its end
  report once, with its carried entry values. Flow selects the incoming owner's first work
  opportunity [R-boot-title, R-title-file-select].
- checked: oracle (R-boot-title, R-title-file-select).

## Order that matters

The scene's row owns whether its completion can continue in the current opportunity.
A completed row that defers to the next eligible opportunity uses the family answer
in [TheScriptsRun](world-blocks.md#thescriptsrun). Resuming starts from the resulting
cursor with its remaining hold. Each reached row uses its own eligibility. The outgoing
scene reports its end and Flow decides when the receiver first works.

## The title as a second consumer

The first migration exercises these existing [title rules](screens-title.md) in a
reuse fixture. The title's production migration has its own round after the matching
picture programs.

| From the title | Timeline rows and their continuation | Witness |
| --- | --- | --- |
| `TitleLoads`, unfinished | The load phase may publish `Blank(0)` and keep its position. | R-title-load-holds |
| `TitleLoads` and `OpeningSkipped`, first finished opportunity | On load completion, offer the title music set and opening track, then admit the press choice in the same opportunity. A skip starts `skip_dims` from `Lit(15)`, giving `Lit(13)`. | C-title-load-finish-first |
| `TitleLoads`, no skip press on completion | Offer the same title set and opening track. Take the declared alternative to `OpeningPlays` in that opportunity with `Lit(15)`. | C-title-load-no-press, C-title-load-other-button, [TitleLoads](screens-title.md#titleloads) |
| `SkipDims`, another finished opportunity | Step the fade once from `Lit(13)` to `Lit(11)`. The already offered music belongs to the first opportunity. | C-title-second-work, R-title-two-works |
| `SkipDims` reaches black, then `TitlePrepared` | Offer the title theme in the fade's final opportunity. The next eligible opportunity performs the dark preparation at `Blank(0)` and leaves the brightening ready for later work. | R-title-dark-and-music, R-title-prepared |
| `TitleBrightens` at full | Publish the whole demo countdown with the full light. The choice first works on a later finished opportunity. | [TitleBrightens](screens-title.md#titlebrightens) |
| `TitleWaits` | The scene owns the counted input choice. Decrement `scenes::title::DemoCountdown` once, take the demo exit at zero, otherwise check the skip press. | R-title-count-and-press, C-title-demo-before-press, [TitleWaits](screens-title.md#titlewaits) |
| `TitleLeaves` | Carry the resulting demo countdown while the separate fade count drives dimming. At black report file select. Flow admits it here and gives it first work on the following cut. | R-title-leaving-keeps-countdown, R-title-file-select |

The title's offers use the existing music sender rows. The
[station's wait](screens-explosion.md#stationawaitsmusic) is an existing example
of a row that reads the supplied `sound::MusicReply` after service.
