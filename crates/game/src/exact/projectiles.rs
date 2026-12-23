use ::projectiles::{ClipId, PictureId, PowerClipId};
use types::weapons::FiringDirection;

pub(crate) mod checkpoint;

#[must_use]
pub const fn archived_clip_name(clip: ClipId) -> &'static str {
    match clip {
        ClipId::PowerBeam(PowerClipId::Flight(heading)) => match heading {
            FiringDirection::Left => "Flight(Left)",
            FiringDirection::Right => "Flight(Right)",
            FiringDirection::DownLeft => "Flight(DownLeft)",
            FiringDirection::DownRight => "Flight(DownRight)",
            FiringDirection::UpLeft => "Flight(UpLeft)",
            FiringDirection::UpRight => "Flight(UpRight)",
            FiringDirection::DownFacingLeft => "Flight(DownFacingLeft)",
            FiringDirection::DownFacingRight => "Flight(DownFacingRight)",
            FiringDirection::UpFacingLeft => "Flight(UpFacingLeft)",
            FiringDirection::UpFacingRight => "Flight(UpFacingRight)",
        },
        ClipId::PowerBeam(PowerClipId::Impact) => "Impact",
        ClipId::CinematicMissileFlight => "cinematic-missile-flight",
        ClipId::CinematicMissileImpact => "cinematic-missile-impact",
    }
}

#[must_use]
pub fn archived_picture_name(PictureId(picture): PictureId) -> String {
    picture.to_string()
}

fn clip_id(name: &str) -> Option<ClipId> {
    let heading = match name {
        "Impact" => return Some(ClipId::PowerBeam(PowerClipId::Impact)),
        "cinematic-missile-flight" => return Some(ClipId::CinematicMissileFlight),
        "cinematic-missile-impact" => return Some(ClipId::CinematicMissileImpact),
        "Flight(Left)" => FiringDirection::Left,
        "Flight(Right)" => FiringDirection::Right,
        "Flight(DownLeft)" => FiringDirection::DownLeft,
        "Flight(DownRight)" => FiringDirection::DownRight,
        "Flight(UpLeft)" => FiringDirection::UpLeft,
        "Flight(UpRight)" => FiringDirection::UpRight,
        "Flight(DownFacingLeft)" => FiringDirection::DownFacingLeft,
        "Flight(DownFacingRight)" => FiringDirection::DownFacingRight,
        "Flight(UpFacingLeft)" => FiringDirection::UpFacingLeft,
        "Flight(UpFacingRight)" => FiringDirection::UpFacingRight,
        _ => return None,
    };
    Some(ClipId::PowerBeam(PowerClipId::Flight(heading)))
}
