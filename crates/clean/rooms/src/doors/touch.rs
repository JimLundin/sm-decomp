use serde::{Deserialize, Serialize};
use tilemap::{DoorContact, DoorRefusal, RoomCells, RoomContent};
use types::{Cell, DoorwayId, Touch};

use crate::doors::passage::{Door, ItemVisibility};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leads {
    Doorway {
        doorway: DoorwayId,
        items_dark: ItemVisibility,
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
        mut dark_beyond: impl FnMut(DoorwayId) -> Result<ItemVisibility, E>,
    ) -> Result<Vec<Self>, Unlisted<E>> {
        let mut listed = Vec::new();
        for contact in cells.room_door_contacts(content) {
            let response = contact.map_err(Unlisted::Refused)?;
            listed
                .extend(Self::from_contact(response, &mut dark_beyond).map_err(Unlisted::Beyond)?);
        }
        Ok(listed)
    }

    pub(crate) fn from_contact<E>(
        (cell, contact): (Cell, DoorContact),
        mut dark_beyond: impl FnMut(DoorwayId) -> Result<ItemVisibility, E>,
    ) -> Result<Option<Self>, E> {
        let leads = match contact {
            DoorContact::Passage { exit, .. } => Leads::Doorway {
                doorway: exit,
                items_dark: dark_beyond(exit)?,
            },
            DoorContact::NoPassage(_) => Leads::Nowhere,
            DoorContact::NotDoor => return Ok(None),
        };
        Ok(Some(Self { cell, leads }))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameOfPlay<'a> {
    pub reached: &'a [Touch],
    pub door_cells: &'a [DoorCell],
    pub here_dark: ItemVisibility,
}

impl FrameOfPlay<'_> {
    #[must_use]
    pub fn door_gone_through(&self) -> Option<Door> {
        let (doorway, dark_there) = self.last_doorway_reached()?;
        Some(Door {
            doorway,
            items_dark: if self.here_dark.is_dark() || dark_there.is_dark() {
                ItemVisibility::Dark
            } else {
                ItemVisibility::Visible
            },
        })
    }

    fn last_doorway_reached(&self) -> Option<(DoorwayId, ItemVisibility)> {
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
