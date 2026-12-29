use data::assets::art::{BlockLook, Cell};
use render::level_lines::{LineAxis, PlacedLine};

use crate::commit::write_words;
use crate::exact::vram_map::{RoomTarget, VideoLayout::Room, place};
use crate::state::video::{
    ColumnUpload, LayerUploads, LevelUploads, RowUpload, TilemapPart, Video, VramStep, VramWord,
};

const SCREEN_WORDS: u16 = 0x0400;
const BLOCK_ROW_WORDS: u16 = 0x0040;
const SCREEN_BLOCKS: u16 = 0x10;
const BLOCK_BYTES: u16 = 4;
const ROW_HALF_OFFSET: u16 = 0x0020;
const WORD_BYTES: u16 = 2;

#[derive(Clone, Copy, Debug)]
pub enum ExposureTarget {
    Front,
    Back { gap: VramWord },
}

#[derive(Clone, Copy, Debug)]
struct Tilemap {
    base: VramWord,
}

struct Screens {
    current: VramWord,
    adjacent: VramWord,
}

impl Tilemap {
    const fn screens(self, column: u16) -> Screens {
        let left = self.base;
        let right = self.base.wrapping_offset(SCREEN_WORDS);
        if column & SCREEN_BLOCKS == 0 {
            Screens {
                current: left,
                adjacent: right,
            }
        } else {
            Screens {
                current: right,
                adjacent: left,
            }
        }
    }

    const fn at(screen: VramWord, row: u16, column: u16) -> VramWord {
        let local_row = row % SCREEN_BLOCKS;
        let local_column = column % SCREEN_BLOCKS;
        screen
            .wrapping_offset(local_row.strict_mul(BLOCK_ROW_WORDS))
            .wrapping_offset(local_column.strict_mul(2))
    }
}

pub fn expose(
    uploads: &mut LevelUploads,
    target: ExposureTarget,
    placed: PlacedLine,
    looks: impl IntoIterator<Item = BlockLook>,
) {
    let front = place(Room(RoomTarget::Bg1Map));
    let layer = match target {
        ExposureTarget::Front => &mut uploads.bg1,
        ExposureTarget::Back { .. } => &mut uploads.bg2,
    };
    let base = match target {
        ExposureTarget::Front => front,
        ExposureTarget::Back { gap: VramWord(gap) } => {
            let VramWord(front_word) = front;
            VramWord(types::bounded::subtract_words(front_word, gap))
        }
    };
    let blocks: Vec<BlockLook> = looks.into_iter().collect();
    let parts = UploadParts::at(Tilemap { base }, placed.first_block, placed.axis);
    match placed.axis {
        LineAxis::Column => layer.stage_column(&prepared_column(&layer.column, parts, &blocks)),
        LineAxis::Row => layer.stage_row(&prepared_row(&layer.row, parts, &blocks)),
    }
}

fn prepared_column(old: &ColumnUpload, parts: UploadParts, looks: &[BlockLook]) -> ColumnUpload {
    let left: Vec<[Cell; 2]> = looks
        .iter()
        .map(|look| [look.top_left, look.bottom_left])
        .collect();
    let right: Vec<[Cell; 2]> = looks
        .iter()
        .map(|look| [look.top_right, look.bottom_right])
        .collect();
    ColumnUpload {
        left: with_pairs(old.left, &left),
        right: with_pairs(old.right, &right),
        first: parts.first,
        wrapped: parts.wrapped,
        requests: old.requests.requested(),
    }
}

fn prepared_row(old: &RowUpload, parts: UploadParts, looks: &[BlockLook]) -> RowUpload {
    let top: Vec<[Cell; 2]> = looks
        .iter()
        .map(|look| [look.top_left, look.top_right])
        .collect();
    let bottom: Vec<[Cell; 2]> = looks
        .iter()
        .map(|look| [look.bottom_left, look.bottom_right])
        .collect();
    RowUpload {
        top: with_pairs(old.top, &top),
        bottom: with_pairs(old.bottom, &bottom),
        first: parts.first,
        wrapped: parts.wrapped,
        requests: old.requests.requested(),
    }
}

fn with_pairs<const N: usize>(half: [Cell; N], pairs: &[[Cell; 2]]) -> [Cell; N] {
    let mut next = half;
    let written: Vec<Cell> = pairs.iter().take(N / 2).flatten().copied().collect();
    next.get_mut(..written.len())
        .unwrap_or_default()
        .copy_from_slice(&written);
    next
}

#[derive(Clone, Copy)]
struct UploadParts {
    first: TilemapPart,
    wrapped: TilemapPart,
}

