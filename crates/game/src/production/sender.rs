use super::{ProductionFault, Unsupported};
use audio_transport::{CueId, Offer, QueueAllowance};
use serde::{Deserialize, Serialize};

pub(super) fn offer_touchdown(
    request: types::SoundRequest,
    current: OfferCurrent,
) -> Result<Offer, ProductionFault> {
    if request.identity != types::SoundIdentity::SamusLandedOrWallJumped
        || request.library != types::SoundLibrary::Library3
        || request.queue_allowance != types::QueueAllowance(6)
    {
        return Err(ProductionFault::Unsupported(
            Unsupported::MovementTouchdownSound(request),
        ));
    }
    Ok(Offer {
        cue: CueId::Land,
        allowance: QueueAllowance::Six,
        permission: current.transport_permission(),
    })
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sounds {
    Enabled,
    Disabled,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Demo {
    Inactive,
    Active,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerBomb {
    Inactive,
    Active,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct OfferCurrent {
    pub sounds: Sounds,
    pub demo: Demo,
    pub power_bomb: PowerBomb,
}

impl OfferCurrent {
    #[must_use]
    pub const fn transport_permission(self) -> audio_transport::OfferPermission {
        use audio_transport::OfferPermission;
        match (self.sounds, self.demo, self.power_bomb) {
            (Sounds::Disabled, _, _) => OfferPermission::Disabled,
            (Sounds::Enabled, Demo::Active, _) => OfferPermission::Demo,
            (Sounds::Enabled, Demo::Inactive, PowerBomb::Active) => OfferPermission::Explosion,
            (Sounds::Enabled, Demo::Inactive, PowerBomb::Inactive) => OfferPermission::Enabled,
        }
    }

    #[must_use]
    pub const fn permission(self) -> Option<audio_transport::OfferPermission> {
        match (self.sounds, self.demo, self.power_bomb) {
            (Sounds::Enabled, Demo::Inactive, PowerBomb::Inactive) => {
                Some(audio_transport::OfferPermission::Enabled)
            }
            _ => None,
        }
    }
}
