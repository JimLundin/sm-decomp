#![cfg(test)]

use flow::modes::{
    CutEnd, CutTaken, DepartureCut, DepartureScene, DepartureState, LoadAsk, LoadStage, LoaderWork,
    NextCut, Publication, RandomDraw, SceneReport, StationCuts, StationOpening, StationPhase,
    StationStage, station_display, take_cut,
};
use render::CinematicView;
use render::colour_effects::ColourEffectRef;
use render::colour_effects::{ColourEffectsState, Place, RunningEffect};
use render::{Colour, PALETTE_SLOTS, Palette};
use rooms::{LandingLoadEntry, NamedStart};
use scenes::blackout::FinishedPasses;
use scenes::zebes::HandOn;
use scenes::zebes::content::SubtitleChoice;
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use types::{DoorwayId, WholeEnergy};

type Health = WholeEnergy;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Origin {
    Station,
}

type Taken = CutTaken<Health, Origin>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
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
enum StageName {
    Dark,
    Setup,
    Running,
    HandedOff,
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
    first: Option<bool>,
    #[serde(default, rename = "new_work", deserialize_with = "next_cut")]
    next_cut: Option<NextCut>,
    door: Option<DoorName>,
    destination: Option<NamedStart>,
    load_opened: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Take {
    finished: Option<bool>,
    station: Option<StageName>,
    load_asked: Option<bool>,
    hands_on: Option<HandsOn>,
    loader: Option<LoaderName>,
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    scene: Option<SceneName>,
    first: Option<bool>,
    #[serde(default, rename = "new_work", deserialize_with = "next_cut")]
    next_cut: Option<NextCut>,
    door: Option<DoorName>,
    destination: Option<NamedStart>,
    load_opened: Option<bool>,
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
    door.map_or(DoorName::None, |doorway| {
        assert_eq!(doorway, ENTERED_BY);
        DoorName::Entered
    })
}

fn next_cut<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<NextCut>, D::Error> {
    Ok(Some(if bool::deserialize(deserializer)? {
        NextCut::BeginsNewWork
    } else {
        NextCut::ContinuesWork
    }))
}

fn before_state(before: &Before) -> DepartureState {
    let destination = before.destination.unwrap_or(NamedStart::LandingSite);
    let scene = match before.scene {
        SceneName::Station => DepartureScene::Station(if before.first.unwrap_or(false) {
            StationCuts::FirstToCome
        } else {
            StationCuts::Underway
        }),
        SceneName::Flight => DepartureScene::Flight(destination),
        SceneName::Loading => DepartureScene::Loading {
            destination,
            load: if before.load_opened.unwrap_or(false) {
                LoadStage::Opened
            } else {
                LoadStage::Waiting
            },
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
                    samples_shown: 0,
                    frames_left: 0,
                }),
            ]),
        },
    }
}

const fn energy(count: u16) -> WholeEnergy {
    WholeEnergy::new(count).expect("a whole-energy count")
}

