# The options menu: decode and harness

Companion to the [options spec](../../screens/screens-options.md). Keep these notes outside confined
exports.

## Sources

Watched first in the `any-power-on` records, cuts 465 to 567, then pinned in
[Bank 82](https://patrickjohnston.org/bank/82). Game state 2 (`$82:EB9F`) runs the routine of
the options menu index `$0DE2`, then the menu objects and, from index 2, BG1.

### OptionsLoad

- Index 0 `$82:EBDB`: handle fading out (already dark), NMI enabled, fade delay `$0723` and
  counter `$0725` 0, index 1 (the pass that ends at 465).
- Index 1 `$82:EC11`: layers, window and colour math off, scrolls 0, the menu palettes, five
  tilemaps decompressed, the options tilemap, the cursor `$099E` = 0, the missile and the
  border objects, index 2, the language highlight. The pass runs as lag 466 to 471 and ends at
  472 (the index already reads 2 at the lag cut 471).

### OptionsLoadWorkCompletes

`any-power-on:471` interrupts finalisation in Bank 80 at `$8A2E`, called from
`$82:8972`, after the effect sender. The menu has already reached its second loading
step's end at that cut. Compare the returned work end alongside the advanced menu
stage and blank screen. The requested end at 472 consumes that pass. The first
brightening step remains at 473. Preserve this distinction in the live Options
harness without furnishing the expected stage or returned work result as timing.

### OptionsBrighten

- Index 2 `$82:ECE4`: handle fading in (`$80:894D`, delay 0: one level per finished frame) until
  0Fh, then delay and counter 0 and index 3. 1 at 473 to 15 at 487.

### OptionsCursor

Index 3 `$82:ED42`, first: Up (0800h) moves the cursor `(c - 1) mod 5`, otherwise Down (0400h)
`(c + 1) mod 5`, each with sound 37h of library 1 (`CursorMoved`).

### OptionsChoice

Index 3 `$82:ED42`, after the cursor's move (`OptionsCursor`):
- B (8000h) sets index Bh (`$82:EE6A`: fade out, then game state 4, file select).
- Otherwise A (0080h) or Start (1000h): sound 38h (`Selected`) and the item's routine
  `$82:EDA7`:
  - start game `$82:EDB1`: when the loading game state `$7E:D914` is main gameplay (5), index 4
    at once; otherwise fade delay and counter 0 and index Ch;
  - English and Japanese text `$82:EDDA`: the cursor 0 and `$09E2` switched. Both items share
    the one routine, and it reads only `$09E2`, never the cursor: 1 becomes 0 and 0 becomes 1,
    so choosing the text of the language already in force switches to the other
    (`C-language-english-on`, `C-language-japanese-on`, `C-two-language-then-start`);
  - controller and special setting `$82:EE55`: mosaic on for BG1 and BG2 with block size 0
    (`$57` = 03h), delay and counter 0, index 5.

### SpecialSettings

Index 8 `$82:F024`:
- Up and Down `mod 3` with sound 37h.
- Then B: sound 38h, the cursor 0, `$82:EE55`.
- Otherwise A, Left, Right or Start (mask 1380h): sound 38h and `$82:F088`. Items 0 and 1 switch
  the flag at `$82:F0AE` (`$09EA` weapon-reset, `$09E4` moonwalk) by `$82:F08E`; item 2 is
  `$82:F0B2` (the cursor 0, `$82:EE55`).

In the movie, Down and Left latched at 518 move the cursor to moonwalk and switch it on (seen
at 519). B latched at 519 dissolves back at 520.

### Dissolve

- Index 5 `$82:EF18`: handle fading out with delay 0, block size (`$57` high nibble) up one to
  at most 15. At forced blank: NMI enabled, delay and counter 0, always index 6 (the dissolve
  in), and the destination's tilemap by the cursor (0: options; bit 2: special settings, which
  set the highlights; otherwise controller settings with the bindings loaded and drawn). There
  is no separate target in the game: the cursor is it, so the spec derives the destination from
  the cursor (start game, special settings or controller settings while dissolving).
- Index 6 `$82:EFDB`: handle fading in, block size down one to at least 0; at 0Fh mosaic off,
  delay and counter 0, then index 3 (cursor 0), 8 (special, the cursor 0) or 7 (controller, the
  cursor 0).

The cursor still reads 4 at 503 to 517, the item the dissolve left from; it is 0 from 518.

### OptionsLeave

The three hand-offs of start game, and the return to file select. Index Ch `$82:EE92`: handle
fading out with delay 0; at forced blank NMI enabled, delay and counter 0, index 4 (567). Index
4 `$82:EEB4` runs in the frame that ends 568: a loading game state of 0 starts game state 1Eh
(the intro) with the cinematic function `$8B:A395` (`IntroBegins`); 22h, a file saved after the
station's escape, starts game state 22h with the explosion's function `$8B:C11B`
(`EscapeBegins`); 5, main gameplay, was sent to index 4 at once by `$82:EDB1` without the fade
(`PlayContinues`). P2 also gives 1Fh, the arrival at Ceres (`CeresBegins`, below). The frame
that ends 568 only sets the game state, the intro's function, the cursor 0 and the fade's
delay and counter 0, so nothing on screen changes there; it is the intro's first frame end,
and the intro reads the language `$09E2` and keeps the bindings (it saves and restores them).
Index Bh `$82:EE6A`, the same fade, ends in game state 4.

