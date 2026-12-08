use crate::production::world::Room;
use tilemap::MotionRefusal;
use types::{Block, Cell, Hitbox, Span, Way, World};

pub(super) struct Guard<'a> {
    pub world: Room<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unqualified {
    Room(MotionRefusal),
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
