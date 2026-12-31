use super::display::RoomDisplay;
use crate::state::video::{Brightness, ForcedBlank, Registers, Video};
use render::light::{Level, ScreenLight};
use rooms::doors::PassagePublication;

pub const fn write(registers: &mut Registers, light: ScreenLight) {
    registers.show_light(light);
}

impl Registers {
    const fn show_light(&mut self, light: ScreenLight) {
        self.forced_blank = match light {
            ScreenLight::Blank(_) => ForcedBlank::Active,
            ScreenLight::Lit(_) => ForcedBlank::Inactive,
        };
        self.brightness = Brightness(light.level().get());
    }
}

pub(crate) const fn publish(video: &mut Video, light: ScreenLight) {
    write(&mut video.committed, light);
}

pub(crate) const fn publish_arrival(video: &mut Video, light: Option<ScreenLight>) {
    if let Some(ready) = light {
        write(&mut video.batch.registers, ready);
        publish(video, ready);
    }
}

pub(crate) const fn write_for_display(
    video: &mut Video,
    light: ScreenLight,
    publication: PassagePublication,
    display: RoomDisplay,
) {
    if matches!(display, RoomDisplay::Encode) {
        write(&mut video.batch.registers, light);
        if publication.should_publish() {
            publish(video, light);
        }
    }
}

#[must_use]
pub fn read(registers: &Registers) -> Option<ScreenLight> {
    let Brightness(raw) = registers.brightness;
    let level = Level::new(raw)?;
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
    if publication.should_publish() {
        room.record_published_light(light);
    }
}

#[derive(Clone, Copy)]
pub(crate) struct StagedLight {
    pub(crate) batched: ScreenLight,
    pub(crate) published: ScreenLight,
    pub(crate) publication: PassagePublication,
}

pub(crate) const fn encode_live_blackout(
    video: &mut Video,
    light: StagedLight,
    display: RoomDisplay,
) {
    if matches!(display, RoomDisplay::Encode) {
        write(&mut video.batch.registers, light.batched);
        if light.publication.should_publish() {
            publish(video, light.published);
        }
    }
}
