use types::Quarter;

pub const COLUMNS: usize = 16;
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Square {
    pub quarters: [Quarter; 4],
}

impl Square {
    #[must_use]
    pub const fn quarters(self) -> [[Quarter; 2]; 2] {
        let [top_left, top_right, bottom_left, bottom_right] = self.quarters;
        [[top_left, top_right], [bottom_left, bottom_right]]
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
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

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Slopes(Vec<Shape>);

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Square(Square),
    Surface(Surface),
}

impl Slopes {
    #[must_use]
    pub const fn from_shapes(shapes: Vec<Shape>) -> Self {
        Self(shapes)
    }

    pub fn shapes(&self) -> core::iter::Copied<core::slice::Iter<'_, Shape>> {
        self.0.iter().copied()
    }

    #[must_use]
    pub fn shape(&self, index: usize) -> Option<Shape> {
        self.0.get(index).copied()
    }
}

#[cfg(test)]
mod tests;
