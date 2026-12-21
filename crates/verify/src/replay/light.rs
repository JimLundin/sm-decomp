use render::light::ScreenLight;

#[derive(Clone, Copy, serde::Serialize)]
pub(super) enum ObservedLight {
    Blank,
    Lit(u8),
}

impl ObservedLight {
    pub(super) const fn blanking(self) -> game::state::video::ForcedBlank {
        use game::state::video::ForcedBlank;
        match self {
            Self::Blank => ForcedBlank::Active,
            Self::Lit(_) => ForcedBlank::Inactive,
        }
    }

    pub(super) const fn carried(light: ScreenLight) -> Self {
        match light {
            ScreenLight::Blank(_) => Self::Blank,
            ScreenLight::Lit(brightness) => Self::Lit(brightness.get()),
        }
    }

    pub(super) const fn recorded(raw: u8) -> Self {
        if raw & 128 != 0 {
            Self::Blank
        } else {
            Self::Lit(raw & 15)
        }
    }

    pub(super) const fn committed(registers: &game::state::video::Registers) -> Self {
        if registers.is_forced_blank() {
            Self::Blank
        } else {
            Self::Lit(registers.brightness.0)
        }
    }
}
