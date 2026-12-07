use types::file_select::WayOut;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSound {
    MenuOpens,
    CursorMoved,
    ChoiceMade,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOfWork {
    Ends,
    GoesOn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    pub sounds: Vec<MenuSound>,
    pub frame: FrameOfWork,
}

impl FrameReport {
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
pub struct Unsupported(pub WayOut);
