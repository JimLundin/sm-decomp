use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::plm::PlmKind;
use data::room::RoomKey;
use run_progress::{Pickup, Supply};
use std::collections::{BTreeMap, BTreeSet};
use std::num::Wrapping;
use types::{Beam, Item, LocationId};

const ITEM_BANK: u8 = 0x84;
const ROOM_BANK: u8 = 0x8f;
const DOOR_BANK: u8 = 0x83;

#[derive(Debug)]
pub struct Census {
    pub rooms: usize,
    pub versions: usize,
    pub unlinked_versions: usize,
    pub items: BTreeMap<LocationId, Pickup>,
}

fn pickup(read: Reader<'_>, header: u16) -> Result<Pickup, Refused> {
    let list = read.word(Place::new(ITEM_BANK, header.wrapping_add(2)))?;
    let bytes = read.bytes(Place::new(ITEM_BANK, list), 0x100)?;
    let bad = || read.refused(Why::Layout);
    let start = bytes
        .windows(4)
        .position(|part| part == [0x99, 0x88, 0xDD, 0x8B])
        .ok_or_else(bad)?
        .saturating_add(5);
    let at = if bytes.get(start..start.saturating_add(2)) == Some(&[0x9D, 0xE2]) {
        start.saturating_add(2)
    } else {
        start
    };
    let [code_lo, code_hi, argument_lo, argument_hi]: [u8; 4] = bytes
        .get(at..at.saturating_add(4))
        .ok_or_else(bad)?
        .try_into()
        .map_err(|_| bad())?;
    let argument = u16::from_le_bytes([argument_lo, argument_hi]);
    let tank = |supply| Pickup::Tank {
        supply,
        amount: Wrapping(argument),
    };
    Ok(match u16::from_le_bytes([code_lo, code_hi]) {
        0x88B0 => Pickup::Beam(match argument {
            0x0001 => Beam::Wave,
            0x0002 => Beam::Ice,
            0x0004 => Beam::Spazer,
            0x0008 => Beam::Plasma,
            0x1000 => Beam::Charge,
            _ => return Err(bad()),
        }),
        0x88F3 | 0x891A | 0x8941 => Pickup::Item(match argument {
            0x0001 => Item::VariaSuit,
            0x0002 => Item::SpringBall,
            0x0004 => Item::MorphBall,
            0x0008 => Item::ScrewAttack,
            0x0020 => Item::GravitySuit,
            0x0100 => Item::HiJumpBoots,
            0x0200 => Item::SpaceJump,
            0x1000 => Item::Bombs,
            0x2000 => Item::SpeedBooster,
            0x4000 => Item::GrappleBeam,
            0x8000 => Item::XRayScope,
            _ => return Err(bad()),
        }),
        0x8968 => tank(Supply::Energy),
        0x8986 => tank(Supply::Reserve),
        0x89A9 => tank(Supply::Missiles),
        0x89D2 => tank(Supply::SuperMissiles),
        0x89FB => tank(Supply::PowerBombs),
        _ => return Err(bad()),
    })
}

pub(super) fn read(image: Lorom<'_>) -> Result<Census, Refused> {
    let read = Reader::new(image, "room census");
    let mut seen = BTreeSet::new();
    let mut versions: usize = 0;
    let mut items = BTreeMap::new();
    let mut todo = vec![0x91F8, 0xDF45];
    while let Some(pointer) = todo.pop() {
        if !(0x91F8..0xE82C).contains(&pointer) || !seen.insert(pointer) {
            continue;
        }
        let room = crate::room::decode(image, RoomKey::from_room_pointer(pointer))?;
        for (_, state) in room.states() {
            versions = versions.saturating_add(1);
            for entry in &state.plms.entries {
                let (PlmKind::Item(_, argument) | PlmKind::Unmodelled { argument, .. }) =
                    entry.kind
                else {
                    continue;
                };
                if !(0xEED7..=0xEFCF).contains(&entry.kind.id()) {
                    continue;
                }
                let item = pickup(read.record("pickup census"), entry.kind.id())?;
                if items
                    .insert(LocationId(argument), item)
                    .is_some_and(|prior| prior != item)
                {
                    return Err(read.refused(Why::Layout));
                }
            }
        }
        for place in 0_u16..64 {
            let door = read.word(Place::new(
                ROOM_BANK,
                room.doors.at.offset.wrapping_add(place.wrapping_mul(2)),
            ))?;
            if !(0x88FC..0xAC00).contains(&door) {
                break;
            }
            let destination = read.word(Place::new(DOOR_BANK, door))?;
            if destination != 0 {
                todo.push(destination);
            }
        }
    }
    let unlinked = [0xB3E1, 0xE82C].map(RoomKey::from_room_pointer);
    let unlinked_versions = unlinked.into_iter().try_fold(0_usize, |total, key| {
        let room = crate::room::decode(image, key)?;
        Ok(total.saturating_add(room.states().count()))
    })?;
    Ok(Census {
        rooms: seen.len(),
        versions,
        unlinked_versions,
        items,
    })
}
