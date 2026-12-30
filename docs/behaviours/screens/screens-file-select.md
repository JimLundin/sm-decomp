# File select: the three files, the cursor and the choice

Mechanisms: types::button, render::light

What the player sees from the dark frame that ends the title until the options menu begins:
black while file select loads, the menu (three files, copy, clear and exit) fading in, the
cursor moved with Up and Down, a file chosen with A or Start, its helmet turning, and the menu
fading out. Vectors:
[screens-file-select.toml](../../../scenarios/vectors/screens-file-select.toml).

## Header

**Scope.** File select's main menu, one frame end at a time, from the frame end after the
title's `FileSelectBegins` (the [title spec](screens-title.md)) until the frame that hands over
to the options menu: its stage, the screen, the cursor, the fade's pace, the file chosen, the
sounds it asks for, and where its load holds one frame of work across a finished frame. This
introduces file select's owner. There is no old production owner to replace.

**Reads.**
- From the platform, at each frame end, the shared `scenes::menu::FrameEnd` as the
  [title spec](screens-title.md)'s Reads give it: how many frames finished since the last frame
  end, 0, 1 or 2, each with the pad's buttons just pressed as it began, oldest first (borrowed
  until timing is modelled). A frame finishes by a frame end the game was
  waiting for, its work or a part of it done. A frame end with one or two finished is a finished
  one. No frame end of file select finishes two as the game plays; the entries state what one
  does all the same.
- From the controller, for each finished frame: the pad's buttons just pressed as it began, each
  the shared `types::ControllerButton`. A, B, Start, Up and Down are acted on (`MenuButtons`).
- From the title's owner, at each frame end while the title runs: its stage and screen. On the
  frame end after the title's `FileSelectBegins`, file select begins on that screen.
- From save memory's owner (P2), on the load's fourth finished frame: which of the three
  slots holds a file, and the slot chosen last, if save memory holds a valid one.

**Reports.** The screen at each frame end, the cursor, the file
chosen (to save memory's owner, which records the choice and loads the file there or starts a
new one), the sounds asked for in each frame (`MenuOpens`, `CursorMoved`, `ChoiceMade`), for
each finished frame whether its frame of work goes on past it (read by the game's frame owner,
which then begins no new frame of work, and so takes no random number, for the next finished
frame), and which way out file select took: the options menu, back to the title, copy or clear.

**Leaves to others.** The count of finished frames and the shared random number's draws, which
the game's frame owner carries (one count per finished frame, one draw per frame of work begun),
and what a report of the frame of work going on means at the next finished frame. The
pictures: the menu's text and borders, each file's energy and time,
the helmets and their turning, the cursor's sprite and its animation, the background of the
planet and the stars, and the colours (imported content and their owners' rules). Save memory
and its files: checking each slot, recording the choice, loading a file and making a new one
(P2). The sounds themselves. Copying and clearing a file, and the title again, each a later
piece; the options menu, the next one.

**Notation.** A frame end and a frame of work are as in the title spec. A brightness level runs
from 0 (dark) to 15 (full); the screen is blank or lit at its level. The menu's items, top to
bottom, are slot A, slot B, slot C, copy, clear and exit. A slot holds a file or is empty. Each
entry's arm for "a finished frame" applies to each finished frame of a frame end in turn (Order
that matters).

