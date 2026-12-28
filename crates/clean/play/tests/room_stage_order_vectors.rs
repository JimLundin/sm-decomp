#![cfg(test)]

use play::{LateReachReceiver, LateRoomReach, late_room_reach};
use player::appearance::{ElevatorReach, StandingClip};
use player::movement::{Choices, Samus};
use player::pose::{Aim, Pose};
use serde::Deserialize;
use types::{Facing, Pair, Position, Side, px};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    late_reach: Vec<LateReachVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ReceiverReads {
    CompletedMovement,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum EarlierPoseFrom {
    CarriedPlayer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum OwnerAnswer {
    Standing,
    Nothing,
    Refused,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LateReachVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    #[serde(rename = "receiver_reads")]
    _receiver_reads: Option<ReceiverReads>,
    earlier_pose_from: Option<EarlierPoseFrom>,
    carried_position: Option<[u16; 2]>,
    completed_position: Option<[u16; 2]>,
    receiver_position: Option<[u16; 2]>,
    late_reach: Option<OwnerAnswer>,
    receiver_visits: Option<usize>,
    result: Option<OwnerAnswer>,
}

#[derive(Debug, PartialEq, Eq)]
enum ReachRefused {
    Refused,
}

struct ReachOwner {
    answer: OwnerAnswer,
    visits: Vec<LateRoomReach>,
}

impl LateReachReceiver for ReachOwner {
    type Receipt = ElevatorReach;
    type Refusal = ReachRefused;

    fn late_reach(
        &mut self,
        player: LateRoomReach,
    ) -> Result<Option<Self::Receipt>, Self::Refusal> {
        self.visits.push(player);
        match self.answer {
            OwnerAnswer::Standing => Ok(Some(STANDING)),
            OwnerAnswer::Nothing => Ok(None),
            OwnerAnswer::Refused => Err(ReachRefused::Refused),
        }
    }
}

const STANDING: ElevatorReach = ElevatorReach {
    side: Side::Right,
    clip: StandingClip::Keeps,
};

const CARRIED_AT: [u16; 2] = [33, 20];
const COMPLETED_AT: [u16; 2] = [34, 20];

fn vectors() -> Vec<LateReachVector> {
    let text = vector_file::read("room-stage-order").expect("expected the late reach vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    file.late_reach
}

fn at([x, y]: [u16; 2]) -> Position {
    Pair {
        x: px(core::num::Wrapping(x)),
        y: px(core::num::Wrapping(y)),
    }
}

fn carried_player(place: [u16; 2]) -> Samus {
    player_with_history(at(place), Facing::Left, Aim::Up)
}

fn completed_player(place: [u16; 2]) -> Samus {
    player_with_history(at(place), Facing::Right, Aim::Down)
}

fn player_with_history(place: Position, facing: Facing, prior_aim: Aim) -> Samus {
    let player = Samus::appears(place, facing).samus;
    let pose = player.pose;
    Samus {
        choices: Choices {
            latest: Pose {
                aim: prior_aim,
                ..pose
            },
            before: Some(pose),
        },
        ..player
    }
}

struct Exchange {
    carried: Samus,
    completed: Samus,
    owner: ReachOwner,
    result: Result<Option<ElevatorReach>, ReachRefused>,
}

fn exchange(carried: Samus, completed: Samus, answer: OwnerAnswer) -> Exchange {
    let mut owner = ReachOwner {
        answer,
        visits: Vec::new(),
    };
    let result = late_room_reach(&carried, completed, &mut owner);
    Exchange {
        carried,
        completed,
        owner,
        result,
    }
}

fn assert_selected(id: &str, done: &Exchange) {
    assert_eq!(done.owner.visits.len(), 1, "{id}: expected one visit");
    let &[received] = done
        .owner
        .visits
        .as_array::<1>()
        .expect("expected one visit");
    assert_eq!(
        *received.current(),
        done.completed,
        "{id}: completed player"
    );
    assert_eq!(
        received.current().choices,
        done.completed.choices,
        "{id}: current choices"
    );
    assert_eq!(
        received.carried_pose(),
        done.carried.choices.latest,
        "{id}: earlier choice"
    );
    assert_ne!(
        received.carried_pose(),
        done.carried.pose,
        "{id}: not the carried pose"
    );
    assert_ne!(
        received.carried_pose(),
        done.completed.choices.latest,
        "{id}: not the current choice"
    );
    assert_ne!(
        received.current().position,
        done.carried.position,
        "{id}: not the carried position"
    );
}

#[test]
fn the_fixture_tells_the_carried_player_from_the_completed_one() {
    let carried = carried_player(CARRIED_AT);
    let completed = completed_player(COMPLETED_AT);
    assert_ne!(carried.position, completed.position);
    assert_ne!(carried.pose, completed.pose);
    assert_ne!(carried.choices, completed.choices);
    assert_ne!(carried.choices.latest, carried.pose);
}

#[test]
fn each_constructed_late_reach_selects_the_completed_player_and_earlier_choice_once() {
    for row in vectors()
        .into_iter()
        .filter(|row| row.source != Source::Recorded)
    {
        check_late_reach(&row);
    }
}

fn check_late_reach(row: &LateReachVector) {
    let id = &row.id;

    let answer = row.late_reach.unwrap_or(OwnerAnswer::Standing);
    let done = exchange(
        carried_player(row.carried_position.unwrap_or(CARRIED_AT)),
        completed_player(row.completed_position.unwrap_or(COMPLETED_AT)),
        answer,
    );
    assert_eq!(
        done.owner.visits.len(),
        row.receiver_visits.unwrap_or(1),
        "{id}: visits"
    );
    assert_reach_result(id, row.result.unwrap_or(OwnerAnswer::Standing), &done);
    if row.earlier_pose_from == Some(EarlierPoseFrom::CarriedPlayer) {
        assert_selected(id, &done);
    }
    if let Some(position) = row.receiver_position {
        assert_eq!(
            done.owner
                .visits
                .first()
                .expect("the receiver was visited")
                .current()
                .position,
            at(position),
            "{id}: receiver position"
        );
    }
}

fn assert_reach_result(id: &str, result: OwnerAnswer, done: &Exchange) {
    match result {
        OwnerAnswer::Standing => assert_eq!(done.result, Ok(Some(STANDING)), "{id}: receipt"),
        OwnerAnswer::Nothing => assert_eq!(done.result, Ok(None), "{id}: no receipt"),
        OwnerAnswer::Refused => {
            assert_eq!(done.result, Err(ReachRefused::Refused), "{id}: refusal");
        }
    }
}

#[test]
fn each_owner_answer_returns_directly_after_one_selected_visit() {
    for (answer, expected) in [
        (OwnerAnswer::Standing, Ok(Some(STANDING))),
        (OwnerAnswer::Nothing, Ok(None)),
        (OwnerAnswer::Refused, Err(ReachRefused::Refused)),
    ] {
        let id = format!("{answer:?}");
        let done = exchange(
            carried_player(CARRIED_AT),
            completed_player(COMPLETED_AT),
            answer,
        );
        assert_eq!(done.result, expected, "{id}: result");
        assert_selected(&id, &done);
    }
}
