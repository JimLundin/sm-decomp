use crate::support::source::Source;
use crate::{ActorName, actor_names, named_actor, station_actors};
use actors::ceres::{
    CeresEntry, CeresOwners, ColourSet, DoorEntry, PlacedActor, PopulationColourSets,
    RidleyRoomColours, Stage, StationProgress, VentFacing, VentMount,
};
use actors::{
    ActorFamily, ColourRun, FamiliesAnswer, Population, PopulationEntry, answer_population,
};
use core::num::Wrapping;
use enum_map::enum_map;
use render::{ActorOwner, Colour, ColourOwner, SEEN_COLOURS, SeenColours};
use serde::Deserialize;
use shared_random::RandomNumber;
use types::{Pair, Side};

const DOORS_OWNER: ActorOwner = ActorOwner(0);
const HIS_DOOR_OWNER: ActorOwner = ActorOwner(1);
const BABY_OWNER: ActorOwner = ActorOwner(2);
const CALM_BASE: u16 = 0x100;
const ESCAPE_BASE: u16 = 0x200;
const BABY_BASE: u16 = 0x300;
const DOOR_BASE: u16 = 0x400;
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
    over: OwnerName,
    colours: ColoursName,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum OwnerName {
    Doors,
    HisDoor,
    Baby,
}

impl OwnerName {
    const fn owner(self) -> ColourOwner {
        ColourOwner::Actor(match self {
            Self::Doors => DOORS_OWNER,
            Self::HisDoor => HIS_DOOR_OWNER,
            Self::Baby => BABY_OWNER,
        })
    }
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
    held: Vec<ActorName>,
}

fn colours_from(base: u16, length: u16) -> Vec<Colour> {
    (base..base.saturating_add(length))
        .map(|bits| Colour::new(bits).expect("a colour"))
        .collect()
}

fn seen_set(base: u16) -> SeenColours {
    let length = u16::try_from(SEEN_COLOURS).expect("a set's length");
    SeenColours(colours_from(base, length).try_into().expect("a whole set"))
}

fn colour_sets() -> PopulationColourSets {
    PopulationColourSets {
        doors: enum_map! {
            ColourSet::Calm => seen_set(CALM_BASE),
            ColourSet::Escape => seen_set(ESCAPE_BASE),
        },
        ridley_room: RidleyRoomColours {
            baby: seen_set(BABY_BASE),
            his_door: seen_set(DOOR_BASE),
        },
        owners: CeresOwners {
            doors: DOORS_OWNER,
            his_door: HIS_DOOR_OWNER,
            baby: BABY_OWNER,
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

fn placed_row(actor: &PlacedActor) -> PlacedRow {
    match actor {
        PlacedActor::Door(door) => {
            let wait = if let actors::ceres::Phase::Placed { wait } = door.phase {
                Some(wait.get())
            } else {
                None
            };
            PlacedRow {
                actor: format!("{:?}", door.kind),
                facing: Some(format!("{:?}", door.facing)),
                phase: name_of(&format!("{:?}", door.phase)),
                wait,
                mounted: None,
                upload: None,
            }
        }
        PlacedActor::Vent(vent) => vent_row(*vent, false),
        PlacedActor::MountedVent(mounted) => vent_row(mounted.vent, true),
        PlacedActor::Overlay(overlay) => PlacedRow {
            actor: "Overlay".to_owned(),
            facing: None,
            phase: name_of(&format!("{:?}", overlay.overlay.phase)),
            wait: None,
            mounted: None,
            upload: Some(true),
        },
        PlacedActor::Ridley(placing) => PlacedRow {
            actor: "Ridley".to_owned(),
            facing: None,
            phase: name_of(&format!("{:?}", placing.ridley.phase)),
            wait: None,
            mounted: None,
            upload: None,
        },
    }
}

fn vent_row(vent: actors::ceres::Vent, mounted: bool) -> PlacedRow {
    let wait = if let actors::ceres::VentPhase::Placed(wait) = vent.phase {
        Some(u16::from(wait.get()))
    } else {
        None
    };
    PlacedRow {
        actor: "Vent".to_owned(),
        facing: Some(format!("{:?}", vent.facing)),
        phase: name_of(&format!("{:?}", vent.phase)),
        wait,
        mounted: Some(mounted),
        upload: None,
    }
}

fn expected_run(row: &ReplyRow, sets: &PopulationColourSets) -> ColourRun {
    let colours = match (row.colours, row.over) {
        (ColoursName::Calm, _) => sets.doors[ColourSet::Calm],
        (ColoursName::Escape, _) => sets.doors[ColourSet::Escape],
        (ColoursName::RoomContent, OwnerName::Baby) => sets.ridley_room.baby,
        (ColoursName::RoomContent, OwnerName::HisDoor) => sets.ridley_room.his_door,
        (ColoursName::RoomContent, OwnerName::Doors) => panic!("no room content for the doors"),
        (ColoursName::Black, _) => SeenColours::BLACK,
    };
    ColourRun {
        over: row.over.owner(),
        colours: colours.0.to_vec(),
    }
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
                .map(|row| PopulationEntry {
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
        let mut held = station_actors(&[], |&name| named_actor(name));
        let placing = answer_population(&population, &mut held, &sets);
        let placed: Vec<_> = placing.placed.iter().map(placed_row).collect();
        let stage = placing.station.stage;
        let (random, reply, unsupported) = match &placing.answer {
            FamiliesAnswer::Reply(reply) => (reply.random.0, reply.colours.clone(), false),
            FamiliesAnswer::Unsupported => (self.random, Vec::new(), true),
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
        differ(
            "held",
            format!("{:?}", after.held),
            format!("{:?}", actor_names(&held)),
        );
        if let Some(rows) = &after.reply {
            let expected: Vec<_> = rows.iter().map(|row| expected_run(row, &sets)).collect();
            differ("reply", format!("{expected:?}"), format!("{reply:?}"));
        }
        failures
    }
}
