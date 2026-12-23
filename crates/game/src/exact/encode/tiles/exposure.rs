use data::assets::art::{BlockLook, Cell};
use render::level_lines::{LineAxis, PlacedLine};
use types::Cell as BlockCell;

use crate::commit::write_words;
use crate::exact::vram_map::{RoomTarget, VideoLayout::Room, place};
use crate::state::video::{
    LayerUploads, LevelUploads, TilemapPart, UploadRequests, Video, VramStep, VramWord,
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
        let right = VramWord(self.base.0.wrapping_add(SCREEN_WORDS));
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
        VramWord(
            screen
                .0
                .wrapping_add(local_row.wrapping_mul(BLOCK_ROW_WORDS))
                .wrapping_add(local_column.wrapping_mul(2)),
        )
    }
}

pub fn expose(
    uploads: &mut LevelUploads,
    target: ExposureTarget,
    placed: PlacedLine,
    looks: impl IntoIterator<Item = BlockLook>,
) {
    let front = place(Room(RoomTarget::Bg1Map));
    let (layer, base) = match target {
        ExposureTarget::Front => (&mut uploads.bg1, front),
        ExposureTarget::Back { gap } => (&mut uploads.bg2, VramWord(front.0.wrapping_sub(gap.0))),
    };
    let [column, row] = layer_uploads(layer);
    let mut upload = match placed.axis {
        LineAxis::Column => column,
        LineAxis::Row => row,
    };
    upload.prepare(Tilemap { base }, placed.first_block, looks);
}

struct Upload<'a> {
    line: LineAxis,
    halves: [&'a mut [Cell]; 2],
    first: &'a mut TilemapPart,
    wrapped: &'a mut TilemapPart,
    requests: &'a mut UploadRequests,
}

const fn layer_uploads(layer: &mut LayerUploads) -> [Upload<'_>; 2] {
    let LayerUploads { column, row } = layer;
    [
        Upload {
            line: LineAxis::Column,
            halves: [&mut column.left, &mut column.right],
            first: &mut column.first,
            wrapped: &mut column.wrapped,
            requests: &mut column.requests,
        },
        Upload {
            line: LineAxis::Row,
            halves: [&mut row.top, &mut row.bottom],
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
        at: BlockCell,
        looks: impl IntoIterator<Item = BlockLook>,
    ) {
        let Screens {
            current: screen,
            adjacent,
        } = tilemap.screens(at.x);
        let (bytes, wrapped) = match self.line {
            LineAxis::Column => {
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
            LineAxis::Row => {
                let column = at.x % SCREEN_BLOCKS;
                (
                    SCREEN_BLOCKS.wrapping_sub(column).wrapping_mul(BLOCK_BYTES),
                    TilemapPart {
                        to: Tilemap::at(adjacent, at.y, 0),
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
        let (first_cells, _) = first.as_chunks_mut::<2>();
        let (second_cells, _) = second.as_chunks_mut::<2>();
        let cells = first_cells.iter_mut().zip(second_cells);
        for (look, (left_cell, right_cell)) in looks.into_iter().zip(cells) {
            let [tl, tr, bl, br] = look.cells();
            [*left_cell, *right_cell] = match self.line {
                LineAxis::Column => [[tl, bl], [tr, br]],
                LineAxis::Row => [[tl, tr], [bl, br]],
            };
        }
        *self.requests = self.requests.requested();
    }

    fn commit(self, vram: &mut [u16]) {
        if !self.requests.pending() {
            return;
        }
        *self.requests = self.requests.served();
        self.part(vram, 0, *self.first);
        if self.wrapped.bytes != 0 {
            self.part(vram, self.first.bytes, *self.wrapped);
        }
    }

    fn part(&self, vram: &mut [u16], skip: u16, part: TilemapPart) {
        let words = |bytes: u16| usize::from(bytes / WORD_BYTES);
        let (step, second_half) = match self.line {
            LineAxis::Column => (VramStep::Column, VramWord(part.to.0.wrapping_add(1))),
            LineAxis::Row => (VramStep::Row, VramWord(part.to.0 | ROW_HALF_OFFSET)),
        };
        for (half, to) in self.halves.iter().zip([part.to, second_half]) {
            let entries = half
                .iter()
                .skip(words(skip))
                .take(words(part.bytes))
                .copied()
                .map(crate::exact::art::cell_word);
            write_words(vram, to, step.words(), entries);
        }
    }
}

pub fn commit_exposures(video: &mut Video) {
    let LevelUploads { bg1, bg2 } = &mut video.batch.level;
    let [bg1_column, bg1_row] = layer_uploads(bg1);
    let [bg2_column, bg2_row] = layer_uploads(bg2);
    for upload in [bg1_column, bg2_column, bg1_row, bg2_row] {
        upload.commit(video.memory.vram.as_mut_slice());
    }
}

#[cfg(test)]
mod tests;
