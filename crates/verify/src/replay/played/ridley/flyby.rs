mod native;

use super::super::played;
use crate::replay::{compare::Observation, data_failure, result::Outcome};
use actors::bosses::ridley::flyby::{GetawayEffects, GetawayView};
use actors::bosses::ridley::getaway::progress::{FlybyBabyBeat, FlybyWingBeat, GetawayState};
use actors::bosses::ridley::phase::RidleyPhase;
use game::state::video::{Registers, Video};
use oracle_record::FrameRecord;

pub(crate) use self::native::expected;

pub(crate) fn admit(video: &mut Video, seed: &FrameRecord) -> Result<(), Outcome> {
    native::seed_tiles(&mut video.memory.vram, seed)?;
    let physical = crate::ppu::registers(&seed.ppu);
    for registers in [&mut video.committed, &mut video.published] {
        registers.mode = physical.mode;
        registers.mode7 = physical.mode7;
        registers.scroll[0] = physical.scroll[0];
    }
    Ok(())
}

pub(crate) fn actual(
    room: &played::State,
    video: &Video,
    effects: GetawayEffects,
) -> Result<Vec<Observation>, Outcome> {
    let bad = || data_failure(None, "Ridley flyby publication");
    let RidleyPhase::Getaway(state) = room.station.actors.last_ridley().ok_or_else(bad)?.phase
    else {
        return Err(bad());
    };
    let mut fields = native::owned(owned(state));
    let prepared = &video.batch.registers;
    fields.extend(native::geometry(
        u16::from(prepared.mode.0),
        u16::from(prepared.mode7.select.0),
        scroll(prepared).map(u16::cast_signed),
        matrix_and_pivot(prepared),
    ));
    fields.extend(published(video)?);
    if let GetawayView::Flyby { zoom, .. } = effects.view {
        let shades = room.palette.current.0.get(81..96).ok_or_else(bad)?;
        let cgram = video.memory.cgram.get(81..96).ok_or_else(bad)?;
        fields.push(Observation::quantity(
            "ridley.flyby.zoom",
            i64::from(zoom.units()),
        ));
        fields.push(native::words(
            "ridley.flyby.body.current",
            shades.iter().map(|colour| colour.bits()),
        ));
        fields.push(native::words(
            "ridley.flyby.body.cgram",
            cgram.iter().map(|word| word.0),
        ));
    }
    fields.push(Observation::quantity(
        "ridley.flyby.sound",
        i64::from(effects.sound.is_some()),
    ));
    fields.push(Observation::quantity(
        "ridley.flyby.push",
        i64::from(effects.push.is_some()),
    ));
    Ok(fields)
}

pub(crate) fn published(video: &Video) -> Result<Vec<Observation>, Outcome> {
    let registers = &video.published;
    let mut fields = Vec::from(native::physical(
        registers.mode.0,
        registers.mode7.select.0,
        scroll(registers),
        matrix_and_pivot(registers),
    ));
    fields.extend(native::tile_fields(&video.memory.vram)?);
    Ok(fields)
}

pub(crate) fn origin(room: &played::State, video: &Video) -> Result<Vec<Observation>, Outcome> {
    let mut fields = published(video)?;
    if let Some(RidleyPhase::Getaway(state)) =
        room.station.actors.last_ridley().map(|ridley| ridley.phase)
    {
        fields.extend(native::owned(owned(state)));
    }
    Ok(fields)
}

const fn scroll(registers: &Registers) -> [u16; 2] {
    let [front, ..] = registers.scroll;
    [front.x, front.y]
}

const fn matrix_and_pivot(registers: &Registers) -> [i16; 6] {
    let [aa, bb, cc, dd] = registers.mode7.matrix;
    let [pivot_x, pivot_y] = registers.mode7.centre;
    [aa, bb, cc, dd, pivot_x, pivot_y]
}

fn owned(state: GetawayState) -> native::State {
    let beats = |beats: actors::bosses::ridley::getaway::progress::FlybyBeats| {
        let baby = match beats.baby {
            FlybyBabyBeat::First => 0,
            FlybyBabyBeat::ToThird => 1,
            FlybyBabyBeat::Third => 2,
            FlybyBabyBeat::ToFirst => 3,
        };
        let wings = match beats.wings {
            FlybyWingBeat::First => 0,
            FlybyWingBeat::Second => 1,
        };
        (baby, wings)
    };
    match state {
        GetawayState::GetawayReady(state) => {
            let (baby, wings) = beats(state);
            native::State::Ready { baby, wings }
        }
        GetawayState::FlyingPast(state) => {
            let (baby, wings) = beats(state.beats);
            native::State::Flying {
                shown: u16::try_from(state.shown.get()).unwrap_or(u16::MAX),
                scroll: [state.scroll.x, state.scroll.y],
                turn: state.turn.0,
                baby,
                wings,
            }
        }
        GetawayState::WarningReady => native::State::Warning,
    }
}
