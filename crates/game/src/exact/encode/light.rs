use crate::state::video::{Brightness, ForcedBlank, Registers};
use render::light::ScreenLight;

pub const fn write(registers: &mut Registers, light: ScreenLight) {
    registers.forced_blank = match light {
        ScreenLight::Blank(_) => ForcedBlank::Active,
        ScreenLight::Lit(_) => ForcedBlank::Inactive,
    };
    registers.brightness = Brightness(light.level().get());
}
