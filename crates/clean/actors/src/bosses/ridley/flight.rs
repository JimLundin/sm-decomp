use crate::bosses::ridley::phase::AFTER_FIRST_COAST;
use crate::bosses::ridley::waking::RemainingTurns;
use core::cmp::Ordering;
use core::num::Wrapping;

use types::bounded::Bounded;
use types::bounded_quantity;
use types::{Pair, Px, is_pixel_below, pixel_displacement, pixel_distance, shifted_pixel};

use crate::bosses::ridley::phase::{Attack, FlightPhase, RidleyPhase};
use crate::population::stage::{Shake, ShakeLayers, ShakeMotion, ShakeStart};

pub type Speed = Wrapping<i16>;

pub(super) const STILL: Pair<Speed> = Pair {
    x: Wrapping(0),
    y: Wrapping(0),
};

const SLOWING: Speed = Wrapping(20);
const HOVERS_ABOVE: Px = Wrapping(80);

pub const HIS_POINT: Pair<Px> = Pair {
    x: Wrapping(192),
    y: Wrapping(100),
};
const NEAR_HIS_POINT: u16 = 16;
const SAMUS_ENERGY_LIMIT: u16 = 30;
const HIS_HITS_LIMIT: u16 = 100;
const PATIENCE: u16 = 124;
const ATTACK_ROLLS: u16 = 16;
const FIRST_LUNGE: u16 = 4;
const LAST_LUNGE: u16 = 8;
const FIRST_SWOOP: u16 = 10;
const LAST_SWOOP: u16 = 14;

const PULL_DIVISOR: u16 = 16;
const TOP_SPEED: Speed = Wrapping(1280);
const PULLS_MOVING_AWAY: Speed = Wrapping(3);
const PULLS_TO_TURN: Speed = Wrapping(2);

const SHAKING_SPEED: u16 = 640;
const WALL_SHAKE: ShakeStart = ShakeStart {
    shake: Shake {
        strength: types::quake::QuakeSize::LARGE,
        length: 12,
    },
    layers: ShakeLayers::Back,
    motion: ShakeMotion::Sideways,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    Bottom,
    Left,
    Right,
    Top,
}

struct Span {
    least: i16,
    short: Bound,
    most: i16,
    past: Bound,
}

const ROOM: Pair<Span> = Pair {
    x: Span {
        least: 40,
        short: Bound::Left,
        most: 224,
        past: Bound::Right,
    },
    y: Span {
        least: -32,
        short: Bound::Top,
        most: 176,
        past: Bound::Bottom,
    },
};

bounded_quantity! {
    pub struct HoverRuns(Bounded<u8, 0, { PATIENCE - 1 }>) as u8;
}

impl HoverRuns {
    pub const NONE: Self = Self(Bounded::LOWEST);

