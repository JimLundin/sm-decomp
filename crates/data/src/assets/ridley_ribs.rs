use super::art::Tile;

pub const STRIP_TILES: usize = 2;

pub type Strip = [Tile; STRIP_TILES];
pub type Strips = [Strip; 2];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Art {
    pub closed: Strips,
    pub partly_open: Strips,
    pub wide: Strips,
}
