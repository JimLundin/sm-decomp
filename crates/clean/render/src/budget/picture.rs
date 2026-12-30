use super::draws::{Draw, Pieces, Placing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyPieces {
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureRun<T> {
    pub draw: Draw,
    pub pieces: Vec<T>,
}

struct RunShape {
    draw: Draw,
    length: usize,
}

pub fn picture_draws<T>(
    placing: Placing,
    pieces: Vec<T>,
    lone: impl Fn(&T) -> bool,
) -> Result<Vec<PictureRun<T>>, TooManyPieces> {
    let picturing = Picturing { placing, lone };
    let shapes = pieces
        .chunk_by(|a, b| picturing.is_pictured(a) && picturing.is_pictured(b))
        .map(|run| picturing.shape(run))
        .collect::<Result<Vec<RunShape>, TooManyPieces>>()?;
    let remaining = pieces.into_iter();
    let runs = shapes.into_iter();
    Ok(runs
        .scan(remaining, |rest, shape| Some(next_run(rest, shape)))
        .collect())
}

struct Picturing<F> {
    placing: Placing,
    lone: F,
}

impl<F> Picturing<F> {
    fn is_pictured<T>(&self, piece: &T) -> bool
    where
        F: Fn(&T) -> bool,
    {
        self.placing != Placing::Lone && !(self.lone)(piece)
    }

    fn shape<T>(&self, run: &[T]) -> Result<RunShape, TooManyPieces>
    where
        F: Fn(&T) -> bool,
    {
        let count =
            Pieces(u16::try_from(run.len()).map_err(|_| TooManyPieces { count: run.len() })?);
        let run_placing = if matches!(run.first(), Some(first) if self.is_pictured(first)) {
            self.placing
        } else {
            Placing::Lone
        };
        let draw = match run_placing {
            Placing::Wrapping => Draw::Wrapping(count),
            Placing::Capped => Draw::Capped(count),
            Placing::Lone => Draw::Lone,
        };
        Ok(RunShape {
            draw,
            length: run.len(),
        })
    }
}

fn next_run<T>(
    rest: &mut std::vec::IntoIter<T>,
    RunShape { draw, length }: RunShape,
) -> PictureRun<T> {
    PictureRun {
        draw,
        pieces: rest.by_ref().take(length).collect(),
    }
}