fn hands_on(values: &HandsOn) -> HandOn<Health, Origin> {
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

fn cut(take: &Take) -> DepartureCut<Health, Origin> {
    if let Some(loader) = take.loader {
        assert!(
            take.finished.is_none() && take.station.is_none(),
            "a loader's cut"
        );
        return DepartureCut::Loader(match loader {
            LoaderName::Open => LoaderWork::Open,
            LoaderName::Continue => LoaderWork::Continue,
        });
    }
    let end = if take.finished.expect("a scene cut says whether it finished") {
        CutEnd::Finished
    } else {
        CutEnd::Unfinished
    };
    DepartureCut::Scene(end, report(take))
}

fn report(take: &Take) -> SceneReport<Health, Origin> {
    let stage = |stage| {
        assert!(take.hands_on.is_none(), "only a hand-off hands on");
        SceneReport::Station(stage)
    };
    match take.station {
        None => SceneReport::Flight(if take.load_asked.unwrap_or(false) {
            LoadAsk::Asked
        } else {
            LoadAsk::NotAsked
        }),
        Some(StageName::Dark) => stage(StationStage::Dark),
        Some(StageName::Setup) => stage(StationStage::Setup),
        Some(StageName::Running) => stage(StationStage::Running),
        Some(StageName::HandedOff) => SceneReport::HandedOff(hands_on(
            take.hands_on.as_ref().expect("a hand-off's values"),
        )),
    }
}

const fn turn_name(taken: &Taken) -> TurnName {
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
    if let Some(first) = after.first {
        let DepartureScene::Station(cuts) = state.scene else {
            panic!("{id}: first is the station's");
        };
        assert_eq!(cuts == StationCuts::FirstToCome, first, "{id}: first");
    }
    if let Some(next_cut) = after.next_cut {
        assert_eq!(state.next_cut, next_cut, "{id}: new_work");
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
    if let Some(opened) = after.load_opened {
        let open = matches!(
            state.scene,
            DepartureScene::Loading {
                load: LoadStage::Opened,
                ..
            }
        );
        assert_eq!(open, opened, "{id}: load_opened");
    }
}

fn check_flight(id: &str, expected: &FlightExpected, run: &HandOn<Health, Origin>) {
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

fn check_outcomes(id: &str, after: &After, taken: &[Taken]) {
    let turns: Vec<TurnName> = taken.iter().map(turn_name).collect();
    assert_eq!(turns, after.turns, "{id}: turns");
    let draws = taken
        .iter()
        .filter(|cut| cut.draw() == RandomDraw::Drawn)
        .count();
    assert_eq!(draws, after.draws, "{id}: draws");
    let starts: Vec<_> = taken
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
        assert_eq!(starts.len(), 1, "{id}: one flight start");
        check_flight(id, expected, starts[0]);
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
        check_opening(id, expected, *opening.expect("the load opened"));
    }
}

fn vectors() -> Vec<Vector> {
    let text = vector_file::read("screens-departure").expect("the vector file");
    toml::from_str::<File>(&text).expect("vectors").vector
}

const SEED: RandomSequence = RandomSequence {
    number: RandomNumber(0x0061),
};

fn advanced(draws: usize) -> RandomSequence {
    let mut sequence = SEED;
    for _ in 0..draws {
        advance_random(&mut sequence);
    }
    sequence
}

#[test]
fn every_vector_passes() {
    for vector in vectors() {
        let mut state = before_state(&vector.before);
        let mut random = SEED;
        let taken: Vec<Taken> = vector
            .takes
            .iter()
            .map(|take| take_cut(&mut state, &mut random, cut(take)))
            .collect();
        check_state(&vector.id, &vector.after, state);
        check_outcomes(&vector.id, &vector.after, &taken);
        assert_eq!(
            random,
            advanced(vector.after.draws),
            "{}: random",
            vector.id
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandoffsFile {
    #[serde(rename = "hand_on")]
    _hand_on: IgnoredAny,
    #[serde(rename = "file_start")]
    _file_start: IgnoredAny,
    display: Vec<DisplayVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Opening {
    Keep,
    #[serde(untagged)]
    Select(CinematicView),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PictureToken {
    CarriedBlank,
    PreparedBlank,
    StationLitBefore,
    StationLitAfter,
    FinalStationBlank,
    FlightBlank,
    CarriedPicture,
    FlightPicture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DisplayVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    station: StageName,
    finished: Option<bool>,
    opening: Opening,
    previous_picture: PictureToken,
    published_picture: PictureToken,
    scene_picture: Option<PictureToken>,
    destination: Option<NamedStart>,
}

const fn phase(vector: &DisplayVector) -> StationPhase {
    match (vector.station, vector.destination) {
        (StageName::Dark, None) => StationPhase::Stage(StationStage::Dark),
        (StageName::Setup, None) => StationPhase::Stage(StationStage::Setup),
        (StageName::Running, None) => StationPhase::Stage(StationStage::Running),
        (StageName::HandedOff, Some(destination)) => StationPhase::HandedOff(destination),
        (_, _) => panic!("a hand-off alone names its destination"),
    }
}

const fn opening_name(opening: StationOpening) -> Opening {
    match opening {
        StationOpening::Keep => Opening::Keep,
        StationOpening::Select(view) => Opening::Select(view),
    }
}

#[test]
fn every_display_vector_passes() {
    let text = vector_file::read("flow-handoffs").expect("the hand-off vectors");
    for vector in toml::from_str::<HandoffsFile>(&text)
        .expect("hand-offs")
        .display
    {
        let id = &vector.id;
        let end = if vector
            .finished
            .expect("a display cut says whether it finished")
        {
            CutEnd::Finished
        } else {
            CutEnd::Unfinished
        };
        let scene_picture = vector.scene_picture.unwrap_or(vector.previous_picture);
        let display = station_display(phase(&vector), end, scene_picture);
        assert_eq!(
            opening_name(display.opening),
            vector.opening,
            "{id}: opening"
        );
        let published = match display.publication {
            Publication::Publish(picture) => picture,
            Publication::Hold => vector.previous_picture,
        };
        assert_eq!(published, vector.published_picture, "{id}: published");
    }
}
