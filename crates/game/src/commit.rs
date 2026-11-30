//! The NMI's video commit points (D16, K4): the only places video memory and the committed
//! registers change. Each copies a part of the batch the main strand built during the frame.

use data::dma::{OAM_BUFFER, PALETTE_BUFFER};
use data::pose::tiles::{Graphics, GraphicsRef, SamusTiles, TileDefinitionId};

use crate::state::video::{
    BBusRegister, BusAddress, CGRAM_COLOURS, DmaChannel, DmaControl, Mode7, Scroll, StandingStrips,
    VRAM_WORDS, Video, VramSource, VramTransfer, VramWord,
};

/// VRAM's word address is 15 bits; the PPU ignores the top bit.
const VRAM_ADDRESS_MASK: usize = VRAM_WORDS - 1;

/// Samus's tiles' VRAM destinations: each half's part 1, then its part 2 (`$80:9376`).
const SAMUS_TOP_TILES: [VramWord; 2] = [VramWord(0x6000), VramWord(0x6100)];
const SAMUS_BOTTOM_TILES: [VramWord; 2] = [VramWord(0x6080), VramWord(0x6180)];
/// Bytes of object attribute memory: 512 of the low table, then 32 of the high table.
const OAM_BYTES: usize = 544;
/// The DMA channel OAM goes through (`$80:933A`).
const OAM_CHANNEL: usize = 0;
/// The DMA channel CGRAM, Samus's tiles and the VRAM write table go through (`$80:933A`,
/// `$80:9376`, `$80:8C83`).
pub(crate) const VRAM_CHANNEL: usize = 1;
/// The bytes a DMA with a zero count transfers.
const FULL_COUNT: usize = 0x1_0000;

impl Video {
    /// Bank `$80` log, update OAM and CGRAM `$80:933A`: DMA 0 copies the OAM buffer to OAM
    /// and DMA 1 the whole palette buffer to CGRAM, both one register a byte.
    pub const fn upload_oam_and_cgram(&mut self) {
        self.upload_oam();
        self.upload_cgram();
    }

    /// Copy the prepared sprites through the NMI's OAM transfer.
    pub(crate) const fn upload_oam(&mut self) {
        self.memory.oam = self.batch.oam;
        self.dma[OAM_CHANNEL].upload_oam();
    }

    /// Copy the prepared palette through the NMI's CGRAM transfer.
    pub(crate) const fn upload_cgram(&mut self) {
        self.memory.cgram = self.batch.cgram;
        let palette = &mut self.dma[VRAM_CHANNEL];
        palette.control = DmaControl::TO_ONE_REGISTER;
        palette.destination = BBusRegister::ColourData;
        palette.transferred(PALETTE_BUFFER, CGRAM_COLOURS * 2);
    }

    /// Bank `$80` log, update IO registers `$80:91EE`: the register mirrors to the PPU.
    ///
    /// Each scroll register keeps the ten bits the PPU has of the mirror's word (the record's
    /// BG1HOFS holds 0 where the mirror holds 400h), the three COLDATA writes each set the
    /// components they select, and the mode 7 registers are written only in mode 7.
    // open: `$80:91EE` also tests `REG_BGMODE_FAKE`'s mode for the mode 7 registers.
    pub fn commit_registers(&mut self) {
        let mirrors = self.batch.registers;
        let fixed = self
            .batch
            .fixed_colour
            .iter()
            .fold(self.committed.colour_math.fixed, |colour, &write| {
                colour.with(write)
            });
        let mode7 = if mirrors.mode.is_mode7() {
            mirrors.mode7
        } else {
            Mode7 {
                select: mirrors.mode7.select,
                ..self.committed.mode7
            }
        };
        let mut committed = mirrors;
        committed.scroll = mirrors.scroll.map(Scroll::latched);
        committed.colour_math.fixed = fixed;
        committed.mode7 = mode7;
        self.committed = committed;
    }

    /// Process the VRAM write table (`$80:8C83`) through DMA channel 1 in queue order and return
    /// the serviced entries. The channel retains the last upload's registers.
    pub fn process_vram_writes(&mut self, graphics: &Graphics) -> Vec<VramTransfer> {
        let serviced = std::mem::take(&mut self.batch.vram);
        for transfer in &serviced {
            let (from, bytes) = write_vram(&mut self.memory.vram, transfer, graphics);
            if let Some(channel) = self.dma.get_mut(VRAM_CHANNEL) {
                channel.control = DmaControl::TO_TWO_REGISTERS;
                channel.destination = BBusRegister::VramData;
                channel.transferred(from, bytes);
            }
        }
        serviced
    }

    // The body's four strip rows are separate from the regular room upload queue.
    pub(crate) fn publish_standing_strips(&mut self, graphics: &Graphics) -> StandingStrips {
        let strips = self.batch.standing_strips;
        let transfers = [
            (SAMUS_TOP_TILES, [strips.upper_first, strips.upper_second]),
            (
                SAMUS_BOTTOM_TILES,
                [strips.lower_first, strips.lower_second],
            ),
        ];
        let Some(channel) = self.dma.get_mut(VRAM_CHANNEL) else {
            return StandingStrips::default();
        };
        for (destinations, strips) in transfers {
            for (to, strip) in destinations.into_iter().zip(strips) {
                if let Some(strip) = strip {
                    channel.control = DmaControl::TO_TWO_REGISTERS;
                    channel.destination = BBusRegister::VramData;
                    dma_to_vram(
                        &mut self.memory.vram,
                        channel,
                        graphics,
                        (strip.from, usize::from(strip.words).wrapping_mul(2)),
                        to,
                    );
                }
            }
        }
        strips
    }

