use data::assets::art::Cell;
use data::dma::{BG1_COLUMN_BUFFER, BG1_ROW_BUFFER, BG2_BUFFER_OFFSET};

use super::BG1_TILEMAP;
use crate::commit::{VRAM_CHANNEL, write_words};
use crate::intent::{BlockLine, BlockLook, LayerExposure, LevelLayer};
use crate::state::render::BlockPoint;
use crate::state::video::{
    BusAddress, DmaChannel, LayerUploads, LevelUploads, TilemapPart, UploadRequests, Video,
    VramStep, VramWord,
};

const SCREEN_WORDS: u16 = 0x0400;
const BLOCK_ROW_WORDS: u16 = 0x0040;
const SCREEN_BLOCKS: u16 = 0x10;
const BLOCK_BYTES: u16 = 4;
const ROW_HALF_OFFSET: u16 = 0x0020;
const WORD_BYTES: u16 = 2;

#[derive(Clone, Copy, Debug)]
struct Tilemap {
    base: VramWord,
}

impl Tilemap {
    const fn of(layer: LevelLayer, gap: VramWord) -> Self {
        let base = match layer {
            LevelLayer::One => BG1_TILEMAP,
            LevelLayer::Two => VramWord(BG1_TILEMAP.0.wrapping_sub(gap.0)),
        };
        Self { base }
    }

    const fn screens(self, column: u16) -> (VramWord, VramWord) {
        let left = self.base;
        let right = VramWord(self.base.0.wrapping_add(SCREEN_WORDS));
        if column & SCREEN_BLOCKS == 0 {
            (left, right)
        } else {
            (right, left)
        }
    }

    const fn at(screen: VramWord, row: u16, column: u16) -> VramWord {
        let row = row % SCREEN_BLOCKS;
        let column = column % SCREEN_BLOCKS;
        VramWord(
            screen
                .0
                .wrapping_add(row.wrapping_mul(BLOCK_ROW_WORDS))
                .wrapping_add(column.wrapping_mul(2)),
        )
    }
}

pub fn expose(
    uploads: &mut LevelUploads,
    exposure: &LayerExposure,
    gap: VramWord,
    looks: impl IntoIterator<Item = BlockLook>,
) {
    let tilemap = Tilemap::of(exposure.layer, gap);
    let (layer, offset) = match exposure.layer {
        LevelLayer::One => (&mut uploads.bg1, 0),
        LevelLayer::Two => (&mut uploads.bg2, BG2_BUFFER_OFFSET),
    };
    let [column, row] = layer_uploads(layer, offset);
    let mut upload = match exposure.line {
        BlockLine::Column => column,
        BlockLine::Row => row,
    };
    upload.prepare(tilemap, exposure.background, looks);
}

impl BlockLine {
    const fn step(self) -> VramStep {
        match self {
            Self::Column => VramStep::Column,
            Self::Row => VramStep::Row,
        }
    }

    const fn second_half(self, to: VramWord) -> VramWord {
        match self {
            Self::Column => VramWord(to.0.wrapping_add(1)),
            Self::Row => VramWord(to.0 | ROW_HALF_OFFSET),
        }
    }
}

struct Upload<'a> {
    line: BlockLine,
    halves: [&'a mut [Cell]; 2],
    buffer: BusAddress,
    first: &'a mut TilemapPart,
    wrapped: &'a mut TilemapPart,
    requests: &'a mut UploadRequests,
}

const fn layer_uploads(layer: &mut LayerUploads, offset: u16) -> [Upload<'_>; 2] {
    let LayerUploads { column, row } = layer;
    [
        Upload {
            line: BlockLine::Column,
            halves: [&mut column.left, &mut column.right],
            buffer: BG1_COLUMN_BUFFER.advanced(offset),
            first: &mut column.first,
            wrapped: &mut column.wrapped,
            requests: &mut column.requests,
        },
        Upload {
            line: BlockLine::Row,
            halves: [&mut row.top, &mut row.bottom],
            buffer: BG1_ROW_BUFFER.advanced(offset),
            first: &mut row.first,
            wrapped: &mut row.wrapped,
            requests: &mut row.requests,
        },
    ]
}

