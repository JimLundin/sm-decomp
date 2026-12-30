use core::num;

use sound::{CueId, EffectOffer};

use types::bounded::{Bounded, add_words, subtract_words};
use types::bounded_quantity;
use types::{Pair, Px};

use crate::bosses::ridley::angle::QUARTER_TURN;
use crate::bosses::ridley::phase::RidleyPhase;
use crate::bosses::ridley::tail::aim::TailAim;
use crate::bosses::ridley::tail::{TailCurl, place_at_rest};
use crate::population::contact::SamusTarget;
use crate::refusal::ActorContentError;
use render::plane::PlaneAngle;

pub const TAIL_SEGMENTS: usize = 7;
const PIXEL: u16 = 256;
const REST_ANGLE: TailAngle = TailAngle(16_384);
const INITIAL_ANGLE_STEP: i16 = 16;
const INITIAL_LAG: u16 = 17;
const MAX_LAG: u16 = 30;
const LAST_SWISH_RUN: u16 = 15;
const FORWARD_LIMIT: TailAngle = TailAngle(16_368);
const BACK_LIMIT: TailAngle = TailAngle(16_448);
const RECOVERY_X: Px = num::Wrapping(112);
const GROWTH: u16 = 240;
const SHRINKAGE: u16 = 128;
const STRETCH_THRESHOLD: u16 = 3_072;
const MAX_LENGTH: u16 = 6_144;
const BASE_LENGTH: TailLength = TailLength::pixels(2);
const REST_LENGTH: TailLength = TailLength::pixels(8);
const TIP_LENGTH: TailLength = TailLength::pixels(5);

#[derive(Clone, Copy)]
struct SegmentLimits {
    rest: TailLength,
    cap: TailLength,
}

