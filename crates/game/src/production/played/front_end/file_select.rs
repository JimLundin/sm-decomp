use super::{Answers, Fault, FileSelect, Producing, Screen, Sound};
use flow::modes::OpeningWorkReport;
use scenes::file_select::{FileSelectState, FrameOfWork, UnsupportedWayOut};

impl Screen {
    pub(super) fn select(
        &mut self,
        work: scenes::menu::FrameEnd,
        turn: &mut Producing<'_, impl Answers>,
    ) -> Result<OpeningWorkReport, Fault> {
        let rules = turn.context.rules.file_select;
        let save = turn.answers;
        let FileSelect { mut menu, frame } = match *self {
            Self::Title(title) => Ok(FileSelect {
                menu: FileSelectState::after_title(title).ok_or(Fault::ModeEnd)?,
                frame: FrameOfWork::Ends,
            }),
            Self::FileSelect(file) => Ok(file),
            Self::Options(_) | Self::Intro(_) | Self::SavedArrival(_) => Err(Fault::ModeEnd),
        }?;
        let mut reports = scenes::file_select::frame_end(&mut menu, work, save, &rules)
            .map_err(|UnsupportedWayOut(way)| Fault::FileSelectLeft(way))?;
        let report = reports.pop().ok_or(Fault::ModeEnd)?;
        if frame == FrameOfWork::Ends {
            turn.output.record_draws(1);
        }
        turn.output
            .sounds
            .extend(report.sounds.iter().copied().map(Sound::Effect));
        *self = Self::FileSelect(FileSelect {
            menu,
            frame: report.frame,
        });
        Ok(OpeningWorkReport::FileSelect {
            report,
            way_out: menu.stage.way_out(),
        })
    }
}
