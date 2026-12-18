#![cfg(test)]

use core::cell::RefCell;
use core::num::Wrapping;
use play::{
    ContactGeometry, DoorExport, DoorExportReceipt, EncounteredPlayerTurn, FrameStartBlocking,
    OwnerCandidate, PassageCut, PassageRefusal, PlayerPresence, PopulationEncounter, PopulationHit,
    PopulationOffer, PopulationOpportunity, PopulationReceipt, PopulationTurn, PopulationView,
    RunningCut, RunningRefusal, ScheduledTurn,
};
use rooms::doors::{
    Activity, Door, Doors, FadeTime, ItemVisibility, Passage, PassageWork, Phase, Report,
};
use serde::{Deserialize, Deserializer};
use session::modes::WorkStart;
use types::{DoorwayId, Hit, Hitbox, Pair, Position, PushFrames, Px, Side, WholeEnergy};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    running: Vec<RunningVector>,
    passage: Vec<PassageVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunningVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    population: Admission,
    player: Admission,
    refused: Option<String>,
    trace: Vec<String>,
    owner_inputs: Option<String>,
    #[serde(deserialize_with = "contact_geometry")]
    contact_geometry: ContactGeometry,
    offered_reply: String,
    player_received: Option<String>,
    returned: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassageVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    phase: String,
    work_start: String,
    fade_ready: PassageWork,
    #[serde(rename = "reported_enemies", deserialize_with = "exported_report")]
    report: Report,
    refused: Option<String>,
    trace: Vec<String>,
    owner_inputs: Option<String>,
    returned: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Admission {
    Admitted,
    Held,
}

impl From<bool> for Admission {
    fn from(admitted: bool) -> Self {
        if admitted { Self::Admitted } else { Self::Held }
    }
}

fn contact_geometry<'de, D: Deserializer<'de>>(wire: D) -> Result<ContactGeometry, D::Error> {
    bool::deserialize(wire).map(ContactGeometry::from)
}

/// The door report the export accepts, granting the actors when the vector says so.
fn exported_report<'de, D: Deserializer<'de>>(wire: D) -> Result<Report, D::Error> {
    let enemies = bool::deserialize(wire)?;
    let mut report = Report::play();
    report.runs[Activity::Enemies] = enemies;
    Ok(report)
}

fn vectors() -> VectorFile {
    let text =
        vector_file::read("population-schedule").expect("expected the population schedule vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    assert_eq!(
        (file.running.len(), file.passage.len()),
        (8, 8),
        "the sixteen schedule cases"
    );
    file
}

// The owner's local inputs: the random sequence and the palette, each marked by the
// operations that advanced it.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RandomMarker(Vec<&'static str>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PaletteMarker(Vec<&'static str>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct OwnerInputs {
    random: RandomMarker,
    palette: PaletteMarker,
}

const ACTORS_RANDOM: &str = "actors drew randoms";
const ACTORS_PALETTE: &str = "actors wrote colours";
const EXPORT_PALETTE: &str = "door exported colours";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Actors,
    Export,
}

impl Operation {
    fn apply(self, inputs: &mut OwnerInputs) {
        match self {
            Self::Actors => {
                inputs.random.0.push(ACTORS_RANDOM);
                inputs.palette.0.push(ACTORS_PALETTE);
            }
            Self::Export => inputs.palette.0.push(EXPORT_PALETTE),
        }
    }
}

fn carried() -> OwnerInputs {
    OwnerInputs {
        random: RandomMarker(Vec::from(["carried random"])),
        palette: PaletteMarker(Vec::from(["carried colours"])),
    }
}

fn after(operations: &[Operation]) -> OwnerInputs {
    let mut inputs = carried();
    for operation in operations {
        operation.apply(&mut inputs);
    }
    inputs
}

fn owner_inputs_named(name: &str) -> OwnerInputs {
    after(match name {
        "Carried" => &[],
        "AfterPopulation" => &[Operation::Actors],
        "AfterExport" => &[Operation::Export],
        "PopulationThenExport" => &[Operation::Actors, Operation::Export],
        "ExportThenPopulation" => &[Operation::Export, Operation::Actors],
        other => panic!("unknown owner inputs {other}"),
    })
}

// What each double received, in the order it was offered.

#[derive(Clone, Debug, PartialEq, Eq)]
enum Received {
    Population {
        offer: PopulationOffer,
        inputs: OwnerInputs,
    },
    Staged(OwnerCandidate<ActorCandidate, DeferredDraws>),
    Player(PopulationEncounter),
    Export {
        doors: Doors,
        fade: PassageWork,
        inputs: OwnerInputs,
    },
}

