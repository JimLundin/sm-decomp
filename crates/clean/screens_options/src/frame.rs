//! What a frame end brings the menu, and what it reports beyond the State.

use types::options::{Settings, WayOut};
use types::{ControllerButton, FrameEnd, Set};

/// The buttons just pressed as each frame of work finished by `frame_end` began, oldest first:
/// none, one set or two.
pub const fn finished_frames(frame_end: &FrameEnd) -> &[Set<ControllerButton>] {
    match frame_end {
        FrameEnd::NoneFinished => &[],
        FrameEnd::OneFinished(pressed) => core::slice::from_ref(pressed),
        FrameEnd::TwoFinished(both) => both,
    }
}

/// Spec: `OptionsBegins`. Save memory's start for the chosen file, as the menu begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStart {
    /// It can start the file, which has these settings (a new file has all three off).
    Starts(Settings),
    /// It has no way to start the file.
    NoWay,
}

/// A sound the menu asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSound {
    /// The cursor moved.
    CursorMoved,
    /// An item was chosen or a setting switched.
    Selected,
}

/// A frame end after the menu handed on: it belongs to the piece that follows, by this way out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextPiece(pub WayOut);
