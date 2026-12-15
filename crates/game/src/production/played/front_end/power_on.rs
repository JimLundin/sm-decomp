use super::{Answers, Boot, Fault, FrameInput, FrameReport, Screens, Session, State};
use crate::production::scene_mode;
use scenes::boot::{CutEnd, Outcome};
use session::mode::{ModeKind, SceneEnd};

pub(super) fn step(
    mut boot: Boot,
    end: FrameInput,
    context: &Session<'_>,
    answers: &impl Answers,
) -> Result<(State, FrameReport), Fault> {
    let work = match end.work {
        scenes::menu::FrameEnd::NoneFinished => CutEnd::Unfinished,
        scenes::menu::FrameEnd::OneFinished(_) => CutEnd::Finished,
        scenes::menu::FrameEnd::TwoFinished(_) => return Err(Fault::TwoFinished),
    };
    if work == CutEnd::Finished {
        boot.oam_dma.upload_oam();
    }
    let boot_end = scenes::boot::PowerOnFrame {
        work,
        upload: end.upload,
    };
    match scenes::boot::step(context.rules.power_on, boot.model, boot_end) {
        Outcome::PowerOn(next) => {
            boot.model = next;
            Ok((
                State::PowerOn(boot),
                FrameReport {
                    sounds: Vec::new(),
                    ceres_flight: None,
                    mode: ModeKind::PowerOn,
                },
            ))
        }
        Outcome::TitleBegins => {
            scene_mode::require(ModeKind::PowerOn, SceneEnd::BootSettled, ModeKind::Title)
                .ok_or(Fault::SceneEnd)?;
            let (screens, report) =
                Screens::settled(boot, answers).step(end.work, context, answers)?;
            Ok((State::Screens(screens), report))
        }
    }
}
