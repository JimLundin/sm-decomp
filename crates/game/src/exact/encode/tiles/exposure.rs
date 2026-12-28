use data::assets::art::{BlockLook, Cell};
use render::level_lines::{LineAxis, PlacedLine};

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
    let (layer, base) = match target {
        ExposureTarget::Front => (&mut uploads.bg1, front),
        ExposureTarget::Back { gap } => (
            &mut uploads.bg2,
            VramWord(types::bounded::subtract_words(front.0, gap.0)),
        ),
    };
    line_upload(layer, placed.axis).prepare(Tilemap { base }, placed.first_block, looks);
}

struct Upload<'a> {
    line: LineAxis,
    halves: [&'a mut [Cell]; 2],
    first: &'a mut TilemapPart,
    wrapped: &'a mut TilemapPart,
    requests: &'a mut UploadRequests,
}

const fn line_upload(layer: &mut LayerUploads, line: LineAxis) -> Upload<'_> {
    let LayerUploads { column, row } = layer;
    match line {
        LineAxis::Column => Upload {
            line,
            halves: [&mut column.left, &mut column.right],
            first: &mut column.first,
            wrapped: &mut column.wrapped,
            requests: &mut column.requests,
        },
        LineAxis::Row => Upload {
            line,
            halves: [&mut row.top, &mut row.bottom],
            first: &mut row.first,
            wrapped: &mut row.wrapped,
            requests: &mut row.requests,
        },
    }
}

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

impl Upload<'_> {
    fn prepare(
        &mut self,
        tilemap: Tilemap,
        at: types::Cell,
        looks: impl IntoIterator<Item = BlockLook>,
    ) {
        let UploadParts {
            first: first_part,
            wrapped,
        } = UploadParts::at(tilemap, at, self.line);
        *self.first = first_part;
        *self.wrapped = wrapped;
        let [first, second] = &mut self.halves;
        let (first_cells, _) = first.as_chunks_mut::<2>();
        let (second_cells, _) = second.as_chunks_mut::<2>();
        let cells = first_cells.iter_mut().zip(second_cells);
        for (look, (left_cell, right_cell)) in looks.into_iter().zip(cells) {
            [*left_cell, *right_cell] = match self.line {
                LineAxis::Column => [
                    [look.top_left, look.bottom_left],
                    [look.top_right, look.bottom_right],
                ],
                LineAxis::Row => [
                    [look.top_left, look.top_right],
                    [look.bottom_left, look.bottom_right],
                ],
            };
        }
        *self.requests = self.requests.requested();
    }

    fn commit(self, vram: &mut [u16]) {
        if self.requests.pending() {
            self.serve(vram);
        }
    }

    fn serve(self, vram: &mut [u16]) {
        *self.requests = self.requests.served();
        self.part(vram, 0, *self.first);
        if self.wrapped.bytes != 0 {
            self.part(vram, self.first.bytes, *self.wrapped);
        }
    }

    fn part(&self, vram: &mut [u16], skip: u16, part: TilemapPart) {
        let route = TransferRoute::for_part(self.line, part, skip);
        let [first, second] = &self.halves;
        route.write_halves(vram, first, second);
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
            LineAxis::Row => VramWord(to.0 | ROW_HALF_OFFSET),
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
            .map(crate::exact::art::cell_word);
        write_words(vram, to, self.step.words(), entries);
    }
}

pub fn commit_exposures(video: &mut Video) {
    let LevelUploads { bg1, bg2 } = &mut video.batch.level;
    let vram = video.memory.vram.as_mut_slice();
    line_upload(bg1, LineAxis::Column).commit(vram);
    line_upload(bg2, LineAxis::Column).commit(vram);
    line_upload(bg1, LineAxis::Row).commit(vram);
    line_upload(bg2, LineAxis::Row).commit(vram);
}

#[cfg(test)]
mod tests;
