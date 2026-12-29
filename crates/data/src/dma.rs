use crate::address::RomAddress;
use serde::{Deserialize, Serialize};

pub type StandingStripSources =
    std::collections::BTreeMap<crate::assets::samus::body::StandingStripId, RomWords>;

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct GraphicsRef {
    pub bank: u8,
    pub offset: u16,
}

impl From<RomAddress> for GraphicsRef {
    fn from(address: RomAddress) -> Self {
        Self {
            bank: address.bank,
            offset: address.offset,
        }
    }
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct GraphicsBank {
    pub bank: u8,
    pub bytes: Vec<u8>,
}

#[derive(serde::Serialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Graphics {
    banks: Vec<GraphicsBank>,
}

const ROM_HALF: u16 = 0x8000;

impl Graphics {
    #[must_use]
    pub const fn new(banks: Vec<GraphicsBank>) -> Self {
        Self { banks }
    }

    #[must_use]
    pub fn bytes(&self, from: GraphicsRef, count: usize) -> Option<&[u8]> {
        let GraphicsBank { bytes, .. } = self.banks.iter().find(|bank| bank.bank == from.bank)?;
        let start = usize::from(from.offset.checked_sub(ROM_HALF)?);
        bytes.get(start..start.checked_add(count)?)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct RomWords {
    pub from: GraphicsRef,
    pub words: u16,
}