type Log = RefCell<Vec<Received>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Accepts,
    Refuses,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ActorCandidate(PopulationOpportunity);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DeferredDraws(PopulationOpportunity);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ActorRefusal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlayerCandidate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlayerRefusal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExportCandidate;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExportRefusal;

struct Actors<'a> {
    log: &'a Log,
    reply: PopulationEncounter,
    answer: Answer,
}

impl PopulationTurn for Actors<'_> {
    type Inputs = OwnerInputs;
    type Candidate = ActorCandidate;
    type Deferred = DeferredDraws;
    type Refusal = ActorRefusal;

    fn turn(
        self,
        offer: PopulationOffer,
        inputs: &mut OwnerInputs,
    ) -> Result<PopulationReceipt<ActorCandidate, DeferredDraws>, ActorRefusal> {
        let mut log = self.log.borrow_mut();
        log.push(Received::Population {
            offer,
            inputs: inputs.clone(),
        });
        Operation::Actors.apply(inputs);
        let owner = OwnerCandidate {
            candidate: ActorCandidate(offer.opportunity),
            deferred: DeferredDraws(offer.opportunity),
        };
        log.push(Received::Staged(owner.clone()));
        match self.answer {
            Answer::Accepts => Ok(PopulationReceipt {
                owner,
                encounter: self.reply,
            }),
            Answer::Refuses => Err(ActorRefusal),
        }
    }
}

struct Movement<'a> {
    log: &'a Log,
    answer: Answer,
}

impl EncounteredPlayerTurn for Movement<'_> {
    type Candidate = PlayerCandidate;
    type Refusal = PlayerRefusal;

    fn turn(self, encounter: &PopulationEncounter) -> Result<PlayerCandidate, PlayerRefusal> {
        self.log
            .borrow_mut()
            .push(Received::Player(encounter.clone()));
        match self.answer {
            Answer::Accepts => Ok(PlayerCandidate),
            Answer::Refuses => Err(PlayerRefusal),
        }
    }
}

struct Export<'a> {
    log: &'a Log,
    report: Report,
    answer: Answer,
}

impl DoorExport for Export<'_> {
    type Inputs = OwnerInputs;
    type Candidate = ExportCandidate;
    type Refusal = ExportRefusal;

    fn export(
        self,
        doors: &Doors,
        fade: PassageWork,
        inputs: &mut OwnerInputs,
    ) -> Result<DoorExportReceipt<ExportCandidate>, ExportRefusal> {
        self.log.borrow_mut().push(Received::Export {
            doors: doors.clone(),
            fade,
            inputs: inputs.clone(),
        });
        Operation::Export.apply(inputs);
        match self.answer {
            Answer::Accepts => Ok(DoorExportReceipt {
                candidate: ExportCandidate,
                report: self.report,
            }),
            Answer::Refuses => Err(ExportRefusal),
        }
    }
}

fn answer(refused: Option<&str>, owner: &str) -> Answer {
    if refused == Some(owner) {
        Answer::Refuses
    } else {
        Answer::Accepts
    }
}

fn admitted<T>(turn: T, admission: Admission) -> ScheduledTurn<T> {
    match admission {
        Admission::Admitted => ScheduledTurn::Admitted(turn),
        Admission::Held => ScheduledTurn::Held,
    }
}

// The population's reply contents.

const START: Pair<u16> = Pair {
    x: 0x0123,
    y: 0x0456,
};
const START_FRACTIONS: Pair<u16> = Pair {
    x: 0x4000,
    y: 0x8000,
};
const HIT_PUSH: u8 = 10;
const HIT_WORTH: u16 = 15;
const BLOCKER_CENTRE: Pair<u16> = Pair { x: 0x80, y: 0xA0 };
const BLOCKER_RADIUS: Pair<u16> = Pair { x: 8, y: 16 };

fn start() -> Position {
    Pair {
        x: types::fixed(Wrapping(START.x), START_FRACTIONS.x),
        y: types::fixed(Wrapping(START.y), START_FRACTIONS.y),
    }
}

fn selected_hit() -> PopulationHit {
    PopulationHit {
        hit: Hit {
            side: Side::Left,
            push: PushFrames::new(HIT_PUSH).expect("expected a push in range"),
        },
        worth: WholeEnergy::new(HIT_WORTH).expect("expected a worth in range"),
    }
}

fn px(pair: Pair<u16>) -> Pair<Px> {
    Pair {
        x: Wrapping(pair.x),
        y: Wrapping(pair.y),
    }
}

