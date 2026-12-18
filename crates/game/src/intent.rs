use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap};
use types::Pair;

use crate::state::render::BlockPoint;
pub use data::assets::art::BlockLook;
use data::assets::art::Cell;

pub type ScreenPoint = Pair<i32>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Placing {
    Mapped(SpriteSize),
    Lone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpritePiece {
    pub at: ScreenPoint,
    pub look: SpriteAttributes,
    pub placing: Placing,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpriteDraw {
    pub pieces: Vec<SpritePiece>,
}

impl SpriteDraw {
    pub fn place(&mut self, map: &Spritemap, origin: ScreenPoint) {
        self.pieces
            .extend(map.entries.iter().map(|entry| SpritePiece {
                at: Pair {
                    x: origin.x.wrapping_add(i32::from(entry.x)),
                    y: origin.y.wrapping_add(i32::from(entry.y.cast_signed())),
                },
                look: entry.attributes,
                placing: Placing::Mapped(entry.size),
            }));
    }

    pub fn lone(&mut self, at: ScreenPoint, look: SpriteAttributes) {
        self.pieces.push(SpritePiece {
            at,
            look,
            placing: Placing::Lone,
        });
    }
}

#[must_use]
pub fn on_screen(at: u16, camera: u16) -> i32 {
    i32::from(at.wrapping_sub(camera).cast_signed())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayRows {
    pub row: u16,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileWrite {
    Overlay(OverlayRows),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelLayer {
    One,
    Two,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockLine {
    Column,
    Row,
}

impl BlockLine {
    #[must_use]
    pub const fn blocks(self) -> u16 {
        match self {
            Self::Column => 16,
            Self::Row => 17,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerExposure {
    pub layer: LevelLayer,
    pub line: BlockLine,
    pub level: BlockPoint,
    pub background: BlockPoint,
}
