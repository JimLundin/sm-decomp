use enum_map::EnumMap;
use render::{ColourOwner, SeenColours};
use shared_random::{RandomSequence, advance_random};
use sound::MusicRequest;
use types::{Pair, Px, Side};

use crate::bosses::ridley::{CeresRidley, RidleyPlacing};
use crate::colour::{ColourRun, PaletteOwners};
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationPlacement {
    pub actors: StationActors,
    pub supplementary: SupplementaryActors,
    pub station: StationProgress,
    pub ridley: Option<RidleyPlacing>,
    pub shaft_placement: Option<OverlayPlacement>,
}

struct Placing {
    station: StationProgress,
    random: RandomSequence,
    draws: u16,
    roster: Vec<StationActor>,
    ridley: Option<RidleyPlacing>,
    shaft_placement: Option<OverlayPlacement>,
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
        roster: Vec::new(),
        ridley: None,
        shaft_placement: None,
        colours: Vec::new(),
        music: Vec::new(),
    };
    for &entry in &population.entries {
        placing.place(entry, sets)?;
    }
    let placement = PopulationPlacement {
        actors: StationActors::new(placing.roster).ok()?,
        supplementary: SupplementaryActors::admit(population)?,
        station: placing.station,
        ridley: placing.ridley,
        shaft_placement: placing.shaft_placement,
    };
    let reply = PopulationReply {
        colours: placing.colours,
        draws: placing.draws,
        music: placing.music,
    };
    Some((placement, reply))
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
                self.shaft(place, sets);
                return Some(());
            }
            ActorFamily::Vent(mount) => return self.vent(mount, place),
            ActorFamily::Ridley => {
                self.ridley(sets);
                return Some(());
            }
            ActorFamily::Shutter | ActorFamily::Other { .. } => return Some(()),
        };
        self.roster
            .push(StationActor::Room(RoomActor::Door(placement.door)));
        self.lay_door_colours(placement.colours, sets);
        Some(())
    }

    fn shaft(&mut self, place: Pair<Px>, sets: &PopulationColourSets) {
        let overlay = place_shaft_overlay(self.station.stage, place);
        self.lay_door_colours(overlay.door_colours, sets);
        let head = if self.station.stage == Stage::Escape {
            HeadActor::Overlay(overlay.overlay)
        } else {
            HeadActor::Lights
        };
        self.shaft_placement = Some(overlay);
        self.roster.push(StationActor::Head(Box::new(head)));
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
            VentMount::Facing(facing) => RoomActor::Vent(Vent::place(facing, place, self.draw())),
            VentMount::ShaftLeft => self.mounted(VentFacing::Left, place)?,
            VentMount::ShaftRight => self.mounted(VentFacing::Right, place)?,
        };
        self.roster.push(StationActor::Room(actor));
        Some(())
    }

    fn mounted_vent_supported(&self) -> bool {
        self.station.stage == Stage::Escape
            && matches!(self.roster.first(), Some(StationActor::Head(head)) if matches!(**head, HeadActor::Overlay(_)))
    }

    fn mounted(&mut self, facing: VentFacing, place: Pair<Px>) -> Option<RoomActor> {
        if !self.mounted_vent_supported() {
            return None;
        }
        let vent = Vent::place(facing, place, self.draw());
        Some(RoomActor::MountedVent(MountedVent::new(vent)))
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
        self.roster
            .push(StationActor::Head(Box::new(HeadActor::Ridley(
                placing.ridley,
            ))));
        self.ridley = Some(placing);
    }
}
