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

    const fn placed_of_some(self) -> Option<usize> {
        match self {
            Self::Graphics => Some(0),
            Self::Placed(placed) => Some(placed.get()),
            Self::Setup | Self::Gone(_) | Self::Done => None,
        }
    }

    #[must_use]
    pub const fn has_graphics(self) -> bool {
        self.gone().is_none()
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

    #[must_use]
    pub const fn furthest(self, was: Self) -> Self {
        let further = match (was.gone(), self.gone()) {
            (Some(before), Some(after)) => after > before,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => match (was.placed_of_some(), self.placed_of_some()) {
                (None, _) => false,
                (Some(_), None) => true,
                (Some(before), Some(after)) => after > before,
            },
        };
        if further { self } else { was }
    }
}
