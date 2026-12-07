use crate::replay::compare::Observation;
use crate::replay::data_failure;
use crate::replay::result::Outcome;
use rooms::doors::{ColourGroup, Palette};

const SCREEN_COLOURS: usize = 0xc000;
const GOAL_COLOURS: usize = 0xc200;

pub(super) fn palette(wram: &[u8]) -> Result<Palette, Outcome> {
    Ok(Palette {
        screen: colours(wram, SCREEN_COLOURS)?,
        goal: colours(wram, GOAL_COLOURS)?,
    })
}

pub(super) fn groups() -> [ColourGroup; rooms::doors::COLOURS] {
    std::array::from_fn(|index| match index {
        9 | 10 | 13 | 14 | 17..=19 | 29 => ColourGroup::Lit,
        20..=23 | 28 => ColourGroup::Icon,
        209 | 210 | 212 | 221 => ColourGroup::Timer,
        196 => ColourGroup::Visor,
        _ => ColourGroup::Other,
    })
}

fn colours(wram: &[u8], at: usize) -> Result<[render::Colour; rooms::doors::COLOURS], Outcome> {
    let bad = || data_failure(None, "played colours observation");
    let words = wram
        .get(at..)
        .and_then(|bank| bank.as_chunks::<2>().0.get(..rooms::doors::COLOURS))
        .ok_or_else(bad)?;
    let mut colours = [render::Colour::BLACK; rooms::doors::COLOURS];
    for (colour, word) in colours.iter_mut().zip(words) {
        *colour = render::Colour::new(u16::from_le_bytes(*word)).ok_or_else(bad)?;
    }
    Ok(colours)
}

pub(super) fn observations(palette: &Palette) -> [Observation; 2] {
    let bytes = |colours: &[render::Colour]| {
        colours
            .iter()
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect()
    };
    [
        Observation {
            field: "doors.colours.screen".into(),
            bytes: bytes(&palette.screen),
        },
        Observation {
            field: "doors.colours.goal".into(),
            bytes: bytes(&palette.goal),
        },
    ]
}
