use std::collections::VecDeque;

use serde::{Deserialize, Deserializer, de::IntoDeserializer};
use sound::CueId;

#[derive(Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Cue(#[serde(deserialize_with = "cue")] pub CueId);

pub(crate) fn cue<'de, D: Deserializer<'de>>(deserializer: D) -> Result<CueId, D::Error> {
    let name = String::deserialize(deserializer)?;
    match name.as_str() {
        "Spin" => Ok(CueId::PlainSpin),
        "EndSpin" => Ok(CueId::SpinEnded),
        label => CueId::deserialize(label.into_deserializer()),
    }
}

pub(crate) fn queue<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<VecDeque<CueId>, D::Error> {
    let queue = VecDeque::<Cue>::deserialize(deserializer)?;
    Ok(queue.into_iter().map(|Cue(cue)| cue).collect())
}
