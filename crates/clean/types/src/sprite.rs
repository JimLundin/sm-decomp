//! The sprite plane that drawing models place their pieces on.
//!
//! A figure is a list of pieces, each at an offset from the figure's origin. A drawing lands each
//! piece on the plane: it adds the offset to the origin, wraps the column around the plane's
//! width, and then shows, parks or drops the piece by the row it lands on.

use serde::{Deserialize, Serialize};

use crate::Pair;
use crate::sprite_budget::{Draw, Pieces, Placing};

/// The leftmost offset a piece may have from its figure's origin.
const LEFTMOST_OFFSET: i16 = -256;

/// The rightmost offset a piece may have from its figure's origin.
const RIGHTMOST_OFFSET: i16 = 255;

/// The plane's width in columns: a column lands modulo this, so it runs from 0 to 511.
const PLANE_COLUMNS: u16 = 512;

/// The last palette a piece may show in.
const LAST_PALETTE: u8 = 7;

/// Where a piece sits from its figure's origin: `x` from -256 to 255 columns, `y` any row an `i8`
/// holds.
///
/// It loads as `(x, y)`, and an `x` outside its bounds is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "(i16, i8)", into = "(i16, i8)")]
pub struct PieceOffset {
    x: i16,
    y: i8,
}

impl PieceOffset {
    /// The offset `(x, y)`, if `x` is from -256 to 255.
    #[must_use]
    pub const fn new(x: i16, y: i8) -> Option<Self> {
        if LEFTMOST_OFFSET <= x && x <= RIGHTMOST_OFFSET {
            Some(Self { x, y })
        } else {
            None
        }
    }

    /// The columns rightward from the origin.
    #[must_use]
    pub const fn x(self) -> i16 {
        self.x
    }

    /// The rows downward from the origin.
    #[must_use]
    pub const fn y(self) -> i8 {
        self.y
    }
}

impl TryFrom<(i16, i8)> for PieceOffset {
    type Error = &'static str;

    fn try_from((x, y): (i16, i8)) -> Result<Self, Self::Error> {
        Self::new(x, y).ok_or("a piece's x offset runs from -256 to 255")
    }
}

impl From<PieceOffset> for (i16, i8) {
    fn from(offset: PieceOffset) -> Self {
        (offset.x, offset.y)
    }
}

/// A piece's size: the small or the large of the plane's two sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PieceSize {
    /// The small size.
    Small,
    /// The large size.
    Large,
}

/// One piece of a figure: where it sits from the origin, its size and its look.
///
/// The look `L` (its picture, palette, priority and flips) belongs to the engine: a model carries
/// it to the drawing and never reads it. A figure's pieces and their looks are content, which the
/// game loads from its own content and from any pack the player picks; a model takes them as
/// given and holds none as a constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Piece<L> {
    /// Where it sits from the figure's origin.
    pub offset: PieceOffset,
    /// Its size.
    pub size: PieceSize,
    /// Its look, the engine's.
    pub look: L,
}

/// A figure: its pieces, the first drawn in front of the rest.
///
/// A figure is content, which the game loads from its own content and from any pack the player
/// picks. A model takes a figure as given and holds none as a constant; the looks `L` it carries
/// are the engine's, and a model never reads them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Figure<L> {
    /// Its pieces, front first.
    pub pieces: Vec<Piece<L>>,
}

/// One of the eight palettes a drawing may show in, 0 to 7.
///
/// It loads as its number, and a number past 7 is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct PaletteNumber(u8);

impl PaletteNumber {
    /// The palette `number`, if it is from 0 to 7.
    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number <= LAST_PALETTE {
            Some(Self(number))
        } else {
            None
        }
    }

    /// Its number.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for PaletteNumber {
    type Error = &'static str;

    fn try_from(number: u8) -> Result<Self, Self::Error> {
        Self::new(number).ok_or("a palette number runs from 0 to 7")
    }
}

impl From<PaletteNumber> for u8 {
    fn from(palette: PaletteNumber) -> Self {
        palette.get()
    }
}

/// The colours a drawing shows in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colours {
    /// Each piece in its own look's palette.
    AsDrawn,
    /// Every piece in this one palette, which the model chooses.
    Palette(PaletteNumber),
}

