//! Actual queried cells qualify the bounded ordinary terrain family.
use crate::production::world::Asking;
use types::{Block, Cell, Hitbox, Way, World};

pub(super) struct Guard<'a> {
    pub world: Asking<'a>,
    pub rejected: std::cell::Cell<bool>,
}
impl Guard<'_> {
    fn qualify(&self, at: Cell) {
        if !self.world.contains(at)
            || !matches!(
                self.world.block(at),
                Block::Air
                    | Block::Solid
                    | Block::Slope(types::Slope {
                        faces: types::SlopeFaces::Floor,
                        ..
                    })
            )
        {
            self.rejected.set(true);
        }
    }
}
impl World for Guard<'_> {
    fn block(&self, at: Cell) -> Block {
        self.qualify(at);
        self.world.block(at)
    }
    fn lets_through(&self, at: Cell, way: Way) -> bool {
        self.qualify(at);
        self.world.lets_through(at, way)
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        self.world.solid_enemies()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::production::tests::{cell, content};
    use crate::production::world::MovementWorld;
    use types::room_cell::{CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, ShapeNumber};
    use world_blocks::{SlopeShape, SurfaceDepth};

    fn qualified(kind: CellKind, flip: types::Flip, shape: SlopeShape, at: Cell) -> bool {
        let mut one = cell(kind);
        if let Mark::Slope(mark) = &mut one.mark {
            mark.flip = flip;
            mark.shape = ShapeNumber::new(0).unwrap();
        }
        let cells = world_blocks::RoomCells::new(1, vec![one]).unwrap();
        let world = MovementWorld::new(cells, content(shape), vec![]).unwrap();
        let guard = Guard {
            world: world.asking(),
            rejected: std::cell::Cell::new(false),
        };
        let _ = guard.block(at);
        !guard.rejected.get()
    }

    #[test]
    fn current_family_admits_floor_surfaces_and_refuses_other_terrain() {
        let at = Cell { x: 0, y: 0 };
        let surface = SlopeShape::Surface {
            depths: [SurfaceDepth::new(8).unwrap(); 16],
            factor: types::SlopeFactor(192),
        };
        let square = SlopeShape::Square([[false; 2]; 2]);
        let none = types::Flip::None;
        for (kind, flip, shape) in [
            (CellKind::Air, none, square),
            (CellKind::Solid, none, square),
            (CellKind::Slope, none, surface),
        ] {
            assert!(qualified(kind, flip, shape, at));
        }
        let bomb_block = CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Bombs,
            body: ReactingBody::Block,
        });
        for (kind, flip, shape) in [
            (CellKind::Slope, types::Flip::Down, surface),
            (CellKind::Slope, none, square),
            (bomb_block, none, square),
        ] {
            assert!(!qualified(kind, flip, shape, at));
        }
        assert!(!qualified(CellKind::Air, none, square, Cell { x: 1, y: 0 }));
    }
}
