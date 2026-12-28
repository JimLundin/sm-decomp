use crate::state::video::{CgramWord, ColourCoverage, ColourWrite, FixedColour};
use render::{Colour, PALETTE_SLOTS, Palette};

#[must_use]
pub fn palette(&Palette(colours): &Palette) -> [CgramWord; PALETTE_SLOTS] {
    colours.map(|colour| CgramWord(colour.bits()))
}

pub(crate) fn read_palette(words: &[CgramWord; PALETTE_SLOTS]) -> Option<Palette> {
    let mut colours = [Colour::BLACK; PALETTE_SLOTS];
    for (colour, &CgramWord(bits)) in colours.iter_mut().zip(words) {
        *colour = Colour::new(bits)?;
    }
    Some(Palette(colours))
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
pub struct PartialWrite;

pub fn queued(base: FixedColour, writes: [ColourWrite; 3]) -> Result<Option<Colour>, PartialWrite> {
    match ColourWrite::coverage(writes) {
        ColourCoverage::None => Ok(None),
        ColourCoverage::All => Ok(Some(colour(
            writes.into_iter().fold(base, FixedColour::with),
        ))),
        ColourCoverage::Partial => Err(PartialWrite),
    }
}

#[cfg(test)]
mod tests;
