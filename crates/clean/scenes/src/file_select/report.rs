use crate::file_select::phase::WayOut;

use crate::menu::MenuSound;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FrameOfWork {
    Ends,
    GoesOn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSelectReport {
    pub sounds: Vec<MenuSound>,
    pub frame: FrameOfWork,
}

impl FileSelectReport {
    pub const NOTHING: Self = Self {
        sounds: Vec::new(),
        frame: FrameOfWork::Ends,
    };

    #[must_use]
    pub fn asking(sounds: &[MenuSound]) -> Self {
        Self {
            sounds: sounds.to_vec(),
            frame: FrameOfWork::Ends,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedWayOut(pub WayOut);
