pub(crate) mod flyby;
pub(crate) mod retreat;
use super::screens::QueuedSound;
use crate::replay::compare::Observation;
use crate::replay::result::Outcome;
use crate::replay::{data_failure, ridley};
use actors::bosses::ridley::waking::RidleyContent;
use actors::bosses::ridley::{CeresRidley, RidleyRun};
use game::production::played;
use oracle_record::FrameRecord;
pub(crate) use ridley::{expected, places};
use sound::{CueId, EffectOffer, SoundGroup};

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

struct SoundObservation {
    label: &'static str,
    recorded: QueuedSound,
    played: EffectOffer,
}

const SOUND_OBSERVATIONS: &[SoundObservation; 3] = &[
    SoundObservation {
        label: "ridley.roar-request",
        recorded: QueuedSound {
            group: SoundGroup::Ambient,
            number: 0x59,
        },
        played: EffectOffer::usual(CueId::RidleyRoar),
    },
    SoundObservation {
        label: "ridley.baby.cry-request",
        recorded: QueuedSound {
            group: SoundGroup::Contact,
            number: 0x24,
        },
        played: EffectOffer::usual(CueId::CeresBabyCry),
    },
    SoundObservation {
        label: "ridley.tail.swish-request",
        recorded: QueuedSound {
            group: SoundGroup::Contact,
            number: 0x21,
        },
        played: EffectOffer::usual(CueId::TailSwish),
    },
];

pub(crate) fn expected_sounds(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<[Observation; 3], Outcome> {
    let added =
        super::screens::Queues::read(previous)?.added(current, super::screens::SoundQueues::All)?;
    let [roar, cry, swish] = SOUND_OBSERVATIONS
        .each_ref()
        .map(|row| recorded_sound(&added, row, current.index));
    Ok([roar?, cry?, swish?])
}

fn recorded_sound(
    added: &[QueuedSound],
    row: &SoundObservation,
    cut: u64,
) -> Result<Observation, Outcome> {
    let count = added.iter().filter(|&entry| entry == &row.recorded).count();
    let quantity =
        i64::try_from(count).map_err(|_| data_failure(Some(cut), "recorded Ridley sound count"))?;
    Ok(Observation::quantity(row.label, quantity))
}

pub(crate) fn sounds(run: Option<&RidleyRun>) -> Result<[Observation; 3], Outcome> {
    let offers: Vec<EffectOffer> = run.into_iter().flat_map(offered_sounds).collect();
    let [roar, cry, swish] = SOUND_OBSERVATIONS
        .each_ref()
        .map(|row| produced_sound(&offers, row));
    Ok([roar?, cry?, swish?])
}

fn offered_sounds(current: &RidleyRun) -> Vec<EffectOffer> {
    current
        .sounds
        .iter()
        .copied()
        .chain(current.baby_picture_sound().map(|picture| picture.cry))
        .collect()
}

fn produced_sound(offers: &[EffectOffer], row: &SoundObservation) -> Result<Observation, Outcome> {
    let count = offers.iter().filter(|&&offer| offer == row.played).count();
    let quantity =
        i64::try_from(count).map_err(|_| data_failure(None, "produced Ridley sound count"))?;
    Ok(Observation::quantity(row.label, quantity))
}
