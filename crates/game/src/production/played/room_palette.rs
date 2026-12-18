use super::passage::Timing;
use crate::exact::encode::colours;

impl super::State {
    pub(super) fn prepare_room_palette(&mut self, timing: Timing) {
        let video = &mut self.room_video.video;
        video.batch.cgram = colours::palette(&self.palette.current);
        if timing.publishes() {
            video.upload_cgram();
        }
    }
}
