use player::movement::Samus;
use player::pose::Pose;

pub trait LateReachReceiver {
    type Receipt;
    type Refusal;

    fn late_reach(&mut self, player: LateRoomReach)
    -> Result<Option<Self::Receipt>, Self::Refusal>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LateRoomReach {
    pub current: Samus,
    pub carried_pose: Pose,
}

impl LateRoomReach {
    pub fn reach<R: LateReachReceiver>(
        self,
        receiver: &mut R,
    ) -> Result<Option<R::Receipt>, R::Refusal> {
        receiver.late_reach(self)
    }
}
