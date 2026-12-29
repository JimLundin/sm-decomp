use super::{Answers, Fault, FileSelect, Screen, ScreenOutput, Sound};
use flow::modes::OpeningWorkReport;
use scenes::file_select::{FileSelectState, FrameOfWork, Rules, UnsupportedWayOut};

impl Screen {
    pub(super) fn select(
        &mut self,
        work: scenes::menu::FrameEnd,
        (rules, save): (Rules, &impl Answers),
        output: &mut ScreenOutput,
    ) -> Result<OpeningWorkReport, Fault> {
        let FileSelect { mut menu, frame } = match *self {
            Self::Title(title) => FileSelectState::after_title(title)
                .map(|menu| FileSelect {
                    menu,
                    frame: FrameOfWork::Ends,
                })
                .ok_or(Fault::ModeEnd),
            Self::FileSelect(file) => Ok(file),
            Self::Options(_) | Self::Intro(_) | Self::SavedArrival(_) => Err(Fault::ModeEnd),
        }?;
        let mut reports = scenes::file_select::frame_end(&mut menu, work, save, &rules)
            .map_err(|UnsupportedWayOut(way)| Fault::FileSelectLeft(way))?;
        let report = reports.pop().ok_or(Fault::ModeEnd)?;
        if frame == FrameOfWork::Ends {
            output.record_draws(1);
        }
        output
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
