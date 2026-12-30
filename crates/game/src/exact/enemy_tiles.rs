use core::ops::Range;

use super::encode::display::RoomDisplay;
use crate::exact::art::{TILE_WORDS, VideoFault, planar_words};
use crate::exact::vram_map::{RoomTarget, VideoLayout::Room, index};
use crate::state::video::{NmiBatch, Video, VramStep, VramTransfer, VramWord};
use data::assets::actors::{DoorEnemyTiles, EnemySheets, EnemyTilePatch};
use data::assets::art::{TileRef, TileSheet};
use serde::{Deserialize, Serialize};

pub(crate) const ENEMY_SHEET_BYTES: usize = 0x2800;
pub(crate) const ENEMY_UPLOAD_BYTES: usize = 0x0800;
const WORD_BYTES: usize = size_of::<u16>();

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnemyStaging {
    Cleared,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum EnemyUploads {
    Waiting(Vec<EnemyTilePatch>),
    Staged { source: Vec<u8>, queued: usize },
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

    pub(crate) fn prepare(&mut self, sheets: &EnemySheets) -> Result<(), VideoFault> {
        let Self::Waiting(tiles) = self else {
            return Err(VideoFault::OutOfOrder);
        };
        let mut words = [0_u16; ENEMY_SHEET_BYTES / WORD_BYTES];
        for patch in tiles {
            let sheet = sheets.get(&patch.source).ok_or(VideoFault::ArtMissing)?;
            SheetPlacement::checked(sheet, patch.first_sheet_tile, 0, words.len())?
                .write(&mut words)?;
        }
        *self = Self::Staged {
            source: words.into_iter().flat_map(u16::to_le_bytes).collect(),
            queued: 0,
        };
        Ok(())
    }

    pub(crate) fn staged(&self) -> Option<&[u8]> {
        match self {
            Self::Staged { source, .. } => Some(source),
            Self::Waiting(_) | Self::FullyQueued => None,
        }
    }

    pub(crate) fn queue(&mut self, batch: &mut NmiBatch) -> Result<(), VideoFault> {
        let Self::Staged { source, queued } = self else {
            return Err(VideoFault::OutOfOrder);
        };
        let start = *queued;
        let end = start
            .checked_add(ENEMY_UPLOAD_BYTES)
            .ok_or(VideoFault::OutsideVram)?;
        batch
            .vram
            .push(upload(source, start, end).ok_or(VideoFault::OutsideVram)?);
        *self = if end == ENEMY_SHEET_BYTES {
            Self::FullyQueued
        } else {
            Self::Staged {
                source: std::mem::take(source),
                queued: end,
            }
        };
        Ok(())
    }

    pub(crate) fn uploaded(&self) -> Option<Range<usize>> {
        let queued = match self {
            Self::Waiting(_) => 0,
            &Self::Staged { queued, .. } => queued,
            Self::FullyQueued => ENEMY_SHEET_BYTES,
        };
        let start = index(Room(RoomTarget::EnemySheet));
        Some(start..start.checked_add(queued / WORD_BYTES)?)
    }
}

struct SheetPlacement {
    planar: Vec<u16>,
    words: Range<usize>,
}

impl SheetPlacement {
    fn checked(
        sheet: &TileSheet,
        TileRef(first_tile): TileRef,
        base_word: usize,
        available_words: usize,
    ) -> Result<Self, VideoFault> {
        if sheet.is_4bpp() {
            let words =
                placed_words(sheet, first_tile, base_word).ok_or(VideoFault::OutsideVram)?;
            Self {
                planar: planar_words(sheet),
                words,
            }
            .within(available_words)
        } else {
            Err(VideoFault::ArtRejected)
        }
    }

    fn within(self, available: usize) -> Result<Self, VideoFault> {
        if self.words.end <= available {
            Ok(self)
        } else {
            Err(VideoFault::OutsideVram)
        }
    }

    fn write(self, destination: &mut [u16]) -> Result<(), VideoFault> {
        let words = destination
            .get_mut(self.words)
            .ok_or(VideoFault::OutsideVram)?;
        if words.len() == self.planar.len() {
            words.copy_from_slice(&self.planar);
            Ok(())
        } else {
            Err(VideoFault::OutsideVram)
        }
    }
}

fn placed_words(sheet: &TileSheet, first_tile: u16, base_word: usize) -> Option<Range<usize>> {
    let start = base_word.checked_add(usize::from(first_tile).checked_mul(TILE_WORDS)?)?;
    let end = start.checked_add(sheet.as_slice().len().checked_mul(TILE_WORDS)?)?;
    Some(start..end)
}

pub(crate) fn install_door_tiles(
    video: &mut Video,
    tiles: &[DoorEnemyTiles],
    sheets: &EnemySheets,
    display: RoomDisplay,
) -> Result<(), VideoFault> {
    install_tiles(video.memory.vram.as_mut_slice(), tiles, sheets, display)
}

fn install_tiles(
    vram: &mut [u16],
    tiles: &[DoorEnemyTiles],
    sheets: &EnemySheets,
    display: RoomDisplay,
) -> Result<(), VideoFault> {
    if tiles.is_empty() {
        Err(VideoFault::ArtMissing)
    } else {
        let sprite_page = index(Room(RoomTarget::SpritePage));
        let uploads = tiles
            .iter()
            .map(|&tile| placement(tile, sheets, sprite_page, vram.len()))
            .collect::<Result<Vec<SheetPlacement>, VideoFault>>()?;
        match display {
            RoomDisplay::Encode => write_placements(vram, uploads),
            RoomDisplay::Discard => Ok(()),
        }
    }
}

fn placement(
    tile: DoorEnemyTiles,
    sheets: &EnemySheets,
    sprite_page: usize,
    available_words: usize,
) -> Result<SheetPlacement, VideoFault> {
    SheetPlacement::checked(
        sheets.get(&tile.source).ok_or(VideoFault::ArtMissing)?,
        tile.first_sprite_tile,
        sprite_page,
        available_words,
    )
}

fn write_placements(vram: &mut [u16], uploads: Vec<SheetPlacement>) -> Result<(), VideoFault> {
    for placement in uploads {
        placement.write(vram)?;
    }
    Ok(())
}

fn upload(source: &[u8], start: usize, end: usize) -> Option<VramTransfer> {
    if source.len() != ENEMY_SHEET_BYTES || !start.is_multiple_of(ENEMY_UPLOAD_BYTES) {
        None
    } else {
        let to =
            u16::try_from(index(Room(RoomTarget::EnemySheet)).checked_add(start / WORD_BYTES)?)
                .ok()?;
        let (words, []) = source.get(start..end)?.as_chunks::<WORD_BYTES>() else {
            return None;
        };
        Some(VramTransfer {
            to: VramWord(to),
            step: VramStep::Row,
            words: words.iter().copied().map(u16::from_le_bytes).collect(),
        })
    }
}

#[cfg(test)]
mod tests;
