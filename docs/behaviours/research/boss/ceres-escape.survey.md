# Ceres from Ridley's flight to the landing on Zebes: observer survey

Observer survey of the lean records from `chain-any-0006-E0B5` through `chain-any-0011-DF45`.
The tables use the original game's names and video-counter coordinates. For the blackout's
movie coordinates use the [cut mapping](../screens/screens-blackout.decode.md#coordinates).

**Frames.** A row's cut `c` is movie frame `seed + c`, as the stretches of
`scenarios/replay/movie-progress.toml` count them: `chain-any-0006-E0B5` 10,163,
`0007-E06B` 11,940, `0008-E021` 12,199,
`0009-DFD7` 12,463, `0010-DF8D` 12,794, `0011-DF45` 13,073 (its cut 2,123 is 15,196, the
milestone, where the game turns to loading the Landing Site). The stretch "The escape"
(11,773–13,236) starts at room 6's cut 1,610, as she touches its door; the self-destruct
sequence before it is in the stretch "Ridley's room" (#753).

## 1. Room 6 after the tail: Ridley's part 4c (cuts 867–1,609, movie 11,030–11,772)

| Cuts | What plays | Owner |
| --- | --- | --- |
| 867–993 | He takes off (rises fast, then slows), then hovers near the room's top right, his tail swinging; its tip hits her at 897 and 993 (both from the left), -15 energy and a knockback each | B8 4c-1a: his flight; 4c-1b: the tail in flight (the tip for 4b's `TailHits`); S4 knockback, hurt colours, H1 (as at 609–801) |
| 994–1,092 | She is down to 24: he gives up, rises straight off the top of the screen (to 128 px above the room) | B8 4c-2: the retreat |
| 1,093–1,157 | A hold of 64 frames; then his colours on the background and the walls' sprite row change, and the two getaway walls are placed at the room's sides (enemy slots 2 and 3) | B8 4c-2; the walls' running is already specced (`GetawayWalls`) |
| 1,158–1,269 | The getaway: stage `Getaway`; the screen turns to mode 7 and he flies away as a background picture, turning, zooming and moving by a table per frame, his wings and the baby animated, his colours dimming with the zoom; the getaway sound at its first frame. At its 105th frame (1,262) a strong shake of the back layer for 64 frames, and she is pushed out of his way (1,262–1,264: knockback pose, raised, pushed sideways until she meets a wall) | B8 4c-3: the getaway path; R3 the shake; S2 the push (samus-movement); E4 the plane |
| 1,270–1,585 | Back to the room's mode. The self-destruct sequence: the text colours are set; the timer's sprite and background tiles are uploaded over several frames; "EMERGENCY" is drawn and glows; the escape music is asked for (1,293); after 128 frames "SELF DESTRUCT SEQUENCE" is typed letter by letter (the English path skips the Japanese text) | B8 4c-4: the self-destruct sequence; E2 its tile writes; U1 the music request |
| 1,586 | The escape starts: stage `Escape`, the station's boss beaten, the timer set to one minute. The door of his room is let go and the walls hide (already specced: `LockedIn`, `GetawayWalls`, R-released, W-hides); each door's run now keeps the station shaking (`EscapeShakes`, `Back` in his room) | B8 4c-4 (the start); P1 `BossesDefeated`; H2 the countdown |
| 1,586–1,609 | The timer waits 16 frames, then runs; "EMERGENCY" keeps glowing while she is in the room | H2 countdown; B8 4c-4 (the glow) |
| 1,610–1,776 | She leaves by the door; the passage to room 5, the timer drawn and frozen | R1 world-doors (already draws the timer through a passage, `WhatRuns`, `TheFades`) |

Ridley's function runs the self-destruct sequence, so 4c-4 is B8's, not the HUD's; the HUD
owns the countdown from the frame it is started. Her energy does not change after 993. Two steam puffs touch her later (`chain-any-0009-DFD7`
cut 137, `chain-any-0010-DF8D` cut 66): each is a hit worth no energy, so she is knocked back,
flashes and is protected as after the tail's hits. No debris or quake touches her.

## 2. The escape, rooms 5 to 1 (movie 11,773–13,236)

Every room: the stage `Escape`; the timer runs during play and is frozen (drawn) during each
passage; the doors keep the station shaking (`EscapeShakes`: a 2-frame 1 px diagonal shake, now
and then a 4-frame 3 px one, of the whole screen); the haze in its red, Ridley-dead colour
(world-haze already takes any of the three colours); the rooms load their versions for Ridley
beaten (P1 `RoomStates`). Lag: the passages' overruns (borrowed until T1).

| Row, cuts (movie) | Room | What plays beyond the common part | Owners |
| --- | --- | --- | --- |
| 0007 0–95 (11,940–12,035); passage 96–258 | 5 (two doors) | the timer's slide into place begins at cut 71 (status "moving into place"): its sprite moves from off screen to its corner | H2; R3; B8 doors |
| 0008 0–99 (12,199–12,298); passage 100–263 | 4 (two doors) | the slide ends at cut 81 ("moved into place") | as room 5 |
| 0009 0–168 (12,463–12,631); passage 169–330 | 3 | five steam vents (species steam, four facings): each waits a random 1 to 32 frames from its placing, then shows its puff (seven 3-frame figures), hides 64 frames, and repeats, while it is in view; a puff touches her at cut 137: a hit worth no energy (knockback, hurt colours, protection) | B8 part 5: steam (with C1's running, drawing and contact); G2 one draw per vent at its placing; S4 knockback, hurt colours, H1 (hit worth 0) |
| 0010 0–111 (12,794–12,905); passage 112–278 | 2 (the pre-elevator hall) | eleven steam vents (one touches her at cut 66, as in room 3); falling debris: from cut 34, every 9 frames a piece of ceiling (light or dark by the random number's top bit) falls from y 42 at one of sixteen x places chosen by its low 4 bits, accelerating; landing on a block it becomes a small dust cloud with the falling-tiles sound | B8 part 6: debris and dust (with C1's projectile runner); G2; S4 knockback, hurt colours, H1 (hit worth 0) |
| 0010 passage into the shaft | 2 → 1 | the door into the shaft sets the shaft's mode 7 (identity, rotation index at its middle, 60-frame hold); in the passage's frames of work the shaft's overlay starts its rumble (dust clouds from cut 241) | R1 (the way into the shaft, now refused as a `DoorRule`); B8 part 7 |
| 0011 0–163 (13,073–13,236) | 1 (the shaft) | the overlay's rumble: 48 frames of explosions at four offsets round the door, one every 5 frames (small explosion or smoke by the random number), each with the big-explosion sound; then it hides and the shaft starts rotating (stage word's rotate flag, cut 34); the background swings by a table, back and forth; the beacon and the platform go on as before the escape (`BeaconCycles`/`PlatformTurns` say "no step" in the escape: open question 4 of the spec); eleven steam vents placed at the rotated room's positions; the door to room 2 is turned to solid blocks as the room is set up (PLM); at cut 164 she stands on the pad, still, near its middle: "made it to the elevator" | B8 part 7: the shaft in the escape; E4 the rotation's plane; W2 the PLM; R2 the room's set-up |

The countdown never runs out in this movie (49.14 s left at the elevator); its expiry is
original-only.

## 3. The explosion (movie 13,237–14,076)

| Row 0011 cuts (movie) | What plays | Owner |
| --- | --- | --- |
| 164–223 (13,237–13,296) | Made it to the elevator: she is locked; play goes on (the quakes, the shaft, the timer drawn but stopped) for 60 frames | the station's end: new F4 piece, or B8 part 7's last rule (open question 3); samus-movement for "locked" |
| 224–239 (13,297–13,312) | Blackout: play goes on while the screen fades out, 16 steps | same; the fade is the shared screen fade |
| 240 (13,313) | The game saves (SRAM, P2), the stage and the timer are cleared, the music stops and three silences are asked for | P2; U1 requests; the explosion scene's set-up |
| 241–1,003 (13,314–14,076) | Ceres goes boom: the scene is set up and waits for the music; small explosions fade in; the station explodes in growing explosion sprites (three spawners, the last a final explosion), asteroids and stars drift; the gunship flies away from the station; a 192-frame hold; the fade out | new F4 model `screens-explosion`; E4 the plane (screens-flight's `PlaneTransforms`, to be lifted); E1 the sprites; R4 any colour cycles; U1 |

## 4. The flight to Zebes (movie 14,077–15,196)

| Row 0011 cuts (movie) | What plays | Owner |
| --- | --- | --- |
| 1,004–1,045 (14,077–14,118) | the scene set up, a fade in, a mosaic transition | new F4 model `screens-zebes` (or a second scene of screens-flight, open question 4) |
| 1,046–1,429 (14,119–14,502) | Zebes and its stars placed; "PLANET ZEBES" fades in and out | same; E1 sprites; the label's fade |
| 1,430–1,984 (14,503–15,057) | the gunship flies toward Zebes: drifting right, turning left, drifting left (the same plane rule as the flight to Ceres) | same; E4 |
| 1,985–2,122 (15,058–15,195) | a 64-frame hold, then the scene slides away | same |
| 2,123 (15,196) | the game turns to loading the Landing Site: the milestone | the next milestone |
