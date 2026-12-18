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
    current: Samus,
    carried_pose: Pose,
}

impl LateRoomReach {
    #[must_use]
    pub const fn current(&self) -> &Samus {
        &self.current
    }

    #[must_use]
    pub const fn carried_pose(&self) -> Pose {
        self.carried_pose
    }
}

pub fn late_room_reach<R: LateReachReceiver>(
    carried: &Samus,
    completed: Samus,
    receiver: &mut R,
) -> Result<Option<R::Receipt>, R::Refusal> {
    receiver.late_reach(LateRoomReach {
        current: completed,
        carried_pose: carried.choices.latest,
    })
}
