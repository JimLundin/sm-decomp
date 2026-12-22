use super::{
    FLYBY_COLOURS, FrameRecord, MAP_SIDE, Observation, Outcome, Registers, TILES, affine_scroll,
    data_failure, offsets, words,
};
use crate::replay::played::cinematic::art::PlaneRow;
use crate::replay::played::colours::visible::{self, Sample};

const MAP_WORDS: usize = 128 * 128;
const PATCH_WORDS: usize = 16;

#[derive(Default)]
pub(in crate::replay::played::ridley) struct Picture {
    cells: [u16; TILES.len()],
    colours: [Sample; 15],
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
        let mut picture = Self::default();
        if !display.mode.is_mode7() {
            return Ok(picture);
        }

        let bad = || data_failure(Some(record.index), "Ridley flyby affine drawing");
        let page = record.vram.get(..MAP_WORDS).ok_or_else(bad)?;
        let offsets = offsets(affine_scroll(record)?, display.mode7.centre).map(i32::from);
        let mut settings = *display;
        settings.mode7.centre = settings.mode7.centre.map(|v| (v << 3) >> 3);
        let mut reached = [Sample::Unused; MAP_WORDS];
        for line in 1..=224 {
            let row = PlaneRow::with_offsets(&settings, line, offsets)?;
            picture.sample_line(&row, page, &mut reached)?;
        }
        for (selection, (start, count)) in picture.cells.iter_mut().zip(TILES) {
            let cells = reached
                .get(start..start.strict_add(count))
                .ok_or_else(bad)?;
            *selection = (0..PATCH_WORDS)
                .zip(cells)
                .filter(|&(_, shown)| *shown == Sample::Fetched)
                .fold(0, |mask, (offset, _)| mask | (1 << offset));
        }
        Ok(picture)
    }

    fn sample_line(
        &mut self,
        row: &PlaneRow,
        page: &[u16],
        reached: &mut [Sample; MAP_WORDS],
    ) -> Result<(), Outcome> {
        let side = usize::from(MAP_SIDE);
        let bad = || data_failure(None, "Ridley flyby affine drawing");
        for [x, y] in (0..256).filter_map(|column| row.point(column)) {
            let cell = (y / 8).strict_mul(side).strict_add(x / 8);
            let tile = usize::from(page.get(cell).ok_or_else(bad)?.to_le_bytes()[0]);
            let texel = tile
                .strict_mul(64)
                .strict_add((y % 8).strict_mul(8))
                .strict_add(x % 8);
            let colour = usize::from(page.get(texel).ok_or_else(bad)?.to_le_bytes()[1]);
            *reached.get_mut(cell).ok_or_else(bad)? = Sample::Fetched;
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
            .map(|(index, ((start, count), reached))| {
                let cells = vram
                    .get(start..start.strict_add(count))
                    .ok_or_else(|| data_failure(None, "Ridley flyby tile publication"))?;
                Ok(Observation {
                    field: format!("ridley.flyby.tiles.{index}"),
                    bytes: cells
                        .iter()
                        .enumerate()
                        .filter(|&(offset, _)| reached & (1 << offset) != 0)
                        .map(|(_, word)| word.to_le_bytes()[0])
                        .collect(),
                })
            })
            .collect()
    }

    pub(in crate::replay::played::ridley) fn colours(
        &self,
        cgram: &[u16],
    ) -> Result<Observation, Outcome> {
        let colours = cgram
            .get(FLYBY_COLOURS)
            .ok_or_else(|| data_failure(None, "Ridley flyby body colours"))?;
        Ok(words(
            "ridley.flyby.body.cgram",
            visible::rgb(&self.colours, colours.iter().copied()),
        ))
    }
}

#[cfg(test)]
mod tests;
