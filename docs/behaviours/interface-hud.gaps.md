# Interface HUD integration gaps

Game runs the HUD model in the played loop, the blackout's locked HUD, the early map's quiet
frame and the Health tail. Each call takes one admitted `Rules`: the played loop's profile, which
the locked HUD carries from the lock, and the Health tail's own. The inputs below have no
producer in some of those callers.

| Model input | Engine owner or missing prerequisite |
| --- | --- |
| who moves her | Played loop: the elevator while the shaft's lock holds her, which the shaft's turn sets; otherwise the player. Game has no producer that names a demo or someone else holding her, so a played frame under any other handler isn't detected. Blackout: its phase, the shaft until she reaches the elevator and the elevator after. Early map: record N's handler. Health tail: the tape's `can_switch`, read at N+1, can't tell the player from a demo or the facing as the frame begins. Its controls are released, so both switch alike; the tape should carry `0A42` and `0A1C` of record N |
| she faces the screen | Played loop: samus-movement's pose as the last frame left it. Locked HUD: her pose as the lock found her, carried. Early map: record N's pose. Health tail: taken as away, as above. No indexed case presses item select on a frame she turns (the decode notes' finding 1) |
| the mini-map runs, turned on; Mother Brain falls; collected; both drops; the grapple beam and stopped time in `muted_by` | Health tail: observed inputs from its tape. Played loop and locked HUD: no producer. Game passes the scope's values (runs, nothing turned on, nothing falling, collected or dropped, no grapple or stopped time), each a stand-in, not a HUD rule |
| the locked HUD's position, stock, ammunition, map and buttons | Carried from the lock, the buttons released: no producer through the blackout |
| the countdown's figures' piece counts | Counted from the imported spritemaps |
| what the doors draw on a step of a passage | world-doors' `WhatRuns`: `Drawn` and `Timer` |

The boss's room in `meet_the_boss` falls back to her current room's map cell when the doorway
has no map room (the decode notes' finding 4), a stand-in.
