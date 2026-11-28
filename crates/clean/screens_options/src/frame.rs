//! What a frame end brings the menu, and what it reports beyond the State.

use enum_map::Enum;
use types::Set;
use types::options::{Settings, WayOut};

/// A button of the pad. The menu answers each itself (`OptionsButtons`), so the caller binds
/// none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Button {
    /// The A button.
    A,
    /// The B button.
    B,
    /// The X button.
    X,
    /// The Y button.
    Y,
    /// The left shoulder button.
    L,
    /// The right shoulder button.
    R,
    /// Start.
    Start,
    /// Select.
    Select,
    /// Up on the pad.
    Up,
    /// Down on the pad.
    Down,
    /// Left on the pad.
    Left,
    /// Right on the pad.
    Right,
}

/// The pad's buttons just pressed as a finished frame began.
pub type Pressed = Set<Button>;

/// How a frame ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameEnd {
    /// The game had its work done: a finished frame, with the buttons just pressed as it began.
    Finished(Pressed),
    /// The game was still at its work: nothing changes.
    Busy,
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
