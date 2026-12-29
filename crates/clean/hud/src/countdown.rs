use core::fmt;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::{Pair, bounded_quantity};

use crate::her_control::MovedBy;

const STILL_FRAMES: u8 = 16;
const SLIDE_AGE: u16 = 96;
const SUBPIXELS_PER_PIXEL: u16 = 256;
const MIDDLE_PIXELS: Pair<u16> = Pair { x: 128, y: 128 };
const CORNER_PIXELS: Pair<u16> = Pair { x: 220, y: 48 };
const MIDDLE: CountdownPlace = CountdownPlace::at_pixels(MIDDLE_PIXELS);
const CORNER: CountdownPlace = CountdownPlace::at_pixels(CORNER_PIXELS);
const SLIDE_STEP: Pair<u16> = Pair { x: 224, y: 193 };

const BEATS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Beat(usize);

impl Beat {
    fn of(finished: FinishedFrames) -> Self {
        Self::wrapped(usize::from(finished.count()))
    }

    const fn wrapped(count: usize) -> Self {
        Self(count % BEATS)
    }
}

impl Enum for Beat {
    type Array<V> = [V; BEATS];

    fn from_usize(value: usize) -> Self {
        Self::wrapped(value)
    }

    fn into_usize(self) -> usize {
        self.0
    }
}

const RHYTHM: EnumMap<Beat, u8> = EnumMap::from_array([
    1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 1, 2, 2, 1, 2, 2, 1, 2,
    1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 1, 2, 2, 1, 2, 2, 1, 2,
    1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 1, 2, 2, 1, 2, 2, 1, 2,
    1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 1, 2, 2, 2, 1, 2, 2,
]);

const HUNDREDTHS_PER_SECOND: u32 = 100;
const HUNDREDTHS_PER_MINUTE: u32 = 6000;
const MOST_MINUTES: u32 = 99;
const MOST_SECONDS: u8 = 59;
const MOST_HUNDREDTHS: u8 = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct TimeLeft(u32);

impl TimeLeft {
    pub const RUN_OUT: Self = Self(0);

    #[must_use]
    pub fn new(minutes: u8, seconds: u8, hundredths: u8) -> Option<Self> {
        if seconds <= MOST_SECONDS && hundredths <= MOST_HUNDREDTHS {
            let total = u32::from(minutes)
                .saturating_mul(HUNDREDTHS_PER_MINUTE)
                .saturating_add(u32::from(seconds).saturating_mul(HUNDREDTHS_PER_SECOND))
                .saturating_add(u32::from(hundredths));
            Self::in_hundredths(total)
        } else {
            None
        }
    }

