use crate::audio::{
    CueAllowance as QueueAllowance, CueId, CueQueue, OfferPermission, Request, SenderProgress,
    SenderState, count_down,
};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU8;
use types::{SoundIdentity, SoundLibrary, SoundRequest};
const CLEAR_DELAY_TURNS: u8 = 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub cue: CueId,
    pub allowance: QueueAllowance,
    pub permission: OfferPermission,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sounds {
    Enabled,
    Disabled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DemoPlayback {
    Inactive,
    Active,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplosionSuppression {
    Inactive,
    Active,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfferCurrent {
    pub sounds: Sounds,
    pub demo: DemoPlayback,
    pub power_bomb: ExplosionSuppression,
}
impl OfferCurrent {
    #[must_use]
    pub const fn permission(self) -> OfferPermission {
        match (self.sounds, self.demo, self.power_bomb) {
            (Sounds::Disabled, _, _) => OfferPermission::Disabled,
            (Sounds::Enabled, DemoPlayback::Active, _) => OfferPermission::Demo,
            (Sounds::Enabled, DemoPlayback::Inactive, ExplosionSuppression::Active) => {
                OfferPermission::Explosion
            }
            (Sounds::Enabled, DemoPlayback::Inactive, ExplosionSuppression::Inactive) => {
                OfferPermission::Enabled
            }
        }
    }
}
const PRODUCED: [(SoundRequest, CueId, QueueAllowance); 1] = [(
    SoundRequest {
        identity: SoundIdentity::SamusLandedOrWallJumped,
        library: SoundLibrary::Library3,
        queue_allowance: types::QueueAllowance(6),
    },
    CueId::Land,
    QueueAllowance::Six,
)];
impl Offer {
    #[must_use]
    pub fn produced(request: SoundRequest, permission: OfferPermission) -> Option<Self> {
        PRODUCED
            .iter()
            .find(|(known, ..)| *known == request)
            .map(|&(_, cue, allowance)| Self {
                cue,
                allowance,
                permission,
            })
    }
}
pub fn offer(queue: &mut CueQueue, offer: Offer) {
    let allowed = match offer.allowance {
        QueueAllowance::One => 1,
        QueueAllowance::Three => 3,
        QueueAllowance::Six => 6,
        QueueAllowance::Nine => 9,
        QueueAllowance::Fifteen => 15,
    };
    if offer.permission == OfferPermission::Enabled && queue.len() < allowed {
        queue.push(offer.cue);
    }
}
pub fn serve(sender: &mut SenderState, line: &mut Request, reply: Request) {
    match sender.progress {
        SenderProgress::Ready => deliver(sender, line),
        SenderProgress::AwaitCue(cue) => {
            if reply == Request::Cue(cue) {
                sender.progress = SenderProgress::ClearDelay(
                    NonZeroU8::new(CLEAR_DELAY_TURNS).unwrap_or(NonZeroU8::MIN),
                );
            } else {
                *line = Request::Cue(cue);
            }
        }
        SenderProgress::ClearDelay(turns) => {
            if let Some(left) = count_down(turns) {
                sender.progress = SenderProgress::ClearDelay(left);
            } else {
                *line = Request::Absent;
                sender.progress = SenderProgress::AwaitClear;
            }
        }
        SenderProgress::AwaitClear => {
            if reply == Request::Absent {
                deliver(sender, line);
            } else {
                *line = Request::Absent;
            }
        }
        SenderProgress::ResetDelay(turns) => {
            sender.progress =
                count_down(turns).map_or(SenderProgress::Ready, SenderProgress::ResetDelay);
        }
    }
}
fn deliver(sender: &mut SenderState, line: &mut Request) {
    sender.progress = sender
        .queue
        .pop_oldest()
        .map_or(SenderProgress::Ready, |cue| {
            *line = Request::Cue(cue);
            SenderProgress::AwaitCue(cue)
        });
}
