use crate::state::video::{CgramWord, ColourWrite, FixedColour};
use render::{Colour, PALETTE_SLOTS, Palette};

#[must_use]
pub fn palette(palette: &Palette) -> [CgramWord; PALETTE_SLOTS] {
    palette.0.map(|colour| CgramWord(colour.bits()))
}

pub(crate) fn read_palette(
    words: &[crate::state::video::CgramWord; render::PALETTE_SLOTS],
) -> Option<render::Palette> {
    let mut palette = render::Palette([render::Colour::BLACK; render::PALETTE_SLOTS]);
    for (colour, word) in palette.0.iter_mut().zip(words) {
        *colour = render::Colour::new(word.0)?;
    }
    Some(palette)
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
    let selects = writes
        .iter()
        .fold(0, |selects, write| selects | (write.0 & !INTENSITY));
    match selects {
        0 => Ok(None),
        ALL_COMPONENTS => Ok(Some(colour(
            writes.into_iter().fold(base, FixedColour::with),
        ))),
        _ => Err(PartialWrite),
    }
}

const INTENSITY: u8 = 0x1F;
const ALL_COMPONENTS: u8 = !INTENSITY;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_writes_set_every_component_or_none() {
        let writes = [ColourWrite(0x25), ColourWrite(0x4c), ColourWrite(0x91)];
        let grey = FixedColour {
            red: 2,
            green: 3,
            blue: 4,
        };
        let over_black = queued(FixedColour::default(), writes);
        assert_eq!(over_black, queued(grey, writes));
        assert_eq!(
            over_black,
            Ok(Some(colour(FixedColour {
                red: 5,
                green: 12,
                blue: 17
            })))
        );
        assert_eq!(queued(grey, [ColourWrite(0); 3]), Ok(None));
        let red_only = [ColourWrite(0x25), ColourWrite(0), ColourWrite(0)];
        assert_eq!(queued(grey, red_only), Err(PartialWrite));
    }
}
