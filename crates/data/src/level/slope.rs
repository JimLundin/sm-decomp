//! The slope shapes a slope block's BTS names, as Samus's block collision reads them.
//!
//! Shapes 0-4 are the square slopes, a block of four solid or empty quadrants; shapes 5-0x1F
//! the non-square ones,
//! a surface height for each pixel column and a
//! factor that scales a walk along them.

/// Slope shapes a BTS can name: its low five bits.
pub const SHAPES: usize = 32;
/// The square shapes, which come first.
pub const SQUARE_SHAPES: usize = 5;
/// Pixel columns in a block.
pub const COLUMNS: usize = 16;
/// A square slope's quadrants, in the table's order: top left, top right, bottom left,
/// bottom right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Square {
    /// Which of the four quadrants are solid.
    pub solid: [bool; 4],
}

impl Square {
    /// Whether the quadrant at `right`, `bottom` of the unflipped shape is solid: the
    /// collision's table index is the shape's base plus the column bit plus twice the row bit.
    #[must_use]
    pub fn solid_at(self, right: bool, bottom: bool) -> bool {
        let index = usize::from(right) | (usize::from(bottom) << 1);
        self.solid.get(index).copied().unwrap_or(false)
    }
}

/// A non-square slope's surface: how far below the block's top it is in each pixel column,
/// with the factor a walk along it moves her by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Surface {
    /// The height's offset from the block's top, a column each, five bits as the collision
    /// masks them.
    pub tops: [u8; COLUMNS],
    /// The walk's distance multiplier, times $100.
    pub factor: u16,
}

impl Surface {
    /// The surface's offset in `column`, its low four bits.
    #[must_use]
    pub fn top(self, column: u16) -> u8 {
        let index = usize::from(column & 0x000f);
        self.tops.get(index).copied().unwrap_or(0)
    }
}

/// Every slope shape.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slopes {
    squares: Vec<Square>,
    surfaces: Vec<Surface>,
}

/// A slope shape as the collision dispatches on it (shapes below 5 are square).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A square slope.
    Square(Square),
    /// A non-square slope.
    Surface(Surface),
}

impl Slopes {
    /// Build the slope table from its square quadrants and surfaces.
    #[must_use]
    pub const fn from_shapes(squares: Vec<Square>, surfaces: Vec<Surface>) -> Self {
        Self { squares, surfaces }
    }

    /// The shape a slope BTS's low five bits name; `None` past the tables.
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
