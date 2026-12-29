use super::art::Tile;

pub const STRIP_TILES: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub closed: [[Tile; STRIP_TILES]; 2],
    pub partly_open: [[Tile; STRIP_TILES]; 2],
    pub wide: [[Tile; STRIP_TILES]; 2],
}
