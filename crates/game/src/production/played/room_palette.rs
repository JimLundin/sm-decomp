use super::passage::Timing;
use crate::exact::encode::colours;
use crate::production::played::room_video::RoomVideo;

impl super::State {
    pub(super) fn prepare_room_palette(
        &self,
        room_video: &mut RoomVideo,
        timing: Timing,
        display: super::RoomDisplay,
    ) {
        let current = &self.palette.current;
        if timing.is_publishing() {
            room_video.record_published_palette(current);
        }
        display.stage(|| {
            colours::stage_palette(
                &mut room_video.video,
                current,
                room_video.published_palette.as_ref(),
            );
        });
    }
}

#[cfg(test)]
mod tests;
