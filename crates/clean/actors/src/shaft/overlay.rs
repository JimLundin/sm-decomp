use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOffer};
use types::program::clip::{self, Clip};
use types::program::{At, Cursor, Frames, Program, Step, StepIndex};
use types::{Pair, Px, bounded_end_steps, bounded_quantity};

use crate::clock::{ActorClock, Participation};
use crate::population::rules::Rules;
use crate::population::stage::{DoorColours, DoorOwner, Stage};
use crate::refusal::ActorContentError;
use crate::shaft::lights::{Lights, LightsInputs};
use crate::shaft::look::FigureId;

const SMOKE_LIMIT: u16 = 16_384;

const RUMBLE_LENGTH: u16 = 48;
const TURNS_BETWEEN_BURSTS: u16 = 4;
const SHOW_ROW: StepIndex = StepIndex(0);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Program<Clip<FigureId>>")]
pub struct OverlayProgram(Program<Clip<FigureId>>);

impl TryFrom<Program<Clip<FigureId>>> for OverlayProgram {
    type Error = ActorContentError;

    fn try_from(rows: Program<Clip<FigureId>>) -> Result<Self, Self::Error> {
        if matches!(rows.steps(), [Step::Show { .. }, Step::Goto(SHOW_ROW)]) {
            Ok(Self(rows))
        } else {
            Err(ActorContentError::OverlayProgram)
        }
    }
}

impl OverlayProgram {
    #[must_use]
    pub fn new(figure: FigureId, hold: Frames) -> Self {
        Self(Program(Vec::from([
            clip::show(figure, hold),
            Step::Goto(SHOW_ROW),
        ])))
    }

    #[must_use]
    pub const fn rows(&self) -> &Program<Clip<FigureId>> {
        &self.0
    }
}

bounded_quantity! {
    pub struct RumbleTurns(Bounded<u8, 0, RUMBLE_LENGTH>) as u8;
}

bounded_end_steps! {
    impl RumbleTurns {
        pub const ZERO = LOWEST;
        pub const MAX = HIGHEST;
        pub fn count_up = ONE_ABOVE;
        pub fn count_down = ONE_BELOW;
    }
}

bounded_quantity! {
    pub struct BurstWait(Bounded<u8, 0, TURNS_BETWEEN_BURSTS>) as u8;
}

