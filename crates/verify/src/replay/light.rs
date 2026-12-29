use render::light::ScreenLight;

#[derive(Clone, Copy, serde::Serialize)]
pub(super) enum ObservedLight {
    Blank,
    Lit(u8),
}

const INIDISP_BRIGHTNESS_BITS: u8 = 0x0f;

pub(super) const fn visible_brightness(registers: &game::state::video::Registers) -> u8 {
    if registers.is_forced_blank() {
        0
    } else {
        let game::state::video::Brightness(raw) = registers.brightness;
        raw & INIDISP_BRIGHTNESS_BITS
    }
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
            Self::Lit(raw & INIDISP_BRIGHTNESS_BITS)
        }
    }

    pub(super) const fn committed(registers: &game::state::video::Registers) -> Self {
        if registers.is_forced_blank() {
            Self::Blank
        } else {
            let game::state::video::Brightness(level) = registers.brightness;
            Self::Lit(level)
        }
    }
}
