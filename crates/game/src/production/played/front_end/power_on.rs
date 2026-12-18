use super::{Answers, Boot, Fault, FrameClock, FrameInput, FrameReport, Screens, Session, State};
use crate::production::scene_mode;
use flow::modes::{Mode, ModeEnd};
use scenes::boot::{CutEnd, Outcome};

pub(super) fn step(
    (mut boot, clock): (Boot, &mut Option<FrameClock>),
    end: FrameInput,
    context: &Session<'_>,
    answers: &impl Answers,
) -> Result<(State, FrameReport), Fault> {
    let work = match end.work {
        scenes::menu::FrameEnd::NoneFinished => CutEnd::Unfinished,
        scenes::menu::FrameEnd::OneFinished(_) => CutEnd::Finished,
        scenes::menu::FrameEnd::TwoFinished(_) => return Err(Fault::TwoFinished),
    };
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
                    intro_picture: None,
                    cartridge_boot: None,
                    discovery: None,
                    cartridge_work: None,
                    sounds: Vec::new(),
                    ceres_flight: None,
                    mode: Mode::PowerOn,
                },
            ))
        }
        Outcome::TitleBegins => {
            scene_mode::require(Mode::PowerOn, ModeEnd::BootSettled, Mode::Title)
                .ok_or(Fault::ModeEnd)?;
            let mut settled = FrameClock::opening(boot.model.frames.0, answers.settled_random());
            let (screens, report) =
                Screens::settled(boot).step((&mut settled, end.work), context, answers)?;
            *clock = Some(settled);
            Ok((State::Screens(screens), report))
        }
    }
}
