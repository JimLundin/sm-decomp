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
    (0..32).filter_map(|slot| vent_slot(wram, slot)).collect()
}

fn vent_slot(wram: &[u8], slot: u16) -> Option<Result<u16, Outcome>> {
    match source::ENEMY_DATA
        .word(source::ENEMY_SPECIES, slot)
        .and_then(|field| field.read(wram))
    {
        Ok(SPECIES) => Some(Ok(slot)),
        Ok(_) => None,
        Err(_) => Some(Err(data_failure(None, "steam vent slot"))),
    }
}

pub(super) struct SlottedVent {
    pub(super) slot: u16,
    pub(super) vent: Vent,
}

impl SlottedVent {
    fn read(wram: &[u8], slot: u16, programs: &VentPrograms) -> Result<Self, Outcome> {
        let vent = read_vent(wram, slot, Place::Ceres)?.restore(programs)?;
        Ok(Self { slot, vent })
    }
}

pub(super) fn decode_station(
    wram: &[u8],
    programs: &VentPrograms,
) -> Result<Vec<SlottedVent>, Outcome> {
    slots(wram)?
        .into_iter()
        .map(|slot| SlottedVent::read(wram, slot, programs))
        .collect()
}

#[cfg(test)]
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
    Puff {
        row: usize,
        figure: PuffFigure,
        hold: Frames,
    },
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
        match self.picture {
            Picture::Puff { figure, .. } => Some(figure),
            Picture::Placed(_) | Picture::Waiting(_) | Picture::Rest(_) => None,
        }
    }

    fn restore(self, programs: &VentPrograms) -> Result<Vent, Outcome> {
        let program = programs.for_facing(self.facing);
        let invalid = || data_failure(None, "steam vent show");
        let phase = match self.picture {
            Picture::Placed(wait) => VentPhase::Placed(wait),
            Picture::Waiting(wait) => VentPhase::AwaitingFirstPuff(wait),
            Picture::Puff { row, hold, .. } => {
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
        if vent.shown_puff_figure(programs) == self.puff() {
            Ok(vent)
        } else {
            Err(invalid())
        }
    }
}

#[cfg(test)]
fn decode_vents(wram: &[u8], place: Place, programs: &VentPrograms) -> Result<Vec<Vent>, Outcome> {
    slots(wram)?
        .into_iter()
        .map(|slot| read_vent(wram, slot, place)?.restore(programs))
        .collect()
}

struct VentEncoding {
    facing: VentFacing,
    list: u16,
    first_figure: u16,
}

impl VentEncoding {
    const UP: Self = Self {
        facing: VentFacing::Up,
        list: 0xf04d,
        first_figure: 0xf142,
    };
    const DOWN: Self = Self {
        facing: VentFacing::Down,
        list: 0xf0b5,
        first_figure: 0xf1ce,
    };
    const LEFT: Self = Self {
        facing: VentFacing::Left,
        list: 0xf081,
        first_figure: 0xf188,
    };
    const RIGHT: Self = Self {
        facing: VentFacing::Right,
        list: 0xf0e9,
        first_figure: 0xf214,
    };
}

fn vent_failure() -> Outcome {
    data_failure(None, "steam vent encoding")
}

fn vent_word(wram: &[u8], slot: u16, field: SlotField) -> Result<u16, Outcome> {
    source::ENEMY_DATA
        .word(field, slot)
        .and_then(|descriptor| descriptor.read(wram))
        .map_err(|_| vent_failure())
}

fn first_wait(wram: &[u8], slot: u16) -> Result<FirstPuffWait, Outcome> {
    let [_, _, _, wait_field, ..] = source::ENEMY_AI_VARIABLES;
    let wait = u8::try_from(vent_word(wram, slot, wait_field)?).map_err(|_| vent_failure())?;
    FirstPuffWait::new(wait).ok_or_else(vent_failure)
}

fn puff_hold(wram: &[u8], slot: u16) -> Result<Frames, Outcome> {
    Frames::new(vent_word(wram, slot, source::ENEMY_INSTRUCTION_TIMER)?).ok_or_else(vent_failure)
}

const fn is_visible(picture: &Picture) -> bool {
    matches!(picture, Picture::Placed(_) | Picture::Puff { .. })
}

fn read_vent(wram: &[u8], slot: u16, place: Place) -> Result<Reading, Outcome> {
    let read = |field: SlotField| vent_word(wram, slot, field);
    let VentEncoding {
        facing,
        list,
        first_figure,
    } = vent_encoding(read(source::ENEMY_PARAMETER_1)?, place)?;
    let picture = vent_picture(wram, slot, list, first_figure)?;
    if (read(source::ENEMY_PROPERTIES)? & 0x0500 == 0) == is_visible(&picture) {
        Ok(Reading {
            facing,
            position: Pair {
                x: Wrapping(read(source::ENEMY_X_POS)?),
                y: Wrapping(read(source::ENEMY_Y_POS)?),
            },
            picture,
        })
    } else {
        Err(vent_failure())
    }
}

fn vent_encoding(parameter: u16, place: Place) -> Result<VentEncoding, Outcome> {
    match (parameter, place) {
        (0, _) => Ok(VentEncoding::UP),
        (1, _) | (4, Place::TurningShaft) => Ok(VentEncoding::LEFT),
        (2, _) => Ok(VentEncoding::DOWN),
        (3, _) | (5, Place::TurningShaft) => Ok(VentEncoding::RIGHT),
        (4 | 5, _) => Err(Outcome::Unsupported {
            cut: None,
            dependency: "steam vents on the turning shaft".into(),
        }),
        _ => Err(vent_failure()),
    }
}

fn vent_picture(wram: &[u8], slot: u16, list: u16, first_figure: u16) -> Result<Picture, Outcome> {
    let instruction = vent_word(wram, slot, source::ENEMY_INSTRUCTION)?;
    let figure = vent_word(wram, slot, source::ENEMY_SPRITEMAP)?;
    match (instruction.checked_sub(list), figure) {
        (Some(0), 0x804f) => Ok(Picture::Placed(first_wait(wram, slot)?)),
        (Some(6), _) => Ok(Picture::Waiting(first_wait(wram, slot)?)),
        (Some(0x12), current) if current == first_figure => {
            Ok(Picture::Rest(puff_hold(wram, slot)?))
        }
        (Some(offset @ 0x18..=0x30), _) if offset % 4 == 0 => {
            let row = usize::from(offset.wrapping_sub(0x14) / 4);
            Ok(Picture::Puff {
                row,
                figure: puff_figure(figure, first_figure).ok_or_else(vent_failure)?,
                hold: puff_hold(wram, slot)?,
            })
        }
        _ => Err(vent_failure()),
    }
}

fn puff_figure(figure: u16, first_figure: u16) -> Option<PuffFigure> {
    let offset = figure.checked_sub(first_figure)?;
    if offset.is_multiple_of(10) {
        let index = u8::try_from((offset / 10).saturating_add(1)).ok()?;
        PuffFigure::new(index)
    } else {
        None
    }
}

pub(crate) fn expected(wram: &[u8]) -> Result<Observation, Outcome> {
    let readings = slots(wram)?
        .into_iter()
        .map(|slot| read_vent(wram, slot, Place::TurningShaft))
        .collect::<Result<Vec<Reading>, Outcome>>()?;
    state(&readings)
}

pub(crate) fn station(
    station: &game::production::played::station::State,
    programs: &VentPrograms,
) -> Result<Observation, Outcome> {
    let readings = station
        .actors
        .vents()
        .into_iter()
        .map(|vent| vent_reading(programs, vent))
        .collect::<Result<Vec<Reading>, Outcome>>()?;
    state(&readings)
}

fn vent_reading(programs: &VentPrograms, vent: &Vent) -> Result<Reading, Outcome> {
    let picture = match vent.phase {
        VentPhase::Placed(wait) => Picture::Placed(wait),
        VentPhase::AwaitingFirstPuff(wait) => Picture::Waiting(wait),
        VentPhase::Playing(cursor) => match programs
            .for_facing(vent.facing)
            .picture(cursor)
            .ok_or_else(|| data_failure(None, "invalid steam cursor"))?
        {
            VentPicture::Puff { row, figure, hold } => Picture::Puff { row, figure, hold },
            VentPicture::Rest { hold } => Picture::Rest(hold),
        },
    };
    Ok(Reading {
        facing: vent.facing,
        position: vent.position,
        picture,
    })
}

fn state(readings: &[Reading]) -> Result<Observation, Outcome> {
    Observation::encoded("steam.vents", readings)
}

pub(crate) fn expected_hit(previous: &[u8], current: &[u8]) -> Result<Observation, Outcome> {
    super::contact::expected("steam.hit", previous, current)
}

pub(crate) fn actual_hit(hit: Option<Hit>) -> Result<Observation, Outcome> {
    super::contact::actual("steam.hit", hit)
}

pub(crate) mod mounted_picture;

#[cfg(test)]
mod tests;
