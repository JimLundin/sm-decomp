use core::ops::Deref;
use std::collections::BTreeMap;

use serde::Serialize;
use session::progress::Version;
use tilemap::{DoorContact, RoomCells, ScreensAtStart, ScreensSize};
use types::Pair;

use crate::doors::DoorCell;
use crate::loader::content::{LoaderPlans, RoomPlan, VersionPlan};
use crate::loader::request::{RoomId, RoomLoadRefusal, RoomVersion};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct LoaderContent {
    plans: LoaderPlans,
    #[serde(skip)]
    geometry: BTreeMap<RoomId, RoomGeometry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RoomGeometry {
    usual: Result<BuiltRoom, RoomLoadRefusal>,
    conditional: Vec<Result<BuiltRoom, RoomLoadRefusal>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct BuiltRoom {
    pub cells: RoomCells,
    pub size: ScreensSize,
    pub camera: camera::Room,
    pub door_cells: Vec<DoorCell>,
}

impl LoaderPlans {
    #[must_use]
    pub fn prepare(self) -> LoaderContent {
        let geometry = self
            .rooms
            .iter()
            .map(|(&id, room)| {
                let geometry = RoomGeometry {
                    usual: build(room, &room.usual, &self),
                    conditional: room
                        .versions
                        .iter()
                        .map(|version| build(room, &version.plan, &self))
                        .collect(),
                };
                (id, geometry)
            })
            .collect();
        LoaderContent {
            plans: self,
            geometry,
        }
    }
}

impl LoaderContent {
    #[must_use]
    pub fn into_plans(self) -> LoaderPlans {
        self.plans
    }

    pub(super) fn geometry(&self, destination: RoomVersion) -> Result<&BuiltRoom, RoomLoadRefusal> {
        let room = self
            .geometry
            .get(&destination.room)
            .ok_or(RoomLoadRefusal::UnknownRoom)?;
        let geometry = match destination.version {
            Version::Default => &room.usual,
            Version::Conditional(index) => room
                .conditional
                .get(index)
                .ok_or(RoomLoadRefusal::UnknownVersion)?,
        };
        geometry.as_ref().map_err(|&refusal| refusal)
    }
}

impl Deref for LoaderContent {
    type Target = LoaderPlans;

    fn deref(&self) -> &LoaderPlans {
        &self.plans
    }
}

fn build(
    room: &RoomPlan,
    plan: &VersionPlan,
    content: &LoaderPlans,
) -> Result<BuiltRoom, RoomLoadRefusal> {
    let Pair { x: across, y: down } = room.size;
    let own_screens = usize::from(across).saturating_mul(usize::from(down));
    if matches!(&plan.screens, ScreensAtStart::Preset(own) if own.len() != own_screens) {
        return Err(RoomLoadRefusal::ScreensNotRoomSize);
    }
    let size = Pair {
        x: usize::from(across),
        y: usize::from(down),
    };
    let camera = camera::Room::new(plan.screens.kinds().to_vec(), size, room.heights)
        .map_err(RoomLoadRefusal::CameraRoom)?;
    let held = ScreensSize::new(across, down).ok_or(RoomLoadRefusal::ScreensNotHeld)?;
    plan.cells
        .hold_placements(&plan.placements)
        .map_err(RoomLoadRefusal::PlacementOutside)?;
    let mut cells = plan.cells.clone();
    content
        .slope_shapes
        .place_packed(&mut cells, &plan.slopes)
        .map_err(RoomLoadRefusal::SlopeNotPlaced)?;
    let door_cells = door_cells(&cells, plan, content)?;
    Ok(BuiltRoom {
        cells,
        size: held,
        camera,
        door_cells,
    })
}

fn door_cells(
    cells: &RoomCells,
    plan: &VersionPlan,
    content: &LoaderPlans,
) -> Result<Vec<DoorCell>, RoomLoadRefusal> {
    let contacts = cells
        .room_door_contacts(&plan.blocks)
        .collect::<Result<Vec<_>, _>>()
        .map_err(RoomLoadRefusal::DoorCellRefused)?;
    if plan.blocks.doors.iter().any(|exit| {
        !contacts.iter().any(|&(_, contact)| {
            matches!(contact, DoorContact::NoPassage(place) | DoorContact::Passage { place, .. } if place == exit.key)
        })
    }) {
        return Err(RoomLoadRefusal::ExitWithoutDoorCell);
    }
    let dark_beyond = |exit| {
        content
            .doorways
            .get(&exit)
            .map(|doorway| doorway.items_dark)
            .ok_or(RoomLoadRefusal::ExitToUnknownDoorway(exit))
    };
    let mut door_cells = Vec::new();
    for contact in contacts {
        door_cells.extend(DoorCell::from_contact(contact, dark_beyond)?);
    }
    Ok(door_cells)
}
