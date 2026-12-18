use super::{Answers, Fault, FrameReport, Screen, Screens, Session};
use super::{file_select, options, title};
use flow::modes::{Admission, FirstWork, Mode, hand_on};

impl Screens {
    pub(super) fn step(
        self,
        work: scenes::menu::FrameEnd,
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
            (Screen::Intro(state), Mode::Intro) => {
                state.step((work, self.counts.finished_frames), context, answers)?
            }
            _ => return Err(Fault::ModeEnd),
        };
        let counts = self.counts.after(stepped.finished, stepped.drawn);
        let carried = scenes::flight::HandOn {
            finished: scenes::blackout::FinishedPasses(counts.finished_frames),
            random: counts.random,
        };
        let transition = stepped
            .end
            .map(|end| hand_on(active, end, carried).ok_or(Fault::ModeEnd))
            .transpose()?;
        let mode = transition
            .as_ref()
            .filter(|handoff| handoff.opportunity.admission == Admission::ReportCut)
            .map_or(active, |handoff| handoff.owner);
        let following_cut =
            transition.filter(|handoff| handoff.opportunity.first_work == FirstWork::FollowingCut);
        let ceres_flight = following_cut
            .as_ref()
            .filter(|handoff| handoff.owner == Mode::FlightToCeres)
            .map(|handoff| crate::production::played::flight::Journey::from_intro(handoff.entry));
        let next_owner = following_cut
            .map(|handoff| handoff.owner)
            .filter(|owner| *owner != stepped.screen.kind() && ceres_flight.is_none());
        let screens = Self {
            next_owner,
            screen: stepped.screen,
            counts,
            oam_dma: self.oam_dma,
            enemy_staging: self.enemy_staging,
        };
        Ok((
            screens,
            FrameReport {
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
        }
    }
}
