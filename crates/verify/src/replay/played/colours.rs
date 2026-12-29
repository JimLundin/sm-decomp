pub(super) mod visible;

use crate::replay::data_failure;
use crate::replay::result::Outcome;
use render::Palettes;

use game::state::video::CgramWord;
use oracle_record::FrameRecord;

const SCREEN_COLOURS: usize = 0xc000;
const GOAL_COLOURS: usize = 0xc200;

pub(crate) fn palette(wram: &[u8]) -> Result<Palettes, Outcome> {
    Ok(Palettes {
        current: render::Palette(colours(wram, SCREEN_COLOURS)?),
        target: goal(wram)?,
    })
}

pub(super) fn goal(wram: &[u8]) -> Result<render::Palette, Outcome> {
    Ok(render::Palette(colours(wram, GOAL_COLOURS)?))
}

fn colours(wram: &[u8], at: usize) -> Result<[render::Colour; render::PALETTE_SLOTS], Outcome> {
    fn bad() -> Outcome {
        data_failure(None, "played colours observation")
    }
    let (pairs, _) = wram
        .get(at..)
        .map(|bank| bank.as_chunks::<2>())
        .ok_or_else(bad)?;
    let words = pairs.get(..render::PALETTE_SLOTS).ok_or_else(bad)?;
    let colours = words
        .iter()
        .map(|&word| render::Colour::new(u16::from_le_bytes(word)).ok_or_else(bad))
        .collect::<Result<Vec<render::Colour>, Outcome>>()?;
    colours.try_into().map_err(|_| bad())
}

const SPRITE_COLOURS: usize = 128;

pub(crate) const fn is_slot_shown(slot: usize) -> bool {
    !matches!(slot.checked_sub(SPRITE_COLOURS), Some(sprite) if sprite % render::ROW_COLOURS == 0)
}

pub(super) fn compare_publication(
    current: &FrameRecord,
    published: &[CgramWord; render::PALETTE_SLOTS],
    cut: u64,
) -> Result<(), Outcome> {
    let native = current.cgram.iter().copied();
    let actual = published.iter().map(|&CgramWord(word)| word);
    if current.cgram.len() == published.len() {
        Ok(())
    } else {
        Err(data_failure(Some(cut), "displayed room colours"))
    }?;
    if native
        .clone()
        .zip(actual.clone())
        .enumerate()
        .all(|(slot, (a, b))| !is_slot_shown(slot) || a & 0x7fff == b & 0x7fff)
    {
        Ok(())
    } else {
        let seen = visible::shown(current)?;
        if visible::rgb(&seen, native).eq(visible::rgb(&seen, actual)) {
            Ok(())
        } else {
            Err(Outcome::Difference {
                cut,
                field: "doors.colours.published".into(),
            })
        }
    }
}
