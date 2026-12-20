use crate::movement::rules::Bounces;
use crate::movement::tick::{MovementCinematic, MovementFrame};
use crate::pose::{Action, Sprite};
use sound::{CueId, EffectOccasion, EffectOffer};
use types::{Parts, VerticalSpeed};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TouchdownContact {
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

pub fn opportunities(
    response: Option<FloorResponse>,
    contact: TouchdownContact,
    prior_action: Action,
    frame: &MovementFrame,
) -> (Vec<EffectOffer>, bool) {
    if contact == TouchdownContact::WallKick {
        return (vec![EffectOffer::usual(CueId::Land)], false);
    }
    let Some(response) = response.filter(|r| {
        matches!(
            r.kind,
            FloorResponseKind::UprightTouchdown
                | FloorResponseKind::BallSettles
                | FloorResponseKind::SpringHop
                | FloorResponseKind::Rebound(_)
        )
    }) else {
        return (Vec::new(), false);
    };
    let speed = response.speed.0;
    let cue = if speed.pixel().0 >= HARD_SPEED {
        Some(CueId::HardLand)
    } else if speed.sub() != 0 {
        Some(CueId::Land)
    } else {
        None
    };
    let graphics = cue.is_some();
    if frame.cinematic == MovementCinematic::Active {
        return (Vec::new(), graphics);
    }
    let mut requests = Vec::new();
    if prior_action.spins() {
        let offer = if prior_action == Action::Spinning
            && frame.sprite_before_movement == Sprite::ScrewAttack
        {
            EffectOffer::usual(CueId::ScrewAttackEnded)
        } else {
            EffectOffer::new(CueId::SpinEnded, EffectOccasion::Touchdown)
        };
        requests.push(offer);
    }
    requests.extend(cue.map(EffectOffer::usual));
    (requests, graphics)
}
