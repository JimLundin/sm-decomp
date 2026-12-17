pub trait FigureLength: Copy {
    fn length(self) -> u8;
}

pub trait NextFigure: FigureLength {
    fn next(self) -> Option<Self>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "F: serde::Deserialize<'de> + FigureLength"))]
pub enum FigureSequence<F> {
    Timed(ShownFigure<F>),
    Fifth,
}

impl<F: NextFigure> FigureSequence<F> {
    pub(crate) const fn starting(figure: F) -> Self {
        Self::Timed(ShownFigure::first_run(figure))
    }

    #[must_use]
    pub fn ran(self) -> Self {
        let Self::Timed(shown) = self else {
            return Self::Fifth;
        };
        if let Some(shown) = shown.one_run_more() {
            return Self::Timed(shown);
        }
        let Some(figure) = shown.figure().next() else {
            return Self::Fifth;
        };
        Self::starting(figure)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(
    try_from = "StoredFigure<F>",
    bound(deserialize = "F: serde::Deserialize<'de> + FigureLength")
)]
pub struct ShownFigure<F> {
    figure: F,
    runs: u8,
}

#[derive(serde::Deserialize)]
struct StoredFigure<F> {
    figure: F,
    runs: u8,
}

impl<F: FigureLength> TryFrom<StoredFigure<F>> for ShownFigure<F> {
    type Error = &'static str;

    fn try_from(saved: StoredFigure<F>) -> Result<Self, Self::Error> {
        Self::new(saved.figure, saved.runs).ok_or("invalid figure run count")
    }
}

impl<F: FigureLength> ShownFigure<F> {
    #[must_use]
    pub fn new(figure: F, runs: u8) -> Option<Self> {
        if runs == 0 || runs > figure.length() {
            return None;
        }
        Some(Self { figure, runs })
    }

    pub(crate) const fn first_run(figure: F) -> Self {
        Self { figure, runs: 1 }
    }

    #[must_use]
    pub const fn figure(self) -> F {
        self.figure
    }

    #[must_use]
    pub const fn runs(self) -> u8 {
        self.runs
    }

    pub(crate) fn one_run_more(self) -> Option<Self> {
        self.runs
            .checked_add(1)
            .and_then(|runs| Self::new(self.figure, runs))
    }
}
