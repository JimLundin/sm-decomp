//! The touch that starts a passage: which door cells her frame of play reached, and the door she
//! goes through.

use types::{Cell, DoorwayId, Touch};

use crate::passage::Door;

/// Where a door cell leads, as the room's door cells give it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leads {
    /// To a doorway: a door she can go through.
    Doorway {
        /// The doorway.
        doorway: DoorwayId,
        /// The doorway's room keeps the items dark.
        items_dark: bool,
    },
    /// Nowhere, as a lift's door does: it starts no passage.
    Nowhere,
}

/// A cell of the room that is a door as the room's cells stand this frame, and where it leads.
/// A cell is at most one door; a cell not listed is no door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorCell {
    /// The cell.
    pub cell: Cell,
    /// Where it leads.
    pub leads: Leads,
}

/// What a frame of play brings the touch: the cells she reached, the room's door cells, and
/// whether the room she is in keeps the items dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameOfPlay<'a> {
    /// The cells her moves and looks reached, in the order they reached them (samus-movement's
    /// `TouchedCells`); a cell that stands for another comes as the cell it stands for.
    pub reached: &'a [Touch],
    /// The room's door cells (the world's records).
    pub door_cells: &'a [DoorCell],
    /// The room she is in keeps the items dark (the room's content).
    pub here_dark: bool,
}

impl FrameOfPlay<'_> {
    /// `TheTouch`: the door she goes through, if she reached a door cell that leads to a
    /// doorway; a look's reach counts as a move's, and a door that leads nowhere starts none.
    /// It holds the items dark when the room she is in or the doorway's room keeps them dark.
    #[must_use]
    pub fn door_gone_through(&self) -> Option<Door> {
        let (doorway, dark_there) = self.last_doorway_reached()?;
        Some(Door {
            doorway,
            items_dark: self.here_dark || dark_there,
        })
    }

    /// `LastDoorWins`: of the door cells to doorways she reached this frame, the last in the
    /// order she reached them names the doorway, whatever came before or after it that leads
    /// nowhere. So the cells are searched from her last reach back.
    fn last_doorway_reached(&self) -> Option<(DoorwayId, bool)> {
        self.reached
            .iter()
            .rev()
            .find_map(|touch| match self.leads_from(touch.cell)? {
                Leads::Doorway {
                    doorway,
                    items_dark,
                } => Some((doorway, items_dark)),
                Leads::Nowhere => None,
            })
    }

    /// Where the door at a cell leads, or none where the cell is no door.
    fn leads_from(&self, cell: Cell) -> Option<Leads> {
        self.door_cells
            .iter()
            .find(|door| door.cell == cell)
            .map(|door| door.leads)
    }
}
