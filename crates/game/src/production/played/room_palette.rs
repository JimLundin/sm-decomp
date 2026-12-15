use crate::state::video::Colour;

impl super::State {
    pub(super) fn prepare_room_palette(&mut self, publishes: rooms::doors::PassagePublication) {
        let video = &mut self.room_video.video;
        video.batch.cgram = self.palette.current.0.map(|colour| Colour(colour.bits()));
        if publishes == rooms::doors::PassagePublication::Publishes {
            video.upload_cgram();
        }
    }
}
