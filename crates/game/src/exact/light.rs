use crate::state::video::{Brightness, Registers};
use types::light::ScreenLight;

pub const fn write(registers: &mut Registers, light: ScreenLight) {
    registers.forced_blank = matches!(light, ScreenLight::Blank(_));
    registers.brightness = Brightness(light.level().get());
}
