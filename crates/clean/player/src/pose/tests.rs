use super::{Action, Aim, Body, Gun, LandedFrom, Legs, Part, Pose, PoseSet, Turn};
use types::Facing;

const ACTIONS: [Action; 22] = [
    Action::AgainstWall,
    Action::Crouching,
    Action::Falling,
    Action::Jumping,
    Action::Landing(LandedFrom::Jump),
    Action::Landing(LandedFrom::Spin),
    Action::Leaping,
    Action::Moonwalking,
    Action::Morphing,
    Action::Recoiling,
    Action::Rolling,
    Action::Running,
    Action::Spinning,
    Action::StandingUp,
    Action::Still,
    Action::TakingOff,
    Action::Turning(Turn::Fall),
    Action::Turning(Turn::Ground),
    Action::Turning(Turn::Jump),
    Action::Turning(Turn::MoonwalkJump),
    Action::Unmorphing,
    Action::WallJumping,
];

const fn place(action: Action) -> usize {
    match action {
        Action::AgainstWall => 0,
        Action::Crouching => 1,
        Action::Falling => 2,
        Action::Jumping => 3,
        Action::Landing(LandedFrom::Jump) => 4,
        Action::Landing(LandedFrom::Spin) => 5,
        Action::Leaping => 6,
        Action::Moonwalking => 7,
        Action::Morphing => 8,
        Action::Recoiling => 9,
        Action::Rolling => 10,
        Action::Running => 11,
        Action::Spinning => 12,
        Action::StandingUp => 13,
        Action::Still => 14,
        Action::TakingOff => 15,
        Action::Turning(Turn::Fall) => 16,
        Action::Turning(Turn::Ground) => 17,
        Action::Turning(Turn::Jump) => 18,
        Action::Turning(Turn::MoonwalkJump) => 19,
        Action::Unmorphing => 20,
        Action::WallJumping => 21,
    }
}

#[must_use]
pub fn every_pose() -> Vec<Pose> {
    let base = Pose {
        body: Body::Upright,
        action: Action::Still,
        facing: Facing::Left,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    };
    let bodies = [Body::Upright, Body::Crouched, Body::Ball, Body::SpringBall];
    let aims = [
        Aim::Forward,
        Aim::Up,
        Aim::UpForward,
        Aim::DownForward,
        Aim::Down,
    ];
    let facings = [Facing::Left, Facing::Right, Facing::Screen];
    let guns = [Gun::Drawn, Gun::Stowed];
    let strides = [Legs::Striding, Legs::Together];
    let starts = bodies.into_iter().map(|body| Pose { body, ..base });
    let moving = starts.flat_map(|pose| ACTIONS.map(|action| Pose { action, ..pose }));
    let aiming = moving.flat_map(|pose| aims.map(|aim| Pose { aim, ..pose }));
    let facing = aiming.flat_map(|pose| facings.map(|facing| Pose { facing, ..pose }));
    let armed = facing.flat_map(|pose| guns.map(|gun| Pose { gun, ..pose }));
    armed
        .flat_map(|pose| strides.map(|legs| Pose { legs, ..pose }))
        .collect()
}

#[test]
fn the_list_names_each_action_at_its_place() {
    for (at, action) in ACTIONS.into_iter().enumerate() {
        assert_eq!(place(action), at, "{action:?}");
    }
}

#[test]
fn a_part_holds_any_member_the_listed_ones_or_all_the_others() {
    let listed = &[Aim::Up, Aim::Down];
    let aims = [
        Aim::Forward,
        Aim::Up,
        Aim::UpForward,
        Aim::DownForward,
        Aim::Down,
    ];
    let held =
        |part: Part<Aim>| Vec::from_iter(aims.into_iter().filter(|&aim| part.is_allowed(aim)));
    assert_eq!(held(Part::Any), aims);
    assert_eq!(held(Part::OneOf(listed)), [Aim::Up, Aim::Down]);
    assert_eq!(
        held(Part::AnyBut(listed)),
        [Aim::Forward, Aim::UpForward, Aim::DownForward]
    );
}

#[test]
fn a_set_holds_the_poses_whose_every_part_it_holds() {
    let crouched_aiming_up = PoseSet {
        aim: Part::OneOf(&[Aim::Up]),
        ..PoseSet::doing(Part::OneOf(&[Body::Crouched]), &[Action::Still])
    };
    let held = every_pose()
        .into_iter()
        .filter(|&pose| crouched_aiming_up.has_pose(pose));
    for pose in held.clone() {
        assert_eq!(
            (pose.body, pose.action, pose.aim),
            (Body::Crouched, Action::Still, Aim::Up)
        );
    }
    assert_eq!(held.count(), 12, "3 facings, 2 guns, 2 legs");
    assert_eq!(
        every_pose()
            .into_iter()
            .find(|&pose| !PoseSet::ANY.has_pose(pose)),
        None
    );
}
