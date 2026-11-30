use crate::replay::{compare::Observation, data_failure, explosion::word, result::Outcome};
use game::production::Production;
use oracle_record::FrameRecord;
use screens_departure::EntryDoor;

const RANDOM: usize = 0x05e5;
const ENTRY_DOOR: usize = 0x078d;
const GAME_STATE: usize = 0x0998;
const LOADING: u16 = 6;

fn observed(random: u16, door: u16, loading: bool) -> Vec<Observation> {
    vec![
        Observation::quantity("departure.random", i64::from(random)),
        Observation::quantity("departure.entry-door", i64::from(door)),
        Observation::quantity("departure.loading", i64::from(loading)),
    ]
}

pub(in crate::replay) fn expected(now: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    Ok(observed(
        word(now, RANDOM)?,
        word(now, ENTRY_DOOR)?,
        word(now, GAME_STATE)? == LOADING,
    ))
}

pub(in crate::replay) fn actual(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let run = production
        .departure()
        .ok_or_else(|| data_failure(None, "departure scoped state"))?;
    let door = match run.departure.entry_door {
        EntryDoor::NoDoor => 0,
        EntryDoor::Entered(door) => import::world::doorway_pointer(data::id::DoorwayId(door.0))
            .ok_or_else(|| data_failure(None, "departure entry door"))?,
    };
    Ok(observed(run.carry.random, door, run.loading()))
}
