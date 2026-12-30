use crate::blackout::{CompletedFrames, FinishedPasses};
use crate::explosion::entry::StationState;
use crate::explosion::state::{ExplosionScene, ExplosionStage, ExplosionState};
use render::budget;
use sound::MusicReply;

use super::report::{ExplosionRefusal, ExplosionReport};
use crate::explosion::bursts;
use crate::explosion::draws::FrameDraws;
use crate::explosion::events::SceneEvent;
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
        let mut next = station.scene.clone();
        let events = apply_stage(&mut next, music, self.scene, self.rules);
        let FrameDraws { draws, picture } =
            if should_advance_picture(station.scene.stage, next.stage) {
                next.advance_sky(&self.scene.sky);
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
        station.advance_scene(next);
        finished.count_on(completed);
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
        ExplosionStage::Pending(dark) => state.wait_in_dark(dark, scene),
        ExplosionStage::WaitingForMusic => {
            state.await_music(music);
            Vec::new()
        }
        ExplosionStage::Revealing => {
            state.brighten();
            Vec::new()
        }
        ExplosionStage::Station => state.advance_station(scene),
        ExplosionStage::Departing => {
            state.depart(rules);
            Vec::new()
        }
        ExplosionStage::Holding(left) => {
            state.hold(left);
            Vec::new()
        }
        ExplosionStage::Dimming => state.black_out(),
        ExplosionStage::Complete => Vec::new(),
    }
}

const fn should_advance_picture(started: ExplosionStage, now: ExplosionStage) -> bool {
    !matches!(started, ExplosionStage::Complete) && !matches!(now, ExplosionStage::Pending(_))
}

impl FinishedPasses {
    pub(crate) const fn count_on(&mut self, completed: CompletedFrames) {
        let Self(passes) = self.counted_on(completed);
        self.0 = passes;
    }
}
