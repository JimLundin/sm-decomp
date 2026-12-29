use hud::{Countdown, MiniMapWake, PassageDraws};
use rooms::doors::{Activity, PassageMiniMap, PassageTimer, Report};

#[must_use]
pub const fn passage_timer(countdown: &Countdown) -> PassageTimer {
    match countdown {
        Countdown::Dormant => PassageTimer::Dormant,
        Countdown::Begun(_) => PassageTimer::Running,
    }
}

#[must_use]
pub const fn passage_minimap(wake: PassageMiniMap) -> MiniMapWake {
    match wake {
        PassageMiniMap::Unchanged => MiniMapWake::Unchanged,
        PassageMiniMap::TurnOn => MiniMapWake::TurnOn,
    }
}

#[must_use]
pub fn passage_draws(report: &Report) -> PassageDraws {
    let drawn = if report.runs.contains(Activity::Drawn) {
        PassageDraws::OtherSprites
    } else {
        PassageDraws::Nothing
    };
    if report.runs.contains(Activity::Timer) {
        PassageDraws::Countdown
    } else {
        drawn
    }
}
