#![cfg(test)]

use core::num::Wrapping;

use player::intro_turns::{IntroTurnsState, MissingBody, PoseBodies, PoseHistory};
use player::pose::{Action, Aim, Gun, Legs, Pose};
use serde::Deserialize;
use types::item_controls::ItemControls;
use types::playback::{ScenePhase, TimelinePlace};
use types::weapons::UpdateMode;
use types::{Body, Facing, Pair, Position, Radius, fixed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    item_controls: Option<ItemControls>,
    weapons: Option<UpdateMode>,
    missing_body: Option<PoseName>,
}

#[derive(Clone, Copy, Deserialize)]
enum PoseName {
    StandFront,
    StandLeft,
    LeftwardRun,
    FallLeft,
    RecoilLeft,
}

impl PoseName {
    const fn pose(self) -> Pose {
        let (action, facing) = match self {
            Self::StandFront => (Action::Still, Facing::Screen),
            Self::StandLeft => (Action::Still, Facing::Left),
            Self::LeftwardRun => (Action::Running, Facing::Left),
            Self::FallLeft => (Action::Falling, Facing::Left),
            Self::RecoilLeft => (Action::Recoiling, Facing::Left),
        };
        Pose {
            body: Body::Upright,
            action,
            facing,
            aim: Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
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
    fn scene(self) -> ScenePhase {
        match self {
            Self::Off => ScenePhase::Off,
            Self::Battle => ScenePhase::Battle(TimelinePlace::at_start()),
            Self::Approach => ScenePhase::Approach(TimelinePlace::at_start()),
            Self::Watch => ScenePhase::Watch(TimelinePlace::at_start()),
            Self::BattleLocked => ScenePhase::BattleLocked,
            Self::Released => ScenePhase::Released,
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
        let Some(pose) = pose else {
            return UNPROVIDED_POSE;
        };
        pose.pose()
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
    let Some(entry_pose) = vector.before.pose else {
        panic!("{id}: a turn has her pose at entry");
    };
    let entry_pose = entry_pose.pose();
    let body = EntryBody {
        pose: entry_pose,
        radius: operation.entry_body,
    };
    let entered = state.enter_turn(operation.phase.scene(), entry_pose, &body);
    let output = vector.output.as_ref();
    let expected_missing = output
        .and_then(|o| o.missing_body)
        .map(|p| MissingBody { pose: p.pose() });
    assert_eq!(entered.err(), expected_missing, "{id}: missing body");
    let Ok(answer) = entered else {
        return;
    };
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

fn run(vector: &Vector) -> IntroTurnsState {
    let id = &vector.id;
    match &vector.inputs {
        Operation::Create { creation, made } => {
            assert!(vector.output.is_none(), "{id}: a creation has no output");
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
            assert!(vector.output.is_none(), "{id}: a room start has no output");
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

fn vectors() -> Vec<Vector> {
    let text = vector_file::read("samus-intro-turns").unwrap();
    toml::from_str::<VectorFile>(&text).unwrap().vector
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    for vector in &vectors {
        check_after(&run(vector), vector);
    }
}
