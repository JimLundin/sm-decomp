use crate::exact::vram_map::{RoomTarget, VideoLayout::Room, index};
use crate::state::video::{NmiBatch, Video, VramSource, VramStep, VramTransfer, VramWord};
use data::assets::actors::{DoorEnemyTiles, EnemyTilePatch};
use data::dma::ENEMY_TILE_BUFFER;
use serde::{Deserialize, Serialize};

pub(crate) const ENEMY_SHEET_BYTES: usize = 0x2800;
pub(crate) const ENEMY_UPLOAD_BYTES: usize = 0x0800;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnemyStaging {
    Cleared,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum EnemyUploads {
    Waiting(Vec<EnemyTilePatch>),
    Staged { source: Box<[u8]>, queued: usize },
    FullyQueued,
}

impl EnemyUploads {
    pub(crate) fn offer(staging: Option<EnemyStaging>, tiles: Vec<EnemyTilePatch>) -> Option<Self> {
        if staging == Some(EnemyStaging::Cleared) && !tiles.is_empty() {
            Some(Self::Waiting(tiles))
        } else {
            None
        }
    }

    pub(crate) fn prepare(&mut self) -> Option<()> {
        let Self::Waiting(tiles) = self else {
            return None;
        };
        let mut source = vec![0; ENEMY_SHEET_BYTES];
        for patch in tiles {
            let end = patch.offset.checked_add(patch.bytes.len())?;
            source
                .get_mut(patch.offset..end)?
                .copy_from_slice(&patch.bytes);
        }
        *self = Self::Staged {
            source: source.into_boxed_slice(),
            queued: 0,
        };
        Some(())
    }

    pub(crate) fn staged(&self) -> Option<&[u8]> {
        match self {
            Self::Staged { source, .. } => Some(source),
            Self::Waiting(_) | Self::FullyQueued => None,
        }
    }

    pub(crate) fn queue(&mut self, batch: &mut NmiBatch) -> Option<()> {
        let Self::Staged { source, queued } = self else {
            return None;
        };
        let start = *queued;
        if source.len() != ENEMY_SHEET_BYTES || !start.is_multiple_of(ENEMY_UPLOAD_BYTES) {
            return None;
        }
        let end = start.checked_add(ENEMY_UPLOAD_BYTES)?;
        let to = u16::try_from(index(Room(RoomTarget::EnemySheet)).checked_add(start / 2)?).ok()?;
        let from = ENEMY_TILE_BUFFER.advanced(u16::try_from(start).ok()?);
        let words = source.get(start..end)?.as_chunks::<2>().0;
        batch.vram.push(VramTransfer {
            to: VramWord(to),
            step: VramStep::Row,
            source: VramSource::Words {
                from,
                words: words.iter().copied().map(u16::from_le_bytes).collect(),
            },
        });
        *queued = end;
        if end == ENEMY_SHEET_BYTES {
            *self = Self::FullyQueued;
        }
        Some(())
    }

    pub(crate) fn uploaded<'a>(&self, vram: &'a [u16]) -> Option<&'a [u16]> {
        let queued = match self {
            Self::Waiting(_) => 0,
            Self::Staged { queued, .. } => *queued,
            Self::FullyQueued => ENEMY_SHEET_BYTES,
        };
        let start = index(Room(RoomTarget::EnemySheet));
        let end = start.checked_add(queued / 2)?;
        vram.get(start..end)
    }
}

pub(crate) fn install_door_tiles(
    video: &mut Video,
    tiles: &[DoorEnemyTiles],
    display: super::encode::display::RoomDisplay,
) -> Option<()> {
    install_tiles(&mut video.memory.vram, tiles, display)
}

fn install_tiles(
    vram: &mut [u16],
    tiles: &[DoorEnemyTiles],
    display: super::encode::display::RoomDisplay,
) -> Option<()> {
    if tiles.is_empty()
        || !tiles.iter().all(|tile| {
            vram.get(tile.to..)
                .and_then(|tail| tail.get(..tile.words.len()))
                .is_some()
        })
    {
        return None;
    }
    display
        .receive((), || write_door_tiles(vram, tiles).ok_or(()))
        .ok()
}

fn write_door_tiles(vram: &mut [u16], tiles: &[DoorEnemyTiles]) -> Option<()> {
    for tile in tiles {
        vram.get_mut(tile.to..)?
            .get_mut(..tile.words.len())?
            .copy_from_slice(&tile.words);
    }
    Some(())
}

#[cfg(test)]
mod tests;
