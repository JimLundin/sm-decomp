use crate::production::played::station::ActorFault;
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
        return Err(super::Fault::Actor(ActorFault::SHAFT_SOUND_ALLOWANCE));
    }
    Ok(sender.turn(RumbleTurn {
        hold: doors.room_sounds[RoomSound::Held].into(),
        cue: burst.is_some().into(),
        release: doors.room_sounds[RoomSound::LetThrough].into(),
        reply,
    }))
}
