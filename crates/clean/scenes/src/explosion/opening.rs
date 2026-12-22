use crate::explosion::state::{
    DarkFrames, ExplosionScene, ExplosionStage, ExplosionState, PlaneView,
};
use crate::fading::fades;
use render::light::{AtEnd, Due, FadeCount, FadeRow, Levels, Pace, Progress, ScreenLight, Way};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use sound::{MusicAdmission, MusicReply, MusicRequest, MusicSet, MusicTrack};
use types::Pair;

use crate::explosion::events::SceneEvent;
use crate::explosion::{plane, sky};
use crate::music::AFTER_ITS_SET;

const INITIAL_POSE: PlanePose = PlanePose::at(
    PlaneAngle::SQUARE,
    PlaneZoom::AT_SIZE,
    Pair { x: -44, y: -112 },
);

pub(crate) const STATION_BRIGHTENS: FadeRow = FadeRow {
    way: Way::Brighten,
    step: Levels::ONE,
    pace: Pace {
        restart: FadeCount::ONE,
        due: Due::AtZero,
    },
    at_end: AtEnd::Settles,
};

const STATION_PICTURE_ARRIVES: [MusicRequest; 2] = MusicRequest::set_then_track(
    MusicSet::CERES,
    MusicTrack::ESCAPE,
    AFTER_ITS_SET,
    MusicAdmission::KeepAtSeven,
);

pub(crate) fn wait_in_dark(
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
    events.push(SceneEvent::Music(MusicRequest::stop()));
    events.extend(STATION_PICTURE_ARRIVES.map(SceneEvent::Music));
    events
}

const fn start_navigation_light(scene: &ExplosionScene) -> [SceneEvent; 2] {
    [
        SceneEvent::StopColourEffects,
        SceneEvent::StartColourEffect(scene.navigation_light),
    ]
}

pub(crate) const fn await_music(state: &mut ExplosionState, music: &MusicReply) {
    if !music.waiting.is_waiting() {
        state.stage = ExplosionStage::Revealing;
    }
}

pub(crate) fn brighten(state: &mut ExplosionState) {
    plane::drift(&mut state.pose);
    plane::recede(&mut state.pose);
    if fades(&mut state.light, &mut state.fade, STATION_BRIGHTENS) == Progress::Done {
        state.stage = ExplosionStage::Station;
    }
}
