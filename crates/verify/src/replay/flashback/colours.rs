use crate::replay::{
    compare::Observation,
    data_failure,
    result::Outcome,
    sprites::{SpritePicture, SpriteTile, read_tile},
};
use game::state::video::OAM_SPRITES;
use oracle_record::FrameRecord;
use render::{PALETTE_SLOTS, Palette, ROW_COLOURS};

pub(super) const FLASH_CGRAM: usize = PALETTE_SLOTS - ROW_COLOURS;
pub(super) const FIELD: &str = "flashback.cgram";
const NONTRANSPARENT: u16 = u16::MAX ^ 1;

fn reached_with(record: &FrameRecord, seen: u16, tile: &SpriteTile) -> Result<u16, Outcome> {
    let art = read_tile(&record.vram, tile.address)?;
    Ok(tile
        .pixels(&art)
        .into_iter()
        .fold(seen, |used, index| used | (1 << index)))
}

#[derive(Clone, Copy)]
pub(super) struct Reached(u16);

impl Reached {
    pub(super) fn read(record: &FrameRecord) -> Result<Self, Outcome> {
        let display = crate::ppu::registers(&record.ppu);
        let picture = SpritePicture::published(&record.oam, &display)?;
        let indices = picture
            .tiles(0..OAM_SPRITES)
            .into_iter()
            .filter(|tile| tile.palette_start() == FLASH_CGRAM)
            .try_fold(0, |seen, tile| reached_with(record, seen, &tile))?;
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
        Ok(self.observation(field, row))
    }

    pub(super) fn produced(self, Palette(colours): &Palette, field: &str) -> Observation {
        let shown = colours
            .iter()
            .skip(FLASH_CGRAM)
            .copied()
            .map(u16::from)
            .collect::<Vec<u16>>();
        self.observation(field, &shown)
    }

    fn observation(self, field: &str, colours: &[u16]) -> Observation {
        let bytes = self
            .0
            .to_le_bytes()
            .into_iter()
            .chain(
                colours
                    .iter()
                    .enumerate()
                    .filter(|&(index, _)| self.0 & (1 << index) != 0)
                    .flat_map(|(_, &rgb)| (rgb & 0x7fff).to_le_bytes()),
            )
            .collect::<Vec<u8>>();
        Observation {
            field: field.into(),
            bytes,
        }
    }
}

#[cfg(test)]
mod tests;
