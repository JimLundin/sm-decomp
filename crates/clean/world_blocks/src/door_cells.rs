use types::room_cell::{CellKind, DoorPlace, Mark, RoomCell};
use types::{Cell, DoorwayId};

use crate::cells::RoomCells;
use crate::content::{DoorLeads, RoomContent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorContact {
    NotDoor,
    NoPassage(DoorPlace),
    Passage { place: DoorPlace, exit: DoorwayId },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorRefusal {
    Outside(Cell),
    MissingMark,
    Unlisted(DoorPlace),
}

impl DoorContact {
    pub(crate) fn at(cell: &RoomCell, content: &RoomContent) -> Result<Self, DoorRefusal> {
        if cell.kind != CellKind::Door {
            return Ok(Self::NotDoor);
        }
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

impl RoomCells {
    pub fn place_doors(&mut self, content: &RoomContent) -> Result<(), DoorRefusal> {
        for door in &content.doors {
            for &at in &door.footprint {
                let cell = self.get_mut(at).ok_or(DoorRefusal::Outside(at))?;
                cell.kind = CellKind::Door;
                let flag =
                    matches!(cell.mark, Mark::Door(mark) if mark.door == door.key && mark.flag);
                cell.mark = Mark::Door(types::room_cell::DoorMark {
                    door: door.key,
                    flag,
                });
            }
        }
        Ok(())
    }

    pub fn door_contact(
        &self,
        content: &RoomContent,
        at: Cell,
    ) -> Result<DoorContact, DoorRefusal> {
        DoorContact::at(self.get(at).ok_or(DoorRefusal::Outside(at))?, content)
    }

    pub fn door_passage(
        &self,
        content: &RoomContent,
        reached: impl IntoIterator<Item = Cell>,
    ) -> Result<Option<DoorwayId>, DoorRefusal> {
        // Spec: LastDoorWins.
        reached.into_iter().try_fold(None, |previous, at| {
            Ok(match self.door_contact(content, at)? {
                DoorContact::Passage { exit, .. } => Some(exit),
                DoorContact::NotDoor | DoorContact::NoPassage(_) => previous,
            })
        })
    }
}
