use serde::{Deserialize, Serialize};
use sound::EffectOffer;
use types::supplies::Selectable;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum HudEvent {
    Switched { item: Option<Selectable> },
    Click(EffectOffer),
}
