use super::{compare::Observation, data_failure, result::Outcome};
use core::num::Wrapping;
use enum_map::EnumMap;
use oracle_record::FrameRecord;
use session::progress::{
    DoorId, Inventory, LocationId, MapStatus, Progress, Remembered, Report, ZebetiteCount,
};
use std::collections::BTreeSet;
use types::supplies::{Ammo, Reserve, ReserveMode, Stock, Supplies};
use types::{Area, Beam, BossKind, Event, Item, Membership, Set, StationId, WholeEnergy};

const PLANET_AWAKE_SETTER: u32 = 0x84_BE0B;
struct EventBit {
    index: u16,
    event: Event,
    label: &'static str,
}

const EVENTS: &[EventBit] = &[
    EventBit {
        index: 0,
        event: Event::PlanetAwake,
        label: "PlanetAwake",
    },
    EventBit {
        index: 2,
        event: Event::MotherBrainTankBroken,
        label: "MotherBrainTankBroken",
    },
    EventBit {
        index: 6,
        event: Event::PhantoonStatueGrey,
        label: "PhantoonStatueGrey",
    },
    EventBit {
        index: 7,
        event: Event::RidleyStatueGrey,
        label: "RidleyStatueGrey",
    },
    EventBit {
        index: 8,
        event: Event::DraygonStatueGrey,
        label: "DraygonStatueGrey",
    },
    EventBit {
        index: 9,
        event: Event::KraidStatueGrey,
        label: "KraidStatueGrey",
    },
    EventBit {
        index: 10,
        event: Event::TourianOpen,
        label: "TourianOpen",
    },
    EventBit {
        index: 11,
        event: Event::GlassTunnelBroken,
        label: "GlassTunnelBroken",
    },
    EventBit {
        index: 12,
        event: Event::AcidReceded,
        label: "AcidReceded",
    },
    EventBit {
        index: 13,
        event: Event::ShaktoolPath,
        label: "ShaktoolPath",
    },
    EventBit {
        index: 14,
        event: Event::TimeBombSet,
        label: "TimeBombSet",
    },
    EventBit {
        index: 15,
        event: Event::AnimalsFreed,
        label: "AnimalsFreed",
    },
    EventBit {
        index: 16,
        event: Event::MetroidRoom1Empty,
        label: "MetroidRoom1Empty",
    },
    EventBit {
        index: 17,
        event: Event::MetroidRoom2Empty,
        label: "MetroidRoom2Empty",
    },
    EventBit {
        index: 18,
        event: Event::MetroidRoom3Empty,
        label: "MetroidRoom3Empty",
    },
    EventBit {
        index: 19,
        event: Event::MetroidRoom4Empty,
        label: "MetroidRoom4Empty",
    },
    EventBit {
        index: 20,
        event: Event::TourianRoomsUnset,
        label: "TourianRoomsUnset",
    },
    EventBit {
        index: 21,
        event: Event::LavaQuakeOutrun,
        label: "LavaQuakeOutrun",
    },
];
struct Flag<E> {
    mask: u16,
    member: E,
}

impl<E> Flag<E> {
    const fn new(mask: u16, member: E) -> Self {
        Self { mask, member }
    }
}

const ITEMS: [Flag<Item>; 11] = [
    Flag::new(1, Item::VariaSuit),
    Flag::new(2, Item::SpringBall),
    Flag::new(4, Item::MorphBall),
    Flag::new(8, Item::ScrewAttack),
    Flag::new(0x20, Item::GravitySuit),
    Flag::new(0x100, Item::HiJumpBoots),
    Flag::new(0x200, Item::SpaceJump),
    Flag::new(0x1000, Item::Bombs),
    Flag::new(0x2000, Item::SpeedBooster),
    Flag::new(0x4000, Item::GrappleBeam),
    Flag::new(0x8000, Item::XRayScope),
];
const BEAMS: [Flag<Beam>; 5] = [
    Flag::new(1, Beam::Wave),
    Flag::new(2, Beam::Ice),
    Flag::new(4, Beam::Spazer),
    Flag::new(8, Beam::Plasma),
    Flag::new(0x1000, Beam::Charge),
];
const BOSS_FLAGS: [Flag<BossKind>; 3] = [
    Flag::new(1, BossKind::MainBoss),
    Flag::new(2, BossKind::MiniBoss),
    Flag::new(4, BossKind::Torizo),
];
const AREAS: [Area; 7] = [
    Area::Crateria,
    Area::Brinstar,
    Area::Norfair,
    Area::WreckedShip,
    Area::Maridia,
    Area::Tourian,
    Area::Ceres,
];
fn byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "progress RAM observation"))
}
fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    Ok(u16::from_le_bytes([
        byte(wram, at)?,
        byte(wram, at.saturating_add(1))?,
    ]))
}
fn bit(wram: &[u8], base: usize, index: u16) -> Result<u8, Outcome> {
    Ok((byte(wram, base.saturating_add(usize::from(index / 8)))? >> (index % 8)) & 1)
}
fn flags<E: enum_map::Enum + Copy>(value: u16, table: &[Flag<E>]) -> Result<Set<E>, Outcome> {
    let known = table.iter().fold(0, |bits, flag| bits | flag.mask);
    let mut result = Set::default();
    for &Flag { mask, member } in table {
        if (value & mask) != 0 {
            result.insert(member);
        } else {
            result.remove(member);
        }
    }
    if (value & !known) == 0 {
        Ok(result)
    } else {
        Err(data_failure(None, "progress unnamed flag observation"))
    }
}

