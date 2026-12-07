use audio_transport::audio::Request;
use audio_transport::{Offer, RUMBLE_ALLOWANCE, RumbleSender, RumbleTurn};
use boss_ceres_ridley::OverlayTurn;
use rooms::doors::{Report, RoomSound};

pub(super) fn turn(
    sender: &mut RumbleSender,
    turn: Option<OverlayTurn>,
    doors: &Report,
    reply: Option<Request>,
) -> Result<Option<Offer>, super::Fault> {
    let burst = turn.and_then(|turn| turn.burst);
    if burst.is_some_and(|burst| burst.sound_limit != RUMBLE_ALLOWANCE.cues()) {
        return Err(super::Fault::ShaftSoundAllowance);
    }
    Ok(sender.turn(RumbleTurn {
        held: doors.room_sounds[RoomSound::Held],
        rumble: burst.is_some(),
        let_through: doors.room_sounds[RoomSound::LetThrough],
        reply,
    }))
}
