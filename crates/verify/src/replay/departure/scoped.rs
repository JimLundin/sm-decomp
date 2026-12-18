use crate::replay::{compare::Observation, data_failure, explosion::word, result::Outcome};
use game::production::Production;
use oracle_record::FrameRecord;

const RANDOM: usize = 0x05e5;
const ENTRY_DOOR: usize = 0x078d;
const GAME_STATE: usize = 0x0998;
const LOADING: u16 = 6;

fn observed(random: u16, door: u16, loading: i64) -> Vec<Observation> {
    Vec::from([
        Observation::quantity("departure.random", i64::from(random)),
        Observation::quantity("departure.entry-door", i64::from(door)),
        Observation::quantity("departure.loading", loading),
    ])
}

pub(crate) fn expected(now: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    Ok(observed(
        word(now, RANDOM)?,
        word(now, ENTRY_DOOR)?,
        i64::from(word(now, GAME_STATE)? == LOADING),
    ))
}

pub(crate) fn actual(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let run = production
        .departure()
        .ok_or_else(|| data_failure(None, "departure scoped state"))?;
    let door = match run.departure.entry_door {
        None => 0,
        Some(door) => import::world::doorway_pointer(door)
            .ok_or_else(|| data_failure(None, "departure entry door"))?,
    };
    let clock = production
        .world()
        .frame_clock
        .ok_or_else(|| data_failure(None, "departure clock"))?;
    Ok(observed(
        clock.random.number.0,
        door,
        i64::from(run.loading()),
    ))
}
