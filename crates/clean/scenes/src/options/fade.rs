use render::light::{FadeCount, FadeRow, Levels, Progress, ScreenLight, fade};

use crate::fading::FadeBothWays;

const STEADY: FadeBothWays = FadeBothWays::every_frame(Levels::ONE);
pub const BRIGHTENS: FadeRow = STEADY.brightens();
pub const DARKENS: FadeRow = STEADY.darkens();

const fn shown(screen: ScreenLight) -> ScreenLight {
    match screen {
        ScreenLight::Blank(_) => ScreenLight::BLACK,
        ScreenLight::Lit(_) => screen,
    }
}

pub const fn frame(screen: &mut ScreenLight, row: FadeRow) -> Progress {
    let fading = fade(shown(*screen), FadeCount::ZERO, row);
    *screen = fading.light;
    fading.progress
}
