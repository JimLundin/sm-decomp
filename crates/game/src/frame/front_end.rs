use super::{Answers, Fault, FrameReport, Screen, Screens, Session};
use super::{file_select, options, title};
use session::modes::{Mode, next_mode};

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
            (Screen::Options(state), Mode::Options) => options::step(state, work, answers)?,
            (Screen::Intro(state), Mode::Intro) => {
                state.step((work, self.counts.finished_frames), context, answers)?
            }
            _ => return Err(Fault::ModeEnd),
        };
        let counts = self.counts.after(stepped.finished, stepped.drawn);
        let mode = next_mode(active, stepped.end).unwrap_or(active);
        let ceres_flight = if mode == Mode::FlightToCeres {
            Some(crate::production::played::flight::Journey::start(
                counts.before_room(),
            ))
        } else {
            None
        };
        let next_owner = if mode != stepped.screen.kind() && ceres_flight.is_none() {
            Some(mode)
        } else {
            None
        };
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
