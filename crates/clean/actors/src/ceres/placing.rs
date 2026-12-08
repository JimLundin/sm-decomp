use enum_map::EnumMap;
use render::{Colour, ColourInRow, ROW_COLOURS, RowColours, SpriteRow};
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
use crate::population::exchange::{
    ActorSlot, ColourRun, FamiliesAnswer, FamilyEntry, PopulationReply,
};

pub const DOOR_SET_COLOURS: usize = 15;

const SHARED_DOORS_PALETTE: u16 = 7;
const DOOR_OWN_PALETTE: u16 = 2;
const BABY_PALETTE: u16 = 3;
const PAST_THE_FIRST: ColourInRow = ColourInRow::of::<1>();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationColourSets {
    pub doors: EnumMap<ColourSet, [Colour; DOOR_SET_COLOURS]>,
    pub ridley_room: RidleyRoomRows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RidleyRoomRows {
    pub baby: RowColours,
    pub door_own: RowColours,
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
pub struct PlacedEntry {
    pub slot: ActorSlot,
    pub actor: PlacedActor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CeresPlacing {
    pub placed: Vec<PlacedEntry>,
    pub station: StationProgress,
    pub answer: FamiliesAnswer,
}

struct Placing<'s> {
    sets: &'s PopulationColourSets,
    station: StationProgress,
    random: RandomSequence,
    overlay_entered: bool,
    placed: Vec<PlacedEntry>,
    colours: Vec<ColourRun>,
}

pub fn place_population(
    entries: &[FamilyEntry<CeresEntry>],
    station: StationProgress,
    random: RandomNumber,
    held: &mut StationActors,
    sets: &PopulationColourSets,
) -> CeresPlacing {
    let overlay_entered = held.head == Some(HeadActor::Overlay)
        || entries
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
    for given in entries {
        if placing.place(given).is_none() {
            return CeresPlacing {
                placed: Vec::new(),
                station,
                answer: FamiliesAnswer::Unsupported,
            };
        }
    }
    held.join(placing.placed.iter().map(|placed| &placed.actor).collect());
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

const fn palette_row(palette: DoorPalette) -> SpriteRow {
    match palette {
        DoorPalette::Doors => SpriteRow::of::<SHARED_DOORS_PALETTE>(),
        DoorPalette::Own => SpriteRow::of::<DOOR_OWN_PALETTE>(),
    }
}

impl Placing<'_> {
    fn place(&mut self, given: &FamilyEntry<CeresEntry>) -> Option<()> {
        let FamilyEntry { slot, entry, place } = *given;
        match entry {
            CeresEntry::Door(door) => self.door(slot, door, place),
            CeresEntry::Vent(mount) => self.vent(slot, mount, place)?,
            CeresEntry::Ridley => self.ridley(slot),
        }
        Some(())
    }

    fn lay_door_colours(&mut self, colours: DoorColours) {
        self.colours.push(ColourRun {
            row: palette_row(colours.palette),
            from: PAST_THE_FIRST,
            colours: self.sets.doors[colours.set].to_vec(),
        });
    }

    fn door(&mut self, slot: ActorSlot, entry: DoorEntry, place: Pair<Px>) {
        let stage = self.station.stage;
        let Some((kind, facing)) = door_kind(entry) else {
            self.overlay(slot, place);
            return;
        };
        let placement = CeresDoor::place(kind, facing, place, stage);
        self.placed.push(PlacedEntry {
            slot,
            actor: PlacedActor::Door(placement.door),
        });
        self.lay_door_colours(placement.colours);
    }

    fn overlay(&mut self, slot: ActorSlot, place: Pair<Px>) {
        let stage = self.station.stage;
        if let Some(overlay) = place_shaft_overlay(stage, place) {
            self.placed.push(PlacedEntry {
                slot,
                actor: PlacedActor::Overlay(overlay),
            });
        }
        self.lay_door_colours(DoorColours {
            set: stage.door_colours(),
            palette: DoorPalette::Doors,
        });
    }

    fn draw(&mut self) -> u16 {
        advance_random(&mut self.random).0
    }

    fn vent(&mut self, slot: ActorSlot, mount: VentMount, place: Pair<Px>) -> Option<()> {
        let actor = match mount {
            VentMount::Facing(facing) => PlacedActor::Vent(Vent::place(facing, place, self.draw())),
            VentMount::ShaftLeft => self.mounted(VentFacing::Left, place)?,
            VentMount::ShaftRight => self.mounted(VentFacing::Right, place)?,
        };
        self.placed.push(PlacedEntry { slot, actor });
        Some(())
    }

    fn mounted(&mut self, facing: VentFacing, place: Pair<Px>) -> Option<PlacedActor> {
        if self.station.stage != Stage::Escape || !self.overlay_entered {
            return None;
        }
        let vent = Vent::place(facing, place, self.draw());
        Some(PlacedActor::MountedVent(MountedVent::new(vent)))
    }

    fn ridley(&mut self, slot: ActorSlot) {
        let Some(placing) = CeresRidley::place(self.station.ridley_beaten) else {
            return;
        };
        self.station.stage = placing.stage;
        let room = &self.sets.ridley_room;
        self.colours.extend([
            room_row(SpriteRow::of::<BABY_PALETTE>(), &room.baby),
            room_row(palette_row(DoorPalette::Own), &room.door_own),
            ColourRun {
                row: palette_row(DoorPalette::Doors),
                from: PAST_THE_FIRST,
                colours: vec![
                    Colour::BLACK;
                    ROW_COLOURS.saturating_sub(usize::from(PAST_THE_FIRST.get()))
                ],
            },
        ]);
        self.placed.push(PlacedEntry {
            slot,
            actor: PlacedActor::Ridley(Box::new(placing)),
        });
    }
}

fn room_row(row: SpriteRow, content: &RowColours) -> ColourRun {
    ColourRun {
        row,
        from: ColourInRow::FIRST,
        colours: content.0.to_vec(),
    }
}
