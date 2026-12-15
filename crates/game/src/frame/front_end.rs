use super::{Answers, Fault, FrameReport, Screen, Screens, Session};
use super::{file_select, options, title};
use session::mode::{ModeKind, hand_on};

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
            (Screen::Title(state), ModeKind::Title) => title::step(state, work, rules.title)?,
            (Screen::Title(state), ModeKind::FileSelect) => {
                file_select::begin_after_title(state, work, rules.file_select, answers)
                    .ok_or(Fault::SceneEnd)?
            }
            (Screen::FileSelect(state), ModeKind::FileSelect) => {
                file_select::step(state, work, rules.file_select, answers)?
            }
            (Screen::FileSelect(state), ModeKind::Options) => {
                options::begin(&state, work, answers)?.ok_or(Fault::SceneEnd)?
            }
            (Screen::Options(state), ModeKind::Options) => options::step(state, work, answers)?,
            (Screen::Intro(state), ModeKind::Intro) => {
                state.step((work, self.counts.finished_frames), context, answers)?
            }
            _ => return Err(Fault::SceneEnd),
        };
        let counts = self.counts.after(stepped.finished, stepped.drawn);
        let mode = hand_on(active, stepped.end).unwrap_or(active);
        let ceres_flight;
        let next_owner;
        if mode == ModeKind::FlightToCeres {
            ceres_flight = Some(crate::production::played::flight::Journey::start(
                counts.before_room(),
            ));
            next_owner = None;
        } else {
            ceres_flight = None;
            next_owner = if mode == stepped.screen.kind() {
                None
            } else {
                Some(mode)
            };
        }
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
    const fn kind(&self) -> ModeKind {
        match self {
            Self::Title(_) => ModeKind::Title,
            Self::FileSelect(_) => ModeKind::FileSelect,
            Self::Options(_) => ModeKind::Options,
            Self::Intro(_) => ModeKind::Intro,
        }
    }
}
