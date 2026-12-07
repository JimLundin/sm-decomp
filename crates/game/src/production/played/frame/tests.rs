use super::counted;
use interface_hud::FrameCount;
use rooms::doors::Finishing;

#[test]
fn a_finished_frame_counts_and_a_restarting_one_counts_from_zero() {
    let last = FrameCount(0xff);
    assert_eq!(counted(last, Finishing::Overrun), last);
    assert_eq!(counted(last, Finishing::Finished), FrameCount(0));
    assert_eq!(
        counted(
            last,
            Finishing::Restarts(rooms::doors::SlideScreen::Sprites)
        ),
        FrameCount(1)
    );
}
