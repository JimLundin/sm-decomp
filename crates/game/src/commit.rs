use crate::content::{SamusUploads, StandingArt};
use crate::exact::art::{TILE_WORDS, planar_words};
use crate::exact::vram_map::{SAMUS_BOTTOM, SAMUS_TOP, StripTargets};
use data::assets::samus::{TileStrip, TilesId};
use data::dma::{Graphics, GraphicsRef};
use data::dma::{OAM_BUFFER, PALETTE_BUFFER};

use crate::state::video::{
    BBusRegister, BusAddress, CGRAM_COLOURS, DmaChannel, DmaControl, Mode7, Scroll, StandingStrips,
    VRAM_WORDS, Video, VramSource, VramTransfer, VramWord,
};

const VRAM_ADDRESS_MASK: usize = VRAM_WORDS - 1;

const OAM_BYTES: usize = 544;
const OAM_CHANNEL: usize = 0;
pub(crate) const VRAM_CHANNEL: usize = 1;

impl StandingArt {
    fn strip(
        &self,
        id: data::assets::samus::body::StandingStripId,
    ) -> Option<(&TileStrip, GraphicsRef)> {
        let strip = self.art.uploads.get(&id)?;
        let span = self.observed_source.get(&id)?;
        if usize::from(span.words) != strip.tiles().0.len().wrapping_mul(TILE_WORDS) {
            return None;
        }
        Some((strip, span.from))
    }
}

impl Video {
    pub(crate) fn publish_blackout_display(
        &mut self,
    ) -> Result<(), crate::production::sprite_budget::Refusal> {
        if self.batch.sprites.0 != 0 {
            self.batch.finalise_oam()?;
        }
        self.commit_registers();
        self.upload_oam_and_cgram();
        Ok(())
    }

    pub const fn upload_oam_and_cgram(&mut self) {
        self.upload_oam();
        self.upload_cgram();
    }

    pub(crate) const fn publish_oam(&mut self, publication: rooms::doors::PassagePublication) {
        if publication.publishes() {
            self.upload_oam();
        }
    }

    pub(crate) const fn upload_oam(&mut self) {
        self.memory.oam = self.batch.oam;
        self.dma_mut()[OAM_CHANNEL].upload_oam();
    }

    pub(crate) const fn upload_cgram(&mut self) {
        self.memory.cgram = self.batch.cgram;
        let palette = &mut self.dma_mut()[VRAM_CHANNEL];
        palette.control = DmaControl::TO_ONE_REGISTER;
        palette.destination = BBusRegister::ColourData;
        palette.transferred(PALETTE_BUFFER, CGRAM_COLOURS * 2);
    }

    pub(crate) const fn publish_back_scroll(&mut self, pixels: types::Pair<types::Px>) {
        self.committed.scroll[1] = Scroll::from_pixels(pixels).latched();
    }

    pub(crate) const fn clear_first_live_sprite_position(&mut self) {
        self.memory.oam.clear_first_position();
    }

    pub(crate) const fn install_landing_display(
        &mut self,
        live: crate::state::video::Registers,
        next: crate::state::video::Registers,
    ) {
        self.committed = live;
        self.batch.registers = next;
        self.batch.restart_sprites();
        self.clear_first_live_sprite_position();
    }

    pub(crate) fn install_row(&mut self, to: VramWord, words: impl Iterator<Item = u16>) {
        write_words(&mut self.memory.vram, to, 1, words);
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
        self.published = committed;
    }

    pub fn process_vram_writes(&mut self, graphics: &Graphics) -> Vec<VramTransfer> {
        self.service_vram_writes(graphics, crate::exact::encode::display::RoomDisplay::Encode)
    }

    pub(crate) fn service_vram_writes(
        &mut self,
        graphics: &Graphics,
        display: crate::exact::encode::display::RoomDisplay,
    ) -> Vec<VramTransfer> {
        let serviced = std::mem::take(&mut self.batch.vram);
        let (dma, memory, _) = self.dma_parts();
        let channel = &mut dma[VRAM_CHANNEL];
        for transfer in &serviced {
            let (from, bytes) = write_vram(&mut memory.vram, transfer, graphics, display);
            channel.select_vram();
            channel.transferred(from, bytes);
        }
        serviced
    }

