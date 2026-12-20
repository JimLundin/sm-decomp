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
        name => CueId::deserialize(name.into_deserializer()),
    }
}

pub(crate) fn queue<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<VecDeque<CueId>, D::Error> {
    VecDeque::<Cue>::deserialize(deserializer)
        .map(|queue| queue.into_iter().map(|cue| cue.0).collect())
}

pub(crate) fn optional<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<CueId>, D::Error> {
    Option::<Cue>::deserialize(deserializer).map(|cue| cue.map(|cue| cue.0))
}
