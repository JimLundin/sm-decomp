use actors::vent::program::{VentPicture, VentPrograms};
use actors::vent::puff::{PuffFigure, VentFacing};
use actors::vent::{FirstPuffWait, Vent, VentPhase};
use core::num::Wrapping;
use types::program::Frames;
use types::{Hit, Pair};

use crate::replay::{compare::Observation, data_failure, result::Outcome};
use crate::source::{self, SlotField};

const SPECIES: u16 = 0xe1ff;

pub(crate) fn slots(wram: &[u8]) -> Result<Vec<u16>, Outcome> {
    (0..32)
        .filter_map(|slot| {
            match source::ENEMY_DATA
                .word(source::ENEMY_SPECIES, slot)
                .and_then(|field| field.read(wram))
            {
                Ok(SPECIES) => Some(Ok(slot)),
                Ok(_) => None,
                Err(_) => Some(Err(data_failure(None, "steam vent slot"))),
            }
        })
        .collect()
}

pub(crate) fn decode(wram: &[u8], programs: &VentPrograms) -> Result<Vec<Vent>, Outcome> {
    decode_vents(wram, Place::Ceres, programs)
}

#[cfg(test)]
pub(crate) fn decode_shaft(wram: &[u8], programs: &VentPrograms) -> Result<Vec<Vent>, Outcome> {
    decode_vents(wram, Place::TurningShaft, programs)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Ceres,
    TurningShaft,
}

#[derive(Clone, Copy, serde::Serialize)]
enum Picture {
    Placed(FirstPuffWait),
    Waiting(FirstPuffWait),
    Puff(usize, PuffFigure, Frames),
    Rest(Frames),
}

#[derive(serde::Serialize)]
struct Reading {
    facing: VentFacing,
    position: Pair<types::Px>,
    picture: Picture,
}

impl Reading {
    const fn puff(&self) -> Option<PuffFigure> {
        if let Picture::Puff(_, figure, _) = self.picture {
            Some(figure)
        } else {
            None
        }
    }

    fn restore(self, programs: &VentPrograms) -> Result<Vent, Outcome> {
        let program = &programs[self.facing];
        let invalid = || data_failure(None, "steam vent show");
        let phase = match self.picture {
            Picture::Placed(wait) => VentPhase::Placed(wait),
            Picture::Waiting(wait) => VentPhase::AwaitingFirstPuff(wait),
            Picture::Puff(row, _, hold) => {
                VentPhase::Playing(program.puff_cursor(row, hold).ok_or_else(invalid)?)
            }
            Picture::Rest(hold) => {
                VentPhase::Playing(program.rest_cursor(hold).ok_or_else(invalid)?)
            }
        };
        let vent = Vent {
            facing: self.facing,
            position: self.position,
            phase,
        };
        if vent.shown_puff_figure(programs) != self.puff() {
            return Err(invalid());
        }
        Ok(vent)
    }
}

fn decode_vents(wram: &[u8], place: Place, programs: &VentPrograms) -> Result<Vec<Vent>, Outcome> {
    slots(wram)?
        .into_iter()
        .map(|slot| read_vent(wram, slot, place)?.restore(programs))
        .collect()
}