impl UploadParts {
    const fn at(tilemap: Tilemap, at: types::Cell, axis: LineAxis) -> Self {
        let Screens {
            current: screen,
            adjacent,
        } = tilemap.screens(at.x);
        match axis {
            LineAxis::Column => {
                let bytes = (at.y % SCREEN_BLOCKS).strict_mul(BLOCK_BYTES);
                Self {
                    first: TilemapPart {
                        to: Tilemap::at(screen, at.y, at.x),
                        bytes: axis.blocks().strict_mul(BLOCK_BYTES).strict_sub(bytes),
                    },
                    wrapped: TilemapPart {
                        to: Tilemap::at(screen, 0, at.x),
                        bytes,
                    },
                }
            }
            LineAxis::Row => {
                let column = at.x % SCREEN_BLOCKS;
                Self {
                    first: TilemapPart {
                        to: Tilemap::at(screen, at.y, at.x),
                        bytes: SCREEN_BLOCKS.strict_sub(column).strict_mul(BLOCK_BYTES),
                    },
                    wrapped: TilemapPart {
                        to: Tilemap::at(adjacent, at.y, 0),
                        bytes: column.strict_add(1).strict_mul(BLOCK_BYTES),
                    },
                }
            }
        }
    }
}

fn serve(line: LineAxis, [first, second]: [&[Cell]; 2], parts: UploadParts, vram: &mut [u16]) {
    TransferRoute::for_part(line, parts.first, 0).write_halves(vram, first, second);
    if parts.wrapped.bytes != 0 {
        TransferRoute::for_part(line, parts.wrapped, parts.first.bytes)
            .write_halves(vram, first, second);
    }
}

fn served_column(upload: &ColumnUpload, vram: &mut [u16]) -> ColumnUpload {
    let requests = if upload.requests.is_pending() {
        serve(
            LineAxis::Column,
            [&upload.left, &upload.right],
            UploadParts {
                first: upload.first,
                wrapped: upload.wrapped,
            },
            vram,
        );
        upload.requests.served()
    } else {
        upload.requests
    };
    ColumnUpload {
        left: upload.left,
        right: upload.right,
        first: upload.first,
        wrapped: upload.wrapped,
        requests,
    }
}

fn served_row(upload: &RowUpload, vram: &mut [u16]) -> RowUpload {
    let requests = if upload.requests.is_pending() {
        serve(
            LineAxis::Row,
            [&upload.top, &upload.bottom],
            UploadParts {
                first: upload.first,
                wrapped: upload.wrapped,
            },
            vram,
        );
        upload.requests.served()
    } else {
        upload.requests
    };
    RowUpload {
        top: upload.top,
        bottom: upload.bottom,
        first: upload.first,
        wrapped: upload.wrapped,
        requests,
    }
}

struct TransferRoute {
    step: VramStep,
    first: VramWord,
    second: VramWord,
    skip_words: usize,
    words: usize,
}

impl TransferRoute {
    fn for_part(axis: LineAxis, part: TilemapPart, skip: u16) -> Self {
        let TilemapPart { to, bytes } = part;
        let step = match axis {
            LineAxis::Column => VramStep::Column,
            LineAxis::Row => VramStep::Row,
        };
        let second = match axis {
            LineAxis::Column => to.wrapping_offset(1),
            LineAxis::Row => {
                let VramWord(first) = to;
                VramWord(first | ROW_HALF_OFFSET)
            }
        };
        Self {
            step,
            first: to,
            second,
            skip_words: usize::from(skip / WORD_BYTES),
            words: usize::from(bytes / WORD_BYTES),
        }
    }

    fn write_halves(&self, vram: &mut [u16], first: &[Cell], second: &[Cell]) {
        self.write(vram, first, self.first);
        self.write(vram, second, self.second);
    }

    fn write(&self, vram: &mut [u16], half: &[Cell], to: VramWord) {
        let entries = half
            .iter()
            .skip(self.skip_words)
            .take(self.words)
            .copied()
            .map(crate::exact::art::cell_word)
            .collect::<Vec<u16>>();
        write_words(vram, to, self.step.words(), &entries);
    }
}

pub fn commit_exposures(video: &mut Video) {
    let LevelUploads { bg1, bg2 } = video.batch.level;
    let vram = video.memory.vram.as_mut_slice();
    let bg1_column = served_column(&bg1.column, vram);
    let bg2_column = served_column(&bg2.column, vram);
    let bg1_row = served_row(&bg1.row, vram);
    let bg2_row = served_row(&bg2.row, vram);
    video.batch.stage_level(&LevelUploads {
        bg1: LayerUploads {
            column: bg1_column,
            row: bg1_row,
        },
        bg2: LayerUploads {
            column: bg2_column,
            row: bg2_row,
        },
    });
}

#[cfg(test)]
mod tests;
