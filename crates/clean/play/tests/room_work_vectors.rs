#![cfg(test)]

mod passage_fixture;

use core::convert::Infallible;
use core::num::Wrapping;
use std::collections::BTreeMap;

use hud::{FinishedFrames, FrameCount};
use play::{RoomCounts, RoomPreparation, RoomSequences, RoomTurn, RoomWork};
use rooms::doors::{
    Arrival, ArrivalMusic, ArrivalPlacement, ContentsProgress, Door, Doors, EscapeRoute, FadeTime,
    Finishing, ItemVisibility, Passage, PassagePublication, PassageWork, Phase, Rules, Scene,
    SlideScreen, WorkFrames,
};
use serde::Deserialize;
use session::modes::WorkStart;
use shared_random::{RandomNumber, RandomSequence, advance_random};
use types::{DoorwayId, Heading, Pair, px};

use crate::passage_fixture::{dark_palettes, quiet_passage_inputs};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    frame_room: Vec<RoomVector>,
    frame_clock: Vec<ClockVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    arriving: RoomPreparation,
    crossing: CarriedDoors,
    turn: String,
}

#[derive(Clone, Copy, Deserialize)]
enum CarriedDoors {
    Play,
    Passage,
}

impl CarriedDoors {
    fn doors(self) -> Doors {
        match self {
            Self::Play => Doors::Play,
            Self::Passage => Doors::Passing(Passage::through(Door {
                doorway: DoorwayId(0),
                items_dark: ItemVisibility::Visible,
            })),
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum StartingSequence {
    Supplied,
    Carried,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum SequenceRetention {
    Retained,
    Advanced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PreparationReceipt {
    Prepared,
    Unprepared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum QueueReceipt {
    Admitted,
    Refused,
}

#[derive(Deserialize)]
enum RecordedCompletion {
    Overrun,
    Finished,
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
    room_turn: Option<String>,
    work_begins: Option<WorkStart>,
    passage_phase: Option<ClockPassagePhase>,
    random_before: Option<RandomNumber>,
    random_after: Option<RandomNumber>,
    continues: Option<String>,
    supplied_starting_sequence: Option<StartingSequence>,
    draws_per_cut: Option<usize>,
    retain_supplied_sequence: Option<SequenceRetention>,
    completion: Option<Completion>,
    before: Option<RecordedCounts>,
    after: Option<RecordedCounts>,
    #[serde(rename = "completed")]
    _completed: Option<RecordedCompletion>,
    #[serde(rename = "prepared")]
    _prepared: Option<PreparationReceipt>,
    published: Option<PassagePublication>,
    #[serde(rename = "count_steps_per_cut")]
    _steps_per_cut: Option<u32>,
    #[serde(rename = "draws")]
    _draws: Option<Vec<u32>>,
    #[serde(rename = "count_steps")]
    _count_steps: Option<Vec<u32>>,
    #[serde(rename = "offer_admitted")]
    _offer_admitted: Option<QueueReceipt>,
    #[serde(rename = "permission_restored")]
    _permission_restored: Option<u32>,
    #[serde(rename = "first_presentation")]
    _first_presentation: Option<u32>,
}

#[derive(Clone, Copy, Deserialize)]
enum ClockPassagePhase {
    Darkening,
    Arriving,
    Music,
}

impl ClockPassagePhase {
    fn phase(self) -> Phase {
        match self {
            Self::Darkening => Phase::Darkening(FadeTime::START),
            Self::Arriving => Phase::Arriving {
                placed: ArrivalPlacement::Placed,
                n: WorkFrames::HIGHEST,
            },
            Self::Music => Phase::Music {
                started: ArrivalMusic::Waiting,
            },
        }
    }

    fn finishing(self, published: PassagePublication) -> Finishing {
        let passage = Passage {
            phase: self.phase(),
            arrival: Some(Arrival {
                way: Heading::Right,
                view: Pair {
                    x: Wrapping(256),
                    y: Wrapping(0),
                },
                speed: None,
                spawn: None,
                escape_route: EscapeRoute::Elsewhere,
            }),
            ..Passage::through(Door {
                doorway: DoorwayId(0),
                items_dark: ItemVisibility::Visible,
            })
        };
        let origin = Pair {
            x: px(Wrapping(0)),
            y: px(Wrapping(0)),
        };
        let seen = Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        };
        let scene = Scene {
            her: origin,
            seen,
            camera: origin,
            palettes: dark_palettes(),
        };
        let input =
            quiet_passage_inputs(PassageWork::Pending, published, ContentsProgress::BeforeSet);
        Doors::Passing(passage)
            .step(scene, &input, &Rules::default())
            .report
            .finishing
    }
}

fn is_constructed(source: &str) -> bool {
    source.starts_with("constructed")
}

fn vectors() -> Result<VectorFile, String> {
    toml::from_str(&vector_file::read("room-work")?).map_err(|error| error.to_string())
}

struct ChosenTurn;

impl RoomWork for ChosenTurn {
    type Outcome = RoomTurn;
    type Refusal = Infallible;

    fn preparation(self) -> Result<RoomTurn, Infallible> {
        Ok(RoomTurn::Preparation)
    }

    fn passage(self) -> Result<RoomTurn, Infallible> {
        Ok(RoomTurn::Passage)
    }

    fn play(self) -> Result<RoomTurn, Infallible> {
        Ok(RoomTurn::Play)
    }
}

struct RefusedTurn;

impl RoomWork for RefusedTurn {
    type Outcome = Infallible;
    type Refusal = RoomTurn;

    fn preparation(self) -> Result<Infallible, RoomTurn> {
        Err(RoomTurn::Preparation)
    }

    fn passage(self) -> Result<Infallible, RoomTurn> {
        Err(RoomTurn::Passage)
    }

    fn play(self) -> Result<Infallible, RoomTurn> {
        Err(RoomTurn::Play)
    }
}

fn room_case(vector: &RoomVector) {
    let id = &vector.id;
    let turn = RoomTurn::of(vector.arriving, &vector.crossing.doors());
    assert_eq!(format!("{turn:?}"), vector.turn, "{id}: chosen turn");
    assert_eq!(
        turn.run(ChosenTurn),
        Ok(turn),
        "{id}: the port ran another turn"
    );
    assert_eq!(
        turn.run(RefusedTurn),
        Err(turn),
        "{id}: the port's refusal was not returned"
    );
}

#[test]
fn room_turns_visit_the_chosen_turn_once() -> Result<(), String> {
    for vector in &vectors()?.frame_room {
        room_case(vector);
    }
    Ok(())
}

const CARRIED: RandomSequence = RandomSequence {
    number: RandomNumber(0x1234),
};
const SUPPLIED: RandomSequence = RandomSequence {
    number: RandomNumber(0xBEEF),
};

fn drawn(mut sequence: RandomSequence, draws: usize) -> RandomSequence {
    for _ in 0..draws {
        let _ = advance_random(&mut sequence);
    }
    sequence
}

fn opening_case(vector: &ClockVector, work: WorkStart) -> Result<(), String> {
    let supplied = match vector.supplied_starting_sequence {
        Some(StartingSequence::Supplied) => Some(SUPPLIED),
        Some(StartingSequence::Carried) | None => None,
    };
    let sequences = RoomSequences {
        carried: CARRIED,
        supplied,
    };
    let start = supplied.unwrap_or(CARRIED);
    let expected = drawn(start, vector.draws_per_cut.unwrap_or_default());
    let opening = sequences.opening(work);
    assert_eq!(opening, expected, "{}: opening", vector.id);
    if vector.retain_supplied_sequence == Some(SequenceRetention::Retained) && opening != SUPPLIED {
        Err(format!("{}: the supplied sequence was not kept", vector.id))
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
struct RecordedCounts {
    finished: u16,
    frame: u8,
}

const fn counts(recorded: RecordedCounts) -> RoomCounts {
    RoomCounts {
        frame: FrameCount(recorded.frame),
        finished: FinishedFrames(recorded.finished),
    }
}

fn counts_case(
    vector: &ClockVector,
    before: RoomCounts,
    finishing: Finishing,
) -> Result<RoomCounts, String> {
    let after = vector
        .after
        .ok_or_else(|| format!("{}: a completion needs after", vector.id))?;
    let counted = before.after(finishing);
    assert_eq!(counted, counts(after), "{}: counted", vector.id);
    Ok(counted)
}

fn clock_case(vector: &ClockVector) -> Result<(), String> {
    match (vector.work_begins, vector.completion) {
        (Some(work), None) => opening_case(vector, work),
        (None, Some(completion)) => {
            let before = counts(
                vector
                    .before
                    .ok_or_else(|| format!("{}: a completion needs before", vector.id))?,
            );
            let finishing = match (vector.published, completion) {
                (Some(publication), _) => ClockPassagePhase::Arriving.finishing(publication),
                (None, finished) => finished.finishing(),
            };
            assert_eq!(
                finishing,
                completion.finishing(),
                "{}: finishing",
                vector.id
            );
            counts_case(vector, before, finishing).and(Ok(()))
        }
        _ => Err(format!(
            "{}: neither an opening nor a completion",
            vector.id
        )),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CarriedClock {
    random: RandomSequence,
    counts: RoomCounts,
}

fn passage_opening(vector: &ClockVector, before: RandomSequence) -> RandomSequence {
    let id = &vector.id;
    let work = vector.work_begins.expect("the platform's work start");
    let opening = RoomSequences {
        carried: before,
        supplied: None,
    }
    .opening(work);
    assert_eq!(
        opening.number,
        vector.random_after.expect("the number after the cut"),
        "{id}: opening"
    );
    assert_eq!(
        opening,
        drawn(before, vector.draws_per_cut.expect("opening draws")),
        "{id}: draws"
    );
    opening
}

fn carried_before(vector: &ClockVector, continued: Option<CarriedClock>) -> CarriedClock {
    let id = &vector.id;
    assert_eq!(
        vector.room_turn.as_deref(),
        Some("Passage"),
        "{id}: room turn"
    );
    let expected_random = RandomSequence {
        number: vector
            .random_before
            .expect("the live number before the cut"),
    };
    let expected_counts = counts(vector.before.expect("the counts before the cut"));
    let CarriedClock {
        random: before,
        counts: before_counts,
    } = match continued {
        Some(carried) => carried,
        None => CarriedClock {
            random: expected_random,
            counts: expected_counts,
        },
    };
    assert_eq!(
        before, expected_random,
        "{id}: carried sequence before this cut"
    );
    assert_eq!(
        before_counts, expected_counts,
        "{id}: carried counts before this cut"
    );
    CarriedClock {
        random: before,
        counts: before_counts,
    }
}

fn passage_clock_case(
    vector: &ClockVector,
    phase: ClockPassagePhase,
    continued: Option<CarriedClock>,
) -> CarriedClock {
    let id = &vector.id;
    let CarriedClock {
        random: before,
        counts: before_counts,
    } = carried_before(vector, continued);
    let opening = passage_opening(vector, before);
    let finishing = phase.finishing(vector.published.expect("the publication result"));
    assert_eq!(
        finishing,
        vector
            .completion
            .expect("the completion report")
            .finishing(),
        "{id}: finish"
    );
    let after = counts_case(vector, before_counts, finishing).unwrap();
    CarriedClock {
        random: opening,
        counts: after,
    }
}

#[test]
fn constructed_room_clock_rows_open_and_count() -> Result<(), String> {
    let _ = vectors()?
        .frame_clock
        .iter()
        .filter(|vector| is_constructed(&vector.source))
        .try_fold(BTreeMap::new(), clock_step)?;
    Ok(())
}

fn clock_step(
    completed: BTreeMap<String, CarriedClock>,
    vector: &ClockVector,
) -> Result<BTreeMap<String, CarriedClock>, String> {
    match vector.passage_phase {
        Some(phase) => Ok(passage_step(completed, vector, phase)),
        None => clock_case(vector).map(|()| completed),
    }
}

fn earlier_clock(completed: &BTreeMap<String, CarriedClock>, id: &str) -> CarriedClock {
    completed
        .get(id)
        .copied()
        .expect("a continued clock follows its earlier vector")
}

fn passage_step(
    mut completed: BTreeMap<String, CarriedClock>,
    vector: &ClockVector,
    phase: ClockPassagePhase,
) -> BTreeMap<String, CarriedClock> {
    let previous = vector
        .continues
        .as_deref()
        .map(|id| earlier_clock(&completed, id));
    let after = passage_clock_case(vector, phase, previous);
    assert_eq!(
        completed.insert(vector.id.clone(), after),
        None,
        "duplicate clock vector {}",
        vector.id
    );
    completed
}
