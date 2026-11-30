use types::light::ScreenLight;
use types::options::{FileBegins, OptionsStage, WayOut};

use crate::fade::{self, Fade};

pub fn darken(screen: &mut ScreenLight, stage: OptionsStage, way_out: WayOut) -> OptionsStage {
    match fade::darken(screen) {
        Fade::Partway => stage,
        Fade::Ended => OptionsStage::HandedOn(way_out),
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