fn decode_inventory(wram: &[u8]) -> Result<Inventory, Outcome> {
    let items = flags(word(wram, 0x09A4)?, &ITEMS)?;
    let items_switched_on = flags(word(wram, 0x09A2)?, &ITEMS)?;
    let beams = flags(word(wram, 0x09A8)?, &BEAMS)?;
    let beams_switched_on = flags(word(wram, 0x09A6)?, &BEAMS)?;
    let whole = |at| {
        WholeEnergy::new(word(wram, at)?)
            .ok_or_else(|| data_failure(None, "progress energy capacity or reserve"))
    };
    let energy_capacity = whole(0x09C4)?;
    let reserve = Reserve {
        energy: whole(0x09D6)?,
        capacity: whole(0x09D4)?,
        mode: match word(wram, 0x09C0)? {
            0 => Ok(ReserveMode::NoTank),
            1 => Ok(ReserveMode::Automatic),
            2 => Ok(ReserveMode::Manual),
            _ => Err(data_failure(None, "progress reserve mode")),
        }?,
    };
    Ok(Inventory {
        items,
        items_switched_on,
        beams,
        beams_switched_on,
        supplies: Supplies {
            energy_capacity,
            reserve,
            ammunition: decode_ammunition(wram)?,
        },
    })
}

fn decode_ammunition(wram: &[u8]) -> Result<enum_map::EnumMap<Ammo, Stock>, Outcome> {
    let stock = |count, capacity| -> Result<Stock, Outcome> {
        Ok(Stock {
            count: word(wram, count)?,
            capacity: word(wram, capacity)?,
        })
    };
    let missiles = stock(0x09C6, 0x09C8)?;
    let super_missiles = stock(0x09CA, 0x09CC)?;
    let power_bombs = stock(0x09CE, 0x09D0)?;
    Ok(enum_map::EnumMap::from_fn(|kind| match kind {
        Ammo::Missiles => missiles,
        Ammo::SuperMissiles => super_missiles,
        Ammo::PowerBombs => power_bombs,
    }))
}

pub(crate) fn decode(wram: &[u8]) -> Result<Progress, Outcome> {
    let inventory = decode_inventory(wram)?;
    let events = EVENTS
        .iter()
        .map(|&EventBit { index, event, .. }| recorded_event(wram, index, event))
        .filter_map(Result::transpose)
        .collect::<Result<Set<Event>, Outcome>>()?;
    let zebetites = ZebetiteCount::new(u16::from((byte(wram, 0xD820)? >> 3) & 7))
        .ok_or_else(|| data_failure(None, "progress zebetite count"))?;
    let areas = AREAS
        .into_iter()
        .enumerate()
        .map(|(index, area)| recorded_area(wram, index, area))
        .collect::<Result<Vec<RecordedArea>, Outcome>>()?;
    let places = (0..512)
        .map(|index| recorded_place(wram, index))
        .collect::<Result<Vec<RecordedPlace>, Outcome>>()?;
    Ok(Progress {
        inventory,
        events,
        zebetites,
        defeated: areas
            .iter()
            .map(|record| (record.area, record.defeated))
            .collect(),
        emptied: Remembered(places.iter().filter_map(|place| place.emptied).collect()),
        opened: Remembered(places.iter().filter_map(|place| place.opened).collect()),
        maps: EnumMap::from_fn(|area| {
            match areas.iter().rev().find(|record| record.area == area) {
                Some(record) => record.map,
                None => MapStatus::Unmapped,
            }
        }),
        stations: areas
            .iter()
            .map(|record| (record.area, record.stations.clone()))
            .collect(),
        items_placed: Wrapping(word(wram, 0xD91A)?),
    })
}

