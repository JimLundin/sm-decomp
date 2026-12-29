#![cfg(test)]

mod departure_checks;

use departure_checks::{SEED, StageName, owner_of, station_underway};
use flow::modes::{
    Admission, CutEnd, CutOwner, CutTaken, DepartureScene, DepartureState, FirstWork, LoadAsk,
    LoadStage, LoaderWork, Mode, ModeEnd, NextCut, Publication, RandomDraw, SceneObservation,
    StationCuts, StationObservation, StationOpening, StationStage, WorkDone, finish_scene_cut,
    hand_on, schedule_scene_cut, take_loader_cut,
};
use render::CinematicView;
use render::colour_effects::ColourEffectRef;
use render::colour_effects::{ColourEffectsState, Place, RunningEffect};
use render::{Colour, PALETTE_SLOTS, Palette};
use rooms::LandingLoadEntry;
use scenes::blackout::FinishedPasses;
use scenes::zebes::HandOn;
use scenes::zebes::content::SubtitleChoice;
use serde::Deserialize;
use shared_random::{RandomSequence, advance_random};
use types::NamedStart;
use types::{DoorwayId, WholeEnergy};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Origin {
    Station,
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
    takes: Vec<Take>,
    after: After,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum SceneName {
    Station,
    Flight,
    Loading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DoorName {
    Entered,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum LoaderName {
    Open,
    Continue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum TurnName {
    Station,
    Flight,
    LoaderOpens,
    LoaderContinues,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlacesName {
    LightInPlace3,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    scene: SceneName,
    station_cuts: Option<StationCuts>,
    next_cut: Option<NextCut>,
    door: Option<DoorName>,
    destination: Option<NamedStart>,
    load: Option<LoadStage>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Take {
    cut_end: Option<CutEnd>,
    station: Option<StageName>,
    load_request: Option<LoadAsk>,
    hands_on: Option<HandsOn>,
    loader: Option<LoaderName>,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct HandsOn {
    finished: u16,
    energy: u16,
    subtitles: SubtitleChoice,
    places: Option<PlacesName>,
    destination: NamedStart,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FlightExpected {
    finished: u16,
    energy: u16,
    subtitles: SubtitleChoice,
    places: Option<PlacesName>,
    destination: NamedStart,
    colours: Origin,
    sprites: Origin,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenedFor {
    destination: NamedStart,
    door: DoorName,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum LoadOpening {
    Opened,
    Unopened,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    scene: Option<SceneName>,
    station_cuts: Option<StationCuts>,
    next_cut: Option<NextCut>,
    door: Option<DoorName>,
    destination: Option<NamedStart>,
    load_opening: Option<LoadOpening>,
    draws: usize,
    turns: Vec<TurnName>,
    flight: Option<FlightExpected>,
    opened_for: Option<OpenedFor>,
}

const ENTERED_BY: DoorwayId = DoorwayId(7);
const STATION_COLOUR: u16 = 0x1234;
const NAVIGATION_LIGHT: ColourEffectRef = ColourEffectRef(3);

const fn door(name: DoorName) -> Option<DoorwayId> {
    match name {
        DoorName::Entered => Some(ENTERED_BY),
        DoorName::None => None,
    }
}

fn door_name(door: Option<DoorwayId>) -> DoorName {
    let Some(doorway) = door else {
        return DoorName::None;
    };
    assert_eq!(doorway, ENTERED_BY);
    DoorName::Entered
}

fn before_state(before: &Before) -> DepartureState {
    let destination = before.destination.unwrap_or(NamedStart::LandingSite);
    let scene = match before.scene {
        SceneName::Station => {
            DepartureScene::Station(before.station_cuts.unwrap_or(StationCuts::Underway))
        }
        SceneName::Flight => DepartureScene::Flight(destination),
        SceneName::Loading => DepartureScene::Loading {
            destination,
            load: before.load.unwrap_or(LoadStage::Waiting),
        },
    };
    DepartureState {
        scene,
        next_cut: before.next_cut.unwrap_or(NextCut::BeginsNewWork),
        entry_door: door(before.door.unwrap_or(DoorName::Entered)),
    }
}

const fn station_palette() -> Palette {
    Palette([Colour::new(STATION_COLOUR).expect("a colour"); PALETTE_SLOTS])
}

const THREE_PLACES: std::num::NonZeroU8 = std::num::NonZeroU8::new(3).expect("three places");

fn places(name: Option<PlacesName>) -> ColourEffectsState {
    match name {
        None => ColourEffectsState::all_free(THREE_PLACES),
        Some(PlacesName::LightInPlace3) => ColourEffectsState {
            places: Vec::from([
                Place::Free,
                Place::Free,
                Place::Running(RunningEffect {
                    effect: NAVIGATION_LIGHT,
                    cursor: types::program::clip::START,
                }),
            ]),
        },
    }
}

const fn energy(count: u16) -> WholeEnergy {
    WholeEnergy::new(count).expect("a whole-energy count")
}

fn hands_on(values: &HandsOn) -> HandOn<WholeEnergy, Origin> {
    HandOn {
        finished: FinishedPasses(values.finished),
        health: energy(values.energy),
        subtitles: values.subtitles,
        palette: Box::new(station_palette()),
        sprites: Origin::Station,
        places: places(values.places),
        destination: values.destination,
    }
}

enum Offered {
    Scene {
        observed: SceneObservation<WholeEnergy, Origin>,
        done: WorkDone,
    },
    Loader(LoaderWork),
}

fn offered(take: &Take) -> Offered {
    match take.loader {
        Some(loader) => {
            assert_eq!(take.cut_end, None, "a loader's cut");
            assert_eq!(take.station, None, "a loader's cut");
            Offered::Loader(match loader {
                LoaderName::Open => LoaderWork::Open,
                LoaderName::Continue => LoaderWork::Continue,
            })
        }
        None => {
            let end = take.cut_end.expect("a scene cut says whether it finished");
            Offered::Scene {
                observed: observation(take),
                done: work_done(end, take.load_request)
                    .expect("the flight asks only on a cut that finishes"),
            }
        }
    }
}

fn work_done(end: CutEnd, load_request: Option<LoadAsk>) -> Option<WorkDone> {
    match (end, load_request.unwrap_or(LoadAsk::NotAsked)) {
        (CutEnd::Finished, LoadAsk::Asked) => Some(WorkDone::Finished(LoadAsk::Asked)),
        (CutEnd::Unfinished, LoadAsk::Asked) => None,
        (_, LoadAsk::NotAsked) => Some(WorkDone::without_request(end)),
    }
}

fn observation(take: &Take) -> SceneObservation<WholeEnergy, Origin> {
    let stage = |stage| {
        assert_eq!(take.hands_on, None, "only a hand-off hands on");
        SceneObservation::Station(StationObservation::Stage(stage))
    };
    match take.station {
        None => SceneObservation::Flight,
        Some(StageName::Dark) => stage(StationStage::Dark),
        Some(StageName::Setup) => stage(StationStage::Setup),
        Some(StageName::Running) => stage(StationStage::Running),
        Some(StageName::HandedOff) => SceneObservation::Station(StationObservation::HandOnPending(
            hands_on(take.hands_on.as_ref().expect("a hand-off's values")),
        )),
    }
}

struct Turn {
    taken: CutTaken<WholeEnergy, Origin>,
    opening: Option<StationOpening>,
}

fn take_turn(state: &mut DepartureState, random: &mut RandomSequence, take: &Take) -> Turn {
    match offered(take) {
        Offered::Loader(work) => Turn {
            taken: take_loader_cut(state, work),
            opening: None,
        },
        Offered::Scene { observed, done } => {
            let scheduled = schedule_scene_cut(state, observed);
            let owner = scheduled.owner();
            let opening = scheduled.station_display().map(|display| display.opening);
            let taken = finish_scene_cut(state, random, scheduled, done);
            assert_eq!(owner, owner_of(&taken), "the scheduled owner takes the cut");
            Turn { taken, opening }
        }
    }
}

const fn turn_name(taken: &CutTaken<WholeEnergy, Origin>) -> TurnName {
    match taken {
        CutTaken::Station(_) => TurnName::Station,
        CutTaken::FlightStarts(..) | CutTaken::Flight(_) => TurnName::Flight,
        CutTaken::LoaderOpens(_) => TurnName::LoaderOpens,
        CutTaken::LoaderContinues => TurnName::LoaderContinues,
        CutTaken::Refused => TurnName::Refused,
    }
}

const fn scene_name(scene: DepartureScene) -> SceneName {
    match scene {
        DepartureScene::Station(_) => SceneName::Station,
        DepartureScene::Flight(_) => SceneName::Flight,
        DepartureScene::Loading { .. } => SceneName::Loading,
    }
}

const fn kept_destination(scene: DepartureScene) -> Option<NamedStart> {
    match scene {
        DepartureScene::Station(_) => None,
        DepartureScene::Flight(destination) | DepartureScene::Loading { destination, .. } => {
            Some(destination)
        }
    }
}

fn check_state(id: &str, after: &After, state: DepartureState) {
    if let Some(scene) = after.scene {
        assert_eq!(scene_name(state.scene), scene, "{id}: scene");
    }
    if let Some(expected) = after.station_cuts {
        assert_eq!(
            state.scene,
            DepartureScene::Station(expected),
            "{id}: station cuts"
        );
    }
    if let Some(next_cut) = after.next_cut {
        assert_eq!(state.next_cut, next_cut, "{id}: next cut");
    }
    if let Some(door) = after.door {
        assert_eq!(door_name(state.entry_door), door, "{id}: door");
    }
    if let Some(destination) = after.destination {
        assert_eq!(
            kept_destination(state.scene),
            Some(destination),
            "{id}: destination"
        );
    }
    if let Some(expected) = after.load_opening {
        let opening = match state.scene {
            DepartureScene::Loading {
                load: LoadStage::Opened,
                ..
            } => LoadOpening::Opened,
            DepartureScene::Station(_)
            | DepartureScene::Flight(_)
            | DepartureScene::Loading { .. } => LoadOpening::Unopened,
        };
        assert_eq!(opening, expected, "{id}: load opening");
    }
}

fn check_flight(id: &str, expected: &FlightExpected, run: &HandOn<WholeEnergy, Origin>) {
    assert_eq!(
        run.finished,
        FinishedPasses(expected.finished),
        "{id}: finished"
    );
    assert_eq!(run.health, energy(expected.energy), "{id}: energy");
    assert_eq!(run.subtitles, expected.subtitles, "{id}: subtitles");
    assert_eq!(run.places, places(expected.places), "{id}: places");
    assert_eq!(run.destination, expected.destination, "{id}: destination");
    assert_eq!(expected.colours, Origin::Station, "{id}: colours");
    assert_eq!(*run.palette, station_palette(), "{id}: colours");
    assert_eq!(run.sprites, expected.sprites, "{id}: sprites");
}

fn check_opening(id: &str, expected: &OpenedFor, opening: LandingLoadEntry) {
    assert_eq!(opening.start, expected.destination, "{id}: opened_for");
    assert_eq!(
        door_name(opening.entry_door),
        expected.door,
        "{id}: opened_for door"
    );
}

fn check_outcomes(id: &str, after: &After, taken: &[CutTaken<WholeEnergy, Origin>]) {
    let turns: Vec<TurnName> = taken.iter().map(turn_name).collect();
    assert_eq!(turns, after.turns, "{id}: turns");
    let draws = taken
        .iter()
        .filter(|cut| cut.draw() == RandomDraw::Drawn)
        .count();
    assert_eq!(draws, after.draws, "{id}: draws");
    let starts: Vec<&HandOn<WholeEnergy, Origin>> = taken
        .iter()
        .filter_map(|cut| match cut {
            CutTaken::FlightStarts(start, _) => Some(start),
            CutTaken::Station(_)
            | CutTaken::Flight(_)
            | CutTaken::LoaderOpens(_)
            | CutTaken::LoaderContinues
            | CutTaken::Refused => None,
        })
        .collect();
    if let Some(expected) = &after.flight {
        match starts.as_slice() {
            [flight_start] => check_flight(id, expected, flight_start),
            _ => assert_eq!(starts.len(), 1, "{id}: one flight start"),
        }
    }
    if let Some(expected) = &after.opened_for {
        let opening = taken.iter().find_map(|cut| match cut {
            CutTaken::LoaderOpens(opening) => Some(opening),
            CutTaken::Station(_)
            | CutTaken::Flight(_)
            | CutTaken::FlightStarts(..)
            | CutTaken::LoaderContinues
            | CutTaken::Refused => None,
        });
        check_opening(id, expected, opening.copied().expect("the load opened"));
    }
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("screens-departure").expect("the vector file reads")
}

fn advanced(draws: usize) -> RandomSequence {
    let mut sequence = SEED;
    for _ in 0..draws {
        let _ = advance_random(&mut sequence);
    }
    sequence
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::for_each_case(vectors(), |vector| {
        let mut state = before_state(&vector.before);
        let mut random = SEED;
        let turns: Vec<Turn> = vector
            .takes
            .iter()
            .map(|take| take_turn(&mut state, &mut random, take))
            .collect();
        check_openings(&vector.id, &turns);
        let taken: Vec<CutTaken<WholeEnergy, Origin>> =
            turns.into_iter().map(|turn| turn.taken).collect();
        check_state(&vector.id, &vector.after, state);
        check_outcomes(&vector.id, &vector.after, &taken);
        assert_eq!(
            random,
            advanced(vector.after.draws),
            "{}: random",
            vector.id
        );
    })
    .expect("the vector suite contains cases");
}

fn check_openings(id: &str, turns: &[Turn]) {
    for turn in turns {
        let flight_opens = turn.opening == Some(StationOpening::Select(CinematicView::MosaicPage));
        assert_eq!(
            flight_opens,
            matches!(turn.taken, CutTaken::FlightStarts(..)),
            "{id}: the flight's opening comes with the flight's start"
        );
        if matches!(turn.taken, CutTaken::Flight(_)) {
            assert_eq!(
                turn.opening, None,
                "{id}: the flight owns its later pictures"
            );
        }
    }
}

const LAST_STATION_PICTURE: &str = "final station blank";

fn zebes_hand_on() -> HandOn<WholeEnergy, Origin> {
    hands_on(&HandsOn {
        finished: 753,
        energy: 27,
        subtitles: SubtitleChoice::WithJapanese,
        places: Some(PlacesName::LightInPlace3),
        destination: NamedStart::LandingSite,
    })
}

fn end_station(state: &mut DepartureState, random: &mut RandomSequence) {
    let last = schedule_scene_cut::<WholeEnergy, Origin>(
        state,
        SceneObservation::Station(StationObservation::Stage(StationStage::Running)),
    );
    assert_eq!(last.owner(), CutOwner::Station);
    let last_display = last.station_display().expect("the station's display");
    assert_eq!(last_display.opening, StationOpening::Keep);
    assert_eq!(
        last_display.publication(CutEnd::Finished, LAST_STATION_PICTURE),
        Publication::Publish(LAST_STATION_PICTURE)
    );
    let ended = finish_scene_cut(
        state,
        random,
        last,
        WorkDone::without_request(CutEnd::Finished),
    );
    assert_eq!(ended, CutTaken::Station(RandomDraw::Drawn));
    assert_eq!(state.scene, DepartureScene::Station(StationCuts::Underway));
}

#[test]
fn the_station_reports_its_end_and_the_next_cut_starts_the_flight() {
    let mut state = station_underway();
    let mut random = SEED;
    end_station(&mut state, &mut random);

    let pending = zebes_hand_on();
    let report = hand_on(Mode::Station, ModeEnd::ZebesFlightReady, pending.clone())
        .expect("the station reports that the flight is ready");
    assert_eq!(report.owner, Mode::FlightToZebes);
    assert_eq!(report.opportunity.admission, Admission::FollowingCut);
    assert_eq!(report.opportunity.first_work, FirstWork::FollowingCut);

    let first = schedule_scene_cut(
        &state,
        SceneObservation::Station(StationObservation::HandOnPending(report.entry)),
    );
    assert_eq!(first.owner(), CutOwner::Flight);
    assert_eq!(first.flight_entry(), Some(&pending));
    let first_display = first.station_display().expect("the flight's first display");
    assert_eq!(
        first_display.opening,
        StationOpening::Select(CinematicView::MosaicPage)
    );
    assert_eq!(
        first_display.publication(CutEnd::Unfinished, "flight blank"),
        Publication::Hold
    );
    let started = finish_scene_cut(
        &mut state,
        &mut random,
        first,
        WorkDone::without_request(CutEnd::Unfinished),
    );
    assert_eq!(started, CutTaken::FlightStarts(pending, RandomDraw::Drawn));
    assert_eq!(state.scene, DepartureScene::Flight(NamedStart::LandingSite));
    assert_eq!(random, advanced(2));

    check_flight_continues(state);
}

fn check_flight_continues(state: DepartureState) {
    let continued = schedule_scene_cut::<WholeEnergy, Origin>(&state, SceneObservation::Flight);
    assert_eq!(continued.owner(), CutOwner::Flight);
    assert_eq!(continued.station_display(), None);
    assert_eq!(continued.flight_entry(), None);
}

#[test]
fn a_refused_hand_on_selects_nothing_and_changes_nothing() {
    let before = station_underway();
    let mut state = before;
    let mut random = SEED;
    let refused = schedule_scene_cut(
        &state,
        SceneObservation::Station(StationObservation::HandOnPending(hands_on(&HandsOn {
            finished: 700,
            energy: 61,
            subtitles: SubtitleChoice::EnglishOnly,
            places: None,
            destination: NamedStart::StationStart,
        }))),
    );
    assert_eq!(refused.owner(), CutOwner::Nobody);
    assert_eq!(refused.flight_entry(), None);
    let display = refused.station_display().expect("the station's display");
    assert_eq!(display.opening, StationOpening::Keep);
    assert_eq!(
        display.publication(CutEnd::Finished, "flight picture"),
        Publication::Hold
    );
    let taken = finish_scene_cut(
        &mut state,
        &mut random,
        refused,
        WorkDone::without_request(CutEnd::Finished),
    );
    assert_eq!(taken, CutTaken::Refused);
    assert_eq!(state, before);
    assert_eq!(random, SEED);
}