    /// Bank `$80` log, transfer Samus tiles to VRAM `$80:9376`: for each half her drawing
    /// queued, DMA 1 writes its definition's part 1 to `$6000` (the top) or `$6080` (the
    /// bottom) and, unless part 2's size is 0, part 2 from the bytes after it to `$6100` or
    /// `$6180`. The queue stays: the main loop clears it (`$82:8948`).
    pub fn transfer_samus_tiles(&mut self, tiles: &SamusTiles, graphics: &Graphics) {
        let queued = self.batch.samus_tiles;
        for (definition, destinations) in [
            (queued.top, SAMUS_TOP_TILES),
            (queued.bottom, SAMUS_BOTTOM_TILES),
        ] {
            if let Some(definition) = definition {
                self.transfer_samus_half(tiles, graphics, definition, destinations);
            }
        }
    }

    /// One half's DMAs. The channel keeps what the last leaves: the control, VMDATA, the
    /// source past the bytes it read and a spent count.
    fn transfer_samus_half(
        &mut self,
        tiles: &SamusTiles,
        graphics: &Graphics,
        definition: TileDefinitionId,
        [first, second]: [VramWord; 2],
    ) {
        let Some(definition) = tiles.definition(definition) else {
            return;
        };
        let Some(channel) = self.dma.get_mut(VRAM_CHANNEL) else {
            return;
        };
        channel.control = DmaControl::TO_TWO_REGISTERS;
        channel.destination = BBusRegister::VramData;
        let part_one = match definition.first {
            0 => FULL_COUNT,
            size => usize::from(size),
        };
        let vram = &mut self.memory.vram;
        dma_to_vram(
            vram,
            channel,
            graphics,
            (definition.source, part_one),
            first,
        );
        if definition.second != 0 {
            let part_two = (definition.second_source(), usize::from(definition.second));
            dma_to_vram(vram, channel, graphics, part_two, second);
        }
    }
}

/// `bytes` of ROM graphics as little-endian words, or `None` where the content has none.
fn rom_words(
    graphics: &Graphics,
    from: GraphicsRef,
    bytes: usize,
) -> Option<impl Iterator<Item = u16>> {
    let source = graphics.bytes(from, bytes)?;
    Some(
        source
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair)),
    )
}

impl DmaChannel {
    /// The channel after the requested NMI's OAM DMA.
    pub(crate) const fn upload_oam(&mut self) {
        self.control = DmaControl::TO_ONE_REGISTER;
        self.destination = BBusRegister::OamData;
        self.transferred(OAM_BUFFER, OAM_BYTES);
    }

    /// The registers a finished transfer of `bytes` from `from` leaves: the source on by the
    /// bytes, within its bank, and the count spent.
    pub(crate) const fn transferred(&mut self, from: BusAddress, bytes: usize) {
        // The A-bus address counts 16 bits: a 64 KiB transfer comes back to its start.
        let [low, high, ..] = bytes.to_le_bytes();
        let past = from.advanced(u16::from_le_bytes([low, high]));
        self.source = past.offset;
        self.source_bank = past.bank;
        self.count = 0;
    }
}

/// One DMA of `bytes` from `from` to VRAM at `to`, leaving `channel` as the hardware does.
fn dma_to_vram(
    vram: &mut [u16],
    channel: &mut DmaChannel,
    graphics: &Graphics,
    (from, bytes): (GraphicsRef, usize),
    to: VramWord,
) {
    if let Some(words) = rom_words(graphics, from, bytes) {
        write_words(vram, to, 1, words);
    }
    channel.transferred(from.into(), bytes);
}

/// One upload, and where its DMA read from and how many bytes. ROM graphics the content
/// doesn't hold write nothing.
fn write_vram(
    vram: &mut [u16],
    transfer: &VramTransfer,
    graphics: &Graphics,
) -> (BusAddress, usize) {
    let stride = transfer.step.words();
    match &transfer.source {
        VramSource::Words { from, words } => {
            write_words(vram, transfer.to, stride, words.iter().copied());
            (*from, words.len().wrapping_mul(2))
        }
        VramSource::Content(rom) => {
            let bytes = usize::from(rom.words).wrapping_mul(2);
            if let Some(words) = rom_words(graphics, rom.from, bytes) {
                write_words(vram, transfer.to, stride, words);
            }
            (rom.from.into(), bytes)
        }
    }
}

/// `words` into VRAM from `to`, `stride` words apart. The address wraps within VRAM as the
/// PPU's does.
pub(crate) fn write_words(
    vram: &mut [u16],
    to: VramWord,
    stride: usize,
    words: impl Iterator<Item = u16>,
) {
    let start = usize::from(to.0);
    for (index, word) in words.enumerate() {
        let address = start.wrapping_add(index.wrapping_mul(stride)) & VRAM_ADDRESS_MASK;
        if let Some(slot) = vram.get_mut(address) {
            *slot = word;
        }
    }
}

#[cfg(test)]
mod tests;
