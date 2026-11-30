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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Colours {
    /// Each piece in its own look's palette.
    AsDrawn,
    /// Every piece in this one palette, which the model chooses.
    Palette(PaletteNumber),
}

/// A place on the plane: column `x` from 0 to 511, and row `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanePlace {
    /// The column, 0 to 511.
    pub x: u16,
    /// The row.
    pub y: i16,
}

/// What happens to a piece that lands outside a clip's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
mod tests {
    use super::*;

    /// A clip showing rows 0 to 99, with `beyond` for the rest.
    const fn rows_0_to_99(beyond: Beyond) -> Clip {
        Clip {
            first_row: 0,
            last_row: 99,
            beyond,
        }
    }

    fn offset(x: i16, y: i8) -> PieceOffset {
        PieceOffset::new(x, y).unwrap()
    }

    fn land_row(y: i16, clip: Clip) -> Option<PlanePlace> {
        land(Pair { x: 40, y }, offset(0, 0), clip)
    }

    const fn at(x: u16, y: i16) -> PlanePlace {
        PlanePlace { x, y }
    }

    #[test]
    fn plane_shows_its_first_and_last_rows_and_parks_the_rows_past_them() {
        assert_eq!(land_row(-32, PLANE), Some(at(40, -32)));
        assert_eq!(land_row(223, PLANE), Some(at(40, 223)));
        assert_eq!(land_row(-33, PLANE), Some(PARKED));
        assert_eq!(land_row(224, PLANE), Some(PARKED));
        assert_eq!(PARKED, PlanePlace { x: 384, y: 224 });
    }

    #[test]
    fn park_at_parks_the_rows_past_the_clip_at_its_place() {
        let clip = rows_0_to_99(Beyond::ParkAt(PlanePlace { x: 7, y: 300 }));
        assert_eq!(land_row(0, clip), Some(at(40, 0)));
        assert_eq!(land_row(99, clip), Some(at(40, 99)));
        assert_eq!(land_row(-1, clip), Some(at(7, 300)));
        assert_eq!(land_row(100, clip), Some(at(7, 300)));
    }

    #[test]
    fn park_on_row_keeps_the_column_and_gives_its_row() {
        let clip = rows_0_to_99(Beyond::ParkOnRow(240));
        assert_eq!(land_row(0, clip), Some(at(40, 0)));
        assert_eq!(land_row(99, clip), Some(at(40, 99)));
        assert_eq!(land_row(-1, clip), Some(at(40, 240)));
        assert_eq!(land_row(100, clip), Some(at(40, 240)));
    }

    #[test]
    fn dropped_gives_no_place_past_the_clip() {
        let clip = rows_0_to_99(Beyond::Dropped);
        assert_eq!(land_row(0, clip), Some(at(40, 0)));
        assert_eq!(land_row(99, clip), Some(at(40, 99)));
        assert_eq!(land_row(-1, clip), None);
        assert_eq!(land_row(100, clip), None);
    }

    #[test]
    fn a_column_past_either_edge_comes_round() {
        assert_eq!(
            land(Pair { x: 500, y: 0 }, offset(20, 0), PLANE),
            Some(at(8, 0))
        );
        assert_eq!(
            land(Pair { x: 511, y: 0 }, offset(1, 0), PLANE),
            Some(at(0, 0))
        );
        assert_eq!(
            land(Pair { x: 0, y: 0 }, offset(-1, 0), PLANE),
            Some(at(511, 0))
        );
        assert_eq!(
            land(Pair { x: 10, y: 0 }, offset(-256, 0), PLANE),
            Some(at(266, 0))
        );
    }

    #[test]
    fn a_far_origin_wraps_the_16_bit_add() {
        // 32,767 + 1 wraps to -32,768, which is column 0 modulo 512.
        assert_eq!(
            land(Pair { x: i16::MAX, y: 0 }, offset(1, 0), PLANE),
            Some(at(0, 0))
        );
        // -32,768 - 1 wraps to 32,767, which is column 511.
        assert_eq!(
            land(Pair { x: i16::MIN, y: 0 }, offset(-1, 0), PLANE),
            Some(at(511, 0))
        );
        // 32,767 + 2 rows wraps to -32,767, a row the far clip shows.
        let far = Clip {
            first_row: i16::MIN,
            last_row: -32_000,
            beyond: Beyond::Dropped,
        };
        assert_eq!(
            land(Pair { x: 3, y: i16::MAX }, offset(0, 2), far),
            Some(at(3, -32_767))
        );
        assert_eq!(
            land(Pair { x: 3, y: i16::MAX }, offset(0, 2), PLANE),
            Some(PARKED)
        );
    }

