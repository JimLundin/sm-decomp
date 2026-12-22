use render::light::{FadeRow, Levels, Progress, ScreenLight};

use crate::fading::{FadeBothWays, fades_without_count};

const STEADY: FadeBothWays = FadeBothWays::every_frame(Levels::ONE);
pub(crate) const BRIGHTENS: FadeRow = STEADY.brightens();
pub(crate) const DARKENS: FadeRow = STEADY.darkens();

const fn shown(screen: ScreenLight) -> ScreenLight {
    match screen {
        ScreenLight::Blank(_) => ScreenLight::BLACK,
        ScreenLight::Lit(_) => screen,
    }
}

pub(crate) const fn frame(screen: &mut ScreenLight, row: FadeRow) -> Progress {
    *screen = shown(*screen);
    fades_without_count(screen, row)
}
