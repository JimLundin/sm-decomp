use ::save_files::{PlayerProfile, Progress, RememberedMaps, blank_maps};
use game::exact::save_files::{profile_from_bytes, progress_from_bytes};
use types::save_files::{ExploredCells, MAP_BYTES};
use types::{Area, StationId};

const AREAS: [Area; 7] = [
    Area::Crateria,
    Area::Brinstar,
    Area::Norfair,
    Area::WreckedShip,
    Area::Maridia,
    Area::Tourian,
    Area::Ceres,
];

pub(super) struct Capture {
    pub(super) profile: PlayerProfile,
    pub(super) progress: Progress,
    pub(super) maps: RememberedMaps,
    pub(super) live_map: ExploredCells,
    pub(super) area: Area,
    pub(super) station: StationId,
}

impl Capture {
    pub(super) fn from_record(record: &oracle_record::FrameRecord) -> Option<Self> {
        let read = |at: usize| {
            record
                .wram
                .get(at..at.checked_add(2)?)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u16::from_le_bytes)
        };
        let area = *AREAS.get(usize::from(read(0x079f)?))?;
        let station = StationId(read(0x078b)?);
        let profile = profile_from_bytes(
            crate::source::SAMUS_PROFILE
                .read(&record.wram)
                .ok()?
                .try_into()
                .ok()?,
        );
        let progress = progress_from_bytes(
            crate::source::SAVED_PROGRESS
                .read(&record.wram)
                .ok()?
                .try_into()
                .ok()?,
            read(0xd91a)?,
        );
        let mut maps = blank_maps();
        for (area, bytes) in AREAS.into_iter().zip(
            crate::source::EXPLORED_MAPS
                .read(&record.wram)
                .ok()?
                .as_chunks::<MAP_BYTES>()
                .0,
        ) {
            maps[area].as_mut_slice().copy_from_slice(bytes);
        }
        let live_map = ExploredCells::new(
            crate::source::MAP_TILES_EXPLORED
                .read(&record.wram)
                .ok()?
                .to_vec(),
        )?;
        Some(Self {
            profile,
            progress,
            maps,
            live_map,
            area,
            station,
        })
    }
}

#[cfg(test)]
mod tests;
