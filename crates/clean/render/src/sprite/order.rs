use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

const DEEPEST_ACTORS: u16 = 7;
const LAST_RANK: u16 = 255;

bounded_quantity! {
    pub struct SpriteActorDepth(Bounded<u8, 0, DEEPEST_ACTORS>) as u8;
}

bounded_quantity! {
    pub struct SpriteRank(Bounded<u8, 0, LAST_RANK>) as u8;
}

impl SpriteRank {
    #[must_use]
    pub const fn of<const RANK: u16>() -> Self {
        Self(Bounded::constant::<RANK>())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpriteLayer {
    Countdown,
    ActorsDuringTurns,
    Effects,
    Bursts,
    ActorShotsInFront,
    ActorShotsBehind,
    Actors(SpriteActorDepth),
    Samus,
    SamusShots,
    ActorsLast,
    HeldSamus,
    SceneObjects,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<SpriteLayer>", into = "Vec<SpriteLayer>")]
pub struct SpriteFrameOrder(Cow<'static, [SpriteLayer]>);

impl SpriteFrameOrder {
    pub const ANY_OTHER_SCREEN: Self = Self(Cow::Borrowed(&[SpriteLayer::SceneObjects]));

    #[must_use]
    pub fn only(layer: SpriteLayer) -> Self {
        Self(Cow::Owned(vec![layer]))
    }

    #[must_use]
    pub fn new(layers: Vec<SpriteLayer>) -> Option<Self> {
        let each_once = layers
            .iter()
            .enumerate()
            .all(|(place, layer)| !layers.iter().take(place).any(|earlier| earlier == layer));
        if each_once {
            Some(Self(Cow::Owned(layers)))
        } else {
            None
        }
    }

    #[must_use]
    pub fn layers(&self) -> &[SpriteLayer] {
        &self.0
    }

    pub(super) fn place_of(&self, layer: SpriteLayer) -> Option<usize> {
        self.0.iter().position(|listed| *listed == layer)
    }
}

impl TryFrom<Vec<SpriteLayer>> for SpriteFrameOrder {
    type Error = &'static str;

    fn try_from(layers: Vec<SpriteLayer>) -> Result<Self, Self::Error> {
        Self::new(layers).ok_or("a frame's order names each layer at most once")
    }
}

impl From<SpriteFrameOrder> for Vec<SpriteLayer> {
    fn from(order: SpriteFrameOrder) -> Self {
        order.0.into_owned()
    }
}
