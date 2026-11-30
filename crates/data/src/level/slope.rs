pub const SHAPES: usize = 32;
pub const SQUARE_SHAPES: usize = 5;
pub const COLUMNS: usize = 16;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Square {
    pub solid: [bool; 4],
}

impl Square {
    #[must_use]
    pub fn solid_at(self, right: bool, bottom: bool) -> bool {
        let index = usize::from(right) | (usize::from(bottom) << 1);
        self.solid.get(index).copied().unwrap_or(false)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surface {
    pub tops: [u8; COLUMNS],
    pub factor: u16,
}

impl Surface {
    #[must_use]
    pub fn top(self, column: u16) -> u8 {
        let index = usize::from(column & 0x000f);
        self.tops.get(index).copied().unwrap_or(0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slopes {
    squares: Vec<Square>,
    surfaces: Vec<Surface>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Square(Square),
    Surface(Surface),
}

impl Slopes {
    #[must_use]
    pub const fn from_shapes(squares: Vec<Square>, surfaces: Vec<Surface>) -> Self {
        Self { squares, surfaces }
    }

    #[must_use]
    pub fn shape(&self, shape: u8) -> Option<Shape> {
        let index = usize::from(shape);
        if index < SQUARE_SHAPES {
            self.squares.get(index).copied().map(Shape::Square)
        } else {
            self.surfaces.get(index).copied().map(Shape::Surface)
        }
    }
}
