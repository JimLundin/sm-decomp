use types::light::{Level, ScreenLight};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fade {
    Partway,
    Ended,
}

const fn shown(screen: ScreenLight) -> Level {
    match screen {
        ScreenLight::Blank(_) => Level::BLACK,
        ScreenLight::Lit(level) => level,
    }
}

pub fn brighten(screen: &mut ScreenLight) -> Fade {
    let level = shown(*screen).brighter();
    *screen = ScreenLight::Lit(level);
    if level == Level::FULL {
        Fade::Ended
    } else {
        Fade::Partway
    }
}

pub fn darken(screen: &mut ScreenLight) -> Fade {
    let level = shown(*screen).darker();
    if level == Level::BLACK {
        *screen = ScreenLight::Blank(Level::BLACK);
        Fade::Ended
    } else {
        *screen = ScreenLight::Lit(level);
        Fade::Partway
    }
}
