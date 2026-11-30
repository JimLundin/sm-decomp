//! The display's light registers from the screen's light.

use crate::state::video::{Brightness, Registers};
use types::light::ScreenLight;

/// The display's light registers from the screen's light: blank or not, and its level.
pub const fn write(registers: &mut Registers, light: ScreenLight) {
    registers.forced_blank = matches!(light, ScreenLight::Blank(_));
    registers.brightness = Brightness(light.level().get());
}
