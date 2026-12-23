use super::{Frames, Pair, Picture, PuffFigure, Reading, VentFacing, Wrapping, state};

#[test]
fn matching_vent_art_preserves_the_show_number_and_full_hold() {
    let observed = |row, hold| {
        let puff = Reading {
            facing: VentFacing::Right,
            position: Pair {
                x: Wrapping(4),
                y: Wrapping(7),
            },
            picture: Picture::Puff {
                row,
                figure: PuffFigure::new(1).unwrap(),
                hold: Frames::new(hold).unwrap(),
            },
        };
        state(std::iter::once(Ok(puff))).unwrap()
    };
    let held = observed(1, 300);
    assert_ne!(held, observed(2, 300));
    assert_ne!(held, observed(1, 44));
}
