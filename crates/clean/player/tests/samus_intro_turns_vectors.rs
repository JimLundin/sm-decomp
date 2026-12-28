#![cfg(test)]

use core::num::Wrapping;

use player::intro_turns::{EntryLock, IntroTurnsState, MissingBody, PoseBodies, PoseHistory};
use player::pose::{Action, Aim, Body, Gun, Legs, Pose};
use serde::Deserialize;
use types::item_controls::ItemControls;
use types::weapons::UpdateMode;
use types::{Facing, Pair, Position, Radius, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    inputs: Operation,
    after: StateFields,
    output: Option<Output>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    pose: Option<PoseName>,
    radius: Option<[u16; 2]>,
    previous: Option<[u16; 4]>,
    last: Option<PoseName>,
    older: Option<PoseName>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateFields {
    radius: Option<[u16; 2]>,
    previous: Option<[u16; 4]>,
    last: Option<PoseName>,
    older: Option<PoseName>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Operation {
    Create {
        creation: Creation,
        made: PoseName,
    },
    RoomStart {
        place: PoseName,
        placed_previous: [u16; 4],
    },
    Turn(Turn),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Turn {
    phase: Phase,
    entry_body: Option<[u16; 2]>,
    choice: Option<PoseName>,
    place: Option<PoseName>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Creation {
    centre: [u16; 4],
    radius: [u16; 2],
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Output {
    item_controls: Option<ItemControls>,
    weapons: Option<UpdateMode>,
    missing_body: Option<PoseName>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum PoseName {
    StandFront,
    StandLeft,
    LeftwardRun,
    FallLeft,
    RecoilLeft,
}

impl PoseName {
    const fn pose(self) -> Pose {
        let standing = Pose {
            body: Body::Upright,
            action: Action::Still,
            facing: Facing::Left,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        };
        match self {
            Self::StandFront => Pose {
                facing: Facing::Screen,
                ..standing
            },
            Self::StandLeft => standing,
            Self::LeftwardRun => Pose {
                action: Action::Running,
                ..standing
            },
            Self::FallLeft => Pose {
                action: Action::Falling,
                ..standing
            },
            Self::RecoilLeft => Pose {
                action: Action::Recoiling,
                ..standing
            },
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum Phase {
    Off,
    Battle,
    Approach,
    Watch,
    BattleLocked,
    Released,
}

impl Phase {
    fn entry_lock(self) -> EntryLock {
        match self {
            Self::Off | Self::Battle | Self::Approach | Self::Watch | Self::Released => {
                EntryLock::Unlocked
            }
            Self::BattleLocked => EntryLock::Locked,
        }
    }
}

struct EntryBody {
    pose: Pose,
    radius: Option<[u16; 2]>,
}

impl PoseBodies for EntryBody {
    fn radius(&self, pose: Pose) -> Option<Radius> {
        assert_eq!(
            pose, self.pose,
            "the turn read the body of a pose other than its entry's"
        );
        self.radius.map(radius)
    }
}

const fn radius([x, y]: [u16; 2]) -> Radius {
    Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    }
}

fn centre([x, x_fraction, y, y_fraction]: [u16; 4]) -> Position {
    Pair {
        x: fixed(Wrapping(x), x_fraction),
        y: fixed(Wrapping(y), y_fraction),
    }
}

const UNPROVIDED_RADIUS: [u16; 2] = [0, 0];
const UNPROVIDED_CENTRE: [u16; 4] = [0, 0, 0, 0];
const UNPROVIDED_POSE: Pose = Pose {
    body: Body::Upright,
    action: Action::Still,
    facing: Facing::Right,
    aim: Aim::Forward,
    gun: Gun::Stowed,
    legs: Legs::Together,
};

fn state_before(before: &Before) -> IntroTurnsState {
    let remembered = |pose: Option<PoseName>| {
        let Some(selected) = pose else {
            return UNPROVIDED_POSE;
        };
        selected.pose()
    };
    IntroTurnsState {
        radius: radius(before.radius.unwrap_or(UNPROVIDED_RADIUS)),
        poses: PoseHistory {
            last: remembered(before.last),
            older: remembered(before.older),
        },
        previous_centre: centre(before.previous.unwrap_or(UNPROVIDED_CENTRE)),
    }
}

fn turn(state: &mut IntroTurnsState, operation: &Turn, vector: &Vector) {
    let id = &vector.id;
    assert_ne!(
        vector.before.pose, None,
        "{id}: a turn has her pose at entry"
    );
    let entry_pose = vector.before.pose.expect("a turn has her pose at entry");
    let starting_pose = entry_pose.pose();
    let body = EntryBody {
        pose: starting_pose,
        radius: operation.entry_body,
    };
    let entered = state.enter_turn(operation.phase.entry_lock(), starting_pose, &body);
    let output = vector.output.as_ref();
    let expected_missing = output
        .and_then(|o| o.missing_body)
        .map(|p| MissingBody { pose: p.pose() });
    assert_eq!(entered.err(), expected_missing, "{id}: missing body");
    if let Ok(answer) = entered {
        if let Some(place) = operation.place {
            state.place_at_handoff(place.pose());
        }
        state.resolve_choice(operation.choice.map(PoseName::pose));
        if let Some(expected) = output.and_then(|o| o.item_controls) {
            assert_eq!(answer.item_controls, expected, "{id}: item controls");
        }
        if let Some(expected) = output.and_then(|o| o.weapons) {
            assert_eq!(answer.weapons, expected, "{id}: weapons");
        }
    }
}

fn run(vector: &Vector) -> IntroTurnsState {
    let id = &vector.id;
    match &vector.inputs {
        Operation::Create { creation, made } => {
            assert_eq!(vector.output, None, "{id}: a creation has no output");
            IntroTurnsState::created(
                centre(creation.centre),
                made.pose(),
                radius(creation.radius),
            )
        }
        Operation::RoomStart {
            place,
            placed_previous,
        } => {
            assert_eq!(vector.output, None, "{id}: a room start has no output");
            let mut state = state_before(&vector.before);
            state.start_room(place.pose(), centre(*placed_previous));
            state
        }
        Operation::Turn(operation) => {
            let mut state = state_before(&vector.before);
            turn(&mut state, operation, vector);
            state
        }
    }
}

fn check_after(state: &IntroTurnsState, vector: &Vector) {
    let after = &vector.after;
    let id = &vector.id;
    if let Some(expected) = after.radius {
        assert_eq!(state.radius, radius(expected), "{id}: radius");
    }
    if let Some(expected) = after.previous {
        assert_eq!(state.previous_centre, centre(expected), "{id}: previous");
    }
    if let Some(expected) = after.last {
        assert_eq!(state.poses.last, expected.pose(), "{id}: last");
    }
    if let Some(expected) = after.older {
        assert_eq!(state.poses.older, expected.pose(), "{id}: older");
    }
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("samus-intro-turns").expect("the vector file reads")
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    let _ = vector_file::for_each_case(&vectors, |vector| {
        check_after(&run(vector), vector);
    })
    .expect("the vector suite contains cases");
}
