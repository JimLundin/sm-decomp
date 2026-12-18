use crate::exact::vram_map::{RoomTarget, VideoLayout::Room, place};
use crate::state::video::VramWord;

mod exposure;

pub use exposure::{ExposureTarget, commit_exposures, expose};

pub const BG1_TILEMAP: VramWord = place(Room(RoomTarget::Bg1Map));
