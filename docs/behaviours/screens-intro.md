# The intro: behaviour spec

Mechanisms: types::button, render::light, render::palette, types::program

Mechanism spec: its music requests are rows of the
[music request](audio-music-request.md#the-senders-rows): `sound::MusicRequest`, and its reply
`sound::MusicReply`.

What the player sees at the start of the intro: the screen stays dark while the first tune
loads, then slowly brightens on the opening's words; they hold while the first tune plays and the
second follows, then the picture slowly darkens. Page 1 is made ready in the dark, and once its
tune has loaded it slowly brightens while its text is typed beside Samus's blinking eyes; at its
end the caret blinks. The next press starts the flashback to the battle on Zebes. The fight
dissolves back to the text while page 2 types. The next press shows Samus finding the baby.
Page 3 types over the return to text. The press after page 3 shows the delivery, with the picture
panning as the baby comes into view. Page 4 types as the delivery fades away. Page 4's text dissolves
into a picture of the baby being examined, the baby rising into view as the picture settles; Samus's eyes
blink beside the text; the picture dissolves back to text and page 5 is typed out letter by
letter, each letter glowing as it appears, with a click every other letter and a caret running
ahead; the caret blinks and the game waits for a button; the press clears the text and page 6 is
typed ("CERES STATION WAS UNDER ATTACK!!"), Samus's eyes now staring; after a pause the
picture fades to black and the flight to Ceres begins. Written behaviour first, from the oracle's
records over time. Vectors:
[`scenarios/vectors/screens-intro.toml`](../../scenarios/vectors/screens-intro.toml).

## Header

**Scope: the intro's model (the plan's F2), in parts.** Specced: the intro's opening and page 1,
from the intro's start to the wait for the press that starts the battle on Zebes (§7,
§8), the flashback and the return to page 2 (§9), the discovery and delivery with pages 3 and 4
(§10), and the intro's last row, from page 4's turn to its end (§2–§6). The intro carries the
stage and waits, the dissolve's colours and count, the picture's scroll, the baby during
delivery and examination, the page being typed, the caret, the glowing letters, Samus's eyes,
the brightness and fade count, and whether the fight is still visible.

**The shared shape.** The intro is built from four mechanisms, each in a player's terms:
1. **Picture scripts** (§2): the pages, eyes, baby and caret each use a shared program.
   A picture can be a letter, a look of the eyes, a frame of the baby, the caret or a blank.
   The page gives a new letter its caret place, glow and click (§5).
2. **The dissolve** (§3): one set of colours dims to black while another brightens from black,
   in 32 even steps, one every 4 frames.
3. **The brightness fades:** the fade out at the end (§6), the same rule as the flight's fade
   out, which a later piece can make one entry; the slow fades in and out of the opening and
   page 1 (§7, §8), one level every 2 frames.
4. **Moving pictures:** the delivery's horizontal pan (§10) and the baby's rise during the
   examination (§4). The flight owns its drifts and rush.