fn blocker() -> Hitbox {
    Hitbox {
        centre: px(BLOCKER_CENTRE),
        radius: px(BLOCKER_RADIUS),
    }
}

fn encounter_named(name: &str) -> PopulationEncounter {
    match name {
        "ContactAndBlocking" => PopulationEncounter {
            hit: Some(selected_hit()),
            blocking: FrameStartBlocking(Vec::from([blocker()])),
        },
        "Blocking" => PopulationEncounter {
            hit: None,
            blocking: FrameStartBlocking(Vec::from([blocker()])),
        },
        "Quiet" => PopulationEncounter::QUIET,
        other => panic!("unknown population reply {other}"),
    }
}

fn traced(log: &[Received]) -> Vec<&'static str> {
    log.iter()
        .filter_map(|received| match received {
            Received::Population { offer, .. } => Some(match offer.opportunity {
                PopulationOpportunity::BeforePlayer => "PopulationBeforePlayer",
                PopulationOpportunity::BeforeExport => "PopulationBeforeExport",
                PopulationOpportunity::AfterExport => "PopulationAfterExport",
            }),
            Received::Player(_) => Some("Player"),
            Received::Export { .. } => Some("Export"),
            Received::Staged(_) => None,
        })
        .collect()
}

fn offers(log: &[Received]) -> Vec<PopulationOffer> {
    log.iter()
        .filter_map(|received| match received {
            Received::Population { offer, .. } => Some(*offer),
            Received::Staged(_) | Received::Player(_) | Received::Export { .. } => None,
        })
        .collect()
}

fn staged(log: &[Received]) -> Vec<OwnerCandidate<ActorCandidate, DeferredDraws>> {
    log.iter()
        .filter_map(|received| match received {
            Received::Staged(owner) => Some(owner.clone()),
            Received::Population { .. } | Received::Player(_) | Received::Export { .. } => None,
        })
        .collect()
}

/// Each offered operation received the inputs the earlier operations left.
fn assert_received_inputs(id: &str, log: &[Received]) {
    let mut expected = carried();
    for received in log {
        match received {
            Received::Population { inputs, .. } => {
                assert_eq!(inputs, &expected, "{id}: actors read the local inputs");
                Operation::Actors.apply(&mut expected);
            }
            Received::Export { inputs, .. } => {
                assert_eq!(inputs, &expected, "{id}: export read the local inputs");
                Operation::Export.apply(&mut expected);
            }
            Received::Player(_) | Received::Staged(_) => {}
        }
    }
}

struct RunningCase {
    log: Vec<Received>,
    result: play::RunningOutcome<Actors<'static>, Movement<'static>>,
}

fn run_running(row: &RunningVector, carried_inputs: OwnerInputs) -> RunningCase {
    let log = &Log::default();
    let refused = row.refused.as_deref();
    let cut = RunningCut {
        population: admitted(
            Actors {
                log,
                reply: encounter_named(&row.offered_reply),
                answer: answer(refused, "Population"),
            },
            row.population,
        ),
        player: admitted(
            Movement {
                log,
                answer: answer(refused, "Player"),
            },
            row.player,
        ),
        start: start(),
        contact_geometry: row.contact_geometry,
    };
    let result = cut.run(carried_inputs);
    RunningCase {
        log: log.take(),
        result,
    }
}

