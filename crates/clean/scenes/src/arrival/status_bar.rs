use crate::arrival::state::{PauseFrames, StatusBarWait};
use render::Palette;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusBarUp {
    pub goal: Palette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MusicPause {
    Waiting,
    Begins,
}

pub(crate) enum StatusBarPublication {
    NoPublication,
    PublishStatusBar,
}

pub(crate) const fn advance_wait(
    wait: &mut StatusBarWait,
    pause: MusicPause,
) -> StatusBarPublication {
    match (*wait, pause) {
        (StatusBarWait::NotBegun, MusicPause::Begins) => {
            *wait = StatusBarWait::Pausing(PauseFrames::FIRST);
            StatusBarPublication::NoPublication
        }
        (StatusBarWait::Pausing(frames), _) => match frames.one_more() {
            Some(next) => {
                *wait = StatusBarWait::Pausing(next);
                StatusBarPublication::NoPublication
            }
            None => {
                *wait = StatusBarWait::Up;
                StatusBarPublication::PublishStatusBar
            }
        },
        (StatusBarWait::NotBegun, MusicPause::Waiting) | (StatusBarWait::Up, _) => {
            StatusBarPublication::NoPublication
        }
    }
}
