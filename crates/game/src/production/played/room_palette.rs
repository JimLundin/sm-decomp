use super::passage::Timing;
use crate::exact::encode::colours;
use crate::production::played::room_video::RoomVideo;

impl super::State {
    pub(super) fn prepare_room_palette(&self, room_video: &mut RoomVideo, timing: Timing) {
        let video = &mut room_video.video;
        video
            .batch
            .stage_cgram(&colours::palette(&self.palette.current));
        if timing.is_publishing() {
            video.upload_cgram();
        }
    }
}
