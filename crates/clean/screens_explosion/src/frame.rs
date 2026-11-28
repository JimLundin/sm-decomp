//! One scene frame: the stage's rule, then the sky and the bursts, then the picture's draws.

use types::explosion::{ExplosionScene, ExplosionStage, ExplosionState};

use crate::draws::{self, OriginOutsideRows, SceneDraw};
use crate::events::SceneEvent;
use crate::owners::{FrameCompletion, MusicService};
use crate::rules::Rules;
use crate::{bursts, departure, opening, sky, station};

/// What one scene frame publishes: its requests of the other owners, in order, and the draws of
/// the picture it leaves, first in front.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameReport {
    /// What the frame asks of the other owners, in the order asked.
    pub events: Vec<SceneEvent>,
    /// Spec: `SceneDrawOrder`. The picture's draws, first in front.
    pub draws: Vec<SceneDraw>,
}

/// Runs one scene frame and reports what it asks and what it draws.
///
/// A stalled frame holds the last picture and asks nothing. A finished frame applies its
/// stage's rule first; then, from the placement frame through the handoff cut, the sky
/// advances, the bursts due at the new picture age launch from the plane's drifted scroll, and
/// every live burst updates.
///
/// # Errors
///
/// Spec: `SceneDrawOrder`. A frame whose picture would put a draw's origin outside rows 0 to
/// 255 is refused: the State stays as it was and nothing is published.
pub fn step(
    state: &mut ExplosionState,
    completion: FrameCompletion,
    music: &impl MusicService,
    scene: &ExplosionScene,
    rules: Rules,
) -> Result<FrameReport, OriginOutsideRows> {
    let mut next = state.clone();
    let events = match completion {
        FrameCompletion::Finished => finish(&mut next, music, scene, rules),
        FrameCompletion::Stalled => Vec::new(),
    };
    let draws = draws::draws(&next, scene)?;
    *state = next;
    Ok(FrameReport { events, draws })
}

/// A finished frame: the stage's rule, then the moving pictures.
fn finish(
    state: &mut ExplosionState,
    music: &impl MusicService,
    scene: &ExplosionScene,
    rules: Rules,
) -> Vec<SceneEvent> {
    let started = state.stage;
    let events = apply_stage(state, music, scene, rules);
    if pictures_move(started, state.stage) {
        sky::advance(state, &scene.sky);
        bursts::launch_scheduled(state, scene.pivot);
        bursts::update(&mut state.bursts, &scene.tracks);
    }
    events
}

/// The rule of the stage the frame starts in.
fn apply_stage(
    state: &mut ExplosionState,
    music: &impl MusicService,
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

/// Spec: `SpaceDrifts`. Whether the sky and the bursts move on this frame: once the pictures
/// are placed, through the cut that completes the scene, and not after.
const fn pictures_move(started: ExplosionStage, now: ExplosionStage) -> bool {
    !matches!(started, ExplosionStage::Complete) && !matches!(now, ExplosionStage::Pending(_))
}
