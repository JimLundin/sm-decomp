use super::{
    AdvancePress, EncounterReplies, Fault, FrameEnd, IntroContent, IntroReport, MusicReply,
    PendingRoom, PendingRoomCheckpoint, Rules, Script, State, played,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Delivery {
    Opening(State),
    Pending(PendingRoomCheckpoint),
    Ready(State),
}

#[derive(Clone, Copy, Debug)]
pub enum DeliveryCut<'a> {
    Interrupt {
        pressed: AdvancePress,
        music: &'a MusicReply,
    },
    Resume(EncounterReplies),
    Turn(&'a FrameEnd),
}

impl Delivery {
    #[must_use]
    pub const fn state(&self) -> &State {
        match self {
            Self::Opening(state) | Self::Ready(state) => state,
            Self::Pending(pending) => &pending.state,
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        content: &IntroContent,
        rules: Rules,
        cut: DeliveryCut<'_>,
    ) -> Result<Option<IntroReport>, Fault> {
        match (&mut *self, cut) {
            (Self::Opening(state), DeliveryCut::Interrupt { pressed, music }) => {
                let (pending, report) =
                    Script { content, rules }.interrupt(state.clone(), pressed, music)?;
                *self = Self::Pending(pending.checkpoint());
                Ok(Some(report))
            }
            (Self::Pending(pending), DeliveryCut::Resume(replies)) => {
                let (state, report) =
                    PendingRoom::restore(pending.clone()).resume(content, rules, replies);
                *self = Self::Ready(state);
                Ok(Some(report))
            }
            (Self::Ready(state), DeliveryCut::Turn(frame)) => {
                played(state, frame.clone(), content, rules)
            }
            _ => Err(Fault::IntroRoomTurn),
        }
    }
}
