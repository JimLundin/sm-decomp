use core::num;

use crate::bosses::ridley::getaway::progress::{FlybyBeats, GetawayState};
use sound::{MusicChange, MusicRequest, MusicTrack};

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
    Roaring { wait: RoarWait },
    Waiting { wait: RidleyWait },
}

const BODY_FADES_IN: MusicRequest =
    MusicRequest::usual(MusicChange::Track(MusicTrack::STATION_THEME));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoarSound;

impl RoarSound {
    pub const QUEUE_LIMIT: u8 = 6;
}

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
    Advances(RoarWait),
}

pub(super) enum PhaseStep {
    Waking(PhaseRun),
    Roars(RoarTurn),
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
            Self::ReadyToRoar { wait } => return ready_to_roar(wait),
            Self::Roaring { wait } => return roaring(wait),
            Self::InFlight(flight) => return PhaseStep::Flies(flight),
            Self::Retreating => return PhaseStep::PullsAway,
            Self::CoastingAbove(runs) => return PhaseStep::Coasts(runs),
            Self::Getaway(state) => return PhaseStep::Flyby(state),
            Self::Attacking(_) | Self::FakeRetreat => return PhaseStep::HandedOver,
        };
        PhaseStep::Waking(waking)
    }
}

const fn ready_to_roar(wait: ReadyWait) -> PhaseStep {
    match wait.counted_down() {
        Some(wait) => PhaseStep::Waking(PhaseRun::at_rest(RidleyPhase::ReadyToRoar { wait })),
        None => PhaseStep::Roars(RoarTurn::Starts),
    }
}

const fn roaring(wait: RoarWait) -> PhaseStep {
    let Some(wait) = wait.counted_down() else {
        return PhaseStep::TakesOff;
    };
    PhaseStep::Roars(RoarTurn::Advances(wait))
}

const fn wait_for_wake(wait: RidleyWait) -> RidleyPhase {
    let Some(wait) = wait.counted_down() else {
        return RidleyPhase::Awake;
    };
    RidleyPhase::Waiting { wait }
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
