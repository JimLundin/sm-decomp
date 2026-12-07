use crate::explosion::state::{ExplosionScene, ExplosionStage, ExplosionState};
use types::plane::{PlaneTransform, transform};

use crate::explosion::draws::{self, OriginOutsideRows, SceneDraw};
use crate::explosion::events::SceneEvent;
use crate::explosion::owners::{FrameCompletion, MusicBusy};
use crate::explosion::rules::Rules;
use crate::explosion::{bursts, departure, opening, sky, station};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublishedPicture {
    Draws(Vec<SceneDraw>),
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    pub events: Vec<SceneEvent>,
    pub picture: PublishedPicture,
    pub plane: Option<PlaneTransform>,
}

pub fn step(
    state: &mut ExplosionState,
    completion: FrameCompletion,
    music: MusicBusy,
    scene: &ExplosionScene,
    rules: Rules,
) -> Result<FrameReport, OriginOutsideRows> {
    let started = state.stage;
    let mut next = state.clone();
    let events = match completion {
        FrameCompletion::Finished => finish(&mut next, music, scene, rules),
        FrameCompletion::Stalled => Vec::new(),
    };
    let draws = draws::draws(&next, scene)?;
    let (picture, plane) =
        if completion == FrameCompletion::Finished && pictures_run(started, next.stage) {
            (PublishedPicture::Draws(draws), Some(transform(next.pose)))
        } else {
            (PublishedPicture::None, None)
        };
    *state = next;
    Ok(FrameReport {
        events,
        picture,
        plane,
    })
}

fn finish(
    state: &mut ExplosionState,
    music: MusicBusy,
    scene: &ExplosionScene,
    rules: Rules,
) -> Vec<SceneEvent> {
    let started = state.stage;
    let events = apply_stage(state, music, scene, rules);
    if pictures_run(started, state.stage) {
        sky::advance(state, &scene.sky);
        bursts::launch_scheduled(state, scene.pivot);
        bursts::update(&mut state.bursts, &scene.tracks);
    }
    events
}

fn apply_stage(
    state: &mut ExplosionState,
    music: MusicBusy,
    scene: &ExplosionScene,
    rules: Rules,
) -> Vec<SceneEvent> {
    match state.stage {
        ExplosionStage::Pending(dark) => opening::wait_in_dark(state, dark, scene),
        ExplosionStage::WaitingForMusic => {
            opening::await_music(state, music);
            Vec::new()
        }
        ExplosionStage::Revealing => {
            opening::brighten(state);
            Vec::new()
        }
        ExplosionStage::Station => station::recede_or_break(state, scene),
        ExplosionStage::Departing => {
            departure::depart(state, rules);
            Vec::new()
        }
        ExplosionStage::Holding(left) => {
            departure::hold(state, left);
            Vec::new()
        }
        ExplosionStage::Dimming => departure::black_out(state),
        ExplosionStage::Complete => Vec::new(),
    }
}

const fn pictures_run(started: ExplosionStage, now: ExplosionStage) -> bool {
    !matches!(started, ExplosionStage::Complete) && !matches!(now, ExplosionStage::Pending(_))
}
