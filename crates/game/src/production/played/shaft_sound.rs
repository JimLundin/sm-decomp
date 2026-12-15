use actors::ceres::OverlayTurn;
use rooms::doors::{Report, RoomSound};
use sound::audio::Request;
use sound::{Offer, RUMBLE_ALLOWANCE, RumbleSender, RumbleTurn};

pub(super) fn turn(
    sender: &mut RumbleSender,
    turn: Option<OverlayTurn>,
    doors: &Report,
    reply: Option<Request>,
) -> Result<Option<Offer>, super::Fault> {
    let burst = turn.and_then(|turn| turn.burst);
    let allowed = RUMBLE_ALLOWANCE.cues();
    if burst.iter().any(|burst| burst.sound_limit != allowed) {
        return Err(super::Fault::ShaftSoundAllowance);
    }
    Ok(sender.turn(RumbleTurn {
        held: doors.room_sounds[RoomSound::Held],
        rumble: burst.is_some(),
        let_through: doors.room_sounds[RoomSound::LetThrough],
        reply,
    }))
}
