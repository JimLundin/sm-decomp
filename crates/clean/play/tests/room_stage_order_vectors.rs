#![cfg(test)]

use play::{LateReachReceiver, LateRoomReach};
use player::appearance::{ElevatorReach, StandingClip};
use player::movement::Samus;
use serde::Deserialize;
use types::{Facing, Pair, Position, Side, px};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    late_reach: Vec<LateReachVector>,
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
enum ReceiverAnswer {
    Refused,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LateReachVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    receiver_reads: Option<ReceiverReads>,
    earlier_pose_from: Option<EarlierPoseFrom>,
    carried_position: Option<[u16; 2]>,
    completed_position: Option<[u16; 2]>,
    receiver_position: Option<[u16; 2]>,
    late_reach: Option<ReceiverAnswer>,
    receiver_visits: Option<usize>,
    result: Option<ReceiverAnswer>,
}

#[derive(Debug, PartialEq, Eq)]
struct ReachRefused;

struct ReachOwner {
    answer: Option<ReceiverAnswer>,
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
            Some(ReceiverAnswer::Refused) => Err(ReachRefused),
            None => Ok(Some(STANDING)),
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

fn player_at(place: [u16; 2], facing: Facing) -> Samus {
    Samus::appears(at(place), facing).samus
}

#[test]
fn the_fixture_tells_the_carried_player_from_the_completed_one() {
    let carried = player_at(CARRIED_AT, Facing::Left);
    let completed = player_at(COMPLETED_AT, Facing::Right);
    assert_ne!(carried.position, completed.position);
    assert_ne!(carried.choices.latest, completed.pose);
}

#[test]
fn each_late_reach_passes_the_completed_player_and_carried_pose_once() {
    for row in vectors() {
        let id = &row.id;
        let carried = player_at(row.carried_position.unwrap_or(CARRIED_AT), Facing::Left);
        let completed = player_at(
            row.completed_position.unwrap_or(COMPLETED_AT),
            Facing::Right,
        );
        let reach = LateRoomReach {
            current: completed,
            carried_pose: carried.choices.latest,
        };
        let mut owner = ReachOwner {
            answer: row.late_reach,
            visits: Vec::new(),
        };
        let result = reach.reach(&mut owner);

        assert_eq!(
            owner.visits.len(),
            row.receiver_visits.unwrap_or(1),
            "{id}: visits"
        );
        match row.result {
            Some(ReceiverAnswer::Refused) => assert_eq!(result, Err(ReachRefused), "{id}: refusal"),
            None => assert_eq!(result, Ok(Some(STANDING)), "{id}: receipt"),
        }
        let [received] = owner.visits[..] else {
            panic!("{id}: expected one visit");
        };
        if row.receiver_reads == Some(ReceiverReads::CompletedMovement) {
            assert_eq!(received.current, completed, "{id}: completed player");
        }
        if row.earlier_pose_from == Some(EarlierPoseFrom::CarriedPlayer) {
            assert_eq!(
                received.carried_pose, carried.choices.latest,
                "{id}: carried pose"
            );
            assert_ne!(
                received.carried_pose, completed.pose,
                "{id}: not the current pose"
            );
        }
        if let Some(position) = row.receiver_position {
            assert_eq!(
                received.current.position,
                at(position),
                "{id}: receiver position"
            );
            assert_ne!(
                received.current.position, carried.position,
                "{id}: not the carried position"
            );
        }
    }
}
