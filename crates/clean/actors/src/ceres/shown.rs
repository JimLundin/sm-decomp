pub trait FigureLength: Copy {
    fn length(self) -> u8;
}

pub trait NextFigure: FigureLength {
    fn next(self) -> Option<Self>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        match self {
            Self::Timed(shown) => shown.one_run_more().map_or_else(
                || shown.figure().next().map_or(Self::Fifth, Self::starting),
                Self::Timed,
            ),
            Self::Fifth => Self::Fifth,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownFigure<F> {
    figure: F,
    runs: u8,
}

impl<F: FigureLength> ShownFigure<F> {
    #[must_use]
    pub fn new(figure: F, runs: u8) -> Option<Self> {
        (runs != 0 && runs <= figure.length()).then_some(Self { figure, runs })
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
