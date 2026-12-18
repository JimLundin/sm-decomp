use super::passage::Timing;
use crate::exact::encode::colours;
use crate::production::played::room_video::RoomVideo;

impl super::State {
    pub(super) fn prepare_room_palette(&mut self, room_video: &mut RoomVideo, timing: Timing) {
        let video = &mut room_video.video;
        video.batch.cgram = colours::palette(&self.palette.current);
        if timing.publishes() {
            video.upload_cgram();
        }
    }
}
