use core::num::Wrapping;

use types::{Pair, Px};

use crate::ridley_phase::{Attack, CoastRuns, FlightPhase, RidleyPhase};
use crate::station::{Shake, ShakeLayers, ShakeMotion, ShakeStart};

pub type Speed = Wrapping<i16>;

pub const STILL: Pair<Speed> = Pair {
    x: Wrapping(0),
    y: Wrapping(0),
};

const RISE_PULL: Speed = Wrapping(16);
const SLOWS_ABOVE: Px = Wrapping(112);
const SLOWING: Speed = Wrapping(20);
const HOVERS_ABOVE: Px = Wrapping(80);

pub const HIS_POINT: Pair<Px> = Pair {
    x: Wrapping(192),
    y: Wrapping(100),
};
const NEAR_HIS_POINT: u16 = 16;
const HER_ENERGY_LIMIT: u16 = 30;
const HIS_HITS_LIMIT: u16 = 100;
const PATIENCE: u8 = 124;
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
        strength: 3,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HoverRuns(u8);

impl HoverRuns {
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn new(runs: u8) -> Option<Self> {
        if runs < PATIENCE {
            Some(Self(runs))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    const fn one_more(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(runs) => Self::new(runs),
            None => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fight {
    pub her_energy: u16,
    pub hits_taken: u16,
}

impl Fight {
    fn hover_rule(self, on_hover: impl FnOnce() -> Steered) -> Ruled {
        if self.hits_taken >= HIS_HITS_LIMIT {
            Ruled::FakeHandoff
        } else if self.her_energy < HER_ENERGY_LIMIT {
            Ruled::PullAway
        } else {
            Ruled::FliesOn(on_hover())
        }
    }
}

pub struct Steered {
    pub phase: RidleyPhase,
    pub speed: Pair<Speed>,
    pub hover_runs: HoverRuns,
}

impl Steered {
    const fn flying(phase: FlightPhase, speed: Pair<Speed>, hover_runs: HoverRuns) -> Self {
        Self {
            phase: RidleyPhase::InFlight(phase),
            speed,
            hover_runs,
        }
    }
}

pub enum Ruled {
    FliesOn(Steered),
    PullAway,
    FakeHandoff,
}

impl FlightPhase {
    pub(crate) fn rule(
        self,
        position: Pair<Px>,
        speed: Pair<Speed>,
        hover_runs: HoverRuns,
        fight: Fight,
        random: u16,
    ) -> Ruled {
        match self {
            Self::TakingOff => Ruled::FliesOn(Steered::flying(Self::TakingOff, STILL, hover_runs)),
            Self::Rising => {
                let speed = Pair {
                    y: speed.y - RISE_PULL,
                    ..speed
                };
                Ruled::FliesOn(if short_of(position.y, SLOWS_ABOVE) {
                    slowed(position.y, speed, hover_runs)
                } else {
                    Steered::flying(Self::Rising, speed, hover_runs)
                })
            }
            Self::Slowing => Ruled::FliesOn(slowed(position.y, speed, hover_runs)),
            Self::Hovering => fight.hover_rule(|| hover(position, speed, hover_runs, random)),
        }
    }
}

fn slowed(y: Px, speed: Pair<Speed>, hover_runs: HoverRuns) -> Steered {
    let speed = Pair {
        y: speed.y + SLOWING,
        ..speed
    };
    let phase = if short_of(y, HOVERS_ABOVE) {
        FlightPhase::Hovering
    } else {
        FlightPhase::Slowing
    };
    Steered::flying(phase, speed, hover_runs)
}

fn hover(position: Pair<Px>, speed: Pair<Speed>, hover_runs: HoverRuns, random: u16) -> Steered {
    let speed = pulled_to(position, HIS_POINT, speed, PULL_DIVISOR);
    let hovers_on = if near_his_point(position) {
        None
    } else {
        hover_runs.one_more()
    };
    hovers_on.map_or_else(
        || Steered {
            phase: RidleyPhase::Attacking(attack(random)),
            speed,
            hover_runs: HoverRuns::NONE,
        },
        |hover_runs| Steered::flying(FlightPhase::Hovering, speed, hover_runs),
    )
}

fn near_his_point(position: Pair<Px>) -> bool {
    let near = |at: Px, point: Px| (at - point).0.cast_signed().unsigned_abs() <= NEAR_HIS_POINT;
    near(position.x, HIS_POINT.x) && near(position.y, HIS_POINT.y)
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
            phase: if short_of(position.y, RETREAT_POINT.y) {
                RidleyPhase::CoastingAbove(CoastRuns::FULL)
            } else {
                RidleyPhase::Retreating
            },
            speed: pulled_to(position, RETREAT_POINT, speed, RETREAT_DIVISOR),
            hover_runs,
        }
    }

    pub(crate) fn coasts(runs: CoastRuns, speed: Pair<Speed>, hover_runs: HoverRuns) -> Self {
        runs.counted_down().map_or(
            Self {
                phase: RidleyPhase::GETAWAY_START,
                speed: STILL,
                hover_runs,
            },
            |remaining| Self {
                phase: RidleyPhase::CoastingAbove(remaining),
                speed,
                hover_runs,
            },
        )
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
    const fn of(p: Px, q: Px) -> Option<Self> {
        match p.0.wrapping_sub(q.0).cast_signed() {
            0 => None,
            gap if gap < 0 => Some(Self::Ahead),
            _ => Some(Self::Behind),
        }
    }

    fn pull(self, p: Px, q: Px, divisor: u16) -> Speed {
        let gap = match self {
            Self::Ahead => q - p,
            Self::Behind => p - q,
        };
        Wrapping(gap.0.checked_div(divisor).unwrap_or(1).max(1).cast_signed())
    }

    fn odd_unit(self, p: Px, q: Px) -> Speed {
        let c = p.0 >= q.0;
        let odd = match self {
            Self::Ahead => c,
            Self::Behind => !c,
        };
        Wrapping(i16::from(odd))
    }

    const fn heads_to(self, speed: Speed) -> bool {
        match self {
            Self::Ahead => speed.0 >= 0,
            Self::Behind => speed.0 < 0,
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
    let Some(lies) = PointLies::of(p, q) else {
        return v;
    };
    let d = lies.pull(p, q, divisor);
    let odd = lies.odd_unit(p, q);
    let speed = if lies.heads_to(v) {
        lies.toward(v, d + odd)
    } else {
        let turns = lies.heads_to(lies.toward(v, d * PULLS_TO_TURN + odd));
        lies.toward(v, d * PULLS_MOVING_AWAY + odd + Wrapping(i16::from(turns)))
    };
    if lies.heads_to(lies.toward(speed, -TOP_SPEED)) {
        lies.toward(Wrapping(0), TOP_SPEED)
    } else {
        speed
    }
}

const fn short_of(at: Px, edge: Px) -> bool {
    at.0.wrapping_sub(edge.0).cast_signed() < 0
}

struct AxisMove {
    whole: Px,
    fraction: u8,
    speed: Speed,
    bound: Option<Bound>,
}

impl Span {
    fn moved(&self, whole: Px, fraction: u8, speed: Speed) -> AxisMove {
        let [high, low] = whole.0.to_be_bytes();
        let place = u32::from_be_bytes([0, high, low, fraction]);
        let [_, high, low, fraction] = place.wrapping_add_signed(i32::from(speed.0)).to_be_bytes();
        let whole = Wrapping(u16::from_be_bytes([high, low]));
        let stopped = |at: i16, bound: Bound| AxisMove {
            whole: Wrapping(at.cast_unsigned()),
            fraction,
            speed: Wrapping(0),
            bound: Some(bound),
        };
        if short_of(whole, Wrapping(self.least.cast_unsigned())) {
            stopped(self.least, self.short)
        } else if !short_of(whole, Wrapping(self.most.cast_unsigned())) {
            stopped(self.most, self.past)
        } else {
            AxisMove {
                whole,
                fraction,
                speed,
                bound: None,
            }
        }
    }
}

pub struct Moved {
    pub position: Pair<Px>,
    pub fraction: Pair<u8>,
    pub speed: Pair<Speed>,
    pub bound: Option<Bound>,
    pub shake: Option<ShakeStart>,
}

pub fn flown(position: Pair<Px>, fraction: Pair<u8>, steered: &Steered) -> Moved {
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
    let y = Span {
        least: ceiling,
        ..ROOM.y
    }
    .moved(position.y, fraction.y, speed.y);
    let fast = speed.x.0.unsigned_abs().max(speed.y.0.unsigned_abs()) >= SHAKING_SPEED;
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
        shake: (fast && x.bound == Some(Bound::Left)).then_some(WALL_SHAKE),
    }
}