struct RecordedArea {
    area: Area,
    defeated: Set<BossKind>,
    map: MapStatus,
    stations: BTreeSet<StationId>,
}

fn recorded_area(wram: &[u8], index: usize, area: Area) -> Result<RecordedArea, Outcome> {
    Ok(RecordedArea {
        area,
        defeated: flags(
            u16::from(byte(wram, 0xD828_usize.saturating_add(index))?),
            &BOSS_FLAGS,
        )?,
        map: match byte(wram, 0xD908_usize.saturating_add(index))? {
            0 => MapStatus::Unmapped,
            0xFF => MapStatus::Downloaded,
            _ => MapStatus::OnArrival,
        },
        stations: stations(wram, index)?,
    })
}

fn recorded_event(wram: &[u8], index: u16, event: Event) -> Result<Option<Event>, Outcome> {
    Ok(match bit(wram, 0xD820, index)? {
        0 => None,
        _ => Some(event),
    })
}

struct RecordedPlace {
    emptied: Option<LocationId>,
    opened: Option<DoorId>,
}

fn recorded_place(wram: &[u8], index: u16) -> Result<RecordedPlace, Outcome> {
    Ok(RecordedPlace {
        emptied: match bit(wram, 0xD870, index)? {
            0 => None,
            _ => Some(LocationId(index)),
        },
        opened: match bit(wram, 0xD8B0, index)? {
            0 => None,
            _ => Some(DoorId(index)),
        },
    })
}

fn stations(wram: &[u8], index: usize) -> Result<BTreeSet<StationId>, Outcome> {
    (0..8)
        .map(|station| recorded_station(wram, index, station))
        .filter_map(Result::transpose)
        .collect()
}

fn recorded_station(wram: &[u8], index: usize, station: u16) -> Result<Option<StationId>, Outcome> {
    let base = 0xD8F8_usize.saturating_add(index.saturating_mul(2));
    Ok(match bit(wram, base, station)? {
        0 => None,
        _ => Some(StationId(station)),
    })
}

pub(crate) fn validate_watches(watched: &[u32]) -> Result<(), Outcome> {
    if watched.contains(&PLANET_AWAKE_SETTER) {
        Ok(())
    } else {
        Err(data_failure(None, "progress fixed-event watch absent"))
    }
}

pub(crate) fn input(record: &FrameRecord) -> Vec<Report> {
    record
        .hits
        .iter()
        .filter(|hit| hit.pc == PLANET_AWAKE_SETTER)
        .map(|_| Report::Happened(Event::PlanetAwake))
        .collect()
}

pub(crate) fn expected(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    let events = EVENTS
        .iter()
        .map(|event| recorded_membership(wram, event))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    let zebetites = Observation::quantity(
        "progress.zebetites",
        i64::from((byte(wram, 0xD820)? >> 3) & 7),
    );
    Ok(Vec::from_iter(events.into_iter().chain([zebetites])))
}

fn recorded_membership(
    wram: &[u8],
    &EventBit { index, label, .. }: &EventBit,
) -> Result<Observation, Outcome> {
    let membership = match bit(wram, 0xD820, index)? {
        0 => Membership::Absent,
        _ => Membership::Present,
    };
    Observation::encoded(&format!("progress.events.{label}"), &membership)
}

pub(crate) fn actual(progress: &Progress) -> Result<Vec<Observation>, Outcome> {
    let events = EVENTS
        .iter()
        .map(|event| modelled_membership(progress, event))
        .collect::<Result<Vec<Observation>, Outcome>>()?;
    let zebetites =
        Observation::quantity("progress.zebetites", i64::from(progress.zebetites.get()));
    Ok(Vec::from_iter(events.into_iter().chain([zebetites])))
}

fn modelled_membership(
    progress: &Progress,
    &EventBit { event, label, .. }: &EventBit,
) -> Result<Observation, Outcome> {
    let membership = if progress.events.contains(event) {
        Membership::Present
    } else {
        Membership::Absent
    };
    Observation::encoded(&format!("progress.events.{label}"), &membership)
}
