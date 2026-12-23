use crate::blackout::{CompletedFrames, FinishedPasses};
use crate::explosion::entry::StationState;
use crate::explosion::state::{ExplosionScene, ExplosionStage, ExplosionState};
use render::budget;
use sound::MusicReply;

use super::report::{ExplosionRefusal, ExplosionReport};
use crate::explosion::draws::FrameDraws;
use crate::explosion::events::SceneEvent;
use crate::explosion::{bursts, departure, opening, sky, station};
use crate::hold::Rules;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameAdvance<'a> {
    Unfinished,
    Finished {
        completed: CompletedFrames,
        music: &'a MusicReply,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explosion<'scene> {
    pub scene: &'scene ExplosionScene,
    pub rules: Rules,
    pub sprite_budget: budget::Rules,
}

impl Explosion<'_> {
    pub fn step<Health, Sprites>(
        &self,
        station: &mut StationState<Health, Sprites>,
        finished: &mut FinishedPasses,
        advance: FrameAdvance<'_>,
    ) -> Result<ExplosionReport, ExplosionRefusal> {
        let FrameAdvance::Finished { completed, music } = advance else {
            return Ok(ExplosionReport {
                events: Vec::new(),
                draws: self.scene.held_draws(&station.scene)?,
                picture: None,
            });
        };
        station.validate_bursts(Some(&self.scene.tracks))?;
        let state = &mut station.scene;
        let mut next = state.clone();
        let events = apply_stage(&mut next, music, self.scene, self.rules);
        let FrameDraws { draws, picture } = if pictures_run(state.stage, next.stage) {
            sky::advance(&mut next, &self.scene.sky);
            bursts::launch_scheduled(&mut next, self.scene.pivot);
            bursts::update(&mut next.bursts, &self.scene.tracks);
            bursts::validate(&next.bursts, Some(&self.scene.tracks))?;
            self.scene.publish_picture(&next, self.sprite_budget)?
        } else {
            FrameDraws {
                draws: self.scene.describe_admitted_draws(&next)?,
                picture: None,
            }
        };
        *state = next;
        *finished = finished.counted_on(completed);
        Ok(ExplosionReport {
            events,
            draws,
            picture,
        })
    }
}

fn apply_stage(
    state: &mut ExplosionState,
    music: &MusicReply,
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