#[test]
fn each_running_cut_offers_the_population_before_the_player() {
    for row in &vectors().running {
        let id = &row.id;
        let original = carried();
        let RunningCase { log, result } = run_running(row, original.clone());
        assert_eq!(traced(&log), row.trace, "{id}: trace");
        assert_received_inputs(id, &log);
        assert_eq!(original, carried(), "{id}: the caller's owner inputs");

        for offer in offers(&log) {
            assert_eq!(
                offer.view,
                PopulationView {
                    start: start(),
                    presence: PlayerPresence::Ordinary(row.contact_geometry),
                },
                "{id}: the ordinary view"
            );
            assert_eq!(offer.contact_geometry(), row.contact_geometry, "{id}");
        }
        let player_received: Vec<_> = log
            .iter()
            .filter_map(|received| match received {
                Received::Player(encounter) => Some(encounter.clone()),
                Received::Population { .. } | Received::Staged(_) | Received::Export { .. } => None,
            })
            .collect();
        let expected_player: Vec<_> = row
            .player_received
            .iter()
            .map(|name| encounter_named(name))
            .collect();
        assert_eq!(player_received, expected_player, "{id}: player received");

        match (row.refused.as_deref(), result) {
            (None, Ok(candidates)) => {
                let mut returned = Vec::new();
                if let Some(owner) = candidates.population {
                    assert_eq!(
                        owner,
                        OwnerCandidate {
                            candidate: ActorCandidate(PopulationOpportunity::BeforePlayer),
                            deferred: DeferredDraws(PopulationOpportunity::BeforePlayer),
                        },
                        "{id}: the population candidate"
                    );
                    returned.extend(["Population", "Deferred"]);
                }
                if let Some(player) = candidates.player {
                    assert_eq!(player, PlayerCandidate, "{id}");
                    returned.push("Player");
                }
                assert_eq!(returned, row.returned, "{id}: returned fields");
                let expected = owner_inputs_named(row.owner_inputs.as_deref().unwrap());
                assert_eq!(candidates.inputs, expected, "{id}: owner inputs");
            }
            (Some(refused), Err(refusal)) => {
                let expected = match refused {
                    "Population" => RunningRefusal::Population(ActorRefusal),
                    "Player" => RunningRefusal::Player(PlayerRefusal),
                    other => panic!("{id}: unknown refusing owner {other}"),
                };
                assert_eq!(refusal, expected, "{id}: the refusing owner");
                assert!(row.returned.is_empty(), "{id}: returns nothing");
                assert!(row.owner_inputs.is_none(), "{id}: no owner inputs");
                assert_eq!(staged(&log).len(), 1, "{id}: actors staged their payload");
            }
            (refused, result) => panic!("{id}: expected {refused:?}, got {result:?}"),
        }
    }
}

fn running_row(id: &str) -> RunningVector {
    vectors()
        .running
        .into_iter()
        .find(|row| row.id == id)
        .unwrap_or_else(|| panic!("expected the vector {id}"))
}

#[test]
fn movement_receives_the_selected_hit_its_worth_and_the_frame_start_blocking() {
    let RunningCase { log, result } =
        run_running(&running_row("C-running-population-and-player"), carried());
    let Some(Received::Player(encounter)) = log.iter().find(|r| matches!(r, Received::Player(_)))
    else {
        panic!("expected movement to run");
    };
    let hit = encounter.hit.expect("expected the selected hit");
    assert_eq!(hit.hit.side, Side::Left, "the hit's side");
    assert_eq!(hit.hit.push.get(), HIT_PUSH, "the hit's push");
    assert_eq!(u16::from(hit.worth), HIT_WORTH, "the hit's energy worth");
    let [blocking] = &encounter.blocking.0[..] else {
        panic!("expected one blocking box");
    };
    assert_eq!(blocking.centre, px(BLOCKER_CENTRE), "blocking centre");
    assert_eq!(blocking.radius, px(BLOCKER_RADIUS), "blocking radius");
    assert!(result.is_ok());
}

#[test]
fn a_quiet_population_gives_a_candidate_and_a_held_one_gives_none() {
    let quiet = run_running(&running_row("C-running-quiet-population"), carried());
    let held = run_running(&running_row("C-running-population-held"), carried());
    let quiet = quiet.result.expect("expected the quiet cut");
    let held = held.result.expect("expected the held cut");
    assert!(
        quiet.population.is_some(),
        "the quiet population's candidate"
    );
    assert!(held.population.is_none(), "a held population's candidate");
    assert_eq!(quiet.player, held.player, "both players ran");
}

#[test]
fn a_locked_elevator_withholds_contact_geometry_where_the_pad_keeps_it() {
    let locked = run_running(&running_row("C-running-player-held"), carried());
    let pad = run_running(&running_row("C-running-pad-player-held"), carried());
    let [locked_offer] = offers(&locked.log)[..] else {
        panic!("expected one locked offer");
    };
    let [pad_offer] = offers(&pad.log)[..] else {
        panic!("expected one pad offer");
    };
    assert_eq!(locked_offer.contact_geometry(), ContactGeometry::Withheld);
    assert_eq!(pad_offer.contact_geometry(), ContactGeometry::Available);
    assert_eq!(locked_offer.view.start, pad_offer.view.start, "one start");
    let (locked, pad) = (locked.result.unwrap(), pad.result.unwrap());
    assert_eq!((locked.player, pad.player), (None, None), "movement held");
    assert_eq!(locked.population, pad.population, "both populations ran");
}

// Passage cuts.

fn doors_in(phase: &str) -> Doors {
    let mut passage = Passage::through(Door {
        doorway: DoorwayId(0),
        items_dark: ItemVisibility::Visible,
    });
    passage.phase = match phase {
        "Brightening" => Phase::Brightening(FadeTime::START),
        "OtherPassage" => Phase::Darkening(FadeTime::START),
        other => panic!("unknown passage phase {other}"),
    };
    Doors::Passing(passage)
}

