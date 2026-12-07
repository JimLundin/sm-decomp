use render::light::{AtEnd, FadeCount, FadeRow, Levels, Pace, Progress, ScreenLight, Way, fade};

pub const BRIGHTENS: FadeRow = FadeRow {
    way: Way::Brighten,
    step: Levels::ONE,
    pace: Pace::EVERY_FRAME,
    at_end: AtEnd::Settles,
};

pub const DARKENS: FadeRow = FadeRow {
    way: Way::Darken,
    ..BRIGHTENS
};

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
