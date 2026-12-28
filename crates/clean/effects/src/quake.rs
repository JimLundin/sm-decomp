use core::num;

use serde::{Deserialize, Serialize};
use types::Pair;
use types::bounded::add_words;
pub use types::quake::{
    ActorShake, QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize,
};

const SWING_CYCLE: u16 = 4;
const FRAMES_EACH_WAY: u16 = 2;

pub const ACTOR_SHAKE_FRAMES: u16 = 2;

pub type Offset = Pair<i16>;

pub const NO_OFFSET: Offset = Pair { x: 0, y: 0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuakePhase(pub u16);

impl QuakePhase {
    #[must_use]
    pub const fn advanced(self) -> Self {
        let Self(phase) = self;
        Self(add_words(phase, 1).value.get())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shake {
    pub kind: QuakeKind,
    pub remaining: num::NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub phase: QuakePhase,
    pub shake: Option<Shake>,
}

impl State {
    #[must_use]
    pub const fn remaining(&self) -> QuakeDuration {
        match self.shake {
            Some(shake) => QuakeDuration(shake.remaining.get()),
            None => QuakeDuration(0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opportunity {
    Ordinary,
    Absent,
    Unestablished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Time {
    Running,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShakeOrder {
    Start {
        kind: QuakeKind,
        frames: QuakeDuration,
    },
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects {
    pub front: Offset,
    pub back: Offset,
    pub actor_shake: ActorShake,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum Outcome {
    Updated(Effects),
    NoOpportunity,
    Unsupported,
}

pub const fn start_or_stop(state: &mut State, order: ShakeOrder) {
    state.follow(order);
}

impl State {
    const fn follow(&mut self, order: ShakeOrder) {
        self.shake = match order {
            ShakeOrder::Start {
                kind,
                frames: QuakeDuration(frames),
            } => match num::NonZeroU16::new(frames) {
                Some(remaining) => Some(Shake { kind, remaining }),
                None => None,
            },
            ShakeOrder::Stop => None,
        };
    }

    fn advance(&mut self, time: Time) {
        self.phase = self.phase.advanced();
        self.shake = match time {
            Time::Running => self.shake.and_then(counted_down),
            Time::Held => self.shake,
        };
    }
}

#[must_use]
pub fn drawn_offset(state: State, time: Time) -> Offset {
    let Some(shake) = felt_shake(state.shake, time) else {
        return NO_OFFSET;
    };
    reached(shake.kind.reach).actors.offset(sway(shake))
}

pub fn step(state: &mut State, opportunity: Opportunity, time: Time) -> Outcome {
    match opportunity {
        Opportunity::Ordinary => Outcome::Updated(update(state, time)),
        Opportunity::Absent => Outcome::NoOpportunity,
        Opportunity::Unestablished => Outcome::Unsupported,
    }
}

fn update(state: &mut State, time: Time) -> Effects {
    let effects = effects(felt_shake(state.shake, time));
    state.advance(time);
    effects
}

const fn counted_down(shake: Shake) -> Option<Shake> {
    match num::NonZeroU16::new(shake.remaining.get().saturating_sub(1)) {
        Some(remaining) => Some(Shake {
            kind: shake.kind,
            remaining,
        }),
        None => None,
    }
}

const fn felt_shake(shake: Option<Shake>, time: Time) -> Option<Shake> {
    match time {
        Time::Running => shake,
        Time::Held => None,
    }
}

fn effects(felt: Option<Shake>) -> Effects {
    let Some(shake) = felt else {
        return Effects {
            front: NO_OFFSET,
            back: NO_OFFSET,
            actor_shake: ActorShake::Unasked,
        };
    };
    let reached = reached(shake.kind.reach);
    let sway = sway(shake);
    Effects {
        front: reached.front.offset(sway),
        back: reached.back.offset(sway),
        actor_shake: match reached.actors {
            Part::Shaken => ActorShake::Asked,
            Part::Still => ActorShake::Unasked,
        },
    }
}

#[derive(Clone, Copy)]
enum Part {
    Shaken,
    Still,
}

impl Part {
    const fn offset(self, sway: Offset) -> Offset {
        match self {
            Self::Shaken => sway,
            Self::Still => NO_OFFSET,
        }
    }
}

struct Reached {
    front: Part,
    back: Part,
    actors: Part,
}

const fn reached(reach: QuakeReach) -> Reached {
    match reach {
        QuakeReach::Whole => Reached {
            front: Part::Shaken,
            back: Part::Shaken,
            actors: Part::Shaken,
        },
        QuakeReach::Scenery => Reached {
            front: Part::Shaken,
            back: Part::Shaken,
            actors: Part::Still,
        },
        QuakeReach::Front => Reached {
            front: Part::Shaken,
            back: Part::Still,
            actors: Part::Still,
        },
        QuakeReach::Back => Reached {
            front: Part::Still,
            back: Part::Shaken,
            actors: Part::Shaken,
        },
    }
}

#[derive(Clone, Copy)]
enum Axis {
    Moved,
    Unmoved,
}

const fn axes(direction: QuakeDirection) -> Pair<Axis> {
    match direction {
        QuakeDirection::Diagonal => Pair {
            x: Axis::Moved,
            y: Axis::Moved,
        },
        QuakeDirection::Sideways => Pair {
            x: Axis::Moved,
            y: Axis::Unmoved,
        },
        QuakeDirection::UpAndDown => Pair {
            x: Axis::Unmoved,
            y: Axis::Moved,
        },
    }
}

impl Axis {
    const fn offset(self, step: i16) -> i16 {
        match self {
            Self::Moved => step,
            Self::Unmoved => 0,
        }
    }
}

fn sway(shake: Shake) -> Offset {
    let size = i16::from(shake.kind.size.pixels());
    let step = if shake.remaining.get() % SWING_CYCLE < FRAMES_EACH_WAY {
        size
    } else {
        size.wrapping_neg()
    };
    let axes = axes(shake.kind.direction);
    Pair {
        x: axes.x.offset(step),
        y: axes.y.offset(step),
    }
}
