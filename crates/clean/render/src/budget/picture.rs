use super::draws::{Draw, Pieces, Placing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyPieces;

pub fn picture_draws<T>(
    placing: Placing,
    pieces: &[T],
    lone: impl Fn(&T) -> bool,
) -> Result<Vec<(Draw, &[T])>, TooManyPieces> {
    let pictured = |piece: &T| placing != Placing::Lone && !lone(piece);
    pieces
        .chunk_by(|a, b| pictured(a) && pictured(b))
        .map(|run| {
            let Ok(count) = u16::try_from(run.len()) else {
                return Err(TooManyPieces);
            };
            let count = Pieces(count);
            let run_pictured = match run {
                [first, ..] => pictured(first),
                [] => false,
            };
            let draw = match (run_pictured, placing) {
                (true, Placing::Wrapping) => Draw::Wrapping(count),
                (true, Placing::Capped) => Draw::Capped(count),
                (false, _) | (true, Placing::Lone) => Draw::Lone,
            };
            Ok((draw, run))
        })
        .collect()
}
