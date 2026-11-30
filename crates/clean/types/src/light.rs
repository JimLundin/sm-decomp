//! The screen's light, and the one rule every screen fades it by.
//!
//! Spec: `LightFades`. A fade is a row of five values (`FadeRow`); each frame a screen runs a
//! fade, it calls `fade` once with the light and the count as the frame begins, and the rule
//! gives the light and the count at the frame end and whether the fade is done. Which frames
//! run a fade, which row runs in which stage, the light a fade starts from and what follows when
//! it is done are each screen's own.

use serde::{Deserialize, Serialize};

/// The darkest level, 0: black.
const BLACK_LEVEL: u8 = 0;
/// The fullest level, 15.
const FULL_LEVEL: u8 = 15;
/// The fewest levels one step moves, 1.
const FEWEST_LEVELS: u8 = 1;
/// The most levels one step moves, 15.
const MOST_LEVELS: u8 = 15;
/// The longest a fade's count runs, 32,768 frames.
const LONGEST_COUNT: u16 = 32_768;

/// A brightness level of the screen, from 0 (black) to 15 (full). It is read from and written as
/// its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Level(u8);

impl Level {
    /// Black: level 0.
    pub const BLACK: Self = Self(BLACK_LEVEL);
    /// Full: level 15.
    pub const FULL: Self = Self(FULL_LEVEL);

    /// The level of this number, if it is one (0 to 15).
    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level <= FULL_LEVEL {
            Some(Self(level))
        } else {
            None
        }
    }

    /// Its number, 0 to 15.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// One level brighter, stopping at full.
    #[must_use]
    pub fn brighter(self) -> Self {
        Self::new(self.0.saturating_add(1)).unwrap_or(Self::FULL)
    }

    /// One level darker, stopping at black.
    #[must_use]
    pub const fn darker(self) -> Self {
        Self(self.0.saturating_sub(1))
    }
}

impl TryFrom<u8> for Level {
    type Error = &'static str;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        Self::new(level).ok_or("a brightness level must be 0 to 15")
    }
}

impl From<Level> for u8 {
    fn from(level: Level) -> Self {
        level.get()
    }
}

/// The screen at a frame end: blank (nothing shows, whatever its level) or lit at its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenLight {
    /// Nothing shows; the level is kept all the same.
    Blank(Level),
    /// The picture shows at this level.
    Lit(Level),
}

impl ScreenLight {
    /// Blank at black: where every darkening ends.
    pub const BLACK: Self = Self::Blank(Level::BLACK);
    /// Lit at full: where every brightening ends.
    pub const FULL: Self = Self::Lit(Level::FULL);

    /// Its level, blank or lit.
    #[must_use]
    pub const fn level(self) -> Level {
        match self {
            Self::Blank(level) | Self::Lit(level) => level,
        }
    }
}

/// The levels one step of a fade moves, 1 to 15.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levels(u8);

impl Levels {
    /// One level a step.
    pub const ONE: Self = Self(FEWEST_LEVELS);

    /// This many levels a step, if it is a step (1 to 15).
    #[must_use]
    pub const fn new(levels: u8) -> Option<Self> {
        if FEWEST_LEVELS <= levels && levels <= MOST_LEVELS {
            Some(Self(levels))
        } else {
            None
        }
    }

    /// Its number of levels, 1 to 15.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

/// A fade's count of frames, 0 to 32,768. It is read from and written as its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct FadeCount(u16);

impl FadeCount {
    /// No frames.
    pub const ZERO: Self = Self(0);
    /// One frame.
    pub const ONE: Self = Self(1);
    /// Spec: `LightFades`. The count a step at black leaves under `CountLeftAtBlack` when the
    /// frame found the count at 0: one less than 0 is 255.
    const LEFT_BELOW_ZERO: Self = Self(255);

    /// The count of this many frames, if it is one (0 to 32,768).
    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= LONGEST_COUNT {
            Some(Self(frames))
        } else {
            None
        }
    }

