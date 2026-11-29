//! The departure's scoped case: the random number and the entry door on each cut from the
//! dispatch to the flight's load request, read from the record and from production in the same
//! terms (Spec: screens-departure `CinematicRandomDraws`, `EntryDoorForgotten`).

use crate::replay::{compare::Observation, data_failure, explosion::word, result::Outcome};
use game::production::Production;
use oracle_record::FrameRecord;
use types::departure::EntryDoor;

/// The random number and the room's entry door pointer.
const RANDOM: usize = 0x05e5;
const ENTRY_DOOR: usize = 0x078d;

fn observed(random: u16, door: u16) -> Vec<Observation> {
    vec![
        Observation::quantity("departure.random", i64::from(random)),
        Observation::quantity("departure.entry-door", i64::from(door)),
    ]
}

/// The recorded random number and entry door after the cut.
pub(in crate::replay) fn expected(now: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    Ok(observed(word(now, RANDOM)?, word(now, ENTRY_DOOR)?))
}

/// Production's random number and the departure's entry door.
pub(in crate::replay) fn actual(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let run = production
        .departure()
        .ok_or_else(|| data_failure(None, "departure scoped state"))?;
    let door = match run.departure.0.entry_door {
        EntryDoor::NoDoor => 0,
        EntryDoor::Entered(door) => import::world::doorway_pointer(data::id::DoorwayId(door.0))
            .ok_or_else(|| data_failure(None, "departure entry door"))?,
    };
    Ok(observed(run.carry.random, door))
}
