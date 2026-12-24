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
    use ClipId::PowerBeam;
    use PowerClipId::Flight;

    match name {
        "Impact" => Some(PowerBeam(PowerClipId::Impact)),
        "cinematic-missile-flight" => Some(ClipId::CinematicMissileFlight),
        "cinematic-missile-impact" => Some(ClipId::CinematicMissileImpact),
        "Flight(Left)" => Some(PowerBeam(Flight(FiringDirection::Left))),
        "Flight(Right)" => Some(PowerBeam(Flight(FiringDirection::Right))),
        "Flight(DownLeft)" => Some(PowerBeam(Flight(FiringDirection::DownLeft))),
        "Flight(DownRight)" => Some(PowerBeam(Flight(FiringDirection::DownRight))),
        "Flight(UpLeft)" => Some(PowerBeam(Flight(FiringDirection::UpLeft))),
        "Flight(UpRight)" => Some(PowerBeam(Flight(FiringDirection::UpRight))),
        "Flight(DownFacingLeft)" => Some(PowerBeam(Flight(FiringDirection::DownFacingLeft))),
        "Flight(DownFacingRight)" => Some(PowerBeam(Flight(FiringDirection::DownFacingRight))),
        "Flight(UpFacingLeft)" => Some(PowerBeam(Flight(FiringDirection::UpFacingLeft))),
        "Flight(UpFacingRight)" => Some(PowerBeam(Flight(FiringDirection::UpFacingRight))),
        _ => None,
    }
}