    pub(crate) fn publish_standing_strips(
        &mut self,
        standing: Option<&StandingArt>,
    ) -> Result<StandingStrips, crate::production::blackout::Fault> {
        let strips = self.batch.standing_strips;
        if strips == StandingStrips::default() {
            return Ok(strips);
        }
        let missing = crate::production::blackout::Fault::StandingPicture;
        let art = standing
            .filter(|art| strips.matches(&art.art))
            .ok_or(missing)?;
        let upload = |id| art.strip(id).ok_or(missing);
        let transfers = [
            (SAMUS_TOP.first, strips.upper_first.map(upload).transpose()?),
            (
                SAMUS_TOP.second,
                strips.upper_second.map(upload).transpose()?,
            ),
            (
                SAMUS_BOTTOM.first,
                strips.lower_first.map(upload).transpose()?,
            ),
            (
                SAMUS_BOTTOM.second,
                strips.lower_second.map(upload).transpose()?,
            ),
        ];
        let selected = transfers
            .into_iter()
            .filter_map(|(to, strip)| strip.map(|strip| (to, strip)));
        for (to, (strip, source)) in selected {
            self.publish_samus_strip(to, strip, source.into());
        }
        Ok(strips)
    }

    pub fn transfer_samus_tiles(&mut self, uploads: &SamusUploads) -> Result<(), TilesId> {
        let queued = self.batch.samus_tiles;
        let lookup = |id: TilesId| {
            let index = usize::from(id.0);
            let art = uploads.art.get(index).ok_or(id)?;
            let source = uploads.observed_source.get(index).ok_or(id)?;
            Ok((art, *source))
        };
        let transfers = [
            (queued.top.map(lookup).transpose()?, SAMUS_TOP),
            (queued.bottom.map(lookup).transpose()?, SAMUS_BOTTOM),
        ];
        let selected = transfers
            .into_iter()
            .filter_map(|(upload, to)| upload.map(|upload| (to, upload)));
        for (to, (upload, source)) in selected {
            self.publish_samus_upload(to, upload, source);
        }
        Ok(())
    }

    fn publish_samus_upload(
        &mut self,
        StripTargets { first, second }: StripTargets,
        upload: &data::assets::samus::TileUpload,
        source: GraphicsRef,
    ) {
        let next = self.publish_samus_strip(first, &upload.first, source.into());
        if let Some(strip) = &upload.second {
            self.publish_samus_strip(second, strip, next);
        }
    }

    fn publish_samus_strip(
        &mut self,
        to: VramWord,
        strip: &TileStrip,
        source: BusAddress,
    ) -> BusAddress {
        let (dma, memory, _) = self.dma_parts();
        let channel = &mut dma[VRAM_CHANNEL];
        channel.select_vram();
        write_words(&mut memory.vram, to, 1, planar_words(strip.tiles()));
        let bytes = strip
            .tiles()
            .0
            .len()
            .wrapping_mul(size_of::<[u16; TILE_WORDS]>());
        channel.transferred(source, bytes)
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
    pub(crate) const fn select_vram(&mut self) {
        self.control = DmaControl::TO_TWO_REGISTERS;
        self.destination = BBusRegister::VramData;
    }

    pub(crate) const fn upload_oam(&mut self) {
        self.control = DmaControl::TO_ONE_REGISTER;
        self.destination = BBusRegister::OamData;
        self.transferred(OAM_BUFFER, OAM_BYTES);
    }

    pub(crate) const fn transferred(&mut self, from: BusAddress, bytes: usize) -> BusAddress {
        let [low, high, ..] = bytes.to_le_bytes();
        let past = from.advanced(u16::from_le_bytes([low, high]));
        self.source = past.offset;
        self.source_bank = past.bank;
        self.count = 0;
        past
    }
}

fn write_vram(
    vram: &mut [u16],
    transfer: &VramTransfer,
    graphics: &Graphics,
    display: crate::exact::encode::display::RoomDisplay,
) -> (BusAddress, usize) {
    let stride = transfer.step.words();
    match &transfer.source {
        VramSource::Words { from, words } => {
            display.stage(|| write_words(vram, transfer.to, stride, words.iter().copied()));
            (*from, words.len().wrapping_mul(2))
        }
        VramSource::Content(rom) => {
            let bytes = usize::from(rom.words).wrapping_mul(2);
            if let Some(words) = rom_words(graphics, rom.from, bytes) {
                display.stage(|| write_words(vram, transfer.to, stride, words));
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
