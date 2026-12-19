use enum_map::EnumMap;
use render::{ActorOwner, ColourOwner, SeenColours};
use shared_random::{RandomSequence, advance_random};
use sound::MusicRequest;
use types::{Pair, Px, Side};

use crate::bosses::ridley::{CeresRidley, RidleyPlacing};
use crate::colour::ColourRun;
use crate::door::{CeresDoor, DoorKind};
use crate::population::exchange::{ActorFamily, Population, PopulationEntry, PopulationReply};
use crate::population::roster::{
    HeadActor, RoomActor, StationActor, StationActors, StationProgress,
};
use crate::population::stage::{ColourSet, DoorColours, DoorOwner, Stage};
use crate::population::supplementary::SupplementaryActors;
use crate::shaft::overlay::{OverlayPlacement, place_shaft_overlay};
use crate::vent::puff::VentFacing;
use crate::vent::{MountedVent, Vent, VentMount};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PopulationColourSets {
    pub doors: EnumMap<ColourSet, SeenColours>,
    pub ridley_room: RidleyRoomColours,
    pub owners: PaletteOwners,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RidleyRoomColours {
    pub baby: SeenColours,
    pub his_door: SeenColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PaletteOwners {
    pub doors: ActorOwner,
    pub his_door: ActorOwner,
    pub baby: ActorOwner,
    pub ridley: ActorOwner,
    pub ridley_species: ActorOwner,
    pub flyby: ActorOwner,
    pub wall_tiles: ActorOwner,
}

impl PaletteOwners {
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
pub struct PopulationPlacement {
    pub actors: StationActors,
    pub supplementary: SupplementaryActors,
    pub placed: Vec<PlacedActor>,
    pub station: StationProgress,
}

struct Placing {
    station: StationProgress,
    random: RandomSequence,
    draws: u16,
    placed: Vec<PlacedActor>,
    colours: Vec<ColourRun>,
    music: Vec<MusicRequest>,
}

#[must_use]
pub fn answer_population(
    population: &Population,
    station: StationProgress,
    sets: &PopulationColourSets,
) -> Option<(PopulationPlacement, PopulationReply)> {
    let mut placing = Placing {
        station,
        random: RandomSequence {
            number: population.random,
        },
        draws: 0,
        placed: Vec::new(),
        colours: Vec::new(),
        music: Vec::new(),
    };
    for &entry in &population.entries {
        placing.place(entry, sets)?;
    }
    let roster = placing
        .placed
        .iter()
        .map(PlacedActor::station_actor)
        .collect();
    let actors = StationActors::new(roster).ok()?;
    let placement = PopulationPlacement {
        actors,
        supplementary: SupplementaryActors::admit(population)?,
        placed: placing.placed,
        station: placing.station,
    };
    let reply = PopulationReply {
        colours: placing.colours,
        draws: placing.draws,
        music: placing.music,
    };
    Some((placement, reply))
}

impl PlacedActor {
    const fn station_actor(&self) -> StationActor {
        match self {
            Self::Door(door) => StationActor::Room(RoomActor::Door(*door)),
            Self::Vent(_) | Self::MountedVent(_) => StationActor::Room(RoomActor::Vent),
            Self::Overlay(_) => StationActor::Head(HeadActor::Overlay),
            Self::Ridley(_) => StationActor::Head(HeadActor::Ridley),
        }
    }
}

impl Placing {
    fn place(&mut self, entry: PopulationEntry, sets: &PopulationColourSets) -> Option<()> {
        let PopulationEntry { family, place } = entry;
        let door = |kind, facing| CeresDoor::place(kind, facing, place, self.station.stage);
        let placement = match family {
            ActorFamily::Door(facing) => door(DoorKind::Door, facing),
            ActorFamily::RidleyDoor => door(DoorKind::RidleyDoor, Side::Right),
            ActorFamily::ShaftDoor => door(DoorKind::ShaftDoor, Side::Left),
            ActorFamily::GetawayWall(side) => door(DoorKind::GetawayWall, side),
            ActorFamily::ShaftOverlay => {
                let overlay = place_shaft_overlay(self.station.stage, place);
                self.lay_door_colours(overlay.door_colours, sets);
                self.placed.push(PlacedActor::Overlay(overlay));
                return Some(());
            }
            ActorFamily::Vent(mount) => return self.vent(mount, place),
            ActorFamily::Ridley => {
                self.ridley(sets);
                return Some(());
            }
            ActorFamily::Shutter | ActorFamily::Other { .. } => return Some(()),
        };
        self.placed.push(PlacedActor::Door(placement.door));
        self.lay_door_colours(placement.colours, sets);
        Some(())
    }

    fn lay(&mut self, over: ColourOwner, colours: &SeenColours) {
        self.colours.push(ColourRun {
            over,
            colours: colours.0.to_vec(),
        });
    }

    fn lay_door_colours(&mut self, colours: DoorColours, sets: &PopulationColourSets) {
        self.lay(sets.owners.of(colours.over), &sets.doors[colours.colours]);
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
        self.station.stage == Stage::Escape
            && matches!(self.placed.first(), Some(PlacedActor::Overlay(_)))
    }

    fn mounted(&mut self, facing: VentFacing, place: Pair<Px>) -> Option<PlacedActor> {
        if !self.mounted_vent_supported() {
            return None;
        }
        let vent = Vent::place(facing, place, self.draw());
        Some(PlacedActor::MountedVent(MountedVent::new(vent)))
    }

    fn ridley(&mut self, sets: &PopulationColourSets) {
        let Some(placing) = CeresRidley::place(self.station.ridley) else {
            return;
        };
        self.station.stage = placing.stage;
        self.music.push(placing.music.clone());
        let owners = sets.owners;
        self.lay(ColourOwner::Actor(owners.baby), &sets.ridley_room.baby);
        self.lay(owners.of(DoorOwner::HisDoor), &sets.ridley_room.his_door);
        self.lay(owners.of(DoorOwner::Doors), &SeenColours::BLACK);
        self.placed.push(PlacedActor::Ridley(Box::new(placing)));
    }
}
