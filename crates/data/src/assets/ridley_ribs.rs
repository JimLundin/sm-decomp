use crate::dma::BusAddress;

pub const STRIP_WORDS: usize = 32;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
    pub source: BusAddress,
    pub words: [u16; STRIP_WORDS],
}

pub type Strips = [Strip; 2];

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub closed: Strips,
    pub partly_open: Strips,
    pub wide: Strips,
}
