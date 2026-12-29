use crate::replay::{data_failure, result::Outcome};
use data::assets::art::{BackgroundPriority, Cell, PaletteRow, TILE_SIDE, TileRef};
use game::state::video::{Registers, Scroll, TileBases, TilemapBase, VRAM_WORDS};
use std::ops::Range;

pub(super) const WIDTH: usize = 256;
pub(super) const HEIGHT: usize = 224;
const PAGE_SIDE: usize = 32;
const PAGE_WORDS: usize = PAGE_SIDE * PAGE_SIDE;

#[derive(Clone, Copy)]
enum Colours {
    Four,
    Sixteen,
}

impl Colours {
    const fn stride(self) -> usize {
        match self {
            Self::Four => 4,
            Self::Sixteen => 16,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct TiledLayer {
    base: usize,
    columns: usize,
    rows: usize,
    bank: usize,
    colours: Colours,
    scroll: Scroll,
}

pub(super) struct TilePosition {
    pub(super) address: usize,
    offset: [usize; 2],
}

pub(super) struct PaletteSample {
    pub(super) priority: BackgroundPriority,
    pub(super) slot: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct BackgroundPixel {
    pub(super) priority: BackgroundPriority,
    pub(super) colour: render::Colour,
}

impl TiledLayer {
    pub(super) fn from_screen(view: &Registers, layer: usize) -> Result<Self, Outcome> {
        let scroll = view
            .scroll
            .get(layer)
            .ok_or_else(|| data_failure(None, "tiled scroll"))
            .copied()?;
        Self::at(view, layer, scroll)
    }

    pub(super) fn at(view: &Registers, layer: usize, scroll: Scroll) -> Result<Self, Outcome> {
        let bad = || data_failure(None, "tiled background");
        let &TilemapBase(map) = view.tilemaps.get(layer).ok_or_else(bad)?;
        let &TileBases(banks) = view.tile_bases.get(layer / 2).ok_or_else(bad)?;
        let bank = (banks >> (layer % 2).strict_mul(4)) & 15;
        Ok(Self {
            base: usize::from(map & 0xfc) << 8,
            columns: if map & 1 == 0 {
                PAGE_SIDE
            } else {
                PAGE_SIDE * 2
            },
            rows: if map & 2 == 0 {
                PAGE_SIDE
            } else {
                PAGE_SIDE * 2
            },
            bank: usize::from(bank) << 12,
            colours: if layer == 2 {
                Colours::Four
            } else {
                Colours::Sixteen
            },
            scroll,
        })
    }

    pub(super) fn square(self, [x, y]: [usize; 2]) -> TilePosition {
        let scrolled_x = x.strict_add(usize::from(self.scroll.x));
        let scrolled_y = y.strict_add(usize::from(self.scroll.y));
        let row = (scrolled_y / TILE_SIDE) & self.rows.strict_sub(1);
        let column = (scrolled_x / TILE_SIDE) & self.columns.strict_sub(1);
        let page = (row / PAGE_SIDE)
            .strict_mul(self.columns / PAGE_SIDE)
            .strict_add(column / PAGE_SIDE);
        let cell = self
            .base
            .strict_add(page.strict_mul(PAGE_WORDS))
            .strict_add((row % PAGE_SIDE).strict_mul(PAGE_SIDE))
            .strict_add(column % PAGE_SIDE)
            & (VRAM_WORDS - 1);
        TilePosition {
            address: cell,
            offset: [scrolled_x % TILE_SIDE, scrolled_y % TILE_SIDE],
        }
    }

    pub(super) const fn map(self) -> Range<usize> {
        self.base..self.base.strict_add(self.columns.strict_mul(self.rows))
    }

    pub(super) fn exposed(self, at: usize) -> Option<Clip> {
        let offset = at.checked_sub(self.base)?;
        let page = offset / PAGE_WORDS;
        let across = self.columns / PAGE_SIDE;
        let x = page
            .checked_rem(across)?
            .strict_mul(PAGE_SIDE)
            .strict_add(offset % PAGE_SIDE);
        let y = page
            .checked_div(across)?
            .strict_mul(PAGE_SIDE)
            .strict_add((offset % PAGE_WORDS) / PAGE_SIDE);
        Some(Clip {
            columns: clip(x, self.scroll.x, self.columns, WIDTH)?,
            rows: clip(y, self.scroll.y.wrapping_add(1), self.rows, HEIGHT)?,
        })
    }

    pub(super) fn tile_address(self, TileRef(tile): TileRef) -> usize {
        let words = match self.colours {
            Colours::Four => TILE_SIDE,
            Colours::Sixteen => TILE_SIDE * 2,
        };
        self.bank.strict_add(usize::from(tile).strict_mul(words)) & (VRAM_WORDS - 1)
    }

    pub(super) fn ink(
        self,
        vram: &[u16],
        cell: Cell,
        [x, y]: [usize; 2],
    ) -> Result<Option<usize>, Outcome> {
        let bit = (TILE_SIDE - 1) ^ axis(x, cell.flip_x);
        let row = self
            .tile_address(cell.tile)
            .strict_add(axis(y, cell.flip_y));
        let pair = |at| {
            let word: u16 = vram
                .get(at)
                .ok_or_else(|| data_failure(None, "tiled picture row"))
                .copied()?;
            let bits = word >> bit;
            Ok::<u16, Outcome>((bits & 1) | ((bits >> 7) & 2))
        };
        let low = pair(row)?;
        let index = match self.colours {
            Colours::Four => low,
            Colours::Sixteen => low | (pair(row.strict_add(TILE_SIDE))? << 2),
        };
        Ok(if index == 0 {
            None
        } else {
            let PaletteRow(palette_row) = cell.palette;
            let offset = usize::from(palette_row).strict_mul(self.colours.stride());
            Some(offset.strict_add(usize::from(index)))
        })
    }

    pub(super) fn sample(
        self,
        point: [usize; 2],
        vram: &[u16],
    ) -> Result<Option<PaletteSample>, Outcome> {
        let TilePosition { address, offset } = self.square(point);
        let cell = Cell::from_tilemap_word(
            vram.get(address)
                .ok_or_else(|| data_failure(None, "tiled picture map"))
                .copied()?,
        );
        Ok(self.ink(vram, cell, offset)?.map(|slot| PaletteSample {
            priority: cell.priority,
            slot,
        }))
    }

    pub(super) fn pixel(
        self,
        point: [usize; 2],
        vram: &[u16],
        colours: &[u16],
    ) -> Result<Option<BackgroundPixel>, Outcome> {
        let Some(PaletteSample { priority, slot }) = self.sample(point, vram)? else {
            return Ok(None);
        };
        let colour = colours
            .get(slot)
            .and_then(|rgb| render::Colour::new(rgb & 0x7fff))
            .ok_or_else(|| data_failure(None, "background colour"))?;
        Ok(Some(BackgroundPixel { priority, colour }))
    }
}

pub(super) struct Clip {
    pub(super) columns: Range<usize>,
    pub(super) rows: Range<usize>,
}

const fn axis(offset: usize, flip: data::level::AxisFlip) -> usize {
    if flip.is_reversed() {
        (TILE_SIDE - 1) ^ offset
    } else {
        offset
    }
}

fn clip(tile: usize, scroll: u16, size: usize, extent: usize) -> Option<Range<usize>> {
    let period = size.strict_mul(TILE_SIDE);
    let start = tile.strict_mul(TILE_SIDE).wrapping_sub(usize::from(scroll)) & period.strict_sub(1);
    if start > period.strict_sub(TILE_SIDE) {
        Some(period.strict_sub(start)..TILE_SIDE)
    } else {
        let end = extent.checked_sub(start)?.min(TILE_SIDE);
        if end == 0 { None } else { Some(0..end) }
    }
}
