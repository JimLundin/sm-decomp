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
impl From<bool> for Sounds {
    fn from(active: bool) -> Self {
        if active {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DemoPlayback {
    Inactive,
    Active,
}
impl From<bool> for DemoPlayback {
    fn from(active: bool) -> Self {
        if active { Self::Active } else { Self::Inactive }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplosionSuppression {
    Inactive,
    Active,
}
impl From<bool> for ExplosionSuppression {
    fn from(active: bool) -> Self {
        if active { Self::Active } else { Self::Inactive }
    }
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
impl QueueAllowance {
    #[must_use]
    pub const fn cues(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Three => 3,
            Self::Six => 6,
            Self::Nine => 9,
            Self::Fifteen => 15,
        }
    }
}
pub fn offer(queue: &mut CueQueue, offer: Offer) {
    if offer.permission == OfferPermission::Enabled
        && queue.len() < usize::from(offer.allowance.cues())
    {
        queue.push(offer.cue);
    }
}
pub const RUMBLE_ALLOWANCE: QueueAllowance = QueueAllowance::Six;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RumbleSender {
    pub permission: Sounds,
    pub sender: SenderState,
    pub request: Request,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RumbleHold {
    Unchanged,
    Hold,
}

impl From<bool> for RumbleHold {
    fn from(active: bool) -> Self {
        if active { Self::Hold } else { Self::Unchanged }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RumbleCue {
    Quiet,
    Burst,
}

impl From<bool> for RumbleCue {
    fn from(active: bool) -> Self {
        if active { Self::Burst } else { Self::Quiet }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RumbleRelease {
    Unchanged,
    LetThrough,
}

impl From<bool> for RumbleRelease {
    fn from(active: bool) -> Self {
        if active {
            Self::LetThrough
        } else {
            Self::Unchanged
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RumbleTurn {
    pub hold: RumbleHold,
    pub cue: RumbleCue,
    pub release: RumbleRelease,
    pub reply: Option<Request>,
}
impl RumbleSender {
    #[must_use]
    pub fn ready(permission: Sounds) -> Self {
        Self {
            permission,
            sender: SenderState {
                queue: CueQueue::default(),
                progress: SenderProgress::Ready,
            },
            request: Request::Absent,
        }
    }
    pub fn turn(&mut self, turn: RumbleTurn) -> Option<Offer> {
        if turn.hold == RumbleHold::Hold {
            self.permission = Sounds::Disabled;
        }
        let rumble = if turn.cue == RumbleCue::Burst {
            let rumble = Offer {
                cue: CueId::ShaftExplosion,
                allowance: RUMBLE_ALLOWANCE,
                permission: OfferCurrent {
                    sounds: self.permission,
                    demo: DemoPlayback::Inactive,
                    power_bomb: ExplosionSuppression::Inactive,
                }
                .permission(),
            };
            offer(&mut self.sender.queue, rumble);
            Some(rumble)
        } else {
            None
        };
        if turn.release == RumbleRelease::LetThrough {
            self.permission = Sounds::Enabled;
        }
        if let Some(reply) = turn.reply {
            serve(&mut self.sender, &mut self.request, reply);
        }
        rumble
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
            let Some(left) = count_down(turns) else {
                sender.progress = SenderProgress::Ready;
                return;
            };
            sender.progress = SenderProgress::ResetDelay(left);
        }
    }
}
fn deliver(sender: &mut SenderState, line: &mut Request) {
    if let Some(cue) = sender.queue.pop_oldest() {
        *line = Request::Cue(cue);
        sender.progress = SenderProgress::AwaitCue(cue);
    } else {
        sender.progress = SenderProgress::Ready;
    }
}
