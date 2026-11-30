use super::*;
use crate::{ControllerButton, FrameEnd, set_of};

#[test]
fn only_a_finished_pass_is_finished() {
    assert!(!Cut::<()>::Unfinished.is_finished());
    assert!(Cut::Finished(()).is_finished());
    assert!(Cut::Finished(7_u8).is_finished());
}

#[test]
fn finished_frames_count_up_and_wrap_from_65535_to_0() {
    assert_eq!(FinishedFrames::ZERO.counted_up(), FinishedFrames(1));
    assert_eq!(FinishedFrames(u16::MAX).counted_up(), FinishedFrames::ZERO);
}

#[test]
fn frame_end_gives_its_passes_oldest_first() {
    let first = set_of([ControllerButton::A]);
    let second = set_of([ControllerButton::Start, ControllerButton::Up]);
    assert_eq!(FrameEnd::NoneFinished.passes(), []);
    assert_eq!(FrameEnd::OneFinished(first).passes(), [first].as_slice());
    assert_eq!(
        FrameEnd::TwoFinished([first, second]).passes(),
        [first, second].as_slice()
    );
}
