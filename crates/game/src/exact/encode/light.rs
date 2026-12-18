use crate::state::video::{Brightness, ForcedBlank, Registers, Video};
use render::light::{Level, ScreenLight};

pub const fn write(registers: &mut Registers, light: ScreenLight) {
    registers.forced_blank = match light {
        ScreenLight::Blank(_) => ForcedBlank::Active,
        ScreenLight::Lit(_) => ForcedBlank::Inactive,
    };
    registers.brightness = Brightness(light.level().get());
}

pub(crate) const fn publish(video: &mut Video, light: ScreenLight) {
    write(&mut video.committed, light);
}

#[must_use]
pub fn read(registers: &Registers) -> Option<ScreenLight> {
    let level = Level::new(registers.brightness.0)?;
    Some(if registers.is_forced_blank() {
        ScreenLight::Blank(level)
    } else {
        ScreenLight::Lit(level)
    })
}
