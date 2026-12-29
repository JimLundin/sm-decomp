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
        colours::stage_palette(
            &mut room_video.video,
            &self.palette.current,
            timing.publishes,
            display,
        );
    }
}
