use enum_map::EnumMap;
use render::{ActorOwner, Colour, ColourOwner};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use types::{Pair, Px, Side};

use crate::ceres::actors::{HeadActor, RoomActor, StationActors, StationProgress};
use crate::ceres::door::{CeresDoor, DoorKind};
use crate::ceres::entry::{CeresEntry, DoorEntry, VentMount};
use crate::ceres::puff::VentFacing;
use crate::ceres::ridley::{CeresRidley, RidleyPlacing};
use crate::ceres::shaft_overlay::{OverlayPlacement, place_shaft_overlay};
use crate::ceres::station::{ColourSet, DoorColours, DoorPalette, Stage};
use crate::ceres::steam::{MountedVent, Vent};
use crate::population::exchange::{ColourRun, FamiliesAnswer, FamilyEntry, PopulationReply};

/// The colours of a set a sprite can show: every one but the set's first.
pub const SEEN_COLOURS: usize = 15;

/// The family's colours as content gives them, each with the owner whose set it lays over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationColourSets {
    pub doors: EnumMap<ColourSet, [Colour; SEEN_COLOURS]>,
    pub ridley_room: RidleyRoomColours,
    pub owners: CeresOwners,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RidleyRoomColours {
    pub baby: [Colour; SEEN_COLOURS],
    pub his_door: [Colour; SEEN_COLOURS],
}

/// The owners the content names for the family's colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CeresOwners {
    /// The colours every door kind and the overlay share.
    pub doors: ActorOwner,
    /// His door's own.
    pub his_door: ActorOwner,
    pub baby: ActorOwner,
}

impl CeresOwners {
    const fn of(self, palette: DoorPalette) -> ColourOwner {
        ColourOwner::Actor(match palette {
            DoorPalette::Doors => self.doors,
            DoorPalette::Own => self.his_door,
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

/// The family's answer to a population, and the actors it placed, in the population's order.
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
    overlay_entered: bool,
    placed: Vec<PlacedActor>,
    colours: Vec<ColourRun>,
}

/// `PopulationPlaced`: places the family's entries whole, in the population's order, and makes
/// them the station's actors; `PopulationUnsupported` leaves the actors as they were.
pub fn place_population(
    entries: &[FamilyEntry<CeresEntry>],
    station: StationProgress,
    random: RandomNumber,
    held: &mut StationActors,
    sets: &PopulationColourSets,
) -> CeresPlacing {
    let overlay_entered = entries
        .iter()
        .any(|given| given.entry == CeresEntry::Door(DoorEntry::Overlay));
    let mut placing = Placing {
        sets,
        station,
        random: RandomSequence { number: random },
        overlay_entered,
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
    CeresPlacing {
        placed: placing.placed,
        station: placing.station,
        answer: FamiliesAnswer::Reply(PopulationReply {
            colours: placing.colours,
            random: placing.random.number,
        }),
    }
}

impl<'p> FromIterator<&'p PlacedActor> for StationActors {
    fn from_iter<I: IntoIterator<Item = &'p PlacedActor>>(placed: I) -> Self {
        let mut listed = Self::empty();
        for actor in placed {
            match actor {
                PlacedActor::Door(door) => listed.rest.push(RoomActor::Door(*door)),
                PlacedActor::Vent(_) | PlacedActor::MountedVent(_) => {
                    listed.rest.push(RoomActor::Vent);
                }
                PlacedActor::Overlay(_) => listed.head = Some(HeadActor::Overlay),
                PlacedActor::Ridley(_) => listed.head = Some(HeadActor::Ridley),
            }
        }
        listed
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

    fn lay(&mut self, over: ColourOwner, colours: &[Colour]) {
        self.colours.push(ColourRun {
            over,
            colours: colours.to_vec(),
        });
    }

    fn lay_door_colours(&mut self, colours: DoorColours) {
        let sets = self.sets;
        self.lay(sets.owners.of(colours.palette), &sets.doors[colours.set]);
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
        let stage = self.station.stage;
        if let Some(overlay) = place_shaft_overlay(stage, place) {
            self.placed.push(PlacedActor::Overlay(overlay));
        }
        self.lay_door_colours(DoorColours {
            set: stage.door_colours(),
            palette: DoorPalette::Doors,
        });
    }

    fn draw(&mut self) -> u16 {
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

    /// `PopulationUnsupported`: a mounted vent outside the escape, or in a population with no
    /// overlay entry, is refused.
    fn mounted(&mut self, facing: VentFacing, place: Pair<Px>) -> Option<PlacedActor> {
        if self.station.stage != Stage::Escape || !self.overlay_entered {
            return None;
        }
        let vent = Vent::place(facing, place, self.draw());
        Some(PlacedActor::MountedVent(MountedVent::new(vent)))
    }

    fn ridley(&mut self) {
        let Some(placing) = CeresRidley::place(self.station.ridley_beaten) else {
            return;
        };
        self.station.stage = placing.stage;
        let sets = self.sets;
        let owners = sets.owners;
        self.lay(ColourOwner::Actor(owners.baby), &sets.ridley_room.baby);
        self.lay(owners.of(DoorPalette::Own), &sets.ridley_room.his_door);
        self.lay(
            owners.of(DoorPalette::Doors),
            &[Colour::BLACK; SEEN_COLOURS],
        );
        self.placed.push(PlacedActor::Ridley(Box::new(placing)));
    }
}
