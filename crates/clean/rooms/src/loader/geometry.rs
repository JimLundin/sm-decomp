use core::ops::Deref;
use std::collections::BTreeMap;

use serde::Serialize;
use session::progress::Version;
use tilemap::{
    DoorContact, DoorRefusal, LocatedDoorContact, Places, RoomCells, Screens, ScreensAtStart,
    ScreensSize, State,
};
use types::{DoorwayId, Pair};

use crate::doors::{DoorCell, ItemVisibility};
use crate::loader::content::{LoaderPlans, RoomPlan, VersionPlan};
use crate::loader::request::{RoomId, RoomLoadRefusal, RoomVersion};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoaderContent {
    plans: LoaderPlans,
    geometry: BTreeMap<RoomId, RoomGeometry>,
}

impl Serialize for LoaderContent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.plans.serialize(serializer)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RoomGeometry {
    usual: Result<BuiltRoom, RoomLoadRefusal>,
    conditional: Vec<Result<BuiltRoom, RoomLoadRefusal>>,
}

impl RoomGeometry {
    fn build(room: &RoomPlan, plans: &LoaderPlans) -> Self {
        Self {
            usual: build(room, &room.usual, plans),
            conditional: room
                .versions
                .iter()
                .map(|version| build(room, &version.plan, plans))
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltRoom {
    blocks: State,
    screens: ScreensAtStart,
    camera: camera::Room,
    door_cells: Vec<DoorCell>,
}

impl BuiltRoom {
    #[must_use]
    pub fn start_blocks(&self, preceding_screens: Option<&Screens>) -> State {
        let State {
            cells,
            places,
            screens,
        } = &self.blocks;
        State {
            cells: cells.clone(),
            places: places.clone(),
            screens: match preceding_screens {
                Some(preceding) => {
                    Screens::at_room_start(screens.size, &self.screens, Some(preceding))
                }
                None => self.blocks.screens,
            },
        }
    }

    #[must_use]
    pub const fn camera(&self) -> &camera::Room {
        &self.camera
    }

    #[must_use]
    pub fn door_cells(&self) -> &[DoorCell] {
        &self.door_cells
    }
}

impl LoaderPlans {
    #[must_use]
    pub fn prepare(self) -> LoaderContent {
        let geometry = self
            .rooms
            .iter()
            .map(|(&id, room)| (id, RoomGeometry::build(room, &self)))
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
    let screens = &plan.screens;
    if matches!(screens, ScreensAtStart::Preset(own) if own.len() != own_screens) {
        Err(RoomLoadRefusal::ScreenCountMismatch)
    } else {
        build_sized(room, plan, content)
    }
}

fn build_sized(
    room: &RoomPlan,
    plan: &VersionPlan,
    content: &LoaderPlans,
) -> Result<BuiltRoom, RoomLoadRefusal> {
    let Pair { x: across, y: down } = room.size;
    let size = Pair {
        x: usize::from(across),
        y: usize::from(down),
    };
    let camera = camera::Room::new(plan.screens.kinds().len(), size, room.heights)
        .map_err(RoomLoadRefusal::CameraRoom)?;
    let held = ScreensSize::new(across, down).ok_or(RoomLoadRefusal::ScreensNotHeld)?;
    let mut cells = plan.cells.clone();
    let door_cells = content
        .slope_shapes
        .place_packed(&mut cells, &plan.slopes)
        .map_err(RoomLoadRefusal::SlopeNotPlaced)
        .and_then(|()| door_cells(&cells, plan, content));
    let mut blocks = State {
        cells,
        places: Places::default(),
        screens: Screens::at_room_start(held, &plan.screens, None),
    };
    blocks
        .start_placements(&plan.placements)
        .map_err(RoomLoadRefusal::PlacementOutside)?;
    Ok(BuiltRoom {
        blocks,
        screens: plan.screens.clone(),
        camera,
        door_cells: door_cells?,
    })
}

fn door_cells(
    cells: &RoomCells,
    plan: &VersionPlan,
    content: &LoaderPlans,
) -> Result<Vec<DoorCell>, RoomLoadRefusal> {
    let contacts = cells
        .room_door_contacts(&plan.blocks)
        .into_iter()
        .collect::<Result<Vec<LocatedDoorContact>, DoorRefusal>>()
        .map_err(RoomLoadRefusal::DoorCellRefused)?;
    if plan.blocks.doors.exits().iter().any(|exit|
        !contacts.iter().any(|&LocatedDoorContact { contact, .. }|
            matches!(contact, DoorContact::NoPassage(place) | DoorContact::Passage { place, .. } if place == exit.key)
        )
    ) {
        Err(RoomLoadRefusal::DoorlessExit)
    } else {
        contacts
            .into_iter()
            .filter_map(|row| {
                DoorCell::from_contact(row.cell, row.contact, |exit| dark_beyond(content, exit))
                    .transpose()
            })
            .collect()
    }
}

fn dark_beyond(content: &LoaderPlans, exit: DoorwayId) -> Result<ItemVisibility, RoomLoadRefusal> {
    content
        .doorways
        .get(&exit)
        .map(|doorway| doorway.items_dark)
        .ok_or(RoomLoadRefusal::UnknownExitDoorway(exit))
}
