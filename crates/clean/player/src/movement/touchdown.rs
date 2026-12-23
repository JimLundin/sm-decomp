use crate::appearance::TouchdownGraphics;
use crate::movement::rules::Bounces;
use crate::movement::tick::{MovementCinematic, MovementFrame};
use crate::pose::{Action, Sprite};
use sound::{CueId, EffectOccasion, EffectOffer};
use types::{Parts, VerticalSpeed};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TouchdownContact {
    WallKick,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum FloorResponseKind {
    UprightTouchdown,
    BallSettles,
    SpringHop,
    Rebound(Bounces),
    ChangingBodyStops,
    TurningStops,
    GroundedBallStops,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct FloorResponse {
    pub kind: FloorResponseKind,
    pub speed: VerticalSpeed,
}

const HARD_SPEED: u16 = 5;

pub(super) struct TouchdownOpportunities {
    pub(super) requests: Vec<EffectOffer>,
    pub(super) graphics: TouchdownGraphics,
}

fn touchdown_sounds(prior_action: Action, sprite: Sprite, cue: Option<CueId>) -> Vec<EffectOffer> {
    let mut requests = Vec::new();
    if prior_action.spins() {
        let offer = if prior_action == Action::Spinning && sprite == Sprite::ScrewAttack {
            EffectOffer::usual(CueId::ScrewAttackEnded)
        } else {
            EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown)
        };
        requests.push(offer);
    }
    requests.extend(cue.map(EffectOffer::usual));
    requests
}

const fn is_touchdown_response(kind: FloorResponseKind) -> bool {
    matches!(
        kind,
        FloorResponseKind::UprightTouchdown
            | FloorResponseKind::BallSettles
            | FloorResponseKind::SpringHop
            | FloorResponseKind::Rebound(_)
    )
}

fn touchdown_cue(speed: VerticalSpeed) -> Option<CueId> {
    let parts = speed.0;
    if parts.pixel().0 >= HARD_SPEED {
        Some(CueId::HardLand)
    } else if parts.sub() != 0 {
        Some(CueId::Land)
    } else {
        None
    }
}

pub(super) fn opportunities(
    response: Option<FloorResponse>,
    contact: TouchdownContact,
    prior_action: Action,
    frame: &MovementFrame,
) -> TouchdownOpportunities {
    if contact == TouchdownContact::WallKick {
        return TouchdownOpportunities {
            requests: Vec::from([EffectOffer::usual(CueId::Land)]),
            graphics: TouchdownGraphics::Held,
        };
    }
    let Some(accepted) = response.filter(|candidate| is_touchdown_response(candidate.kind)) else {
        return TouchdownOpportunities {
            requests: Vec::new(),
            graphics: TouchdownGraphics::Held,
        };
    };
    let cue = touchdown_cue(accepted.speed);
    let graphics = if cue.is_some() {
        TouchdownGraphics::Published
    } else {
        TouchdownGraphics::Held
    };
    if frame.cinematic == MovementCinematic::Active {
        return TouchdownOpportunities {
            requests: Vec::new(),
            graphics,
        };
    }
    let requests = touchdown_sounds(prior_action, frame.sprite_before_movement, cue);
    TouchdownOpportunities { requests, graphics }
}
