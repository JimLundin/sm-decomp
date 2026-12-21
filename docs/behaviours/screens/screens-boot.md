# Power-on: the logo and the sound driver's load

Mechanisms: types::program, render::light

Mechanism spec: [screen timelines](screens-timeline.md).

What the player sees from switching the console on until the title begins: a black screen, the
Nintendo logo brightening, held and dimming, then black while the sound driver loads and the
game settles. Vectors: [screens-boot.toml](../../../scenarios/vectors/screens-boot.toml).

**Evidence limit.** The logo hold is compared from the frame after the logo
reaches full brightness. The exact timing of the count reset during settling is unproved.

## Header

**Owner.** `scenes::boot` supplies the [screen timeline](screens-timeline.md).
Its screen uses [LightFades](screen-light.md#lightfades).

**Scope.** The power-on sequence, one frame end at a time, from the console's power-on until
the first frame of the title finishes. It covers timeline position, the screen's light,
the count of finished frames and the restart of that count as the game settles.

**Reads.** `scenes::boot::PowerOnFrame` gives `scenes::cut::CutEnd` for finishing work and
`scenes::boot::DriverUpload` for the upload. The platform supplies both timing observations
until timing is modelled. The upload ends once while sound loads.

**Reports.** The screen at each frame end (blank or lit, and its level), the count of finished
frames and the existing `scenes::boot::Outcome::TitleBegins` on release.
The bridge gives [`flow::modes::ModeEnd::BootSettled`](../game/modes.md#titleafterboot) to Flow.

**Leaves to others.** The logo's picture (its sprites, its colours and its tiles, imported
content) and the sprite list that places it; the other display settings (which layers show,
where the sprite pictures are kept); the sound driver's load itself and every reply of
the audio side, the save memory's check and its files as the game settles, and the
[shared random sequence](../game/shared-random.md). Flow hands on to the title, which takes the
first frame that finishes after the game settles.
The controller is read through the sequence, but nothing here acts on it.

**Notation.** A frame end is the moment a video frame ends; a frame's work either finished
by then or did not. Levels and the screen are the [screen-light spec](screen-light.md)'s: a
level runs from 0 (dark) to 15 (full), and the screen is blank (nothing shows, but it keeps its
level) or lit at its level. The logo's fades are rows of that spec's fade table, run by its
`LightFades`. The hold counts frames that finish.

## Memory

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| timeline position | `types::program::Cursor` valid for the admitted boot rows and rules | all boot rows, output |
| screen | `render::light::ScreenLight`, `Blank(Level)` or `Lit(Level)`, levels 0 through 15 | LogoBrightens, LogoHeld, LogoDims, output |
| finished frames | `scenes::boot::FinishedFrames`, whole frames 0 through 65,535, wrapping to 0 at the upper limit | FramesCounted, the opening frame owner at release |
| configured logo hold | `scenes::boot::LogoHoldFrames`, whole finished opportunities 0 through 65,535 | LogoBrightens, LogoHeld |
| frames of the hold left | whole finished opportunities 0 through the configured hold, derived from the position while the logo holds | LogoHeld, output |

A boot checkpoint carries the position, light and finished count. It can restore each
valid place in the admitted program, including the first-light row, an active fade, a
hold with its remaining time, sound loading and settling. Light is any admitted
`ScreenLight` at each of those positions. At power-on the first-light row awaits work,
the screen is `Blank(15)` and the count is 0. Active boot fades step each finished
opportunity and carry the light themselves. A restored active brightening at
`Blank(15)` reaches full using that level. The first-light row supplies its own
starting light.

The running positive hold uses `types::program::Frames` from 1 through 65,535.
The fade's stop accounts for publication of the full-light cut. A zero hold walks
through on the first following eligible opportunity, and a full positive hold
uses its own duration.

## The boot timeline

| Place | Eligible opportunity | Row and effects | Completion and following work |
| --- | --- | --- | --- |
| Before the first lit frame | Finished or unfinished work | Unfinished work publishes `Blank(15)` and waits. Finished work starts from `Blank(0)`. | The first finished opportunity enters brightening on that opportunity. |
| Brightening | Finished work | Fade row `logo_brightens`. | Publish `Lit(15)` and the whole hold. Hold work starts on a later eligible opportunity. |
| Holding the logo | Finished work | Hold the logo at full for `hold` finished frames. | The last hold publishes zero. When entered with zero left, start dimming on this opportunity. |
| Dimming | Finished work | Fade row `logo_dims`. | Publish `Blank(0)`. Upload work begins at the following cut. |
| Sound loading | Finished or unfinished work | Present `Blank(15)` and await the driver upload's completion. | On upload completion clear the finished-frame count and enter settling. Release still waits. |
| Settling | Finished work | Keep the inherited light. | Report boot settled. Flow gives this same finished opportunity to the title. |

## Rules

### QuietUntilTheLogo

- kind: mechanic
- summary: until the logo's first frame finishes, the screen stays blank.
- params: none
- switch: fixed
- Before the first lit frame, a frame whose work did not finish → keep the position and `Blank(15)`
  [R-before-logo, C-unfinished-before-logo, C-restored-unfinished-before-logo].
- checked: oracle (R-before-logo).

### LogoBrightens

- kind: mechanic
- summary: the logo brightens by the fade step on each finished frame, from dark to full.
- params: fade step `k`, levels per finished frame, 1 to 15 (`fade_step`, reference 1)
- switch: parameter
- Each finished frame from the first lit frame to full uses screen-light's `LightFades`
  with the row `logo_brightens`. The first uses `Blank(0)`. Later frames use the carried
  light [R-first-light, C-restored-brightening-at-blank-full].
- Before the first lit frame, a finished frame, `k` below 15 → `Lit(k)`, brightening [R-first-light,
  A-step-3-brightening].
- Brightening at level `l`, a finished frame, `l + k` below 15 → `Lit(l + k)` [R-brightening].
- Brightening at level `l` with `l + k` at least 15, or the first lit frame with `k` of 15, a
  finished frame → publish `Lit(15)` and the whole hold. Its first decrement waits for a later
  finished opportunity
  [C-full, A-step-4-caps, A-hold-0, A-hold-5, A-step-15-at-once, A-hold-max].
- Brightening, a frame whose work did not finish → no change [C-unfinished-brightening].
- checked: oracle (R-first-light, R-brightening); original only for reaching full (C-full,
  whose hold is the model's: the game sets its timer after that frame) and other steps.

### LogoHeld

- kind: mechanic
- summary: at full brightness the logo stays for the hold's frames, then starts to dim.
- params: hold `h`, finished frames, 0 to 65,535 (`hold`, reference 120)
- switch: parameter
- The logo hold with `n` above 0 left, a finished frame → `n - 1` left, `Lit(15)` [R-hold-first,
  R-hold-last, A-hold-max].
- The logo hold with 0 left, a finished frame → dims as `LogoDims` from level 15 [R-dimming-starts,
  A-step-2-dims, A-step-15-dims-at-once, A-hold-0].
- The logo hold, a frame whose work did not finish → no change [C-unfinished-held].
- checked: oracle (R-hold-first, R-hold-last, R-dimming-starts); constructed for zero and
  maximum hold.

### LogoDims

- kind: mechanic
- summary: the logo dims by the fade step on each finished frame; at dark the screen blanks.
- params: the fade step `k` of `LogoBrightens`
- switch: parameter
- Each finished frame of dimming uses screen-light's `LightFades` with its
  row `logo_dims`. The first eligible opportunity that enters the hold at zero uses
  `Lit(15)`; later dimming uses the carried light [R-dimming-starts, R-dimming].
- Dimming at level `l` (or the logo hold at its end, level 15), a finished frame, `l - k` above 0 →
  `Lit(l - k)`, dimming [R-dimming-starts, R-dimming, A-step-2-dims, A-hold-0].
- Dimming at level `l` (or the logo hold at its end), a finished frame, `l - k` at most 0 → the fade
  done at `Blank(0)` and the position ready for sound loading on the following cut
  [R-dark, A-step-4-dims-to-dark, A-step-15-dims-at-once].
- Dimming, a frame whose work did not finish → no change [C-unfinished-dimming].
- checked: oracle (R-dimming-starts, R-dimming, R-dark); original only for other steps.

### SoundLoads

- kind: mechanic
- summary: black at full level while the sound driver loads; once its upload ends the game settles.
- params: none
- switch: fixed
- Sound loading, a frame end, the upload not ended in it → `Blank(15)` [R-loading-blank,
  R-loading, C-finished-while-loading].
- Sound loading, a frame end, the upload ended in it → `Blank(15)`, settling, the count of
  finished frames back to 0 [C-upload-ended, C-ended-unfinished, C-ended-finished].
- checked: oracle (R-loading-blank, R-loading; the restart through the count, compared once the
  game has settled); original only for C-upload-ended, whose count of 0 the record shows three
  frame ends later, and a finished end.

### Settling

- kind: mechanic
- summary: black while the game settles; the next finished frame is the title's.
- params: none
- switch: fixed
- Settling, a frame whose work did not finish → no change [R-settling, R-settling-later].
- Settling, a finished frame → return `scenes::boot::Outcome::TitleBegins`. The opening
  frame owner receives boot's carried count once and the title receives its light. The
  [title](screens-title.md#titlebegins) takes that same opportunity [C-settled, R-boot-title].
- checked: oracle (R-settling, R-settling-later, R-boot-title) and constructed.

### FramesCounted

- kind: mechanic
- summary: every finished frame adds one to the count; a frame that did not finish adds none.
- params: none
- switch: fixed
- A finished frame, while boot still owns ordinary work → finished frames `+ 1`, wrapping from
  65,535 to 0 [R-first-light, R-brightening, C-count-wraps, C-count-wrap-before-upload].
- A frame whose work did not finish → the count unchanged [R-loading-blank, R-loading,
  C-unfinished-before-logo, C-unfinished-brightening].
- checked: oracle (R-first-light, R-brightening, R-loading) and constructed for the wrap.

## Order that matters

The boot counts a finished opportunity before applying that opportunity's row. The
upload's completion clears the count after that update [C-ended-finished,
C-count-wrap-before-upload, C-count-wrap-at-upload]. The cut that completes the dimming
fade shows `Blank(0)`; the following sound-loading cut shows `Blank(15)` even while
unfinished [R-dark, R-loading-blank]. Upload may complete while the ordinary work is
unfinished. It can enter settling on that cut, then only a later ordinary finished
opportunity can release the title [C-ended-unfinished, R-boot-title]. When release is
admitted, only the title's frame owner counts the ordinary work on that opportunity.

## Source references

- [src/boot/frame.rs](../../../crates/clean/scenes/src/boot/frame.rs)
  - `Settling` (`Outcome::TitleBegins`)
- [src/boot/power_on.rs](../../../crates/clean/scenes/src/boot/power_on.rs)
  - `FramesCounted` (`frames_counted`, `step`)
  - `QuietUntilTheLogo` (`quiet_until_the_logo`)
  - `SoundLoads` and `Settling` (`rows`, `step`)
- [src/boot/rules.rs](../../../crates/clean/scenes/src/boot/rules.rs)
  - `LogoBrightens` (`Rules::logo_brightens`)
  - `LogoDims` (`Rules::logo_dims`)
  - `LogoHeld` (`Rules::logo_hold`, `Rules::logo_hold_left`)
