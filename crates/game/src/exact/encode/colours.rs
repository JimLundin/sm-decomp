use crate::state::video::{CgramWord, ColourCoverage, ColourWrite, FixedColour, Video};
use render::{Colour, PALETTE_SLOTS, Palette};

#[must_use]
pub fn palette(&Palette(colours): &Palette) -> [CgramWord; PALETTE_SLOTS] {
    colours.map(|colour| CgramWord(colour.bits()))
}

pub(crate) fn stage_palette(
    video: &mut Video,
    super::staged::Staged {
        prepared,
        published,
    }: super::staged::Staged<&Palette, Option<&Palette>>,
) {
    video.batch.stage_cgram(&palette(prepared));
    if let Some(visible) = published {
        video.memory.show_colours(palette(visible));
    }
}

#[must_use]
pub fn read_palette(words: &[CgramWord; PALETTE_SLOTS]) -> Option<Palette> {
    let colours: Vec<Colour> = words
        .iter()
        .map(|&CgramWord(bits)| Colour::new(bits))
        .collect::<Option<Vec<Colour>>>()?;
    Some(Palette(colours.try_into().ok()?))
}

#[must_use]
pub fn colour(fixed: FixedColour) -> Colour {
    Colour::from_channels([fixed.red, fixed.green, fixed.blue].map(u16::from))
}

#[must_use]
pub fn fixed(colour: Colour) -> FixedColour {
    let [red, green, blue] = colour.channels().map(|channel| channel.to_le_bytes()[0]);
    FixedColour { red, green, blue }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourWriteFault {
    Partial,
}

pub fn queued(
    base: FixedColour,
    writes: [ColourWrite; 3],
) -> Result<Option<Colour>, ColourWriteFault> {
    match ColourWrite::coverage(writes) {
        ColourCoverage::None => Ok(None),
        ColourCoverage::All => Ok(Some(colour(
            writes.into_iter().fold(base, FixedColour::with),
        ))),
        ColourCoverage::Partial => Err(ColourWriteFault::Partial),
    }
}

#[cfg(test)]
mod tests;
