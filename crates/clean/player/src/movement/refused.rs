use crate::movement::situation::UnknownPose;
use types::{GridCell, Span, Touch, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    Span { span: Span, cell: GridCell },
    Touch(Touch),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused<R> {
    pub question: Question,
    pub reason: R,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmoved<R> {
    UnknownPose(UnknownPose),
    Refused(Refused<R>),
}

impl<R> From<UnknownPose> for Unmoved<R> {
    fn from(unknown: UnknownPose) -> Self {
        Self::UnknownPose(unknown)
    }
}

impl<R> From<Refused<R>> for Unmoved<R> {
    fn from(refused: Refused<R>) -> Self {
        Self::Refused(refused)
    }
}

pub(crate) type Asked<T, W> = Result<T, Refused<<W as World>::Reason>>;
