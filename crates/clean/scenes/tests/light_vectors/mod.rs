use render::light::{FadeCount, Level, ScreenLight};
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ScreenRow {
    Blanked,
    Shown,
}

impl ScreenRow {
    pub(crate) const fn at(self, level: Level) -> ScreenLight {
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
pub(crate) struct RulesRow {
    pub(crate) rhythm: FadeCount,
}
