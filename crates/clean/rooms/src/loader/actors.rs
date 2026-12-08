use actors::Clearing;

use crate::loader::request::RoomLoadProgress;

impl RoomLoadProgress {
    const fn gone(self) -> Option<usize> {
        match self {
            Self::Setup => Some(0),
            Self::Gone(gone) => Some(gone.get()),
            Self::Graphics | Self::Placed(_) | Self::Done => None,
        }
    }

    #[must_use]
    pub fn has_graphics(self) -> bool {
        self >= Self::Graphics
    }

    #[must_use]
    pub fn placed_of(self, count: usize) -> usize {
        match self {
            Self::Setup | Self::Gone(_) | Self::Graphics => 0,
            Self::Placed(placed) => placed.get().min(count),
            Self::Done => count,
        }
    }

    #[must_use]
    pub fn clearing_since(self, was: Self) -> Option<Clearing> {
        match (was.gone(), self.gone()) {
            (None, _) => None,
            (Some(_), None) => Some(Clearing::Whole),
            (Some(before), Some(after)) => after
                .checked_sub(before)
                .filter(|&newly| newly != 0)
                .map(Clearing::Leave),
        }
    }
}
