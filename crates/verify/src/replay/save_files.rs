use ::save_files::{PlayerProfile, Progress, blank_maps};
use enum_map::EnumMap;
use game::exact::save_files::{profile_from_bytes, progress_from_bytes};
use game::production::played::save_snapshot::SaveLocation;
use types::save_files::{ExploredCells, MAP_BYTES};
use types::{Area, StationId};

const AREA_COUNT: usize = 7;

const AREAS: [Area; AREA_COUNT] = [
    Area::Crateria,
    Area::Brinstar,
    Area::Norfair,
    Area::WreckedShip,
    Area::Maridia,
    Area::Tourian,
    Area::Ceres,
];

pub(crate) struct Capture {
    pub(crate) profile: PlayerProfile,
    pub(crate) progress: Progress,
    pub(crate) maps: EnumMap<Area, ExploredCells>,
    pub(crate) live_map: ExploredCells,
    pub(crate) location: SaveLocation,
}

impl Capture {
    pub(crate) fn from_record(record: &oracle_record::FrameRecord) -> Option<Self> {
        let read = |at: usize| {
            record
                .wram
                .get(at..at.checked_add(2)?)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u16::from_le_bytes)
        };
        let area = AREAS.get(usize::from(read(0x079f)?)).copied()?;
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
        let maps = recorded_maps(record)?;
        let explored = crate::source::MAP_TILES_EXPLORED.read(&record.wram).ok()?;
        let live_map = ExploredCells::new(explored.to_vec())?;
        Some(Self {
            profile,
            progress,
            maps,
            live_map,
            location: SaveLocation { area, station },
        })
    }
}

fn recorded_maps(record: &oracle_record::FrameRecord) -> Option<EnumMap<Area, ExploredCells>> {
    let mut maps = blank_maps();
    let explored = crate::source::EXPLORED_MAPS.read(&record.wram).ok()?;
    let regions: &[[u8; MAP_BYTES]; AREA_COUNT] =
        explored.as_chunks::<MAP_BYTES>().0.try_into().ok()?;
    for (region, bytes) in AREAS.into_iter().zip(regions) {
        maps[region].as_mut_slice().copy_from_slice(bytes);
    }
    Some(maps)
}

#[cfg(test)]
mod tests;
