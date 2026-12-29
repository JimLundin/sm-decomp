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
    let ended = if prior_action.is_spin() {
        Some(match (prior_action, sprite) {
            (Action::Spinning, Sprite::ScrewAttack) => EffectOffer::usual(CueId::ScrewAttackEnded),
            _ => EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown),
        })
    } else {
        None
    };
    ended
        .into_iter()
        .chain(cue.map(EffectOffer::usual))
        .collect()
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
    let VerticalSpeed(parts) = speed;
    let [pixel, fraction] = parts.words();
    match pixel {
        HARD_SPEED.. => Some(CueId::HardLand),
        _ => landing_cue(fraction),
    }
}

const fn landing_cue(fraction: u16) -> Option<CueId> {
    match fraction {
        0 => None,
        _ => Some(CueId::Land),
    }
}

pub(super) fn opportunities(
    response: Option<FloorResponse>,
    contact: TouchdownContact,
    prior_action: Action,
    frame: &MovementFrame,
) -> TouchdownOpportunities {
    if contact == TouchdownContact::WallKick {
        TouchdownOpportunities {
            requests: Vec::from([EffectOffer::usual(CueId::Land)]),
            graphics: TouchdownGraphics::Held,
        }
    } else {
        landed_opportunities(response, prior_action, frame)
    }
}

fn landed_opportunities(
    response: Option<FloorResponse>,
    prior_action: Action,
    frame: &MovementFrame,
) -> TouchdownOpportunities {
    let Some(accepted) = response.filter(|candidate| is_touchdown_response(candidate.kind)) else {
        return TouchdownOpportunities {
            requests: Vec::new(),
            graphics: TouchdownGraphics::Held,
        };
    };
    let cue = touchdown_cue(accepted.speed);
    let graphics = match cue {
        Some(_) => TouchdownGraphics::Published,
        None => TouchdownGraphics::Held,
    };
    let requests = match frame.cinematic {
        MovementCinematic::Active => Vec::new(),
        MovementCinematic::Inactive => {
            touchdown_sounds(prior_action, frame.sprite_before_movement, cue)
        }
    };
    TouchdownOpportunities { requests, graphics }
}
