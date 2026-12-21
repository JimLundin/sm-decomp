# The options menu: settings, the special settings and starting the game

Mechanisms: types::bounded, types::button, render::light

What the player sees from the dark frame that ends file select until the game starts: black
while the options menu loads, the menu fading in, the cursor moved with Up and Down, the
language switched, the screen breaking into growing blocks as it darkens and shrinking blocks as
it brightens on the way into the special settings and back, the special settings switched with
A, Left, Right or Start, and on start game the menu fading out. Vectors:
[screens-options.toml](../../../scenarios/vectors/screens-options.toml). The indexed new-file run
starts with default settings.
Restoring different saved settings remains unproved there.

## Header

**Scope.** The options menu and its special settings, one frame end at a time, from the frame
end after file select's `OptionsBegin` (the [file select spec](screens-file-select.md)) until
the dark frame after which the game starts: its stage, the screen, the cursor, the dissolve's
blocks, the language and the special settings, the sounds it asks for, and the way out it takes.
This introduces the options menu's owner. There is no old production owner to replace.

**Reads.**
- From the platform, at each frame end, the shared type `scenes::menu::FrameEnd`, as the title spec's
  Reads give it: how many frames of work finished since the last frame end, 0, 1 or 2, each with
  the buttons just pressed as it began, oldest first (borrowed until timing is modelled). In the
  original two never finish by one frame end in the menu, and no record
  reaches one; the spec still states what such a frame end does.
- The opening schedule can separately admit the second loading step's end during an
  otherwise unfinished cut. `scenes::options::LoadWorkEnd` returns `Ended`
  when that work completes or `NoWork` when no second loading step is pending.
  See `OptionsLoadWorkCompletes`.
- From the controller, for each finished frame: the pad's buttons just pressed as it began, the
  shared type `types::ControllerButton`. A, B, Start, Up, Down, Left and Right are acted on
  (`OptionsButtons`).
- From file select's owner, at each frame end while file select runs: its stage. On the frame
  end after file select's `OptionsBegin`, the menu begins.
- From save memory's owner (P2), as the menu begins: the chosen file's settings (the language,
  weapon-reset and moonwalk; a new file has all three off), or that it has no way to start the
  file (its `StartRoute` reports none).
- From save memory's owner, when start game is pressed: how the chosen file begins, its
  `StartRoute` report, the shared type `FileBegins` ([save-files](../run/save-files.md)):
  `Intro` (a new file), `Escape` (a file saved after the station's escape), `CeresArrival` (a file
  saved at the arrival at Ceres) or `InPlay` (a file saved in normal play).

