use crate::exact::art::planar_words;
use crate::exact::vram_map::{SAMUS_BOTTOM, SAMUS_TOP, StripTargets};
use crate::state::video::{
    ColourMath, Mode7, Registers, Scroll, StandingStrips, VRAM_WORDS, Video, VramTransfer, VramWord,
};
use data::assets::samus::{TileStrip, TileUpload, TilesId, body::Standing};

const VRAM_ADDRESS_MASK: usize = VRAM_WORDS - 1;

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
    }

    pub(crate) const fn upload_cgram(&mut self) {
        self.memory.cgram = self.batch.cgram;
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
        write_words(self.memory.vram.as_mut_slice(), to, 1, words);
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
        let colour_math = mirrors.colour_math;
        let committed = Registers {
            scroll: mirrors.scroll.map(Scroll::latched),
            colour_math: ColourMath {
                fixed,
                ..colour_math
            },
            mode7,
            ..mirrors
        };
        self.committed = committed;
        self.published = committed;
    }

    pub fn process_vram_writes(&mut self) -> Vec<VramTransfer> {
        self.service_vram_writes(crate::exact::encode::display::RoomDisplay::Encode)
    }

    pub(crate) fn service_vram_writes(
        &mut self,
        display: crate::exact::encode::display::RoomDisplay,
    ) -> Vec<VramTransfer> {
        let serviced = std::mem::take(&mut self.batch.vram);
        display.stage(|| self.publish_transfers(&serviced));
        serviced
    }

    fn publish_transfers(&mut self, transfers: &[VramTransfer]) {
        for transfer in transfers {
            write_words(
                self.memory.vram.as_mut_slice(),
                transfer.to,
                transfer.step.words(),
                transfer.words.iter().copied(),
            );
        }
    }

    pub(crate) fn publish_standing_strips(
        &mut self,
        standing: Option<&Standing>,
    ) -> Result<StandingStrips, crate::production::blackout::Fault> {
        let strips = self.batch.standing_strips;
        if strips == StandingStrips::default() {
            return Ok(strips);
        }
        let missing = crate::production::blackout::Fault::StandingPicture;
        let art = standing.filter(|art| strips.matches(art)).ok_or(missing)?;
        let upload = |id| art.uploads.get(&id).ok_or(missing);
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
            .filter_map(|(to, strip)| strip.map(|active| (to, active)));
        for (to, strip) in selected {
            self.publish_samus_strip(to, strip);
        }
        Ok(strips)
    }

    pub fn transfer_samus_tiles(&mut self, uploads: &[TileUpload]) -> Result<(), TilesId> {
        let queued = self.batch.samus_tiles;
        let lookup = |id: TilesId| uploads.get(usize::from(id.0)).ok_or(id);
        let transfers = [
            (queued.top.map(lookup).transpose()?, SAMUS_TOP),
            (queued.bottom.map(lookup).transpose()?, SAMUS_BOTTOM),
        ];
        for (upload, to) in transfers {
            self.publish_samus_half(&to, upload);
        }
        Ok(())
    }

    fn publish_samus_half(&mut self, to: &StripTargets, upload: Option<&TileUpload>) {
        let Some(pending) = upload else { return };
        self.publish_samus_strip(to.first, &pending.first);
        if let Some(strip) = &pending.second {
            self.publish_samus_strip(to.second, strip);
        }
    }

    fn publish_samus_strip(&mut self, to: VramWord, strip: &TileStrip) {
        self.install_row(to, planar_words(strip.tiles()));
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
