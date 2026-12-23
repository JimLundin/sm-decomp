use crate::modes::scene::{Mode, ModeEnd};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    ReportCut,
    FollowingCut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstWork {
    ReportCut,
    FollowingCut,
    NextNewWork,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkOpportunity {
    pub admission: Admission,
    pub first_work: FirstWork,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandOn<Entry> {
    pub owner: Mode,
    pub opportunity: WorkOpportunity,
    pub entry: Entry,
}

struct ModeExit {
    from: Mode,
    to: Mode,
    opportunity: WorkOpportunity,
}

const SAME_CUT: WorkOpportunity = WorkOpportunity {
    admission: Admission::ReportCut,
    first_work: FirstWork::ReportCut,
};

const DEFER_FIRST_WORK: WorkOpportunity = WorkOpportunity {
    admission: Admission::ReportCut,
    first_work: FirstWork::FollowingCut,
};

const FOLLOWING_CUT: WorkOpportunity = WorkOpportunity {
    admission: Admission::FollowingCut,
    first_work: FirstWork::FollowingCut,
};

const AWAIT_NEW_WORK: WorkOpportunity = WorkOpportunity {
    admission: Admission::ReportCut,
    first_work: FirstWork::NextNewWork,
};

const fn exit(end: ModeEnd) -> ModeExit {
    match end {
        ModeEnd::BootSettled => ModeExit {
            from: Mode::PowerOn,
            to: Mode::Title,
            opportunity: SAME_CUT,
        },
        ModeEnd::FileSelectReady => ModeExit {
            from: Mode::Title,
            to: Mode::FileSelect,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::OptionsReady => ModeExit {
            from: Mode::FileSelect,
            to: Mode::Options,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::NewFileReady => ModeExit {
            from: Mode::Options,
            to: Mode::Intro,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::SavedEscapeReady => ModeExit {
            from: Mode::Options,
            to: Mode::Station,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::SavedArrivalReady => ModeExit {
            from: Mode::Options,
            to: Mode::Arrival,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::SavedRoomReady => ModeExit {
            from: Mode::Options,
            to: Mode::Rooms,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::IntroFinished => ModeExit {
            from: Mode::Intro,
            to: Mode::FlightToCeres,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::CeresFlightFinished => ModeExit {
            from: Mode::FlightToCeres,
            to: Mode::Arrival,
            opportunity: FOLLOWING_CUT,
        },
        ModeEnd::ArrivalFinished => ModeExit {
            from: Mode::Arrival,
            to: Mode::Rooms,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::ElevatorLocked => ModeExit {
            from: Mode::Rooms,
            to: Mode::Blackout,
            opportunity: DEFER_FIRST_WORK,
        },
        ModeEnd::StationDispatched => ModeExit {
            from: Mode::Blackout,
            to: Mode::Station,
            opportunity: SAME_CUT,
        },
        ModeEnd::ZebesFlightReady => ModeExit {
            from: Mode::Station,
            to: Mode::FlightToZebes,
            opportunity: FOLLOWING_CUT,
        },
        ModeEnd::LandingLoadReady => ModeExit {
            from: Mode::FlightToZebes,
            to: Mode::LandingLoad,
            opportunity: AWAIT_NEW_WORK,
        },
    }
}

pub fn hand_on<Entry>(current: Mode, end: ModeEnd, entry: Entry) -> Option<HandOn<Entry>> {
    let exit = exit(end);

    if exit.from == current {
        Some(HandOn {
            owner: exit.to,
            opportunity: exit.opportunity,
            entry,
        })
    } else {
        None
    }
}
