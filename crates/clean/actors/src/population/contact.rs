use core::num::Wrapping;

use collision::ContactEdges;
use types::{ContactBoxOffsets, Hitbox, Pair, Px, Radius};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FigureTouchReaction(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FigureShotReaction(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FigureContactReactions {
    pub touch: FigureTouchReaction,
    pub shot: FigureShotReaction,
}

pub(crate) fn placed_edges(offsets: ContactBoxOffsets, origin: Pair<Px>) -> ContactEdges {
    let at = |position: Px, offset| Wrapping(position.0.wrapping_add_signed(offset));
    ContactEdges {
        left: at(origin.x, offsets.left()),
        top: at(origin.y, offsets.top()),
        right: at(origin.x, offsets.right()),
        bottom: at(origin.y, offsets.bottom()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Her {
    pub position: Pair<Px>,
    pub body: Radius,
    pub protection: u16,
}

impl Her {
    pub(crate) const fn hitbox(&self) -> Hitbox {
        Hitbox {
            centre: self.position,
            radius: self.body,
        }
    }

    pub(crate) const fn is_unprotected(&self) -> bool {
        self.protection == 0
    }
}