### OptionsBegins

Source: [Bank 82](https://patrickjohnston.org/bank/82/) main loop, the game state's routine. File
select's last frame of work sets game state 2 (`OptionsBegin`, seen at 464). The next frame of
work runs the options' index 0, so the frame end after the way out is the menu's first (465,
finished, step 1). The settings are the live profile's `$09E2`, `$09EA`, `$09E4`, as P2 left
them. Game's `Screen::handed_on` made this match and asked P2 for the file, refusing a file P2
could not start (`Fault::FileUnstarted`), and carried how the file begins in its `Options`
wrapper. The spec now owns the begin and the refusal. The menu takes how the file begins from
P2 when start game is pressed, as `$82:EDB1` reads `$7E:D914` then. In the original the menu
begins for any file; the refusal of a file P2 reports none for stands until such files are owned.
R-begins-after-file-select is `any-power-on:465`, with file select's 464 before it.

### OptionsButtons

Source: the menu steps that act on the new presses `$8F`: start game `$82:EDB1`, which index 3
`$82:ED42` runs on A (0080h) or Start (1000h) after its Up (0800h), Down (0400h) and B (8000h)
tests; and the special settings' index 8 `$82:F024`, which tests Up, Down and B, then A, Left
(0200h), Right (0100h) and Start through the mask 1380h. No index tests X, Y, L, R or Select.
Game's `options::action` made this mapping. The spec now states it, and the model takes the
pad's buttons.

### The arrival at Ceres (`CeresBegins`)

`$82:EDB1` skips the fade only for a loading game state of 5. A file saved at the arrival has
1Fh, so start game fades out (index Ch), and index 4 `$82:EEB4` stores 1Fh as the game state.
That is the arrival's setup, as after the intro. Game mapped this file to `ChosenFile::InPlay`,
which plays it as `PlayContinues` with no fade. That was a bug in game, fixed by this entry. No
movie reaches it.

### Two frames by one frame end (#1089)

The menu now reads the platform's frame end as `types::FrameEnd` (0, 1 or 2 finished frames,
each with its new presses `$8F` as it began), the title's form. In the original two frames of
work never finish by one frame end in the menu:
- A frame of work finishes when the main loop's wait for NMI (`$80:8338`) is acknowledged, so
  two finish by one frame end only when two NMIs fall in one interval. The title's one case (308)
  is the set-up enabling NMI inside the vertical blank after NMI had been off
  ([title notes](screens-title.decode.md)), a 0-to-1 edge of `$4200` bit 7 with the vertical
  blank's NMI flag still set.
- No routine of game state 2 (`$82:EB9F` to `$82:F4DB`, the indexes 0 to Ch and the menu
  objects) calls Disable NMI `$80:835D` or writes `$4200`. The four calls of Enable NMI
  `$80:834B` (`$82:EBE7`, `$82:EE76`, `$82:EE9E`, `$82:EF32`) OR 80h into `$84` while it is
  already set, so they make no edge. The subroutines the menu calls (`$80:8924`, `$80:894D`,
  `$80:9049`, `$80:91A9`, `$80:B0FF`, `$81:8000` and the bank 82 drawing routines) touch neither.
- NMI is on as the menu begins: file select's last frame of work finished by an NMI (464), and
  `$84` reads 81h at every cut 460 to 567.
- In `any-power-on` 465 to 567 the NMI count `$05B8` steps by exactly 1 at every cut and the
  finished count `$05B6` by 0 (466 to 471, the load's pass) or 1. A scan of every cached row
  finds `any-power-on` alone in game state 2 (104 cuts) and no cut there where either count
  steps by 2.

So no record reaches a two-frame end in the menu, and the vectors for it are constructed. The
spec's rule (each frame in turn, the first whole before the second, each with its own presses;
the sounds of both, oldest first) is the title's, applied to the menu's entries one frame at a
time as the original's index routine would run them.

A two-frame end whose first frame takes a way out: in the original the frame of work after each
way out is no longer the menu's. After `IntroBegins`, `EscapeBegins` and `CeresBegins` (index Ch
at forced blank sets index 4) and after `PlayContinues` (index 4 set at once by `$82:EDB1`), the
next frame runs index 4 `$82:EEB4`, which sets the next game state, the spec's first frame of the
following piece (568 in the movie). After `FileSelectAgain` index Bh has already set game state
4, and after `ControlsBegin` the next frame runs index 7 `$82:F159`, the controller settings. So
the second frame belongs to the piece that follows, and such a frame end is Unsupported in the
menu's spec, as one after a way out is: the menu refuses it and leaves its State as it was before
it, which is what the clean model's step does on a way-out stage (`NextPiece`, the State
untouched). The menu reports nothing across to the piece that follows; that piece's spec states
the frame when it is owned. File select's #1089 spec words its own case the same way.

## RAM mapping

