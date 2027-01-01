use crate::exact::art::planar_words;
use crate::exact::vram_map::{SAMUS_BOTTOM, SAMUS_TOP, StripTargets};
use crate::state::video::{
    CGRAM_COLOURS, CgramWord, ColourMath, Mode7, NmiBatch, Oam, ObjectSelect, Registers,
    SAMUS_TILE_HALVES, SamusTileUploads, Scroll, StandingStrips, VRAM_WORDS, Video, VideoMemory,
    Vram, VramTransfer, VramWord,
};
use data::assets::samus::{TileStrip, TileUpload, TilesId, body::Standing};

const VRAM_ADDRESS_MASK: usize = VRAM_WORDS - 1;

impl NmiBatch {
    pub(crate) fn stage_palette(&mut self, displayed: &render::Palette) {
        self.cgram = crate::exact::encode::colours::palette(displayed);
    }

    const fn restart_display(&mut self, next: Registers) {
        self.registers = next;
        self.restart_sprites();
    }
}

impl VideoMemory {
    pub(crate) fn upload_vram(&mut self, vram: Vram) {
        self.vram = vram;
    }

    pub(crate) const fn upload_oam(&mut self, &oam: &Oam) {
        self.oam = oam;
    }

    pub(crate) const fn upload_cgram(&mut self, &cgram: &[CgramWord; CGRAM_COLOURS]) {
        self.cgram = cgram;
    }
}

impl Video {
    pub const fn seed_objects(&mut self, objects: ObjectSelect) {
        self.batch.registers.set_objects(objects);
        self.committed.set_objects(objects);
        self.published.set_objects(objects);
    }

    pub(crate) const fn publish_committed(&mut self) {
        self.published = self.committed;
    }

    pub(crate) fn publish_blackout_display(
        &mut self,
    ) -> Result<(), crate::production::sprite_budget::Refusal> {
        self.batch.check_sprite_table()?;
        if self.batch.sprites.used == render::budget::SlotsUsed::NONE {
            self.batch.hide_sprite_tail();
        } else {
            self.batch.finalise_oam()?;
        }
        self.commit_registers();
        self.upload_oam();
        self.upload_cgram();
        Ok(())
    }

    pub(crate) fn publish_oam(
        &mut self,
        publication: rooms::doors::PassagePublication,
        display: crate::exact::encode::display::RoomDisplay,
    ) -> Result<(), crate::production::sprite_budget::Refusal> {
        display.receive((), || {
            if let Some(batch) =
                crate::exact::encode::staged::published(&mut self.batch, publication)
            {
                batch.check_sprite_table()?;
                batch.hide_sprite_tail();
                self.memory.upload_oam(&batch.oam);
            }
            Ok(())
        })
    }

    pub const fn upload_oam(&mut self) {
        self.memory.upload_oam(&self.batch.oam);
    }

    pub const fn upload_cgram(&mut self) {
        self.memory.upload_cgram(&self.batch.cgram);
    }

    pub(crate) const fn publish_back_scroll(&mut self, pixels: types::Pair<types::Px>) {
        self.committed
            .scroll_back(Scroll::from_pixels(pixels).latched());
    }

    pub(crate) const fn park_first_sprite(&mut self) {
        self.memory.oam.clear_first_position();
    }

    pub(crate) const fn install_landing_display(
        &mut self,
        live: crate::state::video::Registers,
        next: crate::state::video::Registers,
    ) {
        self.committed = live;
        self.batch.restart_display(next);
        self.park_first_sprite();
    }

    pub(crate) fn install_row(&mut self, to: VramWord, words: &[u16]) {
        write_words(self.memory.vram.as_mut_slice(), to, 1, words);
    }

    pub fn commit_registers(&mut self) {
        let mirrors = self.batch.registers;
        let current = self.committed.colour_math.fixed;
        let fixed = self
            .batch
            .fixed_colour
            .iter()
            .fold(current, |colour, &write| colour.with(write));
        let mode7 = if mirrors.mode.is_mode7() {
            mirrors.mode7
        } else {
            Mode7 {
                select: mirrors.mode7.select,
                matrix: self.committed.mode7.matrix,
                centre: self.committed.mode7.centre,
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
        if display.should_encode() {
            self.publish_transfers(&serviced);
        }
        serviced
    }

    fn publish_transfers(&mut self, transfers: &[VramTransfer]) {
        for transfer in transfers {
            write_words(
                self.memory.vram.as_mut_slice(),
                transfer.to,
                transfer.step.words(),
                &transfer.words,
            );
        }
    }

    pub(crate) fn publish_standing_strips(
        &mut self,
        standing: Option<&Standing>,
    ) -> Result<StandingStrips, crate::production::blackout::Fault> {
        let strips = self.batch.standing_strips;
        if strips != StandingStrips::default() {
            let missing = crate::production::blackout::Fault::StandingPicture;
            let transfers = standing
                .and_then(|art| strips.uploads(art))
                .ok_or(missing)?;
            self.publish_strip_pair(&SAMUS_TOP, transfers.upper_first, transfers.upper_second);
            self.publish_strip_pair(&SAMUS_BOTTOM, transfers.lower_first, transfers.lower_second);
        }
        Ok(strips)
    }

    pub fn transfer_samus_tiles(&mut self, uploads: &[TileUpload]) -> Result<(), TilesId> {
        self.publish_samus_tiles(self.batch.samus_tiles.resolve(uploads)?);
        Ok(())
    }

    pub(crate) fn publish_samus_tiles(
        &mut self,
        [top, bottom]: [Option<&TileUpload>; SAMUS_TILE_HALVES],
    ) {
        if let Some(upload) = top {
            self.publish_strip_pair(&SAMUS_TOP, &upload.first, upload.second.as_ref());
        }
        if let Some(upload) = bottom {
            self.publish_strip_pair(&SAMUS_BOTTOM, &upload.first, upload.second.as_ref());
        }
    }

    fn publish_strip_pair(
        &mut self,
        to: &StripTargets,
        first: &TileStrip,
        second: Option<&TileStrip>,
    ) {
        self.publish_samus_strip(to.first, first);
        if let Some(strip) = second {
            self.publish_samus_strip(to.second, strip);
        }
    }

    fn publish_samus_strip(&mut self, to: VramWord, strip: &TileStrip) {
        self.install_row(to, &planar_words(strip.tiles()));
    }
}

impl SamusTileUploads {
    pub(crate) fn resolve(
        self,
        uploads: &[TileUpload],
    ) -> Result<[Option<&TileUpload>; SAMUS_TILE_HALVES], TilesId> {
        let lookup = |id @ TilesId(index)| uploads.get(usize::from(index)).ok_or(id);
        Ok([
            self.top.map(lookup).transpose()?,
            self.bottom.map(lookup).transpose()?,
        ])
    }
}

pub(crate) fn write_words(vram: &mut [u16], VramWord(to): VramWord, stride: usize, words: &[u16]) {
    let start = usize::from(to);
    for (index, &word) in words.iter().enumerate() {
        let address = start.wrapping_add(index.wrapping_mul(stride)) & VRAM_ADDRESS_MASK;
        if let Some(slot) = vram.get_mut(address) {
            *slot = word;
        }
    }
}

#[cfg(test)]
mod tests;
