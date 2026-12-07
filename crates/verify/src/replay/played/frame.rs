use super::word;
use crate::replay::compare::Observation;
use crate::replay::hud;
use crate::replay::result::Outcome;
use crate::source;
use game::production::played;

pub(super) fn seed(wram: &[u8]) -> Result<played::frame::State, Outcome> {
    Ok(played::frame::State {
        count: hud::frame_count(wram)?,
        finished_frames: word(wram, source::NMI_FRAME_COUNTER_WORD)?,
        random: random(wram)?,
    })
}

pub(super) fn expected(wram: &[u8]) -> Result<[Observation; 2], Outcome> {
    Ok(observations(
        hud::frame_count(wram)?,
        word(wram, source::NMI_FRAME_COUNTER_WORD)?,
    ))
}

pub(super) fn actual(frame: played::frame::State) -> [Observation; 2] {
    observations(frame.count, frame.finished_frames)
}

fn observations(count: ::hud::FrameCount, finished_frames: u16) -> [Observation; 2] {
    [
        Observation::quantity("frame-count", i64::from(count.0)),
        Observation::quantity("finished-frames", i64::from(finished_frames)),
    ]
}

pub(super) fn random(wram: &[u8]) -> Result<shared_random::RandomSequence, Outcome> {
    Ok(shared_random::RandomSequence {
        number: shared_random::RandomNumber(word(wram, source::RANDOM_NUMBER)?),
    })
}

pub(super) fn random_observation(random: shared_random::RandomSequence) -> Observation {
    Observation::quantity("random", i64::from(random.number.0))
}
