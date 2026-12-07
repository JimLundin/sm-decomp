use crate::replay::compare::Observation;
use crate::replay::data_failure;
use crate::replay::result::Outcome;
use render::Palettes;
use rooms::doors::ColourGroup;

const SCREEN_COLOURS: usize = 0xc000;
const GOAL_COLOURS: usize = 0xc200;

pub(super) fn palette(wram: &[u8]) -> Result<Palettes, Outcome> {
    Ok(Palettes {
        current: render::Palette(colours(wram, SCREEN_COLOURS)?),
        target: render::Palette(colours(wram, GOAL_COLOURS)?),
    })
}

pub(super) fn groups() -> [ColourGroup; render::PALETTE_SLOTS] {
    std::array::from_fn(|index| match index {
        9 | 10 | 13 | 14 | 17..=19 | 29 => ColourGroup::Lit,
        20..=23 | 28 => ColourGroup::Icon,
        209 | 210 | 212 | 221 => ColourGroup::Timer,
        196 => ColourGroup::Visor,
        _ => ColourGroup::Other,
    })
}

fn colours(wram: &[u8], at: usize) -> Result<[render::Colour; render::PALETTE_SLOTS], Outcome> {
    let bad = || data_failure(None, "played colours observation");
    let words = wram
        .get(at..)
        .and_then(|bank| bank.as_chunks::<2>().0.get(..render::PALETTE_SLOTS))
        .ok_or_else(bad)?;
    let mut colours = [render::Colour::BLACK; render::PALETTE_SLOTS];
    for (colour, word) in colours.iter_mut().zip(words) {
        *colour = render::Colour::new(u16::from_le_bytes(*word)).ok_or_else(bad)?;
    }
    Ok(colours)
}

pub(super) fn observations(palette: &Palettes) -> [Observation; 2] {
    let bytes = |colours: &[render::Colour]| {
        colours
            .iter()
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect()
    };
    [
        Observation {
            field: "doors.colours.screen".into(),
            bytes: bytes(&palette.current.0),
        },
        Observation {
            field: "doors.colours.goal".into(),
            bytes: bytes(&palette.target.0),
        },
    ]
}
