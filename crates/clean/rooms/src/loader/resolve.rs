use crate::doors::DoorRule;
use actors::ActorFamily;
use render::{ColourOwner, OwnerSets, SeenColours};
use session::progress::{EnteredRoom, Progress, Version};
use tilemap::Placement;
use types::DoorwayId;

use crate::loader::content::{RoomPlan, StartPlacePlan, Tileset, TilesetId, VersionPlan};
use crate::loader::geometry::{BuiltRoom, LoaderContent};
use crate::loader::request::{Entrance, RoomId, RoomLoadRefusal, RoomLoadRequest, RoomVersion};

#[derive(Clone, Copy, Debug)]
pub(crate) struct RoomAndEntrance<'c> {
    pub room_id: RoomId,
    pub room: &'c RoomPlan,
    pub doorway: Option<EnteredDoor>,
    pub place: Option<&'c StartPlacePlan>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct EnteredDoor {
    id: DoorwayId,
    room: RoomId,
    pub rule: DoorRule,
}

#[derive(Clone, Debug)]
pub(crate) struct SpeciesColours<'c> {
    pub owner: ColourOwner,
    pub colours: &'c SeenColours,
}

#[derive(Clone, Debug)]
pub(crate) struct ContentsColours<'c> {
    pub beam: &'c SeenColours,
    pub species: Vec<SpeciesColours<'c>>,
}

#[derive(Clone, Debug)]
pub(crate) struct Chosen<'c> {
    pub destination: RoomVersion,
    pub plan: &'c VersionPlan,
    pub tileset: &'c Tileset,
    pub built: &'c BuiltRoom,
    pub colours: ContentsColours<'c>,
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

fn species_colours<'c>(
    content: &'c LoaderContent,
    plan: &VersionPlan,
    sets: &OwnerSets,
) -> Result<Vec<SpeciesColours<'c>>, RoomLoadRefusal> {
    let species = plan
        .species
        .iter()
        .map(|listed| {
            content
                .species
                .get(&listed.species)
                .map(|colours| SpeciesColours {
                    owner: listed.owner,
                    colours,
                })
                .ok_or(RoomLoadRefusal::UnknownSpecies)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for row in &species {
        sets.holds(row.owner)
            .map_err(RoomLoadRefusal::UnknownColourOwner)?;
    }
    Ok(species)
}

fn validate_population_coverage(plan: &VersionPlan) -> Result<(), RoomLoadRefusal> {
    let part_not_taken = plan
        .placements
        .iter()
        .any(|placement| matches!(placement, Placement::OtherPart));
    if part_not_taken {
        return Err(RoomLoadRefusal::PartNotTaken);
    }
    let family_not_taken = plan
        .population
        .iter()
        .any(|entry| matches!(entry.family, ActorFamily::Other { .. }));
    if family_not_taken {
        Err(RoomLoadRefusal::FamilyNotTaken)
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

impl<'c> RoomAndEntrance<'c> {
    pub(crate) fn through(
        id: DoorwayId,
        content: &'c LoaderContent,
    ) -> Result<Self, RoomLoadRefusal> {
        let entered = doorway(content, id)?;
        let room_id = entered.room;
        Ok(Self {
            room_id,
            room: content
                .rooms
                .get(&room_id)
                .ok_or(RoomLoadRefusal::UnknownRoom)?,
            doorway: Some(entered),
            place: None,
        })
    }

    pub(crate) fn start(
        request: RoomLoadRequest,
        content: &'c LoaderContent,
    ) -> Result<Self, RoomLoadRefusal> {
        let RoomStartTarget { room_id, entrance } =
            RoomStartTarget::from_request(request, content)?;
        let plan = content.rooms.get(&room_id);
        let place = match entrance {
            Entrance::Doorway(_) => None,
            Entrance::Place(place) => plan.and_then(|layout| layout.start_place(place)),
        };
        let entered_by = match entrance {
            Entrance::Doorway(id) => Some(id),
            Entrance::Place(_) => place.and_then(|placement| placement.doorway),
        };
        let entered = entered_by.map(|id| doorway(content, id)).transpose()?;
        let room_plan = plan.ok_or(RoomLoadRefusal::UnknownRoom)?;
        if matches!(entered, Some(door) if door.room != room_id) {
            return Err(RoomLoadRefusal::DoorwayIntoOtherRoom);
        }
        if matches!(entrance, Entrance::Place(_)) && place.is_none() {
            Err(RoomLoadRefusal::UnknownStartPlace)
        } else {
            Ok(Self {
                room_id,
                room: room_plan,
                doorway: entered,
                place,
            })
        }
    }

    fn version_for_run(&self, run: &Progress) -> Version {
        let entered = EnteredRoom {
            area: self.room.area,
            entered_by: self.doorway.map(|door| door.id),
        };
        entered.choose(
            run,
            self.room.versions.iter().map(|version| version.condition),
        )
    }

    pub(crate) fn choose(
        &self,
        content: &'c LoaderContent,
        sets: &OwnerSets,
        run: &Progress,
    ) -> Result<Chosen<'c>, RoomLoadRefusal> {
        let version = self.version_for_run(run);
        let plan = self
            .room
            .version(version)
            .ok_or(RoomLoadRefusal::UnknownVersion)?;
        let tileset = tileset(content, plan.tileset)?;
        let species = species_colours(content, plan, sets)?;
        let destination = RoomVersion {
            room: self.room_id,
            version,
        };
        let built = content.geometry(destination)?;
        let beam = content
            .her
            .beam(&run.inventory.beams_switched_on)
            .ok_or(RoomLoadRefusal::NoBeamColours)?;
        validate_population_coverage(plan)?;
        Ok(Chosen {
            destination,
            plan,
            tileset,
            built,
            colours: ContentsColours { beam, species },
        })
    }
}
