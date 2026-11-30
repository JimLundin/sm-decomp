use data::dma::BusAddress;
use serde::{Deserialize, Serialize};

use crate::state::video::{BBusRegister, DmaChannel, DmaControl, VramWord};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingWrite {
    pub offset: u16,
    pub value: u8,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub source: BusAddress,
    pub destination: VramWord,
    pub length: u16,
    pub accepted: u16,
    pub committed: u16,
    pub pending: Option<PendingWrite>,
    pub selected: Option<BusAddress>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Position,
    Source,
}

impl Transfer {
    #[must_use]
    pub const fn new(source: BusAddress, destination: VramWord, length: u16) -> Self {
        Self {
            source,
            destination,
            length,
            accepted: 0,
            committed: 0,
            pending: None,
            selected: None,
        }
    }

    pub fn validate(
        &self,
        memory: &[u16],
        source: &[u8],
        accepted: u16,
        selected: bool,
    ) -> Result<(), Fault> {
        if accepted < self.accepted
            || accepted > self.length
            || (selected && accepted == self.length)
            || (self.selected.is_some() && accepted == self.accepted && !selected)
            || memory.len() != crate::state::video::VRAM_WORDS
        {
            return Err(Fault::Position);
        }
        if usize::from(accepted.saturating_add(u16::from(selected))) > source.len() {
            return Err(Fault::Source);
        }
        Ok(())
    }

    pub fn advance(
        &mut self,
        memory: &mut [u16],
        source: &[u8],
        accepted: u16,
        selected: bool,
    ) -> Result<(), Fault> {
        self.validate(memory, source, accepted, selected)?;
        for value in source
            .iter()
            .copied()
            .take(usize::from(accepted))
            .skip(usize::from(self.accepted))
        {
            self.write_pending(memory);
            self.pending = Some(PendingWrite {
                offset: self.accepted,
                value,
            });
            self.accepted = self.accepted.saturating_add(1);
        }
        self.selected = selected.then(|| self.source.advanced(self.accepted));
        Ok(())
    }

    pub fn drain(&mut self, memory: &mut [u16]) -> Result<(), Fault> {
        if self.accepted != self.length {
            return Err(Fault::Position);
        }
        self.retire_pending(memory)
    }

    pub fn retire_pending(&mut self, memory: &mut [u16]) -> Result<(), Fault> {
        if self.selected.is_some()
            || self.pending.is_none()
            || memory.len() != crate::state::video::VRAM_WORDS
        {
            return Err(Fault::Position);
        }
        self.write_pending(memory);
        Ok(())
    }

    fn write_pending(&mut self, memory: &mut [u16]) {
        if let Some(write) = self.pending.take() {
            let word = usize::from(self.destination.0.wrapping_add(write.offset / 2) & 0x7fff);
            if let Some(slot) = memory.get_mut(word) {
                let [lo, hi] = slot.to_le_bytes();
                *slot = u16::from_le_bytes(if write.offset & 1 == 0 {
                    [write.value, hi]
                } else {
                    [lo, write.value]
                });
            }
            self.committed = self.committed.saturating_add(1);
        }
    }

    #[must_use]
    pub const fn vram_cursor(&self) -> VramWord {
        VramWord(self.destination.0.wrapping_add(self.committed / 2) & 0x7fff)
    }

    pub fn project_channel(&self, channel: &mut DmaChannel) {
        channel.control = DmaControl::TO_TWO_REGISTERS;
        channel.destination = BBusRegister::VramData;
        let next = self.selected.map_or_else(
            || self.source.advanced(self.accepted),
            |read| read.advanced(1),
        );
        channel.source = next.offset;
        channel.source_bank = next.bank;
        channel.count = self.length.saturating_sub(self.accepted);
    }
}

#[cfg(test)]
mod tests;
