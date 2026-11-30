use core::num;

use types::{Pair, Px};

use crate::her::Her;
use crate::ridley_phase::RidleyPhase;
use crate::tail::{TailCurl, place_at_rest};
use crate::tail_aim::CeresAim;
use crate::turn::{QUARTER_TURN, sine};

pub const TAIL_SEGMENTS: usize = 7;
const PIXEL: u16 = 256;
const REST_ANGLE: u16 = 16_384;
const INITIAL_ANGLE_STEP: u16 = 16;
const INITIAL_LAG: u8 = 17;
const MAX_LAG: u8 = 30;
const LAST_SWISH_RUN: u8 = 15;
const FORWARD_LIMIT: TailAngle = TailAngle(16_368);
const BACK_LIMIT: TailAngle = TailAngle(16_448);
const RECOVERY_X: u16 = 112;
const GROWTH: u16 = 240;
const SHRINKAGE: u16 = 128;
const STRETCH_THRESHOLD: u16 = 3_072;
const REST_LENGTHS: [u16; TAIL_SEGMENTS] = [512, 2048, 2048, 2048, 2048, 2048, 1280];
const MAX_LENGTH: u16 = 6144;
const CAPS: [u16; TAIL_SEGMENTS] = [512, MAX_LENGTH, MAX_LENGTH, 5632, 5632, 4608, 1280];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailAngle(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailLength(u16);

impl TailLength {
    #[must_use]
    pub const fn new(subpixels: u16) -> Option<Self> {
        if subpixels <= MAX_LENGTH {
            Some(Self(subpixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn subpixels(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwingWay {
    Ahead,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LagCount(u8);

impl LagCount {
    #[must_use]
    pub const fn new(count: u8) -> Option<Self> {
        if count <= MAX_LAG {
            Some(Self(count))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwingLag {
    Counting(LagCount),
    Passed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwishRuns(u8);

impl SwishRuns {
    #[must_use]
    pub const fn new(count: u8) -> Option<Self> {
        if count <= LAST_SWISH_RUN {
            Some(Self(count))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    fn tick(&mut self, pace: SwingPace) -> Option<TailSwish> {
        let swish = pace == SwingPace::Whip && self.0 == LAST_SWISH_RUN;
        self.0 = if pace == SwingPace::Whip && !swish {
            self.0.saturating_add(1)
        } else {
            0
        };
        swish.then_some(TailSwish)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailSwish;

impl TailSwish {
    pub const CHANNEL: u8 = 3;
    pub const QUEUE_LIMIT: u8 = 6;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailSegment {
    pub swinging: bool,
    pub lag: SwingLag,
    pub way: SwingWay,
    pub angle: TailAngle,
    pub length: TailLength,
    pub stretching: bool,
    pub offset: Pair<i16>,
    pub place: Pair<Px>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailMark(TailAngle);

impl TailMark {
    #[must_use]
    pub fn new(angle: TailAngle) -> Option<Self> {
        CeresAim::valid_mark(angle.0).then_some(Self(angle))
    }

    #[must_use]
    pub const fn angle(self) -> TailAngle {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
            swish: SwishRuns(0),
            segments: REST_LENGTHS.map(|length| {
                let segment = TailSegment {
                    swinging: true,
                    lag: SwingLag::Counting(LagCount(INITIAL_LAG)),
                    way: SwingWay::Ahead,
                    angle: TailAngle(angle),
                    length: TailLength(length),
                    stretching: false,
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
        position: Pair<Px>,
        curl: TailCurl,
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
        for ((segment, rest), cap) in self.segments.iter_mut().zip(REST_LENGTHS).zip(CAPS) {
            if let Some(way) = passed_way.take() {
                segment.swinging = true;
                segment.way = way;
            }
            if swings
                && (!segment.swinging
                    || (segment.ready(curl, self.pace, &mut passed_way)
                        && segment.swing(self.pace, self.mark, preceding)))
            {
                segment.bend(preceding);
            }
            segment.link(preceding.map_or_else(|| place_at_rest(position), |parent| parent.place));
            if preceding.is_some() {
                segment.resize(rest, cap);
            }
            preceding = Some(*segment);
        }
        swish
    }

    fn aim_or_recover(&mut self, position: Pair<Px>, aim: CeresAim, her: Option<&Her>) {
        let base = &mut self.segments;
        if base.iter().all(|segment| !segment.swinging) {
            base[0].swinging = true;
            self.mark = None;
            self.pace = if her.is_some_and(|her| her.position.x.0 >= RECOVERY_X) {
                SwingPace::Quick
            } else {
                SwingPace::Slow
            };
        } else if base.iter().all(|segment| segment.swinging)
            && let Some(mark) = her.and_then(|her| aim.mark(position, base[0].place, her.position))
            && mark < base[0].angle.0
        {
            self.mark = TailMark::new(TailAngle(mark));
            self.pace = SwingPace::Whip;
        }
    }
}

impl TailSegment {
    const fn ready(
        &mut self,
        curl: TailCurl,
        pace: SwingPace,
        passed_way: &mut Option<SwingWay>,
    ) -> bool {
        let SwingLag::Counting(count) = self.lag else {
            return true;
        };
        if count.get() < curl.get() {
            self.lag = SwingLag::Counting(LagCount(count.get().saturating_add(pace.units())));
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
            self.angle = if next.wrapping_sub(BACK_LIMIT.0).cast_signed() < 0 {
                TailAngle(next)
            } else {
                self.way = SwingWay::Ahead;
                BACK_LIMIT
            };
            return true;
        }
        let limit = mark.map_or(FORWARD_LIMIT, TailMark::angle);
        self.stretching |= mark.is_some();
        let next = self.angle.0.wrapping_sub(pace);
        if next.wrapping_sub(1).wrapping_sub(limit.0).cast_signed() >= 0 {
            self.angle = TailAngle(next);
            return true;
        }
        self.way = SwingWay::Back;
        if mark.is_some() && !preceding.is_some_and(|parent| parent.swinging) {
            self.angle = limit;
            self.swinging = false;
            self.lag = SwingLag::Counting(LagCount(0));
            return false;
        }
        self.angle = FORWARD_LIMIT;
        true
    }

    fn bend(&mut self, preceding: Option<Self>) {
        let angle = self
            .angle
            .0
            .wrapping_add(preceding.map_or(0, |parent| parent.angle.0));
        let length = self.length.0 / PIXEL;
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

    fn resize(&mut self, rest: u16, cap: u16) {
        if self.stretching {
            self.stretching = self.length.0 <= STRETCH_THRESHOLD;
            self.length.0 = self.length.0.saturating_add(GROWTH).min(cap);
        } else if self.length.0 > rest {
            self.length.0 = self.length.0.saturating_sub(SHRINKAGE);
        }
    }
}

fn projected(angle: u16, length: u16) -> i16 {
    let offset = sine(angle)
        .saturating_mul(i32::from(length))
        .div_euclid(i32::from(PIXEL));
    i16::try_from(offset).unwrap_or(0)
}
