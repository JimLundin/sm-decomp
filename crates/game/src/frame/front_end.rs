use super::{Answers, Cartridge, Fault, FrameClock, FrameReport, Screen, Screens, Session, State};
use super::{file_select, options, title};
use flow::modes::{Admission, FirstWork, HandOn, Mode, ModeEnd, hand_on};

impl Screens {
    pub(super) fn step(
        self,
        (clock, work): (&mut FrameClock, scenes::menu::FrameEnd),
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<(Self, FrameReport), Fault> {
        let rules = context.rules;
        let screen_mode = self.screen.kind();
        let active = self.next_owner.unwrap_or(screen_mode);
        let stepped = match (self.screen, active) {
            (Screen::Title(state), Mode::Title) => title::step(state, work, rules.title)?,
            (Screen::Title(state), Mode::FileSelect) => {
                file_select::begin_after_title(state, work, rules.file_select, answers)
                    .ok_or(Fault::ModeEnd)?
            }
            (Screen::FileSelect(state), Mode::FileSelect) => {
                file_select::step(state, work, rules.file_select, answers)?
            }
            (Screen::FileSelect(state), Mode::Options) => {
                options::begin(&state, work, answers)?.ok_or(Fault::ModeEnd)?
            }
            (Screen::Options(state), Mode::Options) => options::step(state, work)?,
            (Screen::Intro(state), Mode::Intro) => crate::production::systems::intro_timing::step(
                state,
                (work, clock.finished_frames),
                context,
                answers,
            )?,
            _ => return Err(Fault::ModeEnd),
        };
        let (screen, transition) = match stepped.screen {
            Screen::SavedArrival(pending) => {
                let handoff =
                    hand_on(active, ModeEnd::SavedArrivalReady, pending).ok_or(Fault::ModeEnd)?;
                (
                    Screen::SavedArrival(handoff.entry),
                    Some(HandOn {
                        owner: handoff.owner,
                        opportunity: handoff.opportunity,
                        entry: (),
                    }),
                )
            }
            screen @ (Screen::Title(_)
            | Screen::FileSelect(_)
            | Screen::Options(_)
            | Screen::Intro(_)) => (
                screen,
                stepped
                    .end
                    .map(|end| hand_on(active, end, ()).ok_or(Fault::ModeEnd))
                    .transpose()?,
            ),
        };
        let mode = match &transition {
            Some(handoff) if handoff.opportunity.admission == Admission::ReportCut => handoff.owner,
            _ => active,
        };
        let following_cut =
            transition.filter(|handoff| handoff.opportunity.first_work == FirstWork::FollowingCut);
        let next_owner = following_cut.as_ref().map(|handoff| handoff.owner);
        let ceres_flight = following_cut.filter(|handoff| handoff.owner == Mode::FlightToCeres);
        let next_owner =
            next_owner.filter(|owner| *owner != screen.kind() && ceres_flight.is_none());
        let screens = Self {
            next_owner,
            screen,
            enemy_staging: self.enemy_staging,
        };
        *clock = clock.after_opening(stepped.finished, stepped.drawn);
        Ok((
            screens,
            FrameReport {
                intro_picture: stepped.intro_picture,
                cartridge_boot: None,
                cartridge_work: None,
                sounds: stepped.sounds,
                discovery: stepped.discovery,
                ceres_flight,
                mode,
            },
        ))
    }
}

impl Screen {
    const fn kind(&self) -> Mode {
        match self {
            Self::Title(_) => Mode::Title,
            Self::FileSelect(_) => Mode::FileSelect,
            Self::Options(_) => Mode::Options,
            Self::Intro(_) => Mode::Intro,
            Self::SavedArrival(_) => Mode::Arrival,
        }
    }
}

impl State {
    pub(super) fn finish_boot(
        &self,
        next: &Self,
        cartridge: &mut Cartridge,
        format: &crate::exact::save_files::Format,
    ) -> Result<Option<::save_files::BootReport>, Fault> {
        match (self, next) {
            (Self::PowerOn(_), Self::Screens(_)) => cartridge.boot(format).map(Some),
            _ => Ok(None),
        }
    }
}
