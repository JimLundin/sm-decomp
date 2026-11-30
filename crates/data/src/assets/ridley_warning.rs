use crate::assets::art::{Cell, Colour, TileRef, TileSheet};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SheetPatch {
    pub first: TileRef,
    pub tiles: TileSheet,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForegroundArt {
    Lettering,
    Doors,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ForegroundPatch {
    pub art: ForegroundArt,
    pub patch: SheetPatch,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub column: u8,
    pub row: u8,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub first: Place,
    pub cells: Vec<Cell>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Letter {
    pub place: Place,
    pub glyph: Option<Cell>,
    pub rest: u8,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub sprites: [SheetPatch; 7],
    pub foreground: [ForegroundPatch; 8],
    pub heading: Line,
    pub subtitle: [Line; 4],
    pub english: Vec<Letter>,
    pub glow: [[Colour; 3]; 16],
}
