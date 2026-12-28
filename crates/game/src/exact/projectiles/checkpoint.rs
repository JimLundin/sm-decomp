use ::projectiles::{self as beam, ClipFrame, PictureId, WrappingTimer};
use enum_map::EnumMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::borrow::Borrow;
use types::{Pair, weapons::FiringDirection};

use super::{archived_clip_name, archived_picture_name, clip_id};

pub(crate) trait CheckpointShots: Sized {
    fn serialize_checkpoint<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error>;
    fn deserialize_checkpoint<'de, D: Deserializer<'de>>(deserializer: D)
    -> Result<Self, D::Error>;
}

pub(crate) fn serialize<T: CheckpointShots, S: Serializer>(
    state: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    state.serialize_checkpoint(serializer)
}

pub(crate) fn deserialize<'de, T: CheckpointShots, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    T::deserialize_checkpoint(deserializer)
}

impl CheckpointShots for Box<beam::State> {
    fn serialize_checkpoint<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        archived(self).serialize(serializer)
    }

    fn deserialize_checkpoint<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        State::deserialize(deserializer).map(restored)
    }
}

impl CheckpointShots for Option<Box<beam::State>> {
    fn serialize_checkpoint<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_deref().map(archived).serialize(serializer)
    }

    fn deserialize_checkpoint<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        Option::deserialize(deserializer).map(|state| state.map(restored))
    }
}

impl CheckpointShots for () {
    fn serialize_checkpoint<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.serialize(serializer)
    }

    fn deserialize_checkpoint<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        Self::deserialize(deserializer)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename = "SavedState")]
struct State<Shot, Exhaust> {
    cooldown: beam::ShotCooldown,
    count: beam::ShotCount,
    slots: EnumMap<beam::ShotSlot, Shot>,
    exhaust: [Exhaust; beam::EXHAUST_POSITIONS],
}

#[derive(Serialize)]
#[serde(transparent)]
struct ShotRef<'a>(#[serde(with = "SavedShot")] &'a beam::ShotState);

#[derive(Serialize)]
#[serde(transparent)]
struct ExhaustRef<'a>(#[serde(with = "SavedExhaust")] &'a beam::ExhaustSlot);

fn archived(state: &beam::State) -> State<ShotRef<'_>, ExhaustRef<'_>> {
    State {
        cooldown: state.cooldown,
        count: state.count,
        slots: EnumMap::from_array(state.slots.as_array().each_ref().map(ShotRef)),
        exhaust: state.exhaust.each_ref().map(ExhaustRef),
    }
}

#[derive(Deserialize)]
#[serde(transparent)]
struct ShotValue(#[serde(with = "SavedShot")] beam::ShotState);

#[derive(Deserialize)]
#[serde(transparent)]
struct ExhaustValue(#[serde(with = "SavedExhaust")] beam::ExhaustSlot);

fn restored(saved: State<ShotValue, ExhaustValue>) -> Box<beam::State> {
    Box::new(beam::State {
        cooldown: saved.cooldown,
        count: saved.count,
        slots: saved.slots.map(|_, ShotValue(slot)| slot),
        exhaust: saved.exhaust.map(|ExhaustValue(puff)| puff),
    })
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "beam::ShotState")]
enum SavedShot {
    Free {
        trail: WrappingTimer,
        retained_fraction: Pair<beam::PixelFraction>,
    },
    Flying {
        #[serde(with = "SavedBody")]
        body: beam::ShotBody,
        consumed: beam::ShotConsumption,
    },
    Impact {
        #[serde(with = "SavedBody")]
        body: beam::ShotBody,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "beam::ShotBody")]
struct SavedBody {
    kind: beam::ShotKind,
    position: Pair<beam::FixedPosition>,
    heading: FiringDirection,
    speed: Pair<beam::BeamSpeed>,
    radius: Pair<beam::Radius>,
    damage: beam::Damage,
    trail: WrappingTimer,
    #[serde(
        serialize_with = "serialize_clip",
        deserialize_with = "deserialize_clip"
    )]
    clip: beam::ClipId,
    next_frame: ClipFrame,
    remaining_hold: WrappingTimer,
    #[serde(with = "picture")]
    picture: Option<PictureId>,
    #[serde(with = "appearance")]
    trail_appearance: Option<beam::TrailAppearanceId>,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "beam::ExhaustSlot")]
enum SavedExhaust {
    Free,
    Puff(#[serde(with = "SavedPuff")] beam::ExhaustPuff),
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "beam::ExhaustPuff")]
struct SavedPuff {
    position: Pair<u16>,
    #[serde(
        serialize_with = "serialize_appearance",
        deserialize_with = "deserialize_appearance"
    )]
    appearance: beam::TrailAppearanceId,
    #[serde(with = "picture")]
    picture: Option<PictureId>,
    next_frame: ClipFrame,
    remaining_hold: WrappingTimer,
}

fn serialize_clip<S: Serializer>(
    clip: impl Borrow<beam::ClipId>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(archived_clip_name(*clip.borrow()))
}

fn deserialize_clip<'de, D: Deserializer<'de>>(deserializer: D) -> Result<beam::ClipId, D::Error> {
    clip_id(&String::deserialize(deserializer)?)
        .ok_or_else(|| serde::de::Error::custom("projectile clip identifier"))
}

const CINEMATIC_EXHAUST_NAME: &str = "cinematic-missile-exhaust";

fn appearance_name(appearance: beam::TrailAppearanceId) -> String {
    match appearance {
        beam::TrailAppearanceId::PowerBeam(beam::PowerTrailId(index)) => index.to_string(),
        beam::TrailAppearanceId::CinematicMissileExhaust => CINEMATIC_EXHAUST_NAME.to_owned(),
    }
}

fn appearance_id<E: serde::de::Error>(name: &str) -> Result<beam::TrailAppearanceId, E> {
    if name == CINEMATIC_EXHAUST_NAME {
        Ok(beam::TrailAppearanceId::CinematicMissileExhaust)
    } else {
        name.parse::<u16>()
            .map(|index| beam::TrailAppearanceId::PowerBeam(beam::PowerTrailId(index)))
            .map_err(|_| E::custom("projectile trail appearance identifier"))
    }
}

fn serialize_appearance<S: Serializer>(
    appearance: impl Borrow<beam::TrailAppearanceId>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&appearance_name(*appearance.borrow()))
}

fn deserialize_appearance<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<beam::TrailAppearanceId, D::Error> {
    appearance_id(&String::deserialize(deserializer)?)
}

mod picture {
    use super::{
        Borrow, Deserialize, Deserializer, PictureId, Serialize, Serializer, archived_picture_name,
    };

    pub(super) fn serialize<S: Serializer>(
        picture: impl Borrow<Option<PictureId>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        picture
            .borrow()
            .map(archived_picture_name)
            .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<PictureId>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .map(|name| {
                name.parse::<u16>()
                    .map(PictureId)
                    .map_err(|_| serde::de::Error::custom("projectile picture identifier"))
            })
            .transpose()
    }
}

mod appearance {
    use super::{
        Borrow, Deserialize, Deserializer, Serialize, Serializer, appearance_id, appearance_name,
        beam,
    };

    pub(super) fn serialize<S: Serializer>(
        appearance: impl Borrow<Option<beam::TrailAppearanceId>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        appearance
            .borrow()
            .map(appearance_name)
            .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<beam::TrailAppearanceId>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .as_deref()
            .map(appearance_id)
            .transpose()
    }
}

#[cfg(test)]
mod tests;
