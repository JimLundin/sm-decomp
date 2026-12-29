use super::{compare::Observation, data_failure, result::Outcome};
use crate::source::WramWord;
use actors::shaft::look::AlternatingLook;
use actors::shaft::pad::wait::PadWait;
use actors::shaft::pad::{Cover, Pad, PadAndCover, PadProgram};
use actors::shaft::picture::ElevatorAtStart;
use core::num::Wrapping;
use types::Pair;
use types::program::{At, Cursor, Frames, StepIndex};

const SLOTS: core::ops::RangeInclusive<u16> = 0..=0x22;
const ID: u16 = 0x1997;
const TIMER: u16 = 0x1aff;
const X: u16 = 0x1a4b;
const Y: u16 = 0x1a93;
const INSTRUCTION: u16 = 0x1b47;
const HOLD: u16 = 0x1b8f;
const SPRITEMAP: u16 = 0x1b6b;
const PAD: u16 = 0xa387;
const COVER: u16 = 0xa395;
const NO_SPRITEMAP: u16 = 0x8000;
const FIRST_LOOK: u16 = 0xb1ba;
const SECOND_LOOK: u16 = 0xb1d0;

const SAMUS_NEW_STATE_HANDLER: u16 = 0x0a44;
const HELD_HANDLER: u16 = 0xe8dc;

fn word(wram: &[u8], offset: u16) -> Result<u16, Outcome> {
    WramWord {
        name: "Ceres shaft observation",
        offset,
    }
    .read(wram)
    .map_err(|_| data_failure(None, "Ceres shaft observation"))
}

fn unsupported(dependency: &str) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: dependency.to_owned(),
    }
}

fn slot(wram: &[u8], header: u16) -> Result<Option<u16>, Outcome> {
    SLOTS
        .step_by(2)
        .map(|slot| header_at(wram, slot, header))
        .find_map(Result::transpose)
        .transpose()
}

fn header_at(wram: &[u8], slot: u16, header: u16) -> Result<Option<u16>, Outcome> {
    if word(wram, ID.wrapping_add(slot))? == header {
        Ok(Some(slot))
    } else {
        Ok(None)
    }
}

fn position(wram: &[u8], slot: u16) -> Result<Pair<types::Px>, Outcome> {
    Ok(Pair {
        x: Wrapping(word(wram, X.wrapping_add(slot))?),
        y: Wrapping(word(wram, Y.wrapping_add(slot))?),
    })
}

#[derive(serde::Serialize)]
struct RecordedPad {
    pad: Pad,
    look: Option<AlternatingLook>,
}

fn pad(wram: &[u8], slot: u16) -> Result<RecordedPad, Outcome> {
    let wait = PadWait::new(word(wram, TIMER.wrapping_add(slot))?)
        .ok_or_else(|| unsupported("Ceres pad's wait past the longest"))?;
    let at = match word(wram, INSTRUCTION.wrapping_add(slot))? {
        0xa28d => Ok(At::Before(StepIndex(0))),
        0xa291 => Ok(At::On(StepIndex(0))),
        0xa295 => Ok(At::On(StepIndex(1))),
        _ => Err(unsupported("Ceres pad's instruction")),
    }?;
    let look = match word(wram, SPRITEMAP.wrapping_add(slot))? {
        NO_SPRITEMAP => Ok(None),
        FIRST_LOOK => Ok(Some(AlternatingLook::First)),
        SECOND_LOOK => Ok(Some(AlternatingLook::Second)),
        _ => Err(unsupported("Ceres pad's picture")),
    }?;
    if matches!(at, At::On(_)) == look.is_some() {
        let hold = Frames::new(word(wram, HOLD.wrapping_add(slot))?)
            .ok_or_else(|| unsupported("Ceres pad's picture hold"))?;
        Ok(RecordedPad {
            pad: Pad {
                wait,
                position: position(wram, slot)?,
                cursor: Cursor {
                    at,
                    hold,
                    counter: None,
                },
            },
            look,
        })
    } else {
        Err(unsupported("Ceres pad's instruction and look"))
    }
}

pub(crate) fn pad_and_cover(wram: &[u8], program: &PadProgram) -> Result<PadAndCover, Outcome> {
    let ShaftReading { state, look } = read(wram, ElevatorAtStart::Unlocked)?;
    if !state.is_admitted_by(program) || shown(&state, program) != look {
        Err(unsupported("Ceres pad's imported picture"))
    } else {
        Ok(state)
    }
}

struct ShaftReading {
    state: PadAndCover,
    look: Option<AlternatingLook>,
}

fn read(wram: &[u8], elevator: ElevatorAtStart) -> Result<ShaftReading, Outcome> {
    let recorded_pad = slot(wram, PAD)?.map(|slot| pad(wram, slot)).transpose()?;
    let cover = slot(wram, COVER)?
        .map(|slot| position(wram, slot).map(|position| Cover { position }))
        .transpose()?;
    if (word(wram, SAMUS_NEW_STATE_HANDLER)? == HELD_HANDLER)
        == (recorded_pad.is_some() || elevator.is_locked())
    {
        Ok(ShaftReading {
            look: recorded_pad.as_ref().and_then(|reading| reading.look),
            state: PadAndCover {
                pad: recorded_pad.map(|reading| reading.pad),
                cover,
            },
        })
    } else {
        Err(unsupported(
            "her lock without the Ceres pad, or the pad without her lock",
        ))
    }
}

pub(crate) fn expected(
    wram: &[u8],
    elevator: ElevatorAtStart,
) -> Result<[Observation; 2], Outcome> {
    let ShaftReading { state, look } = read(wram, elevator)?;
    observations(&state, look)
}

fn shown(state: &PadAndCover, program: &PadProgram) -> Option<AlternatingLook> {
    state
        .pad
        .and_then(|pad| pad.figure(program))
        .map(|figure| figure.look)
}

pub(crate) fn actual(
    state: &PadAndCover,
    program: &PadProgram,
) -> Result<[Observation; 2], Outcome> {
    if state.is_admitted_by(program) {
        observations(state, shown(state, program))
    } else {
        Err(unsupported("Ceres pad cursor"))
    }
}

fn observations(
    state: &PadAndCover,
    look: Option<AlternatingLook>,
) -> Result<[Observation; 2], Outcome> {
    let picture = state.pad.map(|pad| RecordedPad { pad, look });
    Ok([
        Observation::encoded("shaft.pad", &picture)?,
        Observation::encoded("shaft.cover", &state.cover)?,
    ])
}

#[cfg(test)]
mod tests;
