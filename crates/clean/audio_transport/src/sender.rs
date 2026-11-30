use core::num;
use types::audio::{CueQueue, OfferPermission, Request, SenderProgress, SenderState, count_down};
use types::cue::Offer;

const CLEAR_DELAY_TURNS: u8 = 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offered {
    pub offer: Offer,
    pub permission: OfferPermission,
}

/// Apply an offer after the caller has found its bank row and selected that group's queue.
/// If the bank has no row for the key, the caller leaves the queues unchanged.
pub fn offer(queue: &mut CueQueue, offered: Offered) {
    if offered.permission == OfferPermission::Enabled
        && queue.len() < usize::from(offered.offer.allowance.get())
    {
        queue.push(offered.offer.cue);
    }
}
pub fn serve(sender: &mut SenderState, line: &mut Request, reply: Request) {
    match sender.progress {
        SenderProgress::Ready => deliver(sender, line),
        SenderProgress::AwaitCue(cue) => {
            if reply == Request::Cue(cue) {
                sender.progress = SenderProgress::ClearDelay(
                    num::NonZeroU8::new(CLEAR_DELAY_TURNS).unwrap_or(num::NonZeroU8::MIN),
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
