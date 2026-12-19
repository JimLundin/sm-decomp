use core::num;

use crate::bosses::ridley::getaway::progress::{FlybyBeats, GetawayState};
use sound::{MusicChange, MusicDelay, MusicRequest, MusicTrack};

use crate::bosses::ridley::roar::{RidleyLook, RoarFigure};
use crate::bosses::ridley::wait::RidleyWait;
use crate::bosses::ridley::waking::{
    BodyColours, EyeColours, ReadyWait, RemainingTurns, RidleyContent, RoarWait,
};
use crate::population::rules::Rules;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RidleyPassage {
    Clear,
    UnderWay,
}

impl From<bool> for RidleyPassage {
    fn from(under_way: bool) -> Self {
        if under_way {
            Self::UnderWay
        } else {
            Self::Clear
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FlightPhase {
    Hovering,
    Rising,
    Slowing,
    TakingOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Attack {
    Fireballs,
    Lunge,
    Swoop,
}

const AFTER_FIRST_COAST: u8 = 63;

pub type CoastRuns = RemainingTurns<AFTER_FIRST_COAST>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RidleyPhase {
    Attacking(Attack),
    Awake,
    BodyFading { sets: u16, runs: u8 },
    EyeFading { steps: num::NonZeroU16 },
    Retreating,
    CoastingAbove(CoastRuns),
    Getaway(GetawayState),
    FakeRetreat,
    Holding,
    InFlight(FlightPhase),
    ReadyToRoar { wait: ReadyWait },
    Roaring { wait: RoarWait, figure: RoarFigure },
    Waiting { wait: RidleyWait },
}

const BODY_FADES_IN: MusicRequest = MusicRequest {
    change: MusicChange::Track(MusicTrack::STATION_THEME),
    delay: MusicDelay::Usual,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoarSound;

impl RoarSound {
    pub const QUEUE_LIMIT: u8 = 6;
}

pub(super) struct PhaseRun {
    pub phase: RidleyPhase,
    pub look: RidleyLook,
    pub eye: Option<EyeColours>,
    pub body: Option<BodyColours>,
    pub music: Option<MusicRequest>,
    pub roar: Option<RoarSound>,
}

impl PhaseRun {
    const fn at_rest(phase: RidleyPhase) -> Self {
        Self {
            phase,
            look: RidleyLook::Rest,
            eye: None,
            body: None,
            music: None,
            roar: None,
        }
    }
}

pub(super) enum PhaseStep {
    Waking(PhaseRun),
    TakesOff,
    Flies(FlightPhase),
    PullsAway,
    Coasts(CoastRuns),
    Flyby(GetawayState),
    HandedOver,
}

impl RidleyPhase {
    #[must_use]
    pub const fn warning_ready(self) -> bool {
        matches!(self, Self::Getaway(GetawayState::WarningReady))
    }

    pub const GETAWAY_START: Self = Self::Getaway(GetawayState::GetawayReady(FlybyBeats::START));

    #[must_use]
    pub const fn tangible(self) -> bool {
        matches!(
            self,
            Self::ReadyToRoar { .. }
                | Self::Roaring { .. }
                | Self::InFlight(_)
                | Self::Attacking(_)
                | Self::Retreating
                | Self::CoastingAbove(_)
                | Self::Getaway(GetawayState::GetawayReady(_))
        )
    }

    #[must_use]
    pub const fn moving(self) -> bool {
        matches!(
            self,
            Self::BodyFading { .. }
                | Self::ReadyToRoar { .. }
                | Self::Roaring { .. }
                | Self::InFlight(_)
                | Self::Attacking(_)
                | Self::Retreating
                | Self::CoastingAbove(_)
                | Self::Getaway(GetawayState::GetawayReady(_))
                | Self::FakeRetreat
        )
    }

    #[must_use]
    pub const fn tail_at_rest(self) -> bool {
        matches!(
            self,
            Self::BodyFading { .. } | Self::ReadyToRoar { .. } | Self::Roaring { .. }
        )
    }

    #[must_use]
    pub const fn roaring(self) -> bool {
        matches!(self, Self::Roaring { figure, .. } if figure.roaring())
    }

    pub(super) fn run(
        self,
        passage: RidleyPassage,
        content: &RidleyContent,
        rules: &Rules,
    ) -> PhaseStep {
        let waking = match self {
            Self::Holding if passage == RidleyPassage::UnderWay => PhaseRun::at_rest(Self::Holding),
            Self::Holding => PhaseRun::at_rest(Self::Waiting {
                wait: rules.wake.first_count(),
            }),
            Self::Waiting { wait } => PhaseRun::at_rest(wait_for_wake(wait)),
            Self::Awake => eye_step(0, content),
            Self::EyeFading { steps } => eye_step(steps.get(), content),
            Self::BodyFading { sets, runs } => body_step(sets, runs, content, rules),
            Self::ReadyToRoar { wait } => PhaseRun::at_rest(wait_for_roar(wait)),
            Self::Roaring { wait, figure } => return roar_step(wait, figure),
            Self::InFlight(flight) => return PhaseStep::Flies(flight),
            Self::Retreating => return PhaseStep::PullsAway,
            Self::CoastingAbove(runs) => return PhaseStep::Coasts(runs),
            Self::Getaway(state) => return PhaseStep::Flyby(state),
            Self::Attacking(_) | Self::FakeRetreat => return PhaseStep::HandedOver,
        };
        PhaseStep::Waking(waking)
    }
}

const fn wait_for_wake(wait: RidleyWait) -> RidleyPhase {
    let Some(wait) = wait.counted_down() else {
        return RidleyPhase::Awake;
    };
    RidleyPhase::Waiting { wait }
}

const fn wait_for_roar(wait: ReadyWait) -> RidleyPhase {
    let Some(wait) = wait.counted_down() else {
        return RidleyPhase::Roaring {
            wait: RoarWait::FULL,
            figure: RoarFigure::START,
        };
    };
    RidleyPhase::ReadyToRoar { wait }
}

fn eye_step(shown: u16, content: &RidleyContent) -> PhaseRun {
    let Some(colours) = content.eye_steps.get(shown) else {
        return PhaseRun::at_rest(RidleyPhase::BodyFading { sets: 0, runs: 0 });
    };
    PhaseRun {
        eye: Some(colours),
        ..PhaseRun::at_rest(RidleyPhase::EyeFading {
            steps: num::NonZeroU16::MIN.saturating_add(shown),
        })
    }
}

fn body_step(sets: u16, runs: u8, content: &RidleyContent, rules: &Rules) -> PhaseRun {
    let runs = runs.saturating_add(1);
    if runs < rules.pace.get() {
        return PhaseRun::at_rest(RidleyPhase::BodyFading { sets, runs });
    }
    let next = sets.saturating_add(1);
    if usize::from(next) < content.body_sets.count() {
        PhaseRun {
            body: content.body_sets.get(sets),
            ..PhaseRun::at_rest(RidleyPhase::BodyFading {
                sets: next,
                runs: 0,
            })
        }
    } else {
        PhaseRun {
            body: Some(content.body_sets.last()),
            music: Some(BODY_FADES_IN),
            ..PhaseRun::at_rest(RidleyPhase::ReadyToRoar {
                wait: ReadyWait::FULL,
            })
        }
    }
}

fn roar_step(wait: RoarWait, figure: RoarFigure) -> PhaseStep {
    let Some(wait) = wait.counted_down() else {
        return PhaseStep::TakesOff;
    };
    let figure = figure.ran();
    let roar = if figure.heard() {
        Some(RoarSound)
    } else {
        None
    };
    PhaseStep::Waking(PhaseRun {
        look: figure.look(),
        roar,
        ..PhaseRun::at_rest(RidleyPhase::Roaring { wait, figure })
    })
}
