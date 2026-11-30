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
fn piece_offset_new_and_try_from_take_an_x_at_its_bounds_and_any_y_and_refuse_an_x_past_them() {
    let parts = |o: PieceOffset| (o.x(), o.y());
    for (x, y) in [(-256, i8::MIN), (255, i8::MAX)] {
        assert_eq!(PieceOffset::new(x, y).map(parts), Some((x, y)));
        assert_eq!(PieceOffset::try_from((x, y)).map(parts), Ok((x, y)));
    }
    let refused = Err("a piece's x offset runs from -256 to 255");
    for x in [-257, 256] {
        assert_eq!(PieceOffset::new(x, 0), None);
        assert_eq!(PieceOffset::try_from((x, 0)), refused);
    }
}

#[test]
fn palette_number_new_and_try_from_take_0_to_7_and_refuse_8() {
    for number in [0, 7] {
        assert_eq!(
            PaletteNumber::new(number).map(PaletteNumber::get),
            Some(number)
        );
        assert_eq!(
            PaletteNumber::try_from(number).map(PaletteNumber::get),
            Ok(number)
        );
    }
    assert_eq!(PaletteNumber::new(8), None);
    assert_eq!(
        PaletteNumber::try_from(8),
        Err("a palette number runs from 0 to 7")
    );
}
