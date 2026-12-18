#![cfg(test)]

use flow::{SelectedFrame, SelectedTurn};
use hud::{FinishedFrames, FrameCount};
use play::{RoomCounts, RoomPreparation, RoomSequences, RoomTurn, RoomWork, SelectedSystems};
use rooms::doors::{Door, Doors, Finishing, ItemVisibility, Passage, SlideScreen};
use serde::Deserialize;
use session::modes::WorkStart;
use shared_random::{RandomNumber, RandomSequence, advance_random};
use types::DoorwayId;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    frame_room: Vec<RoomVector>,
    frame_clock: Vec<ClockVector>,
    selected_systems: Vec<SelectedVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    arriving: RoomPreparation,
    crossing: CarriedDoors,
    turn: RoomTurn,
}

#[derive(Deserialize)]
#[serde(from = "bool")]
struct CarriedDoors(Doors);

impl From<bool> for CarriedDoors {
    fn from(crossing: bool) -> Self {
        Self(if crossing {
            Doors::Passing(Passage::through(Door {
                doorway: DoorwayId(0),
                items_dark: ItemVisibility::Visible,
            }))
        } else {
            Doors::Play
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum Completion {
    Overrun,
    Finished,
    Restart,
}

impl Completion {
    const fn finishing(self) -> Finishing {
        match self {
            Self::Overrun => Finishing::Overrun,
            Self::Finished => Finishing::Finished,
            Self::Restart => Finishing::Restarts(SlideScreen::FrontAndSprites),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClockVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "cuts")]
    _cuts: Option<Vec<u32>>,
    #[serde(rename = "room_turn")]
    _room_turn: Option<RoomTurn>,
    work_begins: Option<WorkStart>,
    supplied_starting_sequence: Option<bool>,
    draws_per_cut: Option<usize>,
    retain_supplied_sequence: Option<bool>,
    completion: Option<Completion>,
    before: Option<(u16, u8)>,
    after: Option<(u16, u8)>,
    #[serde(rename = "completed")]
    _completed: Option<bool>,
    #[serde(rename = "prepared")]
    _prepared: Option<bool>,
    #[serde(rename = "published")]
    _published: Option<bool>,
    #[serde(rename = "count_steps_per_cut")]
    _count_steps_per_cut: Option<u32>,
    #[serde(rename = "draws")]
    _draws: Option<Vec<u32>>,
    #[serde(rename = "count_steps")]
    _count_steps: Option<Vec<u32>>,
    #[serde(rename = "offer_admitted")]
    _offer_admitted: Option<bool>,
    #[serde(rename = "permission_restored")]
    _permission_restored: Option<u32>,
    #[serde(rename = "first_presentation")]
    _first_presentation: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Owner {
    Movement,
    Appearance,
    Camera,
    Progress,
    Audio,
    Projectiles,
    Scene,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectedVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cuts")]
    _cuts: Option<Vec<u32>>,
    #[serde(rename = "preceding_owner")]
    _preceding_owner: Option<Owner>,
    #[serde(rename = "reader")]
    _reader: Option<String>,
    selected: Option<Vec<Owner>>,
    visited: Option<Vec<Owner>>,
    refusal: Option<Owner>,
}

fn constructed(source: &str) -> bool {
    source.starts_with("constructed")
}

fn vectors() -> Result<VectorFile, String> {
    toml::from_str(&vector_file::read("room-work")?).map_err(|error| error.to_string())
}

struct ChosenTurn;

impl RoomWork for ChosenTurn {
    type Outcome = RoomTurn;
    type Refusal = ();

    fn preparation(self) -> Result<RoomTurn, ()> {
        Ok(RoomTurn::Preparation)
    }

    fn passage(self) -> Result<RoomTurn, ()> {
        Ok(RoomTurn::Passage)
    }

    fn play(self) -> Result<RoomTurn, ()> {
        Ok(RoomTurn::Play)
    }
}

struct RefusedTurn;

impl RoomWork for RefusedTurn {
    type Outcome = ();
    type Refusal = RoomTurn;

    fn preparation(self) -> Result<(), RoomTurn> {
        Err(RoomTurn::Preparation)
    }

    fn passage(self) -> Result<(), RoomTurn> {
        Err(RoomTurn::Passage)
    }

    fn play(self) -> Result<(), RoomTurn> {
        Err(RoomTurn::Play)
    }
}

fn room_case(vector: &RoomVector) -> Result<(), String> {
    let turn = RoomTurn::of(vector.arriving, &vector.crossing.0);
    if turn != vector.turn {
        return Err(format!(
            "{}: chose {turn:?}, not {:?}",
            vector.id, vector.turn
        ));
    }
    if turn.run(ChosenTurn) != Ok(vector.turn) {
        return Err(format!("{}: the port ran another turn", vector.id));
    }
    if turn.run(RefusedTurn) != Err(vector.turn) {
        return Err(format!(
            "{}: the port's refusal was not returned",
            vector.id
        ));
    }
    Ok(())
}

#[test]
fn constructed_room_turns_visit_the_chosen_turn_once() -> Result<(), String> {
    vectors()?
        .frame_room
        .iter()
        .filter(|vector| constructed(&vector.source))
        .try_for_each(room_case)
}

const CARRIED: RandomSequence = RandomSequence {
    number: RandomNumber(0x1234),
};
const SUPPLIED: RandomSequence = RandomSequence {
    number: RandomNumber(0xBEEF),
};

fn drawn(mut sequence: RandomSequence, draws: usize) -> RandomSequence {
    for _ in 0..draws {
        advance_random(&mut sequence);
    }
    sequence
}

fn opening_case(vector: &ClockVector, work: WorkStart) -> Result<(), String> {
    let supplied = vector.supplied_starting_sequence == Some(true);
    let sequences = RoomSequences {
        carried: CARRIED,
        supplied: supplied.then_some(SUPPLIED),
    };
    let start = if supplied { SUPPLIED } else { CARRIED };
    let expected = drawn(start, vector.draws_per_cut.unwrap_or_default());
    let opening = sequences.opening(work);
    if opening != expected {
        return Err(format!(
            "{}: opened at {opening:?}, not {expected:?}",
            vector.id
        ));
    }
    if vector.retain_supplied_sequence == Some(true) && opening != SUPPLIED {
        return Err(format!("{}: the supplied sequence was not kept", vector.id));
    }
    Ok(())
}

const fn counts((finished, frame): (u16, u8)) -> RoomCounts {
    RoomCounts {
        frame: FrameCount(frame),
        finished: FinishedFrames(finished),
    }
}

fn counts_case(vector: &ClockVector, completion: Completion) -> Result<(), String> {
    let (Some(before), Some(after)) = (vector.before, vector.after) else {
        return Err(format!(
            "{}: a completion needs before and after",
            vector.id
        ));
    };
    let counted = counts(before).after(completion.finishing());
    if counted != counts(after) {
        return Err(format!("{}: counted {counted:?}, not {after:?}", vector.id));
    }
    Ok(())
}

fn clock_case(vector: &ClockVector) -> Result<(), String> {
    match (vector.work_begins, vector.completion) {
        (Some(work), None) => opening_case(vector, work),
        (None, Some(completion)) => counts_case(vector, completion),
        _ => Err(format!(
            "{}: neither an opening nor a completion",
            vector.id
        )),
    }
}

#[test]
fn constructed_room_clock_rows_open_and_count() -> Result<(), String> {
    vectors()?
        .frame_clock
        .iter()
        .filter(|vector| constructed(&vector.source))
        .try_for_each(clock_case)
}

struct Visits {
    visited: Vec<Owner>,
    refusal: Option<Owner>,
}

impl SelectedTurn<Visits> for Owner {
    type Refusal = Self;

    fn visit(self, adapter: &mut Visits) -> Result<(), Self> {
        adapter.visited.push(self);
        if adapter.refusal == Some(self) {
            Err(self)
        } else {
            Ok(())
        }
    }
}

fn selected_frame(selected: &[Owner]) -> SelectedFrame<Owner> {
    let chosen = |owner: Owner| selected.contains(&owner).then_some(owner);
    SelectedFrame {
        systems: SelectedSystems {
            movement: chosen(Owner::Movement),
            appearance: chosen(Owner::Appearance),
            camera: chosen(Owner::Camera),
            progress: chosen(Owner::Progress),
            audio: chosen(Owner::Audio),
            projectiles: chosen(Owner::Projectiles),
        },
        scene: chosen(Owner::Scene),
    }
}

fn selected_case(vector: &SelectedVector) -> Result<(), String> {
    let (Some(selected), Some(expected)) = (&vector.selected, &vector.visited) else {
        return Err(format!("{}: needs selected and visited owners", vector.id));
    };
    let mut visits = Visits {
        visited: Vec::new(),
        refusal: vector.refusal,
    };
    let result = selected_frame(selected).visit(&mut visits);
    if visits.visited != *expected {
        return Err(format!(
            "{}: visited {:?}, not {expected:?}",
            vector.id, visits.visited
        ));
    }
    let refused = vector.refusal.map_or(Ok(()), Err);
    if result != refused {
        return Err(format!("{}: ended {result:?}, not {refused:?}", vector.id));
    }
    Ok(())
}

#[test]
fn constructed_selected_frames_visit_in_order_until_a_refusal() -> Result<(), String> {
    vectors()?
        .selected_systems
        .iter()
        .filter(|vector| constructed(&vector.source))
        .try_for_each(selected_case)
}
