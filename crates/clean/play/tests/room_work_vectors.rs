#![cfg(test)]

use hud::{FinishedFrames, FrameCount};
use play::{RoomCounts, RoomPreparation, RoomSequences, RoomTurn, RoomWork};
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
    #[serde(rename = "selected_systems")]
    _selected_systems: Vec<toml::Table>,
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
    arriving: Arriving,
    crossing: CarriedDoors,
    turn: String,
}

#[derive(Deserialize)]
#[serde(from = "bool")]
struct Arriving(RoomPreparation);

impl From<bool> for Arriving {
    fn from(preparing: bool) -> Self {
        Self(RoomPreparation::from(preparing))
    }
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
    _room_turn: Option<String>,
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
    let turn = RoomTurn::of(vector.arriving.0, &vector.crossing.0);
    let chosen = format!("{turn:?}");
    if chosen != vector.turn {
        return Err(format!(
            "{}: chose {chosen}, not {}",
            vector.id, vector.turn
        ));
    }
    if turn.run(ChosenTurn) != Ok(turn) {
        return Err(format!("{}: the port ran another turn", vector.id));
    }
    if turn.run(RefusedTurn) != Err(turn) {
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
    let supplied = match vector.supplied_starting_sequence {
        Some(true) => Some(SUPPLIED),
        Some(false) | None => None,
    };
    let sequences = RoomSequences {
        carried: CARRIED,
        supplied,
    };
    let start = supplied.unwrap_or(CARRIED);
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