| Quantity | Source | Notes |
| --- | --- | --- |
| screen | the record's `inidisp` | |
| cursor | `$7E:099E` | the item's index in the menu's order |
| block size | `$7E:0057` high nibble, mosaic on when its low bits are 03h | 03h at 488 and 520, F3h at 503 and 535, 00h when off |
| settings | `$7E:09E2` Japanese text, `$7E:09EA` weapon-reset (labelled ICON CANCEL on screen), `$7E:09E4` moonwalk | all 0 from the new file; moonwalk 1 from 519 |
| stage, load step, target | `$7E:0DE2`, `$7E:0998` | compared through their effects |
| how the file begins (P2's `StartRoute` report, `FileBegins`) | `$7E:D914` (loading game state), read at the start-game press | 0 intro (a new file), 22h escape, 1Fh the arrival at Ceres, 5 play |
| sounds asked for | the library 1 sound queue `$7E:0656..0665`, its end index `$7E:0646` | the entries added since the last finished cut: `CursorMoved` 37h, `Selected` 38h (37h, 38h at 488 and 519; 38h at 520 and 552) |
| finished frames, random number (the frame owner's) | `$7E:05B6`, `$7E:05E5` | as in the title notes; no frame of work here holds across a frame end, and none finishes two by one |
| whether the game had its work done (borrowed) | the record's cut kind | |

## Harness contract

Row `any-power-on`, continuing file select's run: `OptionsBegin` at 464 hands over `Loading`
with `Blank(0)` and the new file's settings (all off) from P2. The run plays 465 to 567; the
frame that ends at 568 is the intro's (row `any-intro-0568`), which the options hand the
settings and the new file, and which stops the run as Unsupported until the intro is owned.

Compared, per cut:
- `screen`, every cut;
- `finished frames` and `random number` (the frame owner's), as in the title notes;
- at finished cuts: the block size (off or its size), the three settings, and the cursor
  wherever the State holds one (from 472 on);
- the sounds asked for, at finished cuts: the library 1 queue's entries added since the last
  finished cut, against the sounds asked for since it. Expected and played are sorted, so the
  order within one interval is not compared.

Planted faults: leave the moonwalk off on Left, which must fail on the settings at 519; and Up
moving the cursor down, which must fail at 488 on the cursor (the cursor reads 1, not 4).

Not compared, and why (the root's ruling: the picture is not compared): VRAM, CGRAM and OAM (the
menu text, the highlights, the missile, the borders); the controller bindings (unchanged here,
the chosen file's).

Borrowed (named in the runner's `BORROWED`), under MODEL decision 35: whether the game had its
work done by each frame end (the cut kind).

## Reference

$TEMP/collab/title-752/scratch/opmodel.py runs the spec on every vector, and 37 of 37 agree.
oppercut.py runs it per cut over `any-power-on` 465 to 567 from the hand-over, and all 103 cuts
agree:
- screen 103 of 103;
- finished frames 103 of 103;
- random number 97 of 97 (the finished cuts);
- block size 97 of 97;
- settings 97 of 97;
- cursor 95 of 95;
- sounds asked for 103 of 103.

A do-nothing model (the hand-over State frozen) agrees at 0 of 103 cuts: screen 11 of 103,
finished frames 0 of 103, random number 0 of 97, block size 37 of 97, settings 48 of 97, cursor 0 of 97, sounds 99 of 103.

For #1020 the local `~/scratch/collab/screens-options-1020-obs/ref/opmodel.py` replaces the lost
model above. It runs the spec with OptionsBegins, OptionsButtons and the arrival at Ceres on every
vector, and 48 of 48 agree. percut.py there predicts which screen runs per cut over
`any-power-on` 272 to 567. It agrees at 296 of 296 cuts (the options menu first at 465), against
121 for a do-nothing model. The harness compares no new field: the begin is checked through the
screen, the load's steps and the settings, as before.

For #1089 `~/scratch/collab/screens-options-1089-obs-ref/opmodel.py` plays each finished frame of a
frame end in turn, with its own presses, and refuses a frame end whose first frame takes a way out,
as one after a way out. It agrees with 71 of 71 vectors (48 before, 21 two-frame, and 2 for choosing
the language already in force). A model that sets the language to the text chosen, instead of
switching it, agrees with 68: it fails `C-two-language-then-start`, `C-language-english-on` and
`C-language-japanese-on`. Of the first 69, played on one finished frame only it agrees with 49, and
fed the first frame's presses for both with 65. percut.py there runs it per cut over
`any-power-on` 465 to 567 from the hand-over at 464, fed the record's finished count and the presses
latched at the last finished cut, and compares the record's screen (`$51`), block size, settings,
cursor and sounds. All fields agree at 103 of 103 cuts, against 7 for a do-nothing model (the
hand-over State frozen):
- screen 103 of 103 (do-nothing 11);
- block size 97 of 97 (do-nothing 37);
- settings 97 of 97 (do-nothing 48);
- cursor 96 of 96 (do-nothing 0);
- sounds asked for 103 of 103 (do-nothing 99).

scanall.py there is the scan of every cached row for a two-frame or two-NMI cut in the menu.