    const fn one_more(self) -> Option<Self> {
        Self::new(self.get().saturating_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fight {
    pub samus_energy: u16,
    pub hits_taken: u16,
}

pub(super) struct HoverInputs {
    pub position: Pair<Px>,
    pub speed: Pair<Speed>,
    pub hover_runs: HoverRuns,
    pub random: u16,
}

impl Fight {
    pub(super) fn hover_rule(self, inputs: &HoverInputs) -> Ruled {
        match self.hits_taken {
            HIS_HITS_LIMIT.. => Ruled::FakeHandoff,
            _ => match self.samus_energy {
                ..SAMUS_ENERGY_LIMIT => Ruled::PullAway,
                _ => Ruled::FliesOn(inputs.steered()),
            },
        }
    }
}

pub(super) struct Steered {
    pub phase: RidleyPhase,
    pub speed: Pair<Speed>,
    pub hover_runs: HoverRuns,
}

impl Steered {
    pub(super) const fn flying(
        phase: FlightPhase,
        speed: Pair<Speed>,
        hover_runs: HoverRuns,
    ) -> Self {
        Self {
            phase: RidleyPhase::InFlight(phase),
            speed,
            hover_runs,
        }
    }
}

pub(super) enum Ruled {
    FliesOn(Steered),
    PullAway,
    FakeHandoff,
}

pub(super) fn slowed(y: Px, speed: Pair<Speed>, hover_runs: HoverRuns) -> Steered {
    let next_speed = Pair {
        y: speed.y + SLOWING,
        ..speed
    };
    let phase = if is_before_edge(y, HOVERS_ABOVE) {
        FlightPhase::Hovering
    } else {
        FlightPhase::Slowing
    };
    Steered::flying(phase, next_speed, hover_runs)
}

impl HoverInputs {
    fn steered(&self) -> Steered {
        let &Self {
            position,
            speed,
            hover_runs,
            random,
        } = self;
        let pulled_speed = pulled_to(position, HIS_POINT, speed, PULL_DIVISOR);
        let hovers_on = if is_near_hover(position) {
            None
        } else {
            hover_runs.one_more()
        };
        let Some(remaining_hovers) = hovers_on else {
            return Steered {
                phase: RidleyPhase::Attacking(attack(random)),
                speed: pulled_speed,
                hover_runs: HoverRuns::NONE,
            };
        };
        Steered::flying(FlightPhase::Hovering, pulled_speed, remaining_hovers)
    }
}

const fn is_near_hover(position: Pair<Px>) -> bool {
    pixel_distance(position.x, HIS_POINT.x) <= NEAR_HIS_POINT
        && pixel_distance(position.y, HIS_POINT.y) <= NEAR_HIS_POINT
}

const fn attack(random: u16) -> Attack {
    match random % ATTACK_ROLLS {
        FIRST_LUNGE..=LAST_LUNGE => Attack::Lunge,
        FIRST_SWOOP..=LAST_SWOOP => Attack::Swoop,
        _ => Attack::Fireballs,
    }
}

const RETREAT_POINT: Pair<Px> = Pair {
    x: Wrapping(192),
    y: RETREAT_HEIGHT,
};
const RETREAT_Y: i16 = -128;
const RETREAT_HEIGHT: Px = Wrapping(RETREAT_Y.cast_unsigned());
const RETREAT_DIVISOR: u16 = 15;
const RETREAT_CEILING: i16 = -192;

impl Steered {
    pub(crate) fn pulls_away(
        position: Pair<Px>,
        speed: Pair<Speed>,
        hover_runs: HoverRuns,
    ) -> Self {
        Self {
            phase: if is_before_edge(position.y, RETREAT_POINT.y) {
                RidleyPhase::CoastingAbove(RemainingTurns::FULL)
            } else {
                RidleyPhase::Retreating
            },
            speed: pulled_to(position, RETREAT_POINT, speed, RETREAT_DIVISOR),
            hover_runs,
        }
    }

    pub(crate) const fn coasts(
        runs: RemainingTurns<AFTER_FIRST_COAST>,
        speed: Pair<Speed>,
        hover_runs: HoverRuns,
    ) -> Self {
        let Some(remaining) = runs.counted_down() else {
            return Self {
                phase: RidleyPhase::GETAWAY_START,
                speed: STILL,
                hover_runs,
            };
        };
        Self {
            phase: RidleyPhase::CoastingAbove(remaining),
            speed,
            hover_runs,
        }
    }
}

fn pulled_to(position: Pair<Px>, point: Pair<Px>, speed: Pair<Speed>, divisor: u16) -> Pair<Speed> {
    Pair {
        x: pulled(position.x, point.x, speed.x, divisor),
        y: pulled(position.y, point.y, speed.y, divisor),
    }
}

#[derive(Clone, Copy)]
enum PointLies {
    Ahead,
    Behind,
}

impl PointLies {
    const fn of(displacement: i16) -> Option<Self> {
        match displacement {
            0 => None,
            ..0 => Some(Self::Ahead),
            _ => Some(Self::Behind),
        }
    }

    fn odd_unit(self, p: Px, q: Px) -> Speed {
        match (self, p.cmp(&q)) {
            (Self::Ahead, Ordering::Equal | Ordering::Greater) | (Self::Behind, Ordering::Less) => {
                Wrapping(1)
            }
            (Self::Ahead | Self::Behind, _) => Wrapping(0),
        }
    }

    const fn is_along_travel(self, Wrapping(speed): Speed) -> bool {
        match self {
            Self::Ahead => speed >= 0,
            Self::Behind => speed < 0,
        }
    }

    fn toward(self, speed: Speed, units: Speed) -> Speed {
        match self {
            Self::Ahead => speed + units,
            Self::Behind => speed - units,
        }
    }
}

fn pulled(p: Px, q: Px, v: Speed, divisor: u16) -> Speed {
    let displacement = pixel_displacement(p, q);
    let Some(lies) = PointLies::of(displacement) else {
        return v;
    };
    let d = Wrapping(
        displacement
            .unsigned_abs()
            .checked_div(divisor)
            .unwrap_or(1)
            .max(1)
            .cast_signed(),
    );
    let odd = lies.odd_unit(p, q);
    let speed = if lies.is_along_travel(v) {
        lies.toward(v, d + odd)
    } else {
        let turn_bonus = if lies.is_along_travel(lies.toward(v, d * PULLS_TO_TURN + odd)) {
            Wrapping(1)
        } else {
            Wrapping(0)
        };
        lies.toward(v, d * PULLS_MOVING_AWAY + odd + turn_bonus)
    };
    if lies.is_along_travel(lies.toward(speed, -TOP_SPEED)) {
        lies.toward(Wrapping(0), TOP_SPEED)
    } else {
        speed
    }
}

pub(super) const fn is_before_edge(at: Px, edge: Px) -> bool {
    is_pixel_below(at, edge)
}

struct AxisMove {
    whole: Px,
    fraction: u8,
    speed: Speed,
    bound: Option<Bound>,
}

impl Span {
    fn moved(&self, whole: Px, fraction: u8, speed: Speed) -> AxisMove {
        const MAX_FRACTION: u16 = u16::from_le_bytes([u8::MAX, 0]);
        let Wrapping(step) = speed;
        let [whole_step, fraction_step] = step.to_be_bytes();
        let low = Bounded::<u16, 0, MAX_FRACTION>::from_byte(fraction);
        let sum = low.add_with_overflow(Bounded::from_byte(fraction_step));
        let [_, next_fraction] = sum.value.get().to_be_bytes();
        let pixel_step =
            i16::from(i8::from_be_bytes([whole_step])).strict_add(sum.carry.bit().cast_signed());
        let next_whole = shifted_pixel(whole, pixel_step);
        let stopped = |at: i16, bound: Bound| AxisMove {
            whole: Wrapping(at.cast_unsigned()),
            fraction: next_fraction,
            speed: Wrapping(0),
            bound: Some(bound),
        };
        if is_before_edge(next_whole, Wrapping(self.least.cast_unsigned())) {
            stopped(self.least, self.short)
        } else if !is_before_edge(next_whole, Wrapping(self.most.cast_unsigned())) {
            stopped(self.most, self.past)
        } else {
            AxisMove {
                whole: next_whole,
                fraction: next_fraction,
                speed,
                bound: None,
            }
        }
    }
}

pub(super) struct Moved {
    pub position: Pair<Px>,
    pub fraction: Pair<u8>,
    pub speed: Pair<Speed>,
    pub bound: Option<Bound>,
    pub shake: Option<ShakeStart>,
}

pub(super) fn flown(position: Pair<Px>, fraction: Pair<u8>, steered: &Steered) -> Moved {
    let speed = steered.speed;
    let ceiling = if matches!(
        steered.phase,
        RidleyPhase::Retreating | RidleyPhase::CoastingAbove(_) | RidleyPhase::GETAWAY_START
    ) {
        RETREAT_CEILING
    } else {
        ROOM.y.least
    };
    let x = ROOM.x.moved(position.x, fraction.x, speed.x);
    let room_height = ROOM.y;
    let y = Span {
        least: ceiling,
        ..room_height
    }
    .moved(position.y, fraction.y, speed.y);
    let peak_speed = fastest(speed);
    Moved {
        position: Pair {
            x: x.whole,
            y: y.whole,
        },
        fraction: Pair {
            x: x.fraction,
            y: y.fraction,
        },
        speed: Pair {
            x: x.speed,
            y: y.speed,
        },
        bound: y.bound.or(x.bound),
        shake: if peak_speed >= SHAKING_SPEED && x.bound == Some(Bound::Left) {
            Some(WALL_SHAKE)
        } else {
            None
        },
    }
}

fn fastest(
    Pair {
        x: Wrapping(across),
        y: Wrapping(down),
    }: Pair<Speed>,
) -> u16 {
    across.unsigned_abs().max(down.unsigned_abs())
}
