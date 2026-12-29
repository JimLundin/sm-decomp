use ::projectiles::{self, ClipFrame, PictureId, WrappingTimer};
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

impl CheckpointShots for Box<projectiles::State> {
    fn serialize_checkpoint<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        archived(self).serialize(serializer)
    }

    fn deserialize_checkpoint<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        State::deserialize(deserializer).map(restored)
    }
}

impl CheckpointShots for Option<Box<projectiles::State>> {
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
    cooldown: projectiles::ShotCooldown,
    count: projectiles::ShotCount,
    slots: EnumMap<projectiles::ShotSlot, Shot>,
    exhaust: [Exhaust; projectiles::EXHAUST_POSITIONS],
}

#[derive(Serialize)]
#[serde(transparent)]
struct ShotRef<'a>(#[serde(with = "SavedShot")] &'a projectiles::ShotState);

#[derive(Serialize)]
#[serde(transparent)]
struct ExhaustRef<'a>(#[serde(with = "SavedExhaust")] &'a projectiles::ExhaustSlot);

fn archived(state: &projectiles::State) -> State<ShotRef<'_>, ExhaustRef<'_>> {
    State {
        cooldown: state.cooldown,
        count: state.count,
        slots: EnumMap::from_array(state.slots.as_array().each_ref().map(ShotRef)),
        exhaust: state.exhaust.each_ref().map(ExhaustRef),
    }
}

#[derive(Deserialize)]
#[serde(transparent)]
struct ShotValue(#[serde(with = "SavedShot")] projectiles::ShotState);

#[derive(Deserialize)]
#[serde(transparent)]
struct ExhaustValue(#[serde(with = "SavedExhaust")] projectiles::ExhaustSlot);

fn restored(saved: State<ShotValue, ExhaustValue>) -> Box<projectiles::State> {
    Box::new(projectiles::State {
        cooldown: saved.cooldown,
        count: saved.count,
        slots: saved.slots.map(|_, ShotValue(slot)| slot),
        exhaust: saved.exhaust.map(|ExhaustValue(puff)| puff),
    })
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "projectiles::ShotState")]
enum SavedShot {
    Free {
        trail: WrappingTimer,
        retained_fraction: Pair<projectiles::PixelFraction>,
    },
    Flying {
        #[serde(with = "SavedBody")]
        body: projectiles::ShotBody,
        consumed: projectiles::ShotConsumption,
    },
    Impact {
        #[serde(with = "SavedBody")]
        body: projectiles::ShotBody,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "projectiles::ShotBody")]
struct SavedBody {
    kind: projectiles::ShotKind,
    position: Pair<projectiles::FixedPosition>,
    heading: FiringDirection,
    speed: Pair<projectiles::BeamSpeed>,
    radius: Pair<projectiles::Radius>,
    damage: projectiles::Damage,
    trail: WrappingTimer,
    #[serde(
        serialize_with = "serialize_clip",
        deserialize_with = "deserialize_clip"
    )]
    clip: projectiles::ClipId,
    next_frame: ClipFrame,
    remaining_hold: WrappingTimer,
    #[serde(with = "picture")]
    picture: Option<PictureId>,
    #[serde(with = "appearance")]
    trail_appearance: Option<projectiles::TrailAppearanceId>,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "projectiles::ExhaustSlot")]
enum SavedExhaust {
    Free,
    Puff(#[serde(with = "SavedPuff")] projectiles::ExhaustPuff),
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "projectiles::ExhaustPuff")]
struct SavedPuff {
    position: Pair<u16>,
    #[serde(
        serialize_with = "serialize_appearance",
        deserialize_with = "deserialize_appearance"
    )]
    appearance: projectiles::TrailAppearanceId,
    #[serde(with = "picture")]
    picture: Option<PictureId>,
    next_frame: ClipFrame,
    remaining_hold: WrappingTimer,
}

fn serialize_clip<S: Serializer>(
    clip: impl Borrow<projectiles::ClipId>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let &id = clip.borrow();
    serializer.serialize_str(archived_clip_name(id))
}

fn deserialize_clip<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<projectiles::ClipId, D::Error> {
    clip_id(&String::deserialize(deserializer)?)
        .ok_or_else(|| serde::de::Error::custom("projectile clip identifier"))
}

const CINEMATIC_EXHAUST_NAME: &str = "cinematic-missile-exhaust";

fn appearance_name(appearance: projectiles::TrailAppearanceId) -> String {
    match appearance {
        projectiles::TrailAppearanceId::PowerBeam(projectiles::PowerTrailId(index)) => {
            index.to_string()
        }
        projectiles::TrailAppearanceId::CinematicMissileExhaust => {
            CINEMATIC_EXHAUST_NAME.to_owned()
        }
    }
}

fn appearance_id<E: serde::de::Error>(name: &str) -> Result<projectiles::TrailAppearanceId, E> {
    if name == CINEMATIC_EXHAUST_NAME {
        Ok(projectiles::TrailAppearanceId::CinematicMissileExhaust)
    } else {
        name.parse::<u16>()
            .map(|index| {
                projectiles::TrailAppearanceId::PowerBeam(projectiles::PowerTrailId(index))
            })
            .map_err(|_| E::custom("projectile trail appearance identifier"))
    }
}

fn serialize_appearance<S: Serializer>(
    appearance: impl Borrow<projectiles::TrailAppearanceId>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let &id = appearance.borrow();
    serializer.serialize_str(&appearance_name(id))
}

fn deserialize_appearance<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<projectiles::TrailAppearanceId, D::Error> {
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
            .map(|name| name.parse::<u16>().map(PictureId))
            .transpose()
            .map_err(|_| serde::de::Error::custom("projectile picture identifier"))
    }
}

mod appearance {
    use super::{
        Borrow, Deserialize, Deserializer, Serialize, Serializer, appearance_id, appearance_name,
        projectiles,
    };

    pub(super) fn serialize<S: Serializer>(
        appearance: impl Borrow<Option<projectiles::TrailAppearanceId>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        appearance
            .borrow()
            .map(appearance_name)
            .serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<projectiles::TrailAppearanceId>, D::Error> {
        Option::<String>::deserialize(deserializer)?
            .as_deref()
            .map(appearance_id)
            .transpose()
    }
}

#[cfg(test)]
mod tests;
