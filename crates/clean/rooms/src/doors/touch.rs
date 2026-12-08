use serde::{Deserialize, Serialize};
use tilemap::{DoorContact, DoorRefusal, RoomCells, RoomContent};
use types::{Cell, DoorwayId, Touch};

use crate::doors::passage::Door;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leads {
    Doorway {
        doorway: DoorwayId,
        items_dark: bool,
    },
    Nowhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoorCell {
    pub cell: Cell,
    pub leads: Leads,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlisted<E> {
    Refused(DoorRefusal),
    Beyond(E),
}

impl DoorCell {
    pub fn of_room<E>(
        cells: &RoomCells,
        content: &RoomContent,
        mut dark_beyond: impl FnMut(DoorwayId) -> Result<bool, E>,
    ) -> Result<Vec<Self>, Unlisted<E>> {
        let mut listed = Vec::new();
        for at in (0..cells.cells().len()).filter_map(|count| cells.cell_at(count)) {
            let leads = match cells.door_contact(content, at).map_err(Unlisted::Refused)? {
                DoorContact::Passage { exit, .. } => Leads::Doorway {
                    doorway: exit,
                    items_dark: dark_beyond(exit).map_err(Unlisted::Beyond)?,
                },
                DoorContact::NoPassage(_) => Leads::Nowhere,
                DoorContact::NotDoor => continue,
            };
            listed.push(Self { cell: at, leads });
        }
        Ok(listed)
    }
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
