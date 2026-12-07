use crate::state::video::{Brightness, Registers};
use render::light::ScreenLight;

pub const fn write(registers: &mut Registers, light: ScreenLight) {
    registers.forced_blank = matches!(light, ScreenLight::Blank(_));
    registers.brightness = Brightness(light.level().get());
}
