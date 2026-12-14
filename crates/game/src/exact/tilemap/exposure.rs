use data::assets::art::Cell;
use data::dma::{BG1_COLUMN_BUFFER, BG1_ROW_BUFFER, BG2_BUFFER_OFFSET};

use super::BG1_TILEMAP;
use crate::commit::{VRAM_CHANNEL, write_words};
use crate::intent::{BlockLine, BlockLook, LayerExposure, LevelLayer};
use crate::state::render::BlockPoint;
use crate::state::video::{
    BBusRegister, BusAddress, ColumnUpload, DmaChannel, DmaControl, LevelUploads, RowUpload,
    TilemapPart, Video, VramStep, VramWord,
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
    let layer = match exposure.layer {
        LevelLayer::One => &mut uploads.bg1,
        LevelLayer::Two => &mut uploads.bg2,
    };
    match exposure.line {
        BlockLine::Column => column(&mut layer.column, tilemap, exposure.background, looks),
        BlockLine::Row => row(&mut layer.row, tilemap, exposure.background, looks),
    }
}

fn column(
    upload: &mut ColumnUpload,
    tilemap: Tilemap,
    at: BlockPoint,
    looks: impl IntoIterator<Item = BlockLook>,
) {
    let wrapped = (at.y % SCREEN_BLOCKS).wrapping_mul(BLOCK_BYTES);
    let (screen, _) = tilemap.screens(at.x);
    upload.first = TilemapPart {
        to: Tilemap::at(screen, at.y, at.x),
        bytes: BlockLine::Column
            .blocks()
            .wrapping_mul(BLOCK_BYTES)
            .wrapping_sub(wrapped),
    };
    upload.wrapped = TilemapPart {
        to: Tilemap::at(screen, 0, at.x),
        bytes: wrapped,
    };
    let halves = upload
        .left
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(upload.right.as_chunks_mut::<2>().0.iter_mut());
    for (look, (left, right)) in looks.into_iter().zip(halves) {
        *left = [look.top_left, look.bottom_left];
        *right = [look.top_right, look.bottom_right];
    }
    upload.requests = upload.requests.requested();
}

fn row(
    upload: &mut RowUpload,
    tilemap: Tilemap,
    at: BlockPoint,
    looks: impl IntoIterator<Item = BlockLook>,
) {
    let column = at.x % SCREEN_BLOCKS;
    let (screen, other) = tilemap.screens(at.x);
    upload.first = TilemapPart {
        to: Tilemap::at(screen, at.y, at.x),
        bytes: SCREEN_BLOCKS.wrapping_sub(column).wrapping_mul(BLOCK_BYTES),
    };
    upload.wrapped = TilemapPart {
        to: Tilemap::at(other, at.y, 0),
        bytes: column.wrapping_add(1).wrapping_mul(BLOCK_BYTES),
    };
    let halves = upload
        .top
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(upload.bottom.as_chunks_mut::<2>().0.iter_mut());
    for (look, (top, bottom)) in looks.into_iter().zip(halves) {
        *top = [look.top_left, look.top_right];
        *bottom = [look.bottom_left, look.bottom_right];
    }
    upload.requests = upload.requests.requested();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Column,
    Row,
}

impl Shape {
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

    const fn buffer(self) -> BusAddress {
        match self {
            Self::Column => BG1_COLUMN_BUFFER,
            Self::Row => BG1_ROW_BUFFER,
        }
    }
}

struct Upload<'a> {
    shape: Shape,
    halves: [&'a [Cell]; 2],
    buffer: BusAddress,
    first: TilemapPart,
    wrapped: TilemapPart,
}

impl<'a> Upload<'a> {
    const fn column(upload: &'a ColumnUpload, layer_offset: u16) -> Self {
        Self {
            shape: Shape::Column,
            halves: [&upload.left, &upload.right],
            buffer: Shape::Column.buffer().advanced(layer_offset),
            first: upload.first,
            wrapped: upload.wrapped,
        }
    }

    const fn row(upload: &'a RowUpload, layer_offset: u16) -> Self {
        Self {
            shape: Shape::Row,
            halves: [&upload.top, &upload.bottom],
            buffer: Shape::Row.buffer().advanced(layer_offset),
            first: upload.first,
            wrapped: upload.wrapped,
        }
    }

    fn execute(&self, vram: &mut VramDma<'_>) {
        vram.channel.control = DmaControl::TO_TWO_REGISTERS;
        vram.channel.destination = BBusRegister::VramData;
        self.part(vram, 0, self.first);
        vram.channel.source = self.buffer.advanced(self.first.bytes).offset;
        if self.wrapped.bytes != 0 {
            self.part(vram, self.first.bytes, self.wrapped);
        }
    }

    fn half_bytes(&self) -> u16 {
        let [half, _] = self.halves;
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
                self.shape.second_half(part.to),
                self.buffer.advanced(self.half_bytes()),
            ),
        ];
        for (half, (to, from)) in self.halves.into_iter().zip(halves) {
            let entries = half
                .iter()
                .skip(words(skip))
                .take(words(part.bytes))
                .copied()
                .map(crate::exact::art::cell_word);
            write_words(vram.words, to, self.shape.step().words(), entries);
            vram.channel
                .transferred(from.advanced(skip), usize::from(part.bytes));
        }
    }
}

struct VramDma<'a> {
    words: &'a mut [u16],
    channel: &'a mut DmaChannel,
}

impl VramDma<'_> {
    fn commit_column(&mut self, column: &mut ColumnUpload, offset: u16) {
        if column.requests.pending() {
            column.requests = column.requests.served();
            Upload::column(column, offset).execute(self);
        }
    }

    fn commit_row(&mut self, row: &mut RowUpload, offset: u16) {
        if row.requests.pending() {
            row.requests = row.requests.served();
            Upload::row(row, offset).execute(self);
        }
    }
}

pub fn commit_exposures(video: &mut Video) {
    let Some(channel) = video.dma.get_mut(VRAM_CHANNEL) else {
        return;
    };
    let mut vram = VramDma {
        words: &mut video.memory.vram,
        channel,
    };
    let level = &mut video.batch.level;
    let layers = [0, BG2_BUFFER_OFFSET];
    for (uploads, offset) in [&mut level.bg1, &mut level.bg2].into_iter().zip(layers) {
        vram.commit_column(&mut uploads.column, offset);
    }
    for (uploads, offset) in [&mut level.bg1, &mut level.bg2].into_iter().zip(layers) {
        vram.commit_row(&mut uploads.row, offset);
    }
}

#[cfg(test)]
mod tests;
