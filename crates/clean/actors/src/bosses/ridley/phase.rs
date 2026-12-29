use crate::bosses::ridley::waking::READY_RUNS;
use crate::bosses::ridley::waking::ROAR_RUNS;
use core::num;

use crate::bosses::ridley::getaway::progress::{FlybyBeats, GetawayState};
use sound::{MusicChange, MusicRequest, MusicTrack};

use crate::bosses::ridley::wait::RidleyWait;
use crate::bosses::ridley::waking::{BodyColours, EyeColours, RemainingTurns, RidleyContent};
use crate::population::rules::Rules;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum RidleyPassage {
    Clear,
    UnderWay,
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

pub const AFTER_FIRST_COAST: u16 = 63;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RidleyPhase {
    Attacking(Attack),
    Awake,
    BodyFading { sets: u16, runs: u8 },
    EyeFading { steps: num::NonZeroU16 },
    Retreating,
    CoastingAbove(RemainingTurns<AFTER_FIRST_COAST>),
    Getaway(GetawayState),
    FakeRetreat,
    Holding,
    InFlight(FlightPhase),
    ReadyToRoar { wait: RemainingTurns<READY_RUNS> },
    Roaring { wait: RemainingTurns<ROAR_RUNS> },
    Waiting { wait: RidleyWait },
}

const BODY_FADES_IN: MusicRequest =
    MusicRequest::usual(MusicChange::Track(MusicTrack::STATION_THEME));

pub(super) struct PhaseRun {
    pub phase: RidleyPhase,
    pub eye: Option<EyeColours>,
    pub body: Option<BodyColours>,
    pub music: Option<MusicRequest>,
}

impl PhaseRun {
    pub(super) const fn at_rest(phase: RidleyPhase) -> Self {
        Self {
            phase,
            eye: None,
            body: None,
            music: None,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum RoarTurn {
    Starts,
    Advances(RemainingTurns<ROAR_RUNS>),
}

pub(super) enum PhaseStep {
    Waking(PhaseRun),
    Roars(RoarTurn),
    TakesOff,
    Flies(FlightPhase),
    PullsAway,
    Coasts(RemainingTurns<AFTER_FIRST_COAST>),
    Flyby(GetawayState),
    HandedOver,
}

impl RidleyPhase {
    #[must_use]
    pub const fn is_warning_ready(self) -> bool {
        matches!(self, Self::Getaway(GetawayState::WarningReady))
    }

    pub const GETAWAY_START: Self = Self::Getaway(GetawayState::GetawayReady(FlybyBeats::START));

    #[must_use]
    pub const fn is_tangible(self) -> bool {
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
    pub const fn is_moving(self) -> bool {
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
    pub const fn is_tail_resting(self) -> bool {
        matches!(
            self,
            Self::BodyFading { .. } | Self::ReadyToRoar { .. } | Self::Roaring { .. }
        )
    }

    pub(super) fn run(
        self,
        passage: RidleyPassage,
        content: &RidleyContent,
        rules: &Rules,
    ) -> PhaseStep {
        match self {
            Self::Holding => {
                let next = match passage {
                    RidleyPassage::Clear => Self::Waiting {
                        wait: rules.wake.first_count(),
                    },
                    RidleyPassage::UnderWay => Self::Holding,
                };
                PhaseStep::Waking(PhaseRun::at_rest(next))
            }
            Self::Waiting { wait } => PhaseStep::Waking(PhaseRun::at_rest(wait_for_wake(wait))),
            Self::Awake => PhaseStep::Waking(eye_step(0, content)),
            Self::EyeFading { steps } => PhaseStep::Waking(eye_step(steps.get(), content)),
            Self::BodyFading { sets, runs } => {
                PhaseStep::Waking(body_step(sets, runs, content, rules))
            }
            Self::ReadyToRoar { wait } => ready_to_roar(wait),
            Self::Roaring { wait } => roaring(wait),
            Self::InFlight(flight) => PhaseStep::Flies(flight),
            Self::Retreating => PhaseStep::PullsAway,
            Self::CoastingAbove(runs) => PhaseStep::Coasts(runs),
            Self::Getaway(state) => PhaseStep::Flyby(state),
            Self::Attacking(_) | Self::FakeRetreat => PhaseStep::HandedOver,
        }
    }
}

const fn ready_to_roar(wait: RemainingTurns<READY_RUNS>) -> PhaseStep {
    match wait.counted_down() {
        Some(delay) => {
            PhaseStep::Waking(PhaseRun::at_rest(RidleyPhase::ReadyToRoar { wait: delay }))
        }
        None => PhaseStep::Roars(RoarTurn::Starts),
    }
}

const fn roaring(wait: RemainingTurns<ROAR_RUNS>) -> PhaseStep {
    let Some(remaining) = wait.counted_down() else {
        return PhaseStep::TakesOff;
    };
    PhaseStep::Roars(RoarTurn::Advances(remaining))
}

const fn wait_for_wake(wait: RidleyWait) -> RidleyPhase {
    let Some(remaining) = wait.counted_down() else {
        return RidleyPhase::Awake;
    };
    RidleyPhase::Waiting { wait: remaining }
}

fn eye_step(shown: u16, content: &RidleyContent) -> PhaseRun {
    let Some(&colours) = content.eye_steps.get(shown) else {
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
    let next_runs = runs.saturating_add(1);
    if next_runs < rules.pace.get() {
        PhaseRun::at_rest(RidleyPhase::BodyFading {
            sets,
            runs: next_runs,
        })
    } else {
        let next = sets.saturating_add(1);
        if usize::from(next) < content.body_sets.count() {
            PhaseRun {
                body: content.body_sets.get(sets).copied(),
                ..PhaseRun::at_rest(RidleyPhase::BodyFading {
                    sets: next,
                    runs: 0,
                })
            }
        } else {
            let &last = content.body_sets.last();
            PhaseRun {
                body: Some(last),
                music: Some(BODY_FADES_IN),
                ..PhaseRun::at_rest(RidleyPhase::ReadyToRoar {
                    wait: RemainingTurns::FULL,
                })
            }
        }
    }
}
