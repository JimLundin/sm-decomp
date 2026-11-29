//! The CPU side of the shaft burst's Ambient sender. The platform supplies its reply reads.

use super::super::sender::Sounds;
use audio_transport::{CueId, Offer, QueueAllowance};
use boss_ceres_ridley::OverlayTurn;
use types::audio::{CueQueue, OfferPermission, Request, SenderProgress, SenderState};
use world_doors::{Report, RoomSound};

/// The room's sound permission and the shaft cue group's carried CPU state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// Permission from the passage's hold and release.
    pub permission: Sounds,
    /// The current Ambient FIFO and sender progress.
    pub sender: SenderState,
    /// The request currently presented to audio.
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
        // Brightening can run the actor on the same cut that releases the hold.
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
