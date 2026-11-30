use crate::samus_appearance_bridge::elevator::Art as StandingArt;
use data::assets::samus::{SpriteSheet, TileUpload};
use data::dma::{Graphics, GraphicsRef};
use data::dma::{OAM_BUFFER, PALETTE_BUFFER};

use crate::state::video::{
    BBusRegister, BusAddress, CGRAM_COLOURS, DmaChannel, DmaControl, Mode7, Scroll, StandingStrips,
    VRAM_WORDS, Video, VramSource, VramTransfer, VramWord,
};

const VRAM_ADDRESS_MASK: usize = VRAM_WORDS - 1;

const SAMUS_TOP_TILES: [VramWord; 2] = [VramWord(0x6000), VramWord(0x6100)];
const SAMUS_BOTTOM_TILES: [VramWord; 2] = [VramWord(0x6080), VramWord(0x6180)];
const OAM_BYTES: usize = 544;
const OAM_CHANNEL: usize = 0;
pub(crate) const VRAM_CHANNEL: usize = 1;

impl Video {
    pub const fn upload_oam_and_cgram(&mut self) {
        self.upload_oam();
        self.upload_cgram();
    }

    pub(crate) const fn upload_oam(&mut self) {
        self.memory.oam = self.batch.oam;
        self.dma[OAM_CHANNEL].upload_oam();
    }

    pub(crate) const fn upload_cgram(&mut self) {
        self.memory.cgram = self.batch.cgram;
        let palette = &mut self.dma[VRAM_CHANNEL];
        palette.control = DmaControl::TO_ONE_REGISTER;
        palette.destination = BBusRegister::ColourData;
        palette.transferred(PALETTE_BUFFER, CGRAM_COLOURS * 2);
    }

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

    pub(crate) fn publish_standing_strips(&mut self, art: &StandingArt) -> StandingStrips {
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
                if let Some((strip, bytes)) =
                    strip.and_then(|strip| art.uploads.get(&strip).map(|bytes| (strip, bytes)))
                {
                    channel.control = DmaControl::TO_TWO_REGISTERS;
                    channel.destination = BBusRegister::VramData;
                    write_words(&mut self.memory.vram, to, 1, words(bytes));
                    channel.transferred(strip.from.into(), bytes.len());
                }
            }
        }
        strips
    }

    pub fn transfer_samus_tiles(&mut self, sheet: &SpriteSheet, sources: &[BusAddress]) {
        let queued = self.batch.samus_tiles;
        for (definition, destinations) in [
            (queued.top, SAMUS_TOP_TILES),
            (queued.bottom, SAMUS_BOTTOM_TILES),
        ] {
            if let Some((upload, &source)) =
                definition.and_then(|id| sheet.upload(id).zip(sources.get(usize::from(id.0))))
            {
                self.transfer_samus_half(upload, source, destinations);
            }
        }
    }

    fn transfer_samus_half(
        &mut self,
        upload: &TileUpload,
        source: BusAddress,
        [first, second]: [VramWord; 2],
    ) {
        let Some(channel) = self.dma.get_mut(VRAM_CHANNEL) else {
            return;
        };
        channel.control = DmaControl::TO_TWO_REGISTERS;
        channel.destination = BBusRegister::VramData;
        let vram = &mut self.memory.vram;
        let mut transfer = |bytes: &[u8], source, to| {
            write_words(vram, to, 1, words(bytes));
            channel.transferred(source, bytes.len());
        };
        transfer(&upload.first, source, first);
        if !upload.second.is_empty() {
            let [low, high, ..] = upload.first.len().to_le_bytes();
            let source = source.advanced(u16::from_le_bytes([low, high]));
            transfer(&upload.second, source, second);
        }
    }
}

fn rom_words(
    graphics: &Graphics,
    from: GraphicsRef,
    bytes: usize,
) -> Option<impl Iterator<Item = u16>> {
    graphics.bytes(from, bytes).map(words)
}

fn words(bytes: &[u8]) -> impl Iterator<Item = u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
}

impl DmaChannel {
    pub(crate) const fn upload_oam(&mut self) {
        self.control = DmaControl::TO_ONE_REGISTER;
        self.destination = BBusRegister::OamData;
        self.transferred(OAM_BUFFER, OAM_BYTES);
    }

    pub(crate) const fn transferred(&mut self, from: BusAddress, bytes: usize) {
        let [low, high, ..] = bytes.to_le_bytes();
        let past = from.advanced(u16::from_le_bytes([low, high]));
        self.source = past.offset;
        self.source_bank = past.bank;
        self.count = 0;
    }
}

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
