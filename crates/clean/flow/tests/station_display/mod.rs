use super::departure_checks::{SEED, StageName, owner_of, station_underway};
use flow::modes::{
    CutEnd, CutTaken, Publication, SceneObservation, StationObservation, StationOpening,
    StationStage, WorkDone, finish_scene_cut, schedule_scene_cut,
};
use render::CinematicView;
use render::Palette;
use render::colour_effects::ColourEffectsState;
use scenes::blackout::FinishedPasses;
use scenes::zebes::HandOn;
use scenes::zebes::content::SubtitleChoice;
use serde::Deserialize;
use types::NamedStart;

fn hands_on(destination: NamedStart) -> HandOn<(), ()> {
    HandOn {
        finished: FinishedPasses(700),
        health: (),
        subtitles: SubtitleChoice::EnglishOnly,
        palette: Box::new(Palette::BLACK),
        sprites: (),
        places: ColourEffectsState { places: Vec::new() },
        destination,
    }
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
pub(crate) struct DisplayVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    station: StageName,
    cut_end: Option<CutEnd>,
    opening: Opening,
    previous_picture: PictureToken,
    published_picture: PictureToken,
    scene_picture: Option<PictureToken>,
    destination: Option<NamedStart>,
}

fn display_observation(vector: &DisplayVector) -> SceneObservation<(), ()> {
    let observed = station_observation(vector).expect("a hand-off alone names its destination");
    SceneObservation::Station(observed)
}

fn station_observation(vector: &DisplayVector) -> Option<StationObservation<(), ()>> {
    match (vector.station, vector.destination) {
        (StageName::Dark, None) => Some(StationObservation::Stage(StationStage::Dark)),
        (StageName::Setup, None) => Some(StationObservation::Stage(StationStage::Setup)),
        (StageName::Running, None) => Some(StationObservation::Stage(StationStage::Running)),
        (StageName::HandedOff, Some(destination)) => {
            Some(StationObservation::HandOnPending(hands_on(destination)))
        }
        (_, _) => None,
    }
}

const fn opening_name(opening: StationOpening) -> Opening {
    match opening {
        StationOpening::Keep => Opening::Keep,
        StationOpening::Select(view) => Opening::Select(view),
    }
}

fn published(publication: Publication<PictureToken>, previous: PictureToken) -> PictureToken {
    match publication {
        Publication::Publish(picture) => picture,
        Publication::Hold => previous,
    }
}

const fn scene_picture(vector: &DisplayVector) -> PictureToken {
    match vector.scene_picture {
        Some(picture) => picture,
        None => vector.previous_picture,
    }
}

pub(crate) fn check_display(vector: &DisplayVector) {
    let id = &vector.id;
    let end = vector
        .cut_end
        .expect("a scene cut says whether it finished");
    let scene_picture = scene_picture(vector);
    let scheduled = schedule_scene_cut(&station_underway(), display_observation(vector));
    let display = scheduled
        .station_display()
        .expect("the station's cuts select the station's display");
    assert_eq!(
        opening_name(display.opening),
        vector.opening,
        "{id}: opening"
    );
    let mut state = station_underway();
    let mut random = SEED;
    let owner = scheduled.owner();
    let taken = finish_scene_cut(
        &mut state,
        &mut random,
        scheduled,
        WorkDone::without_request(end),
    );
    assert_eq!(owner, owner_of(&taken), "{id}: owner");
    assert_eq!(
        display.opening == StationOpening::Select(CinematicView::MosaicPage),
        matches!(taken, CutTaken::FlightStarts(..)),
        "{id}: the flight's opening comes with the flight's start"
    );
    assert_eq!(
        published(
            display.publication(end, scene_picture),
            vector.previous_picture
        ),
        vector.published_picture,
        "{id}: published"
    );
}
