//! Actual queried cells qualify the bounded ordinary terrain family.
use crate::production::world::{Admitted, Refusal};
use types::{Block, Cell, Hitbox, Span, Way, World};

/// The room's grid, refusing any cell outside the bounded ordinary terrain family.
pub(super) struct Guard<'a> {
    pub world: Admitted<'a>,
}

/// Why the family's world refuses a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unqualified {
    /// The room refused it.
    Room(Refusal),
    /// A cell of the room outside the family: neither air, a solid block nor a floor slope.
    Family,
}

const fn qualifies(block: Block) -> bool {
    matches!(
        block,
        Block::Air
            | Block::Solid
            | Block::Slope(types::Slope {
                faces: types::SlopeFaces::Floor,
                ..
            })
    )
}

impl World for Guard<'_> {
    type Reason = Unqualified;

    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Unqualified> {
        let mut cells = self.world.span(span);
        move || match cells() {
            Ok(block) if qualifies(block) => Ok(block),
            Ok(_) => Err(Unqualified::Family),
            Err(refusal) => Err(Unqualified::Room(refusal)),
        }
    }
    fn lets_through(&self, at: Cell, way: Way) -> Result<bool, Unqualified> {
        self.world.lets_through(at, way).map_err(Unqualified::Room)
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        self.world.solid_enemies()
    }
}

#[cfg(test)]
mod tests;
