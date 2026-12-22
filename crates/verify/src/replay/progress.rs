use super::{compare::Observation, data_failure, result::Outcome};
use core::num::Wrapping;
use oracle_record::FrameRecord;
use session::progress::{DoorId, LocationId, MapStatus, Progress, Report, ZebetiteCount};
use types::supplies::{Ammo, ReserveMode, Stock};
use types::{Area, Beam, BossKind, Event, Item, Membership, Set, StationId, WholeEnergy};

const PLANET_AWAKE_SETTER: u32 = 0x84_BE0B;
const EVENTS: [(u16, Event, &str); 18] = [
    (0, Event::PlanetAwake, "PlanetAwake"),
    (2, Event::MotherBrainTankBroken, "MotherBrainTankBroken"),
    (6, Event::PhantoonStatueGrey, "PhantoonStatueGrey"),
    (7, Event::RidleyStatueGrey, "RidleyStatueGrey"),
    (8, Event::DraygonStatueGrey, "DraygonStatueGrey"),
    (9, Event::KraidStatueGrey, "KraidStatueGrey"),
    (10, Event::TourianOpen, "TourianOpen"),
    (11, Event::GlassTunnelBroken, "GlassTunnelBroken"),
    (12, Event::AcidReceded, "AcidReceded"),
    (13, Event::ShaktoolPath, "ShaktoolPath"),
    (14, Event::TimeBombSet, "TimeBombSet"),
    (15, Event::AnimalsFreed, "AnimalsFreed"),
    (16, Event::MetroidRoom1Empty, "MetroidRoom1Empty"),
    (17, Event::MetroidRoom2Empty, "MetroidRoom2Empty"),
    (18, Event::MetroidRoom3Empty, "MetroidRoom3Empty"),
    (19, Event::MetroidRoom4Empty, "MetroidRoom4Empty"),
    (20, Event::TourianRoomsUnset, "TourianRoomsUnset"),
    (21, Event::LavaQuakeOutrun, "LavaQuakeOutrun"),
];
const ITEMS: [(u16, Item); 11] = [
    (1, Item::VariaSuit),
    (2, Item::SpringBall),
    (4, Item::MorphBall),
    (8, Item::ScrewAttack),
    (0x20, Item::GravitySuit),
    (0x100, Item::HiJumpBoots),
    (0x200, Item::SpaceJump),
    (0x1000, Item::Bombs),
    (0x2000, Item::SpeedBooster),
    (0x4000, Item::GrappleBeam),
    (0x8000, Item::XRayScope),
];
const BEAMS: [(u16, Beam); 5] = [
    (1, Beam::Wave),
    (2, Beam::Ice),
    (4, Beam::Spazer),
    (8, Beam::Plasma),
    (0x1000, Beam::Charge),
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
const AMMUNITION: [(Ammo, usize, usize); 3] = [
    (Ammo::Missiles, 0x09C8, 0x09C6),
    (Ammo::SuperMissiles, 0x09CC, 0x09CA),
    (Ammo::PowerBombs, 0x09D0, 0x09CE),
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
fn flags<E: enum_map::Enum + Copy>(value: u16, table: &[(u16, E)]) -> Result<Set<E>, Outcome> {
    let known = table.iter().fold(0, |bits, (mask, _)| bits | mask);
    if (value & !known) != 0 {
        return Err(data_failure(None, "progress unnamed flag observation"));
    }
    let mut result = Set::default();
    for &(mask, member) in table {
        if (value & mask) != 0 {
            result.insert(member);
        } else {
            result.remove(member);
        }
    }
    Ok(result)
}

pub(crate) fn decode(wram: &[u8]) -> Result<Progress, Outcome> {
    let mut progress = Progress::default();
    progress.inventory.items = flags(word(wram, 0x09A4)?, &ITEMS)?;
    progress.inventory.items_switched_on = flags(word(wram, 0x09A2)?, &ITEMS)?;
    progress.inventory.beams = flags(word(wram, 0x09A8)?, &BEAMS)?;
    progress.inventory.beams_switched_on = flags(word(wram, 0x09A6)?, &BEAMS)?;
    let whole = |at| {
        WholeEnergy::new(word(wram, at)?)
            .ok_or_else(|| data_failure(None, "progress energy capacity or reserve"))
    };
    let supplies = &mut progress.inventory.supplies;
    supplies.energy_capacity = whole(0x09C4)?;
    supplies.reserve.energy = whole(0x09D6)?;
    supplies.reserve.capacity = whole(0x09D4)?;
    supplies.reserve.mode = match word(wram, 0x09C0)? {
        0 => ReserveMode::NoTank,
        1 => ReserveMode::Automatic,
        2 => ReserveMode::Manual,
        _ => return Err(data_failure(None, "progress reserve mode")),
    };
    for (ammo, capacity, count) in AMMUNITION {
        supplies.ammunition[ammo] = Stock {
            count: word(wram, count)?,
            capacity: word(wram, capacity)?,
        };
    }
    for (index, event, _) in EVENTS {
        if bit(wram, 0xD820, index)? != 0 {
            progress.events.insert(event);
        } else {
            progress.events.remove(event);
        }
    }
    progress.zebetites = ZebetiteCount::new(u16::from((byte(wram, 0xD820)? >> 3) & 7))
        .ok_or_else(|| data_failure(None, "progress zebetite count"))?;
    for (index, area) in AREAS.into_iter().enumerate() {
        progress.defeated[area] = flags(
            u16::from(byte(wram, 0xD828_usize.saturating_add(index))?),
            &[
                (1, BossKind::MainBoss),
                (2, BossKind::MiniBoss),
                (4, BossKind::Torizo),
            ],
        )?;
        progress.maps[area] = match byte(wram, 0xD908_usize.saturating_add(index))? {
            0 => MapStatus::Unmapped,
            0xFF => MapStatus::Downloaded,
            _ => MapStatus::OnArrival,
        };
        stations(wram, index, |station| {
            let _ = progress.stations[area].insert(station);
        })?;
    }
    for index in 0..512 {
        if bit(wram, 0xD870, index)? != 0 {
            let _ = progress.emptied.0.insert(LocationId(index));
        }
        if bit(wram, 0xD8B0, index)? != 0 {
            let _ = progress.opened.0.insert(DoorId(index));
        }
    }
    progress.items_placed = Wrapping(word(wram, 0xD91A)?);
    Ok(progress)
}

fn stations(wram: &[u8], index: usize, mut insert: impl FnMut(StationId)) -> Result<(), Outcome> {
    for station in 0..8 {
        if bit(
            wram,
            0xD8F8_usize.saturating_add(index.saturating_mul(2)),
            station,
        )? != 0
        {
            insert(StationId(station));
        }
    }
    Ok(())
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
    let mut observations = EVENTS
        .into_iter()
        .map(|(index, _, name)| {
            let membership = match bit(wram, 0xD820, index)? {
                0 => Membership::Absent,
                _ => Membership::Present,
            };
            Observation::encoded(&format!("progress.events.{name}"), &membership)
        })
        .collect::<Result<Vec<_>, Outcome>>()?;
    observations.push(Observation::quantity(
        "progress.zebetites",
        i64::from((byte(wram, 0xD820)? >> 3) & 7),
    ));
    Ok(observations)
}

pub(crate) fn actual(progress: &Progress) -> Result<Vec<Observation>, Outcome> {
    let mut observations = EVENTS
        .into_iter()
        .map(|(_, event, name)| {
            let membership = if progress.events.contains(event) {
                Membership::Present
            } else {
                Membership::Absent
            };
            Observation::encoded(&format!("progress.events.{name}"), &membership)
        })
        .collect::<Result<Vec<_>, Outcome>>()?;
    observations.push(Observation::quantity(
        "progress.zebetites",
        i64::from(progress.zebetites.get()),
    ));
    Ok(observations)
}