    #[must_use]
    pub const fn in_hundredths(total: u32) -> Option<Self> {
        if total / HUNDREDTHS_PER_MINUTE <= MOST_MINUTES {
            Some(Self(total))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn hundredths(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn shown(self) -> [u32; 3] {
        [
            self.0 / HUNDREDTHS_PER_MINUTE,
            self.0 % HUNDREDTHS_PER_MINUTE / HUNDREDTHS_PER_SECOND,
            self.0 % HUNDREDTHS_PER_SECOND,
        ]
    }

    fn tick(&mut self, finished: FinishedFrames) -> CountdownExpiry {
        self.0 = self.0.saturating_sub(hundredths_taken(finished));
        if self == &Self::RUN_OUT {
            CountdownExpiry::Expired
        } else {
            CountdownExpiry::NoExpiry
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectedCountdown {
    TimeTooLong,
    PlaceOffSlide,
}

impl fmt::Display for RejectedCountdown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::TimeTooLong => "a time left is at most 99'59\"99",
            Self::PlaceOffSlide => "a countdown's place lies between the middle and the corner",
        })
    }
}

impl TryFrom<u32> for TimeLeft {
    type Error = RejectedCountdown;

    fn try_from(total: u32) -> Result<Self, Self::Error> {
        Self::in_hundredths(total).ok_or(RejectedCountdown::TimeTooLong)
    }
}

impl From<TimeLeft> for u32 {
    fn from(time: TimeLeft) -> Self {
        time.hundredths()
    }
}

fn hundredths_taken(finished: FinishedFrames) -> u32 {
    u32::from(RHYTHM[Beat::of(finished)])
}

bounded_quantity! {
    pub struct CountdownAge(Bounded<u8, 0, SLIDE_AGE>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Waiting,
    InTheMiddle,
    Sliding,
}

impl CountdownAge {
    pub const BEGUN: Self = Self(Bounded::LOWEST);
    #[must_use]
    pub const fn frames(self) -> u8 {
        self.get()
    }

    const fn stage(self) -> Stage {
        const SLIDING_FRAME: u8 = CountdownAge(Bounded::HIGHEST).get();
        match self.get() {
            ..STILL_FRAMES => Stage::Waiting,
            STILL_FRAMES..SLIDING_FRAME => Stage::InTheMiddle,
            SLIDING_FRAME.. => Stage::Sliding,
        }
    }

    const fn older(self) -> Self {
        Self(self.0.saturating_successor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Pair<u16>", into = "Pair<u16>")]
pub struct CountdownPlace(Pair<u16>);

impl CountdownPlace {
    const fn at_pixels(Pair { x, y }: Pair<u16>) -> Self {
        Self(Pair {
            x: x.saturating_mul(SUBPIXELS_PER_PIXEL),
            y: y.saturating_mul(SUBPIXELS_PER_PIXEL),
        })
    }

    #[must_use]
    pub const fn new(subpixels: Pair<u16>) -> Option<Self> {
        if is_within_slide(subpixels, MIDDLE.subpixels(), CORNER.subpixels()) {
            Some(Self(subpixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn subpixels(self) -> Pair<u16> {
        self.0
    }

    #[must_use]
    pub const fn whole_pixels(self) -> PicturePlace {
        let Self(Pair { x, y }) = self;
        PicturePlace(Pair {
            x: x / SUBPIXELS_PER_PIXEL,
            y: y / SUBPIXELS_PER_PIXEL,
        })
    }

    fn slid(self) -> Self {
        let Self(Pair { x, y }) = self;
        let Pair { x: right, y: top } = CORNER.subpixels();
        Self(Pair {
            x: x.saturating_add(SLIDE_STEP.x).min(right),
            y: y.saturating_sub(SLIDE_STEP.y).max(top),
        })
    }
}

impl TryFrom<Pair<u16>> for CountdownPlace {
    type Error = RejectedCountdown;

    fn try_from(subpixels: Pair<u16>) -> Result<Self, Self::Error> {
        Self::new(subpixels).ok_or(RejectedCountdown::PlaceOffSlide)
    }
}

impl From<CountdownPlace> for Pair<u16> {
    fn from(place: CountdownPlace) -> Self {
        place.subpixels()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PicturePlace(Pair<u16>);

impl PicturePlace {
    #[must_use]
    pub const fn new(pixels: Pair<u16>) -> Option<Self> {
        let Self(middle) = MIDDLE.whole_pixels();
        let Self(corner) = CORNER.whole_pixels();
        if is_within_slide(pixels, middle, corner) {
            Some(Self(pixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn pixels(self) -> Pair<u16> {
        self.0
    }
}

const fn is_within_slide(at: Pair<u16>, middle: Pair<u16>, corner: Pair<u16>) -> bool {
    middle.x <= at.x && at.x <= corner.x && corner.y <= at.y && at.y <= middle.y
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BegunCountdown {
    pub time_left: TimeLeft,
    pub age: CountdownAge,
    pub place: CountdownPlace,
}

impl BegunCountdown {
    const fn begun_at(start: StartTime) -> Self {
        Self {
            time_left: start.time_left(),
            age: CountdownAge::BEGUN,
            place: MIDDLE,
        }
    }

    fn run(&mut self, finished: FinishedFrames) -> CountdownExpiry {
        let expiry = match self.age.stage() {
            Stage::Waiting => CountdownExpiry::NoExpiry,
            Stage::InTheMiddle => self.time_left.tick(finished),
            Stage::Sliding => {
                self.place = self.place.slid();
                self.time_left.tick(finished)
            }
        };
        self.age = self.age.older();
        expiry
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Countdown {
    Dormant,
    Begun(BegunCountdown),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownRuns {
    MaintainCountdown,
    PresentationOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartTime(TimeLeft);

impl StartTime {
    #[must_use]
    pub fn new(minutes: u8, seconds: u8) -> Option<Self> {
        TimeLeft::new(minutes, seconds, 0).map(Self)
    }

    const fn time_left(self) -> TimeLeft {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FinishedFrames(pub u16);

impl FinishedFrames {
    const fn count(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownInputs {
    pub runs: CountdownRuns,
    pub start: Option<StartTime>,
    pub finished: FinishedFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownExpiry {
    NoExpiry,
    Expired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownPicture {
    Absent,
    Shown { place: PicturePlace, time: TimeLeft },
    Kept,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum PassageDraws {
    Countdown,
    OtherSprites,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownAnswer {
    pub expiry: CountdownExpiry,
    pub picture: CountdownPicture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedFrame {
    StartWhilePresenting,
    StartInElevator,
}

impl Countdown {
    pub fn play(
        &mut self,
        inputs: CountdownInputs,
        moved_by: MovedBy,
    ) -> Result<CountdownAnswer, UnsupportedFrame> {
        let expiry = match (frame_runs(inputs, moved_by)?, inputs.start) {
            (CountdownRuns::PresentationOnly, Some(_)) => {
                Err(UnsupportedFrame::StartWhilePresenting)
            }
            (CountdownRuns::PresentationOnly, None) => Ok(CountdownExpiry::NoExpiry),
            (CountdownRuns::MaintainCountdown, Some(start)) => {
                *self = Self::Begun(BegunCountdown::begun_at(start));
                Ok(CountdownExpiry::NoExpiry)
            }
            (CountdownRuns::MaintainCountdown, None) => Ok(match self {
                Self::Dormant => CountdownExpiry::NoExpiry,
                Self::Begun(countdown) => countdown.run(inputs.finished),
            }),
        }?;
        Ok(CountdownAnswer {
            expiry,
            picture: self.picture(),
        })
    }

    #[must_use]
    pub const fn passage_picture(self, doors_draw: PassageDraws) -> CountdownPicture {
        match doors_draw {
            PassageDraws::Countdown => self.picture(),
            PassageDraws::OtherSprites => CountdownPicture::Absent,
            PassageDraws::Nothing => CountdownPicture::Kept,
        }
    }

    const fn picture(self) -> CountdownPicture {
        match self {
            Self::Dormant => CountdownPicture::Absent,
            Self::Begun(countdown) => CountdownPicture::Shown {
                place: countdown.place.whole_pixels(),
                time: countdown.time_left,
            },
        }
    }
}

const fn frame_runs(
    inputs: CountdownInputs,
    moved_by: MovedBy,
) -> Result<CountdownRuns, UnsupportedFrame> {
    match (moved_by, inputs.start) {
        (MovedBy::Elevator, Some(_)) => Err(UnsupportedFrame::StartInElevator),
        (MovedBy::Elevator, None) => Ok(CountdownRuns::PresentationOnly),
        (MovedBy::Player | MovedBy::Demo | MovedBy::SomeoneElse, _) => Ok(inputs.runs),
    }
}

#[cfg(test)]
mod tests;