/// A place on the plane: column `x` from 0 to 511, and row `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanePlace {
    /// The column, 0 to 511.
    pub x: u16,
    /// The row.
    pub y: i16,
}

/// What happens to a piece that lands outside a clip's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beyond {
    /// It is parked at this place: it keeps its slot and shows nothing.
    ParkAt(PlanePlace),
    /// It keeps its column and is parked on this row: it keeps its slot and shows nothing.
    ParkOnRow(i16),
    /// It is dropped: it takes no slot.
    Dropped,
}

/// The rows a piece shows on, `first_row` to `last_row` inclusive, and what happens to a piece
/// that lands on any other row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    /// The first row a piece shows on.
    pub first_row: i16,
    /// The last row a piece shows on.
    pub last_row: i16,
    /// What happens to a piece on any other row.
    pub beyond: Beyond,
}

/// Where a parked piece goes: past the screen's right and bottom edges.
pub const PARKED: PlanePlace = PlanePlace { x: 384, y: 224 };

/// The plane's own clip: rows -32 to 223 show, and a piece on any other row is parked at
/// [`PARKED`].
pub const PLANE: Clip = Clip {
    first_row: -32,
    last_row: 223,
    beyond: Beyond::ParkAt(PARKED),
};

/// Where a piece at `offset` from `origin` lands under `clip`, or none if it is dropped.
///
/// The offset adds to the origin with 16-bit wrapping on each axis, and the column then wraps
/// modulo 512. A row from the clip's first to its last shows at that place; any other row is
/// parked or dropped as the clip's [`Beyond`] says.
#[must_use]
pub fn land(origin: Pair<i16>, offset: PieceOffset, clip: Clip) -> Option<PlanePlace> {
    let x = origin.x.wrapping_add(offset.x).cast_unsigned() % PLANE_COLUMNS;
    let y = origin.y.wrapping_add(i16::from(offset.y));
    if (clip.first_row..=clip.last_row).contains(&y) {
        return Some(PlanePlace { x, y });
    }
    match clip.beyond {
        Beyond::ParkAt(place) => Some(place),
        Beyond::ParkOnRow(row) => Some(PlanePlace { x, y: row }),
        Beyond::Dropped => None,
    }
}

/// A piece landed on the plane: its place, its size and its look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed<L> {
    /// Where it landed, shown or parked.
    pub at: PlanePlace,
    /// Its size.
    pub size: PieceSize,
    /// Its look, the engine's.
    pub look: L,
}

/// A drawing: its placing in the frame's sprite table, the colours it shows in, and the pieces
/// placed so far, front first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawing<L> {
    /// How its pieces are placed in the frame's sprite table.
    pub placing: Placing,
    /// The colours it shows in.
    pub colours: Colours,
    /// Its pieces, front first: each one landed and not dropped.
    pub pieces: Vec<Placed<L>>,
}

impl<L> Drawing<L> {
    /// An empty drawing with this placing and these colours.
    #[must_use]
    pub const fn new(placing: Placing, colours: Colours) -> Self {
        Self {
            placing,
            colours,
            pieces: Vec::new(),
        }
    }

    /// The draw this drawing hands the sprite budget: its placing, with the count of its placed
    /// pieces (a dropped piece isn't one). A lone sprite has no count. A count past 65,535 stays
    /// at 65,535.
    #[must_use]
    pub fn budget(&self) -> Draw {
        let count = Pieces(u16::try_from(self.pieces.len()).unwrap_or(u16::MAX));
        match self.placing {
            Placing::Wrapping => Draw::Wrapping(count),
            Placing::Capped => Draw::Capped(count),
            Placing::Lone => Draw::Lone,
        }
    }
}

impl<L: Clone> Drawing<L> {
    /// Places `figure` at `origin` under `clip`: each of its pieces, front first, landed by
    /// [`land`] and appended after the pieces already placed. A dropped piece is left out.
    pub fn place(&mut self, figure: &Figure<L>, origin: Pair<i16>, clip: Clip) {
        self.pieces.extend(figure.pieces.iter().filter_map(|piece| {
            land(origin, piece.offset, clip).map(|at| Placed {
                at,
                size: piece.size,
                look: piece.look.clone(),
            })
        }));
    }
}

#[cfg(test)]
mod tests;