const LIMITS: [SegmentLimits; TAIL_SEGMENTS] = [
    SegmentLimits {
        rest: BASE_LENGTH,
        cap: BASE_LENGTH,
    },
    SegmentLimits {
        rest: REST_LENGTH,
        cap: TailLength::MAX,
    },
    SegmentLimits {
        rest: REST_LENGTH,
        cap: TailLength::MAX,
    },
    SegmentLimits {
        rest: REST_LENGTH,
        cap: TailLength::pixels(22),
    },
    SegmentLimits {
        rest: REST_LENGTH,
        cap: TailLength::pixels(22),
    },
    SegmentLimits {
        rest: REST_LENGTH,
        cap: TailLength::pixels(18),
    },
    SegmentLimits {
        rest: TIP_LENGTH,
        cap: TIP_LENGTH,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TailAngle(pub u16);

impl TailAngle {
    const fn shifted(self, units: i16) -> Self {
        Self(add_words(self.0, units.cast_unsigned()).value.get())
    }

    const fn shifted_back(self, units: i16) -> Self {
        Self(subtract_words(self.0, units.cast_unsigned()))
    }

    const fn offset_from(self, Self(origin): Self) -> i16 {
        subtract_words(self.0, origin).cast_signed()
    }
}

bounded_quantity! {
    pub struct TailLength(Bounded<u16, 0, MAX_LENGTH>) as u16;
}

impl TailLength {
    const MAX: Self = Self(Bounded::HIGHEST);

    const fn pixels(length: u16) -> Self {
        Self(Bounded::clamped(length.saturating_mul(PIXEL)))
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

const LONGEST_LAG: LagCount = LagCount(Bounded::HIGHEST);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SwingLag {
    Counting(LagCount),
    Passed,
}

bounded_quantity! {
    pub struct SwishRuns(Bounded<u8, 0, LAST_SWISH_RUN>) as u8;
}

impl SwishRuns {
    fn tick(&mut self, pace: SwingPace) -> Option<EffectOffer> {
        match pace {
            SwingPace::Whip if self.0 == Bounded::HIGHEST => {
                self.0 = Bounded::LOWEST;
                Some(EffectOffer::usual(CueId::TailSwish))
            }
            SwingPace::Whip => {
                self.0 = self.0.saturating_successor();
                None
            }
            SwingPace::Slow | SwingPace::Quick => {
                self.0 = Bounded::LOWEST;
                None
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TailStretch {
    Growing,
    Restoring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TailSwing {
    Swinging,
    Holding,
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
    type Error = ActorContentError;

    fn try_from(value: TailAngle) -> Result<Self, Self::Error> {
        Self::new(value).ok_or(ActorContentError::TailMark)
    }
}

impl TailMark {
    #[must_use]
    pub fn new(angle: TailAngle) -> Option<Self> {
        let TailAngle(mark) = angle;
        if TailAim::is_valid_mark(mark) {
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
            segments: LIMITS
                .map(|limits| TailSegment::loose(limits, next_loose_angle(&mut angle), position)),
        }
    }

    #[must_use]
    pub fn places(&self) -> [Pair<Px>; TAIL_SEGMENTS] {
        self.segments.each_ref().map(|segment| segment.place)
    }

    pub(crate) fn run(
        &mut self,
        curl: TailCurl,
        aim: TailAim,
        samus: Option<&SamusTarget>,
    ) -> Option<EffectOffer> {
        let swish = self.swish.tick(self.pace);
        let motion = if aim.phase == RidleyPhase::GETAWAY_START {
            TailMotion::Carry
        } else {
            self.update_aim(aim, samus);
            TailMotion::Swing
        };
        let mut walk = TailWalk {
            motion,
            curl,
            pace: self.pace,
            mark: self.mark,
            parent: place_at_rest(aim.origin),
            joint: TailJoint::Root,
            passed_way: None,
        };
        for (segment, limits) in self.segments.iter_mut().zip(LIMITS) {
            walk.step(segment, limits);
        }
        swish
    }

    fn update_aim(&mut self, aim: TailAim, samus: Option<&SamusTarget>) {
        let recovery_pace = if matches!(samus, Some(target) if target.position.x >= RECOVERY_X) {
            SwingPace::Quick
        } else {
            SwingPace::Slow
        };
        let [root, rest @ ..] = &mut self.segments;
        let TailAngle(root_angle) = root.angle;
        if root.swing == TailSwing::Holding
            && rest
                .iter()
                .all(|segment| segment.swing == TailSwing::Holding)
        {
            root.swing_again();
            self.mark = None;
            self.pace = recovery_pace;
        } else if root.swing == TailSwing::Swinging
            && rest
                .iter()
                .all(|segment| segment.swing == TailSwing::Swinging)
        {
            let mark = samus
                .and_then(|target| aim.mark(root.place, target.position))
                .filter(|&aimed| aimed < root_angle);
            self.whip_toward(mark);
        }
    }

    fn whip_toward(&mut self, aimed: Option<u16>) {
        if let Some(mark) = aimed {
            self.mark = TailMark::new(TailAngle(mark));
            self.pace = SwingPace::Whip;
        }
    }
}

enum TailJoint {
    Root,
    Segment { swing: TailSwing, angle: TailAngle },
}

enum SegmentMotion {
    Waiting,
    Swinging,
    Passes(SwingWay),
}

enum Bend {
    Apply,
    Skip,
}

enum TailMotion {
    Carry,
    Swing,
}

struct TailWalk {
    motion: TailMotion,
    curl: TailCurl,
    pace: SwingPace,
    mark: Option<TailMark>,
    parent: Pair<Px>,
    joint: TailJoint,
    passed_way: Option<SwingWay>,
}

impl TailWalk {
    fn step(&mut self, segment: &mut TailSegment, limits: SegmentLimits) {
        if let Some(way) = self.passed_way.take() {
            segment.swing_on(way);
        }
        let bend = match (&self.motion, segment.swing) {
            (TailMotion::Carry, _) => Bend::Skip,
            (TailMotion::Swing, TailSwing::Holding) => Bend::Apply,
            (TailMotion::Swing, TailSwing::Swinging) => self.advance_swing(segment),
        };
        if matches!(bend, Bend::Apply) {
            segment.bend(&self.joint);
        }
        segment.link(self.parent);
        if matches!(self.joint, TailJoint::Segment { .. }) {
            segment.resize(limits);
        }
        self.parent = segment.place;
        self.joint = TailJoint::Segment {
            swing: segment.swing,
            angle: segment.angle,
        };
    }

    fn advance_swing(&mut self, segment: &mut TailSegment) -> Bend {
        match segment.motion(self.curl, self.pace) {
            SegmentMotion::Waiting => Bend::Skip,
            SegmentMotion::Swinging => segment.swing(self.pace, self.mark, &self.joint),
            SegmentMotion::Passes(way) => {
                self.passed_way = Some(way);
                segment.swing(self.pace, self.mark, &self.joint)
            }
        }
    }
}

const fn next_loose_angle(angle: &mut TailAngle) -> TailAngle {
    let shifted = angle.shifted(INITIAL_ANGLE_STEP);
    core::mem::replace(angle, shifted)
}

impl TailSegment {
    fn loose(limits: SegmentLimits, angle: TailAngle, position: Pair<Px>) -> Self {
        Self {
            swing: TailSwing::Swinging,
            lag: SwingLag::Counting(LagCount(Bounded::constant::<INITIAL_LAG>())),
            way: SwingWay::Ahead,
            angle,
            length: limits.rest,
            stretch: TailStretch::Restoring,
            offset: Pair { x: 0, y: 0 },
            place: place_at_rest(position),
        }
    }

    const fn swing_again(&mut self) {
        self.swing = TailSwing::Swinging;
    }

    const fn swing_on(&mut self, way: SwingWay) {
        self.swing = TailSwing::Swinging;
        self.way = way;
    }

    fn motion(&mut self, curl: TailCurl, pace: SwingPace) -> SegmentMotion {
        match self.lag {
            SwingLag::Passed => SegmentMotion::Swinging,
            SwingLag::Counting(count) => self.count_lag(count, curl, pace),
        }
    }

    fn count_lag(&mut self, count: LagCount, curl: TailCurl, pace: SwingPace) -> SegmentMotion {
        if count.get() < curl.get() {
            let next = LagCount::new(count.get().saturating_add(pace.units()));
            self.lag = SwingLag::Counting(next.unwrap_or(LONGEST_LAG));
            SegmentMotion::Waiting
        } else {
            self.lag = SwingLag::Passed;
            SegmentMotion::Passes(self.way)
        }
    }

    fn swing(&mut self, pace: SwingPace, mark: Option<TailMark>, joint: &TailJoint) -> Bend {
        let units = i16::from(pace.units());
        if self.way == SwingWay::Back {
            let next = self.angle.shifted(units);
            self.swing_back(next);
            Bend::Apply
        } else {
            self.swing_ahead(units, mark, joint)
        }
    }

    const fn swing_ahead(&mut self, units: i16, mark: Option<TailMark>, joint: &TailJoint) -> Bend {
        let limit = match mark {
            Some(target) => {
                self.stretch = TailStretch::Growing;
                target.angle()
            }
            None => FORWARD_LIMIT,
        };
        let next = self.angle.shifted_back(units);
        if next.shifted(-1).offset_from(limit) >= 0 {
            self.angle = next;
            Bend::Apply
        } else {
            self.finish_swing(mark, limit, joint)
        }
    }

    const fn finish_swing(
        &mut self,
        mark: Option<TailMark>,
        limit: TailAngle,
        joint: &TailJoint,
    ) -> Bend {
        self.way = SwingWay::Back;
        if mark.is_some()
            && !matches!(
                joint,
                TailJoint::Segment {
                    swing: TailSwing::Swinging,
                    ..
                }
            )
        {
            self.angle = limit;
            self.swing = TailSwing::Holding;
            self.lag = SwingLag::Counting(LagCount(Bounded::LOWEST));
            Bend::Skip
        } else {
            self.angle = FORWARD_LIMIT;
            Bend::Apply
        }
    }

    const fn swing_back(&mut self, next: TailAngle) {
        if next.offset_from(BACK_LIMIT) < 0 {
            self.angle = next;
        } else {
            self.way = SwingWay::Ahead;
            self.angle = BACK_LIMIT;
        }
    }

    fn bend(&mut self, joint: &TailJoint) {
        let angle = match joint {
            TailJoint::Root => self.angle,
            TailJoint::Segment {
                angle: TailAngle(parent_angle),
                ..
            } => self.angle.shifted(parent_angle.cast_signed()),
        };
        self.offset = Pair {
            x: projected(angle, self.length),
            y: projected(angle.shifted(QUARTER_TURN.cast_signed()), self.length),
        };
    }

    const fn link(&mut self, parent: Pair<Px>) {
        self.place = parent.shifted(self.offset);
    }

    fn resize(&mut self, limits: SegmentLimits) {
        let length = self.length.subpixels();
        match self.stretch {
            TailStretch::Restoring => self.restore(length, limits.rest),
            TailStretch::Growing => self.grow(length, limits.cap),
        }
    }

    fn restore(&mut self, length: u16, rest: TailLength) {
        if self.length > rest {
            self.length = TailLength(Bounded::clamped(length.saturating_sub(SHRINKAGE)));
        }
    }

    fn grow(&mut self, length: u16, cap: TailLength) {
        if length > STRETCH_THRESHOLD {
            self.stretch = TailStretch::Restoring;
        }
        self.length = TailLength(Bounded::clamped(length.saturating_add(GROWTH))).min(cap);
    }
}

fn projected(TailAngle(angle): TailAngle, length: TailLength) -> i16 {
    let pixels = i32::from(length.subpixels() / PIXEL);
    let [phase_byte, _] = angle.to_le_bytes();
    let offset = i32::from(PlaneAngle(phase_byte).sine())
        .saturating_mul(pixels)
        .div_euclid(i32::from(PIXEL));
    let [low, high, ..] = offset
        .clamp(i32::from(i16::MIN), i32::from(i16::MAX))
        .to_le_bytes();
    i16::from_le_bytes([low, high])
}
