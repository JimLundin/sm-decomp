use enum_map::EnumMap;
use render::{ColourOwner, SeenColours};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use sound::MusicRequest;
use types::{Pair, Px};

use crate::bosses::ridley::{CeresRidley, RidleyPlacing};
use crate::colour::{ColourRun, PaletteOwners};
use crate::door::{CeresDoor, DoorProgram, DoorVariant};
use crate::population::exchange::{ActorFamily, Population, PopulationEntry, PopulationReply};
use crate::population::roster::{
    HeadActor, RoomActor, StationActor, StationActors, StationProgress,
};
use crate::population::stage::{ColourSet, DoorColours, DoorOwner, Stage};
use crate::population::supplementary::SupplementaryActors;
use crate::shaft::overlay::{OverlayPlacement, place_shaft_overlay};
use crate::shutter::Shutter;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationAnswer<P> {
    pub placement: P,
    pub reply: PopulationReply,
}

struct Placing {
    station: StationProgress,
    random: RandomSequence,
    draws: u16,
    roster: Vec<StationActor>,
    shutters: Vec<Shutter>,
    ridley: Option<RidleyPlacing>,
    shaft_placement: Option<OverlayPlacement>,
    colours: Vec<ColourRun<ColourOwner>>,
    music: Vec<MusicRequest>,
}

#[must_use]
pub fn answer_population(
    population: &Population,
    station: StationProgress,
    sets: &PopulationColourSets,
    door_program: &DoorProgram,
) -> Option<PopulationAnswer<PopulationPlacement>> {
    let mut placing = Placing {
        station,
        random: RandomSequence {
            number: population.random,
        },
        draws: 0,
        roster: Vec::new(),
        shutters: Vec::new(),
        ridley: None,
        shaft_placement: None,
        colours: Vec::new(),
        music: Vec::new(),
    };
    for &entry in &population.entries {
        placing.place(entry, sets, door_program).ok()?;
    }
    let placement = PopulationPlacement {
        actors: StationActors::new(placing.roster).ok()?,
        supplementary: SupplementaryActors::admit(placing.shutters)?,
        station: placing.station,
        ridley: placing.ridley,
        shaft_placement: placing.shaft_placement,
    };
    let reply = PopulationReply {
        colours: placing.colours,
        draws: placing.draws,
        music: placing.music,
    };
    Some(PopulationAnswer { placement, reply })
}

enum MountRefusal {
    OutsideEscape,
    NoLeadingOverlay,
}

impl Placing {
    fn place(
        &mut self,
        entry: PopulationEntry,
        sets: &PopulationColourSets,
        door_program: &DoorProgram,
    ) -> Result<(), MountRefusal> {
        let PopulationEntry { family, place } = entry;
        let stage = self.station.stage;
        let door = |variant| CeresDoor::place(variant, place, stage, door_program);
        match family {
            ActorFamily::Door(facing) => self.admit_door(door(DoorVariant::ordinary(facing)), sets),
            ActorFamily::RidleyDoor => self.admit_door(door(DoorVariant::RidleyDoor), sets),
            ActorFamily::ShaftDoor => self.admit_door(door(DoorVariant::ShaftDoor), sets),
            ActorFamily::GetawayWall(side) => self.admit_door(door(DoorVariant::wall(side)), sets),
            ActorFamily::ShaftOverlay => self.shaft(place, sets),
            ActorFamily::Vent(mount) => self.vent(mount, place)?,
            ActorFamily::Ridley => self.ridley(sets),
            ActorFamily::Shutter => self.shutters.push(Shutter::placed(place)),
            ActorFamily::Other { .. } => {}
        }
        Ok(())
    }

    fn admit_door(&mut self, placement: crate::door::Placement, sets: &PopulationColourSets) {
        self.roster
            .push(StationActor::Room(RoomActor::Door(placement.door)));
        self.lay_door_colours(placement.colours, sets);
    }

    fn shaft(&mut self, place: Pair<Px>, sets: &PopulationColourSets) {
        let overlay = place_shaft_overlay(self.station.stage, place);
        self.lay_door_colours(overlay.door_colours, sets);
        let head = HeadActor::Overlay(overlay.overlay);
        self.shaft_placement = Some(overlay);
        self.roster.push(StationActor::Head(Box::new(head)));
    }

    fn lay(&mut self, over: ColourOwner, SeenColours(colours): &SeenColours) {
        self.colours.push(ColourRun {
            over,
            colours: colours.to_vec(),
        });
    }

    fn lay_door_colours(&mut self, colours: DoorColours, sets: &PopulationColourSets) {
        self.lay(sets.owners.of(colours.over), &sets.doors[colours.colours]);
    }

    fn draw(&mut self) -> u16 {
        self.draws = self.draws.saturating_add(1);
        let RandomNumber(drawn) = advance_random(&mut self.random);
        drawn
    }

    fn vent(&mut self, mount: VentMount, place: Pair<Px>) -> Result<(), MountRefusal> {
        let actor = match mount {
            VentMount::Facing(facing) => RoomActor::Vent(Vent::place(facing, place, self.draw())),
            VentMount::ShaftLeft => self.mounted(VentFacing::Left, place)?,
            VentMount::ShaftRight => self.mounted(VentFacing::Right, place)?,
        };
        self.roster.push(StationActor::Room(actor));
        Ok(())
    }

    fn mounted(&mut self, facing: VentFacing, place: Pair<Px>) -> Result<RoomActor, MountRefusal> {
        match (self.station.stage, self.roster.first()) {
            (Stage::Escape, Some(StationActor::Head(head)))
                if matches!(**head, HeadActor::Overlay(_)) =>
            {
                let vent = Vent::place(facing, place, self.draw());
                Ok(RoomActor::MountedVent(MountedVent::new(vent)))
            }
            (Stage::Escape, _) => Err(MountRefusal::NoLeadingOverlay),
            _ => Err(MountRefusal::OutsideEscape),
        }
    }

    fn ridley(&mut self, sets: &PopulationColourSets) {
        if let Some(placing) = CeresRidley::place(self.station.ridley) {
            self.station.reach(placing.stage);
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
}
