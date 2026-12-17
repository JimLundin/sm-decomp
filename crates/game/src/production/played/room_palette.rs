use super::passage::Timing;
use crate::state::video::Colour;

impl super::State {
    pub(super) fn prepare_room_palette(&mut self, timing: &Timing) {
        let video = &mut self.room_video.video;
        video.batch.cgram = self.palette.current.0.map(|colour| Colour(colour.bits()));
        if timing.publishes() {
            video.upload_cgram();
        }
    }
}