**Reports.** The screen at each frame end, the cursor, the dissolve's block size, the settings,
the sounds asked for in each frame (`CursorMoved`, `Selected`), and the way out. The ways out
are three hand-offs of start game, back to file select, and the controller settings:
- `IntroBegins` (a new file; the any% movie's way): the intro reads the language, weapon-reset
  and moonwalk, the chosen file, and the controls unchanged. The final fade reaches
  `HandedOn(IntroBegins)` at 567. The following dispatch reports
  `scenes::options::NextPiece(IntroBegins)` and admits Intro at 568. Intro's first
  work is at 569 in that run. Dispatch from `HandedOn` can report `NextPiece` with
  zero or one requested end. Flow keeps the dispatch pass's remaining timing under
  [OpeningMusicPass](../game/modes.md#openingmusicpass).
- `EscapeBegins` (a file saved after the station's escape), `CeresBegins` (a file saved at the
  arrival at Ceres) and `PlayContinues` (a file that goes straight on in play), each with the
  same settings and file; the run refuses each as Unsupported until its piece is owned;
- `FileSelectAgain` and `ControlsBegin`, later pieces.

**Leaves to others.** The count of finished frames and the shared random number's draws (the
game's frame owner). The pictures: the menu's text in each language, its borders, the cursor's
sprite, the highlights of the chosen settings, and the colours (imported content). The
controller settings screen and its bindings, a later piece; the controls are the chosen file's
and pass through unchanged here. What the settings do in play (their owners). The sounds
themselves.

**Notation.** A frame end and a finished frame are as in the title spec; levels and the screen as in
the [screen-light spec](screen-light.md). Each fade uses the level the screen keeps, blank or lit.
The options' items, top to bottom, are start game, English text, Japanese text, the controller
settings and the special settings. The special settings' items are weapon-reset, moonwalk and end.
A dissolve shows the screen in square blocks; a block size `n` means blocks of `n + 1` pixels each
side. Where a dissolve goes is the cursor's item: start game (the
options), the special settings or the controller settings.

## Memory

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| stage | `OptionsStage`: `Loading`, `Brightening`, `Choosing`, `Special`, `DissolvingOut`, `DissolvingIn`, `Leaving`, `Returning`, and the ways out `IntroBegins`, `EscapeBegins`, `CeresBegins`, `PlayContinues`, `FileSelectAgain`, `ControlsBegin` | every entry |
| load step | `LoadStep`, 0 or 1, only while `Loading` | `OptionsLoad` |
| screen | `ScreenLight` (the [screen-light spec](screen-light.md)'s type); `Blank(0)` while `Loading`, `Lit(15)` while `Choosing` and `Special` | every entry, output |
| cursor | `OptionsItem` while `Brightening`, `Choosing`, `Leaving`, `Returning`; `SpecialItem` while `Special`; while dissolving, start game, the special settings or the controller settings, the dissolve's destination | `OptionsCursor`, `OptionsChoice`, `SpecialSettings`, `Dissolve`, output |
| block size | `BlockSize`, 0 to 15, only while dissolving | `Dissolve`, output |
| how the file begins | `FileBegins`, the type of save memory's `StartRoute` report: `Intro`, `Escape` or `CeresArrival`, taken when start game is pressed; only while `Leaving` | `OptionsLeave` |
| settings | `Settings`: `japanese`, `weapon_reset`, `moonwalk`, each on or off | `OptionsChoice`, `SpecialSettings`, output |
| sounds asked for | `MenuSound` list, oldest first, for the frame end: `CursorMoved`, `Selected`; with two finished frames, the first frame's then the second's | output |

All but the sounds are the owner's complete State: a caller can set any combination the table
allows, read it back, carry it forward and restore it. As the menu begins, the State is
`Loading` at step 0, the screen `Blank(0)` (file select always hands over dark) and the chosen
file's settings.

The dissolve's `BlockSize` uses the
[shared checked range](../cleanroom/MECHANISMS.md#checked-ranges) for a byte from 0 to 15.
The dissolve grows or shrinks it as `Dissolve` specifies.

## Rules

### OptionsBegins

- kind: mechanic
- summary: the menu begins on the frame end after file select hands on to it, with the chosen
  file, and plays that frame end.
- params: none
- switch: fixed
- File select at `OptionsBegin` as the frame end comes, save memory's owner starting the chosen
  file → the menu begins: `Loading` at step 0, `Blank(0)`, the file's settings. The same frame end
  is the menu's first and plays as `OptionsLoad` states, each of its finished frames in turn
  [R-begins-after-file-select, C-begins-busy, C-begins-settings, C-begins-two-frames].
- Save memory's owner has no way to start the chosen file → the menu doesn't begin, and the run
  refuses the frame end as Unsupported [C-begins-no-file].
- File select in any other stage → the menu doesn't begin, and file select plays the frame end
  [C-begins-not-yet, C-begins-title-returns].
- checked: oracle (R-begins-after-file-select). The other files and two frames are
  constructed.

### OptionsButtons

- kind: mechanic
- summary: the menu's buttons: A and Start choose, B goes back, Up and Down move, Left and Right
  go sideways.
- params: none
- switch: fixed
- A or Start just pressed → the menu's choose [R-start-game, C-start-chooses].
- B just pressed → the menu's back [C-b-returns, R-special-back].
- Up or Down just pressed → the cursor's move up or down [R-up-then-a, C-down-wraps].
- Left or Right just pressed → sideways, which switches a special setting [R-moonwalk-on,
  C-weapon-reset].
- X, Y, L, R or Select → nothing in the menu [C-other-buttons, C-shoulder-buttons].
- checked: oracle (R-start-game, R-moonwalk-on); original only for the others.

### OptionsLoad

- kind: mechanic
- summary: black while the menu loads over two finished frame ends; the cursor starts on start
  game.
- params: none
- switch: fixed
- `Loading` at step 0, a finished frame → step 1 [R-load-first].
- `Loading` at step 1, a finished frame → `Brightening`, the cursor on start game [R-load-done].
- `Loading`, a frame end with no frame finished or separately admitted work end → no change
  [R-load-busy].
- `Loading` at step 0, two finished frames → `Brightening`, the screen still `Blank(0)`, the
  cursor on start game [C-two-load]; at step 1, two → `Brightening` at `Lit(1)`
  [C-two-load-brightens].
- checked: oracle (R-load-first, R-load-busy, R-load-done); original only for two frames.

### OptionsBrighten

- kind: mechanic
- summary: the menu brightens one level per finished frame, up to full.
- params: none
- switch: fixed
- Each finished frame of `Brightening` runs the [screen-light spec](screen-light.md)'s
  `BRIGHTENS` row, one level up and settling at full. The options hold no fade count.
- `Brightening` at level `l`, blank or lit, a finished frame → `Lit(l + 1)` below full.
  Reaching or finding level 15 → `Lit(15)` and `Choosing` [R-brighten-first, R-brighten-full].
- `Brightening` at level `l`, two finished frames → `Lit(l + 2)`, or `Choosing` at 15
  [C-two-brighten]; at 14 the first frame reaches `Choosing` and the second plays there with its
  own presses, the first frame's presses doing nothing [C-two-brighten-then-choose].
- checked: oracle (R-brighten-first, R-brighten-full); original only for two frames.

### OptionsCursor

- kind: mechanic
- summary: Up and Down move the cursor round the five items.
- params: none
- switch: fixed
- `Choosing`, a finished frame, Up just pressed → the item above, from start game round to the
  special settings, asking for `CursorMoved` [R-up-then-a, C-up-beats-down].
- The same, no Up, Down just pressed → the item below, from the special settings round to start
  game, asking for `CursorMoved` [C-down-wraps].
- Two finished frames, each with Down → two items down, asking for `CursorMoved` twice
  [C-two-moves].
- checked: oracle (R-up-then-a); original only for Down and two frames.

### OptionsChoice

- kind: mechanic
- summary: after the cursor's move, B goes back to file select, or A or Start acts on the item
  under the cursor.
- params: none
- switch: fixed
- `Choosing`, a finished frame, B just pressed → `Returning` [C-b-returns].
- The same, no B, A or Start just pressed, asking for `Selected`: on start game, a file that
  begins with the intro, the escape or the arrival at Ceres → `Leaving`, keeping how it begins
  [R-start-game, C-escape-file, C-ceres-file]; a file that goes straight on in play →
  `PlayContinues` at once [C-resumes-play]; on English or Japanese text → the language
  switched to the other one, whichever of the two texts the cursor is on, the cursor on start
  game: choosing the language already in force switches away from it, English to Japanese or
  Japanese to English [C-language, C-language-back, C-language-english-on,
  C-language-japanese-on]; on the controller or
  special settings → `DissolvingOut` with block size 0 [R-up-then-a, C-controls].
- `Choosing`, none of these → no change [C-other-buttons].
- Two finished frames: the second plays in the stage and on the item the first left
  [C-two-language-then-start, C-two-choose-then-dissolve, C-two-start-then-leave]. The first
  choosing start game for a file that goes straight on in play → Order that matters
  [C-two-play-continues].
- checked: oracle (R-up-then-a, R-start-game); original only for the others and two frames.

### SpecialSettings

- kind: mechanic
- summary: Up and Down move round the three items; B or end goes back; A, Left, Right or Start
  switches the setting under the cursor.
- params: none
- switch: fixed
- `Special`, a finished frame, Up just pressed → the item above, round from weapon-reset to end;
  else Down → the item below, round from end to weapon-reset; each asking for `CursorMoved`
  [R-moonwalk-on, C-special-up-wraps].
- Then, B just pressed, or A, Left, Right or Start on end → `DissolvingOut` towards the options
  with block size 0, the cursor on start game, asking for `Selected` [R-special-back,
  C-special-end, C-special-b-over-toggle].
- Otherwise A, Left, Right or Start on weapon-reset or moonwalk → that setting switched, asking
  for `Selected` [R-moonwalk-on, C-weapon-reset, C-moonwalk-off].
- Two finished frames: the second plays on the item and in the stage the first left
  [C-two-special-move-then-switch, C-two-special-back-then-dissolve].
- checked: oracle (R-moonwalk-on, R-special-back); original only for the others and two
  frames.

### Dissolve

- kind: mechanic
- summary: the screen darkens one level per finished frame as its blocks grow, then brightens one
  level per finished frame as they shrink, into the cursor's screen.
- params: none
- switch: fixed
- Each finished frame of `DissolvingOut` runs the [screen-light spec](screen-light.md)'s
  `DARKENS` row. Each finished frame of `DissolvingIn` runs its `BRIGHTENS` row. The block size
  changes on every finished frame of the dissolve, including the frame that ends each fade.
- `DissolvingOut` at level `l`, block size `n`, a finished frame → `Lit(l - 1)` if `l` is above 1,
  or `Blank(0)` and `DissolvingIn` at level 1 or 0. The block size is `min(15, n + 1)`
  [R-dissolve-out, R-dissolve-dark, C-controls-dark].
- `DissolvingIn` at level `l`, block size `n`, a finished frame → `Lit(l + 1)` below full, block
  size `max(0, n - 1)`. Reaching or finding level 15 → `Lit(15)`, the blocks gone and, by the
  cursor, `Choosing` on start game, `Special` on weapon-reset, or `ControlsBegin` [R-dissolve-in,
  R-dissolve-into-special, R-dissolve-into-options, C-controls-begin].
- A frame end with no frame finished → no change [C-busy-dissolve].
- Two finished frames → two steps, each frame as above: at `Lit(1)` going out, the first reaches
  dark and `DissolvingIn` and the second brightens to `Lit(1)` with block size 14
  [C-two-dissolve-through-dark]; at `Lit(14)` coming in, the first reaches the cursor's screen and
  the second plays there with its own presses [C-two-dissolve-into-special]. The first reaching
  the controller settings → Order that matters [C-two-controls-begin].
- checked: oracle (R-dissolve-out, R-dissolve-dark, R-dissolve-in, R-dissolve-into-special,
  R-dissolve-into-options); original only for the controller settings and two frames.

### OptionsLeave

- kind: mechanic
- summary: leaving for the game or for file select, the menu darkens one level per finished
  frame.
- params: none
- switch: fixed
- Each finished frame of `Leaving` or `Returning` runs the [screen-light spec](screen-light.md)'s
  `DARKENS` row, one level down and settling at black.
- `Leaving` or `Returning` at level `l`, a finished frame → `Lit(l - 1)` if `l` is above 1. At level
  1 or 0, the fade settles at `Blank(0)` and gives `IntroBegins`, `EscapeBegins` or `CeresBegins`
  by how the file begins, from `Leaving`, or
  `FileSelectAgain` from `Returning` [R-leaving, R-intro-begins, C-escape-begins,
  C-ceres-begins, C-return-dark].
- `Leaving` or `Returning` at `Lit(2)`, two finished frames → `Blank(0)` and the way out on the
  second [C-two-leave-to-dark]. At `Lit(1)` the first takes the way out → Order that matters
  [C-two-intro-begins, C-two-escape-begins, C-two-ceres-begins, C-two-file-select-again].
- checked: oracle (R-leaving, R-intro-begins); original only for the escape, the return and two
  frames.

## Order that matters

### OptionsLoadWorkCompletes

- kind: timing and output
- summary: The second loading step can finish while the menu's published picture is still dark.
- switch: none
- The second loading step with its early work end admitted → apply that same loading step once,
  enter `Brightening` with the start-game cursor, and return `LoadWorkEnd::Ended` to Flow.
  The screen stays blank. Flow spends the pass's effects and awaits the requested frame end
  [C-load-work-ends-early].
- Flow consumes the outstanding requested end under
  [OpeningMusicPass](../game/modes.md#openingmusicpass). The next Options work begins brightening.
- An ordinary unfinished cut supplies no load-work end; the step and screen hold
  [R-load-busy, C-load-work-ends-early].
- An early work-end opportunity with no second loading step pending → `NoWork`.
  The menu remains where it was [C-load-work-ends-early].
- checked: constructed (C-load-work-ends-early).

### Menu work and departures

In `Choosing` and `Special` the cursor moves first, then B, then the choice acts on the item the
cursor is on after its move, so Up and A in one frame choose the item above [R-up-then-a] and
Down and Left switch the setting below [R-moonwalk-on]. B wins over A in the same frame
[C-b-returns, C-special-b-over-toggle]. The frame that chooses a dissolve or start game leaves
the screen as it was; the darkening starts on the next finished frame. A frame end in a way out
belongs to the piece that follows [C-after-intro-begins, C-after-escape-begins,
C-after-ceres-begins, C-after-way-out-two-frames].

When two frames finish by one frame end, the whole of the first comes before the second, and
each reads the buttons just pressed as it began, as in the title spec. The sounds asked for are
the first frame's, then the second's [C-two-moves, C-two-language-then-start].

A frame end whose first finished frame reaches a way out (`IntroBegins`, `EscapeBegins`,
`CeresBegins`, `PlayContinues`, `FileSelectAgain` or `ControlsBegin`) is Unsupported here:
its second finished frame is the first of the piece that follows, and that piece states it. The
menu refuses the frame end as it refuses one after a way out, and plays no part of it: the State
is left as it was before that frame end, and no sound is asked for [C-two-intro-begins,
C-two-escape-begins, C-two-ceres-begins, C-two-play-continues, C-two-file-select-again,
C-two-controls-begin]. The second frame may reach a way out. Its dispatch still
belongs to the next opportunity [C-two-leave-to-dark].

At cut entry already in `HandedOn`, Options reports `NextPiece` before stepping
any of the cut's finished frames. The opening schedule accepts a supported
dispatch with zero or one requested end. A two-end cut at that boundary refuses
atomically [C-after-way-out-two-frames].

## Source references

- [src/options/begin.rs](../../../crates/clean/scenes/src/options/begin.rs)
  - `OptionsBegins` (`MenuBegins`, module, `begin`)
- [src/menu.rs](../../../crates/clean/scenes/src/menu.rs)
  - `OptionsButtons` (`action_of`, `actions`)
- [src/options/choosing.rs](../../../crates/clean/scenes/src/options/choosing.rs)
  - `OptionsChoice` (module, `choose`, `start_game`, `switch_language`)
  - `OptionsCursor` (module, `choose`)
- [src/options/cursor.rs](../../../crates/clean/scenes/src/options/cursor.rs)
  - `OptionsCursor` (module, `OptionsItem`)
  - `SpecialSettings` (module, `SpecialItem`)
- [src/options/dissolve.rs](../../../crates/clean/scenes/src/options/dissolve.rs)
  - `Dissolve` (module, `arrival`, `brighten`, `darken`, `start`)
- [src/options/fade.rs](../../../crates/clean/scenes/src/options/fade.rs)
  - `Dissolve` (`BRIGHTENS`, `DARKENS`, `frame`)
  - `OptionsBrighten` (`BRIGHTENS`, `frame`)
  - `OptionsLeave` (`DARKENS`, `frame`)
- [src/options/frame.rs](../../../crates/clean/scenes/src/options/frame.rs)
  - `OptionsBegins` (`FileStart`)
- [src/options/leave.rs](../../../crates/clean/scenes/src/options/leave.rs)
  - `OptionsLeave` (module, `darken`, `into_game`)
- [src/options.rs](../../../crates/clean/scenes/src/options.rs)
  - Order that matters (`step`)
- [src/options/load.rs](../../../crates/clean/scenes/src/options/load.rs)
  - `OptionsBrighten` (module, `brighten`)
  - `OptionsLoad` (module, `load`)
- [src/options/special.rs](../../../crates/clean/scenes/src/options/special.rs)
  - `SpecialSettings` (module, `back_to_options`, `special_settings`)
- [src/options/stage.rs](../../../crates/clean/scenes/src/options/stage.rs)
  - `Dissolve` (`BlockSize`, `DissolveCursor`, `Dissolving`, `LARGEST_BLOCK_SIZE`, `grown`,
    `shrunk`)
  - `OptionsLoad` (`LoadStep`)
- [src/options/stage/tests.rs](../../../crates/clean/scenes/src/options/stage/tests.rs)
  - `Dissolve`
- [clean/types/src/options.rs](../../../crates/clean/types/src/options.rs)
  - `OptionsChoice` (`FileBegins`)
  - `OptionsLeave` (`FileBegins`)
