use crate::production::played::station::ActorFault;
use actors::shaft::overlay::OverlayTurn;
use rooms::doors::Report;
use sound::audio::Request;
use sound::{Offer, RUMBLE_ALLOWANCE, RumbleSender};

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
    Ok(play::room_sound_work(
        sender,
        doors,
        burst.is_some().into(),
        reply,
    ))
}
