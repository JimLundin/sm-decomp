use super::{
    FLYBY_COLOURS, FrameRecord, MAP_SIDE, Observation, Outcome, Registers, TILES, affine_scroll,
    data_failure, offsets, words,
};
use crate::replay::played::cinematic::art::{AffineSample, PlaneRow};
use crate::replay::played::colours::visible::{self, Sample};

const MAP_WORDS: usize = 128 * 128;
const PATCH_WORDS: usize = 16;

pub(in crate::replay::played::ridley) struct Picture {
    cells: [u16; 8],
    colours: [Sample; 15],
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            cells: [0; 8],
            colours: [Sample::Unused; 15],
        }
    }
}

impl Picture {
    #[cfg(test)]
    pub(in crate::replay::played::ridley) fn complete_patches() -> Self {
        Self {
            cells: [u16::MAX; TILES.len()],
            ..Self::default()
        }
    }

    pub(in crate::replay::played::ridley) fn read(
        record: &FrameRecord,
        display: &Registers,
    ) -> Result<Self, Outcome> {
        if display.mode.is_mode7() {
            Self::read_affine(record, display)
        } else {
            Ok(Self::default())
        }
    }

    fn read_affine(record: &FrameRecord, display: &Registers) -> Result<Self, Outcome> {
        let mut picture = Self::default();
        let bad = || data_failure(Some(record.index), "Ridley flyby affine drawing");
        let page = record.vram.get(..MAP_WORDS).ok_or_else(bad)?;
        let offsets = offsets(affine_scroll(record)?, display.mode7.centre).map(i32::from);
        let &shown = display;
        let mode7 = shown.mode7;
        let settings = Registers {
            mode7: game::state::video::Mode7 {
                centre: mode7.centre.map(|v| (v << 3) >> 3),
                ..mode7
            },
            ..shown
        };
        let mut reached = [Sample::Unused; MAP_WORDS];
        for line in 1..=224 {
            let row = PlaneRow::with_offsets(&settings, line, offsets)?;
            picture.sample_line(&row, page, &mut reached)?;
        }
        picture.mark_patches(&reached, record.index)?;
        Ok(picture)
    }

    fn mark_patches(&mut self, reached: &[Sample; MAP_WORDS], cut: u64) -> Result<(), Outcome> {
        let bad = || data_failure(Some(cut), "Ridley flyby affine drawing");
        let masks = TILES
            .into_iter()
            .map(|range| reached.get(range).map(patch_mask))
            .collect::<Option<Vec<u16>>>()
            .ok_or_else(bad)?;
        self.cells = masks.try_into().ok().ok_or_else(bad)?;
        Ok(())
    }

    fn sample_line(
        &mut self,
        row: &PlaneRow,
        page: &[u16],
        reached: &mut [Sample; MAP_WORDS],
    ) -> Result<(), Outcome> {
        let side = usize::from(MAP_SIDE);
        let bad = || data_failure(None, "Ridley flyby affine drawing");
        for point in (0..256).filter_map(|column| row.point(column)) {
            let sample = AffineSample::fetch(page, side, point).ok_or_else(bad)?;
            let colour = usize::from(sample.index);
            *reached.get_mut(sample.cell).ok_or_else(bad)? = Sample::Fetched;
            self.mark_colour(colour);
        }
        Ok(())
    }

    fn mark_colour(&mut self, colour: usize) {
        if let Some(shown) = colour
            .checked_sub(FLYBY_COLOURS.start)
            .and_then(|offset| self.colours.get_mut(offset))
        {
            *shown = Sample::Fetched;
        }
    }

    pub(in crate::replay::played::ridley) fn tiles(
        &self,
        vram: &[u16],
    ) -> Result<Vec<Observation>, Outcome> {
        TILES
            .into_iter()
            .zip(self.cells)
            .enumerate()
            .map(|(index, (range, reached))| tile_observation(vram, index, range, reached))
            .collect()
    }

    pub(in crate::replay::played::ridley) fn colours(
        &self,
        cgram: &[u16],
    ) -> Result<Observation, Outcome> {
        let colours = cgram
            .get(FLYBY_COLOURS)
            .and_then(<[u16]>::as_array)
            .ok_or_else(|| data_failure(None, "Ridley flyby body colours"))?;
        Ok(words(
            "ridley.flyby.body.cgram",
            &visible::rgb(&self.colours, colours),
        ))
    }
}

#[cfg(test)]
mod tests;

fn tile_observation(
    vram: &[u16],
    index: usize,
    range: core::ops::Range<usize>,
    reached: u16,
) -> Result<Observation, Outcome> {
    let cells = vram
        .get(range)
        .ok_or_else(|| data_failure(None, "Ridley flyby tile publication"))?;
    Ok(Observation {
        field: format!("ridley.flyby.tiles.{index}"),
        bytes: cells
            .iter()
            .enumerate()
            .filter(|&(offset, _)| reached & (1 << offset) != 0)
            .map(|(_, &word)| low_byte(word))
            .collect(),
    })
}

fn patch_mask(cells: &[Sample]) -> u16 {
    cells
        .iter()
        .take(PATCH_WORDS)
        .enumerate()
        .filter(|&(_, &shown)| shown == Sample::Fetched)
        .fold(0, |mask, (offset, _)| mask | (1 << offset))
}

const fn low_byte(word: u16) -> u8 {
    let [low, _] = word.to_le_bytes();
    low
}
