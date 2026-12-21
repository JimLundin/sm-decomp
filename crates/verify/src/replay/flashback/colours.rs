use crate::replay::{
    compare::Observation,
    data_failure,
    result::Outcome,
    sprites::{SpritePicture, read_tile},
};
use game::state::video::OAM_SPRITES;
use oracle_record::FrameRecord;
use render::{PALETTE_SLOTS, Palette, ROW_COLOURS};

pub(super) const FLASH_CGRAM: usize = PALETTE_SLOTS - ROW_COLOURS;
pub(super) const FIELD: &str = "flashback.cgram";
const NONTRANSPARENT: u16 = u16::MAX ^ 1;

#[derive(Clone, Copy)]
pub(super) struct Reached(u16);

impl Reached {
    pub(super) fn read(record: &FrameRecord) -> Result<Self, Outcome> {
        let display = crate::ppu::registers(&record.ppu);
        let picture = SpritePicture::published(&record.oam, &display)?;
        let mut indices = 0;
        for tile in picture
            .tiles(0..OAM_SPRITES)
            .into_iter()
            .filter(|tile| tile.palette_start() == FLASH_CGRAM)
        {
            let art = read_tile(&record.vram, tile.address)?;
            indices |= tile.pixels(&art).fold(0, |used, index| used | (1 << index));
        }
        Ok(Self(indices & NONTRANSPARENT))
    }

    pub(super) fn recorded(
        self,
        record: &FrameRecord,
        field: &str,
    ) -> Result<Observation, Outcome> {
        let row = record
            .cgram
            .get(FLASH_CGRAM..PALETTE_SLOTS)
            .ok_or_else(|| data_failure(None, "flashback published sprite colours"))?;
        Ok(self.observation(field, row.iter().copied()))
    }

    pub(super) fn produced(self, palette: &Palette, field: &str) -> Observation {
        self.observation(
            field,
            palette.0.iter().skip(FLASH_CGRAM).copied().map(u16::from),
        )
    }

    fn observation(self, field: &str, colours: impl Iterator<Item = u16>) -> Observation {
        let mut bytes = self.0.to_le_bytes().to_vec();
        bytes.extend(
            colours
                .enumerate()
                .filter(|&(index, _)| self.0 & (1 << index) != 0)
                .flat_map(|(_, rgb)| (rgb & 0x7fff).to_le_bytes()),
        );
        Observation {
            field: field.into(),
            bytes,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FIELD, FLASH_CGRAM, Reached};
    use oracle_record::{CpuRegisters, Cut, FrameRecord, Pad, PpuRegisters};
    use render::{Colour, PALETTE_SLOTS, Palette};

    #[test]
    fn colour_selection_follows_displayed_pixels_and_object_rows() {
        const SIZE_8_AND_16: u8 = 0;
        const ROW_SEVEN: u8 = 0b0000_1110;
        const ROW_SIX: u8 = 0b0000_1100;
        let mut native = FrameRecord {
            index: 0,
            video_frame: 0,
            pad: Pad::default(),
            cut: Cut::VblankWithoutNmi,
            joypad_reads: 0,
            wait_entry: None,
            scan: oracle_record::ScanHeight::Standard,
            cpu: CpuRegisters::default(),
            wram: Vec::new().into_boxed_slice(),
            vram: vec![0; super::super::super::sprites::TILE_WORDS].into_boxed_slice(),
            cgram: vec![0; PALETTE_SLOTS].into_boxed_slice(),
            oam: vec![0; 544].into_boxed_slice(),
            sram: Vec::new().into_boxed_slice(),
            ppu: PpuRegisters {
                obsel: SIZE_8_AND_16,
                ..PpuRegisters::default()
            },
            apu_log: Vec::new(),
            hits: Vec::new(),
        };
        for entry in native.oam[..512].as_chunks_mut::<4>().0 {
            entry[1] = 240;
        }
        native.vram[0] = 0b0100_0000_1000_0000;
        native.oam[..4].copy_from_slice(&[255, 0, 0, ROW_SEVEN]);
        native.oam[512] = 1;
        native.oam[4..8].copy_from_slice(&[0, 0, 0, ROW_SIX]);

        let mut palette = Palette([Colour::BLACK; PALETTE_SLOTS]);
        palette.0[FLASH_CGRAM + 2] = Colour::new(7).unwrap();
        native.cgram[FLASH_CGRAM] = 9;
        native.cgram[FLASH_CGRAM + 1] = 11;
        native.cgram[FLASH_CGRAM + 2] = 0x8007;
        let reached = Reached::read(&native).unwrap();
        let recorded = reached.recorded(&native, FIELD).unwrap();
        assert_eq!(recorded.bytes, [4, 0, 7, 0]);
        assert_eq!(reached.produced(&palette, FIELD), recorded);

        native.oam[512] = 0;
        native.oam[0] = 0;
        let reached = Reached::read(&native).unwrap();
        assert_eq!(
            reached.recorded(&native, FIELD).unwrap().bytes,
            [6, 0, 11, 0, 7, 0]
        );
    }
}
