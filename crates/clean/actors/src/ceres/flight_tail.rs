use core::num;

use types::bounded::Bounded;
use types::bounded_quantity;
use types::{Pair, Px};

use crate::ceres::her::Her;
use crate::ceres::ridley_phase::RidleyPhase;
use crate::ceres::tail::{TailCurl, place_at_rest};
use crate::ceres::tail_aim::CeresAim;
use crate::ceres::turn::{QUARTER_TURN, sine};

pub const TAIL_SEGMENTS: usize = 7;
const PIXEL: u16 = 256;
const REST_ANGLE: u16 = 16_384;
const INITIAL_ANGLE_STEP: u16 = 16;
const INITIAL_LAG: u16 = 17;
const MAX_LAG: u16 = 30;
const LAST_SWISH_RUN: u16 = 15;
const FORWARD_LIMIT: TailAngle = TailAngle(16_368);
const BACK_LIMIT: TailAngle = TailAngle(16_448);
const RECOVERY_X: u16 = 112;
const GROWTH: u16 = 240;
const SHRINKAGE: u16 = 128;
const STRETCH_THRESHOLD: u16 = 3_072;
const BASE_LENGTH: TailLength = TailLength::constant::<512>();
const REST_LENGTH: TailLength = TailLength::constant::<2048>();
const TIP_LENGTH: TailLength = TailLength::constant::<1280>();
const REST_AND_CAP: [(TailLength, TailLength); TAIL_SEGMENTS] = [
    (BASE_LENGTH, BASE_LENGTH),
    (REST_LENGTH, TailLength::MAX),
    (REST_LENGTH, TailLength::MAX),
    (REST_LENGTH, TailLength::constant::<5632>()),
    (REST_LENGTH, TailLength::constant::<5632>()),
    (REST_LENGTH, TailLength::constant::<4608>()),
    (TIP_LENGTH, TIP_LENGTH),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TailAngle(pub u16);

bounded_quantity! {
    pub struct TailLength(Bounded<u16, 0, 6144>) as u16;
}

impl TailLength {
    const MAX: Self = Self(Bounded::HIGHEST);
    const ZERO: Self = Self(Bounded::LOWEST);

    const fn constant<const SUBPIXELS: u16>() -> Self {
        Self(Bounded::constant::<SUBPIXELS>())
    }

    #[must_use]
    pub const fn subpixels(self) -> u16 {
        self.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SwingPace {
    Slow,
    Quick,
    Whip,
}

impl SwingPace {
    const fn units(self) -> u8 {
        match self {
            Self::Slow => 1,
            Self::Quick => 2,
            Self::Whip => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SwingWay {
    Ahead,
    Back,
}

bounded_quantity! {
    pub struct LagCount(Bounded<u8, 0, MAX_LAG>) as u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SwingLag {
    Counting(LagCount),
    Passed,
}

bounded_quantity! {
    pub struct SwishRuns(Bounded<u8, 0, LAST_SWISH_RUN>) as u8;
}

impl SwishRuns {
    fn tick(&mut self, pace: SwingPace) -> Option<TailSwish> {
        let swish = pace == SwingPace::Whip && self.0 == Bounded::HIGHEST;
        self.0 = if pace == SwingPace::Whip && !swish {
            self.0.saturating_successor()
        } else {
            Bounded::LOWEST
        };
        if swish { Some(TailSwish) } else { None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailSwish;

impl TailSwish {
    pub const CHANNEL: u8 = 3;
    pub const QUEUE_LIMIT: u8 = 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TailStretch {
    Growing,
    Restoring,
}

impl From<bool> for TailStretch {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Growing
        } else {
            Self::Restoring
        }
    }
}

impl From<TailStretch> for bool {
    fn from(mode: TailStretch) -> Self {
        mode == TailStretch::Growing
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TailSwing {
    Swinging,
    Holding,
}

impl From<bool> for TailSwing {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Swinging
        } else {
            Self::Holding
        }
    }
}

impl From<TailSwing> for bool {
    fn from(mode: TailSwing) -> Self {
        mode == TailSwing::Swinging
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TailSegment {
    pub swing: TailSwing,
    pub lag: SwingLag,
    pub way: SwingWay,
    pub angle: TailAngle,
    pub length: TailLength,
    pub stretch: TailStretch,
    pub offset: Pair<i16>,
    pub place: Pair<Px>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "TailAngle")]
pub struct TailMark(TailAngle);

impl TryFrom<TailAngle> for TailMark {
    type Error = &'static str;

    fn try_from(value: TailAngle) -> Result<Self, Self::Error> {
        Self::new(value).ok_or("invalid tail mark")
    }
}

impl TailMark {
    #[must_use]
    pub fn new(angle: TailAngle) -> Option<Self> {
        if CeresAim::valid_mark(angle.0) {
            Some(Self(angle))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn angle(self) -> TailAngle {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FlightTail {
    pub pace: SwingPace,
    pub mark: Option<TailMark>,
    pub swish: SwishRuns,
    pub segments: [TailSegment; TAIL_SEGMENTS],
}

impl FlightTail {
    #[must_use]
    pub fn comes_loose(position: Pair<Px>) -> Self {
        let mut angle = REST_ANGLE;
        Self {
            pace: SwingPace::Slow,
            mark: None,
            swish: SwishRuns(Bounded::LOWEST),
            segments: REST_AND_CAP.map(|(length, _)| {
                let segment = TailSegment {
                    swing: TailSwing::Swinging,
                    lag: SwingLag::Counting(LagCount(Bounded::constant::<INITIAL_LAG>())),
                    way: SwingWay::Ahead,
                    angle: TailAngle(angle),
                    length,
                    stretch: TailStretch::Restoring,
                    offset: Pair { x: 0, y: 0 },
                    place: place_at_rest(position),
                };
                angle = angle.wrapping_add(INITIAL_ANGLE_STEP);
                segment
            }),
        }
    }

    #[must_use]
    pub fn places(&self) -> [Pair<Px>; TAIL_SEGMENTS] {
        self.segments.each_ref().map(|segment| segment.place)
    }

    pub(crate) fn run(
        &mut self,
        (position, curl): (Pair<Px>, TailCurl),
        aim: CeresAim,
        her: Option<&Her>,
    ) -> Option<TailSwish> {
        // Spec: GetawayBackdrop.
        let swish = self.swish.tick(self.pace);
        let swings = aim.phase != RidleyPhase::GETAWAY_START;
        if swings {
            self.aim_or_recover(position, aim, her);
        }
        let mut preceding = None;
        let mut passed_way = None;
        let mut parent_place = place_at_rest(position);
        for (segment, (rest, cap)) in self.segments.iter_mut().zip(REST_AND_CAP) {
            step_segment(
                segment,
                (&mut passed_way, preceding),
                (aim.phase, curl, self.pace, self.mark),
                (parent_place, rest, cap),
            );
            parent_place = segment.place;
            preceding = Some(*segment);
        }
        swish
    }

    fn aim_or_recover(&mut self, position: Pair<Px>, aim: CeresAim, her: Option<&Her>) {
        let recovery_pace = if matches!(her, Some(her) if her.position.x.0 >= RECOVERY_X) {
            SwingPace::Quick
        } else {
            SwingPace::Slow
        };
        let base = &mut self.segments;
        if base
            .iter()
            .all(|segment| segment.swing == TailSwing::Holding)
        {
            base[0].swing = TailSwing::Swinging;
            self.mark = None;
            self.pace = recovery_pace;
        } else if base
            .iter()
            .all(|segment| segment.swing == TailSwing::Swinging)
            && let Some(mark) = her.and_then(|her| aim.mark(position, base[0].place, her.position))
            && mark < base[0].angle.0
        {
            self.mark = TailMark::new(TailAngle(mark));
            self.pace = SwingPace::Whip;
        }
    }
}

fn step_segment(
    segment: &mut TailSegment,
    (passed_way, preceding): (&mut Option<SwingWay>, Option<TailSegment>),
    (phase, curl, pace, mark): (RidleyPhase, TailCurl, SwingPace, Option<TailMark>),
    (parent_place, rest, cap): (Pair<Px>, TailLength, TailLength),
) {
    if let Some(way) = passed_way.take() {
        segment.swing = TailSwing::Swinging;
        segment.way = way;
    }
    if phase != RidleyPhase::GETAWAY_START
        && (segment.swing == TailSwing::Holding
            || (segment.ready(curl, pace, passed_way) && segment.swing(pace, mark, preceding)))
    {
        segment.bend(preceding);
    }
    segment.link(parent_place);
    if preceding.is_some() {
        segment.resize(rest, cap);
    }
}

impl TailSegment {
    fn ready(
        &mut self,
        curl: TailCurl,
        pace: SwingPace,
        passed_way: &mut Option<SwingWay>,
    ) -> bool {
        let SwingLag::Counting(count) = self.lag else {
            return true;
        };
        if count.get() < curl.get() {
            let next = LagCount::new(count.get().saturating_add(pace.units()));
            self.lag = SwingLag::Counting(next.unwrap_or(LagCount(Bounded::HIGHEST)));
            return false;
        }
        self.lag = SwingLag::Passed;
        *passed_way = Some(self.way);
        true
    }

    fn swing(&mut self, pace: SwingPace, mark: Option<TailMark>, preceding: Option<Self>) -> bool {
        let pace = u16::from(pace.units());
        if self.way == SwingWay::Back {
            let next = self.angle.0.wrapping_add(pace);
            self.swing_back(next);
            return true;
        }
        let limit = if let Some(mark) = mark {
            self.stretch = TailStretch::Growing;
            mark.angle()
        } else {
            FORWARD_LIMIT
        };
        let next = self.angle.0.wrapping_sub(pace);
        if next.wrapping_sub(1).wrapping_sub(limit.0).cast_signed() >= 0 {
            self.angle = TailAngle(next);
            return true;
        }
        self.way = SwingWay::Back;
        if mark.is_some()
            && !matches!(preceding, Some(parent) if parent.swing == TailSwing::Swinging)
        {
            self.angle = limit;
            self.swing = TailSwing::Holding;
            self.lag = SwingLag::Counting(LagCount(Bounded::LOWEST));
            return false;
        }
        self.angle = FORWARD_LIMIT;
        true
    }

    const fn swing_back(&mut self, next: u16) {
        if next.wrapping_sub(BACK_LIMIT.0).cast_signed() < 0 {
            self.angle = TailAngle(next);
            return;
        }
        self.way = SwingWay::Ahead;
        self.angle = BACK_LIMIT;
    }

    fn bend(&mut self, preceding: Option<Self>) {
        let mut angle = self.angle.0;
        if let Some(parent) = preceding {
            angle = angle.wrapping_add(parent.angle.0);
        }
        let length = self.length.subpixels() / PIXEL;
        self.offset = Pair {
            x: projected(angle, length),
            y: projected(angle.wrapping_add(QUARTER_TURN), length),
        };
    }

    const fn link(&mut self, parent: Pair<Px>) {
        self.place = Pair {
            x: num::Wrapping(parent.x.0.wrapping_add_signed(self.offset.x)),
            y: num::Wrapping(parent.y.0.wrapping_add_signed(self.offset.y)),
        };
    }

    fn resize(&mut self, rest: TailLength, cap: TailLength) {
        let length = self.length.subpixels();
        if self.stretch == TailStretch::Growing {
            self.stretch = (length <= STRETCH_THRESHOLD).into();
            self.length = TailLength::new(length.saturating_add(GROWTH))
                .unwrap_or(cap)
                .min(cap);
        } else if self.length > rest {
            self.length =
                TailLength::new(length.saturating_sub(SHRINKAGE)).unwrap_or(TailLength::ZERO);
        }
    }
}

fn projected(angle: u16, length: u16) -> i16 {
    let offset = sine(angle)
        .saturating_mul(i32::from(length))
        .div_euclid(i32::from(PIXEL));
    i16::try_from(offset).unwrap_or(0)
}
