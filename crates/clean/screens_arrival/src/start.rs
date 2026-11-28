//! What the arrival reads: the new game's start, her suit's colours, the screen's goal colours
//! and what the start's loading reports each frame.

use enum_map::Enum;
use types::{Pair, Px, RowColours, StationId};

/// The new game's start (content): where it puts her and the view, the station she starts
/// from, and the start's own goal colours for her block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// Her place in the start room as it loads her, in pixels.
    pub place: Pair<Px>,
    /// The view's place in the start room as it loads, in pixels.
    pub view: Pair<Px>,
    /// The station she starts from, one of the start's area.
    pub station: StationId,
    /// The start's own goal colours for her block, 192 to 207, in order (not her suit's).
    pub own: RowColours,
}

/// Her suit's sixteen colours as it stands (samus-appearance's content), in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuitColours(pub RowColours);

/// What the start's loading reports on a frame. When each happens is the loading's, so the
/// caller says so on the one frame it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum LoadingNews {
    /// The loader begins the room's music pause, the pause before the status bar goes up.
    MusicPauseBegins,
    /// The game has made the start ready: the room in place with its enemies, the HUD up, the
    /// room's music loaded.
    StartReady,
}
