use super::State;
use hud::FrameCount;
use rooms::doors::{Finishing, SlideScreen};

#[test]
fn a_finished_frame_counts_and_a_restarting_one_counts_from_zero() {
    let before = State::opening(
        u16::MAX,
        shared_random::RandomSequence {
            number: shared_random::RandomNumber(0),
        },
    );

    assert_eq!(before.after(Finishing::Overrun, before.random), before);
    let finished = before.after(Finishing::Finished, before.random);
    assert_eq!(finished.count, FrameCount(0));
    assert_eq!(finished.finished_frames, 0);

    let restarted = before.after(Finishing::Restarts(SlideScreen::Sprites), before.random);
    assert_eq!(restarted.count, FrameCount(1));
    assert_eq!(restarted.finished_frames, 0);
}
