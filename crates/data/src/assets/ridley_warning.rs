use crate::assets::art::{Cell, Colour, TileRef, TileSheet};
use actors::warning::text::{WarningEnglishCell, WarningEnglishProgram, WarningSubtitle};
use types::program::Step;

pub const SPRITE_CAPACITY: u16 = 512;
pub const FOREGROUND_CAPACITY: u16 = 1024;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SheetPatch {
    pub first: TileRef,
    pub tiles: TileSheet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ForegroundArt {
    Lettering,
    Doors,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ForegroundPatch {
    pub art: ForegroundArt,
    pub patch: SheetPatch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub column: u8,
    pub row: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    pub first: Place,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Letter {
    pub place: Place,
    pub glyph: Option<Cell>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub sprites: [SheetPatch; 7],
    pub foreground: [ForegroundPatch; 8],
    pub heading: Line,
    pub subtitle: WarningSubtitle,
    pub english: WarningEnglishProgram,
    pub glow: [[Colour; 3]; 16],
}

impl SheetPatch {
    #[must_use]
    pub fn is_within(&self, capacity: u16) -> bool {
        let TileRef(first) = self.first;
        let count = self.tiles.as_slice().len();
        count != 0 && count <= usize::from(capacity.saturating_sub(first)) && self.tiles.is_4bpp()
    }

    fn contains(&self, TileRef(tile): TileRef) -> bool {
        let TileRef(first) = self.first;
        matches!(tile.checked_sub(first), Some(offset) if usize::from(offset) < self.tiles.as_slice().len())
    }
}

#[must_use]
pub fn is_loaded(sprites: &[SheetPatch], foreground: &[ForegroundPatch], tile: TileRef) -> bool {
    sprites
        .iter()
        .chain(foreground.iter().map(|batch| &batch.patch))
        .any(|batch| batch.contains(tile))
}

impl Art {
    #[must_use]
    pub fn has_prepared_glyphs(&self) -> bool {
        self.sprites
            .iter()
            .all(|patch| patch.is_within(SPRITE_CAPACITY))
            && self
                .foreground
                .iter()
                .all(|batch| batch.patch.is_within(FOREGROUND_CAPACITY))
            && self.foreground.is_sorted_by(|left, right| {
                left.art == ForegroundArt::Lettering || right.art == ForegroundArt::Doors
            })
            && self
                .heading
                .cells
                .iter()
                .all(|cell| is_loaded(&self.sprites, &self.foreground, cell.tile))
            && self.english.cells().steps().iter().all(|step| match step {
                Step::Show {
                    shows: WarningEnglishCell::Letter { glyph, .. },
                    ..
                } => is_loaded(
                    &self.sprites,
                    &self.foreground,
                    TileRef(glyph.glyph.picture.index()),
                ),
                Step::Show {
                    shows: WarningEnglishCell::Blank(_),
                    ..
                }
                | Step::End => true,
                Step::Goto(_)
                | Step::Repeat { .. }
                | Step::Signal(_)
                | Step::Spawn(_)
                | Step::Family(_) => false,
            })
    }
}
