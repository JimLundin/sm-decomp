use types::options::{Settings, WayOut};
use types::{ControllerButton, FrameEnd, Set};

pub const fn finished_frames(frame_end: &FrameEnd) -> &[Set<ControllerButton>] {
    match frame_end {
        FrameEnd::NoneFinished => &[],
        FrameEnd::OneFinished(pressed) => core::slice::from_ref(pressed),
        FrameEnd::TwoFinished(both) => both,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileStart {
    Starts(Settings),
    NoWay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSound {
    CursorMoved,
    Selected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NextPiece(pub WayOut);
