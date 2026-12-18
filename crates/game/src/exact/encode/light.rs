use crate::state::video::{Brightness, ForcedBlank, Registers, Video};
use render::light::{Level, ScreenLight};

pub fn write(registers: &mut Registers, light: ScreenLight) {
    registers.forced_blank = ForcedBlank::from(matches!(light, ScreenLight::Blank(_)));
    registers.brightness = Brightness(light.level().get());
}

pub(crate) fn publish(video: &mut Video, light: ScreenLight) {
    write(&mut video.committed, light);
}

pub(crate) const fn held_or_published(video: &mut Video, light: ScreenLight, publishes: bool) {
    write(&mut video.batch.registers, light);
    if publishes {
        publish(video, light);
    }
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
