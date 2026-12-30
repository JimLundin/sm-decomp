use collision::ContactEdges;
use types::{ContactBoxOffsets, Hitbox, Pair, Px, Radius, shifted_pixel};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FigureTouchReaction(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FigureShotReaction(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FigureContactReactions {
    pub touch: FigureTouchReaction,
    pub shot: FigureShotReaction,
}

pub(crate) const fn placed_edges(offsets: ContactBoxOffsets, origin: Pair<Px>) -> ContactEdges {
    ContactEdges {
        left: shifted_pixel(origin.x, offsets.left()),
        top: shifted_pixel(origin.y, offsets.top()),
        right: shifted_pixel(origin.x, offsets.right()),
        bottom: shifted_pixel(origin.y, offsets.bottom()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SamusTarget {
    pub position: Pair<Px>,
    pub body: Radius,
    pub protection: u16,
}

impl SamusTarget {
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
