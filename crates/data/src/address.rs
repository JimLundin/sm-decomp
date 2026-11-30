//! Address values retained by imported records.

/// A SNES address in the cartridge's ROM: a bank and the 16-bit offset inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RomAddress {
    /// The bank, 0x80-0xFF as the original's pointers name them (or the 0x00-0x7D mirror).
    pub bank: u8,
    /// The offset inside the bank; ROM is at 0x8000-0xFFFF.
    pub offset: u16,
}

impl RomAddress {
    /// The address `bank:offset`.
    #[must_use]
    pub const fn new(bank: u8, offset: u16) -> Self {
        Self { bank, offset }
    }

    /// The 24-bit value the original stores for this address, `$BBOOOO`.
    #[must_use]
    pub fn long(self) -> u32 {
        (u32::from(self.bank) << 16) | u32::from(self.offset)
    }

    /// The address `count` bytes on in the same bank, or `None` if that leaves the bank.
    #[must_use]
    pub fn advance(self, count: usize) -> Option<Self> {
        let offset = u16::try_from(count)
            .ok()
            .and_then(|count| self.offset.checked_add(count))?;
        Some(Self { offset, ..self })
    }
}
