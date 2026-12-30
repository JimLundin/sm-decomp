use player::movement::Samus;
use player::pose::Pose;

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

#[must_use]
pub const fn late_room_reach(carried: &Samus, completed: Samus) -> LateRoomReach {
    LateRoomReach {
        current: completed,
        carried_pose: carried.choices.latest,
    }
}
