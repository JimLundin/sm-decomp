use crate::options::stage::{OptionsStage, WayOut};
use render::light::{Progress, ScreenLight};
use types::options::FileBegins;

use crate::options::fade;

pub const fn darken(
    screen: &mut ScreenLight,
    stage: OptionsStage,
    way_out: WayOut,
) -> OptionsStage {
    match fade::frame(screen, fade::DARKENS) {
        Progress::Going => stage,
        Progress::Done => OptionsStage::HandedOn(way_out),
    }
}

pub const fn into_game(begins: FileBegins) -> WayOut {
    match begins {
        FileBegins::Intro => WayOut::IntroBegins,
        FileBegins::Escape => WayOut::EscapeBegins,
        FileBegins::CeresArrival => WayOut::CeresBegins,
        FileBegins::InPlay => WayOut::PlayContinues,
    }
}