**What it reads.**
- **The pad's new presses** (the movie's input): whether any button was pressed anew this frame.
- **Whether a track waits** (`sound::MusicReply`'s `waiting`): whether a request asked for still
  waits to take effect, read by the opening's and page 1's waits.
- **The fight is ready to dissolve back to text** (the flashback fight's signal): its explosions have held for their closing interval.
- **The discovery is ready to dissolve back to text** (the discovery encounter's signal):
  the egg has hatched and the open shell has held for its closing interval.
- **The language** (the options' setting): this piece plays the English pages; a Japanese
  setting is Unsupported at the intro's start.
- **The scene's content** (in our format): the scripts (the pages' letters, places and holds,
  including pages 1 to 6, the eyes', the delivery and examination baby's scripts and the
  caret's two), the full colours of the scene's 256 colours, which
  colours belong to the text and which to the picture in each dissolve, the colours the caret
  takes once the text is back, and the caret's home.

**What it hands the others, each frame:** the screen's 256 colours, the picture's height, the
pictures the scripts show and where (the letters with their colour sets, the eyes, the baby, the
caret), the brightness, to the renderer; each click asked for and the music's stop at page 6,
to audio (U1), and the opening's and page 1's music requests (§7, §8); on the frame it begins,
that the equipment for the played scenes is lent; on the frame it ends, that it is done, and that the equipment lent for the
played scenes is returned: the next frame is the flight's (screens-flight `FlightIsMadeReady`).
During the flashback, the intro asks production to start the encounter, chooses how the fight
and text are shown, and tells the renderer when to hide Samus and her shots.
For discovery it asks production to start the played discovery and later to remove its actors
and stop room play. Delivery and examination select their pictures, publish their scroll and
draw the baby through the intro's scripts.

**What it leaves.** The pictures themselves are content drawn by the platform; the line split
of the colour blend during a dissolve is the platform's line program (E3); the lag frames are
the platform's (T1); playing the click and stopping the music are audio's (U1).

**Timing.** [Intro work across cuts](#14-intro-work-across-cuts) specifies the separate work,
room and publication admissions and the Intro's effects on each. T1 supplies their timing.

**What it replaces.** The intro's own step walker and script position. The page, eyes, baby
and caret keep their own choice of script, turns and the meaning of their signals.

**Notation.** Places on the text layer are columns and rows of 8 px; screen places are pixels,
x rightward and y downward, 16-bit. A colour is three channels (red, green, blue); a channel's
level is in 256ths of a level, 0 to 8,191 (31 is `31 × 256`), and the colour shown is each
channel's whole levels, `level / 256` modulo 32.
Frames in the script rules count Intro work frames. An interrupted work frame can carry
its results to the next cut under the timing companion.

---

## 1. What the player can tell

### 1.1 Quantities

| Quantity | Units | Why the player can tell | Read by |
| --- | --- | --- | --- |
| the intro's stage | `IntroStage`: the opening's `Begins`, `OpeningLoads`, `OpeningBrightens`, `OpeningPause`, `FirstTune`, `SecondTuneLoads`, `SecondTune` or `OpeningDarkens`; page 1's `PageOneMadeReady`, `PageOneLoads`, `PageOneBrightens` or `PageOneWaits`; `IntoFight`, `Fight`, `PageTwoPending`, `OutOfFight` or `PageTwoWaits`; `IntoDiscovery`, `Discovery`, `PageThreePending`, `OutOfDiscovery`, `PageThreeWaits`, `IntoDelivery`, `Delivery`, `PageFourPending`, `OutOfDelivery` or `PageFourWaits`; `ToScene`, `Scene`, `ToPageFive` (the baby has signalled page 5), `ToText`, `Text`, `WaitingForPress`, `FadingOut` or `Done` | what the screen shows | every entry |
| the stage's wait | frames, 0 to 32,768; 65,535 only after a hold that ran out from 0, in a stage that does not read it | how long the opening holds each part | `OpeningUnfolds` |
| the colours | 256 colours, each three channel levels in 256ths, 16-bit | the picture's colours | `PicturesDissolve`, `BattleDissolves`; output (the colours shown) |
| the colours' steps | 256 colours, each three steps in 256ths: a colour's full level × 8, so 32 steps make it full | how fast each colour fades | `PicturesDissolve`, `BattleDissolves` |
| the dissolve's count | frames, 0 to 65,535 | when the dissolve steps and ends | `PicturesDissolve`, `BattleDissolves`, `BabyRises`, `BabyLeaves`, `BabyCrossesThePicture` |
| the fight visible | `bool`: whether Samus and her shots appear in front of the fight sprites | `BattleDissolves`; output (the sprite drawing) |
| the picture's scroll | x in px, 0 to 32. The height is y in px, signed 16-bit | where the picture stands | `BabyRises`, `BabyCrossesThePicture`; output |
| the baby | its x and y in px, 16-bit, and its script's place, or none | where the baby is during delivery or examination | `BabyRises`, `BabyLeaves`, `BabyCrossesThePicture`, `ScriptSteps` |
| a script's place | for each script (the page, the eyes, the baby, the caret): which script and its `program::Cursor`. The hold is `program::Frames`, and the repeat count is `Option<program::Times>`. Both positive quantities range from 1 to 65,535 | which picture shows and when it changes | `ScriptSteps` |
| the caret | its place, px, and its script's place | where the next letter goes and whether the caret shows | `LetterIsTyped`, `CaretBlinks` |
| the glowing letters | up to 8, each its place (column, row), the colour set it takes next (0 to 3) and frames left | how bright each new letter is | `LetterGlows` |
| the click turn | `bool`: whether the next letter's turn clicks | which letters click | `LetterIsTyped` |
| the screen's brightness | `ScreenLight` ([screen-light](screen-light.md)): a level, 0 to 15 (0 black, 15 full), and blank (`Blanked` below and in the vectors: nothing shown at any level) or lit (`Shown`) | how bright the picture is | `PictureDarkens`, `IntroEnds`; output |
| the fade's count | `FadeCount`, frames, 0 to 32,768; 0 to 2 in the slow fades' stages | when the picture next darkens or brightens | `PictureDarkens`, `SlowFade` |
| the fade's rhythm | frames, `d` (`PictureDarkens`): a rule, not State | how many frames each level holds | `PageEnds`, `PictureDarkens` |

### 1.2 What it remembers: state a caller can hold

Every quantity of §1.1 but the rhythm: nothing else. A caller can build any of them in any value
this spec allows, read them back, carry them and restore them; a vector's `before` builds them
and its `after` reads them back.

### 1.3 What it reads (Inputs)

| Input | Type | Read by |
| --- | --- | --- |
| a press | `bool`: any button pressed anew this frame (the movie's pad) | `PressTurnsThePage`, `PageEnds`, `BattleBegins`, `DiscoveryBegins`, `DeliveryBegins`, `ExaminationBegins` |
| the fight ready to return | `bool`: event received from the flashback fight after the ordinary stage step of the same finished frame | `PageTwoBegins` |
| the discovery ready to return | `bool`: event `ReadyForPageThree` from the egg at the end of its closing hold, after room play | `DiscoveryReturns` |
| a track waits | `sound::MusicReply`'s `waiting`: a request asked for still waits to take effect | `OpeningUnfolds`, `PageOneBegins` |
| the language | the options' setting: English (a Japanese setting is Unsupported) | the caller, at the intro's start |
| the scripts | content: each a list of steps (§2): the pages 1 to 6, the eyes' two (blinking, page 6's), the delivery and examination baby scripts, and the caret's two (steady, blinking) | `ScriptSteps`, `LetterIsTyped`, `CaretBlinks` |
| the full colours | content: the scene's 256 colours as the dissolves head for them | `PageFiveBegins`, `BattleBegins`, `PageTwoBegins`, `DiscoveryBegins`, `DiscoveryReturns`, `DeliveryBegins`, `PageFourBegins`, `ExaminationBegins` |
| the dissolve's sets | content: for each dissolve, the colours that dim and those that brighten; for page 5, the text's colours that start black | `PicturesDissolve`, `BattleBegins`, `BattleDissolves`, `PageTwoBegins`, `PageFiveBegins`, `DiscoveryBegins`, `DiscoveryReturns`, `DeliveryBegins`, `PageFourBegins`, `ExaminationBegins` |
| the caret's colours | content: the colours, by index, the caret takes on returning from delivery or examination | `DissolveEnds` |
| the caret's home | content: its place as a page begins, px | `PageFiveBegins`, `PressTurnsThePage`, `PageTwoBegins`, `DiscoveryReturns`, `PageFourBegins` |

### 1.4 What it reports (Outputs)

| Output | Type | Read by |
| --- | --- | --- |
| the colours shown | 256 15-bit colours: each channel's `level / 256` modulo 32, taken on each step of a dissolve | output (the renderer) |
| the pictures | each script's picture and place; each letter with its colour set; whether the caret shows | output (the tile writing, the sprite drawing) |
| the text cleared | an event | output (the tile writing) |
| a click | an event, per letter that clicks | U1 (the sound's request) |
| the brightness | `ScreenLight`, every frame | output |
| the music's requests | `sound::MusicRequest`s, in order: `Silence`; `Set(opening_first)`, `Set(opening_second)` or `Set(intro_pages)`; `Track(captivity)`, `Track(galaxy_at_peace)` or `Track(pages_theme)`; each with delay `Usual` unless it names `After(14)` | the music request |
| the equipment lent | `player::intro_entry::state::EquipmentChange` as the intro begins, her missiles and their capacity 900 and the default buttons, for the played scenes | the owners of her equipment and of the buttons |
| the equipment returned | `player::intro_entry::state::EquipmentChange` as the intro ends, her missiles and their capacity 0 and the player's own buttons back, undoing what the played scenes lent | the owners of her equipment and of the buttons |
| the flashback request | `StartZebesFight` or `HideFightSamusAndShots`, events. Production applies the start before room play and the hide after room play, before drawing | production and the fight owners |
| the discovery request | `StartDiscovery` or `FinishDiscovery`, events. Discovery applies start before room play and finish after the final room turn | production and the discovery encounter |
| the picture selected | `Discovery`, `Delivery` or `Examination`, event | production and the renderer |
| the picture's scroll | x and y in px, every frame | E4 |
| the discovery dissolve count | frames remaining after the intro's stage step | the demo producer |
| the flashing lights begin | event as the dissolve into the fight finishes | the fight's light effect |
| the picture layout | event choosing the split blend, the plain fight picture, the plain scene picture or the plain text picture | E3 and E4 |
| the text updates | an event that pauses or resumes publishing text tiles | E2 |
| the intro done | `bool`: the stage is `Done` | the caller: the next frame is the flight's |

---

## 2. Picture scripts

### ScriptSteps
- kind: mechanic.
- summary: the intro's four picture scripts run their steps in order, holding what they show
  and handing the scene their signals.
- params: none (the steps are content).
- switch: Fixed.
- A page, eyes, baby or caret script takes its turn → use
  [TheScriptsRun](world-blocks.md#thescriptsrun) with a picture or blank as its show, the
  row's frames as its hold, and a scene cue as its signal. Its saved place is the returned
  cursor. When the program ends, remove the script. [R-eyes-hold, R-eyes-next, R-eyes-back,
  C-script-picture, C-script-back, C-script-repeat, C-script-repeat-last, R-page5-end]
- A script is placed → it stands before step 0 with one frame and no repeat count.
  See §11 for when its first turn comes.
  [R-page6-begins, R-page5-begins, R-page5-end, R-page6-caret]
- A script returns one or more signals → save its new place or removal first, then apply
  the signals in the order received. See §11 for the order of signals and letters.
  The scenes that the signals start or change are specified in their own entries.
  [R-baby-signal, R-page5-end, R-page6-caret, C-script-signals]
- The camera sees the eyes, baby or caret after the scripts run → show the picture where
  its cursor stands on a picture step. A blank, an absent script or a cursor before a
  step shows nothing. [R-caret-blink, C-caret-steady, R-page5-end]
- checked: oracle (recorded cases E1 to E3, B1, P5 to P8, W1 to W3). Constructed.

## 3. The dissolves

### PicturesDissolve
- kind: mechanic.
- summary: in a dissolve, every fourth frame each colour of one set dims by its step and each
  of the other brightens by its step, and the screen shows the new colours; after 128 frames the
  dissolve ends.
- params: the beat, every 4 frames (the sets are the scene's content).
- switch: Fixed.
- `ToScene`, `IntoDelivery` or `IntoDiscovery`, the count `n` a multiple of 4 → the
  outgoing text colours dim, the scene colours brighten, all colours are shown and the count
  becomes `n − 1` [R-to-scene-step, C-delivery-colours, C-discovery-colours]
- `ToText`, `OutOfDelivery` or `OutOfDiscovery`, the count `n` a multiple of 4 → the
  text colours brighten, the scene colours dim, all colours are shown and the count becomes
  `n − 1` [R-to-text-step, C-delivery-out-colours, C-discovery-out-colours]
- Either dissolve, its count `n` not a multiple of 4 → the count `n − 1`, the colours left
  [R-to-scene-hold, R-to-text-hold]
- A colour that dims → each channel `level − step`, modulo 65,536 [R-to-scene-step, C-dim-wraps]
- A colour that brightens → each channel `(level + step)` modulo 8,192 [R-to-scene-step,
  C-dim-wraps]
- So from a colour at its full level, 32 dims bring it exactly to 0, and from 0, 32 brightens
  exactly to its full level, since the step is a 32nd of it.
- checked: oracle (recorded cases X1–X4 and the discovery and delivery dissolve intervals); constructed.

### DissolveEnds
- kind: mechanic.
- summary: When the dissolve ends, the plain picture appears. Returning from delivery or examination also restores the caret's colours.
- params: none.
- switch: Fixed.
- `ToScene`, `IntoDelivery` or `IntoDiscovery`, the count was 0 → enter `Scene`,
  `Delivery` or `Discovery` respectively. The count is 65,535. Clear the text and select
  the plain scene [R-to-scene-end, R-delivery-settles, R-discovery-settles]
- `ToText` or `OutOfDelivery`, the count was 0 → the stage `Text`, the count 65,535;
  select plain text and show the caret's colours without changing their dissolve levels
  [R-to-text-end, R-delivery-text, C-delivery-out-last-colours]
- `OutOfDiscovery`, the count was 0 → the stage `Text`, the count 65,535; select plain
  text and keep the colours published by the final dissolve step [R-discovery-text, C-discovery-out-last-colours]
- checked: oracle (recorded cases X5, X6, D2, D7, L4, L8).

## 4. The baby

### BabyRises
- kind: mechanic.
- summary: as the picture dissolves to the scene, on each frame that leaves the dissolve's count
  a multiple of 4 the picture moves down a pixel and the baby rises a pixel, until the
  picture's height reaches 8.
- params: the height it stops at, 8 px.
- switch: Fixed.
- `ToScene`, the baby placed, the dissolve's count a multiple of 4 after this frame's dissolve,
  the picture's height `y` under 8 → the height `y + 1`, the baby's y − 1 [R-baby-rises,
  C-baby-at-eight]
- checked: oracle (recorded case B2); constructed.

### BabyLeaves
- kind: mechanic.
- summary: once the dissolve back to the text reaches its last count, the baby is gone.
- params: none.
- switch: Fixed.
- `ToText` or `OutOfDelivery`, the baby placed, the dissolve's count 0 after this frame's
  dissolve → remove the baby before drawing [R-baby-leaves, R-delivery-baby-leaves]
- checked: oracle (recorded cases B3, L7).

## 5. The pages

### PageFiveBegins
- kind: mechanic.
- summary: the baby's script signals page 5: on the next frame the page's script is placed and
  the picture starts back toward the text, its text colours black and every other colour at
  its full.
- params: the dissolve's count 127.
- switch: Fixed.
- `Scene`, the signal "page 5" → the stage `ToPageFive` [R-baby-signal]
- `ToPageFive` → the stage `ToText`; page 5's script placed, the click turn off; every colour at
  its full level and its step its full level × 8, then the text's colours at 0, and every
  colour shown taken; the dissolve's count 127; the caret at its home on its steady script
  [R-page5-begins, C-page-begins]
- checked: oracle (recorded cases B1, P1); constructed.

### LetterIsTyped
- kind: mechanic.
- summary: each letter of a page appears as its step begins, glowing; the caret moves to where
  the next letter goes; every other letter clicks, spaces silent.
- params: the caret's place, `(8 × column, 8 × row − 8)`; at most 8 letters glow at once.
- switch: Fixed.
- A page's step begins with a letter at `(column, row)`, the click turn `t` → the click turn
  `not t`; a click asked if the turn is now on and the letter is not a space; a glow placed at
  `(column, row)` taking set 0, with 1 frame left, if fewer than 8 glow [R-letter,
  C-letter-space, C-letter-glows-full]
- The same, the page's next step a letter at `(c′, r′)` → the caret at `(8 × c′, 8 × r′ − 8)`
  [R-letter]
- The same, the page's next step not a letter → the caret at `(8, 8 × row + 8)` [C-letter-last]
- So a letter typed while 8 glow keeps colour set 0 and never glows (C-letter-glows-full).
- checked: oracle (recorded cases P2, D5, L6); constructed.

### LetterGlows
- kind: mechanic.
- summary: a new letter glows through its colour sets: set 0 in the frame it appears, then sets
  1, 2 and 3 five frames apart; it keeps set 3.
- params: the glow's hold, 5 frames.
- switch: Fixed.
- A glow with `n` over 1 frames left → `n − 1` [R-glow-hold]
- A glow with 1 frame left, its next set `s` under 3 → the letter shown in set `s`, the glow's
  next set `s + 1`, 5 frames left [R-glow-step, R-letter]
- A glow with 1 frame left, its next set 3 → the letter shown in set 3, the glow gone
  [R-glow-end]
- checked: oracle (recorded case G1); constructed.

### CaretBlinks
- kind: mechanic.
- summary: the caret runs its steady script while a page types and its blinking script once
  the page waits; it shows whenever its script's step is the caret's picture.
- params: none (the scripts and their holds are content).
- switch: Fixed.
- A page's wait signal or "caret blinks" → place the caret's blinking script at its start
  and keep its place [R-page5-end, R-page6-caret, R-page1-end, R-page3-end, R-page4-end]
- The caret's script's current step the caret's picture → the caret shown [R-caret-blink]
- The caret's script's current step showing nothing → the caret hidden [C-caret-steady]
- checked: oracle (recorded cases P3, P5, P7, W8); constructed.

### PageEnds
- kind: mechanic.
- summary: at the end of page 1 and of page 5 the game waits for a press; at the end of page 6
  the page holds, and the picture starts to fade out.
- params: none (the signals are the page's content).
- switch: Fixed.
- The signal "wait for a press" → the stage `WaitingForPress` [R-page5-end]
- The signal "wait for a press, then the fight" → the stage `PageOneWaits` [R-page1-end]
- `PageOneWaits`, no press → the stage left; the scripts run [C-page1-waits]
- The signal "finish" → the stage `FadingOut`, the fade's count `d` [R-page6-end, C-finish-adjusted-end]
- checked: oracle (recorded cases P5, P8, W8); constructed.

### PressTurnsThePage
- kind: mechanic.
- summary: while the game waits, a press clears the text, page 6 begins, Samus's eyes start to
  stare, and the music is asked to stop.
- params: none.
- switch: Fixed.
- `WaitingForPress`, a press → the stage `Text`; the text cleared; page 6's script placed, the
  click turn off; the caret at its home on its steady script; the eyes on page 6's script from
  its start; one `Silence` on the ordered music requests, `Usual` [R-page6-begins]
- While the game waits and no button is pressed, nothing of the page changes (C-wait).
- checked: oracle (recorded case P6); constructed.

## 6. The fade out and the end

### PictureDarkens
- kind: mechanic.
- summary: the picture darkens one level every `d + 1` frames; at level 1 the next step blanks
  it.
- params: the rhythm, `d` = 1 frame; a rule from 0 to 32,768 frames.
- switch: **Parameter**, the rhythm (params).
- `FadingOut`, the count `n` over 0 → the count `n − 1`, the brightness left [R-fade-count]
- `FadingOut`, the count 0, the level `l` over 1 → the count `d`, the level `l − 1`, `Shown`
  [R-fade-step, C-fade-adjusted]
- `FadingOut`, the count 0, the level 1 → the count `d`, the level 0, `Blanked` [R-fade-last]
- `FadingOut`, the count 0, the level 0 → the count `d`, the brightness left, `Blanked` or
  `Shown` [C-fade-at-zero]
- checked: oracle (recorded cases O1-O3); constructed.

### IntroEnds
- kind: mechanic.
- summary: once the picture is black and blanked, the intro is over: everything of the scene is
  cleared, the equipment lent for the played scenes is returned, and the next frame is the
  flight's.
- params: none.
- switch: Fixed.
- `FadingOut`, after the fade's step, the brightness `Blanked` at level 0 → the stage `Done`;
  the dissolve's count 0, the picture's scroll (0, 0), no baby, no page, no eyes, no caret, no glow,
  the click turn off, the fade's count 0; the equipment returned [R-fade-last]
- `FadingOut`, after the fade's step, any other brightness → the stage stays `FadingOut`
  [R-fade-step, C-fade-at-zero]
- checked: oracle (recorded case O3).

---

## 7. The opening

### IntroBegins
- kind: mechanic.
- summary: the intro's first frame clears the scene, keeps the screen dark, asks for the first
  tune and lends the equipment the played scenes use.
- params: none.
- switch: Fixed.
- `Begins` → the stage `OpeningLoads`; the dissolve's count 0, the picture's scroll (0, 0), no baby,
  no page, no eyes, no caret, no glow, the click turn off, the stage's wait 0, the brightness
  `Blanked` at level 0, the fade's count 3; `Silence` and `Set(opening_first)` asked, each
  `Usual`; the equipment lent [R-begins, C-begins-clears]
- Across cuts, `IntroOpeningSetupCompletes` gives the two offers their delivery opportunity.
- checked: oracle (recorded case S0); constructed.

### SlowFade
- kind: mechanic.
- summary: in the opening and as page 1 appears, the picture brightens or darkens one level
  every 2 frames; brightening stops at 15, darkening blanks the screen as it reaches 0.
- params: the rhythm, 2 frames.
- switch: Fixed.
- `OpeningBrightens`, `PageOneBrightens` or `OpeningDarkens`, the fade's count `c` over 1 → the
  count `c − 1`, the brightness left [R-brighten-count, R-darken-count]
- `OpeningBrightens` or `PageOneBrightens`, the count 1 or 0, the level `l` with `l + 1` under
  15 → the level `l + 1`, `Shown`, the count 2 [R-brighten-step, C-brighten-from-rest]
- The same, the count 1 or 0, `l + 1` 15 or more → the level 15, `Shown`, the count 0: the fade
  is done [R-brighten-last, R-page1-text]
- `OpeningDarkens`, the count 1 or 0, the level `l` over 1 → the level `l − 1`, `Shown`, the
  count 2 [R-darken-step, C-darken-from-blanked]
- The same, the count 1 or 0, the level 1 → the level 0, `Blanked`, the count 0: the fade is
  done [R-darken-last]
- The same, the count `c` 1 or 0, the level 0 → the count `c − 1` (0 from 1, 255 from 0), the
  brightness left: the fade is done [C-darken-at-zero]
- checked: oracle (recorded cases S3, S4, S8, S9, W4); constructed.

### OpeningUnfolds
- kind: mechanic.
- summary: the opening waits for the first tune to load, brightens, holds 60 frames, asks the
  first tune to play, holds 200 frames, asks for the second tune, waits for it to load, holds
  240 frames and darkens.
- params: the holds, 60, 200 and 240 frames; the second tune's start, 14 frames after it loads.
- switch: Fixed.
- `OpeningLoads`, no track waits → the stage `OpeningBrightens`, the fade's count 2
  [R-opening-loaded]
- `OpeningBrightens`, the fade done (`SlowFade`) → the stage `OpeningPause`, the wait 60
  [R-brighten-last]
- `OpeningPause`, `FirstTune` or `SecondTune`, the wait `w` over 1 → the wait `w − 1` [R-pause]
- `OpeningPause`, the wait 1 or 0 → the stage `FirstTune`, the wait 200; `Track(captivity)` asked,
  `Usual` [R-first-tune, C-wait-zero]
- `FirstTune`, the wait `w` 1 or 0 → the stage `SecondTuneLoads`, the wait `w − 1` (0 from 1,
  65,535 from 0); `Silence` and
  `Set(opening_second)` asked, each `Usual`, then `Track(galaxy_at_peace)`, `After(14)`
  [R-second-tune, C-first-tune-zero]
- `SecondTuneLoads`, no track waits → the stage `SecondTune`, the wait 240 [R-second-loaded]
- `SecondTune`, the wait `w` 1 or 0 → the stage `OpeningDarkens`, the wait `w − 1` (0 from 1,
  65,535 from 0), the fade's count 2
  [R-darken-begins]
- `OpeningDarkens`, the fade done → the stage `PageOneMadeReady` [R-darken-last,
  C-darken-at-zero]
- While a track waits, the opening's loading stages change nothing (R-opening-loads,
  C-second-loading).
- So the first tune's wait and the second's end in the frame the reply says none waits, and the
  first brightening comes 2 frames after.
- checked: oracle (recorded cases S1-S7, S9); constructed.

## 8. Page 1

### PageOneIsMadeReady
- kind: mechanic.
- summary: in the dark, the text is cleared, the picture stands at 8, Samus's eyes start to
  blink, the caret waits at its home, and the pages' tune is asked for.
- params: the picture's height 8; the dissolve's count 127, which the next part's dissolve
  starts from.
- switch: Fixed.
- `PageOneMadeReady` → the stage `PageOneLoads`; the text cleared; no page; the dissolve's count 127; the
  picture's height 8; the eyes on their blinking script from its start; the caret at its home on
  its steady script; `Silence` and `Set(intro_pages)` asked, each `Usual`, then
  `Track(pages_theme)`, `After(14)` [R-page1-ready]
- checked: oracle (recorded case W1).

### PageOneBegins
- kind: mechanic.
- summary: once the pages' tune has loaded, page 1 starts to type and the picture slowly
  brightens; once it is full the text goes on typing.
- params: none.
- switch: Fixed.
- `PageOneLoads`, a track waits → the stage left; the scripts run [R-page1-loads]
- `PageOneLoads`, no track waits → the stage `PageOneBrightens`, the fade's count 2; page 1's
  script placed, the click turn off [R-page1-begins, C-page1-click-off]
- `PageOneBrightens`, the fade done (`SlowFade`) → the stage `Text` [R-page1-text]
- So page 1's first step, which shows nothing, comes on the frame it is placed, and its first
  letter 1 frame later (R-page1-begins).
- checked: oracle (recorded cases W2-W4); constructed.

---

## 9. The flashback to Zebes

### BattleBegins
- kind: mechanic.
- summary: the press after page 1 begins the fight and readies the dissolve from the text.
- params: the dissolve starts at 127 frames. The caret moves to (8, 248) px.
- switch: Fixed.
- `PageOneWaits`, a new press → `IntoFight`; request `StartZebesFight`; show Samus and her
  shots over the fight sprites; move the caret offscreen without restarting its script; request
  the split blend. Restore the full scene colours, set the colours that will brighten for the
  fight to black, publish the colours, and set the dissolve's count to 127 [R-battle-start,
  C-battle-palette]
- The request selects the Zebes flashback room and demo. Samus's owners place her at (155, 115)
  px, facing left in her standing pose, with missiles selected. The flashback fight places
  Mother Brain and starts the ring spawner. The movie pad starts the scene. The demo supplies
  the buttons for room play.
- checked: oracle (recorded case F1); constructed.

### BattleDissolves
- kind: mechanic.
- summary: the flashback and text exchange their colours as the picture dissolves each way.
- params: the colour sets of each direction are content. The count and colour arithmetic are
  those of `PicturesDissolve`.
- switch: Fixed.
- `IntoFight` or `OutOfFight` → step the dissolve with that direction's colour sets
  [R-battle-hold, C-battle-step, C-battle-return-step]
- `IntoFight`, the dissolve steps from count 0 → `Fight`; clear the text, choose the plain
  fight picture and begin the fight's flashing lights [R-battle-full, C-battle-full-palette]
- `OutOfFight`, the dissolve steps from count 1 → hide Samus and her shots and emit
  `HideFightSamusAndShots`. Mother Brain disappears on this frame too [R-battle-hide]
- `OutOfFight`, the dissolve steps from count 0 → `Text`; choose the plain text picture.
  Page 2 keeps typing [R-battle-text, C-battle-text-palette]
- At count 0, publish the last colour step before choosing either plain picture.
- checked: oracle (recorded cases F2–F4, F8–F9); constructed.

### PageTwoBegins
- kind: mechanic.
- summary: after the explosions around Mother Brain, page 2 starts typing as the fight fades away.
- params: the dissolve starts at 127 frames. Page 2's script is content.
- switch: Fixed.
- `Fight`, no return cue by the end of room play → stay in `Fight`; keep the encounter
  visible and advance the scripts [R-battle-waits]
- `Fight`, the return cue received after the ordinary stage step → commit `PageTwoPending`
  and pause text tile updates on this finished cut [R-battle-signal]
- `PageTwoPending` → `OutOfFight`; place page 2 at its first step with the click turn off;
  place the caret at home on its steady script; request the split blend and resume text tile
  updates. Restore the full scene colours, set the colours that will brighten for the text to
  black, publish the colours, and set the dissolve's count to 127 [R-page2-start,
  C-page2-palette]
- The first step is a blank held for one frame. The first letter, glow and click come on the
  next frame [R-page2-letter].
- checked: oracle (recorded cases F5–F7, F11); constructed.

### PageTwoEnds
- kind: mechanic.
- summary: page 2 ends with a blinking caret and a wait for the press that starts the baby's
  discovery.
- params: none.
- switch: Fixed.
- The page 2 signal "wait for discovery" → end the page, put the caret on its blinking script
  and enter `PageTwoWaits` [R-page2-end]
- `PageTwoWaits`, no press → the stage left and the scripts run [C-page2-wait]
- The next press starts the baby's discovery (§10).
- checked: oracle (recorded case F10); constructed.

## 10. Discovery and delivery

### DiscoveryBegins
- kind: mechanic.
- summary: a press after page 2 brings up the room where Samus finds the baby.
- params: outbound count 127 frames.
- switch: Fixed.
- `PageTwoWaits`, a press → select the discovery room picture with horizontal offset = 0 px and
  the prior height. Request the split blend and `StartDiscovery`. Put the caret at (8, 248)
  px and keep its script. Restore the full colours and their steps, clear the incoming
  discovery levels to black, publish the colours, and enter `IntoDiscovery` at count 127
  [R-discovery-start, C-discovery-prepare].
- The start request selects the discovery room and the recorded controls. The room owner
  applies the left-facing pose, whole centre (376, 147) px and empty selection to the actor
  carried from page 2. Discovery uses the fight's palette sets for both dissolves. Its last
  outbound step publishes the scene colours without asking for the fight's flashing lights.
- checked: oracle (recorded cases D0–D2); constructed.

### DiscoveryReturns
- kind: mechanic.
- summary: the egg's cue begins the return to text, with page 3 typing while discovery fades.
- params: return count 127 frames. The page is content.
- switch: Fixed.
- `Discovery`, no return cue → keep the stage and advance the scripts [C-discovery-holds].
- `Discovery`, the encounter's return cue → commit `PageThreePending` and pause text
  updates on that frame [R-discovery-cue].
- `PageThreePending` → enter `OutOfDiscovery`, prepare the return dissolve at 127, request
  the split blend and resume text updates. Place page 3 with the click turn off and its
  one-frame blank first step, and put the caret at home on its steady script. Restore the
  full colours and their steps, set the incoming text levels to black and publish the colours
  [R-page3-start, C-page3-prepare].
- `OutOfDiscovery`, the return count reaches 0 this frame → request `FinishDiscovery`
  as part of the intro stage step. [Discovery](screens-discovery.md#discoveryroomturn)
  applies the finish after Samus's last room turn and before drawing [R-discovery-hide].
- checked: oracle (recorded cases D3–D6); constructed.

### DeliveryBegins
- kind: mechanic.
- summary: a press after page 3 brings up the delivery picture and the baby's animation.
- params: outbound count 127 frames, initial scroll (32, 8) px, baby position (84, 139) px.
- switch: Fixed.
- `PageThreeWaits`, a press → select the delivery picture and its scroll, request the split
  blend, move the caret to (8, 248) px with its script kept, and place the delivery baby at the
  start of its script. Restore the full colours and steps, clear the incoming scene levels to
  black, publish the colours and enter `IntoDelivery` at count 127 [R-delivery-start,
  C-delivery-prepare].
- The delivery shares the examination's colour sets and colour restoration. Its script shows
  four pictures for 10 frames each, ten times through. The fourth picture repeats the second.
  After the last repeat it signals page 4 and continues the four pictures in a loop.
- checked: oracle (recorded case L1); constructed.

### BabyCrossesThePicture
- kind: mechanic.
- summary: the delivery's horizontal offset drops by a pixel and the baby moves right a pixel,
  32 times while the picture comes up.
- params: the pan stops at horizontal offset = 0 px. The beat is the dissolve's four frames.
- switch: Fixed.
- `IntoDelivery`, the baby placed and the post-step dissolve count a multiple of 4, the
  horizontal offset `h` over 0 → horizontal offset becomes `h − 1` and the baby's x increases by 1
  [R-delivery-pan].
- At horizontal offset = 0 or between those beats, keep both positions [C-delivery-pan-stops,
  R-delivery-pan-holds].
- checked: oracle (recorded cases L2, L3); constructed.

### PageFourBegins
- kind: mechanic.
- summary: the delivery baby's signal brings the text back as page 4 types.
- params: return count 127 frames. The page is content.
- switch: Fixed.
- `Delivery`, the baby's page 4 signal → enter `PageFourPending` and pause text
  updates on that frame [R-delivery-cue].
- `PageFourPending` → enter `OutOfDelivery`, prepare the return dissolve at 127, request
  the split blend and resume text updates. Place page 4 with the click turn off and its
  one-frame blank first step, and put the caret at home on its steady script. Restore the
  full colours and their steps, set the incoming text levels to black and publish the colours
  [R-page4-start, C-page4-prepare].
- checked: oracle (recorded cases L5, L6); constructed.

### DiscoveryAndDeliveryPagesEnd
- kind: mechanic.
- summary: pages 3 and 4 end with a blinking caret and wait for a press.
- params: none.
- switch: Fixed.
- Page 3's or page 4's wait signal → enter its wait, `PageThreeWaits` or `PageFourWaits`.
  End the page and start the blinking caret, with its place kept
  [R-page3-end, R-page4-end].
- `PageThreeWaits` or `PageFourWaits`, no press → keep the stage and advance
  the scripts [C-page3-wait, C-page4-wait].
- checked: oracle (recorded cases D8, L9); constructed.

### ExaminationBegins
- kind: mechanic.
- summary: a press after page 4 starts the examination.
- params: outbound count 127 frames, scroll (0, −24) px, baby position (112, 111) px.
- switch: Fixed.
- `PageFourWaits`, a press → select the examination picture and its scroll, request
  the split blend, move the caret to (8, 248) px with its script kept, and place the
  examination baby at the start of its script. Restore the full colours and steps, clear
  the incoming scene levels to black, publish the colours and enter `ToScene` at count
  127 [R-examination-start, C-examination-prepare].
- Advance the carried eyes and glows on that frame. The stage is the same `ToScene` that
  `PicturesDissolve` and `BabyRises` already step.
- checked: oracle (recorded case L10); constructed.

## 11. Order that matters

Draw list: the caret is a row of [the sprite draw list](sprite-draw-list.md) in `SceneObjects`.

- **Within a frame:** first the stage's step (§3, §5's turns, §6–§10), then the baby (`BabyLeaves`,
  `BabyRises` or `BabyCrossesThePicture`, then its script), then the caret's script, then the
  page's script, then the eyes' script, then the glows. A page's signals take effect before its
  new letter is typed.
- So the baby's signal for page 5 takes effect on the next frame's stage step
  (`ToPageFive`); a page placed by the stage's step runs its first step in the same frame; a
  letter's glow shows set 0 in the frame the letter appears; a caret placed by a page's signal
  runs from the next frame.
- Apply the fight start request before Samus's first demo step. On the frame the return count
  reaches 0, Samus and her shots take their last step before they are hidden.
- Receive the fight's return cue after room play and before text scripts. Publish the pause
  and commit `PageTwoPending` on the cue's cut. Page 2 starts on the next finished frame.
  The dissolve back to text starts its countdown on the frame after that. A caller that
  already has the current frame's cue can supply it to a single call with the same ordering.

- The discovery start can appear at an interrupted cut. The room, encounter, split layout
  and offscreen caret already show the setup, with the intro's script holds still carried
  from page 2. Continue that same work frame through one room turn and one script turn
  when it finishes. Keep the request's effects across the interrupt. The completed turn
  advances the scripts from those holds and leaves the dissolve count at 127. It emits
  no second start request [R-discovery-pending, R-discovery-resumes].
- In discovery, the recorded controls read her whole x before motion and the dissolve count
  after the stage step. The encounter reads Samus after room play. Take its return cue
  before the text scripts. On the last visible return frame, let Samus step before delivering
  the finish request, then remove the actors and hide Samus before drawing.
- A discovery or delivery return cue pauses text updates on the cue's frame. The page and
  blend preparation run on the next finished frame. That frame leaves the new count at 127
  and shows the first blank page step. The countdown, letters and glows start on the
  following finished frame.

## 12. Out of scope, and who supplies it

- **The line split (E3):** the colour blend's bands while a dissolve runs.
- **Audio (U1):** playing the clicks; stopping the music, loading and playing the tunes asked
  for; whether a track waits, its reply.
- **The pictures (content, drawn by the platform):** the letters, the eyes, the baby, the caret.
- **Lag (T1):** the frames that load a picture.
- **The flight (screens-flight):** from the frame after `Done`.
- **Her equipment and the buttons:** applying what `IntroBegins` lends and `IntroEnds` returns.
- **Samus and room play.** Movement and appearance own her placement, facing, animation,
  motion, knockback and drawing intent. The equipment and weapons owners select and spend
  missiles, step projectiles and accept consumed-projectile events from the fight. The demo
  provides held and new buttons. World blocks provides the flashback room collision geometry.
- **The flashback fight.** The encounter owns Mother Brain, the rings, their contact with Samus,
  the explosions, their shake offset and the flashing lights. It sends the ready-to-return
  event and hides Mother Brain on the same hide event as Samus and her shots. The intro
  emits the event when the post-step return count reaches 0. Production delivers it after
  room play and before drawing. A
  scoped intro check may supply the return event. Integrated replay needs the encounter to
  produce it.
- **The discovery encounter.** It owns the egg, the hatchling, the shell fragments and drops,
  their motion and sound requests, and the sprite precedence between Samus and the discovery
  actors. The egg begins hatching when Samus's center passes left of x = 169 px. The egg
  actor supplies the return cue when the open shell's hold ends. The demo producer supplies Samus's held and new buttons. It uses her room position before
  her turn to choose the controls and the intro's count after the dissolve step to release
  them. Scoped intro replay may supply the encounter's cue. Integrated replay gets it
  from the actors and uses the demo and Samus owners to reach the hatch.
- **The picture.** E1 renders the sprites in their front-to-back order. E2 draws the room and
  text tiles and consumes text update and clear events. E3 owns the split's line program and
  E4 the layers and scroll mirrors.

## 13. Open questions

1. The brightness fade here and in the flight is one rule written twice; a later coherence
   round may make it one shared entry.
2. The Japanese pages are other content and a different end of page 5 (an arrow and a wait);
   this piece is English only.

## 14. Intro work across cuts

**Scope.** This section covers the
first Intro work from Options, the installation and first turn of the fight and Discovery
rooms, an interrupted turn before and after room work, and the publication of their prepared
picture. It preserves the [Intro's order](#11-order-that-matters). The choices
replace `IntroTiming`, `Pending`, the room start selection, the work draw count and the sound
ordering in game's `crates/game/src/production/played/front_end/intro.rs`, and the fight participation and
parity choices in `crates/game/src/production/played/front_end/intro_actor.rs`.

**Reads and writes.** The Intro takes `scenes::intro::HandOn`, the selected settings and
durable profile. It uses `player::intro_entry` for the waiting actor and the Intro's
`AdvancePress` and `sound::MusicReply` for new work. It receives
`scenes::intro::EncounterReplies` and issues the Intro's existing start, equipment, picture
and sound outputs. `shared_random` owns the random sequence. The scene's new-work result asks
for one draw from it. The receiving `scenes::intro` module owns the typed
`scenes::intro::CutPermissions` payload. Its independently offered permissions are to begin
new work, end scene-only work, advance the room actors, and publish the prepared frame.
The new `scenes::intro::CutPermissions::scene_work_end` uses the same typed opportunity as the
other permissions. Flow checks the active
recipient and first-work eligibility under [IntroCutAdmission](modes.md#introcutadmission)
before admitting that payload. The current completion
input stays separate. Timing vectors name `new_work`, `room_advance` and `publication` in
`offer`. They give `scene_work_end` separately. Each permission is `Offered` or `Withheld`.
The sampled pad is `Any` or `None` and parity is `Even` or `Odd`. The Intro decides the effects
of admitted work from its state and input.
Rendering, room loading, audio queues, playback, health and projectile mechanics retain the
responsibilities named in the Intro and encounter specs.

`scenes::intro::IntroCutEvent::WorkCompleted` (add) is emitted once when the frame's
scene effects and any room work have completed and its picture is ready. A successful room
turn reports completion after those effects. Scene-only work, including opening setup,
reports completion on its admitted end. A prepared scene-only frame can wait for this end.
Flow uses the report to admit the enclosing pass's effect step. Room refusal or unfinished
preparation leaves the event pending. Publication uses the completed frame and issues no
additional work completion [C-no-waiting-room, C-opening-setup-split, R-advanced-held].

`scenes::intro::Publication` (add) reports the picture status of completed work to
Flow. The cut-entry status comes from the scene's existing prepared-frame state.
A cut may return pending publication or publish the picture through the existing
`IntroCutEvent::Published`. The published frame carries the scene result for the
hand-on. Use the restored scene state for a picture waiting past its requested
frame end under [OpeningMusicPass](modes.md#openingmusicpass).

**Quantities.** A work frame is the unit of new work and consumes at most one random draw.
One work frame can span multiple refreshes, and one prepared frame can publish at most once
(`IntroWorkBegins`, `IntroPicturePublishes`). The pending frame carries the sampled pad and
music reply, the scene and room effects already applied, pending opening setup with its ordered
`sound::MusicRequest` offers, what room work still awaits, and the prepared result if it awaits
publication. These are checkpoint state (`IntroOpeningSetupCompletes`, `IntroRoomAdvances`,
`IntroPicturePublishes`). Fight participation reads pre-turn visibility; the prepared picture
uses the final visibility. The encounter receives the opposite parity from the pre-completion
frame count (`VisibleFightTurn`). The existing Intro stage and scene owners keep their units.

### IntroWorkBegins

- summary: The Intro can lend equipment or install a room while the current picture still holds.
- kind: timing and mechanic
- switch: none
- New Intro recipient → derive the dark waiting scene and waiting actor from the hand-on,
  retaining the supplied pad bindings and durable profile. The language support is the Intro's
  existing language arm [C-entry].
- At rest, new work admitted → sample the work frame's input and music reply and request one
  random draw. Apply the opening loan or install a room if the stage asks for it. A fresh press
  at the page 1 wait can start the fight; the existing Discovery request can install Discovery.
  A start is delivered once, even if room work waits [C-uninterrupted, R-opening-loan,
  R-fight-install, R-discovery-install].
- Resuming a pending frame → retain the sampled press and music reply for its effects. The
  captured press clears page 5 and opens page 6. A captured waiting reply keeps the opening
  dark until a later new work frame sees the tune ready [C-held-press-clears-text,
  C-held-music-delays-brightening].
- Work already pending, or no new work admitted → leave the sampled input and work count alone,
  and make no new start or random request [C-hold, C-no-waiting-room].
- checked: oracle (named cuts in the decode note) and constructed.

### IntroOpeningSetupCompletes

- summary: The Intro lends equipment in darkness and requests music when setup finishes.
- kind: timing and output
- switch: none
- New `Begins` work → lend the equipment at `IntroWorkBegins` and prepare the two
  `IntroBegins` offers. While the setup-completion opportunity waits, carry the offers with
  the pending frame and keep the previous picture, even on a cut admitting publication
  [R-opening-loan, C-opening-setup-split].
- Pending opening setup with completion admitted → finish that work and emit the two
  `scenes::intro::IntroCutEvent::Music` events in `IntroBegins` order. Report the reached
  work end as `scenes::intro::IntroCutEvent::WorkCompleted`. The picture can publish
  on this cut or wait for its own opportunity [R-opening-publishes, C-opening-setup-split,
  C-opening-setup-whole].
- The setup already completed, or there is no opening setup pending → the setup opportunity
  reports no completion or opening offer. A checkpoint preserves the pending setup and the
  effects already delivered. The whole-frame result reports both offers on its first frame
  [C-opening-setup-split, C-opening-setup-whole, R-begins].
- checked: oracle (R-opening-loan, R-opening-publishes); constructed (C-opening-setup-split,
  C-opening-setup-whole).

### IntroRoomAdvances

- summary: A room can be installed before its first turn, and a turn can finish before it is shown.
- kind: timing and mechanic
- switch: none
- The pending frame needs a room, its installation has been accepted, and room advance is
  admitted → advance the room exactly once and receive the encounter reply. Use the stage's
  current request and the pending work's sampled input. Room work follows the scene selected
  by §§9 to 11. A start from the page wait installs the corresponding room before its first turn.
  The outbound, encounter and pending-return work uses that room, through the final return
  turn. Later ordinary actor participation ends at the hide or finish. Any remaining encounter
  work follows its own rules. A retained room alone does not require a turn. The sampled Intro
  press remains the work frame's press, and the demo supplies the room's controls.
  Report `WorkCompleted` and keep the resulting prepared frame if publication must wait
  [R-fight-first-turn,
  R-discovery-first-turn, R-advanced-held,
  R-text-resume, R-return-resume].
- The pending frame needs room work but room advance waits → retain the pending frame and any
  admitted installation or preparation [R-text-held, R-return-held].
- A needed room is absent → refuse the advance before consuming it. A frame without room work
  can prepare its picture from its scene work alone [C-missing-room, C-no-waiting-room].
- checked: oracle (named cuts in the decode note) and constructed.

### IntroPicturePublishes

- summary: The previous displayed picture holds until the prepared frame can be shown.
- kind: timing and output
- switch: none
- Work is completed, the frame is prepared and publication is admitted → publish once and clear
  its pending
  publication. Completing an interrupted publication issues no second random draw, room turn
  or already delivered effect [R-opening-publishes, R-display-resumes, C-uninterrupted,
  C-opening-setup-split].
- Work is still pending or publication waits → keep the previous published picture and
  retain the pending work. An admission without a ready frame leaves the picture unchanged
  [R-advanced-held, C-publish-too-soon].
- Restoring after installation or after room work → preserve the effects already delivered
  and publish the same result once from the restored continuation. Compare the shown
  picture against both the held prior picture and the prepared content [C-restore-installed,
  C-restore-prepared].
- When a completed picture waits past its requested frame end → keep it for the
  next admitted publication. Publication consumes only that prepared result. If
  it shows the final dark Intro frame, report the Flight hand-on then [C-final-picture-held].
- checked: oracle (named cuts in the decode note) and constructed.

### VisibleFightTurn

- summary: Samus and her shots take their last turn before they vanish from the fight.
- kind: timing and output
- switch: none
- Fight room work admitted while the fight is visible → allow Samus's room turn, health tick
  and shots. The encounter receives the opposite parity from the pre-completion counter.
  Apply the encounter's hide after ordinary work and suppress Samus's and her shots' picture
  on that same frame. Other encounter art keeps its own visibility [R-last-visible-turn, C-hide].
- Fight room work admitted while Samus is already hidden → withhold her room work, health tick
  and shots. The encounter's own remaining work stays under its existing rules [C-already-hidden].
- checked: oracle (named cuts and visibility limits in the decode note) and constructed.

### Order that matters across cuts

A room installation comes before its first room turn. The stage's music offers, room and
encounter sound offers, and text clicks retain that order when those owners make offers.
`BattleBegins` makes no stage music offer. The
ordinary turn and encounter reply precede a final hide. The Intro's existing script order
applies before preparation is complete. Opening setup completion follows new work and precedes
publication when they share a cut. When the needed opportunities occur on one cut, the
whole-frame effects retain their order [C-uninterrupted, C-opening-setup-whole]. An interruption
can leave installed
actors or prepared changes observable while previously published video holds. Keep published
picture, stage work and prepared effects separately observable at their existing seams.
