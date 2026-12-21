# Interface HUD integration gaps

Game runs the HUD model in the played loop, the blackout's locked HUD, the early map's quiet
frame and the Health tail. Each call takes one admitted `Rules`: the played loop's profile, which
the locked HUD carries from the lock, and the Health tail's own. The inputs below have no
producer in some of those callers. Where game can see that the other value is absent, it feeds
the absent value and refuses the frame otherwise (`UnproducedInput`); where it can't, the value
is a named stand-in, whose producers #1000 item 11 assigns.

The Health gauge check compares the remembered energy and all 16 displayed words.
It cannot distinguish a held word from an identical rewrite or establish the time of
that write.

| Model input | Engine owner or missing prerequisite |
| --- | --- |
| who moves her | Played loop: the elevator while the shaft's lock holds her, which the shaft's turn sets; otherwise the player. No producer names a demo or someone else holding her, so a played frame under any other handler isn't detected: a stand-in. Blackout: its phase, the shaft until she reaches the elevator and the elevator after. Early map: record N's handler. Health tail supplies `item_switch` at N+1. Only `CanSwitch` is admitted. Released controls give the same answer for player and demo movement. Identifying the caller still requires the movement handler and facing at N. |
| she faces the screen | Played loop: samus-movement's pose as the last frame left it. Locked HUD: her pose as the lock found her, carried. Early map: record N's pose. Health tail: taken as away, as above. No indexed case presses item select on a frame she turns (the decode notes' finding 1) |
| both drops | Played loop and locked HUD: fed as nothing while nothing is selected after the controls, where a drop changes nothing; a frame with a selection is refused (`UnproducedInput::Drop`). Health tail: its tape |
| the grapple beam in `muted_by` | Played loop and locked HUD: fed as absent while she doesn't have the grapple beam on; a frame where she has it is refused (`UnproducedInput::GrappleBeam`). Health tail: its tape |
| collected | Played loop: no producer, fed as none. Its ammunition and stock are held from the seed, so game can't see a pickup: a stand-in. Locked HUD: carried counts, likewise. Health tail: its tape |
| stopped time in `muted_by` | Played loop and locked HUD: no producer, fed as running: a stand-in. Health tail: its tape |
| the mini-map runs, turned on in play; Mother Brain falls | Played loop and locked HUD: no producer, fed as running, not turned on, not falling: stand-ins. Health tail: its tape |
| the locked HUD's position, stock, ammunition, map and buttons | Carried from the lock, the buttons released: no producer through the blackout, stand-ins |
| the countdown's figures' piece counts | Counted from the imported spritemaps |
| what the doors draw on a step of a passage | world-doors' `WhatRuns`: `Drawn` and `Timer` |

The boss's room in `meet_the_boss` falls back to her current room's map cell when the doorway
has no map room (the decode notes' finding 4), a stand-in.

## Content and comparison limits

- **The HUD spec's defined domain.** A missile count past 999, or a super missile or power
  bomb count past 99, shows its last digits; the original reads past its digit table there and
  shows other pictures. An unselected one-shot item is not representable.
  Outside-map cells follow the stated blank, uncharted and unexplored rule, except the named
  `LastColumnsShift` beyond pictures. Exploring an outside-map cell changes nothing.
  The original can read adjoining bitmap or map data there. See
  [the HUD input domain](../../interface/interface-hud.md#15-the-inputs-domain).
  The model also applies a map turn-on before a boss blanks the map; the original's result
  follows actor order when both happen together. No vanilla room holds both actors.

## Station controller scope

Station checks item bindings after the movement bindings. An unrecognised select
or cancel binding refuses the whole turn, including a neutral sample. The order of
multiple refusals only selects the diagnostic. The ordinary item rules still decide
whether to act on a valid press.
