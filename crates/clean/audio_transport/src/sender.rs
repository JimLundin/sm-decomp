use crate::audio::{
    CueAllowance as QueueAllowance, CueId, CueQueue, OfferPermission, Request, SenderProgress,
    SenderState, count_down,
};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU8;
const CLEAR_DELAY_TURNS: u8 = 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub cue: CueId,
    pub allowance: QueueAllowance,
    pub permission: OfferPermission,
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
