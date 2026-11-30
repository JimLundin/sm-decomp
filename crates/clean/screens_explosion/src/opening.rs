use types::Pair;
use types::explosion::{
    DarkFrames, ExplosionScene, ExplosionStage, ExplosionState, FadeWait, Light, PlaneAngle,
    PlanePose, PlaneView, PlaneZoom, Subpixels,
};

use crate::events::{MusicDelay, MusicRequest, SceneEvent};
use crate::owners::MusicBusy;
use crate::{plane, sky};

const INITIAL_POSE: PlanePose = PlanePose {
    angle: PlaneAngle(0),
    zoom: PlaneZoom(256),
    scroll: Pair {
        x: Subpixels::whole(-44),
        y: Subpixels::whole(-112),
    },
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
    state.light = Light::Blanked;
    state.fade = FadeWait::OneFrame;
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

pub const fn await_music(state: &mut ExplosionState, music: MusicBusy) {
    if !music.0 {
        state.stage = ExplosionStage::Revealing;
    }
}

pub fn brighten(state: &mut ExplosionState) {
    plane::drift(&mut state.pose);
    plane::recede(&mut state.pose);
    if state.fade == FadeWait::OneFrame {
        state.fade = FadeWait::NoFrame;
        return;
    }
    state.light = state.light.brighter();
    if state.light == Light::FULL {
        state.fade = FadeWait::NoFrame;
        state.stage = ExplosionStage::Station;
    } else {
        state.fade = FadeWait::OneFrame;
    }
}
