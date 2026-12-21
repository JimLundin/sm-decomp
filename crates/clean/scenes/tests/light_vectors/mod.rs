use render::light::{FadeCount, Level, ScreenLight};
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ScreenRow {
    Blanked,
    Shown,
}

impl ScreenRow {
    pub(super) const fn at(self, level: Level) -> ScreenLight {
        match self {
            Self::Blanked => ScreenLight::Blank(level),
            Self::Shown => ScreenLight::Lit(level),
        }
    }
}

impl From<ScreenLight> for ScreenRow {
    fn from(light: ScreenLight) -> Self {
        match light {
            ScreenLight::Blank(_) => Self::Blanked,
            ScreenLight::Lit(_) => Self::Shown,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RulesRow {
    pub(super) rhythm: FadeCount,
}
