# The screen's light and the one rule that fades it

Mechanisms: types::bounded, types::light

How bright the picture is at a frame end, whether it shows at all, and the one rule by which
every screen fades it toward full or toward black. Ten screens fade the light; each runs this
rule with its own row of the fade table below. This spec has no vector file of its own: each arm
cites the screens' vectors that pin it, as `[<screen's vector file> <vector id>]`, from
[`scenarios/vectors/`](../../scenarios/vectors/).

## Header

**Scope.** One frame of a fade: from the screen's light and the fade's count as the frame
begins, and the fade's row, to the light and count at its end and whether the fade is done.
There is no old production owner to replace. The rule replaces each screen's own copy of it,
in its clean crate; step 1 moves [power-on](screens-boot.md) and [the title](screens-title.md)
onto it, and the others follow.

**Reads.** From the screen that runs the fade, on each frame it runs one: the light, the count
and the fade's row (its values from that screen's rules).

**Reports.** To that screen: the light at the frame end, the count after the frame, and whether
the fade is done.

**Leaves to others.** Each screen decides which frames run a fade (a finished frame, a room
pass), which row runs in each of its stages, the light a fade starts from where the screen gives
one, and what follows when the fade is done. Each screen's spec states those in its own entries,
which cite their row here. Fades of colours rather than of the screen's light (doors, passages,
the intro's dissolves, the flight's flash, haze) are their owners'.

**Notation.** A frame end is the moment a video frame ends. A level runs from 0 (black) to 15
(full). The screen is blank (nothing shows, but it keeps its level) or lit at its level. A
fade's count is in frames. A fade brightens toward full or darkens toward black; its end light
is lit at full brightening and blank at black darkening, and its end level 15 or 0.

## Memory

| Quantity | Units and domain type | Read by |
| --- | --- | --- |
| screen | `ScreenLight`: `Blank(Level)` or `Lit(Level)`; `Level` 0 to 15 | `LightFades`, each screen's entries, output |
| fade's count | `FadeCount`, frames, 0 to 32,768 | `LightFades` |
| done | `Progress`: `Going` or `Done`, for the frame | the screen running the fade |

The screen and the count are State of the screen that holds them: a caller can set any value
the types allow, read it back, carry it forward and restore it, and the rule takes every such
value. A screen whose fades step on every frame holds no count; it runs the rule with a count of
0 and leaves the count that comes back. Whether the fade is done is output only.

The level, levels per step and fade count use the
[shared checked ranges](../cleanroom/MECHANISMS.md#checked-ranges).

## The fade table

A fade is a row, `FadeRow`, of five values:

- **way**, `Way`: `Brighten` or `Darken`;
- **step**, `Levels`: the levels one step moves, 1 to 15;
- **pace**, `Pace`: a **restart**, a `FadeCount` 0 to 32,768, the count each step and the fade
  itself start from; and **due**, `Due`, the count at which a step falls due: `AtZero` (a frame
  that finds the count at 0) or `AtOne` (a frame that finds it at 1 or 0). Every frame steps
  under a restart of 0 due `AtZero` ("every frame" below);
- **from blank**, `FromBlank`: the level a step reads from a blank screen, `AsBlack` (0,
  whatever level it keeps) or `AtItsLevel` (the level it keeps);
- **at end**, `AtEnd`: `Settles` (the end light shows, the fade is done, the count goes to 0),
  `SettlesKeepingCount` (the same, the count keeping the restart its last step set),
  `AwaitsEndLight` (the fade is done only on a frame whose light is the end light) or
  `CountLeftAtBlack` (a step that finds the level already at the end leaves the light, is done
  and leaves the count one less).

These are the rows. Each screen's entries cite their row by its name; `k`, `p` and `r` are that
screen's rules.

| Row | Read by | way | step | pace (restart, due) | from blank | at end |
| --- | --- | --- | --- | --- | --- | --- |
| `logo_brightens` | power-on `LogoBrightens` | `Brighten` | fade step `k` | every frame | `AtItsLevel` | `Settles` |
| `logo_dims` | power-on `LogoHeld`, `LogoDims` | `Darken` | fade step `k` | every frame | `AtItsLevel` | `Settles` |
| `skip_dims` | title `SkipDims` | `Darken` | fast step `k` | every frame | `AtItsLevel` | `Settles` |
| `title_brightens` | title `TitleBrightens` | `Brighten` | fast step `k` | every frame | `AsBlack` | `Settles` |
| `title_leaves` | title `TitleWaits`, `TitleLeaves` | `Darken` | 1 | (leaving pace `p`, `AtOne`) | `AtItsLevel` | `Settles` |
| `menu_brightens` | file select `MenuLoads`, `MenuBrightens` | `Brighten` | 1 | (menu pace `p` − 1, `AtZero`) | `AtItsLevel` | `SettlesKeepingCount` |
| `menu_dims` | file select `MenuDims` | `Darken` | 1 | (menu pace `p` − 1, `AtZero`) | `AtItsLevel` | `SettlesKeepingCount` |
| `BRIGHTENS` | options `OptionsBrighten`, `Dissolve` | `Brighten` | 1 | every frame | `AsBlack` | `Settles` |
| `DARKENS` | options `Dissolve`, `OptionsLeave` | `Darken` | 1 | every frame | `AsBlack` | `Settles` |
| `picture_brightens` | arrival `TheStatusBarGoesUp`, `PictureBrightens` | `Brighten` | 1 | (rhythm `r`, `AtZero`) | `AtItsLevel` | `AwaitsEndLight` |
| `SLOW_BRIGHTENS` | intro `OpeningUnfolds`, `PageOneBegins`, `SlowFade` | `Brighten` | 1 | (2, `AtOne`) | `AtItsLevel` | `Settles` |
| `SLOW_DARKENS` | intro `OpeningUnfolds`, `SlowFade` | `Darken` | 1 | (2, `AtOne`) | `AtItsLevel` | `CountLeftAtBlack` |
| `picture_darkens` (intro) | intro `PageEnds`, `PictureDarkens` | `Darken` | 1 | (rhythm `r`, `AtZero`) | `AtItsLevel` | `AwaitsEndLight` |
| `picture_darkens` (flight) | flight `LabelIsTyped`, `PictureDarkens` | `Darken` | 1 | (rhythm `r`, `AtZero`) | `AtItsLevel` | `AwaitsEndLight` |
| `GUNSHIP_APPEARS` | zebes `GunshipAppears` | `Brighten` | 1 | (1, `AtZero`) | `AsBlack` | `Settles` |
| `STATION_BRIGHTENS` | explosion `StationPictureArrives`, `StationBrightens` | `Brighten` | 1 | (1, `AtZero`) | `AsBlack` | `Settles` |
| `SCENE_BLACKS_OUT` | explosion `SpaceHolds`, `SceneBlacksOut` | `Darken` | 1 | (1, `AtZero`) | `AsBlack` | `Settles` |
| `PLATFORM_DIMS` | blackout `PlatformWait` | `Darken` | 1 | every frame | `AsBlack` | `Settles` |

Three pairs are one row under two names: the flight's and the intro's `picture_darkens`, zebes'
`GUNSHIP_APPEARS` and the explosion's `STATION_BRIGHTENS`, and the options' `DARKENS` and the
blackout's `PLATFORM_DIMS`.

## Rules

### LightFades

- kind: mechanic
- summary: one frame of a fade counts down, or moves the light one step toward full or black;
  at the end light, or as its row says, the fade is done.
- params: the row: way, step `k` (levels, 1 to 15), restart `n` (frames, 0 to 32,768), due,
  from blank and at end, each row's values as the fade table gives them
- switch: parameter
- A fade begins → its count at its row's restart `n`, the light the screen's [screens-title
  R-press, screens-file-select R-load-unblanks, screens-arrival R-bar-up, screens-intro
  R-darken-begins, screens-intro R-page1-begins, screens-zebes C-setup, screens-explosion
  R-setup, screens-explosion R-fade-start, screens-title A-leave-pace-3-press,
  screens-file-select A-pace-3-unblanks, screens-arrival C-bar-up-colours, screens-intro
  C-finish-adjusted-end, screens-flight C-label-end-adjusted].
- A frame with the count `c` above the due count (0 under `AtZero`, 1 under `AtOne`) → the
  count `c - 1`, the light unchanged, the fade going [screens-file-select R-brighten-waits,
  screens-title R-leave-waits, screens-intro R-brighten-count, screens-intro R-darken-count,
  screens-arrival R-first-frame, screens-arrival C-count-adjusted, screens-flight R-fade-count,
  screens-zebes R-fade-waits, screens-explosion R-reveal-wait, screens-explosion R-fade-wait].
- The same, under `AwaitsEndLight` with the screen at the end light → the light unchanged, the
  count 0, the fade done.
- A frame with the count at or below the due count → a step: the count back to `n`, and the
  level read is the screen's, except that a blank screen reads 0 under `AsBlack` [screens-title
  R-first-light, screens-options R-dissolve-in, screens-zebes R-first-light, screens-intro
  C-darken-from-blanked, screens-arrival C-full-blanked].
- A step reading level `l` short of the end level, `l + k` (brightening) or `l - k` (darkening)
  strictly between 0 and 15 → `Lit` at that level, the count `n`, the fade going
  [screens-boot R-brightening, screens-boot R-dimming, screens-boot A-step-3-brightening,
  screens-boot A-step-2-dims, screens-title R-skip-dims, screens-title A-fast-step-3-dims,
  screens-title R-brightening, screens-title A-fast-step-3-brightens, screens-title
  R-leave-dims, screens-title A-leave-pace-3-dims, screens-title A-leave-pace-1,
  screens-file-select R-brighten-step, screens-file-select A-pace-3-waits, screens-options
  R-dissolve-out, screens-options R-leaving, screens-arrival R-first-step, screens-arrival
  C-step-adjusted, screens-arrival C-step-from-shown, screens-intro R-brighten-step,
  screens-intro R-darken-step, screens-intro C-brighten-from-rest, screens-intro C-fade-adjusted,
  screens-flight R-fade-step, screens-flight C-fade-adjusted, screens-zebes R-mosaic-step,
  screens-explosion R-first-light, screens-explosion R-fade-step, screens-blackout B-dim].
- A step reading level `l` short of the end level, `l + k` at least 15 (brightening) or `l - k`
  at most 0 (darkening) → the end light, the fade done, the count 0 [screens-boot C-full,
  screens-boot A-step-4-caps, screens-boot A-step-15-at-once, screens-boot R-dark, screens-boot
  A-step-4-dims-to-dark, screens-boot A-step-15-dims-at-once, screens-title R-skip-dark,
  screens-title C-skip-dark-exact, screens-title A-fast-step-15-dark-at-once, screens-title
  R-full, screens-title C-full-capped, screens-title R-leave-dark, screens-options
  R-brighten-full, screens-options R-dissolve-dark, screens-options R-intro-begins,
  screens-arrival R-last-step, screens-intro R-brighten-last, screens-intro R-darken-last,
  screens-intro R-fade-last, screens-flight R-fade-last, screens-zebes R-full-light,
  screens-explosion R-full-light, screens-explosion R-handoff, screens-blackout B-blank,
  screens-blackout R-blank-239]; under `SettlesKeepingCount` the count stays `n`
  [screens-file-select R-brighten-full, screens-file-select C-two-full-then-press].
- A step reading the end level itself, under `Settles` or `SettlesKeepingCount` → as the arm
  above: the end light, the fade done [screens-zebes R-lit-waits].
- The same, under `AwaitsEndLight` → the light unchanged; the fade done with the count 0 when
  the light is the end light [screens-arrival C-full-shown], otherwise going with the count `n`
  [screens-arrival C-full-blanked, screens-intro C-fade-at-zero, screens-flight C-fade-at-zero].
- The same, under `CountLeftAtBlack` → the light unchanged, the fade done, the count one less
  than the frame found it, a count of 0 becoming 255 [screens-intro C-darken-at-zero].
- checked: oracle (screens-boot R-brightening, R-dark; screens-title R-leave-dims;
  screens-file-select R-brighten-full; screens-intro R-darken-step; screens-arrival R-first-step;
  screens-flight R-fade-last; screens-zebes R-first-light; screens-explosion R-handoff;
  screens-blackout R-blank-239); original only for the count left at black (screens-intro
  C-darken-at-zero, at a count of 1; a count of 0 there has no vector), a frame that counts down
  with the screen at the end light under `AwaitsEndLight`, and a count of 0 under `AtOne`. Three
  states lie beyond the game's reach on these screens, so no vector pins them, and they follow this
  rule, not the original's: a blank screen at a level above 0, which a step under `AsBlack` reads
  as black; a count above 128 under `AtOne`, which counts down one a frame; and a darkening step
  that reads level 0 under `Settles`, which shows `Blank(0)`.

## Order that matters

The frame end shows the light the frame's fade left. When two frames of work finish by one frame
end, the rule runs once for each, the second starting from the first's light and count, its row
the one the screen's stage names after the first [screens-file-select C-two-brighten,
screens-file-select C-two-dark-second, screens-options C-two-dissolve-through-dark,
screens-options C-two-leave-to-dark].

## Source references

- [clean/types/src/light.rs](../../crates/clean/types/src/light.rs)
  - `LightFades` (`BELOW_ZERO`, `FadeCount::LEFT_BELOW_ZERO`, `FadeRow`, module, `fade`)
- [clean/types/src/light/tests.rs](../../crates/clean/types/src/light/tests.rs)
  - `LightFades`
