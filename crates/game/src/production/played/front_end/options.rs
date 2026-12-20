use super::{Answers, Fault, Options, Screen, ScreenOutput, Sound};
use crate::production::scene_mode;
use flow::modes::OpeningWorkReport;
use scenes::options::{MenuBegins, NextPiece};

impl Screen {
    pub(super) fn admit_options(&mut self, answers: &impl Answers) -> Result<(), Fault> {
        let Self::FileSelect(file) = self else {
            return Ok(());
        };
        let selected = answers.file().ok_or(Fault::FileUnstarted)?;
        let MenuBegins::Begun(menu) = scenes::options::begin(
            file.menu.stage,
            selected.entry.file,
            scenes::menu::FrameEnd::NoneFinished,
        ) else {
            return Err(Fault::FileUnstarted);
        };
        *self = Self::Options(Options { menu, selected });
        Ok(())
    }

    pub(super) fn options(
        &mut self,
        work: scenes::menu::FrameEnd,
        output: &mut ScreenOutput,
    ) -> Result<OpeningWorkReport, Fault> {
        let Self::Options(options) = self else {
            return Err(Fault::ModeEnd);
        };
        let begins = options.selected.begins;
        let result = match scenes::options::step(&mut options.menu, work, begins) {
            Ok(sounds) => {
                output.sounds.extend(sounds.into_iter().map(Sound::Effect));
                Ok(options.menu.stage.way_out())
            }
            Err(NextPiece(way)) => {
                let selected = ::save_files::SavedStart {
                    settings: options.menu.settings,
                    run: options.selected.entry.run.clone(),
                };
                *self = scene_mode::options_file(way, begins, selected, options.menu.screen)?;
                Err(NextPiece(way))
            }
        };
        Ok(OpeningWorkReport::Options(result))
    }
}
