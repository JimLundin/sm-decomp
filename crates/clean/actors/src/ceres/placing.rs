use enum_map::EnumMap;
use render::{ActorOwner, ColourOwner, SeenColours};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use sound::MusicRequest;
use types::{Pair, Px, Side};

use crate::ceres::actors::{HeadActor, RoomActor, StationActors, StationProgress};
use crate::ceres::door::{CeresDoor, DoorKind};
use crate::ceres::entry::{CeresEntry, DoorEntry, VentMount};
use crate::ceres::puff::VentFacing;
use crate::ceres::ridley::{CeresRidley, RidleyPlacing};
use crate::ceres::shaft_overlay::{OverlayPlacement, place_shaft_overlay};
use crate::ceres::station::{ColourSet, DoorColours, DoorOwner, Stage};
use crate::ceres::steam::{MountedVent, Vent};
use crate::colour::ColourRun;
use crate::population::exchange::{FamiliesAnswer, FamilyEntry, PopulationReply};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PopulationColourSets {
    pub doors: EnumMap<ColourSet, SeenColours>,
    pub ridley_room: RidleyRoomColours,
    pub owners: CeresOwners,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RidleyRoomColours {
    pub baby: SeenColours,
    pub his_door: SeenColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CeresOwners {
    pub doors: ActorOwner,
    pub his_door: ActorOwner,
    pub baby: ActorOwner,
    pub ridley: ActorOwner,
    pub ridley_species: ActorOwner,
    pub flyby: ActorOwner,
    pub wall_tiles: ActorOwner,
}

impl CeresOwners {
    #[must_use]
    pub const fn of(self, door_owner: DoorOwner) -> ColourOwner {
        ColourOwner::Actor(match door_owner {
            DoorOwner::Doors => self.doors,
            DoorOwner::HisDoor => self.his_door,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlacedActor {
    Door(CeresDoor),
    Vent(Vent),
    MountedVent(MountedVent),
    Overlay(OverlayPlacement),
    Ridley(Box<RidleyPlacing>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeresPlacing {
    pub placed: Vec<PlacedActor>,
    pub station: StationProgress,
    pub answer: FamiliesAnswer,
}

struct Placing<'s> {
    sets: &'s PopulationColourSets,
    station: StationProgress,
    random: RandomSequence,
    draws: u16,
    overlay_entry: Option<&'s FamilyEntry<CeresEntry>>,
    placed: Vec<PlacedActor>,
    colours: Vec<ColourRun>,
}

pub fn place_population(
    entries: &[FamilyEntry<CeresEntry>],
    (station, random): (StationProgress, RandomNumber),
    held: &mut StationActors,
    sets: &PopulationColourSets,
) -> CeresPlacing {
    let overlay_entry = entries
        .iter()
        .find(|given| given.entry == CeresEntry::Door(DoorEntry::Overlay));
    let mut placing = Placing {
        sets,
        station,
        random: RandomSequence { number: random },
        draws: 0,
        overlay_entry,
        placed: Vec::new(),
        colours: Vec::new(),
    };
    for &given in entries {
        if placing.place(given).is_none() {
            return CeresPlacing {
                placed: Vec::new(),
                station,
                answer: FamiliesAnswer::Unsupported,
            };
        }
    }
    *held = placing.placed.iter().collect();
    let music = placing
        .placed
        .iter()
        .filter_map(PlacedActor::music)
        .cloned()
        .collect();
    CeresPlacing {
        placed: placing.placed,
        station: placing.station,
        answer: FamiliesAnswer::Reply(PopulationReply {
            colours: placing.colours,
            draws: placing.draws,
            music,
        }),
    }
}

impl PlacedActor {
    const fn music(&self) -> Option<&MusicRequest> {
        match self {
            Self::Ridley(placing) => Some(&placing.music),
            Self::Door(_) | Self::Vent(_) | Self::MountedVent(_) | Self::Overlay(_) => None,
        }
    }
}

impl<'p> FromIterator<&'p PlacedActor> for StationActors {
    fn from_iter<I: IntoIterator<Item = &'p PlacedActor>>(placed: I) -> Self {
        let mut listed = Self::empty();
        for actor in placed {
            listed.add_placed(actor);
        }
        listed
    }
}

impl StationActors {
    fn add_placed(&mut self, actor: &PlacedActor) {
        match actor {
            PlacedActor::Door(door) => self.rest.push(RoomActor::Door(*door)),
            PlacedActor::Vent(_) | PlacedActor::MountedVent(_) => self.rest.push(RoomActor::Vent),
            PlacedActor::Overlay(_) => self.head = Some(HeadActor::Overlay),
            PlacedActor::Ridley(_) => self.head = Some(HeadActor::Ridley),
        }
    }
}

const fn door_kind(entry: DoorEntry) -> Option<(DoorKind, Side)> {
    match entry {
        DoorEntry::Door(facing) => Some((DoorKind::Door, facing)),
        DoorEntry::RidleyDoor => Some((DoorKind::RidleyDoor, Side::Right)),
        DoorEntry::ShaftDoor => Some((DoorKind::ShaftDoor, Side::Left)),
        DoorEntry::GetawayWall(side) => Some((DoorKind::GetawayWall, side)),
        DoorEntry::Overlay => None,
    }
}

impl Placing<'_> {
    fn place(&mut self, given: FamilyEntry<CeresEntry>) -> Option<()> {
        let FamilyEntry { entry, place } = given;
        match entry {
            CeresEntry::Door(door) => self.door(door, place),
            CeresEntry::Vent(mount) => self.vent(mount, place)?,
            CeresEntry::Ridley => self.ridley(),
        }
        Some(())
    }

    fn lay(&mut self, over: ColourOwner, colours: &SeenColours) {
        self.colours.push(ColourRun {
            over,
            colours: colours.0.to_vec(),
        });
    }

    fn lay_door_colours(&mut self, colours: DoorColours) {
        let sets = self.sets;
        self.lay(sets.owners.of(colours.over), &sets.doors[colours.colours]);
    }

    fn door(&mut self, entry: DoorEntry, place: Pair<Px>) {
        let stage = self.station.stage;
        let Some((kind, facing)) = door_kind(entry) else {
            self.overlay(place);
            return;
        };
        let placement = CeresDoor::place(kind, facing, place, stage);
        self.placed.push(PlacedActor::Door(placement.door));
        self.lay_door_colours(placement.colours);
    }

    fn overlay(&mut self, place: Pair<Px>) {
        let placement = place_shaft_overlay(self.station.stage, place);
        self.lay_door_colours(placement.door_colours);
        self.placed.push(PlacedActor::Overlay(placement));
    }

    fn draw(&mut self) -> u16 {
        self.draws = self.draws.saturating_add(1);
        advance_random(&mut self.random).0
    }

    fn vent(&mut self, mount: VentMount, place: Pair<Px>) -> Option<()> {
        let actor = match mount {
            VentMount::Facing(facing) => PlacedActor::Vent(Vent::place(facing, place, self.draw())),
            VentMount::ShaftLeft => self.mounted(VentFacing::Left, place)?,
            VentMount::ShaftRight => self.mounted(VentFacing::Right, place)?,
        };
        self.placed.push(actor);
        Some(())
    }

    fn mounted_vent_supported(&self) -> bool {
        self.station.stage == Stage::Escape && self.overlay_entry.is_some()
    }

    fn mounted(&mut self, facing: VentFacing, place: Pair<Px>) -> Option<PlacedActor> {
        if !self.mounted_vent_supported() {
            return None;
        }
        let vent = Vent::place(facing, place, self.draw());
        Some(PlacedActor::MountedVent(MountedVent::new(vent)))
    }

    fn ridley(&mut self) {
        let Some(placing) = CeresRidley::place(self.station.ridley) else {
            return;
        };
        self.station.stage = placing.stage;
        let sets = self.sets;
        let owners = sets.owners;
        self.lay(ColourOwner::Actor(owners.baby), &sets.ridley_room.baby);
        self.lay(owners.of(DoorOwner::HisDoor), &sets.ridley_room.his_door);
        self.lay(owners.of(DoorOwner::Doors), &SeenColours::BLACK);
        self.placed.push(PlacedActor::Ridley(Box::new(placing)));
    }
}