    /// Its number of frames, 0 to 32,768.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// One frame less: what a frame that counts down leaves (it never runs at 0).
    const fn counted_down(self) -> Self {
        Self(self.0.saturating_sub(1))
    }
}

impl TryFrom<u16> for FadeCount {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a fade's count must be 0 to 32,768")
    }
}

impl From<FadeCount> for u16 {
    fn from(count: FadeCount) -> Self {
        count.get()
    }
}

/// Which way a fade goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Toward full; it ends lit at full.
    Brighten,
    /// Toward black; it ends blank at black.
    Darken,
}

/// The count at which a step falls due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    /// A frame that finds the count at 0 steps.
    AtZero,
    /// A frame that finds the count at 1 or 0 steps.
    AtOne,
}

impl Due {
    /// The count at or below which a frame steps.
    const fn count(self) -> FadeCount {
        match self {
            Self::AtZero => FadeCount::ZERO,
            Self::AtOne => FadeCount::ONE,
        }
    }
}

/// How often a fade steps: the count each step (and the fade itself) starts from, and the count
/// at which a step falls due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    /// The count each step and the fade itself start from.
    pub restart: FadeCount,
    /// The count at which a step falls due.
    pub due: Due,
}

impl Pace {
    /// A step every frame: a restart of 0, due at 0.
    pub const EVERY_FRAME: Self = Self {
        restart: FadeCount::ZERO,
        due: Due::AtZero,
    };
}

/// The level a step reads from a blank screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FromBlank {
    /// Black, whatever level the screen keeps.
    AsBlack,
    /// The level the screen keeps.
    AtItsLevel,
}

/// What a fade does at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtEnd {
    /// The end light shows, the fade is done and the count goes to 0.
    Settles,
    /// The end light shows and the fade is done, the count keeping the restart its last step set.
    SettlesKeepingCount,
    /// The fade is done only on a frame whose light is the end light.
    AwaitsEndLight,
    /// A step that finds the level already at the end leaves the light, is done and leaves the
    /// count one less.
    CountLeftAtBlack,
}

/// Spec: `LightFades`. A fade: a row of the fade table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FadeRow {
    /// Which way it goes.
    pub way: Way,
    /// The levels one step moves.
    pub step: Levels,
    /// How often it steps.
    pub pace: Pace,
    /// The level a step reads from a blank screen.
    pub from_blank: FromBlank,
    /// What it does at its end.
    pub at_end: AtEnd,
}

impl FadeRow {
    /// The count the fade begins with: its pace's restart.
    #[must_use]
    pub const fn begins(self) -> FadeCount {
        self.pace.restart
    }

    /// The light it ends at: lit at full brightening, blank at black darkening.
    #[must_use]
    pub const fn end_light(self) -> ScreenLight {
        match self.way {
            Way::Brighten => ScreenLight::FULL,
            Way::Darken => ScreenLight::BLACK,
        }
    }

    /// Whether `light` is its end light.
    const fn shows_end_light(self, light: ScreenLight) -> bool {
        match (self.way, light) {
            (Way::Brighten, ScreenLight::Lit(level)) => level.get() == FULL_LEVEL,
            (Way::Darken, ScreenLight::Blank(level)) => level.get() == BLACK_LEVEL,
            (Way::Brighten, ScreenLight::Blank(_)) | (Way::Darken, ScreenLight::Lit(_)) => false,
        }
    }

    /// The level a step reads from `light`: the screen's, except that a blank screen reads black
    /// under `AsBlack`.
    const fn level_read(self, light: ScreenLight) -> Level {
        match (light, self.from_blank) {
            (ScreenLight::Blank(_), FromBlank::AsBlack) => Level::BLACK,
            (ScreenLight::Blank(level) | ScreenLight::Lit(level), _) => level,
        }
    }

    /// The level one step from `level` reaches, if it falls strictly between black and full; a
    /// step that reaches or passes the end level gives none.
    const fn short_of_the_end(self, level: Level) -> Option<Level> {
        let stepped = match self.way {
            Way::Brighten => level.get().saturating_add(self.step.get()),
            Way::Darken => level.get().saturating_sub(self.step.get()),
        };
        if BLACK_LEVEL < stepped && stepped < FULL_LEVEL {
            Some(Level(stepped))
        } else {
            None
        }
    }

