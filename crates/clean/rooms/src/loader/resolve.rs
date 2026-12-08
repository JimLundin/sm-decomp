use actors::ActorFamily;
use render::{ColourOwner, OwnerSets, SeenColours};
use session::progress::{Condition, EnteredRoom, Progress, RoomStates, Version};
use tilemap::{DoorContact, Placement, RoomCells, ScreensAtStart, ScreensSize};
use types::{DoorwayId, Pair};

use crate::doors::{DoorCell, Unlisted};
use crate::loader::content::{
    DoorwayPlan, LoaderContent, RoomPlan, StartPlacePlan, Tileset, VersionPlan,
};
use crate::loader::request::{Entrance, RoomId, RoomLoadRefusal, RoomLoadRequest};
use crate::loader::state::RoomVersion;

#[derive(Clone, Copy, Debug)]
pub struct RoomAndEntrance<'c> {
    pub room_id: RoomId,
    pub room: &'c RoomPlan,
    pub doorway: Option<(DoorwayId, &'c DoorwayPlan)>,
    pub place: Option<&'c StartPlacePlan>,
}

/// The room the version's cells, screens and door cells build, as its owners take it.
#[derive(Clone, Debug)]
pub struct BuiltRoom {
    pub cells: RoomCells,
    pub size: ScreensSize,
    pub camera: camera::Room,
    pub door_cells: Vec<DoorCell>,
}

/// The colours the contents lay beyond her own: her beam's, and each species' owner and
/// colours, in the version's list order.
#[derive(Clone, Debug)]
pub struct ContentsColours<'c> {
    pub beam: &'c SeenColours,
    pub species: Vec<(ColourOwner, &'c SeenColours)>,
}

/// The turn that chooses the version: the version and everything it names, checked in the
/// Boundary's order.
#[derive(Clone, Debug)]
pub struct Chosen<'c> {
    pub destination: RoomVersion,
    pub plan: &'c VersionPlan,
    pub tileset: &'c Tileset,
    pub built: BuiltRoom,
    pub colours: ContentsColours<'c>,
}

pub const fn refuse_if(refused: bool, refusal: RoomLoadRefusal) -> Result<(), RoomLoadRefusal> {
    if refused { Err(refusal) } else { Ok(()) }
}

pub fn doorway(
    content: &LoaderContent,
    id: DoorwayId,
) -> Result<(DoorwayId, &DoorwayPlan), RoomLoadRefusal> {
    content
        .doorways
        .get(&id)
        .map(|plan| (id, plan))
        .ok_or(RoomLoadRefusal::UnknownDoorway)
}

fn room(content: &LoaderContent, id: RoomId) -> Result<&RoomPlan, RoomLoadRefusal> {
    content.rooms.get(&id).ok_or(RoomLoadRefusal::UnknownRoom)
}

/// The destination's version, as a later call finds it.
pub fn version_plan(
    content: &LoaderContent,
    destination: RoomVersion,
) -> Result<&VersionPlan, RoomLoadRefusal> {
    room(content, destination.room)?
        .version(destination.version)
        .ok_or(RoomLoadRefusal::UnknownVersion)
}

pub fn tileset<'c>(
    content: &'c LoaderContent,
    plan: &VersionPlan,
) -> Result<&'c Tileset, RoomLoadRefusal> {
    content
        .tilesets
        .get(&plan.tileset)
        .ok_or(RoomLoadRefusal::UnknownTileset)
}

/// Each species' owner and colours: every species has colours, then every owner a set.
fn species<'c>(
    content: &'c LoaderContent,
    plan: &VersionPlan,
    sets: &OwnerSets,
) -> Result<Vec<(ColourOwner, &'c SeenColours)>, RoomLoadRefusal> {
    let species = plan
        .species
        .iter()
        .map(|listed| {
            content
                .species
                .get(&listed.species)
                .map(|colours| (listed.owner, colours))
                .ok_or(RoomLoadRefusal::UnknownSpecies)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for &(owner, _) in &species {
        sets.holds(owner)
            .map_err(RoomLoadRefusal::UnknownColourOwner)?;
    }
    Ok(species)
}

fn beam<'c>(
    content: &'c LoaderContent,
    run: &Progress,
) -> Result<&'c SeenColours, RoomLoadRefusal> {
    content
        .her
        .beam(&run.inventory.beams_switched_on)
        .ok_or(RoomLoadRefusal::NoBeamColours)
}

/// The contents' colours, as the contents call finds them.
pub fn contents_colours<'c>(
    content: &'c LoaderContent,
    plan: &VersionPlan,
    sets: &OwnerSets,
    run: &Progress,
) -> Result<ContentsColours<'c>, RoomLoadRefusal> {
    let species = species(content, plan, sets)?;
    Ok(ContentsColours {
        beam: beam(content, run)?,
        species,
    })
}

/// `PartNotTaken` and `FamilyNotTaken`: a placement or a family no clean model takes yet.
fn taken(plan: &VersionPlan) -> Result<(), RoomLoadRefusal> {
    let part_not_taken = plan
        .placements
        .iter()
        .any(|placement| matches!(placement, Placement::OtherPart));
    refuse_if(part_not_taken, RoomLoadRefusal::PartNotTaken)?;
    let family_not_taken = plan
        .population
        .iter()
        .any(|entry| matches!(entry.family, ActorFamily::Other(_)));
    refuse_if(family_not_taken, RoomLoadRefusal::FamilyNotTaken)
}

