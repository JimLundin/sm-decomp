use render::{ActorOwner, Colour, ColourOwner};
use serde::{Deserialize, Serialize};

use crate::population::stage::DoorOwner;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColourRun {
    pub over: ColourOwner,
    pub colours: Vec<Colour>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PaletteOwners {
    pub doors: ActorOwner,
    pub his_door: ActorOwner,
    pub baby: ActorOwner,
    pub ridley: ActorOwner,
    pub ridley_species: ActorOwner,
    pub flyby: ActorOwner,
    pub wall_tiles: ActorOwner,
}

impl PaletteOwners {
    #[must_use]
    pub const fn of(self, door_owner: DoorOwner) -> ColourOwner {
        ColourOwner::Actor(match door_owner {
            DoorOwner::Doors => self.doors,
            DoorOwner::HisDoor => self.his_door,
        })
    }
}
