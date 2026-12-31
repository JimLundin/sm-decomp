#![cfg(test)]

use core::{convert::Infallible, num::Wrapping};
use play::{
    ContactGeometry, FrameStartBlocking, OwnerCandidate, PassageCandidates, PassageCut,
    PassageRefusal, PlayerPresence, PopulationEncounter, PopulationHit, PopulationOffer,
    PopulationOpportunity, PopulationReceipt, PopulationView, RoomSound, RunningCandidates,
    RunningCut, RunningRefusal, ScheduledTurn,
};
use rooms::doors::{
    Activity, Door, Doors, FadeTime, ItemVisibility, Passage, PassageWork, Phase, Report,
};
use serde::Deserialize;
use session::modes::WorkStart;
use std::sync::mpsc::{Sender, channel};
use types::{DoorwayId, Hit, Hitbox, Pair, Position, PushFrames, Px, Side, WholeEnergy};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    running: Vec<RunningVector>,
    passage: Vec<PassageVector>,
    weapon_before_population: Vec<WeaponSchedule>,
    weapon_setup: WeaponSetup,
    weapon_receiver_refusal: Vec<WeaponReceiverRefusal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunningVector {
    id: String,
    entries: Vec<String>,
    population: Admission,
    player: Admission,
    refused: Option<Owner>,
    trace: Vec<String>,
    owner_inputs: Option<InputsName>,
    contact_geometry: ContactGeometry,
    offered_reply: EncounterName,
    player_received: Option<EncounterName>,
    returned: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassageVector {
    id: String,
    entries: Vec<String>,
    phase: PhaseName,
    work_start: WorkStart,
    fade_ready: PassageWork,
    reported_enemies: EnemyReport,
    refused: Option<Owner>,
    trace: Vec<String>,
    owner_inputs: Option<InputsName>,
    returned: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Admission {
    Admitted,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Owner {
    Population,
    Player,
    Export,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum InputsName {
    Carried,
    AfterPopulation,
    AfterExport,
    PopulationThenExport,
    ExportThenPopulation,
}

#[derive(Clone, Copy, Deserialize)]
enum EncounterName {
    BlockingContact,
    Blocking,
    Quiet,
}

#[derive(Clone, Copy, Deserialize)]
enum PhaseName {
    Brightening,
    OtherPassage,
}

#[derive(Clone, Copy, Deserialize)]
enum EnemyReport {
    Admits,
    Holds,
}

impl PassageVector {
    fn report(&self) -> Report {
        let mut report = Report::play();
        match self.reported_enemies {
            EnemyReport::Admits => report.runs.insert(Activity::Enemies),
            EnemyReport::Holds => report.runs.remove(Activity::Enemies),
        }
        report
    }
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RandomMarker(Vec<String>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PaletteMarker(Vec<String>);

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
    fn check_before(self, actual: &OwnerInputs, expected: &mut OwnerInputs, id: &str) {
        let operation = self;
        assert_eq!(
            actual, expected,
            "{id}: {operation:?} read the local inputs"
        );
        self.apply(expected);
    }

    fn apply(self, inputs: &mut OwnerInputs) {
        let OwnerInputs {
            random: RandomMarker(random),
            palette: PaletteMarker(palette),
        } = inputs;
        match self {
            Self::Actors => {
                random.push(ACTORS_RANDOM.to_owned());
                palette.push(ACTORS_PALETTE.to_owned());
            }
            Self::Export => palette.push(EXPORT_PALETTE.to_owned()),
        }
    }
}

fn carried() -> OwnerInputs {
    OwnerInputs {
        random: RandomMarker(Vec::from(["carried random".to_owned()])),
        palette: PaletteMarker(Vec::from(["carried colours".to_owned()])),
    }
}

fn owner_inputs_named(name: InputsName) -> OwnerInputs {
    let operations = match name {
        InputsName::Carried => Vec::new(),
        InputsName::AfterPopulation => Vec::from([Operation::Actors]),
        InputsName::AfterExport => Vec::from([Operation::Export]),
        InputsName::PopulationThenExport => Vec::from([Operation::Actors, Operation::Export]),
        InputsName::ExportThenPopulation => Vec::from([Operation::Export, Operation::Actors]),
    };
    let mut inputs = carried();
    for operation in &operations {
        operation.apply(&mut inputs);
    }
    inputs
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ActorCandidate(PopulationOpportunity);

impl ActorCandidate {
    const fn opportunity(self) -> PopulationOpportunity {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DeferredDraws(PopulationOpportunity);

fn actor_owner(
    opportunity: PopulationOpportunity,
) -> OwnerCandidate<ActorCandidate, DeferredDraws> {
    OwnerCandidate {
        candidate: ActorCandidate(opportunity),
        deferred: DeferredDraws(opportunity),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ExportCandidate {
    report: Report,
}

impl AsRef<Report> for ExportCandidate {
    fn as_ref(&self) -> &Report {
        &self.report
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    Owner,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct StartingDoorExport {
    doors: Doors,
    fade: PassageWork,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Received {
    Population {
        offer: PopulationOffer,
        inputs: OwnerInputs,
    },
    Staged(OwnerCandidate<ActorCandidate, DeferredDraws>),
    Player(PopulationEncounter),
    Export {
        start: StartingDoorExport,
        inputs: OwnerInputs,
    },
}

impl Received {
    fn traced(&self) -> Option<String> {
        match self {
            Self::Population { offer, .. } => Some(opportunity_traced(offer.opportunity)),
            Self::Player(_) => Some("Player".to_owned()),
            Self::Export { .. } => Some("Export".to_owned()),
            Self::Staged(_) => None,
        }
    }

    fn check_owner_inputs(&self, expected: &mut OwnerInputs, id: &str) {
        match self {
            Self::Population { inputs, .. } => Operation::Actors.check_before(inputs, expected, id),
            Self::Export { inputs, .. } => Operation::Export.check_before(inputs, expected, id),
            Self::Staged(_) | Self::Player(_) => {}
        }
    }

    fn offer(&self) -> Option<PopulationOffer> {
        match self {
            &Self::Population { offer, .. } => Some(offer),
            Self::Staged(_) | Self::Player(_) | Self::Export { .. } => None,
        }
    }

    fn staged(&self) -> Option<PopulationOpportunity> {
        match self {
            Self::Staged(owner) => Some(owner.candidate.opportunity()),
            Self::Population { .. } | Self::Player(_) | Self::Export { .. } => None,
        }
    }

    fn player(&self) -> Option<PopulationEncounter> {
        match self {
            Self::Player(encounter) => Some(encounter.clone()),
            Self::Population { .. } | Self::Staged(_) | Self::Export { .. } => None,
        }
    }

    fn export(&self) -> Option<StartingDoorExport> {
        match self {
            Self::Export { start, .. } => Some(start.clone()),
            Self::Population { .. } | Self::Staged(_) | Self::Player(_) => None,
        }
    }
}

fn opportunity_traced(opportunity: PopulationOpportunity) -> String {
    match opportunity {
        PopulationOpportunity::BeforePlayer => "PopulationBeforePlayer",
        PopulationOpportunity::BeforeExport => "PopulationBeforeExport",
        PopulationOpportunity::AfterExport => "PopulationAfterExport",
    }
    .to_owned()
}

fn record(log: &Sender<Received>, received: Received) {
    log.send(received)
        .expect("expected the row runner to hold the transcript");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Accepts,
    Refuses,
}

impl Answer {
    fn of(refused: Option<Owner>, owner: Owner) -> Self {
        if refused == Some(owner) {
            Self::Refuses
        } else {
            Self::Accepts
        }
    }

    fn give<T>(self, candidate: T) -> Result<T, Refused> {
        match self {
            Self::Accepts => Ok(candidate),
            Self::Refuses => Err(Refused::Owner),
        }
    }
}

const SHAFT_BURST: sound::EffectOffer = sound::EffectOffer::usual(sound::CueId::ShaftExplosion);

struct Actors {
    log: Sender<Received>,
    reply: PopulationEncounter,
    answer: Answer,
}

impl Actors {
    fn turn(
        self,
        offer: PopulationOffer,
        inputs: &mut OwnerInputs,
    ) -> Result<PopulationReceipt<ActorCandidate, DeferredDraws>, Refused> {
        record(
            &self.log,
            Received::Population {
                offer,
                inputs: inputs.clone(),
            },
        );
        Operation::Actors.apply(inputs);
        let owner = actor_owner(offer.opportunity);
        record(&self.log, Received::Staged(owner.clone()));
        self.answer.give(PopulationReceipt {
            owner,
            encounter: self.reply,
            sounds: sound::PopulationSoundOffers {
                turns: Vec::from([SHAFT_BURST]),
                ..sound::PopulationSoundOffers::default()
            },
        })
    }
}

struct Movement {
    log: Sender<Received>,
    answer: Answer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayerMoved {
    Moved,
}

impl Movement {
    fn turn(
        self,
        encounter: &PopulationEncounter,
        _: &mut sound::EffectBatch,
    ) -> Result<PlayerMoved, Refused> {
        record(&self.log, Received::Player(encounter.clone()));
        self.answer.give(PlayerMoved::Moved)
    }
}

struct Export {
    log: Sender<Received>,
    report: Report,
    answer: Answer,
}

impl Export {
    fn export(
        self,
        doors: &Doors,
        fade: PassageWork,
        inputs: &mut OwnerInputs,
    ) -> Result<ExportCandidate, Refused> {
        record(
            &self.log,
            Received::Export {
                start: StartingDoorExport {
                    doors: doors.clone(),
                    fade,
                },
                inputs: inputs.clone(),
            },
        );
        Operation::Export.apply(inputs);
        self.answer.give(ExportCandidate {
            report: self.report,
        })
    }
}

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

fn px(pair: Pair<u16>) -> Pair<Px> {
    Pair {
        x: Wrapping(pair.x),
        y: Wrapping(pair.y),
    }
}

fn blocking() -> FrameStartBlocking {
    FrameStartBlocking(Vec::from([Hitbox {
        centre: px(BLOCKER_CENTRE),
        radius: px(BLOCKER_RADIUS),
    }]))
}

fn encounter_named(name: EncounterName) -> PopulationEncounter {
    match name {
        EncounterName::BlockingContact => PopulationEncounter {
            hit: Some(PopulationHit {
                hit: Hit {
                    side: Side::Left,
                    push: PushFrames::new(HIT_PUSH).expect("expected a push in range"),
                },
                worth: WholeEnergy::new(HIT_WORTH).expect("expected a worth in range"),
            }),
            blocking: blocking(),
        },
        EncounterName::Blocking => PopulationEncounter {
            hit: None,
            blocking: blocking(),
        },
        EncounterName::Quiet => PopulationEncounter::QUIET,
    }
}

fn traced(log: &[Received]) -> Vec<String> {
    log.iter().filter_map(Received::traced).collect()
}

fn offers(log: &[Received]) -> Vec<PopulationOffer> {
    log.iter().filter_map(Received::offer).collect()
}

fn assert_transcript(id: &str, log: &[Received], trace: &[String]) {
    assert_eq!(traced(log), trace, "{id}: trace");
    let mut expected = carried();
    for entry in log {
        entry.check_owner_inputs(&mut expected, id);
    }
    let offered: Vec<PopulationOpportunity> =
        offers(log).iter().map(|offer| offer.opportunity).collect();
    let staged: Vec<PopulationOpportunity> = log.iter().filter_map(Received::staged).collect();
    assert_eq!(staged, offered, "{id}: actors staged each offer's payload");
    assert_eq!(offered.get(1), None, "{id}: at most one population offer");
}

fn assert_offered_views(id: &str, log: &[Received], view: PopulationView) {
    let geometry = match view.presence {
        PlayerPresence::Ordinary(geometry) => geometry,
        PlayerPresence::Passage => ContactGeometry::Withheld,
    };
    for offer in offers(log) {
        assert_eq!(offer.view, view, "{id}: the offered view");
        assert_eq!(offer.contact_geometry(), geometry, "{id}: contact geometry");
    }
}

fn expected_population(log: &[Received]) -> Option<OwnerCandidate<ActorCandidate, DeferredDraws>> {
    offers(log)
        .first()
        .map(|offer| actor_owner(offer.opportunity))
}

fn population_fields(
    population: Option<&OwnerCandidate<ActorCandidate, DeferredDraws>>,
) -> Vec<String> {
    match population {
        Some(_) => Vec::from(["Population".to_owned(), "Deferred".to_owned()]),
        None => Vec::new(),
    }
}

fn expected_inputs(id: &str, owner_inputs: Option<InputsName>) -> OwnerInputs {
    owner_inputs_named(owner_inputs.expect(id))
}

fn assert_nothing_returned(id: &str, returned: &[String], owner_inputs: Option<InputsName>) {
    assert_eq!(returned.len(), 0, "{id}: a refusal returns nothing");
    assert_eq!(
        owner_inputs, None,
        "{id}: a refusal returns no owner inputs"
    );
}

fn scheduled<T>(admission: Admission, turn: T) -> ScheduledTurn<T> {
    match admission {
        Admission::Admitted => ScheduledTurn::Admitted(turn),
        Admission::Held => ScheduledTurn::Held,
    }
}

type PopulationTurned = Result<PopulationReceipt<ActorCandidate, DeferredDraws>, Refused>;

fn scheduled_population<T: FnOnce(PopulationOffer, &mut OwnerInputs) -> PopulationTurned>(
    admission: Admission,
    turn: T,
) -> ScheduledTurn<T> {
    scheduled(admission, turn)
}

fn scheduled_player<
    R,
    E,
    T: FnOnce(&PopulationEncounter, &mut sound::EffectBatch) -> Result<R, E>,
>(
    admission: Admission,
    turn: T,
) -> ScheduledTurn<T> {
    scheduled(admission, turn)
}

fn shaft_bank() -> sound::EffectBank {
    sound::EffectBank::new(&[sound::EffectBankRow::new(
        SHAFT_BURST.cue,
        sound::SoundGroup::Ambient,
        SHAFT_BURST.occasion,
        sound::CueAllowance::Six,
    )])
    .unwrap()
}

struct ObservedCut<R> {
    transcript: Vec<Received>,
    result: R,
}

type RunningObserved = Result<
    play::RunningCandidates<OwnerInputs, ActorCandidate, DeferredDraws, PlayerMoved>,
    play::RunningRefusal<Refused, Refused>,
>;

fn run_running(row: &RunningVector) -> ObservedCut<RunningObserved> {
    assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
    let (log, transcript) = channel();
    let refused = row.refused;
    let population = Actors {
        log: log.clone(),
        reply: encounter_named(row.offered_reply),
        answer: Answer::of(refused, Owner::Population),
    };
    let player = Movement {
        log,
        answer: Answer::of(refused, Owner::Player),
    };
    let cut = RunningCut {
        population: scheduled_population(row.population, |offer, inputs| {
            population.turn(offer, inputs)
        }),
        player: scheduled_player(row.player, |encounter, sound| player.turn(encounter, sound)),
        start: start(),
        contact_geometry: row.contact_geometry,
    };
    let original = carried();
    let bank = shaft_bank();
    let mut sound = RoomSound::new(sound::EffectSender::new(
        &bank,
        sound::OfferCurrent::ENABLED,
    ));
    let result = cut.run(original.clone(), &mut sound);
    assert_eq!(original, carried(), "{}: the caller's owner inputs", row.id);
    ObservedCut {
        transcript: transcript.try_iter().collect(),
        result,
    }
}

#[test]
fn each_running_cut_offers_the_population_before_the_player() {
    for row in &vectors().running {
        check_running(row);
    }
}

fn check_running(row: &RunningVector) {
    let id = &row.id;
    let ObservedCut {
        transcript: log,
        result,
    } = run_running(row);
    assert_transcript(id, &log, &row.trace);
    let view = PopulationView {
        start: start(),
        presence: PlayerPresence::Ordinary(row.contact_geometry),
    };
    assert_offered_views(id, &log, view);
    let player_received: Vec<PopulationEncounter> =
        log.iter().filter_map(Received::player).collect();
    let expected: Vec<PopulationEncounter> = row
        .player_received
        .iter()
        .map(|&name| encounter_named(name))
        .collect();
    assert_eq!(player_received, expected, "{id}: the player received");
    match result {
        Ok(candidates) => assert_running_candidates(row, &log, &candidates),
        Err(refusal) => assert_running_refusal(row, refusal),
    }
}

fn assert_running_candidates(
    row: &RunningVector,
    log: &[Received],
    candidates: &RunningCandidates<OwnerInputs, ActorCandidate, DeferredDraws, PlayerMoved>,
) {
    let id = &row.id;
    assert_eq!(row.refused, None, "{id}: expected the refusal");
    let encounter = match row.population {
        Admission::Admitted => encounter_named(row.offered_reply),
        Admission::Held => PopulationEncounter::QUIET,
    };
    assert_eq!(
        candidates.encounter, encounter,
        "{id}: the returned encounter"
    );
    let population = candidates.population.as_ref();
    assert_eq!(population, expected_population(log).as_ref(), "{id}");
    let mut returned = population_fields(population);
    returned.extend(
        candidates
            .player
            .map(|PlayerMoved::Moved| "Player".to_owned()),
    );
    assert_eq!(returned, row.returned, "{id}: returned fields");
    let inputs = expected_inputs(id, row.owner_inputs);
    assert_eq!(candidates.inputs, inputs, "{id}: owner inputs");
}

fn assert_running_refusal(row: &RunningVector, refusal: RunningRefusal<Refused, Refused>) {
    let id = &row.id;
    let expected = match row.refused {
        Some(Owner::Population) => Some(RunningRefusal::Population(Refused::Owner)),
        Some(Owner::Player) => Some(RunningRefusal::Player(Refused::Owner)),
        Some(Owner::Export) | None => None,
    };
    let other = row.refused;
    assert_ne!(expected, None, "{id}: unexpected refusing owner {other:?}");
    assert_eq!(Some(refusal), expected, "{id}: the refusing owner");
    assert_nothing_returned(id, &row.returned, row.owner_inputs);
}

fn doors_in(name: PhaseName) -> Doors {
    let phase = match name {
        PhaseName::Brightening => Phase::Brightening(FadeTime::START),
        PhaseName::OtherPassage => Phase::Darkening(FadeTime::START),
    };
    Doors::Passing(Passage {
        phase,
        ..Passage::through(Door {
            doorway: DoorwayId(0),
            items_dark: ItemVisibility::Visible,
        })
    })
}

type PassageObserved = Result<
    play::PassageCandidates<OwnerInputs, ActorCandidate, DeferredDraws, ExportCandidate>,
    play::PassageRefusal<Refused, Refused>,
>;

type Exported = Result<ExportCandidate, Refused>;

fn passage_cut<
    'a,
    A: FnOnce(PopulationOffer, &mut OwnerInputs) -> PopulationTurned,
    E: FnOnce(&Doors, PassageWork, &mut OwnerInputs) -> Exported,
>(
    doors: &'a Doors,
    row: &PassageVector,
    population: A,
    export: E,
) -> PassageCut<'a, A, E> {
    PassageCut {
        doors,
        work: row.work_start,
        fade: row.fade_ready,
        start: start(),
        population,
        export,
    }
}

fn run_passage(row: &PassageVector) -> ObservedCut<PassageObserved> {
    assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
    let (log, transcript) = channel();
    let refused = row.refused;
    let doors = doors_in(row.phase);
    let population = Actors {
        log: log.clone(),
        reply: encounter_named(EncounterName::BlockingContact),
        answer: Answer::of(refused, Owner::Population),
    };
    let export = Export {
        log,
        report: row.report(),
        answer: Answer::of(refused, Owner::Export),
    };
    let cut = passage_cut(
        &doors,
        row,
        |offer, inputs| population.turn(offer, inputs),
        |passing, fade, inputs| export.export(passing, fade, inputs),
    );
    let original = carried();
    let result = cut.run(original.clone());
    assert_eq!(original, carried(), "{}: the caller's owner inputs", row.id);
    ObservedCut {
        transcript: transcript.try_iter().collect(),
        result,
    }
}

#[test]
fn each_passage_cut_offers_the_population_on_its_side_of_the_door_export() {
    for row in &vectors().passage {
        check_passage(row);
    }
}

fn check_passage(row: &PassageVector) {
    let id = &row.id;
    let ObservedCut {
        transcript: log,
        result,
    } = run_passage(row);
    assert_transcript(id, &log, &row.trace);
    let view = PopulationView {
        start: start(),
        presence: PlayerPresence::Passage,
    };
    assert_offered_views(id, &log, view);
    let exports = Vec::from_iter(log.iter().filter_map(Received::export));
    let expected: Vec<StartingDoorExport> = row
        .trace
        .iter()
        .filter(|&turn| turn == "Export")
        .map(|_| StartingDoorExport {
            doors: doors_in(row.phase),
            fade: row.fade_ready,
        })
        .collect();
    assert_eq!(exports, expected, "{id}: the starting doors and fade");
    match result {
        Ok(candidates) => assert_passage_candidates(row, &log, &candidates),
        Err(refusal) => assert_passage_refusal(row, refusal),
    }
}

fn assert_passage_candidates(
    row: &PassageVector,
    log: &[Received],
    candidates: &PassageCandidates<OwnerInputs, ActorCandidate, DeferredDraws, ExportCandidate>,
) {
    let id = &row.id;
    assert_eq!(row.refused, None, "{id}: expected the refusal");
    let population = candidates.population.as_ref();
    assert_eq!(population, expected_population(log).as_ref(), "{id}");
    assert_eq!(
        candidates.sounds.turns.as_slice(),
        match population {
            Some(_) => [SHAFT_BURST].as_slice(),
            None => &[],
        },
        "{id}: admitted actor offers",
    );
    let export = ExportCandidate {
        report: row.report(),
    };
    assert_eq!(candidates.export, export, "{id}: the export candidate");
    let mut returned = population_fields(population);
    returned.push("Export".to_owned());
    assert_eq!(returned, row.returned, "{id}: returned fields");
    let inputs = expected_inputs(id, row.owner_inputs);
    assert_eq!(candidates.inputs, inputs, "{id}: owner inputs");
}

fn assert_passage_refusal(row: &PassageVector, refusal: PassageRefusal<Refused, Refused>) {
    let id = &row.id;
    let expected = match row.refused {
        Some(Owner::Population) => Some(PassageRefusal::Population(Refused::Owner)),
        Some(Owner::Export) => Some(PassageRefusal::Export(Refused::Owner)),
        Some(Owner::Player) | None => None,
    };
    let other = row.refused;
    assert_ne!(expected, None, "{id}: unexpected refusing owner {other:?}");
    assert_eq!(Some(refusal), expected, "{id}: the refusing owner");
    assert_nothing_returned(id, &row.returned, row.owner_inputs);
}

use play::{
    RunningWeaponInputs, RunningWeaponOutcome, RunningWeaponRefusal, RunningWeapons, WeaponInput,
    WeaponOffer, WeaponReceiver, WeaponVisit,
};
use projectiles::{
    BeamSpeed, BeamTurn, CannonClock, CannonInput, Clip, ClipEnding, ClipFrame, ClipId,
    ClipLibrary, Contact, ContactResponse, Damage, FixedPosition, Frame, FrameHold, Inheritance,
    MovementDistance, Muzzle, MuzzleAim, MuzzleMotion, Offset, PictureId, PixelFraction, PowerBeam,
    PowerClipId, RoomScreens, Rules, SamusCentre, ScreenOrigin, ShootButton, ShootPress, ShotBody,
    ShotConsumption, ShotCooldown, ShotCount, ShotKind, ShotSlot, ShotState, TrailAppearanceId,
    UpdateInput, World, WrappingTimer,
};
use std::collections::VecDeque;
use types::weapons::{FiringDirection, UpdateMode};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponSetup {
    before: WeaponBefore,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponBefore {
    state: ShotSetup,
    input: UpdateSetup,
    content: BeamSetup,
    world: [VecDeque<ContactResponse>; 1],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShotSetup {
    cooldown: ShotCooldown,
    count: ShotCount,
    slots: [SlotSetup; 5],
}

#[derive(Deserialize)]
#[serde(tag = "phase", deny_unknown_fields)]
enum SlotSetup {
    Flying {
        consumed: ShotConsumption,
        body: FlyingSetup,
    },
    Free {
        retained_fraction: [u16; 2],
        body: FreeSetup,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FreeSetup {
    trail: WrappingTimer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlyingSetup {
    heading: FiringDirection,
    position: [u32; 2],
    speed: [i16; 2],
    radius: [u8; 2],
    damage: Damage,
    trail: WrappingTimer,
    clip: ClipId,
    remaining: WrappingTimer,
    next: ClipFrame,
    picture: PictureId,
    appearance: TrailAppearanceId,
}

fn axes<T>([x, y]: [T; 2]) -> Pair<T> {
    Pair { x, y }
}

impl FlyingSetup {
    fn body(&self) -> ShotBody {
        ShotBody {
            kind: ShotKind::Beam,
            position: axes(self.position.map(FixedPosition)),
            heading: self.heading,
            speed: axes(self.speed.map(BeamSpeed)),
            radius: axes(self.radius.map(projectiles::Radius)),
            damage: self.damage,
            trail: self.trail,
            clip: self.clip,
            next_frame: self.next,
            remaining_hold: self.remaining,
            picture: Some(self.picture),
            trail_appearance: Some(self.appearance),
        }
    }
}

impl SlotSetup {
    fn shot(&self) -> ShotState {
        match self {
            Self::Flying { consumed, body } => ShotState::Flying {
                consumed: *consumed,
                body: body.body(),
            },
            Self::Free {
                retained_fraction,
                body,
            } => ShotState::Free {
                trail: body.trail,
                retained_fraction: axes(retained_fraction.map(PixelFraction)),
            },
        }
    }
}

impl ShotSetup {
    fn state(&self) -> projectiles::State {
        let mut state = projectiles::State::newly_created();
        state.restore_cooldown(self.cooldown);
        let [zero, one, two, three, four] = &self.slots;
        state.hold_shot(ShotSlot::Slot0, zero.shot(), self.count);
        state.hold_shot(ShotSlot::Slot1, one.shot(), self.count);
        state.hold_shot(ShotSlot::Slot2, two.shot(), self.count);
        state.hold_shot(ShotSlot::Slot3, three.shot(), self.count);
        state.hold_shot(ShotSlot::Slot4, four.shot(), self.count);
        state
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateSetup {
    camera: [u16; 2],
    room_screens: [u16; 2],
    cannon: CannonSetup,
    inheritance: InheritanceSetup,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InheritanceSetup {
    whole: Option<[u16; 4]>,
    fraction: Option<[u16; 4]>,
    camera_fraction: Option<u16>,
}

impl InheritanceSetup {
    fn input(&self) -> Inheritance {
        let [left, right, up, down] = self.whole.unwrap_or_default();
        let [left_fraction, right_fraction, up_fraction, down_fraction] =
            self.fraction.unwrap_or_default();
        let distance = |whole, fraction| MovementDistance {
            whole,
            fraction: PixelFraction(fraction),
        };
        Inheritance {
            left: distance(left, left_fraction),
            right: distance(right, right_fraction),
            up: distance(up, up_fraction),
            down: distance(down, down_fraction),
            camera_vertical_fraction: PixelFraction(self.camera_fraction.unwrap_or_default()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CannonSetup {
    shoot: ShootButton,
    new_press: ShootPress,
    aim: MuzzleAim,
    centre: [u16; 2],
    offset: [i64; 2],
    moving_offset: [i64; 2],
    lift: u64,
}

impl UpdateSetup {
    fn input(&self) -> WeaponInput {
        let cannon = &self.cannon;
        let [still_x, still_y] = cannon.offset;
        let [moving_x, moving_y] = cannon.moving_offset;
        WeaponInput {
            camera: ScreenOrigin(axes(self.camera)),
            room: RoomScreens(axes(self.room_screens)),
            inheritance: self.inheritance.input(),
            cannon: CannonInput {
                shoot: cannon.shoot,
                new_press: cannon.new_press,
                previous_new_press: ShootPress::None,
                muzzle: Muzzle {
                    aim: cannon.aim,
                    stationary: enum_map::EnumMap::from_fn(|_| Offset {
                        x: still_x,
                        y: still_y,
                    }),
                    moving: enum_map::EnumMap::from_fn(|_| Offset {
                        x: moving_x,
                        y: moving_y,
                    }),
                    lift: cannon.lift,
                },
                previous_muzzle: MuzzleAim::Forbidden,
                pending_aim: None,
                muzzle_motion: MuzzleMotion::Stationary,
                centre: SamusCentre(axes(cannon.centre)),
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeamSetup {
    damage: Damage,
    clips: Vec<NamedClip>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamedClip {
    id: ClipId,
    clip: ClipSetup,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipSetup {
    frames: Vec<FrameSetup>,
    ending: ClipEnding,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameSetup {
    hold: FrameHold,
    picture: PictureId,
    radius: [u8; 2],
    appearance: Option<TrailAppearanceId>,
}

impl FrameSetup {
    fn frame(&self) -> Frame {
        Frame {
            hold: self.hold,
            picture: self.picture,
            radius: axes(self.radius.map(projectiles::Radius)),
            trail_appearance: self.appearance,
        }
    }
}

impl BeamSetup {
    fn power(&self) -> PowerBeam {
        let mut clips = ClipLibrary::new();
        for row in &self.clips {
            let clip = Clip {
                frames: row.clip.frames.iter().map(FrameSetup::frame).collect(),
                ending: row.clip.ending,
            };
            let previous = clips.insert(row.id, clip);
            assert!(previous.is_none());
        }
        PowerBeam {
            damage: self.damage,
            flying_clips: enum_map::EnumMap::from_fn(|heading| {
                ClipId::PowerBeam(PowerClipId::Flight(heading))
            }),
            impact_clip: ClipId::PowerBeam(PowerClipId::Impact),
            clips,
        }
    }
}

#[derive(Clone)]
struct WeaponWorld(VecDeque<ContactResponse>);

#[derive(Debug)]
enum UnexpectedContact {
    Cell,
    Point,
}

impl World for WeaponWorld {
    type Refusal = UnexpectedContact;

    fn contact_cell(&mut self, _: &Contact, _: u16) -> Result<ContactResponse, Self::Refusal> {
        self.0.pop_front().ok_or(UnexpectedContact::Cell)
    }

    fn contact_point(
        &mut self,
        _: ShotSlot,
        _: Pair<u16>,
    ) -> Result<ContactResponse, Self::Refusal> {
        Err(UnexpectedContact::Point)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ScheduleVisit {
    Weapons,
    Population,
    Movement,
}

#[derive(Clone, Copy, Deserialize)]
enum WeaponMode {
    None,
    WithCannon,
    ShotsOnly,
}

impl WeaponMode {
    const fn offer(self, clock: CannonClock) -> Option<WeaponOffer> {
        match self {
            Self::None => None,
            Self::WithCannon => Some(WeaponOffer {
                mode: UpdateMode::WithCannon,
                clock,
            }),
            Self::ShotsOnly => Some(WeaponOffer {
                mode: UpdateMode::ShotsOnly,
                clock,
            }),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(untagged)]
enum AimPublication {
    Heading(FiringDirection),
    Absent(Absent),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
enum Absent {
    Absent,
}

impl AimPublication {
    const fn heading(self) -> Option<FiringDirection> {
        match self {
            Self::Heading(heading) => Some(heading),
            Self::Absent(_) => None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponSchedule {
    id: String,
    entries: Vec<String>,
    source: String,
    mode: WeaponMode,
    stopped: CannonClock,
    pending: FiringDirection,
    population: Admission,
    cooldown_before: u16,
    cooldown_after: u16,
    shot_hold_before: u16,
    shot_x_before: u32,
    shot_hold_after: u16,
    shot_x_at_population: Option<u32>,
    shot_x_after: Option<u32>,
    pending_at_population: Option<AimPublication>,
    pending_after: Option<AimPublication>,
    visits: Vec<ScheduleVisit>,
    later_publication: AimPublication,
    #[serde(rename = "pending_after_movement")]
    later_pending: AimPublication,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponReceiverRefusal {
    id: String,
    entries: Vec<String>,
    source: String,
    mode: UpdateMode,
    clock: CannonClock,
    pending: FiringDirection,
    population: Admission,
    movement: Admission,
    weapon_reply: ReceiverReply,
    visits: Vec<ScheduleVisit>,
    returned: ScheduleBoundary,
    candidate: Absent,
    pending_after: FiringDirection,
    cooldown_after: u16,
    shot_hold_after: u16,
    shot_x_after: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ReceiverReply {
    Refused,
}

#[derive(Deserialize)]
enum ScheduleBoundary {
    WeaponRefusal,
}

#[derive(Debug, PartialEq, Eq)]
struct WeaponObservation {
    cooldown: u16,
    hold: u16,
    x: u32,
    pending: Option<FiringDirection>,
}

fn observe(weapons: &RunningWeapons) -> WeaponObservation {
    let body = weapons
        .shots
        .slots
        .iter()
        .find(|entry| matches!(entry, (ShotSlot::Slot0, _)))
        .and_then(|(_, shot)| shot.body())
        .unwrap();
    let FixedPosition(x) = body.position.x;
    WeaponObservation {
        cooldown: weapons.shots.cooldown.frames(),
        hold: body.remaining_hold.counter_word(),
        x,
        pending: weapons.pending_aim,
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CarriedPopulation;

#[derive(Debug, PartialEq, Eq)]
struct NoDeferredDraws;

fn quiet_population() -> PopulationReceipt<CarriedPopulation, NoDeferredDraws> {
    PopulationReceipt {
        owner: OwnerCandidate {
            candidate: CarriedPopulation,
            deferred: NoDeferredDraws,
        },
        encounter: PopulationEncounter::QUIET,
        sounds: sound::PopulationSoundOffers::default(),
    }
}

#[derive(Debug, PartialEq, Eq)]
enum PopulationSample {
    Held,
    Observed(WeaponObservation),
}

impl PopulationSample {
    fn sample(&mut self, weapons: &RunningWeapons) {
        *self = Self::Observed(observe(weapons));
    }

    fn observation(self) -> Option<WeaponObservation> {
        match self {
            Self::Held => None,
            Self::Observed(observation) => Some(observation),
        }
    }
}

fn observe_population(
    visits: &Sender<ScheduleVisit>,
    weapons: &RunningWeapons,
    sample: &mut PopulationSample,
) -> PopulationReceipt<CarriedPopulation, NoDeferredDraws> {
    visits.send(ScheduleVisit::Population).unwrap();
    sample.sample(weapons);
    quiet_population()
}

impl WeaponBefore {
    fn entering(&self, pending: FiringDirection) -> RunningWeapons {
        RunningWeapons {
            shots: self.state.state(),
            pending_aim: Some(pending),
        }
    }

    fn visit<'a>(
        &'a self,
        offer: WeaponOffer,
        visits: &'a Sender<ScheduleVisit>,
    ) -> WeaponVisit<BeamReceiver<'a>> {
        WeaponVisit {
            offer,
            input: self.input.input(),
            receive: BeamReceiver {
                setup: self,
                visits,
            },
        }
    }
}

struct BeamReceiver<'a> {
    setup: &'a WeaponBefore,
    visits: &'a Sender<ScheduleVisit>,
}

impl WeaponReceiver for BeamReceiver<'_> {
    type Refusal = projectiles::ContactRefusal<UnexpectedContact>;

    fn update(
        self,
        input: UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<(), Self::Refusal> {
        self.visits.send(ScheduleVisit::Weapons).unwrap();
        let beam = self.setup.content.power();
        let [responses] = &self.setup.world;
        let mut world = WeaponWorld(responses.clone());
        BeamTurn::new(input, &beam, Rules::REFERENCE, &mut world)
            .update(shots)
            .map(drop)
    }
}

fn scheduled_weapons<A>(admission: Admission, turn: A) -> ScheduledTurn<A>
where
    A: FnOnce(
        PopulationOffer,
        &RunningWeapons,
        &mut PopulationSample,
    ) -> Result<PopulationReceipt<CarriedPopulation, NoDeferredDraws>, Infallible>,
{
    scheduled(admission, turn)
}

impl WeaponSchedule {
    fn check(&self, setup: &WeaponBefore) {
        let id = &self.id;
        assert_eq!(self.entries, ["PrePopulationWeapons"]);
        assert_eq!(self.source, "constructed");
        let entering = setup.entering(self.pending);
        let expected = WeaponObservation {
            cooldown: self.cooldown_before,
            hold: self.shot_hold_before,
            x: self.shot_x_before,
            pending: Some(self.pending),
        };
        assert_eq!(observe(&entering), expected, "{id}");
        self.check_cut(setup, &entering);
    }

    fn check_cut(&self, setup: &WeaponBefore, entering: &RunningWeapons) {
        let (visits, transcript) = channel();
        let cut = RunningCut {
            population: scheduled_weapons(self.population, |_, weapons, sample| {
                Ok(observe_population(&visits, weapons, sample))
            }),
            player: scheduled_player(Admission::Admitted, |_, _| {
                visits.send(ScheduleVisit::Movement).unwrap();
                Ok::<_, Infallible>(self.later_publication.heading())
            }),
            start: start(),
            contact_geometry: ContactGeometry::Available,
        };
        let bank = shaft_bank();
        let mut sound = RoomSound::new(sound::EffectSender::new(
            &bank,
            sound::OfferCurrent::ENABLED,
        ));
        let weapon = self
            .mode
            .offer(self.stopped)
            .map(|offer| setup.visit(offer, &visits));
        let inputs = RunningWeaponInputs {
            weapons: entering,
            population: PopulationSample::Held,
        };
        let outcome = cut.run_with_weapons(inputs, weapon, &mut sound);
        let RunningWeaponOutcome::Candidates(candidates) = outcome else {
            panic!("{}: expected candidates, got {outcome:?}", self.id);
        };
        let mut weapons = candidates.weapons;
        self.check_observation(&weapons, candidates.running.inputs);
        self.check_trace(&transcript.try_iter().collect::<Vec<_>>());
        weapons.publish_aim(candidates.running.player.flatten());
        let expected = self.later_pending.heading();
        assert_eq!(weapons.pending_aim, expected, "{}", self.id);
    }

    fn check_trace(&self, trace: &[ScheduleVisit]) {
        let (last, owners) = trace.split_last().unwrap();
        assert_eq!(*last, ScheduleVisit::Movement, "{}", self.id);
        assert_eq!(owners, self.visits, "{}", self.id);
    }

    fn check_observation(&self, weapons: &RunningWeapons, sample: PopulationSample) {
        let actual = match self.population {
            Admission::Admitted => sample.observation().unwrap(),
            Admission::Held => observe(weapons),
        };
        let x = match self.population {
            Admission::Admitted => self.shot_x_at_population.unwrap(),
            Admission::Held => self.shot_x_after.unwrap(),
        };
        let aim = match self.population {
            Admission::Admitted => self.pending_at_population.unwrap(),
            Admission::Held => self.pending_after.unwrap(),
        };
        let expected = WeaponObservation {
            cooldown: self.cooldown_after,
            hold: self.shot_hold_after,
            x,
            pending: aim.heading(),
        };
        assert_eq!(actual, expected, "{}", self.id);
    }
}

#[test]
fn weapon_schedule_vectors() {
    let file = vectors();
    assert_eq!(file.weapon_before_population.len(), 6);
    for row in file.weapon_before_population {
        row.check(&file.weapon_setup.before);
    }
}

impl WeaponReceiverRefusal {
    fn check(&self, setup: &WeaponBefore) {
        let id = &self.id;
        assert_eq!(self.entries, ["PrePopulationWeapons"]);
        assert_eq!(self.source, "constructed");
        let entering = setup.entering(self.pending);
        let (visits, transcript) = channel();
        let original = entering.clone();
        let inputs = RunningWeaponInputs {
            weapons: &entering,
            population: PopulationSample::Held,
        };
        self.check_cut(setup, inputs, &visits);
        assert_eq!(entering, original, "{id}");
        assert_eq!(
            transcript.try_iter().collect::<Vec<_>>(),
            self.visits,
            "{id}"
        );
        let expected = WeaponObservation {
            cooldown: self.cooldown_after,
            hold: self.shot_hold_after,
            x: self.shot_x_after,
            pending: Some(self.pending_after),
        };
        assert_eq!(observe(&entering), expected, "{id}");
    }

    fn check_cut(
        &self,
        setup: &WeaponBefore,
        inputs: RunningWeaponInputs<'_, PopulationSample>,
        visits: &Sender<ScheduleVisit>,
    ) {
        let cut = RunningCut {
            population: scheduled_weapons(self.population, |_, weapons, sample| {
                Ok(observe_population(visits, weapons, sample))
            }),
            player: scheduled_player(self.movement, |_, _| {
                visits.send(ScheduleVisit::Movement).unwrap();
                Ok::<_, Infallible>(ScheduleVisit::Movement)
            }),
            start: start(),
            contact_geometry: ContactGeometry::Available,
        };
        let bank = shaft_bank();
        let mut sound = RoomSound::new(sound::EffectSender::new(
            &bank,
            sound::OfferCurrent::ENABLED,
        ));
        let weapon = self.visit(setup, visits);
        let result = cut.run_with_weapons(inputs, Some(weapon), &mut sound);
        let ScheduleBoundary::WeaponRefusal = self.returned;
        let Absent::Absent = self.candidate;
        assert_eq!(
            result,
            RunningWeaponOutcome::Refused(RunningWeaponRefusal::Weapons(self.weapon_reply)),
            "{}",
            self.id
        );
    }

    fn visit<'a>(
        &'a self,
        setup: &WeaponBefore,
        visits: &'a Sender<ScheduleVisit>,
    ) -> WeaponVisit<RefusingReceiver<'a>> {
        WeaponVisit {
            offer: WeaponOffer {
                mode: self.mode,
                clock: self.clock,
            },
            input: setup.input.input(),
            receive: RefusingReceiver { row: self, visits },
        }
    }
}

struct RefusingReceiver<'a> {
    row: &'a WeaponReceiverRefusal,
    visits: &'a Sender<ScheduleVisit>,
}

impl WeaponReceiver for RefusingReceiver<'_> {
    type Refusal = ReceiverReply;

    fn update(self, input: UpdateInput, _: &mut projectiles::State) -> Result<(), Self::Refusal> {
        self.visits.send(ScheduleVisit::Weapons).unwrap();
        assert_eq!(input.mode, self.row.mode);
        assert_eq!(input.clock, self.row.clock);
        assert_eq!(input.cannon.pending_aim, Some(self.row.pending));
        Err(self.row.weapon_reply)
    }
}

#[test]
fn weapon_refusal_vectors() {
    let file = vectors();
    assert_eq!(file.weapon_receiver_refusal.len(), 1);
    for row in file.weapon_receiver_refusal {
        row.check(&file.weapon_setup.before);
    }
}