    /// Three pieces down a column, 100 rows apart: under `rows_0_to_99` the last is past the clip.
    fn column_of_three() -> Figure<char> {
        let piece = |y, size, look| Piece {
            offset: offset(0, y),
            size,
            look,
        };
        Figure {
            pieces: vec![
                piece(0, PieceSize::Small, 'a'),
                piece(50, PieceSize::Large, 'b'),
                piece(100, PieceSize::Small, 'c'),
            ],
        }
    }

    #[test]
    fn place_appends_each_landed_piece_front_first_and_leaves_out_a_dropped_one() {
        let mut drawing = Drawing::new(Placing::Wrapping, Colours::AsDrawn);
        let origin = Pair { x: 5, y: 0 };
        drawing.place(&column_of_three(), origin, rows_0_to_99(Beyond::Dropped));
        drawing.place(
            &column_of_three(),
            origin,
            rows_0_to_99(Beyond::ParkOnRow(240)),
        );
        let placed = |x, y, size, look| Placed {
            at: PlanePlace { x, y },
            size,
            look,
        };
        assert_eq!(
            drawing.pieces,
            vec![
                placed(5, 0, PieceSize::Small, 'a'),
                placed(5, 50, PieceSize::Large, 'b'),
                placed(5, 0, PieceSize::Small, 'a'),
                placed(5, 50, PieceSize::Large, 'b'),
                placed(5, 240, PieceSize::Small, 'c'),
            ]
        );
    }

    #[test]
    fn budget_counts_the_placed_pieces_for_each_placing() {
        let palette = Colours::Palette(PaletteNumber::new(3).unwrap());
        let budget = |placing| {
            let mut drawing = Drawing::new(placing, palette);
            drawing.place(
                &column_of_three(),
                Pair { x: 0, y: 0 },
                rows_0_to_99(Beyond::Dropped),
            );
            drawing.budget()
        };
        assert_eq!(budget(Placing::Wrapping), Draw::Wrapping(Pieces(2)));
        assert_eq!(budget(Placing::Capped), Draw::Capped(Pieces(2)));
        assert_eq!(budget(Placing::Lone), Draw::Lone);
        let empty: Drawing<char> = Drawing::new(Placing::Capped, Colours::AsDrawn);
        assert_eq!(empty.budget(), Draw::Capped(Pieces(0)));
    }

    #[test]
    fn an_x_past_its_bounds_is_refused_and_any_y_is_taken() {
        assert_eq!(
            PieceOffset::new(-256, i8::MIN).map(|o| (o.x(), o.y())),
            Some((-256, i8::MIN))
        );
        assert_eq!(
            PieceOffset::new(255, i8::MAX).map(|o| (o.x(), o.y())),
            Some((255, i8::MAX))
        );
        assert_eq!(PieceOffset::new(-257, 0), None);
        assert_eq!(PieceOffset::new(256, 0), None);
    }

    #[test]
    fn piece_offset_try_from_takes_an_x_at_its_bounds_and_refuses_one_past_them() {
        assert_eq!(
            PieceOffset::try_from((-256, i8::MIN)),
            Ok(offset(-256, i8::MIN))
        );
        assert_eq!(
            PieceOffset::try_from((255, i8::MAX)),
            Ok(offset(255, i8::MAX))
        );
        let refused = Err("a piece's x offset runs from -256 to 255");
        assert_eq!(PieceOffset::try_from((-257, 0)), refused);
        assert_eq!(PieceOffset::try_from((256, 0)), refused);
    }

    #[test]
    fn palette_number_holds_0_to_7() {
        assert_eq!(PaletteNumber::new(0).map(PaletteNumber::get), Some(0));
        assert_eq!(PaletteNumber::new(7).map(PaletteNumber::get), Some(7));
        assert_eq!(PaletteNumber::new(8), None);
    }

    #[test]
    fn palette_number_try_from_takes_0_to_7_and_refuses_8() {
        assert_eq!(PaletteNumber::try_from(0).map(PaletteNumber::get), Ok(0));
        assert_eq!(PaletteNumber::try_from(7).map(PaletteNumber::get), Ok(7));
        assert_eq!(
            PaletteNumber::try_from(8),
            Err("a palette number runs from 0 to 7")
        );
    }
}
