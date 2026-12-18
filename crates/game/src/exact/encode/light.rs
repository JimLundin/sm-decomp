use crate::state::video::{Brightness, ForcedBlank, Registers, Video};
use render::light::{Level, ScreenLight};
use rooms::doors::PassagePublication;

pub fn write(registers: &mut Registers, light: ScreenLight) {
    registers.forced_blank = ForcedBlank::from(matches!(light, ScreenLight::Blank(_)));
    registers.brightness = Brightness(light.level().get());
}

pub(crate) fn publish(video: &mut Video, light: ScreenLight) {
    write(&mut video.committed, light);
}

pub(crate) fn held_or_published(
    video: &mut Video,
    light: ScreenLight,
    publication: PassagePublication,
) {
    write(&mut video.batch.registers, light);
    if publication.publishes() {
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

pub(crate) const fn carry_room_publication(
    room: &mut crate::production::played::room_video::RoomVideo,
    light: ScreenLight,
    publication: rooms::doors::PassagePublication,
) {
    if publication.publishes() {
        room.published_light = Some(light);
    }
}

pub(crate) fn encode_live_blackout(
    video: &mut Video,
    light: ScreenLight,
    (publication, published): (PassagePublication, ScreenLight),
) {
    write(&mut video.batch.registers, light);
    if publication.publishes() {
        publish(video, published);
    }
}