bounded_end_steps! {
    impl BurstWait {
        pub const ZERO = LOWEST;
        pub const MAX = HIGHEST;
        pub fn count_up = ONE_ABOVE;
        pub fn count_down = ONE_BELOW;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BurstPoint {
    First,
    Second,
    Third,
    Fourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShaftOverlayPhase {
    Opening,
    Rumbling {
        remaining: RumbleTurns,
        wait: BurstWait,
        point: BurstPoint,
    },
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftOverlay {
    pub clock: ActorClock,
    pub anchor: Pair<Px>,
    pub phase: ShaftOverlayPhase,
    pub picture: Option<Cursor>,
}

impl ShaftOverlay {
    #[must_use]
    pub fn is_admitted_by(&self, program: &OverlayProgram) -> bool {
        let Some(cursor) = self.picture else {
            return self.phase == ShaftOverlayPhase::Hidden;
        };
        self.phase != ShaftOverlayPhase::Hidden
            && clip::can_admit(cursor, program.rows())
            && (matches!(cursor.at, At::On(_))
                || (self.phase == ShaftOverlayPhase::Opening && self.clock == ActorClock::PLACED))
    }

    #[must_use]
    pub fn figure(self, program: &OverlayProgram) -> Option<OverlayFigure> {
        if self.is_admitted_by(program) {
            Some(OverlayFigure {
                figure: program.rows().showing(self.picture?).copied()?,
                anchor: self.anchor,
            })
        } else {
            None
        }
    }

    fn enter(&mut self, phase: ShaftOverlayPhase, program: &OverlayProgram) {
        self.phase = phase;
        self.advance_picture(program);
    }

    fn advance_picture(&mut self, program: &OverlayProgram) {
        self.picture = match self.phase {
            ShaftOverlayPhase::Hidden => None,
            ShaftOverlayPhase::Opening | ShaftOverlayPhase::Rumbling { .. } => self
                .picture
                .and_then(|cursor| clip::run(cursor, program.rows()).after),
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlaySpriteUpload {
    Queued,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayPlacement {
    pub overlay: ShaftOverlay,
    pub upload: OverlaySpriteUpload,
    pub door_colours: DoorColours,
}

#[must_use]
pub const fn place_shaft_overlay(stage: Stage, anchor: Pair<Px>) -> OverlayPlacement {
    OverlayPlacement {
        overlay: ShaftOverlay {
            clock: ActorClock::PLACED,
            anchor,
            phase: ShaftOverlayPhase::Opening,
            picture: Some(clip::START),
        },
        upload: OverlaySpriteUpload::Queued,
        door_colours: DoorColours {
            colours: stage.door_colours(),
            over: DoorOwner::Doors,
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum RumbleParticle {
    Smoke,
    SmallExplosion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RumbleBurst {
    pub particle: RumbleParticle,
    pub centre: Pair<Px>,
    pub sound: EffectOffer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartShaftRotation {
    Requested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayFigure {
    pub figure: FigureId,
    pub anchor: Pair<Px>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverlayTurn {
    pub figure: Option<OverlayFigure>,
    pub lights: Option<Lights>,
    pub burst: Option<RumbleBurst>,
    pub start_rotation: Option<StartShaftRotation>,
}

const fn rumble_starts() -> ShaftOverlayPhase {
    ShaftOverlayPhase::Rumbling {
        remaining: RumbleTurns::MAX,
        wait: BurstWait::ZERO,
        point: BurstPoint::First,
    }
}

enum PhaseEffect {
    Lights(Lights),
    Burst(RumbleBurst),
    StartRotation,
    Quiet,
}

impl PhaseEffect {
    const fn with_figure(self, figure: Option<OverlayFigure>) -> OverlayTurn {
        let draw = OverlayTurn {
            figure,
            lights: None,
            burst: None,
            start_rotation: None,
        };
        match self {
            Self::Lights(lights) => OverlayTurn {
                lights: Some(lights),
                ..draw
            },
            Self::Burst(burst) => OverlayTurn {
                burst: Some(burst),
                ..draw
            },
            Self::StartRotation => OverlayTurn {
                start_rotation: Some(StartShaftRotation::Requested),
                ..draw
            },
            Self::Quiet => draw,
        }
    }
}

struct PhaseTurn {
    phase: ShaftOverlayPhase,
    effect: PhaseEffect,
}

const fn rumbling_on(
    remaining: RumbleTurns,
    wait: BurstWait,
    point: BurstPoint,
) -> ShaftOverlayPhase {
    ShaftOverlayPhase::Rumbling {
        remaining: remaining.count_down(),
        wait: wait.count_down(),
        point,
    }
}

fn hidden_turn(lights: LightsInputs<'_>, rules: &Rules) -> PhaseTurn {
    PhaseTurn {
        phase: ShaftOverlayPhase::Hidden,
        effect: PhaseEffect::Lights(Lights::step(lights, rules)),
    }
}

fn opening_turn(lights: LightsInputs<'_>, rules: &Rules) -> PhaseTurn {
    let effect = PhaseEffect::Lights(Lights::step(lights, rules));
    let phase = match lights.stage {
        Stage::Escape => rumble_starts(),
        Stage::Calm | Stage::Getaway => ShaftOverlayPhase::Opening,
    };
    PhaseTurn { phase, effect }
}

const fn bursting_turn(remaining: RumbleTurns, point: BurstPoint, burst: RumbleBurst) -> PhaseTurn {
    PhaseTurn {
        phase: ShaftOverlayPhase::Rumbling {
            remaining: remaining.count_down(),
            wait: BurstWait::MAX,
            point: next_point(point),
        },
        effect: PhaseEffect::Burst(burst),
    }
}

pub struct OverlayModel<'a> {
    pub program: &'a OverlayProgram,
    pub rules: Rules,
}

pub fn turn_shaft_overlay(
    overlay: &mut ShaftOverlay,
    lights: LightsInputs<'_>,
    draw_random: impl FnOnce() -> u16,
    OverlayModel { program, rules }: OverlayModel<'_>,
) -> OverlayTurn {
    overlay.clock.advance(Participation::Ran);
    let PhaseTurn { phase, effect } = match overlay.phase {
        ShaftOverlayPhase::Opening => opening_turn(lights, &rules),
        ShaftOverlayPhase::Rumbling {
            remaining: RumbleTurns::ZERO,
            ..
        } => PhaseTurn {
            phase: ShaftOverlayPhase::Hidden,
            effect: PhaseEffect::StartRotation,
        },
        ShaftOverlayPhase::Rumbling {
            remaining,
            wait: BurstWait::ZERO,
            point,
        } => bursting_turn(
            remaining,
            point,
            burst(overlay.anchor, point, draw_random()),
        ),
        ShaftOverlayPhase::Rumbling {
            remaining,
            wait,
            point,
        } => PhaseTurn {
            phase: rumbling_on(remaining, wait, point),
            effect: PhaseEffect::Quiet,
        },
        ShaftOverlayPhase::Hidden => hidden_turn(lights, &rules),
    };
    overlay.enter(phase, program);
    effect.with_figure(overlay.figure(program))
}

const fn burst(anchor: Pair<Px>, point: BurstPoint, random: u16) -> RumbleBurst {
    let offset = burst_offset(point);
    RumbleBurst {
        particle: if random < SMOKE_LIMIT {
            RumbleParticle::Smoke
        } else {
            RumbleParticle::SmallExplosion
        },
        centre: anchor.shifted(offset),
        sound: EffectOffer::usual(CueId::ShaftExplosion),
    }
}

const fn burst_offset(point: BurstPoint) -> Pair<i16> {
    match point {
        BurstPoint::First => Pair { x: 2, y: 12 },
        BurstPoint::Second => Pair { x: -2, y: 22 },
        BurstPoint::Third => Pair { x: 0, y: 4 },
        BurstPoint::Fourth => Pair { x: -4, y: -8 },
    }
}

const fn next_point(point: BurstPoint) -> BurstPoint {
    match point {
        BurstPoint::First => BurstPoint::Second,
        BurstPoint::Second => BurstPoint::Third,
        BurstPoint::Third => BurstPoint::Fourth,
        BurstPoint::Fourth => BurstPoint::First,
    }
}
