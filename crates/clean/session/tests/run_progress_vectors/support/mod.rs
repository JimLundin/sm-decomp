use core::num;
use std::collections::BTreeMap;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Deserializer};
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
    pub area: Named<Area>,
    #[serde(default)]
    rules: RulesRow,
    pub before: State,
    reports: Option<Vec<ReportRow>>,
    after: Option<State>,
    fill_energy: Option<WholeEnergy>,
    asks: Option<Asks>,
    answers: Option<Answers>,
}

pub(crate) enum Check<'a> {
    Frame {
        reports: Vec<Report>,
        after: Box<Progress>,
        asked: Asked,
    },
    Asks {
        asks: &'a Asks,
        answers: &'a Answers,
    },
}

impl Vector {
    pub(crate) fn check(&self) -> Check<'_> {
        let Named(area) = self.area;
        match (
            &self.reports,
            &self.after,
            &self.asks,
            &self.answers,
            self.fill_energy,
        ) {
            (Some(reports), Some(after), None, None, fill_energy) => Check::Frame {
                reports: reports.iter().map(|r| r.report(area)).collect(),
                after: Box::new(after.progress()),
                asked: asked(fill_energy),
            },
            (None, None, Some(asks), Some(answers), None) => Check::Asks { asks, answers },
            _ => panic!(
                "{}: a vector is reports and after, or asks and answers",
                self.id
            ),
        }
    }

    pub(crate) fn rules(&self) -> Rules {
        let reference = Rules::reference();
        let RulesRow {
            switches_off,
            divisors,
        } = &self.rules;
        Rules {
            switches_off: match switches_off {
                Some(rows) => switches_off_table(rows),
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

fn switches_off_table(rows: &BTreeMap<Named<Beam>, Vec<Named<Beam>>>) -> EnumMap<Beam, Vec<Beam>> {
    per_member(rows, |beams| {
        beams.iter().map(|&Named(beam)| beam).collect()
    })
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    switches_off: Option<BTreeMap<Named<Beam>, Vec<Named<Beam>>>>,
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Named<T>(pub T);

macro_rules! named_by {
    ($model:ident, $names:ident { $($(#[$attr:meta])* $member:ident),* $(,)? }) => {
        #[derive(Deserialize)]
        enum $names {
            $($(#[$attr])* $member),*
        }

        impl From<$names> for $model {
            fn from(name: $names) -> Self {
                match name {
                    $($names::$member => Self::$member),*
                }
            }
        }

        impl From<$model> for $names {
            fn from(member: $model) -> Self {
                match member {
                    $($model::$member => Self::$member),*
                }
            }
        }

        impl<'de> Deserialize<'de> for Named<$model> {
            fn deserialize<D: Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
                $names::deserialize(reader).map(|name| Named(name.into()))
            }
        }
    };
}

named_by!(
    Area,
    AreaNames {
        Brinstar,
        Ceres,
        Crateria,
        Maridia,
        Norfair,
        Tourian,
        WreckedShip,
    }
);

named_by!(
    Item,
    ItemNames {
        Bombs,
        GrappleBeam,
        GravitySuit,
        HiJumpBoots,
        MorphBall,
        ScrewAttack,
        SpaceJump,
        SpeedBooster,
        SpringBall,
        VariaSuit,
        XRayScope,
    }
);

named_by!(
    Beam,
    BeamNames {
        Charge,
        Ice,
        Plasma,
        Spazer,
        Wave,
    }
);

named_by!(
    Event,
    EventNames {
        AcidReceded,
        AnimalsFreed,
        DraygonStatueGrey,
        GlassTunnelBroken,
        KraidStatueGrey,
        LavaQuakeOutrun,
        MetroidRoom1Empty,
        MetroidRoom2Empty,
        MetroidRoom3Empty,
        MetroidRoom4Empty,
        MotherBrainTankBroken,
        PhantoonStatueGrey,
        PlanetAwake,
        RidleyStatueGrey,
        ShaktoolPath,
        TimeBombSet,
        TourianOpen,
        TourianRoomsUnset,
    }
);

named_by!(
    BossKind,
    BossKindNames {
        MainBoss,
        MiniBoss,
        Torizo,
    }
);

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

impl From<TankNames> for Supply {
    fn from(name: TankNames) -> Self {
        match name {
            TankNames::Energy => Self::Energy,
            TankNames::Reserve => Self::Reserve,
            TankNames::Missiles => Self::Ammo(Ammo::Missiles),
            TankNames::SuperMissiles => Self::Ammo(Ammo::SuperMissiles),
            TankNames::PowerBombs => Self::Ammo(Ammo::PowerBombs),
        }
    }
}

named_by!(
    ReserveMode,
    ReserveModeNames {
        #[serde(rename = "None")]
        NoTank,
        Automatic,
        Manual,
    }
);

named_by!(
    MapStatus,
    MapNames {
        #[serde(skip_deserializing)]
        Unmapped,
        Downloaded,
        OnArrival,
    }
);

fn set<K: Enum + Copy>(names: &[Named<K>]) -> Set<K> {
    names.iter().map(|&Named(member)| member).collect()
}

fn per_member<K: Enum + Copy, T, V: Default>(
    rows: &BTreeMap<Named<K>, T>,
    value: impl Fn(&T) -> V,
) -> EnumMap<K, V> {
    rows.iter()
        .map(|(&Named(member), row)| (member, value(row)))
        .collect()
}

const HEADER_ENERGY: WholeEnergy = WholeEnergy::new(99).unwrap();

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct State {
    items: Vec<Named<Item>>,
    equipped: Vec<Named<Item>>,
    beams: Vec<Named<Beam>>,
    beams_equipped: Vec<Named<Beam>>,
    capacity: Capacity,
    reserve_energy: WholeEnergy,
    missiles: u16,
    super_missiles: u16,
    power_bombs: u16,
    reserve_mode: Named<ReserveMode>,
    events: Vec<Named<Event>>,
    zebetites: ZebetiteCount,
    defeated: BTreeMap<Named<Area>, Vec<Named<BossKind>>>,
    emptied: Vec<u16>,
    opened: Vec<u16>,
    maps: BTreeMap<Named<Area>, Named<MapStatus>>,
    stations: BTreeMap<Named<Area>, Vec<u16>>,
    items_placed: u16,
}

impl Default for State {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            equipped: Vec::new(),
            beams: Vec::new(),
            beams_equipped: Vec::new(),
            capacity: Capacity::default(),
            reserve_energy: WholeEnergy::ZERO,
            missiles: 0,
            super_missiles: 0,
            power_bombs: 0,
            reserve_mode: Named(ReserveMode::NoTank),
            events: Vec::new(),
            zebetites: ZebetiteCount::NONE,
            defeated: BTreeMap::new(),
            emptied: Vec::new(),
            opened: Vec::new(),
            maps: BTreeMap::new(),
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
    pub(crate) fn progress(&self) -> Progress {
        let capacity = &self.capacity;
        let ammunition = EnumMap::from_fn(|ammo| match ammo {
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
        });
        Progress {
            inventory: Inventory {
                items: set(&self.items),
                items_switched_on: set(&self.equipped),
                beams: set(&self.beams),
                beams_switched_on: set(&self.beams_equipped),
                supplies: Supplies {
                    energy_capacity: capacity.energy,
                    reserve: Reserve {
                        energy: self.reserve_energy,
                        capacity: capacity.reserve,
                        mode: self.reserve_mode.0,
                    },
                    ammunition,
                },
            },
            events: set(&self.events),
            zebetites: self.zebetites,
            defeated: per_member(&self.defeated, |kinds| set(kinds)),
            emptied: Remembered(self.emptied.iter().map(|&id| LocationId(id)).collect()),
            opened: Remembered(self.opened.iter().map(|&id| DoorId(id)).collect()),
            maps: per_member(&self.maps, |&Named(map)| map),
            stations: per_member(&self.stations, |ids| {
                ids.iter().map(|&id| StationId(id)).collect()
            }),
            items_placed: num::Wrapping(self.items_placed),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "report", deny_unknown_fields)]
enum ReportRow {
    Happened {
        event: Named<Event>,
    },
    ZebetiteDestroyed(vector_file::EmptyTable),
    Defeated {
        boss: Named<BossKind>,
        area: Option<Named<Area>>,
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
        area: Option<Named<Area>>,
    },
    MapOnArrival {
        area: Option<Named<Area>>,
    },
    LeftArea {
        area: Option<Named<Area>>,
    },
    Saved {
        station: u16,
        area: Option<Named<Area>>,
    },
    ItemsPlaced {
        count: u16,
    },
}

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum Taken {
    Item(Named<Item>),
    Beam(Named<Beam>),
    Tank(TankNames),
}

fn pickup(taken: Taken, amount: Option<u16>) -> Pickup {
    match (taken, amount) {
        (Taken::Item(Named(item)), None) => Pickup::Item(item),
        (Taken::Beam(Named(beam)), None) => Pickup::Beam(beam),
        (Taken::Tank(tank), Some(quantity)) => Pickup::Tank {
            supply: tank.into(),
            amount: quantity,
        },
        (Taken::Item(_) | Taken::Beam(_), Some(_)) | (Taken::Tank(_), None) => {
            panic!("a tank, and only a tank, carries an amount")
        }
    }
}

impl ReportRow {
    fn report(&self, frame_area: Area) -> Report {
        let area = |named: Option<Named<Area>>| match named {
            Some(Named(area)) => area,
            None => frame_area,
        };
        match *self {
            Self::Happened {
                event: Named(event),
            } => Report::Happened(event),
            Self::ZebetiteDestroyed(_) => Report::ZebetiteDestroyed,
            Self::Defeated {
                boss: Named(boss),
                area: named,
            } => Report::Defeated {
                boss,
                area: area(named),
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
            Self::MapStation { area: named } => Report::MapStation(area(named)),
            Self::MapOnArrival { area: named } => Report::MapOnArrival(area(named)),
            Self::LeftArea { area: named } => Report::LeftArea(area(named)),
            Self::Saved {
                station,
                area: named,
            } => Report::Saved {
                area: area(named),
                station: StationId(station),
            },
            Self::ItemsPlaced { count } => Report::ItemsPlaced(num::Wrapping(count)),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "when", deny_unknown_fields)]
enum When {
    Always(vector_file::EmptyTable),
    Happened { event: Named<Event> },
    Defeated { bosses: Vec<Named<BossKind>> },
    Has { item: Named<Item> },
    MorphBallAndMissiles(vector_file::EmptyTable),
    PowerBombs(vector_file::EmptyTable),
    EnteredBy { entrance: u16 },
}

impl When {
    fn condition(&self) -> Option<Condition> {
        Some(match self {
            Self::Always(_) => return None,
            Self::Happened {
                event: Named(event),
            } => Condition::Happened(*event),
            Self::Defeated { bosses } => Condition::Defeated(set(bosses)),
            Self::Has { item: Named(item) } => Condition::Has(*item),
            Self::MorphBallAndMissiles(_) => Condition::MorphBallAndMissiles,
            Self::PowerBombs(_) => Condition::PowerBombs,
            Self::EnteredBy { entrance } => Condition::EnteredBy(DoorwayId(*entrance)),
        })
    }
}

#[derive(Deserialize, Default, PartialEq, Eq)]
pub(crate) enum AskFor {
    #[default]
    Skip,
    Read,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Asks {
    room_states: Option<Vec<When>>,
    pub entered_by: Option<u16>,
    pub percentage: AskFor,
    emptied: Option<Vec<u16>>,
    opened: Option<Vec<u16>>,
    pub map_known: Option<Vec<Named<Area>>>,
    pub zebetites: AskFor,
}

impl Asks {
    pub(crate) fn room_states(&self) -> Option<Vec<Condition>> {
        let states = self.room_states.as_ref()?;
        let (last, conditional) = states.split_last().expect("a room has states");
        assert!(last.condition().is_none(), "a room's last state is Always");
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

#[derive(Deserialize, Debug, Default, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Answers {
    pub room_state: Option<usize>,
    pub percentage: Option<u32>,
    pub emptied: Option<Vec<ItemLocation>>,
    pub opened: Option<Vec<DoorMemory>>,
    pub map_known: Option<Vec<MapKnowledge>>,
    pub zebetites: Option<u16>,
}
