use crate::assets::art::{Cell, Colour, TileRef, TileSheet};
use actors::warning::text::{WarningEnglishProgram, WarningSubtitle};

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
