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

/// The palette's first sprite colour: sprite set `n` is palette row `8 + n`.
const SPRITE_COLOURS: usize = 128;

/// The colours compared: every one but each sprite set's first, which a sprite never shows
/// (LEGACY's "Sprite colours: each set's first colour").
pub(super) fn observations(palette: &Palettes) -> [Observation; 2] {
    compared(palette, false)
}

/// The colours compared at a cut inside the original's contents work: the target's sprite sets
/// the species, the families and her suit lay are part-way there, so only the beam's, the
/// flashing and the common sets of the sprite target are compared (LEGACY's "a room's actors
/// placed whole").
pub(super) fn observations_inside_contents(palette: &Palettes) -> [Observation; 2] {
    compared(palette, true)
}

fn compared(palette: &Palettes, inside_contents: bool) -> [Observation; 2] {
    use data::assets::actors::SpriteRow;
    let laid_first = [SpriteRow::BEAM, SpriteRow::FLASH, SpriteRow::COMMON];
    let seen = |slot: usize, target: bool| {
        let Some(sprite) = slot.checked_sub(SPRITE_COLOURS) else {
            return true;
        };
        let set = sprite / render::ROW_COLOURS;
        let first = sprite % render::ROW_COLOURS == 0;
        let part_way = target
            && inside_contents
            && !laid_first.iter().any(|row| usize::from(row.get()) == set);
        !first && !part_way
    };
    let bytes = |colours: &[render::Colour], target: bool| {
        colours
            .iter()
            .enumerate()
            .filter(|&(slot, _)| seen(slot, target))
            .flat_map(|(_, colour)| colour.bits().to_le_bytes())
            .collect()
    };
    [
        Observation {
            field: "doors.colours.screen".into(),
            bytes: bytes(&palette.current.0, false),
        },
        Observation {
            field: "doors.colours.goal".into(),
            bytes: bytes(&palette.target.0, true),
        },
    ]
}
