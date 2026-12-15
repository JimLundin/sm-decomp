use crate::explosion::state::{ExplosionScene, ExplosionStage, ExplosionState};
use render::budget;
use render::plane::{PlaneTransform, transform};
use render::sprite::SpriteFrame;
use sound::MusicReply;

use crate::cut::CutEnd;
use crate::explosion::draws::{self, OriginOutsideRows, SceneDraw};
use crate::explosion::events::SceneEvent;
use crate::explosion::{bursts, departure, opening, sky, station};
use crate::hold::Rules;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublishedPicture<'scene> {
    Draws {
        draws: Vec<SceneDraw<'scene>>,
        sprite_frame: SpriteFrame,
    },
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExplosionReport<'scene> {
    pub events: Vec<SceneEvent>,
    pub picture: PublishedPicture<'scene>,
    pub plane: Option<PlaneTransform>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameAdvance<'a> {
    Unfinished,
    Finished {
        music: &'a MusicReply,
        rules: Rules,
        sprite_budget: budget::Rules,
    },
}

impl<'a> FrameAdvance<'a> {
    #[must_use]
    pub const fn from_cut(
        cut: CutEnd,
        music: &'a MusicReply,
        rules: Rules,
        sprite_budget: budget::Rules,
    ) -> Self {
        match cut {
            CutEnd::Unfinished => Self::Unfinished,
            CutEnd::Finished => Self::Finished {
                music,
                rules,
                sprite_budget,
            },
        }
    }
}

pub fn step<'scene>(
    state: &mut ExplosionState,
    scene: &'scene ExplosionScene,
    advance: FrameAdvance<'_>,
) -> Result<ExplosionReport<'scene>, OriginOutsideRows> {
    let FrameAdvance::Finished {
        music,
        rules,
        sprite_budget,
    } = advance
    else {
        draws::draws(state, scene)?;
        return Ok(ExplosionReport {
            events: Vec::new(),
            picture: PublishedPicture::None,
            plane: None,
        });
    };
    let started = state.stage;
    let mut next = state.clone();
    let events = finish(&mut next, music, scene, rules);
    let draws = draws::draws(&next, scene)?;
    let (picture, plane) = if pictures_run(started, next.stage) {
        let sprite_frame = draws::sprite_frame(&draws, sprite_budget);
        (
            PublishedPicture::Draws {
                draws,
                sprite_frame,
            },
            Some(transform(next.pose)),
        )
    } else {
        (PublishedPicture::None, None)
    };
    *state = next;
    Ok(ExplosionReport {
        events,
        picture,
        plane,
    })
}

fn finish(
    state: &mut ExplosionState,
    music: &MusicReply,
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
