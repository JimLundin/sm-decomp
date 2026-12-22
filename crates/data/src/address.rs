#[derive(
    serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Deserialize,
)]
pub struct RomAddress {
    pub bank: u8,
    pub offset: u16,
}

impl RomAddress {
    #[must_use]
    pub const fn new(bank: u8, offset: u16) -> Self {
        Self { bank, offset }
    }

    #[must_use]
    pub fn long(self) -> u32 {
        (u32::from(self.bank) << 16) | u32::from(self.offset)
    }

    #[must_use]
    pub fn advance(self, count: usize) -> Option<Self> {
        let offset = u16::try_from(count)
            .ok()
            .and_then(|length| self.offset.checked_add(length))?;
        Some(Self { offset, ..self })
    }
}