fn work_start_named(name: &str) -> WorkStart {
    match name {
        "Began" => WorkStart::Began,
        "Continues" => WorkStart::Continues,
        other => panic!("unknown work start {other}"),
    }
}

struct PassageCase {
    log: Vec<Received>,
    result: play::PassageOutcome<Actors<'static>, Export<'static>>,
}

fn run_passage(row: &PassageVector) -> PassageCase {
    let log = &Log::default();
    let refused = row.refused.as_deref();
    let cut = PassageCut {
        doors: doors_in(&row.phase),
        work: work_start_named(&row.work_start),
        fade: row.fade_ready,
        start: start(),
        population: Actors {
            log,
            reply: encounter_named("ContactAndBlocking"),
            answer: answer(refused, "Population"),
        },
        export: Export {
            log,
            report: row.report.clone(),
            answer: answer(refused, "Export"),
        },
    };
    let original = carried();
    let result = cut.run(original.clone());
    assert_eq!(original, carried(), "{}: the caller's owner inputs", row.id);
    PassageCase {
        log: log.take(),
        result,
    }
}

#[test]
fn each_passage_cut_offers_the_population_on_its_side_of_the_door_export() {
    for row in &vectors().passage {
        let id = &row.id;
        let PassageCase { log, result } = run_passage(row);
        assert_eq!(traced(&log), row.trace, "{id}: trace");
        assert_received_inputs(id, &log);

        let offered = offers(&log);
        for offer in &offered {
            assert_eq!(
                offer.view,
                PopulationView {
                    start: start(),
                    presence: PlayerPresence::Passage,
                },
                "{id}: the frame-start passage view"
            );
            assert_eq!(offer.contact_geometry(), ContactGeometry::Withheld, "{id}");
        }
        for received in &log {
            if let Received::Export { doors, fade, .. } = received {
                assert_eq!(doors, &doors_in(&row.phase), "{id}: the starting doors");
                assert_eq!(*fade, row.fade_ready, "{id}: the fade's PassageWork");
            }
        }

        match (row.refused.as_deref(), result) {
            (None, Ok(candidates)) => {
                let mut returned = Vec::new();
                if let Some(owner) = candidates.population {
                    let [offer] = offered[..] else {
                        panic!("{id}: expected one population offer");
                    };
                    assert_eq!(
                        owner,
                        OwnerCandidate {
                            candidate: ActorCandidate(offer.opportunity),
                            deferred: DeferredDraws(offer.opportunity),
                        },
                        "{id}: the population candidate"
                    );
                    returned.extend(["Population", "Deferred"]);
                }
                assert_eq!(
                    candidates.export,
                    DoorExportReceipt {
                        candidate: ExportCandidate,
                        report: row.report.clone(),
                    },
                    "{id}: the export candidate"
                );
                returned.push("Export");
                assert_eq!(returned, row.returned, "{id}: returned fields");
                let expected = owner_inputs_named(row.owner_inputs.as_deref().unwrap());
                assert_eq!(candidates.inputs, expected, "{id}: owner inputs");
            }
            (Some(refused), Err(refusal)) => {
                let expected = match refused {
                    "Population" => PassageRefusal::Population(ActorRefusal),
                    "Export" => PassageRefusal::Export(ExportRefusal),
                    other => panic!("{id}: unknown refusing owner {other}"),
                };
                assert_eq!(refusal, expected, "{id}: the refusing owner");
                assert!(row.returned.is_empty(), "{id}: returns nothing");
                assert!(row.owner_inputs.is_none(), "{id}: no owner inputs");
                assert_eq!(staged(&log).len(), 1, "{id}: actors staged their payload");
            }
            (refused, result) => panic!("{id}: expected {refused:?}, got {result:?}"),
        }
    }
}

#[test]
fn brightening_offers_the_population_even_while_the_fade_is_held() {
    let row = vectors()
        .passage
        .into_iter()
        .find(|row| row.id == "C-brightening-fade-held")
        .expect("expected the fade-held vector");
    let PassageCase { log, result } = run_passage(&row);
    let candidates = result.expect("expected the brightening cut");
    assert_eq!(
        candidates.population.map(|owner| owner.candidate),
        Some(ActorCandidate(PopulationOpportunity::BeforeExport)),
        "the early population candidate"
    );
    assert!(
        log.iter().any(|received| matches!(
            received,
            Received::Export {
                fade: PassageWork::Pending,
                ..
            }
        )),
        "the export received the held fade"
    );
}
