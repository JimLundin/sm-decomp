use data::dma::BusAddress;
use serde::{Deserialize, Serialize};

use crate::state::video::{DmaChannel, VramWord};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingWrite {
    pub offset: u16,
    pub value: u8,
}

impl PendingWrite {
    const fn into_word(self, word: u16) -> u16 {
        let [lo, hi] = word.to_le_bytes();
        u16::from_le_bytes(if self.offset & 1 == 0 {
            [self.value, hi]
        } else {
            [lo, self.value]
        })
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferPosition {
    BetweenReads(u16),
    ReadSelected(u16),
}

impl TransferPosition {
    #[must_use]
    pub const fn accepted(self) -> u16 {
        match self {
            Self::BetweenReads(accepted) | Self::ReadSelected(accepted) => accepted,
        }
    }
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

    pub(crate) fn advance_video(
        &mut self,
        video: &mut crate::state::video::Video,
        source: &[u8],
        position: TransferPosition,
    ) -> Result<(), Fault> {
        self.advance(&mut video.memory.vram, source, position)
    }

    pub(crate) fn drain_video(
        &mut self,
        video: &mut crate::state::video::Video,
    ) -> Result<(), Fault> {
        self.drain(&mut video.memory.vram)
    }

    pub fn validate(
        &self,
        memory: &[u16],
        source: &[u8],
        position: TransferPosition,
    ) -> Result<(), Fault> {
        let accepted = position.accepted();
        let selected = matches!(position, TransferPosition::ReadSelected(_));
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
        position: TransferPosition,
    ) -> Result<(), Fault> {
        self.advance_with_display(
            memory,
            source,
            (position, super::encode::display::RoomDisplay::Encode),
        )
    }

    pub(crate) fn advance_with_display(
        &mut self,
        memory: &mut [u16],
        source: &[u8],
        (position, display): (TransferPosition, super::encode::display::RoomDisplay),
    ) -> Result<(), Fault> {
        self.validate(memory, source, position)?;
        let accepted = position.accepted();
        for value in source
            .iter()
            .copied()
            .take(usize::from(accepted))
            .skip(usize::from(self.accepted))
        {
            self.write_pending(memory, display);
            self.pending = Some(PendingWrite {
                offset: self.accepted,
                value,
            });
            self.accepted = self.accepted.saturating_add(1);
        }
        self.selected = match position {
            TransferPosition::ReadSelected(_) => Some(self.source.advanced(self.accepted)),
            TransferPosition::BetweenReads(_) => None,
        };
        Ok(())
    }

    pub fn drain(&mut self, memory: &mut [u16]) -> Result<(), Fault> {
        if self.accepted != self.length {
            return Err(Fault::Position);
        }
        self.retire_pending(memory)
    }

    pub fn retire_pending(&mut self, memory: &mut [u16]) -> Result<(), Fault> {
        self.retire_with_display(memory, super::encode::display::RoomDisplay::Encode)
    }

    pub(crate) fn retire_with_display(
        &mut self,
        memory: &mut [u16],
        display: super::encode::display::RoomDisplay,
    ) -> Result<(), Fault> {
        if self.selected.is_some()
            || self.pending.is_none()
            || memory.len() != crate::state::video::VRAM_WORDS
        {
            return Err(Fault::Position);
        }
        self.write_pending(memory, display);
        Ok(())
    }

    fn write_pending(&mut self, memory: &mut [u16], display: super::encode::display::RoomDisplay) {
        let Some(write) = self.pending.take() else {
            return;
        };
        let word = usize::from(self.destination.0.wrapping_add(write.offset / 2) & 0x7fff);
        if let Some(slot) = memory.get_mut(word) {
            display.stage(|| *slot = write.into_word(*slot));
        }
        self.committed = self.committed.saturating_add(1);
    }

    #[must_use]
    pub const fn vram_cursor(&self) -> VramWord {
        VramWord(self.destination.0.wrapping_add(self.committed / 2) & 0x7fff)
    }

    const fn next_source(&self) -> BusAddress {
        let Some(read) = self.selected else {
            return self.source.advanced(self.accepted);
        };
        read.advanced(1)
    }

    pub const fn project_channel(&self, channel: &mut DmaChannel) {
        channel.select_vram();
        let next = self.next_source();
        channel.source = next.offset;
        channel.source_bank = next.bank;
        channel.count = self.length.saturating_sub(self.accepted);
    }
}

#[cfg(test)]
mod tests;
