#![cfg(test)]

use core::num::Wrapping;
use player::movement::{
    Bounces, Carry, Choices, Dashing, Direction, DirectionalTravels, FrameBefore, JumpHeld,
    Knockback, Phase, Push, PushFrames, Run, Samus, Seat, TravelDistance, TravelKind,
    TravelledDistances, Vertical,
};
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Turn};
use serde::{Deserialize, Serialize};
use types::{Facing, Position, Side};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SavedMovement {
    samus: Samus,
    distances: TravelledDistances,
}

const SAVED_RUN: Run = Run {
    speed: Wrapping(0x0002_6000),
    way: Side::Left,
    carry: Carry::CarriesOn,
    dash: Wrapping(0x0001_7000),
    dashing: Dashing::On,
};

const SAVED_VERTICAL: Vertical = Vertical {
    speed: Wrapping(0xFFFF_C000),
    phase: Phase::Rising,
    bounces: Bounces::Twice,
};

const SAVED_POSE: player::pose::Pose = player::pose::Pose {
    body: Body::SpringBall,
    action: Action::Falling,
    facing: Facing::Left,
    aim: Aim::Forward,
    gun: Gun::Stowed,
    legs: Legs::Together,
};

const PRIOR_POSE: player::pose::Pose = player::pose::Pose {
    body: Body::Upright,
    action: Action::Still,
    facing: Facing::Right,
    aim: Aim::Forward,
    gun: Gun::Stowed,
    legs: Legs::Together,
};

const fn saved_travel(direction: Direction) -> TravelDistance {
    TravelDistance(Wrapping(match direction {
        Direction::Down => 0x0001_2000,
        Direction::Left => 0xFFFF_C000,
        Direction::Right => 0x0003_E000,
        Direction::Up => 0xFFFD_8000,
    }))
}

fn saved_movement() -> SavedMovement {
    let prior = PRIOR_POSE;
    SavedMovement {
        samus: Samus {
            position: Position {
                x: Wrapping(0x0106_8000),
                y: Wrapping(0x0100_C000),
            },
            run: SAVED_RUN,
            vertical: SAVED_VERTICAL,
            pose: SAVED_POSE,
            choices: Choices {
                latest: prior,
                before: Some(player::pose::Pose {
                    action: Action::Spinning,
                    facing: Facing::Left,
                    ..prior
                }),
            },
            seat: Seat::Seated,
            jump_held: JumpHeld {
                frames: Wrapping(32777),
                before: FrameBefore::LandedOrEnded,
            },
            knockback: Knockback {
                time_left: PushFrames::new(45).unwrap(),
                side: Side::Left,
                push: Some(Push::Down),
            },
            getaway: player::movement::Getaway::Idle,
            getaway_release_speed: Some(Wrapping(0x0001_8000)),
            pending_proposal: None,
        },
        distances: TravelledDistances {
            travels: DirectionalTravels::from_fn(saved_travel),
        },
    }
}

#[test]
fn complete_state_round_trip_and_retention() {
    let saved = saved_movement();
    let encoded = toml::to_string(&saved).expect("complete state serializes as TOML");
    let mut restored: SavedMovement =
        toml::from_str(&encoded).expect("complete state deserializes as TOML");
    assert_eq!(restored, saved, "no remembered value may be dropped");
    restored
        .distances
        .record(TravelKind::Look, Direction::Up, TravelDistance::ZERO);
    assert_eq!(
        restored.distances, saved.distances,
        "a look preserves the interval"
    );
    restored
        .distances
        .record(TravelKind::Walk, Direction::Right, TravelDistance::ZERO);
    for direction in [Direction::Left, Direction::Up, Direction::Down] {
        assert_eq!(
            restored.distances.travels[direction],
            saved.distances.travels[direction]
        );
    }
    assert_eq!(
        restored.distances.travels[Direction::Right],
        TravelDistance::ZERO
    );
    assert_eq!(restored.samus, saved.samus);
}

#[test]
fn default_is_exactly_fresh() {
    let default = TravelledDistances::default();
    assert_eq!(default, TravelledDistances::fresh());
    for (_, travel) in default.travels {
        assert_eq!(travel, TravelDistance::ZERO);
    }
}

#[test]
fn knockback_round_trips_within_its_range() {
    for (frames, push) in [(0, None), (1, Some(Push::Up)), (45, Some(Push::Down))] {
        let base = saved_movement();
        let samus = base.samus;
        let saved = SavedMovement {
            samus: Samus {
                knockback: Knockback {
                    time_left: PushFrames::new(frames).unwrap(),
                    side: Side::Right,
                    push,
                },
                ..samus
            },
            ..base
        };
        let encoded = toml::to_string(&saved).expect("knockback serializes");
        let restored: SavedMovement = toml::from_str(&encoded).expect("knockback deserializes");
        assert_eq!(restored, saved);
    }
    assert_eq!(PushFrames::new(46), None);
    let encoded = toml::to_string(&saved_movement()).expect("state serializes");
    let past = encoded.replace("time_left = 45", "time_left = 46");
    assert_ne!(past, encoded, "the saved push time is written");
    assert_eq!(
        toml::from_str::<SavedMovement>(&past)
            .ok()
            .map(|saved| saved.samus.knockback.time_left),
        None
    );
}

fn payload_poses() -> [player::pose::Pose; 6] {
    let upright = player::pose::Pose {
        body: Body::Upright,
        action: Action::Jumping,
        facing: Facing::Right,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    };
    [
        player::pose::Pose {
            action: Action::Turning(Turn::MoonwalkJump),
            aim: Aim::UpForward,
            ..upright
        },
        player::pose::Pose {
            action: Action::Landing(LandedFrom::Spin),
            ..upright
        },
        player::pose::Pose {
            gun: Gun::Drawn,
            ..upright
        },
        player::pose::Pose {
            legs: Legs::Striding,
            ..upright
        },
        player::pose::Pose {
            action: Action::Recoiling,
            ..upright
        },
        player::pose::Pose {
            action: Action::Leaping,
            ..upright
        },
    ]
}

#[test]
fn pose_payloads_round_trip() {
    for pose in payload_poses() {
        let base = saved_movement();
        let samus = base.samus;
        let saved = SavedMovement {
            samus: Samus { pose, ..samus },
            ..base
        };
        let encoded = toml::to_string(&saved).expect("pose payload serializes");
        let restored: SavedMovement = toml::from_str(&encoded).expect("pose payload deserializes");
        assert_eq!(restored, saved);
    }
}
