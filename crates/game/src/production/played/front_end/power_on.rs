//! The power-on (screens-boot), until the game settles and the title begins.

use super::{Answers, Boot, Content, Fault, FrameInput, Rules, Screens, Sound, State};
use screens_boot::{FrameWork, Outcome};

/// One frame end of the power-on. The first frame that finishes once the game has settled is
/// the title's, which then plays it.
pub(super) fn step(
    mut boot: Boot,
    end: FrameInput,
    rules: &Rules,
    content: &Content,
    answers: &impl Answers,
) -> Result<(State, Vec<Sound>), Fault> {
    let work = match end.work {
        types::FrameEnd::NoneFinished => FrameWork::Unfinished,
        types::FrameEnd::OneFinished(_) => FrameWork::Finished,
        types::FrameEnd::TwoFinished(_) => return Err(Fault::TwoFinished),
    };
    if work == FrameWork::Finished {
        boot.oam_dma.upload_oam();
    }
    let boot_end = screens_boot::FrameEnd {
        work,
        upload: end.upload,
    };
    match screens_boot::step(rules.power_on, boot.model, boot_end) {
        Outcome::PowerOn(next) => {
            boot.model = next;
            Ok((State::PowerOn(boot), Vec::new()))
        }
        Outcome::TitleBegins => {
            let (screens, sounds) =
                Screens::settled(boot, answers).step(end.work, rules, content, answers)?;
            Ok((State::Screens(screens), sounds))
        }
    }
}
