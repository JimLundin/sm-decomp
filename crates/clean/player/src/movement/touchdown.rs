use crate::movement::rules::Bounces;
use crate::movement::tick::{MovementCinematic, MovementFrame};
use crate::pose::{Action, Sprite};
use types::{Parts, QueueAllowance, SoundIdentity, SoundLibrary, SoundRequest, VerticalSpeed};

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

const LANDING_ALLOWANCE: QueueAllowance = QueueAllowance(6);
const HARD_SPEED: u16 = 5;
const LIBRARY_3: SoundLibrary = SoundLibrary::Library3;

const fn request(identity: SoundIdentity) -> SoundRequest {
    let library = match identity {
        SoundIdentity::SpinEnded | SoundIdentity::ScrewAttackEnded => SoundLibrary::Samus,
        SoundIdentity::SamusLandedHard | SoundIdentity::SamusLandedOrWallJumped => LIBRARY_3,
    };
    SoundRequest {
        identity,
        library,
        queue_allowance: LANDING_ALLOWANCE,
    }
}

pub fn opportunities(
    response: Option<FloorResponse>,
    contact: TouchdownContact,
    prior_action: Action,
    frame: &MovementFrame,
) -> (Vec<SoundRequest>, bool) {
    if contact == TouchdownContact::WallKick {
        return (vec![request(SoundIdentity::SamusLandedOrWallJumped)], false);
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
        Some(SoundIdentity::SamusLandedHard)
    } else if speed.sub() != 0 {
        Some(SoundIdentity::SamusLandedOrWallJumped)
    } else {
        None
    };
    let graphics = cue.is_some();
    if frame.cinematic == MovementCinematic::Active {
        return (Vec::new(), graphics);
    }
    let mut requests = Vec::new();
    if prior_action.spins() {
        let identity = if prior_action == Action::Spinning
            && frame.sprite_before_movement == Sprite::ScrewAttack
        {
            SoundIdentity::ScrewAttackEnded
        } else {
            SoundIdentity::SpinEnded
        };
        requests.push(request(identity));
    }
    requests.extend(cue.map(request));
    (requests, graphics)
}
