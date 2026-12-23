use render::light::{FadeCount, FadeRow, Fading, Levels, ScreenLight, fade};

use crate::fading::FadeBothWays;

const STEADY: FadeBothWays = FadeBothWays::every_frame(Levels::ONE);
pub(crate) const BRIGHTENS: FadeRow = STEADY.brightens();
pub(crate) const DARKENS: FadeRow = STEADY.darkens();

const fn shown(screen: ScreenLight) -> ScreenLight {
    match screen {
        ScreenLight::Blank(_) => ScreenLight::BLACK,
        ScreenLight::Lit(_) => screen,
    }
}

pub(crate) const fn frame(screen: ScreenLight, row: FadeRow) -> Fading {
    fade(shown(screen), FadeCount::ZERO, row)
}