impl Upload<'_> {
    fn prepare(
        &mut self,
        tilemap: Tilemap,
        at: BlockPoint,
        looks: impl IntoIterator<Item = BlockLook>,
    ) {
        let (screen, other) = tilemap.screens(at.x);
        let (bytes, wrapped) = match self.line {
            BlockLine::Column => {
                let bytes = (at.y % SCREEN_BLOCKS).wrapping_mul(BLOCK_BYTES);
                (
                    self.line
                        .blocks()
                        .wrapping_mul(BLOCK_BYTES)
                        .wrapping_sub(bytes),
                    TilemapPart {
                        to: Tilemap::at(screen, 0, at.x),
                        bytes,
                    },
                )
            }
            BlockLine::Row => {
                let column = at.x % SCREEN_BLOCKS;
                (
                    SCREEN_BLOCKS.wrapping_sub(column).wrapping_mul(BLOCK_BYTES),
                    TilemapPart {
                        to: Tilemap::at(other, at.y, 0),
                        bytes: column.wrapping_add(1).wrapping_mul(BLOCK_BYTES),
                    },
                )
            }
        };
        *self.first = TilemapPart {
            to: Tilemap::at(screen, at.y, at.x),
            bytes,
        };
        *self.wrapped = wrapped;
        let [first, second] = &mut self.halves;
        let cells = first
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(second.as_chunks_mut::<2>().0);
        for (look, (first, second)) in looks.into_iter().zip(cells) {
            let [tl, tr, bl, br] = look.cells();
            [*first, *second] = match self.line {
                BlockLine::Column => [[tl, bl], [tr, br]],
                BlockLine::Row => [[tl, tr], [bl, br]],
            };
        }
        *self.requests = self.requests.requested();
    }

    fn commit(self, vram: &mut VramDma<'_>) {
        if !self.requests.pending() {
            return;
        }
        *self.requests = self.requests.served();
        vram.channel.select_vram();
        self.part(vram, 0, *self.first);
        vram.channel.source = self.buffer.advanced(self.first.bytes).offset;
        if self.wrapped.bytes != 0 {
            self.part(vram, self.first.bytes, *self.wrapped);
        }
    }

    fn half_bytes(&self) -> u16 {
        let [half, _] = &self.halves;
        let Ok(words) = u16::try_from(half.len()) else {
            return 0;
        };
        words.wrapping_mul(WORD_BYTES)
    }

    fn part(&self, vram: &mut VramDma<'_>, skip: u16, part: TilemapPart) {
        let words = |bytes: u16| usize::from(bytes / WORD_BYTES);
        let halves = [
            (part.to, self.buffer),
            (
                self.line.second_half(part.to),
                self.buffer.advanced(self.half_bytes()),
            ),
        ];
        for (half, (to, from)) in self.halves.iter().zip(halves) {
            let entries = half
                .iter()
                .skip(words(skip))
                .take(words(part.bytes))
                .copied()
                .map(crate::exact::art::cell_word);
            write_words(vram.words, to, self.line.step().words(), entries);
            vram.channel
                .transferred(from.advanced(skip), usize::from(part.bytes));
        }
    }
}

struct VramDma<'a> {
    words: &'a mut [u16],
    channel: &'a mut DmaChannel,
}

pub fn commit_exposures(video: &mut Video) {
    let mut vram = VramDma {
        words: &mut video.memory.vram,
        channel: &mut video.dma[VRAM_CHANNEL],
    };
    let LevelUploads { bg1, bg2 } = &mut video.batch.level;
    let [bg1_column, bg1_row] = layer_uploads(bg1, 0);
    let [bg2_column, bg2_row] = layer_uploads(bg2, BG2_BUFFER_OFFSET);
    for upload in [bg1_column, bg2_column, bg1_row, bg2_row] {
        upload.commit(&mut vram);
    }
}

#[cfg(test)]
mod tests;
