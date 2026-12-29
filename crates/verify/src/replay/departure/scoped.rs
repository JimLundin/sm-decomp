use crate::replay::{compare::Observation, data_failure, explosion::word, result::Outcome};
use game::production::Production;
use oracle_record::FrameRecord;

const RANDOM: usize = 0x05e5;
const GAME_STATE: usize = 0x0998;
const LOADING: u16 = 6;

#[derive(Clone, Copy, serde::Serialize)]
enum RoomEntry {
    Carried,
    Loading,
}

fn observed(
    random: u16,
    door: Option<types::DoorwayId>,
    entry: RoomEntry,
) -> Result<Vec<Observation>, Outcome> {
    Ok(Vec::from([
        Observation::quantity("departure.random", i64::from(random)),
        Observation::encoded("departure.entry-door", &door)?,
        Observation::encoded("departure.loading", &entry)?,
    ]))
}

pub(crate) fn expected(now: &FrameRecord) -> Result<Vec<Observation>, Outcome> {
    observed(
        word(now, RANDOM)?,
        crate::replay::landing_site::entry_door(now)?,
        if word(now, GAME_STATE)? == LOADING {
            RoomEntry::Loading
        } else {
            RoomEntry::Carried
        },
    )
}

pub(crate) fn actual(production: &Production) -> Result<Vec<Observation>, Outcome> {
    let run = production
        .departure()
        .ok_or_else(|| data_failure(None, "departure scoped state"))?;
    let clock = production
        .world()
        .frame_clock
        .ok_or_else(|| data_failure(None, "departure clock"))?;
    observed(
        clock.random.number.value(),
        run.departure.entry_door,
        if run.is_loading() {
            RoomEntry::Loading
        } else {
            RoomEntry::Carried
        },
    )
}
