use sound::MusicRequest;

use crate::doors::contents::ContentsProgress;
use crate::doors::io::Exports;
use crate::doors::passage::Doors;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomLoadCompletion {
    pub placement_music: Vec<MusicRequest>,
}

impl Exports {
    pub fn complete_load(&mut self, completion: RoomLoadCompletion) -> bool {
        let Doors::Passing(passage) = &mut self.doors else {
            return false;
        };
        if self.report.load.is_none() {
            return false;
        }
        passage.pending_music = completion.placement_music;
        passage.contents = ContentsProgress::BeforeSet;
        true
    }
}
