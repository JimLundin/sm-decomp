use core::num;
use std::collections::{BTreeMap, BTreeSet};

use enum_map::{Enum, EnumMap};
use serde::Deserialize;
use session::progress::Supply;
use session::progress::{
    Asked, Condition, DoorId, Inventory, LocationId, MapStatus, Pickup, Progress, Remembered,
    Report, Rules, ZebetiteCount,
};
use types::supplies::{Ammo, Reserve, ReserveMode, Stock, Supplies};
use types::{Area, Beam, BossKind, DoorwayId, Event, Item, Set, StationId, WholeEnergy};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct VectorFile {
    pub vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vector {
    pub id: String,
    pub source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    pub area: Area,
    #[serde(default)]
    rules: RulesRow,
    pub before: State,
    reports: Option<Vec<ReportRow>>,
    after: Option<State>,
    fill_energy: Option<WholeEnergy>,
    asks: Option<Asks>,
    answers: Option<Answers>,
}

pub(crate) enum Check {
    Frame {
        reports: Vec<Report>,
        after: Box<Progress>,
        asked: Asked,
    },
    Asks {
        asks: Box<Asks>,
        answers: Box<Answers>,
    },
}

impl Vector {
    pub(crate) fn check(&self) -> Check {
        self.assert_one_check();
        match &self.reports {
            Some(reports) => Check::Frame {
                reports: reports.iter().map(|r| r.report(self.area)).collect(),
                after: Box::new(
                    self.after
                        .as_ref()
                        .expect("reports have an after")
                        .progress(),
                ),
                asked: asked(self.fill_energy),
            },
            None => Check::Asks {
                asks: Box::new(self.asks.clone().expect("a vector without reports asks")),
                answers: Box::new(self.answers.clone().expect("asks have answers")),
            },
        }
    }

    fn assert_one_check(&self) {
        let either = "a vector is reports and after, or asks and answers";
        let id = &self.id;
        assert_eq!(
            self.reports.is_some(),
            self.after.is_some(),
            "{id}: {either}"
        );
        assert_eq!(
            self.asks.is_some(),
            self.answers.is_some(),
            "{id}: {either}"
        );
        assert_ne!(
            self.reports.is_some(),
            self.asks.is_some(),
            "{id}: {either}"
        );
        assert_eq!(
            self.asks.as_ref().and(self.fill_energy),
            None,
            "{id}: {either}"
        );
    }

    pub(crate) fn rules(&self) -> Rules {
        let reference = Rules::reference();
        let RulesRow {
            switches_off,
            divisors,
        } = &self.rules;
        Rules {
            switches_off: match switches_off {
                Some(rows) => per_member(rows, Clone::clone),
                None => reference.switches_off,
            },
            divisors: match divisors {
                Some(table) => table.table(),
                None => reference.divisors,
            },
        }
    }
}

fn asked(fill_energy: Option<WholeEnergy>) -> Asked {
    let Some(capacity) = fill_energy else {
        return Asked::Nothing;
    };
    Asked::FillEnergy(capacity)
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    switches_off: Option<BTreeMap<Beam, Vec<Beam>>>,
    divisors: Option<Divisors>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Divisors {
    energy: num::NonZeroU16,
    reserve: num::NonZeroU16,
    missiles: num::NonZeroU16,
    super_missiles: num::NonZeroU16,
    power_bombs: num::NonZeroU16,
}

impl Divisors {
    fn table(&self) -> EnumMap<Supply, num::NonZeroU16> {
        EnumMap::from_fn(|supply| match supply {
            Supply::Energy => self.energy,
            Supply::Reserve => self.reserve,
            Supply::Ammo(Ammo::Missiles) => self.missiles,
            Supply::Ammo(Ammo::SuperMissiles) => self.super_missiles,
            Supply::Ammo(Ammo::PowerBombs) => self.power_bombs,
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
enum TankNames {
    #[serde(rename = "EnergyTank")]
    Energy,
    #[serde(rename = "ReserveTank")]
    Reserve,
    #[serde(rename = "MissileTank")]
    Missiles,
    #[serde(rename = "SuperMissileTank")]
    SuperMissiles,
    #[serde(rename = "PowerBombTank")]
    PowerBombs,
}

impl TankNames {
    const fn supply(self) -> Supply {
        match self {
            Self::Energy => Supply::Energy,
            Self::Reserve => Supply::Reserve,
            Self::Missiles => Supply::Ammo(Ammo::Missiles),
            Self::SuperMissiles => Supply::Ammo(Ammo::SuperMissiles),
            Self::PowerBombs => Supply::Ammo(Ammo::PowerBombs),
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(try_from = "Vec<T>")]
struct UniqueMembers<T: Ord>(BTreeSet<T>);

impl<T: Ord> TryFrom<Vec<T>> for UniqueMembers<T> {
    type Error = String;

    fn try_from(members: Vec<T>) -> Result<Self, Self::Error> {
        let supplied = members.len();
        let unique = BTreeSet::from_iter(members);
        if unique.len() == supplied {
            Ok(Self(unique))
        } else {
            Err(String::from("duplicate member"))
        }
    }
}

impl<T: Ord> Default for UniqueMembers<T> {
    fn default() -> Self {
        Self(BTreeSet::new())
    }
}

impl<T: Ord + Copy> UniqueMembers<T> {
    fn members(&self) -> BTreeSet<T> {
        self.0.clone()
    }

    fn remembered(&self) -> Remembered<T> {
        Remembered(self.members())
    }
}

impl<K: Enum + Ord + Copy> UniqueMembers<K> {
    fn enum_set(&self) -> Set<K> {
        self.0.iter().copied().collect()
    }
}

#[derive(Deserialize)]
#[serde(try_from = "BTreeMap<Area, MapStatus>")]
struct KnownMaps {
    by_area: BTreeMap<Area, MapStatus>,
}

impl TryFrom<BTreeMap<Area, MapStatus>> for KnownMaps {
    type Error = String;

    fn try_from(maps: BTreeMap<Area, MapStatus>) -> Result<Self, Self::Error> {
        if maps.values().any(|status| !status.is_known()) {
            Err("omit unmapped areas from maps".to_owned())
        } else {
            Ok(Self { by_area: maps })
        }
    }
}

fn per_member<K: Enum + Copy, T, V: Default>(
    rows: &BTreeMap<K, T>,
    value: impl Fn(&T) -> V,
) -> EnumMap<K, V> {
    rows.iter()
        .map(|(&member, row)| (member, value(row)))
        .collect()
}

const HEADER_ENERGY: WholeEnergy = WholeEnergy::new(99).unwrap();

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct State {
    items: UniqueMembers<Item>,
    equipped: UniqueMembers<Item>,
    beams: UniqueMembers<Beam>,
    beams_equipped: UniqueMembers<Beam>,
    capacity: Capacity,
    reserve_energy: WholeEnergy,
    missiles: u16,
    super_missiles: u16,
    power_bombs: u16,
    reserve_mode: ReserveMode,
    events: UniqueMembers<Event>,
    zebetites: ZebetiteCount,
    defeated: BTreeMap<Area, UniqueMembers<BossKind>>,
    emptied: UniqueMembers<LocationId>,
    opened: UniqueMembers<DoorId>,
    maps: KnownMaps,
    stations: BTreeMap<Area, UniqueMembers<StationId>>,
    items_placed: u16,
}

impl Default for State {
    fn default() -> Self {
        Self {
            items: UniqueMembers::default(),
            equipped: UniqueMembers::default(),
            beams: UniqueMembers::default(),
            beams_equipped: UniqueMembers::default(),
            capacity: Capacity::default(),
            reserve_energy: WholeEnergy::ZERO,
            missiles: 0,
            super_missiles: 0,
            power_bombs: 0,
            reserve_mode: ReserveMode::NoTank,
            events: UniqueMembers::default(),
            zebetites: ZebetiteCount::NONE,
            defeated: BTreeMap::new(),
            emptied: UniqueMembers::default(),
            opened: UniqueMembers::default(),
            maps: KnownMaps {
                by_area: BTreeMap::new(),
            },
            stations: BTreeMap::new(),
            items_placed: 0,
        }
    }
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Capacity {
    energy: WholeEnergy,
    reserve: WholeEnergy,
    missiles: u16,
    super_missiles: u16,
    power_bombs: u16,
}

impl Default for Capacity {
    fn default() -> Self {
        Self {
            energy: HEADER_ENERGY,
            reserve: WholeEnergy::ZERO,
            missiles: 0,
            super_missiles: 0,
            power_bombs: 0,
        }
    }
}

impl State {
    fn ammunition(&self) -> EnumMap<Ammo, Stock> {
        let capacity = &self.capacity;
        EnumMap::from_fn(|ammo| match ammo {
            Ammo::Missiles => Stock {
                count: self.missiles,
                capacity: capacity.missiles,
            },
            Ammo::SuperMissiles => Stock {
                count: self.super_missiles,
                capacity: capacity.super_missiles,
            },
            Ammo::PowerBombs => Stock {
                count: self.power_bombs,
                capacity: capacity.power_bombs,
            },
        })
    }

    pub(crate) fn progress(&self) -> Progress {
        let capacity = &self.capacity;
        let ammunition = self.ammunition();
        Progress {
            inventory: Inventory {
                items: self.items.enum_set(),
                items_switched_on: self.equipped.enum_set(),
                beams: self.beams.enum_set(),
                beams_switched_on: self.beams_equipped.enum_set(),
                supplies: Supplies {
                    energy_capacity: capacity.energy,
                    reserve: Reserve {
                        energy: self.reserve_energy,
                        capacity: capacity.reserve,
                        mode: self.reserve_mode,
                    },
                    ammunition,
                },
            },
            events: self.events.enum_set(),
            zebetites: self.zebetites,
            defeated: per_member(&self.defeated, UniqueMembers::enum_set),
            emptied: self.emptied.remembered(),
            opened: self.opened.remembered(),
            maps: EnumMap::from_fn(|area| {
                self.maps
                    .by_area
                    .get(&area)
                    .copied()
                    .unwrap_or(MapStatus::Unmapped)
            }),
            stations: per_member(&self.stations, UniqueMembers::members),
            items_placed: num::Wrapping(self.items_placed),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "report", deny_unknown_fields)]
enum ReportRow {
    Happened {
        event: Event,
    },
    ZebetiteDestroyed(vector_file::EmptyTable),
    Defeated {
        boss: BossKind,
        area: Option<Area>,
    },
    Taken {
        item: Taken,
        location: Option<u16>,
        amount: Option<u16>,
    },
    DoorOpened {
        door: Option<u16>,
    },
    MapStation {
        area: Option<Area>,
    },
    MapOnArrival {
        area: Option<Area>,
    },
    LeftArea {
        area: Option<Area>,
    },
    Saved {
        station: u16,
        area: Option<Area>,
    },
    ItemsPlaced {
        count: u16,
    },
}

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum Taken {
    Item(Item),
    Beam(Beam),
    Tank(TankNames),
}

const ONLY_A_TANK: &str = "a tank, and only a tank, carries an amount";

fn pickup(taken: Taken, amount: Option<u16>) -> Pickup {
    match taken {
        Taken::Item(item) => without_amount(amount, Pickup::Item(item)),
        Taken::Beam(beam) => without_amount(amount, Pickup::Beam(beam)),
        Taken::Tank(tank) => Pickup::Tank {
            supply: tank.supply(),
            amount: amount.expect(ONLY_A_TANK),
        },
    }
}

fn without_amount(amount: Option<u16>, pickup: Pickup) -> Pickup {
    assert_eq!(amount, None, "{ONLY_A_TANK}");
    pickup
}

impl ReportRow {
    fn report(self, frame_area: Area) -> Report {
        match self {
            Self::Happened { event } => Report::Happened(event),
            Self::ZebetiteDestroyed(_) => Report::ZebetiteDestroyed,
            Self::Defeated { boss, area } => Report::Defeated {
                boss,
                area: area.unwrap_or(frame_area),
            },
            Self::Taken {
                item,
                location,
                amount,
            } => Report::Taken {
                pickup: pickup(item, amount),
                location: location.map(LocationId),
            },
            Self::DoorOpened { door } => Report::DoorOpened(door.map(DoorId)),
            Self::MapStation { area } => Report::MapStation(area.unwrap_or(frame_area)),
            Self::MapOnArrival { area } => Report::MapOnArrival(area.unwrap_or(frame_area)),
            Self::LeftArea { area } => Report::LeftArea(area.unwrap_or(frame_area)),
            Self::Saved { station, area } => Report::Saved {
                area: area.unwrap_or(frame_area),
                station: StationId(station),
            },
            Self::ItemsPlaced { count } => Report::ItemsPlaced(num::Wrapping(count)),
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(tag = "when", deny_unknown_fields)]
enum When {
    Always(vector_file::EmptyTable),
    Happened { event: Event },
    Defeated { bosses: UniqueMembers<BossKind> },
    Has { item: Item },
    MorphBallAndMissiles(vector_file::EmptyTable),
    PowerBombs(vector_file::EmptyTable),
    EnteredBy { entrance: u16 },
}

impl When {
    fn condition(&self) -> Option<Condition> {
        match self {
            Self::Always(_) => None,
            &Self::Happened { event } => Some(Condition::Happened(event)),
            Self::Defeated { bosses } => Some(Condition::Defeated(bosses.enum_set())),
            &Self::Has { item } => Some(Condition::Has(item)),
            Self::MorphBallAndMissiles(_) => Some(Condition::MorphBallAndMissiles),
            Self::PowerBombs(_) => Some(Condition::PowerBombs),
            &Self::EnteredBy { entrance } => Some(Condition::EnteredBy(DoorwayId(entrance))),
        }
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
pub(crate) enum AskFor {
    Skip,
    Read,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Asks {
    room_states: Option<Vec<When>>,
    pub entered_by: Option<u16>,
    pub percentage: AskFor,
    emptied: Option<Vec<u16>>,
    opened: Option<Vec<u16>>,
    pub map_known: Option<Vec<Area>>,
    pub zebetites: AskFor,
}

impl Asks {
    pub(crate) fn room_states(&self) -> Option<Vec<Condition>> {
        let states = self.room_states.as_ref()?;
        let (last, conditional) = states.split_last().expect("a room has states");
        assert_eq!(last.condition(), None, "a room's last state is Always");
        let condition = |when: &When| {
            when.condition()
                .expect("only a room's last state is Always")
        };
        Some(conditional.iter().map(condition).collect())
    }

    pub(crate) fn emptied(&self) -> Option<Vec<LocationId>> {
        let asked = self.emptied.as_ref()?;
        Some(asked.iter().map(|&id| LocationId(id)).collect())
    }

    pub(crate) fn opened(&self) -> Option<Vec<DoorId>> {
        let asked = self.opened.as_ref()?;
        Some(asked.iter().map(|&id| DoorId(id)).collect())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum ItemLocation {
    Emptied,
    Stocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum DoorMemory {
    Opened,
    Unopened,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum MapKnowledge {
    Known,
    Unknown,
}

#[derive(Clone, Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answers {
    pub room_state: Option<usize>,
    pub percentage: Option<u32>,
    pub emptied: Option<Vec<ItemLocation>>,
    pub opened: Option<Vec<DoorMemory>>,
    pub map_known: Option<Vec<MapKnowledge>>,
    pub zebetites: Option<u16>,
}
