use super::{Answers, Content, Fault, FrameReport, Rules, Screen, Screens};
use super::{file_select, intro, options, title};
use session::mode::{ModeKind, hand_on};

impl Screens {
    pub(super) fn step(
        self,
        work: scenes::menu::FrameEnd,
        rules: &Rules,
        content: &Content,
        answers: &impl Answers,
    ) -> Result<(Self, FrameReport), Fault> {
        let active = self.next_owner.unwrap_or_else(|| self.screen.kind());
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
            (Screen::Intro(state), ModeKind::Intro) => intro::step(
                *state,
                work,
                self.counts.finished_frames,
                rules.intro,
                content,
                answers,
            )?,
            _ => return Err(Fault::SceneEnd),
        };
        let counts = self.counts.after(stepped.finished, stepped.drawn);
        let mode = hand_on(active, stepped.end).unwrap_or(active);
        let ceres_flight = (mode == ModeKind::FlightToCeres)
            .then(|| crate::production::played::flight::Journey::start(counts.before_room()));
        let screens = Self {
            next_owner: (mode != stepped.screen.kind() && ceres_flight.is_none()).then_some(mode),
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
