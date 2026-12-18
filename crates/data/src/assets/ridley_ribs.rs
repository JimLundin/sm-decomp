use crate::dma::BusAddress;

pub const STRIP_WORDS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Strip {
    pub source: BusAddress,
    pub words: [u16; STRIP_WORDS],
}

pub type Strips = [Strip; 2];

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Art {
    pub closed: Strips,
    pub partly_open: Strips,
    pub wide: Strips,
}
