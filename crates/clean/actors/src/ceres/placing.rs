use render::{Colour, ColourInRow, ROW_COLOURS, RowColours, SpriteRow};
use shared_random::{RandomSequence, advance_random};
use types::{Pair, Px, Side};

use crate::ceres::actors::{HeadActor, StationActors, StationProgress};
use crate::ceres::door::{CeresDoor, DoorKind};
use crate::ceres::entry::{CeresEntry, DoorEntry, VentMount};
use crate::ceres::puff::VentFacing;
use crate::ceres::ridley::{CeresRidley, RidleyPlacing};
use crate::ceres::shaft_overlay::{OverlayPlacement, place_shaft_overlay};
use crate::ceres::station::{ColourSet, DoorColours, DoorPalette, Stage};
use crate::ceres::steam::{MountedVent, Vent};
use crate::population::{
    ActorFamily, ActorSlot, ColourRun, FamiliesAnswer, Population, PopulationEntry, PopulationReply,
};

pub const DOOR_SET_COLOURS: usize = 15;

const SHARED_DOORS_PALETTE: u16 = 7;
const DOOR_OWN_PALETTE: u16 = 2;
const BABY_PALETTE: u16 = 3;
const PAST_THE_FIRST: ColourInRow = ColourInRow::of::<1>();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopulationColourSets {
    pub calm: [Colour; DOOR_SET_COLOURS],
    pub escape: [Colour; DOOR_SET_COLOURS],
    pub ridley_room: RidleyRoomRows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RidleyRoomRows {
    pub baby: RowColours,
    pub door_own: RowColours,
}

impl PopulationColourSets {
    const fn of(&self, set: ColourSet) -> &[Colour; DOOR_SET_COLOURS] {
        match set {
            ColourSet::Calm => &self.calm,
            ColourSet::Escape => &self.escape,
        }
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

#[must_use]
pub fn answer_population(
    population: &Population,
    held: &StationActors,
    sets: &PopulationColourSets,
) -> CeresPlacing {
    let overlay_entered = held.head == Some(HeadActor::Overlay)
        || population
            .entries
            .iter()
            .any(|entry| entry.family == ActorFamily::Ceres(CeresEntry::Door(DoorEntry::Overlay)));
    let mut placing = Placing {
        sets,
        station: population.station,
        random: RandomSequence {
            number: population.random,
        },
        overlay_entered,
        placed: Vec::new(),
        colours: Vec::new(),
    };
    for (slot, entry) in population.slotted() {
        if placing.place(slot, *entry).is_none() {
            return CeresPlacing {
                placed: Vec::new(),
                station: population.station,
                answer: FamiliesAnswer::Unsupported,
            };
        }
    }
    CeresPlacing {
        placed: placing.placed,
        station: placing.station,
        answer: FamiliesAnswer::Reply(PopulationReply {
            colours: placing.colours,
            random: placing.random.number,
        }),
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
    fn place(&mut self, slot: ActorSlot, entry: PopulationEntry) -> Option<()> {
        let ActorFamily::Ceres(ceres) = entry.family else {
            return None;
        };
        match ceres {
            CeresEntry::Door(door) => self.door(slot, door, entry.place),
            CeresEntry::Vent(mount) => self.vent(slot, mount, entry.place)?,
            CeresEntry::Ridley => self.ridley(slot),
        }
        Some(())
    }

    fn lay_door_colours(&mut self, colours: DoorColours) {
        self.colours.push(ColourRun {
            row: palette_row(colours.palette),
            from: PAST_THE_FIRST,
            colours: self.sets.of(colours.set).to_vec(),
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
