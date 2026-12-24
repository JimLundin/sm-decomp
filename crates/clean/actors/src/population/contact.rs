use core::num::Wrapping;

use collision::ContactEdges;
use types::bounded::{Sum, add_words};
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

pub(crate) const fn placed_edges(offsets: ContactBoxOffsets, origin: Pair<Px>) -> ContactEdges {
    const fn edge_at(Wrapping(position): Px, offset: i16) -> Px {
        let Sum {
            value: low_word,
            carry: _,
        } = add_words(position, offset.cast_unsigned());
        Wrapping(low_word.get())
    }
    ContactEdges {
        left: edge_at(origin.x, offsets.left()),
        top: edge_at(origin.y, offsets.top()),
        right: edge_at(origin.x, offsets.right()),
        bottom: edge_at(origin.y, offsets.bottom()),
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
