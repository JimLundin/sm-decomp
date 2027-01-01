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
        let colours = crate::exact::encode::staged::Staged::retaining(
            &self.palette.current,
            &mut room_video.published_palette,
            timing.publishes,
        );
        display.stage(|| colours::stage_palette(&mut room_video.video, colours));
    }
}

#[cfg(test)]
mod tests;
