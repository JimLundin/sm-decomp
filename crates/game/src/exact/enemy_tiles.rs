use core::ops::Range;

use super::encode::display::RoomDisplay;
use crate::exact::art::{TILE_WORDS, planar_words};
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

    pub(crate) fn prepare(&mut self, sheets: &EnemySheets) -> Option<()> {
        let Self::Waiting(tiles) = self else {
            return None;
        };
        let mut words = [0_u16; ENEMY_SHEET_BYTES / WORD_BYTES];
        for patch in tiles {
            let sheet = sheets.get(&patch.source)?;
            SheetPlacement::checked(sheet, patch.first_sheet_tile, 0, words.len())?
                .write(&mut words)?;
        }
        *self = Self::Staged {
            source: words.into_iter().flat_map(u16::to_le_bytes).collect(),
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
        let end = start.checked_add(ENEMY_UPLOAD_BYTES)?;
        batch.vram.push(upload(source, start, end)?);
        if end == ENEMY_SHEET_BYTES {
            *self = Self::FullyQueued;
        } else {
            *queued = end;
        }
        Some(())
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
    ) -> Option<Self> {
        if sheet.is_4bpp() {
            let start = base_word.checked_add(usize::from(first_tile).checked_mul(TILE_WORDS)?)?;
            let end = start.checked_add(sheet.as_slice().len().checked_mul(TILE_WORDS)?)?;
            Self {
                planar: planar_words(sheet),
                words: start..end,
            }
            .within(available_words)
        } else {
            None
        }
    }

    fn within(self, available: usize) -> Option<Self> {
        if self.words.end <= available {
            Some(self)
        } else {
            None
        }
    }

    fn write(self, destination: &mut [u16]) -> Option<()> {
        let words = destination.get_mut(self.words)?;
        if words.len() == self.planar.len() {
            words.copy_from_slice(&self.planar);
            Some(())
        } else {
            None
        }
    }
}

pub(crate) fn install_door_tiles(
    video: &mut Video,
    tiles: &[DoorEnemyTiles],
    sheets: &EnemySheets,
    display: RoomDisplay,
) -> Option<()> {
    install_tiles(video.memory.vram.as_mut_slice(), tiles, sheets, display)
}

fn install_tiles(
    vram: &mut [u16],
    tiles: &[DoorEnemyTiles],
    sheets: &EnemySheets,
    display: RoomDisplay,
) -> Option<()> {
    if tiles.is_empty() {
        None
    } else {
        let sprite_page = index(Room(RoomTarget::SpritePage));
        let uploads = tiles
            .iter()
            .map(|&tile| placement(tile, sheets, sprite_page, vram.len()))
            .collect::<Option<Vec<SheetPlacement>>>()?;
        match display {
            RoomDisplay::Encode => write_placements(vram, uploads).ok(),
            RoomDisplay::Discard => Some(()),
        }
    }
}

fn placement(
    tile: DoorEnemyTiles,
    sheets: &EnemySheets,
    sprite_page: usize,
    available_words: usize,
) -> Option<SheetPlacement> {
    SheetPlacement::checked(
        sheets.get(&tile.source)?,
        tile.first_sprite_tile,
        sprite_page,
        available_words,
    )
}

fn write_placements(vram: &mut [u16], uploads: Vec<SheetPlacement>) -> Result<(), ()> {
    for placement in uploads {
        placement.write(vram).ok_or(())?;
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
