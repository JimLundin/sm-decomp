use super::draws::{Draw, Pieces, Placing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyPieces;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureRun<'pieces, T> {
    pub draw: Draw,
    pub pieces: &'pieces [T],
}

pub fn picture_draws<T>(
    placing: Placing,
    pieces: &[T],
    lone: impl Fn(&T) -> bool,
) -> Result<Vec<PictureRun<'_, T>>, TooManyPieces> {
    let pictured = |piece: &T| placing != Placing::Lone && !lone(piece);
    pieces
        .chunk_by(|a, b| pictured(a) && pictured(b))
        .map(|run| {
            let count = Pieces(u16::try_from(run.len()).map_err(|_| TooManyPieces)?);
            let run_placing = if matches!(run.first(), Some(first) if pictured(first)) {
                placing
            } else {
                Placing::Lone
            };
            let draw = match run_placing {
                Placing::Wrapping => Draw::Wrapping(count),
                Placing::Capped => Draw::Capped(count),
                Placing::Lone => Draw::Lone,
            };
            Ok(PictureRun { draw, pieces: run })
        })
        .collect()
}
