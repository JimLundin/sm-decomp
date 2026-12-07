use types::{Cell, DoorwayId, Touch};

use crate::doors::passage::Door;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leads {
    Doorway {
        doorway: DoorwayId,
        items_dark: bool,
    },
    Nowhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorCell {
    pub cell: Cell,
    pub leads: Leads,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameOfPlay<'a> {
    pub reached: &'a [Touch],
    pub door_cells: &'a [DoorCell],
    pub here_dark: bool,
}

impl FrameOfPlay<'_> {
    #[must_use]
    pub fn door_gone_through(&self) -> Option<Door> {
        let (doorway, dark_there) = self.last_doorway_reached()?;
        Some(Door {
            doorway,
            items_dark: self.here_dark || dark_there,
        })
    }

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

    fn leads_from(&self, cell: Cell) -> Option<Leads> {
        self.door_cells
            .iter()
            .find(|door| door.cell == cell)
            .map(|door| door.leads)
    }
}
