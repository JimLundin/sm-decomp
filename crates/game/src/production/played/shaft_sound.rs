use super::super::sender::Sounds;
use audio_transport::audio::{CueQueue, OfferPermission, Request, SenderProgress, SenderState};
use audio_transport::{CueId, Offer, QueueAllowance};
use boss_ceres_ridley::OverlayTurn;
use rooms::doors::{Report, RoomSound};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub permission: Sounds,
    pub sender: SenderState,
    pub request: Request,
}

impl Default for State {
    fn default() -> Self {
        Self {
            permission: Sounds::Enabled,
            sender: SenderState {
                queue: CueQueue::default(),
                progress: SenderProgress::Ready,
            },
            request: Request::Absent,
        }
    }
}

impl State {
    pub(super) fn next(
        &self,
        turn: Option<OverlayTurn>,
        doors: &Report,
        reply: Option<Request>,
    ) -> Result<(Self, Option<Offer>), super::Fault> {
        let mut next = self.clone();
        if doors.room_sounds[RoomSound::Held] {
            next.permission = Sounds::Disabled;
        }
        let offer = next.offer(turn)?;
        if doors.room_sounds[RoomSound::LetThrough] {
            next.permission = Sounds::Enabled;
        }
        if let Some(reply) = reply {
            audio_transport::serve(&mut next.sender, &mut next.request, reply);
        }
        Ok((next, offer))
    }

    fn offer(&mut self, turn: Option<OverlayTurn>) -> Result<Option<Offer>, super::Fault> {
        let Some(burst) = turn.and_then(|turn| turn.burst) else {
            return Ok(None);
        };
        if burst.sound_limit != 6 {
            return Err(super::Fault::ShaftSoundAllowance);
        }
        let permission = match self.permission {
            Sounds::Enabled => OfferPermission::Enabled,
            Sounds::Disabled => OfferPermission::Disabled,
        };
        let offer = Offer {
            cue: CueId::ShaftExplosion,
            allowance: QueueAllowance::Six,
            permission,
        };
        audio_transport::offer(&mut self.sender.queue, offer);
        Ok(Some(offer))
    }
}

#[cfg(test)]
mod tests;
