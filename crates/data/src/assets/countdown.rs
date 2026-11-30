use crate::{address::RomAddress, spritemap::Spritemap};

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Figures {
    pub frame: Spritemap,
    pub digits: [Spritemap; 10],
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndirectHdmaStart {
    pub source: RomAddress,
    pub lines: u8,
    pub indirect_address: u16,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndirectHdmaProgram {
    pub control: u8,
    pub destination: u8,
    pub data_bank: u8,
    pub opening: IndirectHdmaStart,
    pub terminal_address: u16,
    pub terminal_cursor: u16,
}

#[must_use]
pub const fn shaft_opening(
    [haze, mode, scroll]: [IndirectHdmaProgram; 3],
) -> [Option<IndirectHdmaStart>; 8] {
    [
        None,
        None,
        Some(haze.opening),
        Some(mode.opening),
        None,
        None,
        None,
        Some(scroll.opening),
    ]
}
