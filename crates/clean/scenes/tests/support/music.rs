use serde::{Deserialize, Deserializer};
use sound::MusicWaiting;

pub fn waiting<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<MusicWaiting>, D::Error> {
    bool::deserialize(deserializer).map(|waiting| Some(waiting.into()))
}
