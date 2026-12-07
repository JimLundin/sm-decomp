use crate::explosion::state::{
    DarkFrames, ExplosionScene, ExplosionStage, ExplosionState, PlaneView,
};
use types::Pair;
use types::light::{
    AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Progress, ScreenLight, Way, fade,
};
use types::plane::{PlaneAngle, PlanePose, PlaneZoom};

use crate::explosion::events::{MusicDelay, MusicRequest, SceneEvent};
use crate::explosion::{plane, sky};
use crate::music::TrackReply;

const INITIAL_POSE: PlanePose = PlanePose::at(
    PlaneAngle::SQUARE,
    PlaneZoom::AT_SIZE,
    Pair { x: -44, y: -112 },
);

pub const STATION_BRIGHTENS: FadeRow = FadeRow {
    way: Way::Brighten,
    step: Levels::ONE,
    pace: Pace {
        restart: FadeCount::ONE,
        due: Due::AtZero,
    },
    at_end: AtEnd::Settles,
};

const SETUP_MUSIC: [SceneEvent; 3] = [
    SceneEvent::RequestMusic {
        request: MusicRequest::Stop,
        delay: MusicDelay(8),
    },
    SceneEvent::RequestMusic {
        request: MusicRequest::CeresMusicData,
        delay: MusicDelay(8),
    },
    SceneEvent::RequestMusic {
        request: MusicRequest::ZebesFlightSong,
        delay: MusicDelay(14),
    },
];

pub fn wait_in_dark(
    state: &mut ExplosionState,
    dark: DarkFrames,
    scene: &ExplosionScene,
) -> Vec<SceneEvent> {
    match dark.one_fewer() {
        Some(left) => {
            state.stage = ExplosionStage::Pending(left);
            Vec::new()
        }
        None => prepare(state, scene),
    }
}

fn prepare(state: &mut ExplosionState, scene: &ExplosionScene) -> Vec<SceneEvent> {
    state.view = PlaneView::Station;
    state.pose = INITIAL_POSE;
    sky::place(state, &scene.sky);
    state.light = ScreenLight::BLACK;
    state.fade = STATION_BRIGHTENS.begins();
    state.stage = ExplosionStage::WaitingForMusic;
    let mut events = vec![
        SceneEvent::InstallArt(scene.art.clone()),
        SceneEvent::ReplaceSpacePalette(scene.space_palette.clone()),
    ];
    events.extend(start_navigation_light(scene));
    events.extend(SETUP_MUSIC);
    events
}

const fn start_navigation_light(scene: &ExplosionScene) -> [SceneEvent; 2] {
    [
        SceneEvent::StopColourEffects,
        SceneEvent::StartColourEffect(scene.navigation_light),
    ]
}

pub const fn await_music(state: &mut ExplosionState, music: TrackReply) {
    if matches!(music, TrackReply::NoneWaits) {
        state.stage = ExplosionStage::Revealing;
    }
}

pub fn brighten(state: &mut ExplosionState) {
    plane::drift(&mut state.pose);
    plane::recede(&mut state.pose);
    let faded = fade(state.light, state.fade, STATION_BRIGHTENS);
    state.light = faded.light;
    state.fade = faded.count;
    if faded.progress == Progress::Done {
        state.stage = ExplosionStage::Station;
    }
}
