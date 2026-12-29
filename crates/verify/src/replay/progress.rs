use super::{compare::Observation, data_failure, result::Outcome};
use core::num::Wrapping;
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
    if (value & !known) == 0 {
        Ok(table
            .iter()
            .filter(|flag| value & flag.mask != 0)
            .map(|flag| flag.member)
            .collect())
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
    let events = decode_events(wram)?;
    let zebetites = ZebetiteCount::new(u16::from((byte(wram, 0xD820)? >> 3) & 7))
        .ok_or_else(|| data_failure(None, "progress zebetite count"))?;
    let areas = AREAS
        .into_iter()
        .enumerate()
        .map(|(index, area)| decode_area(wram, index).map(|decoded| (area, decoded)))
        .collect::<Result<enum_map::EnumMap<Area, AreaProgress>, Outcome>>()?;
    Ok(Progress {
        inventory,
        events,
        zebetites,
        defeated: areas.clone().map(|_, decoded| decoded.defeated),
        emptied: Remembered(
            set_bits(wram, 0xD870)?
                .into_iter()
                .map(LocationId)
                .collect(),
        ),
        opened: Remembered(set_bits(wram, 0xD8B0)?.into_iter().map(DoorId).collect()),
        maps: areas.clone().map(|_, decoded| decoded.map),
        stations: areas.map(|_, decoded| decoded.stations),
        items_placed: Wrapping(word(wram, 0xD91A)?),
    })
}

fn decode_events(wram: &[u8]) -> Result<Set<Event>, Outcome> {
    EVENTS
        .iter()
        .filter_map(|&EventBit { index, event, .. }| set_member(bit(wram, 0xD820, index), event))
        .collect()
}

#[derive(Clone, Default)]
struct AreaProgress {
    defeated: Set<BossKind>,
    map: MapStatus,
    stations: BTreeSet<StationId>,
}

fn decode_area(wram: &[u8], index: usize) -> Result<AreaProgress, Outcome> {
    Ok(AreaProgress {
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

fn set_member<T>(bit: Result<u8, Outcome>, member: T) -> Option<Result<T, Outcome>> {
    bit.map(|value| match value {
        0 => None,
        _ => Some(member),
    })
    .transpose()
}

fn set_bits(wram: &[u8], base: usize) -> Result<BTreeSet<u16>, Outcome> {
    (0..512)
        .filter_map(|index| set_member(bit(wram, base, index), index))
        .collect()
}

fn stations(wram: &[u8], index: usize) -> Result<BTreeSet<StationId>, Outcome> {
    let base = 0xD8F8_usize.saturating_add(index.saturating_mul(2));
    (0..8)
        .filter_map(|station| set_member(bit(wram, base, station), StationId(station)))
        .collect()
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

fn expected_event(
    wram: &[u8],
    &EventBit { index, label, .. }: &EventBit,
) -> Result<Observation, Outcome> {
    let membership = match bit(wram, 0xD820, index)? {
        0 => Membership::Absent,
        _ => Membership::Present,
    };
    Observation::encoded(&format!("progress.events.{label}"), &membership)
}

fn actual_event(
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

pub(crate) fn expected(wram: &[u8]) -> Result<Vec<Observation>, Outcome> {
    let mut observations = EVENTS
        .iter()
        .map(|event| expected_event(wram, event))
        .collect::<Result<Vec<_>, Outcome>>()?;
    observations.push(Observation::quantity(
        "progress.zebetites",
        i64::from((byte(wram, 0xD820)? >> 3) & 7),
    ));
    Ok(observations)
}

pub(crate) fn actual(progress: &Progress) -> Result<Vec<Observation>, Outcome> {
    let mut observations = EVENTS
        .iter()
        .map(|event| actual_event(progress, event))
        .collect::<Result<Vec<_>, Outcome>>()?;
    observations.push(Observation::quantity(
        "progress.zebetites",
        i64::from(progress.zebetites.get()),
    ));
    Ok(observations)
}
