use serde::{Deserialize, Serialize};
use types::room_cell::{CellKind, DoorMark, DoorPlace, Mark, RoomCell, RoomMarkFlag};
use types::{Cell, DoorwayId};

use crate::cells::RoomCells;
use crate::content::{DoorLeads, RoomContent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorContact {
    NotDoor,
    NoPassage(DoorPlace),
    Passage { place: DoorPlace, exit: DoorwayId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DoorRefusal {
    Outside(Cell),
    MissingMark,
    Unlisted(DoorPlace),
}

impl DoorContact {
    pub(crate) fn at(cell: &RoomCell, content: &RoomContent) -> Result<Self, DoorRefusal> {
        if cell.kind == CellKind::Door {
            Self::at_door(cell, content)
        } else {
            Ok(Self::NotDoor)
        }
    }

    fn at_door(cell: &RoomCell, content: &RoomContent) -> Result<Self, DoorRefusal> {
        let Mark::Door(mark) = cell.mark else {
            return Err(DoorRefusal::MissingMark);
        };
        let place = mark.door;
        match content.door(place) {
            Some(DoorLeads::Nowhere) => Ok(Self::NoPassage(place)),
            Some(DoorLeads::ToAnotherRoom(exit)) => Ok(Self::Passage { place, exit }),
            None => Err(DoorRefusal::Unlisted(place)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocatedDoorContact {
    pub cell: Cell,
    pub contact: DoorContact,
}

impl LocatedDoorContact {
    fn of(at: Cell, cell: &RoomCell, content: &RoomContent) -> Result<Self, DoorRefusal> {
        let contact = DoorContact::at(cell, content)?;
        Ok(Self { cell: at, contact })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorStamp {
    pub door: DoorPlace,
    pub at: Cell,
}

impl RoomCells {
    pub fn place_doors(
        &mut self,
        footprint_cells: impl IntoIterator<Item = DoorStamp>,
    ) -> Result<(), DoorRefusal> {
        let placements = footprint_cells
            .into_iter()
            .map(|stamp| self.door_stamp(stamp))
            .collect::<Result<Vec<DoorStamp>, DoorRefusal>>()?;
        for DoorStamp { door, at } in placements {
            let cell = self.get(at).ok_or(DoorRefusal::Outside(at))?;
            let _ = self.replace(at, stamped_door(cell, door));
        }
        Ok(())
    }

    fn door_stamp(&self, stamp: DoorStamp) -> Result<DoorStamp, DoorRefusal> {
        let _ = self.get(stamp.at).ok_or(DoorRefusal::Outside(stamp.at))?;
        Ok(stamp)
    }

    pub fn door_contact(
        &self,
        content: &RoomContent,
        at: Cell,
    ) -> Result<DoorContact, DoorRefusal> {
        let Some(cell) = self.get(at) else {
            return Ok(DoorContact::NotDoor);
        };
        DoorContact::at(cell, content)
    }

    pub fn room_door_contacts(
        &self,
        content: &RoomContent,
    ) -> impl Iterator<Item = Result<LocatedDoorContact, DoorRefusal>> {
        self.iter_cells()
            .filter(|(_, cell)| cell.kind == CellKind::Door)
            .map(|(at, cell)| LocatedDoorContact::of(at, cell, content))
    }

    pub fn door_contacts(
        &self,
        content: &RoomContent,
        reached: impl IntoIterator<Item = Cell>,
    ) -> Result<Vec<DoorContact>, DoorRefusal> {
        reached
            .into_iter()
            .map(|at| self.door_contact(content, at))
            .collect()
    }
}

const fn door_mark(mark: &Mark) -> Option<DoorMark> {
    match mark {
        &Mark::Door(door) => Some(door),
        Mark::Number(_) | Mark::Slope(_) | Mark::Reach(_) | Mark::Reacting(_) => None,
    }
}

fn stamped_door(cell: &RoomCell, door: DoorPlace) -> RoomCell {
    let flag = match door_mark(&cell.mark).filter(|mark| mark.door == door) {
        Some(mark) => mark.flag,
        None => RoomMarkFlag::Clear,
    };
    RoomCell {
        kind: CellKind::Door,
        mark: Mark::Door(DoorMark { door, flag }),
        look: cell.look,
    }
}
