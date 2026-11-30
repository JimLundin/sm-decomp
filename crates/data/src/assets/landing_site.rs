use crate::dma::BusAddress;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Graphics {
    pub background: Vec<u16>,
    pub sprites: Vec<u8>,
    pub sprite_source: BusAddress,
    pub sprite_length: u16,
    pub fills: Fills,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fills {
    pub top_band: u16,
    pub first_blank: u16,
    pub second_blank: u16,
}
