use ::projectiles::{ClipId, PictureId, PowerClipId};
use types::weapons::FiringDirection;

#[must_use]
pub fn archived_clip_name(clip: ClipId) -> String {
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
    .to_owned()
}

#[must_use]
pub fn archived_picture_name(PictureId(picture): PictureId) -> String {
    picture.to_string()
}

#[cfg(test)]
mod tests;
