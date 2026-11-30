use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use types::Pair;

use crate::her_control::MovedBy;

const STILL_FRAMES: u8 = 16;
const SLIDE_AGE: u8 = 96;
const SUBPIXELS_PER_PIXEL: u16 = 256;
const MIDDLE: CountdownPlace = CountdownPlace::at_pixels(128, 128);
const CORNER: CountdownPlace = CountdownPlace::at_pixels(220, 48);
const SLIDE_STEP: Pair<u16> = Pair { x: 224, y: 193 };

const BEATS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Beat(usize);

impl Beat {
    fn of(finished: FinishedFrames) -> Self {
        Self::wrapped(usize::from(finished.0))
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
        if seconds > MOST_SECONDS || hundredths > MOST_HUNDREDTHS {
            return None;
        }
        let total = u32::from(minutes)
            .saturating_mul(HUNDREDTHS_PER_MINUTE)
            .saturating_add(u32::from(seconds).saturating_mul(HUNDREDTHS_PER_SECOND))
            .saturating_add(u32::from(hundredths));
        Self::in_hundredths(total)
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
        if *self == Self::RUN_OUT {
            CountdownExpiry::Expired
        } else {
            CountdownExpiry::NoExpiry
        }
    }
}

impl TryFrom<u32> for TimeLeft {
    type Error = &'static str;

    fn try_from(total: u32) -> Result<Self, Self::Error> {
        Self::in_hundredths(total).ok_or("a time left is at most 99'59\"99")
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct CountdownAge(u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Waiting,
    InTheMiddle,
    Sliding,
}

impl CountdownAge {
    pub const BEGUN: Self = Self(0);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames <= SLIDE_AGE {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn frames(self) -> u8 {
        self.0
    }

    const fn stage(self) -> Stage {
        if self.0 < STILL_FRAMES {
            Stage::Waiting
        } else if self.0 < SLIDE_AGE {
            Stage::InTheMiddle
        } else {
            Stage::Sliding
        }
    }

    const fn older(self) -> Self {
        if self.0 < SLIDE_AGE {
            Self(self.0.saturating_add(1))
        } else {
            self
        }
    }
}

impl TryFrom<u8> for CountdownAge {
    type Error = &'static str;

    fn try_from(frames: u8) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a countdown's age is at most 96 frames")
    }
}

impl From<CountdownAge> for u8 {
    fn from(age: CountdownAge) -> Self {
        age.frames()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Pair<u16>", into = "Pair<u16>")]
pub struct CountdownPlace(Pair<u16>);

impl CountdownPlace {
    const fn at_pixels(x: u16, y: u16) -> Self {
        Self(Pair {
            x: x.saturating_mul(SUBPIXELS_PER_PIXEL),
            y: y.saturating_mul(SUBPIXELS_PER_PIXEL),
        })
    }

    #[must_use]
    pub fn new(subpixels: Pair<u16>) -> Option<Self> {
        let across = (MIDDLE.0.x..=CORNER.0.x).contains(&subpixels.x);
        let down = (CORNER.0.y..=MIDDLE.0.y).contains(&subpixels.y);
        (across && down).then_some(Self(subpixels))
    }

    #[must_use]
    pub const fn subpixels(self) -> Pair<u16> {
        self.0
    }

    #[must_use]
    pub const fn whole_pixels(self) -> PicturePlace {
        PicturePlace(Pair {
            x: self.0.x / SUBPIXELS_PER_PIXEL,
            y: self.0.y / SUBPIXELS_PER_PIXEL,
        })
    }

    fn slid(self) -> Self {
        Self(Pair {
            x: self.0.x.saturating_add(SLIDE_STEP.x).min(CORNER.0.x),
            y: self.0.y.saturating_sub(SLIDE_STEP.y).max(CORNER.0.y),
        })
    }
}

impl TryFrom<Pair<u16>> for CountdownPlace {
    type Error = &'static str;

    fn try_from(subpixels: Pair<u16>) -> Result<Self, Self::Error> {
        Self::new(subpixels).ok_or("a countdown's place lies between the middle and the corner")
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
    pub fn new(pixels: Pair<u16>) -> Option<Self> {
        let middle = MIDDLE.whole_pixels().0;
        let corner = CORNER.whole_pixels().0;
        let across = (middle.x..=corner.x).contains(&pixels.x);
        let down = (corner.y..=middle.y).contains(&pixels.y);
        (across && down).then_some(Self(pixels))
    }

    #[must_use]
    pub const fn pixels(self) -> Pair<u16> {
        self.0
    }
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
            time_left: start.0,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FinishedFrames(pub u16);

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassageDraws {
    pub sprites: bool,
    pub countdown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownAnswer {
    pub expiry: CountdownExpiry,
    pub picture: CountdownPicture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnsupportedFrame {
    StartWhileOnlyShown,
    StartWhileTheElevatorHolds,
}

impl Countdown {
    pub fn play(
        &mut self,
        inputs: CountdownInputs,
        moved_by: MovedBy,
    ) -> Result<CountdownAnswer, UnsupportedFrame> {
        let expiry = match (frame_runs(inputs, moved_by)?, inputs.start) {
            (CountdownRuns::PresentationOnly, Some(_)) => {
                return Err(UnsupportedFrame::StartWhileOnlyShown);
            }
            (CountdownRuns::PresentationOnly, None) => CountdownExpiry::NoExpiry,
            (CountdownRuns::MaintainCountdown, Some(start)) => {
                *self = Self::Begun(BegunCountdown::begun_at(start));
                CountdownExpiry::NoExpiry
            }
            (CountdownRuns::MaintainCountdown, None) => match self {
                Self::Dormant => CountdownExpiry::NoExpiry,
                Self::Begun(countdown) => countdown.run(inputs.finished),
            },
        };
        Ok(CountdownAnswer {
            expiry,
            picture: self.picture(),
        })
    }

    #[must_use]
    pub const fn passage_picture(self, doors_draw: PassageDraws) -> CountdownPicture {
        match (doors_draw.countdown, doors_draw.sprites) {
            (true, _) => self.picture(),
            (false, true) => CountdownPicture::Absent,
            (false, false) => CountdownPicture::Kept,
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
        (MovedBy::Elevator, Some(_)) => Err(UnsupportedFrame::StartWhileTheElevatorHolds),
        (MovedBy::Elevator, None) => Ok(CountdownRuns::PresentationOnly),
        (MovedBy::Player | MovedBy::Demo | MovedBy::SomeoneElse, _) => Ok(inputs.runs),
    }
}

#[cfg(test)]
mod tests;
