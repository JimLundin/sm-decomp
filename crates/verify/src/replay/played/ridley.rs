pub(crate) mod flyby;
pub(crate) mod retreat;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::ridley;
use actors::bosses::ridley::waking::RidleyContent;
use actors::bosses::ridley::{CeresRidley, RidleyRun};
use game::production::played;
use oracle_record::FrameRecord;
pub(crate) use ridley::{expected, places};

pub(crate) fn placement(wram: &[u8]) -> Result<Observation, Outcome> {
    Ok(placement_field(i64::from(ridley::placed(wram)?)))
}

pub(crate) fn placed(ridley: Option<&CeresRidley>) -> Observation {
    placement_field(i64::from(ridley.is_some()))
}

fn placement_field(value: i64) -> Observation {
    Observation::quantity("ridley.placed", value)
}

pub(crate) fn actual(
    station: &played::station::State,
    content: &RidleyContent,
) -> Vec<Observation> {
    ridley::actual(station.actors.last_ridley(), content)
}

const ROAR: &str = "ridley.roar-request";
const CRY: &str = "ridley.baby.cry-request";
const SWISH: &str = "ridley.tail.swish-request";

pub(crate) fn expected_sounds(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<[Observation; 3], Outcome> {
    let added =
        super::screens::Queues::read(previous)?.added(current, super::screens::SoundQueues::All)?;
    Ok([
        (ROAR, [2, 0x59, 0]),
        (CRY, [3, 0x24, 0]),
        (SWISH, [3, 0x21, 0]),
    ]
    .map(|(field, cue)| {
        let count = added.iter().filter(|&&entry| entry == cue).count();
        Observation::quantity(field, i64::try_from(count).unwrap_or(i64::MAX))
    }))
}

pub(crate) fn sounds(run: Option<&RidleyRun>) -> [Observation; 3] {
    use sound::CueId::{CeresBabyCry, RidleyRoar, TailSwish};
    let offers = run.into_iter().flat_map(|run| {
        run.sounds
            .iter()
            .copied()
            .chain(run.baby_picture_sound().map(|(_, cry)| cry))
    });
    [(ROAR, RidleyRoar), (CRY, CeresBabyCry), (SWISH, TailSwish)].map(|(field, cue)| {
        let count = offers
            .clone()
            .filter(|offer| *offer == sound::EffectOffer::usual(cue))
            .count();
        Observation::quantity(field, i64::try_from(count).unwrap_or(i64::MAX))
    })
}
