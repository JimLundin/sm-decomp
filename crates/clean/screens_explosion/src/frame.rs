//! One scene frame: the stage's rule, then the sky and the bursts, then the picture's draws.

use types::explosion::{ExplosionScene, ExplosionStage, ExplosionState};

use crate::draws::{self, OriginOutsideRows, SceneDraw};
use crate::events::SceneEvent;
use crate::owners::{FrameCompletion, MusicBusy};
use crate::rules::Rules;
use crate::{bursts, departure, opening, sky, station};

/// Spec: `SceneDrawOrder`. Whether a cut publishes a picture, and which.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublishedPicture {
    /// The cut publishes the picture these draws describe, first in front.
    Draws(Vec<SceneDraw>),
    /// The cut publishes no picture: the sprite table keeps what it holds.
    None,
}

/// What one scene frame publishes: its requests of the other owners, in order, and whether it
/// publishes a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    /// What the frame asks of the other owners, in the order asked.
    pub events: Vec<SceneEvent>,
    /// Spec: `SceneDrawOrder`. The cut's picture: its draws, or none.
    pub picture: PublishedPicture,
}

/// Runs one scene frame and reports what it asks and whether it publishes a picture.
///
/// A stalled frame holds the last picture, asks nothing and publishes no picture. A finished
/// frame applies its stage's rule first; then, from the placement frame through the handoff cut,
/// the sky advances, the bursts due at the new picture age launch from the plane's drifted
/// scroll, every live burst updates, and the cut publishes the picture's draws. A pending scene
/// and a complete one publish no picture.
///
/// # Errors
///
/// Spec: `SceneDrawOrder`. A frame, finished or stalled, whose resulting picture would put a
/// draw's origin outside rows 0 to 255 is refused, whether or not it would publish a picture:
/// the State stays as it was and nothing is published.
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
    let picture = if completion == FrameCompletion::Finished && pictures_run(started, next.stage) {
        PublishedPicture::Draws(draws)
    } else {
        PublishedPicture::None
    };
    *state = next;
    Ok(FrameReport { events, picture })
}

/// A finished frame: the stage's rule, then the moving pictures.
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

/// The rule of the stage the frame starts in.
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

/// Spec: `SpaceDrifts`, `SceneDrawOrder`. Whether a finished frame runs the pictures: once they
/// are placed, through the cut that completes the scene, and not after. On such a frame the sky
/// and the bursts move and the cut publishes its picture.
const fn pictures_run(started: ExplosionStage, now: ExplosionStage) -> bool {
    !matches!(started, ExplosionStage::Complete) && !matches!(now, ExplosionStage::Pending(_))
}
