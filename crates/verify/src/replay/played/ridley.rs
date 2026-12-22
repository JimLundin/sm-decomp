pub(crate) mod flyby;
pub(crate) mod retreat;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::{data_failure, ridley};
use actors::bosses::ridley::waking::RidleyContent;
use actors::bosses::ridley::{CeresRidley, RidleyRun};
use game::production::played;
use oracle_record::FrameRecord;
pub(crate) use ridley::{expected, places};

pub(crate) fn placement(wram: &[u8]) -> Result<Observation, Outcome> {
    ridley::Placement::of(ridley::slot(wram)?.as_ref()).observation()
}

pub(crate) fn placed(ridley: Option<&CeresRidley>) -> Result<Observation, Outcome> {
    ridley::Placement::of(ridley).observation()
}

pub(crate) fn actual(
    station: &played::station::State,
    content: &RidleyContent,
) -> Result<Vec<Observation>, Outcome> {
    ridley::actual(station.actors.last_ridley(), content)
}

const ROAR: &str = "ridley.roar-request";
const CRY: &str = "ridley.baby.cry-request";
const SWISH: &str = "ridley.tail.swish-request";

pub(crate) fn expected_sounds(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<[Observation; 3], Outcome> {
    use sound::SoundGroup::{Ambient, Contact};

    let added =
        super::screens::Queues::read(previous)?.added(current, super::screens::SoundQueues::All)?;
    let [roar, cry, swish] = [
        (ROAR, Ambient, 0x59),
        (CRY, Contact, 0x24),
        (SWISH, Contact, 0x21),
    ]
    .map(|(field, group, number)| {
        let count = added
            .iter()
            .filter(|entry| entry.group == group && entry.number == number)
            .count();
        let quantity = i64::try_from(count)
            .map_err(|_| data_failure(Some(current.index), "recorded Ridley sound count"))?;
        Ok(Observation::quantity(field, quantity))
    });
    Ok([roar?, cry?, swish?])
}

pub(crate) fn sounds(run: Option<&RidleyRun>) -> Result<[Observation; 3], Outcome> {
    use sound::CueId::{CeresBabyCry, RidleyRoar, TailSwish};
    let offers = run.into_iter().flat_map(|current| {
        current
            .sounds
            .iter()
            .copied()
            .chain(current.baby_picture_sound().map(|(_, cry)| cry))
    });
    let [roar, cry, swish] =
        [(ROAR, RidleyRoar), (CRY, CeresBabyCry), (SWISH, TailSwish)].map(|(field, cue)| {
            let count = offers
                .clone()
                .filter(|offer| *offer == sound::EffectOffer::usual(cue))
                .count();
            let quantity = i64::try_from(count)
                .map_err(|_| data_failure(None, "produced Ridley sound count"))?;
            Ok(Observation::quantity(field, quantity))
        });
    Ok([roar?, cry?, swish?])
}
