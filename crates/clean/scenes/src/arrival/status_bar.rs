use crate::arrival::state::{PauseFrames, StatusBarWait};
use render::Palette;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusBarUp {
    pub goal: Palette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicPause {
    Waiting,
    Begins,
}

pub fn advance_wait(wait: &mut StatusBarWait, pause: MusicPause) -> Option<()> {
    match *wait {
        StatusBarWait::NotBegun if pause == MusicPause::Begins => {
            *wait = StatusBarWait::Pausing(PauseFrames::FIRST);
            None
        }
        StatusBarWait::Pausing(frames) => {
            if let Some(frames) = frames.one_more() {
                *wait = StatusBarWait::Pausing(frames);
                return None;
            }
            *wait = StatusBarWait::Up;
            Some(())
        }
        StatusBarWait::NotBegun | StatusBarWait::Up => None,
    }
}