fn read_vent(wram: &[u8], slot: u16, place: Place) -> Result<Reading, Outcome> {
    let bad = || data_failure(None, "steam vent encoding");
    let read = |field: SlotField| {
        source::ENEMY_DATA
            .word(field, slot)
            .and_then(|field| field.read(wram))
            .map_err(|_| bad())
    };
    let (facing, list, first_figure): (_, u16, u16) = match read(source::ENEMY_PARAMETER_1)? {
        0 => (VentFacing::Up, 0xf04d, 0xf142),
        1 => (VentFacing::Left, 0xf081, 0xf188),
        2 => (VentFacing::Down, 0xf0b5, 0xf1ce),
        3 => (VentFacing::Right, 0xf0e9, 0xf214),
        4 if place == Place::TurningShaft => (VentFacing::Left, 0xf081, 0xf188),
        5 if place == Place::TurningShaft => (VentFacing::Right, 0xf0e9, 0xf214),
        4 | 5 => {
            return Err(Outcome::Unsupported {
                cut: None,
                dependency: "steam vents on the turning shaft".into(),
            });
        }
        _ => return Err(bad()),
    };
    let instruction = read(source::ENEMY_INSTRUCTION)?;
    let figure = read(source::ENEMY_SPRITEMAP)?;
    let wait = || {
        let wait = u8::try_from(read(source::ENEMY_AI_VARIABLES[3])?).map_err(|_| bad())?;
        FirstPuffWait::new(wait).ok_or_else(bad)
    };
    let hold = || Frames::new(read(source::ENEMY_INSTRUCTION_TIMER)?).ok_or_else(bad);
    let picture = match instruction.checked_sub(list) {
        Some(0) if figure == 0x804f => Picture::Placed(wait()?),
        Some(6) => Picture::Waiting(wait()?),
        Some(0x12) if figure == first_figure => Picture::Rest(hold()?),
        Some(offset @ 0x18..=0x30) if offset.is_multiple_of(4) => {
            let row = usize::from(offset.wrapping_sub(0x14) / 4);
            Picture::Puff(
                row,
                puff_figure(figure, first_figure).ok_or_else(bad)?,
                hold()?,
            )
        }
        _ => return Err(bad()),
    };
    let visible = matches!(picture, Picture::Placed(_) | Picture::Puff(..));
    if (read(source::ENEMY_PROPERTIES)? & 0x0500 == 0) != visible {
        return Err(bad());
    }
    Ok(Reading {
        facing,
        position: Pair {
            x: Wrapping(read(source::ENEMY_X_POS)?),
            y: Wrapping(read(source::ENEMY_Y_POS)?),
        },
        picture,
    })
}

fn puff_figure(figure: u16, first_figure: u16) -> Option<PuffFigure> {
    let offset = figure.checked_sub(first_figure)?;
    if !offset.is_multiple_of(10) {
        return None;
    }
    let index = u8::try_from((offset / 10).saturating_add(1)).ok()?;
    PuffFigure::new(index)
}

pub(crate) fn expected(wram: &[u8]) -> Result<Observation, Outcome> {
    state(
        slots(wram)?
            .into_iter()
            .map(|slot| read_vent(wram, slot, Place::TurningShaft)),
    )
}

pub(crate) fn station(
    station: &game::production::played::station::State,
    programs: &VentPrograms,
) -> Result<Observation, Outcome> {
    state(station.actors.vents().map(|vent| {
        let picture = match vent.phase {
            VentPhase::Placed(wait) => Picture::Placed(wait),
            VentPhase::AwaitingFirstPuff(wait) => Picture::Waiting(wait),
            VentPhase::Playing(cursor) => match programs[vent.facing]
                .picture(cursor)
                .ok_or_else(|| data_failure(None, "invalid steam cursor"))?
            {
                VentPicture::Puff { row, figure, hold } => Picture::Puff(row, figure, hold),
                VentPicture::Rest { hold } => Picture::Rest(hold),
            },
        };
        Ok(Reading {
            facing: vent.facing,
            position: vent.position,
            picture,
        })
    }))
}

fn state(vents: impl Iterator<Item = Result<Reading, Outcome>>) -> Result<Observation, Outcome> {
    let readings = vents.collect::<Result<Vec<_>, _>>()?;
    Observation::encoded("steam.vents", &readings)
}

pub(crate) fn expected_hit(previous: &[u8], current: &[u8]) -> Result<Observation, Outcome> {
    super::contact::expected("steam.hit", previous, current)
}

pub(crate) fn actual_hit(hit: Option<Hit>) -> Result<Observation, Outcome> {
    super::contact::actual("steam.hit", hit)
}

pub(crate) mod mounted_picture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_vent_art_preserves_the_show_number_and_full_hold() {
        let observed = |row, hold| {
            let puff = Reading {
                facing: VentFacing::Right,
                position: Pair {
                    x: Wrapping(4),
                    y: Wrapping(7),
                },
                picture: Picture::Puff(
                    row,
                    PuffFigure::new(1).unwrap(),
                    Frames::new(hold).unwrap(),
                ),
            };
            state(std::iter::once(Ok(puff))).unwrap()
        };
        let held = observed(1, 300);
        assert_ne!(held, observed(2, 300));
        assert_ne!(held, observed(1, 44));
    }
}
