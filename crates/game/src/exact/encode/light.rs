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

pub(crate) fn write_for_display(
    video: &mut Video,
    light: ScreenLight,
    publication: PassagePublication,
    display: RoomDisplay,
) {
    if display.should_encode() {
        write(&mut video.batch.registers, light);
        if let Some(visible) = super::staged::published(light, publication) {
            publish(video, visible);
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

pub(crate) fn carry_room_publication(
    room: &mut crate::production::played::room_video::RoomVideo,
    light: ScreenLight,
    publication: rooms::doors::PassagePublication,
) {
    if let Some(visible) = super::staged::published(light, publication) {
        room.record_published_light(visible);
    }
}

pub(crate) type StagedLight = super::staged::Staged<ScreenLight, ScreenLight>;

pub(crate) const fn encode_live_blackout(
    video: &mut Video,
    light: StagedLight,
    display: RoomDisplay,
) {
    if display.should_encode() {
        write(&mut video.batch.registers, light.prepared);
        publish(video, light.published);
    }
}
