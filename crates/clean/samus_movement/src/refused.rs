//! Spec: `TheRoomRefuses`. When the room refuses a question her frame asks, the frame is refused
//! whole: the caller is told the question and the room's reason, and nothing of her State
//! changes.

use crate::situation::UnknownPose;
use types::{GridCell, Span, Touch, World};

/// Spec: `TheRoomRefuses`. The question the room refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// A cell of a span she read (`HerMotionAsksSpans`): the span, and the cell refused.
    Span {
        /// The span she asked.
        span: Span,
        /// The cell of it the room refused.
        cell: GridCell,
    },
    /// A touch of a cell answered per touch (`OtherBlockKinds`): its cell and its way.
    Touch(Touch),
}

/// Spec: `TheRoomRefuses`. A refused frame: the question the room refused and its reason, the
/// room's own (`World::Reason`), as the room gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused<R> {
    /// The question refused.
    pub question: Question,
    /// The room's reason.
    pub reason: R,
}

/// Why a frame's first step gives no moves: the pose she starts in is one no situation names,
/// or the room refused a question her moves asked (`TheRoomRefuses`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmoved<R> {
    /// No situation names the pose she starts in.
    UnknownPose(UnknownPose),
    /// The room refused the frame.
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

/// What a question to the room `W` gives: its answer, or the refusal that ends the frame.
pub type Asked<T, W> = Result<T, Refused<<W as World>::Reason>>;