impl<'c> RoomAndEntrance<'c> {
    pub fn through(
        doorway: (DoorwayId, &'c DoorwayPlan),
        content: &'c LoaderContent,
    ) -> Result<Self, RoomLoadRefusal> {
        let room_id = doorway.1.room;
        Ok(Self {
            room_id,
            room: room(content, room_id)?,
            doorway: Some(doorway),
            place: None,
        })
    }

    pub fn start(
        request: RoomLoadRequest,
        content: &'c LoaderContent,
    ) -> Result<Self, RoomLoadRefusal> {
        let (room_id, entrance) = match request {
            RoomLoadRequest::Into { room, entrance } => (room, entrance),
            RoomLoadRequest::Named(start) => {
                let named = content.named_starts[start].ok_or(RoomLoadRefusal::UnsupportedStart)?;
                (named.room, Entrance::Place(named.place))
            }
        };
        let plan = content.rooms.get(&room_id);
        let place = match entrance {
            Entrance::Doorway(_) => None,
            Entrance::Place(place) => plan.and_then(|plan| plan.start_place(place)),
        };
        let entered_by = match entrance {
            Entrance::Doorway(id) => Some(id),
            Entrance::Place(_) => place.and_then(|place| place.doorway),
        };
        let entered = entered_by.map(|id| doorway(content, id)).transpose()?;
        let plan = room(content, room_id)?;
        let into_other = entered.is_some_and(|(_, leads)| leads.room != room_id);
        refuse_if(into_other, RoomLoadRefusal::DoorwayIntoOtherRoom)?;
        let place_unknown = matches!(entrance, Entrance::Place(_)) && place.is_none();
        refuse_if(place_unknown, RoomLoadRefusal::UnknownStartPlace)?;
        Ok(Self {
            room_id,
            room: plan,
            doorway: entered,
            place,
        })
    }

    /// `RoomLoadChoosesVersion`: run-progress's choice, entered by the entrance's doorway.
    fn version(&self, run: &Progress) -> Version {
        let conditions: Vec<Condition> = self
            .room
            .versions
            .iter()
            .map(|version| version.condition)
            .collect();
        let entered = EnteredRoom {
            area: self.room.area,
            entered_by: self.doorway.map(|(id, _)| id),
        };
        RoomStates {
            conditional: &conditions,
        }
        .choose(run, entered)
    }

    /// Chooses the version and checks it and everything it names, in the Boundary's order.
    pub fn choose(
        &self,
        content: &'c LoaderContent,
        sets: &OwnerSets,
        run: &Progress,
    ) -> Result<Chosen<'c>, RoomLoadRefusal> {
        let version = self.version(run);
        let plan = self
            .room
            .version(version)
            .ok_or(RoomLoadRefusal::UnknownVersion)?;
        let tileset = tileset(content, plan)?;
        let species = species(content, plan, sets)?;
        let built = self.build(plan, content)?;
        let beam = beam(content, run)?;
        taken(plan)?;
        Ok(Chosen {
            destination: RoomVersion {
                room: self.room_id,
                version,
            },
            plan,
            tileset,
            built,
            colours: ContentsColours { beam, species },
        })
    }

    fn build(
        &self,
        plan: &VersionPlan,
        content: &LoaderContent,
    ) -> Result<BuiltRoom, RoomLoadRefusal> {
        let Pair { x: across, y: down } = self.room.size;
        let own_screens = usize::from(across).saturating_mul(usize::from(down));
        let preset_off_size =
            matches!(&plan.screens, ScreensAtStart::Preset(own) if own.len() != own_screens);
        refuse_if(preset_off_size, RoomLoadRefusal::ScreensNotRoomSize)?;
        let size = Pair {
            x: usize::from(across),
            y: usize::from(down),
        };
        let camera = camera::Room::new(plan.screens.kinds().to_vec(), size, self.room.heights)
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
        let every_cell = (0..cells.cells().len()).filter_map(|count| cells.cell_at(count));
        let contacts = cells
            .door_contacts(&plan.blocks, every_cell)
            .map_err(RoomLoadRefusal::DoorCellRefused)?;
        let exit_alone = plan.blocks.doors.iter().any(|exit| {
            !contacts.iter().any(|contact| match *contact {
                DoorContact::NoPassage(place) | DoorContact::Passage { place, .. } => {
                    place == exit.key
                }
                DoorContact::NotDoor => false,
            })
        });
        refuse_if(exit_alone, RoomLoadRefusal::ExitWithoutDoorCell)?;
        let dark_beyond = |exit| {
            content
                .doorways
                .get(&exit)
                .map(|doorway| doorway.items_dark)
                .ok_or(exit)
        };
        let door_cells = DoorCell::of_room(&cells, &plan.blocks, dark_beyond).map_err(
            |unlisted| match unlisted {
                Unlisted::Refused(refusal) => RoomLoadRefusal::DoorCellRefused(refusal),
                Unlisted::Beyond(exit) => RoomLoadRefusal::ExitToUnknownDoorway(exit),
            },
        )?;
        Ok(BuiltRoom {
            cells,
            size: held,
            camera,
            door_cells,
        })
    }
}
