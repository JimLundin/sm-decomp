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
        cells
            .room_door_contacts(content)
            .into_iter()
            .filter_map(|row| match row {
                Ok(located) => Self::from_contact(located.cell, located.contact, &mut dark_beyond)
                    .map_err(Unlisted::Beyond)
                    .transpose(),
                Err(refusal) => Some(Err(Unlisted::Refused(refusal))),
            })
            .collect()
    }

    pub(crate) fn from_contact<E>(
        cell: Cell,
        contact: DoorContact,
        mut dark_beyond: impl FnMut(DoorwayId) -> Result<ItemVisibility, E>,
    ) -> Result<Option<Self>, E> {
        let relation = match contact {
            DoorContact::Passage { exit, .. } => Some(Leads::Doorway {
                doorway: exit,
                items_dark: dark_beyond(exit)?,
            }),
            DoorContact::NoPassage(_) => Some(Leads::Nowhere),
            DoorContact::NotDoor => None,
        };
        Ok(relation.map(|leads| Self { cell, leads }))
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
        self.reached
            .iter()
            .rev()
            .find_map(|touch| match self.leads_from(touch.cell)? {
                Leads::Doorway {
                    doorway,
                    items_dark,
                } => Some(Door {
                    doorway,
                    items_dark: if self.here_dark.is_dark() || items_dark.is_dark() {
                        ItemVisibility::Dark
                    } else {
                        ItemVisibility::Visible
                    },
                }),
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