    /// The frame that settles the fade: the end light, done, the count 0 (the restart under
    /// `SettlesKeepingCount`).
    const fn settled(self) -> Fading {
        let count = match self.at_end {
            AtEnd::SettlesKeepingCount => self.pace.restart,
            AtEnd::Settles | AtEnd::AwaitsEndLight | AtEnd::CountLeftAtBlack => FadeCount::ZERO,
        };
        Fading {
            light: self.end_light(),
            count,
            progress: Progress::Done,
        }
    }

    /// The light left as it is: done with the count 0 at the end light, otherwise going with
    /// `count`.
    const fn awaiting_end_light(self, light: ScreenLight, count: FadeCount) -> Fading {
        if self.shows_end_light(light) {
            Fading {
                light,
                count: FadeCount::ZERO,
                progress: Progress::Done,
            }
        } else {
            Fading {
                light,
                count,
                progress: Progress::Going,
            }
        }
    }

    /// A step that reads the end level itself.
    const fn at_the_end(self, light: ScreenLight, count: FadeCount) -> Fading {
        match self.at_end {
            AtEnd::Settles | AtEnd::SettlesKeepingCount => self.settled(),
            AtEnd::AwaitsEndLight => self.awaiting_end_light(light, self.pace.restart),
            AtEnd::CountLeftAtBlack => Fading {
                light,
                count: match count.0.checked_sub(1) {
                    Some(left) => FadeCount(left),
                    None => FadeCount::LEFT_BELOW_ZERO,
                },
                progress: Progress::Done,
            },
        }
    }

    /// A frame whose count has fallen due: one step toward the end.
    const fn step(self, light: ScreenLight, count: FadeCount) -> Fading {
        let level = self.level_read(light);
        if level.get() == self.end_light().level().get() {
            return self.at_the_end(light, count);
        }
        match self.short_of_the_end(level) {
            Some(level) => Fading {
                light: ScreenLight::Lit(level),
                count: self.pace.restart,
                progress: Progress::Going,
            },
            None => self.settled(),
        }
    }

    /// A frame whose count is above the due count: it counts down, except that a fade awaiting
    /// its end light is done once the light is there.
    const fn count_down(self, light: ScreenLight, count: FadeCount) -> Fading {
        match self.at_end {
            AtEnd::AwaitsEndLight => self.awaiting_end_light(light, count.counted_down()),
            AtEnd::Settles | AtEnd::SettlesKeepingCount | AtEnd::CountLeftAtBlack => Fading {
                light,
                count: count.counted_down(),
                progress: Progress::Going,
            },
        }
    }
}

/// Whether a fade goes on after the frame or is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// The fade goes on.
    Going,
    /// The fade is done.
    Done,
}

/// One frame of a fade, as it ends: the light, the count and whether the fade is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fading {
    /// The light at the frame end.
    pub light: ScreenLight,
    /// The count after the frame.
    pub count: FadeCount,
    /// Whether the fade is done.
    pub progress: Progress,
}

/// Spec: `LightFades`. One frame of the fade `row`, from the screen's `light` and the fade's
/// `count` as the frame begins.
///
/// A count above the due count counts down one, the light unchanged (a fade awaiting its end
/// light is done with the count 0 when the light is already there). A count at or below it
/// steps: the level read moves `step` levels toward the end and shows lit, the count back to the
/// restart; a step that reaches or passes the end level shows the end light and the fade is
/// done. A step that reads the end level itself does as the row's `at_end` says.
#[must_use]
pub const fn fade(light: ScreenLight, count: FadeCount, row: FadeRow) -> Fading {
    if count.0 > row.pace.due.count().0 {
        row.count_down(light, count)
    } else {
        row.step(light, count)
    }
}

#[cfg(test)]
mod tests;
