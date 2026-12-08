use crate::support::source::Source;
use actors::ceres::{
    CeresEntry, DoorEntry, PlacedActor, PlacedEntry, PopulationAnswer, PopulationColourSets,
    RidleyRoomRows, Stage, StationActors, StationProgress, VentFacing, VentMount,
    answer_population,
};
use actors::{ActorFamily, ActorSlot, ColourRun, Population, PopulationEntry};
use core::num::Wrapping;
use render::{Colour, ROW_COLOURS, RowColours};
use serde::Deserialize;
use shared_random::RandomNumber;
use types::{Pair, Side};

const DOORS_ROW: u16 = 7;
const OWN_ROW: u16 = 2;
const BABY_ROW: u16 = 3;
const CALM_BASE: u16 = 0x100;
const ESCAPE_BASE: u16 = 0x200;
const BABY_BASE: u16 = 0x300;
const DOOR_BASE: u16 = 0x400;
const RIDLEY_BASE: u16 = 0x500;
const SET_LENGTH: u16 = 15;
const PLACE: u16 = 0x40;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PopulationVector {
    pub id: String,
    pub source: Source,
    pub entries: Vec<String>,
    stage: StageName,
    beaten: bool,
    random: u16,
    population: Vec<EntryRow>,
    after: After,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum StageName {
    Calm,
    Escape,
    Getaway,
}

impl StageName {
    const fn stage(self) -> Stage {
        match self {
            Self::Calm => Stage::Calm,
            Self::Escape => Stage::Escape,
            Self::Getaway => Stage::Getaway,
        }
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum DoorName {
    Door,
    RidleyDoor,
    ShaftDoor,
    GetawayWall,
    Overlay,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum VentName {
    Down,
    Left,
    Right,
    Up,
    ShaftLeft,
    ShaftRight,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryRow {
    door: Option<DoorName>,
    facing: Option<Side>,
    side: Option<Side>,
    vent: Option<VentName>,
    ridley: Option<bool>,
}

impl EntryRow {
    fn entry(&self) -> CeresEntry {
        if let Some(door) = self.door {
            let entry = match door {
                DoorName::Door => DoorEntry::Door(self.facing.expect("a door's facing")),
                DoorName::RidleyDoor => DoorEntry::RidleyDoor,
                DoorName::ShaftDoor => DoorEntry::ShaftDoor,
                DoorName::GetawayWall => DoorEntry::GetawayWall(self.side.expect("a wall's side")),
                DoorName::Overlay => DoorEntry::Overlay,
            };
            return CeresEntry::Door(entry);
        }
        if let Some(vent) = self.vent {
            let mount = match vent {
                VentName::Down => VentMount::Facing(VentFacing::Down),
                VentName::Left => VentMount::Facing(VentFacing::Left),
                VentName::Right => VentMount::Facing(VentFacing::Right),
                VentName::Up => VentMount::Facing(VentFacing::Up),
                VentName::ShaftLeft => VentMount::ShaftLeft,
                VentName::ShaftRight => VentMount::ShaftRight,
            };
            return CeresEntry::Vent(mount);
        }
        assert_eq!(self.ridley, Some(true), "an entry names its kind");
        CeresEntry::Ridley
    }
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct PlacedRow {
    slot: usize,
    actor: String,
    facing: Option<String>,
    phase: String,
    wait: Option<u16>,
    mounted: Option<bool>,
    upload: Option<bool>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum ColoursName {
    Calm,
    Escape,
    RoomContent,
    Black,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplyRow {
    row: u16,
    from: u16,
    colours: ColoursName,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    placed: Vec<PlacedRow>,
    stage: Option<StageName>,
    random: Option<u16>,
    reply: Option<Vec<ReplyRow>>,
    #[serde(default)]
    unsupported: bool,
}

fn colours_from(base: u16, length: u16) -> Vec<Colour> {
    (base..base.saturating_add(length))
        .map(|bits| Colour::new(bits).expect("a colour"))
        .collect()
}

fn row_from(base: u16) -> RowColours {
    let colours = colours_from(base, u16::try_from(ROW_COLOURS).expect("a row's length"));
    RowColours(colours.try_into().expect("a whole row"))
}

fn colour_sets() -> PopulationColourSets {
    PopulationColourSets {
        calm: colours_from(CALM_BASE, SET_LENGTH),
        escape: colours_from(ESCAPE_BASE, SET_LENGTH),
        ridley_room: RidleyRoomRows {
            baby: row_from(BABY_BASE),
            door: row_from(DOOR_BASE),
            ridley: row_from(RIDLEY_BASE),
        },
    }
}

fn name_of(debug: &str) -> String {
    debug
        .split([' ', '(', '{'])
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn placed_row(entry: &PlacedEntry) -> PlacedRow {
    let ActorSlot(slot) = entry.slot;
    match &entry.actor {
        PlacedActor::Door(door) => {
            let wait = if let actors::ceres::Phase::Placed { wait } = door.phase {
                Some(wait.get())
            } else {
                None
            };
            PlacedRow {
                slot,
                actor: format!("{:?}", door.kind),
                facing: Some(format!("{:?}", door.facing)),
                phase: name_of(&format!("{:?}", door.phase)),
                wait,
                mounted: None,
                upload: None,
            }
        }
        PlacedActor::Vent(vent) => vent_row(slot, *vent, false),
        PlacedActor::MountedVent(mounted) => vent_row(slot, mounted.vent, true),
        PlacedActor::Overlay(overlay) => PlacedRow {
            slot,
            actor: "Overlay".to_owned(),
            facing: None,
            phase: name_of(&format!("{:?}", overlay.overlay.phase)),
            wait: None,
            mounted: None,
            upload: Some(true),
        },
        PlacedActor::Ridley(placing) => PlacedRow {
            slot,
            actor: "Ridley".to_owned(),
            facing: None,
            phase: name_of(&format!("{:?}", placing.ridley.phase)),
            wait: None,
            mounted: None,
            upload: None,
        },
    }
}

fn vent_row(slot: usize, vent: actors::ceres::Vent, mounted: bool) -> PlacedRow {
    let wait = if let actors::ceres::VentPhase::Placed(wait) = vent.phase {
        Some(u16::from(wait.get()))
    } else {
        None
    };
    PlacedRow {
        slot,
        actor: "Vent".to_owned(),
        facing: Some(format!("{:?}", vent.facing)),
        phase: name_of(&format!("{:?}", vent.phase)),
        wait,
        mounted: Some(mounted),
        upload: None,
    }
}

fn expected_run(row: &ReplyRow, sets: &PopulationColourSets) -> (u16, u16, Vec<Colour>) {
    let colours = match row.colours {
        ColoursName::Calm => sets.calm.clone(),
        ColoursName::Escape => sets.escape.clone(),
        ColoursName::RoomContent => {
            let content = match row.row {
                BABY_ROW => sets.ridley_room.baby,
                OWN_ROW => sets.ridley_room.door,
                DOORS_ROW => sets.ridley_room.ridley,
                _ => panic!("no room content for row {}", row.row),
            };
            content.0[usize::from(row.from)..].to_vec()
        }
        ColoursName::Black => {
            vec![Colour::BLACK; ROW_COLOURS.saturating_sub(usize::from(row.from))]
        }
    };
    (row.row, row.from, colours)
}

fn found_run(run: &ColourRun) -> (u16, u16, Vec<Colour>) {
    (
        run.row.get().into(),
        run.from.get().into(),
        run.colours.clone(),
    )
}

impl PopulationVector {
    pub fn check(&self) -> Vec<String> {
        let sets = colour_sets();
        let place = Pair {
            x: Wrapping(PLACE),
            y: Wrapping(PLACE),
        };
        let population = Population {
            entries: self
                .population
                .iter()
                .enumerate()
                .map(|(slot, row)| PopulationEntry {
                    slot: ActorSlot(slot),
                    family: ActorFamily::Ceres(row.entry()),
                    place,
                })
                .collect(),
            station: StationProgress {
                stage: self.stage.stage(),
                ridley_beaten: self.beaten,
            },
            random: RandomNumber(self.random),
        };
        let answer = answer_population(&population, &StationActors::empty(), &sets);
        let (placed, stage, random, reply, unsupported) = match &answer {
            PopulationAnswer::Placed(placing) => (
                placing.placed.iter().map(placed_row).collect::<Vec<_>>(),
                placing.station.stage,
                placing.reply.random.0,
                placing
                    .reply
                    .colours
                    .iter()
                    .map(found_run)
                    .collect::<Vec<_>>(),
                false,
            ),
            PopulationAnswer::Unsupported => (
                Vec::new(),
                self.stage.stage(),
                self.random,
                Vec::new(),
                true,
            ),
        };
        let mut failures = Vec::new();
        let mut differ = |what: &str, expected: String, found: String| {
            if expected != found {
                failures.push(format!(
                    "{}: {what}: expected {expected}, found {found}",
                    self.id
                ));
            }
        };
        let after = &self.after;
        differ(
            "unsupported",
            format!("{}", after.unsupported),
            format!("{unsupported}"),
        );
        differ(
            "placed",
            format!("{:?}", after.placed),
            format!("{placed:?}"),
        );
        if let Some(expected) = after.stage {
            differ(
                "stage",
                format!("{:?}", expected.stage()),
                format!("{stage:?}"),
            );
        }
        if let Some(expected) = after.random {
            differ("random", format!("{expected}"), format!("{random}"));
        }
        if let Some(rows) = &after.reply {
            let expected: Vec<_> = rows.iter().map(|row| expected_run(row, &sets)).collect();
            differ("reply", format!("{expected:?}"), format!("{reply:?}"));
        }
        failures
    }
}
