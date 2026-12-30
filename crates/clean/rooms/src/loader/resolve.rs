use crate::doors::DoorRule;
use actors::ActorFamily;
use render::{ColourOwner, SeenColours, TileColours};
use session::progress::{Condition, EnteredRoom, Progress, Version};
use tilemap::Placement;
use types::DoorwayId;

use crate::loader::content::{
    RoomPlan, SpeciesRow, StartPlacePlan, Tileset, TilesetId, VersionPlan,
};
use crate::loader::geometry::{BuiltRoom, LoaderContent};
use crate::loader::request::{Entrance, RoomId, RoomLoadRefusal, RoomLoadRequest, RoomVersion};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Entering {
    pub room_id: RoomId,
    pub doorway: Option<EnteredDoor>,
    pub place: Option<StartPlacePlan>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EnteredDoor {
    id: DoorwayId,
    room: RoomId,
    pub rule: DoorRule,
}

#[derive(Clone, Debug)]
pub(crate) struct SpeciesColours {
    pub owner: ColourOwner,
    pub colours: SeenColours,
}

#[derive(Clone, Debug)]
pub(crate) struct ContentsColours {
    pub beam: SeenColours,
    pub species: Vec<SpeciesColours>,
}

#[derive(Clone, Debug)]
pub(crate) struct Chosen {
    pub destination: RoomVersion,
    pub room: RoomPlan,
    pub plan: VersionPlan,
    pub tiles: TileColours,
    pub built: BuiltRoom,
    pub colours: ContentsColours,
}

fn room_plan(content: &LoaderContent, room_id: RoomId) -> Result<&RoomPlan, RoomLoadRefusal> {
    content
        .rooms
        .get(&room_id)
        .ok_or(RoomLoadRefusal::UnknownRoom)
}

impl LoaderContent {
    pub fn version_plan(&self, destination: RoomVersion) -> Result<&VersionPlan, RoomLoadRefusal> {
        room_plan(self, destination.room)?
            .version(destination.version)
            .ok_or(RoomLoadRefusal::UnknownVersion)
    }
}

fn doorway(content: &LoaderContent, id: DoorwayId) -> Result<EnteredDoor, RoomLoadRefusal> {
    content
        .doorways
        .get(&id)
        .map(|plan| EnteredDoor {
            id,
            room: plan.room,
            rule: plan.rule,
        })
        .ok_or(RoomLoadRefusal::UnknownDoorway)
}

fn tileset(content: &LoaderContent, id: TilesetId) -> Result<&Tileset, RoomLoadRefusal> {
    content
        .tilesets
        .get(&id)
        .ok_or(RoomLoadRefusal::UnknownTileset)
}

fn listed_colours(
    content: &LoaderContent,
    listed: SpeciesRow,
) -> Result<SpeciesColours, RoomLoadRefusal> {
    content
        .species
        .get(&listed.species)
        .copied()
        .map(|colours| SpeciesColours {
            owner: listed.owner,
            colours,
        })
        .ok_or(RoomLoadRefusal::UnknownSpecies)
}

fn species_colours(
    content: &LoaderContent,
    plan: &VersionPlan,
) -> Result<Vec<SpeciesColours>, RoomLoadRefusal> {
    let species: Vec<SpeciesColours> = Result::from_iter(
        plan.species
            .iter()
            .map(|&listed| listed_colours(content, listed)),
    )?;
    for row in &species {
        plan.owner_sets
            .holds(row.owner)
            .map_err(RoomLoadRefusal::UnknownColourOwner)?;
    }
    Ok(species)
}

fn validate_population_coverage(plan: &VersionPlan) -> Result<(), RoomLoadRefusal> {
    if plan
        .placements
        .iter()
        .any(|placement| matches!(placement, Placement::OtherPart))
    {
        Err(RoomLoadRefusal::PartNotTaken)
    } else {
        validate_family_coverage(plan)
    }
}

fn validate_family_coverage(plan: &VersionPlan) -> Result<(), RoomLoadRefusal> {
    if plan
        .population
        .iter()
        .any(|entry| matches!(entry.family, ActorFamily::Other { .. }))
    {
        Err(RoomLoadRefusal::FamilyNotTaken)
    } else {
        Ok(())
    }
}

fn door_into(entered: Option<EnteredDoor>, room_id: RoomId) -> Result<(), RoomLoadRefusal> {
    if matches!(entered, Some(door) if door.room != room_id) {
        Err(RoomLoadRefusal::ForeignDoorway)
    } else {
        Ok(())
    }
}

struct RoomStartTarget {
    room_id: RoomId,
    entrance: Entrance,
}

impl RoomStartTarget {
    fn from_request(
        request: RoomLoadRequest,
        content: &LoaderContent,
    ) -> Result<Self, RoomLoadRefusal> {
        Ok(match request {
            RoomLoadRequest::Into { room, entrance } => Self {
                room_id: room,
                entrance,
            },
            RoomLoadRequest::Named(start) => {
                let named = content.named_starts[start].ok_or(RoomLoadRefusal::UnsupportedStart)?;
                Self {
                    room_id: named.room,
                    entrance: Entrance::Place(named.place),
                }
            }
        })
    }
}

impl Entering {
    pub(crate) fn through(id: DoorwayId, content: &LoaderContent) -> Result<Self, RoomLoadRefusal> {
        let entered = doorway(content, id)?;
        let room_id = entered.room;
        let _ = room_plan(content, room_id)?;
        Ok(Self {
            room_id,
            doorway: Some(entered),
            place: None,
        })
    }

    pub(crate) fn start(
        request: RoomLoadRequest,
        content: &LoaderContent,
    ) -> Result<Self, RoomLoadRefusal> {
        let RoomStartTarget { room_id, entrance } =
            RoomStartTarget::from_request(request, content)?;
        let plan = content.rooms.get(&room_id);
        let place = match entrance {
            Entrance::Doorway(_) => None,
            Entrance::Place(place) => plan.and_then(|layout| layout.start_place(place)).copied(),
        };
        let entered_by = match entrance {
            Entrance::Doorway(id) => Some(id),
            Entrance::Place(_) => place.and_then(|placement| placement.doorway),
        };
        let entered = entered_by.map(|id| doorway(content, id)).transpose()?;
        let _ = plan.ok_or(RoomLoadRefusal::UnknownRoom)?;
        door_into(entered, room_id)?;
        if matches!(entrance, Entrance::Place(_)) && place.is_none() {
            Err(RoomLoadRefusal::UnknownStartPlace)
        } else {
            Ok(Self {
                room_id,
                doorway: entered,
                place,
            })
        }
    }

    fn version_for_run(&self, room: &RoomPlan, run: &Progress) -> Version {
        let entered = EnteredRoom {
            area: room.area,
            entered_by: self.doorway.map(|door| door.id),
        };
        entered.choose(
            run,
            &room
                .versions
                .iter()
                .map(|version| version.condition)
                .collect::<Vec<Condition>>(),
        )
    }

    pub(crate) fn choose(
        &self,
        content: &LoaderContent,
        run: &Progress,
    ) -> Result<Chosen, RoomLoadRefusal> {
        let room = room_plan(content, self.room_id)?;
        let version = self.version_for_run(room, run);
        let destination = RoomVersion {
            room: self.room_id,
            version,
        };
        let plan = content.version_plan(destination)?;
        let tileset = tileset(content, plan.tileset)?;
        let species = species_colours(content, plan)?;
        let built = content.geometry(destination)?;
        let beam = content
            .samus
            .beam(&run.inventory.beams_switched_on)
            .copied()
            .ok_or(RoomLoadRefusal::NoBeamColours)?;
        validate_population_coverage(plan)?;
        Ok(Chosen {
            destination,
            room: room.clone(),
            plan: plan.clone(),
            tiles: tileset.colours,
            built: built.clone(),
            colours: ContentsColours { beam, species },
        })
    }
}