## Memory

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| stage | `FileSelectStage`: `Loading`, `Brightening`, `Choosing`, `Confirming`, `Leaving`, and the ways out `OptionsBegin`, `TitleReturns`, `CopyBegins`, `ClearBegins` | every entry |
| load step | `LoadStep`, finished frames of the load so far, 0 to 4, only while `Loading` | `MenuLoads` |
| screen | `ScreenLight` (the [screen-light spec](screen-light.md)'s type); `Lit(0)` to `Lit(14)` while `Brightening`, `Lit(1)` to `Lit(15)` while `Confirming` and `Leaving`, `Lit(15)` while `Choosing` | `MenuLoads`, `MenuBrightens`, `MenuDims`, output |
| cursor | `MenuItem`: `SlotA`, `SlotB`, `SlotC`, `Copy`, `Clear`, `Exit`; from the load's fourth finished frame | `CursorMoves`, `ItemPressed`, output |
| copy and clear offered | `bool`: some slot holds a file; from the load's fourth finished frame | `CursorMoves` |
| fade wait | `FadeCount`, finished frames before the next level, 0 to 32,768; ordinarily 0 to the menu pace less one from the load's fourth finished frame | `MenuBrightens`, `MenuDims` |
| file chosen | `Slot`: `First`, `Second` or `Third`, the top three items, only while `Confirming`; `ItemPressed` reports it to save memory's owner, which holds it from then on | output |
| turn left | `TurnLeft`, frames of work left of the chosen helmet's turn, 1 to the helmet turn, only while `Confirming` | `HelmetTurns` |
| sounds asked for | `MenuSound` list, oldest first, for the frame end (the first finished frame's before the second's): `MenuOpens`, `CursorMoved`, `ChoiceMade` | output |
| frame goes on | `bool` for each finished frame of the frame end, oldest first: its frame of work goes on past it, so the next finished frame ends that same frame of work | output |

All but the last two are the owner's complete State: a caller can set any combination the table
allows, read it back, carry it forward and restore it. As file select begins, the State is the
title's screen (`Blank(0)`) and `Loading` at step 0.

## Rules

### MenuBegins

- kind: mechanic
- summary: file select begins on the frame end after the title hands on to it, and plays that
  frame end.
- params: none
- switch: fixed
- The title at `FileSelectBegins` with screen `s` as the frame end comes → file select begins:
  `Loading` at step 0 on screen `s`, no file chosen. The same frame end is file select's first
  and plays as `MenuLoads` states. A busy first frame end finishes no frame, so it plays none
  and reports none [R-begins-after-title, C-begins-busy, C-begins-lit-title].
- The same, a frame end that finished two → both frames are file select's: the load's first and
  second steps in turn, `Loading` at step 2 on `Blank(0)`, asking for `MenuOpens`; the first
  frame's work goes on past it, and the second ends it [C-begins-two].
- The title in any other stage → file select does not begin, and the title plays the frame end
  [C-title-still-on].
- checked: oracle (R-begins-after-title). A busy first frame end and a two-frame one are
  constructed.

### MenuButtons

- kind: mechanic
- summary: the menu's buttons: A and Start choose, B goes back, Up and Down move.
- params: none
- switch: fixed
- A or Start just pressed → the menu's choose [R-start-new-file, C-press-beats-up].
- B just pressed → the menu's back [C-b-returns].
- Up or Down just pressed → the cursor's move up or down [C-up-files, C-down-files].
- X, Y, L, R, Select, Left or Right → nothing in the menu [C-other-buttons, C-shoulder-buttons].
- checked: oracle (R-start-new-file); original only for the others.

### MenuLoads

- kind: mechanic
- summary: black while file select loads over five finished frames; the fourth unblanks the
  screen at level 0.
- params: none
- switch: fixed
- `Loading` at step `s`, a finished frame, `s + 1` below 5 → step `s + 1`; at step 1 the screen
  `Blank(0)` and the frame goes on [R-load-first]; at step 2 asks for `MenuOpens`
  [R-load-second]; at step 3 nothing more [R-load-third]; at step 4 `Lit(0)` with the fade wait
  at the `menu_brightens` row's restart, the menu pace less one, and the frame goes on
  [R-load-unblanks, A-pace-3-unblanks].
- `Loading` at step 4, a finished frame → `Brightening` [R-load-last].
- `Loading`, a frame end with no frame finished → no change [R-load-busy].
- `Loading`, a frame end that finished two → two steps in turn, by the arms above: from step 1,
  step 3 asking for `MenuOpens` [C-two-load-second-third]; from step 2, step 4 with the second's
  frame going on [C-two-load-third-unblanks]; from step 3, `Brightening` at `Lit(0)` with the
  first's frame going on into the second [C-two-load-unblanks-last]; from step 4, `Brightening`
  and its first wait [C-two-load-last-brightens]. From step 0 it is the begin's
  [C-begins-two].
- checked: oracle (R-load-first, R-load-busy, R-load-second, R-load-third, R-load-unblanks,
  R-load-last); original only for two finished by one frame end.

### CursorStarts

- kind: mechanic
- summary: the cursor starts on the slot chosen last, or on slot A; copy and clear are offered
  when a slot holds a file.
- params: none
- switch: fixed
- The load's fourth finished frame, save memory holding a valid slot chosen last → the
  cursor on that slot, copy and clear offered when some slot holds a file
  [C-cursor-last-slot, C-two-load-third-unblanks]; holding none → `SlotA` [R-load-unblanks,
  C-two-load-unblanks-last].
- Copy and clear are not offered when no slot holds a file [R-load-unblanks].
- checked: oracle (R-load-unblanks); original only for a slot chosen last.

### MenuBrightens

- kind: mechanic
- summary: the menu brightens one level every menu pace of finished frames, up to full.
- params: menu pace `p`, finished frames per level, 1 to 256 (`menu_pace`, reference 2)
- switch: parameter
- Each finished frame of `Brightening` runs the [screen-light spec](screen-light.md)'s
  `menu_brightens` row. The row brightens one level at a count of 0, restarts at `p - 1` and
  keeps that restart at full. A restored count above `p - 1` decreases by 1 on each
  finished frame.
- `Brightening` with a fade wait `w` above 0, a finished frame → `w - 1` [R-brighten-waits].
- `Brightening` with the fade wait at 0, a finished frame → one level up, the fade wait back to
  `p - 1`; at 15 → `Choosing` [R-brighten-step, R-brighten-full, A-pace-1-brightens].
- `Brightening`, a frame end with no frame finished → no change [C-brighten-busy].
- `Brightening`, a frame end that finished two → the two in turn: a wait then a level up
  [C-two-brighten]; reaching 15 on the first, the second is a frame of `Choosing` and acts on its
  own presses [C-two-full-then-press].
- checked: oracle (R-brighten-waits, R-brighten-step, R-brighten-full); original only for other
  paces and for two finished by one frame end.

### ItemPressed

- kind: mechanic
- summary: A or Start acts on the item under the cursor.
- params: none
- switch: fixed
- `Choosing`, A or Start just pressed, the cursor on a slot → `Confirming` with that file
  chosen, reported to save memory's owner, the whole helmet turn left, and asks for `ChoiceMade`
  [R-start-new-file, C-press-beats-up, A-helmet-turn-3].
- The same on `Copy` → `CopyBegins`, on `Clear` → `ClearBegins`, each asking for
  `CursorMoved` [C-copy-begins, C-clear-begins]; on `Exit` → `TitleReturns`, asking for none
  [C-exit-returns].
- `Choosing`, a frame end with no frame finished → no change [C-choosing-busy].
- `Choosing`, a frame end that finished two, the first choosing a slot → the second is a frame of
  `Confirming` and plays as `HelmetTurns` states [C-two-choose-then-confirm]; the first moving
  the cursor → the second acts on the item it moved to [C-two-up-then-choose]. The first taking
  copy, clear or exit → Order that matters [C-two-copy-first, C-two-clear-first,
  C-two-exit-first].
- checked: oracle (R-start-new-file); original only for the other items and for two finished by
  one frame end.

### CursorMoves

- kind: mechanic
- summary: Up and Down move the cursor round the menu, skipping copy and clear when they are not
  offered; B goes back to the title.
- params: none
- switch: fixed
- `Choosing`, no A or Start, Up just pressed, copy and clear offered → the item above, from slot
  A round to exit, asking for `CursorMoved` [C-up-files, C-up-files-wraps].
- The same, not offered → the item above, from slot A round to exit, and from exit or copy to
  slot C [C-up-no-files-wraps, C-up-no-files-skips, C-up-beats-down, C-up-no-files-copy].
- The same, not offered, from clear → copy [C-up-no-files-clear].
- `Choosing`, no A, Start or Up, Down just pressed, offered → the item below, from exit round
  to slot A, asking for `CursorMoved` [C-down-files, C-down-files-wraps].
- The same, not offered → the item below, from slot C, copy or clear to exit, and from exit to
  slot A [C-down-no-files-skips, C-down-no-files-copy, C-down-no-files-clear,
  C-down-no-files-wraps].
- `Choosing`, B alone of these just pressed → `TitleReturns`, asking for `CursorMoved` twice
  [C-b-returns].
- `Choosing`, none of A, Start, Up, Down or B → no change [C-other-buttons].
- `Choosing`, a frame end that finished two → each frame moves by its own presses, the second
  from where the first left the cursor, asking for `CursorMoved` once per move
  [C-two-up-up, C-two-none-then-down]. B on the first → Order that matters [C-two-b-first].
- checked: original only (the movie moves no cursor).

### HelmetTurns

- kind: mechanic
- summary: once a file is chosen its helmet turns for a fixed number of frames of work; A or
  Start, or the turn's end, starts the fade-out.
- params: helmet turn `h`, frames of work, 1 to 255 (`helmet_turn`, reference 57)
- switch: parameter
- `Confirming` with `t` left, a finished frame → `t - 1` left; then A or Start just pressed, or
  `t - 1` at 0 → `Leaving` [R-confirm-press, C-helmet-turned, A-helmet-turn-2-ends]; otherwise
  no other change [C-helmet-turning].
- `Confirming`, a frame end with no frame finished → no change [C-confirming-busy].
- `Confirming`, a frame end that finished two → two frames of the turn in turn, `t - 2` left
  [C-two-helmet-turning], `Leaving` when the second ends the turn [C-two-helmet-turned]; leaving
  on the first, the second is a frame of `Leaving` and plays as `MenuDims` states
  [C-two-confirm-then-dims].
- checked: oracle (R-confirm-press); original only for the turn's end and for two finished by
  one frame end.

### MenuDims

- kind: mechanic
- summary: leaving, the menu dims one level every menu pace of finished frames; at dark the
  options menu begins.
- params: the menu pace `p` of `MenuBrightens`
- switch: parameter
- Each finished frame of `Leaving` runs the [screen-light spec](screen-light.md)'s
  `menu_dims` row. The row darkens one level at a count of 0, restarts at `p - 1` and keeps
  that restart at black. Counts above `p - 1` count down as in `MenuBrightens`.
- `Leaving` with a fade wait `w` above 0, a finished frame → `w - 1` [R-leave-waits].
- `Leaving` with the fade wait at 0, a finished frame, level `l` above 1 → `Lit(l - 1)`, the
  fade wait back to `p - 1` [R-leave-step, A-pace-3-waits].
- The same at level 1 → `Blank(0)`, the fade wait back to `p - 1`, and `OptionsBegin`
  [R-leave-dark, A-pace-3-dims].
- `Leaving`, a frame end with no frame finished → no change [C-leaving-busy].
- `Leaving`, a frame end that finished two → the two in turn: a level down then a wait
  [C-two-dims]; dark on the second → `OptionsBegin` [C-two-dark-second]. Dark on the first →
  Order that matters [C-two-dark-first].
- checked: oracle (R-leave-waits, R-leave-step, R-leave-dark); original only for other paces
  and for two finished by one frame end.

## Order that matters

When two frames finish by one frame end, the whole of the first comes before the second, and
each reads the buttons just pressed as it began, as in the title. The second plays by the entry
of the stage the first left, so a stage reached on the first frame acts on the second's presses
[C-two-full-then-press, C-two-up-then-choose, C-two-choose-then-confirm,
C-two-confirm-then-dims]. The sounds asked for are the first frame's, then the second's
[C-two-up-then-choose], and the frame of work's going on is reported for each finished frame
[C-begins-two, C-two-load-unblanks-last].

In `Choosing`, A or Start is looked at first, then Up, then Down, then B; the first found acts
alone [C-press-beats-up, C-up-beats-down]. The frame that brings the menu to full makes it
`Choosing`, so a press acts from the next finished frame. Each way out (`OptionsBegin`,
`TitleReturns`, `CopyBegins`, `ClearBegins`) belongs to the piece that follows: a further frame
end there is Unsupported here [C-after-options, C-after-title-returns, C-after-copy-begins,
C-after-clear-begins]. So is a frame end whose first finished frame takes a way out: its second
finished frame is the first of the piece that follows (the options menu, the return to the title,
copy or clear), and that piece states it [C-two-dark-first, C-two-b-first,
C-two-exit-first, C-two-copy-first, C-two-clear-first]. The refusal preserves the state from
the start of the cut and releases no report or effects from either frame. A way out on the
second frame is file
select's [C-two-dark-second].

## Open gaps

There are no open integration gaps.

## Source references

- [src/file_select/begin.rs](../../../crates/clean/scenes/src/file_select/begin.rs)
  - `MenuBegins` (module, `begin_after_title`)
- [src/file_select/choosing.rs](../../../crates/clean/scenes/src/file_select/choosing.rs)
  - `CursorMoves` (`BACK_SOUNDS`, `move_cursor`)
  - `ItemPressed` (`choose_file`, `press_item`)
- [src/file_select/confirming.rs](../../../crates/clean/scenes/src/file_select/confirming.rs)
  - `HelmetTurns` (module, `turn`)
- [src/file_select/cursor.rs](../../../crates/clean/scenes/src/file_select/cursor.rs)
  - `CursorMoves` (`Skip`, `skips`, `stepped`)
  - `CursorStarts` (`offer`, `starting_item`)
- [src/file_select/fade.rs](../../../crates/clean/scenes/src/file_select/fade.rs)
  - `MenuBrightens` (`frame`)
  - `MenuDims` (`frame`)
- [src/file_select/frame.rs](../../../crates/clean/scenes/src/file_select/frame.rs)
  - Order that matters (`FileSelectState::frame_end`)
- [src/menu.rs](../../../crates/clean/scenes/src/menu.rs)
  - `MenuButtons` (`action_of`, `actions`)
- [src/file_select/load.rs](../../../crates/clean/scenes/src/file_select/load.rs)
  - `CursorStarts` (`load_frame`)
  - `MenuLoads` (module, `end_load`, `load_frame`, `load_work`)
- [src/file_select/rules.rs](../../../crates/clean/scenes/src/file_select/rules.rs)
  - `HelmetTurns` (`Rules::helmet_turn`)
  - `MenuBrightens` (`Rules::menu_brightens`, `Rules::menu_pace`)
  - `MenuDims` (`Rules::menu_dims`, `Rules::menu_pace`)
- [src/file_select/phase.rs](../../../crates/clean/scenes/src/file_select/phase.rs)
  - `CursorMoves` (`MenuItem::TOP_TO_BOTTOM`, `MenuPhase::Choosing`, `WayOut`)
  - `CursorStarts` (`FileEdits`)
  - `HelmetTurns` (`HelmetTurn`, `MenuPhase::Confirming`, `REFERENCE_HELMET_TURN`, `TurnLeft`)
  - `ItemPressed` (`MenuPhase::Choosing`, `WayOut`)
  - `MenuBrightens` (`MenuPhase::Brightening`)
  - `MenuDims` (`MenuPhase::Leaving`, `WayOut`)
  - `MenuLoads` (`MenuPhase::LoadEnding`)
- [clean/types/src/file_select.rs](../../../crates/clean/types/src/file_select.rs)
  - `MenuLoads` (`LoadStep`)
- [src/file_select/state.rs](../../../crates/clean/scenes/src/file_select/state.rs)
  - `MenuBrightens` (`MENU_PACE_MOST`, `MenuPace`, `REFERENCE_MENU_PACE`)
  - `MenuLoads` (`FileSelectStage::Loading`)
