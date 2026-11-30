use serde::{Deserialize, Serialize};

use crate::bounded::Bounded;

const FULL_LEVEL: u16 = 15;
const MOST_LEVELS: u16 = 15;
const LONGEST_COUNT: u16 = 32_768;
const BELOW_ZERO: u16 = 255;

bounded_quantity! {
    pub struct Level(Bounded<u8, 0, FULL_LEVEL>) as u8;
}

bounded_end_steps! {
    impl Level {
        pub const BLACK = LOWEST;
        pub const FULL = HIGHEST;
        pub fn brighter = ONE_ABOVE;
        pub fn darker = ONE_BELOW;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenLight {
    Blank(Level),
    Lit(Level),
}

impl ScreenLight {
    pub const BLACK: Self = Self::Blank(Level::BLACK);
    pub const FULL: Self = Self::Lit(Level::FULL);

    #[must_use]
    pub const fn level(self) -> Level {
        match self {
            Self::Blank(level) | Self::Lit(level) => level,
        }
    }
}

bounded_quantity! {
    pub struct Levels(Bounded<u8, 1, MOST_LEVELS>) as u8;
}

impl Levels {
    pub const ONE: Self = Self(Bounded::LOWEST);
}

bounded_quantity! {
    pub struct FadeCount(Bounded<u16, 0, LONGEST_COUNT>) as u16;
}

impl FadeCount {
    pub const ZERO: Self = Self(Bounded::LOWEST);
    pub const ONE: Self = Self(Bounded::constant::<1>());
    const LEFT_BELOW_ZERO: Self = Self(Bounded::constant::<BELOW_ZERO>());

    const fn less_one(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }

    const fn counted_down(self) -> Self {
        Self(self.0.saturating_predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Brighten,
    Darken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    AtZero,
    AtOne,
}

impl Due {
    const fn count(self) -> FadeCount {
        match self {
            Self::AtZero => FadeCount::ZERO,
            Self::AtOne => FadeCount::ONE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pace {
    pub restart: FadeCount,
    pub due: Due,
}

impl Pace {
    pub const EVERY_FRAME: Self = Self {
        restart: FadeCount::ZERO,
        due: Due::AtZero,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FromBlank {
    AsBlack,
    AtItsLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtEnd {
    Settles,
    SettlesKeepingCount,
    AwaitsEndLight,
    CountLeftAtBlack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FadeRow {
    pub way: Way,
    pub step: Levels,
    pub pace: Pace,
    pub from_blank: FromBlank,
    pub at_end: AtEnd,
}

impl FadeRow {
    #[must_use]
    pub const fn begins(self) -> FadeCount {
        self.pace.restart
    }

    #[must_use]
    pub const fn end_light(self) -> ScreenLight {
        match self.way {
            Way::Brighten => ScreenLight::FULL,
            Way::Darken => ScreenLight::BLACK,
        }
    }

    const fn shows_end_light(self, light: ScreenLight) -> bool {
        match (self.way, light) {
            (Way::Brighten, ScreenLight::Lit(level)) => level.get() == Level::FULL.get(),
            (Way::Darken, ScreenLight::Blank(level)) => level.get() == Level::BLACK.get(),
            (Way::Brighten, ScreenLight::Blank(_)) | (Way::Darken, ScreenLight::Lit(_)) => false,
        }
    }

    const fn level_read(self, light: ScreenLight) -> Level {
        match (light, self.from_blank) {
            (ScreenLight::Blank(_), FromBlank::AsBlack) => Level::BLACK,
            (ScreenLight::Blank(level) | ScreenLight::Lit(level), _) => level,
        }
    }

    const fn short_of_the_end(self, level: Level) -> Option<Level> {
        let stepped = match self.way {
            Way::Brighten => level.get().saturating_add(self.step.get()),
            Way::Darken => level.get().saturating_sub(self.step.get()),
        };
        if Level::BLACK.get() < stepped && stepped < Level::FULL.get() {
            Level::new(stepped)
        } else {
            None
        }
    }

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

    const fn at_the_end(self, light: ScreenLight, count: FadeCount) -> Fading {
        match self.at_end {
            AtEnd::Settles | AtEnd::SettlesKeepingCount => self.settled(),
            AtEnd::AwaitsEndLight => self.awaiting_end_light(light, self.pace.restart),
            AtEnd::CountLeftAtBlack => Fading {
                light,
                count: match count.less_one() {
                    Some(left) => left,
                    None => FadeCount::LEFT_BELOW_ZERO,
                },
                progress: Progress::Done,
            },
        }
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Going,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fading {
    pub light: ScreenLight,
    pub count: FadeCount,
    pub progress: Progress,
}

#[must_use]
pub const fn fade(light: ScreenLight, count: FadeCount, row: FadeRow) -> Fading {
    if count.get() > row.pace.due.count().get() {
        row.count_down(light, count)
    } else {
        row.step(light, count)
    }
}

#[cfg(test)]
mod tests;
