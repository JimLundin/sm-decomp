//! What file select reports for each finished frame of a frame end, beside its State.

use types::file_select::WayOut;

/// A sound file select asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSound {
    /// The menu opens, as it loads.
    MenuOpens,
    /// The cursor moved, or the menu was left for copy, clear or the title.
    CursorMoved,
    /// A file was chosen.
    ChoiceMade,
}

/// Whether a finished frame's frame of work goes on past it.
///
/// The game's frame owner reads it: where it goes on, the next finished frame ends that same frame
/// of work, so no new frame of work begins for it, and no random number is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOfWork {
    /// The frame of work ended with the finished frame.
    Ends,
    /// The frame of work goes on past the finished frame.
    GoesOn,
}

/// What one finished frame reports. A frame end reports one for each frame it finished, oldest
/// first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    /// The sounds asked for in the frame, oldest first.
    pub sounds: Vec<MenuSound>,
    /// Whether its frame of work goes on past it.
    pub frame: FrameOfWork,
}

impl FrameReport {
    /// A finished frame that asks for nothing, its frame of work ended.
    pub const NOTHING: Self = Self {
        sounds: Vec::new(),
        frame: FrameOfWork::Ends,
    };

    /// A finished frame that asks for these sounds, its frame of work ended.
    #[must_use]
    pub fn asking(sounds: &[MenuSound]) -> Self {
        Self {
            sounds: sounds.to_vec(),
            frame: FrameOfWork::Ends,
        }
    }
}

/// A frame end, or its second finished frame, after file select went out, which belongs to the
/// piece that follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported(pub WayOut);
